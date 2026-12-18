use super::{Task, TaskId, stats, timer};
use alloc::collections::BTreeMap;
use core::{
    sync::atomic::{AtomicU64, Ordering},
    task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
};

// The ready queue is represented by one preallocated atomic slot per live
// task. This preserves the old capacity and needs no heap access to wake,
// clone, or drop a Waker, including a Waker for an already retired task.
pub(super) const MAX_TASKS: usize = 100;
const SLOT_BITS: u32 = 7;
const SLOT_MASK: u64 = (1 << SLOT_BITS) - 1;
const READY: u64 = 1 << 63;
const MAX_GENERATION: u64 = (READY - 1) >> SLOT_BITS;

static READY_SLOTS: [AtomicU64; MAX_TASKS] = [const { AtomicU64::new(0) }; MAX_TASKS];
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

fn reserve_generation(counter: &AtomicU64) -> Option<u64> {
    counter
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
            if next <= MAX_GENERATION { next.checked_add(1) } else { None }
        })
        .ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct WakeToken(u64);

impl WakeToken {
    fn reserve() -> Option<Self> {
        // A generation is never reused, even if a slot is refused or retired.
        // On token exhaustion refuse registration rather than wrapping.
        let generation = reserve_generation(&NEXT_GENERATION)?;
        for (index, slot) in READY_SLOTS.iter().enumerate() {
            let token = Self((generation << SLOT_BITS) | index as u64);
            if slot.compare_exchange(0, token.0 | READY, Ordering::AcqRel, Ordering::Relaxed).is_ok() {
                return Some(token);
            }
        }
        None
    }

    pub(super) fn slot_index(self) -> usize {
        (self.0 & SLOT_MASK) as usize
    }

    fn slot(self) -> &'static AtomicU64 {
        // Only constructed from reserve or a raw Waker created by this module.
        &READY_SLOTS[self.slot_index()]
    }

    pub(super) fn is_ready(self) -> bool {
        self.slot().load(Ordering::Acquire) == (self.0 | READY)
    }

    fn take_ready(self) -> bool {
        self.slot().compare_exchange(self.0 | READY, self.0, Ordering::AcqRel, Ordering::Acquire).is_ok()
    }

    fn wake(self) {
        // Already ready and retired generations are both harmless failures.
        // No queue overflow, spin, allocation, or lock in the IRQ path.
        if let Some(slot) = READY_SLOTS.get((self.0 & SLOT_MASK) as usize) {
            let _ = slot.compare_exchange(self.0, self.0 | READY, Ordering::AcqRel, Ordering::Acquire);
        }
    }

    fn retire(self) {
        // The only owner calls this on completion or Executor drop, in task
        // context. A stale wake can no longer match the zero or a new token.
        self.slot().store(0, Ordering::Release);
    }

    fn waker(self) -> Waker {
        // SAFETY: the RawWaker carries an opaque non-dereferenced number;
        // every callback below accesses only permanent thread-safe atomics.
        // This kernel targets x86_64, so usize preserves all token bits.
        unsafe { Waker::from_raw(RawWaker::new(self.0 as usize as *const (), &TASK_WAKER_VTABLE)) }
    }
}

unsafe fn clone_token(data: *const ()) -> RawWaker {
    RawWaker::new(data, &TASK_WAKER_VTABLE)
}

unsafe fn wake_token(data: *const ()) {
    WakeToken(data as usize as u64).wake();
}

unsafe fn drop_token(_: *const ()) {
    // No object is owned by a Waker, so no heap can be freed in IRQ.
}

static TASK_WAKER_VTABLE: RawWakerVTable =
    RawWakerVTable::new(clone_token, wake_token, wake_token, drop_token);

struct ActiveTask {
    task: Task,
    token: WakeToken,
    waker: Waker,
}

impl Drop for ActiveTask {
    fn drop(&mut self) {
        // Retire before dropping the Future, which may own more Wakers.
        stats::unregister(self.token);
        self.token.retire();
    }
}

pub struct Executor {
    tasks: BTreeMap<TaskId, ActiveTask>,
}

impl Executor {
    pub fn new() -> Self {
        Self { tasks: BTreeMap::new() }
    }

    /// Returns false if capacity is exhausted or the id is already active.
    /// No existing task or notification is changed on refusal.
    pub fn spawn(&mut self, task: Task) -> bool {
        if self.tasks.len() >= MAX_TASKS || self.tasks.contains_key(&task.id) {
            return false;
        }
        let Some(token) = WakeToken::reserve() else {
            return false;
        };
        let waker = token.waker();
        stats::register(token, task.id, task.name);
        self.tasks.insert(task.id, ActiveTask { task, token, waker });
        true
    }

    /// A mandatory startup task must be registered before the executor runs.
    pub fn spawn_required(&mut self, task: Task) {
        let name = task.name;
        if !self.spawn(task) {
            crate::fatal_diagnostic(format_args!("TASK STARTUP FAILED: {}\n", name));
        }
    }

    pub fn run(&mut self) -> ! {
        loop {
            timer::service_due();
            self.run_ready_tasks();
            self.sleep_if_idle();
        }
    }

    fn run_ready_tasks(&mut self) {
        // Fair bounded pass over the live tasks; each can be polled at most
        // once per pass (including a self-wake). A task never holds a lock
        // or has interrupts masked while polling its Future.
        self.tasks.retain(|_, entry| {
            if !entry.token.take_ready() {
                return true;
            }
            // Clear readiness *before* polling: a wake during the poll sets
            // it again for the next pass. Removal retires that token even
            // if the Future woke itself immediately before returning Ready.
            let mut context = Context::from_waker(&entry.waker);
            stats::begin_poll(entry.token);
            match entry.task.poll(&mut context) {
                Poll::Ready(()) => false,
                Poll::Pending => {
                    stats::pending(entry.token);
                    true
                }
            }
        });
    }

    fn is_idle(&self) -> bool {
        !self.tasks.values().any(|entry| entry.token.is_ready())
    }

    fn sleep_if_idle(&self) {
        use x86_64::instructions::interrupts::{self, enable_and_hlt};

        interrupts::disable();
        // IRQ0 may have advanced ticks after the last service. Do not
        // sleep over an already due registration; the next pass services it.
        if self.is_idle() && !timer::due_now() {
            enable_and_hlt();
        } else {
            interrupts::enable();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{rc::Rc, vec::Vec};
    use core::{cell::{Cell, RefCell}, future::poll_fn};

    fn ready_count(executor: &Executor) -> usize {
        executor.tasks.values().filter(|task| task.token.is_ready()).count()
    }

    #[test_case]
    fn repeated_wakes_schedule_one_poll() {
        let polls = Rc::new(Cell::new(0));
        let saved = Rc::new(RefCell::new(None::<Waker>));
        let mut executor = Executor::new();
        assert!(executor.spawn(Task::new(poll_fn({
            let polls = polls.clone();
            let saved = saved.clone();
            move |cx| {
                polls.set(polls.get() + 1);
                *saved.borrow_mut() = Some(cx.waker().clone());
                Poll::Pending
            }
        }))));
        executor.run_ready_tasks();
        assert_eq!(polls.get(), 1);
        assert!(executor.is_idle());
        let waker = saved.borrow().as_ref().unwrap().clone();
        for _ in 0..1000 {
            waker.wake_by_ref();
        }
        assert_eq!(ready_count(&executor), 1);
        executor.run_ready_tasks();
        assert_eq!(polls.get(), 2);
        executor.run_ready_tasks();
        assert_eq!(polls.get(), 2);
        waker.wake_by_ref();
        executor.run_ready_tasks();
        assert_eq!(polls.get(), 3);
    }

    #[test_case]
    fn self_wake_does_not_starve_other_task_or_extend_pass() {
        let first = Rc::new(Cell::new(0));
        let second = Rc::new(Cell::new(0));
        let mut executor = Executor::new();
        assert!(executor.spawn(Task::new(poll_fn({
            let first = first.clone();
            move |cx| {
                first.set(first.get() + 1);
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        }))));
        assert!(executor.spawn(Task::new(poll_fn({
            let second = second.clone();
            move |_| {
                second.set(second.get() + 1);
                Poll::Ready(())
            }
        }))));
        for expected in 1..=4 {
            executor.run_ready_tasks();
            assert_eq!(first.get(), expected);
            assert_eq!(second.get(), 1);
            assert_eq!(ready_count(&executor), 1);
            assert_eq!(executor.tasks.len(), 1);
        }
    }

    #[test_case]
    fn full_queue_refusal_completed_self_wake_and_stale_slot_reuse() {
        let polls = Rc::new(RefCell::new([0usize; MAX_TASKS]));
        let saved = Rc::new(RefCell::new(Vec::<Waker>::with_capacity(MAX_TASKS)));
        let refused = Rc::new(Cell::new(false));
        let mut executor = Executor::new();

        for index in 0..MAX_TASKS {
            assert!(executor.spawn(Task::new(poll_fn({
                let polls = polls.clone();
                let saved = saved.clone();
                move |cx| {
                    let mut counts = polls.borrow_mut();
                    counts[index] += 1;
                    if counts[index] == 1 {
                        saved.borrow_mut().push(cx.waker().clone());
                    }
                    if index == 0 && counts[index] == 2 {
                        // Retire this already-ready notification on completion,
                        // even though all other slots are still occupied.
                        cx.waker().wake_by_ref();
                        Poll::Ready(())
                    } else {
                        Poll::Pending
                    }
                }
            }))));
        }
        assert_eq!(ready_count(&executor), MAX_TASKS);
        executor.run_ready_tasks();
        assert_eq!(*polls.borrow(), [1; MAX_TASKS]);
        assert!(executor.is_idle());

        for waker in saved.borrow().iter() {
            waker.wake_by_ref();
        }
        assert_eq!(ready_count(&executor), MAX_TASKS);
        assert!(!executor.spawn(Task::new(poll_fn({
            let refused = refused.clone();
            move |_| {
                refused.set(true);
                Poll::Ready(())
            }
        }))));
        assert_eq!(executor.tasks.len(), MAX_TASKS);
        assert_eq!(ready_count(&executor), MAX_TASKS);
        let old_token = executor.tasks.values().next().unwrap().token;
        let stale = saved.borrow()[0].clone();
        executor.run_ready_tasks();
        assert!(!refused.get());
        assert_eq!(*polls.borrow(), [2; MAX_TASKS]);
        assert_eq!(executor.tasks.len(), MAX_TASKS - 1);
        assert!(executor.is_idle());

        for _ in 0..1000 {
            stale.wake_by_ref();
        }
        assert!(executor.is_idle());

        let replacement = Rc::new(Cell::new(0));
        assert!(executor.spawn(Task::new(poll_fn({
            let replacement = replacement.clone();
            move |_| {
                replacement.set(replacement.get() + 1);
                Poll::Pending
            }
        }))));
        let new_task = executor.tasks.values().last().unwrap();
        assert_eq!(old_token.0 & SLOT_MASK, new_task.token.0 & SLOT_MASK);
        assert_ne!(old_token.0, new_task.token.0);
        assert!(!stale.will_wake(&new_task.waker));
        executor.run_ready_tasks();
        assert_eq!(replacement.get(), 1);
        for _ in 0..1000 {
            stale.wake_by_ref();
        }
        // The consuming wake and drop path are also safe after reuse.
        stale.clone().wake();
        drop(stale);
        assert!(executor.is_idle());
        executor.run_ready_tasks();
        assert_eq!(replacement.get(), 1);
        assert_eq!(*polls.borrow(), [2; MAX_TASKS]);
    }

    #[test_case]
    fn duplicate_id_and_executor_drop_do_not_lose_or_reactivate_tasks() {
        let polls = Rc::new(Cell::new(0));
        let mut executor = Executor::new();
        let task = Task::new(poll_fn({
            let polls = polls.clone();
            move |_| {
                polls.set(polls.get() + 1);
                Poll::Pending
            }
        }));
        let original_id = task.id;
        assert!(executor.spawn(task));
        let mut duplicate = Task::new(async { panic!("duplicate Future was polled") });
        duplicate.id = original_id;
        assert!(!executor.spawn(duplicate));
        assert_eq!(ready_count(&executor), 1);
        let stale = executor.tasks.get(&original_id).unwrap().waker.clone();
        let old_token = executor.tasks.get(&original_id).unwrap().token;
        executor.run_ready_tasks();
        assert_eq!(polls.get(), 1);
        drop(executor);
        stale.wake_by_ref();

        let mut other = Executor::new();
        assert!(other.spawn(Task::new(poll_fn({
            let polls = polls.clone();
            move |_| {
                polls.set(polls.get() + 1);
                Poll::Pending
            }
        }))));
        let new_token = other.tasks.values().next().unwrap().token;
        assert_eq!(old_token.0 & SLOT_MASK, new_token.0 & SLOT_MASK);
        assert_ne!(old_token.0, new_token.0);
        other.run_ready_tasks();
        assert_eq!(polls.get(), 2);
        stale.wake();
        assert!(other.is_idle());
        other.run_ready_tasks();
        assert_eq!(polls.get(), 2);
    }
}

#[cfg(test)]
mod stat_tests {
    use super::*;
    use crate::task::stats::{self, TaskSnapshot, TaskSnapshots, TaskState};
    use alloc::rc::Rc;
    use core::{cell::{Cell, RefCell}, future::poll_fn};

    fn by_id(snapshot: &TaskSnapshots, id: TaskId) -> TaskSnapshot {
        snapshot.iter().find(|row| row.id == id).copied().unwrap()
    }

    #[test_case]
    fn named_tasks_report_actual_poll_state_and_immutable_snapshots() {
        assert!(stats::snapshot().is_empty());
        let a_id = Rc::new(Cell::new(None::<TaskId>));
        let b_id = Rc::new(Cell::new(None::<TaskId>));
        let a_polls = Rc::new(Cell::new(0u64));
        let b_polls = Rc::new(Cell::new(0u64));
        let saved_a = Rc::new(RefCell::new(None::<Waker>));

        let a = Task::named("same", poll_fn({
            let id = a_id.clone();
            let polls = a_polls.clone();
            let saved = saved_a.clone();
            move |cx| {
                let current = polls.get() + 1;
                polls.set(current);
                let before = stats::snapshot();
                let row = by_id(&before, id.get().unwrap());
                assert_eq!(row.name, "same");
                assert_eq!(row.state, TaskState::Running);
                assert_eq!(row.polls, current);
                assert_eq!(before, stats::snapshot());
                *saved.borrow_mut() = Some(cx.waker().clone());
                if current >= 2 {
                    cx.waker().wake_by_ref();
                    // Self-wake during poll must not mislabel Running as Ready.
                    assert_eq!(by_id(&stats::snapshot(), id.get().unwrap()).state, TaskState::Running);
                }
                if current == 3 { Poll::Ready(()) } else { Poll::Pending }
            }
        }));
        let b = Task::named("same", poll_fn({
            let id = b_id.clone();
            let polls = b_polls.clone();
            move |_| {
                let current = polls.get() + 1;
                polls.set(current);
                let row = by_id(&stats::snapshot(), id.get().unwrap());
                assert_eq!(row.state, TaskState::Running);
                assert_eq!(row.polls, current);
                Poll::Pending
            }
        }));
        a_id.set(Some(a.id));
        b_id.set(Some(b.id));
        let ai = a.id;
        let bi = b.id;
        assert_ne!(ai.as_u64(), bi.as_u64());
        let mut executor = Executor::new();
        assert!(executor.spawn(a));
        assert!(executor.spawn(b));
        let initial = stats::snapshot();
        assert_eq!(initial.len(), 2);
        for id in [ai, bi] {
            let row = by_id(&initial, id);
            assert_eq!(row.name, "same");
            assert_eq!(row.state, TaskState::Ready);
            assert_eq!(row.polls, 0);
        }

        executor.run_ready_tasks();
        let waiting = stats::snapshot();
        for id in [ai, bi] {
            let row = by_id(&waiting, id);
            assert_eq!(row.state, TaskState::Waiting);
            assert_eq!(row.polls, 1);
            // The original copy retains its pre-poll state.
            assert_eq!(by_id(&initial, id).state, TaskState::Ready);
            assert_eq!(by_id(&initial, id).polls, 0);
        }
        assert_eq!(waiting, stats::snapshot());
        let stale = saved_a.borrow().as_ref().unwrap().clone();
        stale.wake_by_ref();
        assert_eq!(by_id(&stats::snapshot(), ai).state, TaskState::Ready);
        assert_eq!(by_id(&stats::snapshot(), ai).polls, 1);
        assert_eq!(by_id(&stats::snapshot(), bi).state, TaskState::Waiting);
        executor.run_ready_tasks();
        assert_eq!(by_id(&stats::snapshot(), ai).state, TaskState::Ready);
        assert_eq!(by_id(&stats::snapshot(), ai).polls, 2);
        executor.run_ready_tasks();
        assert_eq!(a_polls.get(), 3);
        assert_eq!(b_polls.get(), 1);
        assert!(stats::snapshot().iter().all(|row| row.id != ai));
        assert_eq!(by_id(&stats::snapshot(), bi).polls, 1);

        let c = Task::new(poll_fn(|_| Poll::Pending));
        let ci = c.id;
        assert!(executor.spawn(c));
        assert_ne!(ci, ai);
        executor.run_ready_tasks();
        let before_stale_wake = stats::snapshot();
        assert_eq!(by_id(&before_stale_wake, ci).state, TaskState::Waiting);
        assert_eq!(by_id(&before_stale_wake, ci).polls, 1);
        stale.wake();
        assert_eq!(before_stale_wake, stats::snapshot());
        executor.run_ready_tasks();
        assert_eq!(before_stale_wake, stats::snapshot());
        drop(executor);
        assert!(stats::snapshot().is_empty());
        assert_eq!(before_stale_wake.len(), 2);
    }

    #[test_case]
    fn snapshot_capacity_and_rejected_tasks_match_live_slots() {
        assert!(stats::snapshot().is_empty());
        let mut executor = Executor::new();
        for _ in 0..MAX_TASKS {
            assert!(executor.spawn(Task::new(poll_fn(|_| Poll::Pending))));
        }
        let full = stats::snapshot();
        assert_eq!(full.len(), MAX_TASKS);
        assert!(full.iter().all(|row| row.name == "task" && row.state == TaskState::Ready && row.polls == 0));
        for (index, row) in full.iter().enumerate() {
            assert!(full.iter().skip(index + 1).all(|other| other.id != row.id));
        }
        let rejected = Task::named("rejected", async {});
        let rejected_id = rejected.id;
        assert!(!executor.spawn(rejected));
        assert_eq!(full, stats::snapshot());
        let mut other = Executor::new();
        assert!(!other.spawn(Task::named("other", async {})));
        assert_eq!(full, stats::snapshot());
        executor.run_ready_tasks();
        let waiting = stats::snapshot();
        assert_eq!(waiting.len(), MAX_TASKS);
        assert!(waiting.iter().all(|row| row.id != rejected_id && row.state == TaskState::Waiting && row.polls == 1));
        assert!(full.iter().all(|row| row.state == TaskState::Ready && row.polls == 0));
        drop(executor);
        assert!(stats::snapshot().is_empty());
        assert_eq!(waiting.len(), MAX_TASKS);
    }
}

#[cfg(test)]
mod timer_tests {
    use super::*;
    use crate::task::timer::{self, Timer, WaitError};
    use alloc::{boxed::Box, rc::Rc, sync::Arc, task::Wake};
    use core::{cell::Cell, future::{Future, poll_fn}, sync::atomic::{AtomicUsize, Ordering}};

    struct Witness(AtomicUsize);
    impl Wake for Witness {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn witness() -> (Arc<Witness>, Waker) {
        let count = Arc::new(Witness(AtomicUsize::new(0)));
        (count.clone(), Waker::from(count))
    }

    #[test_case]
    fn fake_deadline_re_register_and_service_only_once() {
        let timer = Timer::new();
        let now = Cell::new(100u64);
        let (old_count, old) = witness();
        let (new_count, new) = witness();
        let mut future = Box::pin(timer.wait(103, || now.get()));
        assert_eq!(future.as_mut().poll(&mut Context::from_waker(&old)), Poll::Pending);
        for tick in [100, 101, 102] {
            now.set(tick);
            assert!(!timer.due_at(tick));
            assert!(!timer.service_at(tick));
        }
        assert_eq!(future.as_mut().poll(&mut Context::from_waker(&new)), Poll::Pending);
        assert_eq!(future.as_mut().poll(&mut Context::from_waker(&new)), Poll::Pending);
        assert_eq!(old_count.0.load(Ordering::Relaxed), 0);
        assert_eq!(new_count.0.load(Ordering::Relaxed), 0);
        now.set(103);
        assert!(timer.due_at(now.get()));
        assert!(timer.service_at(now.get()));
        assert!(!timer.service_at(now.get()));
        now.set(104);
        assert!(!timer.service_at(now.get()));
        assert_eq!(old_count.0.load(Ordering::Relaxed), 0);
        assert_eq!(new_count.0.load(Ordering::Relaxed), 1);
        assert_eq!(future.as_mut().poll(&mut Context::from_waker(&new)), Poll::Ready(Ok(())));
        assert_eq!(future.as_mut().poll(&mut Context::from_waker(&new)), Poll::Ready(Ok(())));

        for deadline in [103, 104] {
            let mut due = Box::pin(timer.wait(deadline, || now.get()));
            assert_eq!(due.as_mut().poll(&mut Context::from_waker(&new)), Poll::Ready(Ok(())));
            assert!(!timer.service_at(now.get()));
        }
    }

    #[test_case]
    fn fake_wrap_busy_cancel_and_stale_owner() {
        let timer = Timer::new();
        let now = Cell::new(u64::MAX - 1);
        let (first_count, first_waker) = witness();
        let (second_count, second_waker) = witness();
        let mut first = Box::pin(timer.wait(1, || now.get()));
        let mut second = Box::pin(timer.wait(2, || now.get()));
        assert_eq!(first.as_mut().poll(&mut Context::from_waker(&first_waker)), Poll::Pending);
        assert_eq!(second.as_mut().poll(&mut Context::from_waker(&second_waker)), Poll::Ready(Err(WaitError::Busy)));
        for tick in [u64::MAX - 1, u64::MAX, 0] {
            now.set(tick);
            assert!(!timer.due_at(tick));
            assert!(!timer.service_at(tick));
        }
        now.set(1);
        assert!(timer.service_at(1));
        assert_eq!(first_count.0.load(Ordering::Relaxed), 1);
        assert_eq!(second_count.0.load(Ordering::Relaxed), 0);

        let mut next = Box::pin(timer.wait(4, || now.get()));
        assert_eq!(next.as_mut().poll(&mut Context::from_waker(&second_waker)), Poll::Pending);
        // Both the completed old registration and a refused waiter own
        // different tokens; neither destructor may cancel the new waiter.
        assert_eq!(first.as_mut().poll(&mut Context::from_waker(&first_waker)), Poll::Ready(Ok(())));
        drop(first);
        drop(second);
        now.set(3);
        assert!(!timer.service_at(now.get()));
        now.set(4);
        assert!(timer.service_at(now.get()));
        assert_eq!(second_count.0.load(Ordering::Relaxed), 1);
        assert_eq!(next.as_mut().poll(&mut Context::from_waker(&second_waker)), Poll::Ready(Ok(())));

        let mut canceled = Box::pin(timer.wait(9, || now.get()));
        assert_eq!(canceled.as_mut().poll(&mut Context::from_waker(&first_waker)), Poll::Pending);
        drop(canceled);
        assert!(!timer.due_at(9));
        assert!(!timer.service_at(9));
        let mut replacement = Box::pin(timer.wait(9, || now.get()));
        assert_eq!(replacement.as_mut().poll(&mut Context::from_waker(&second_waker)), Poll::Pending);
        assert!(timer.service_at(10));
        assert!(!timer.service_at(11));
        assert_eq!(first_count.0.load(Ordering::Relaxed), 1);
        assert_eq!(second_count.0.load(Ordering::Relaxed), 2);
    }

    #[test_case]
    fn deadline_crossing_between_check_and_registration_resolves_same_poll() {
        let timer = Timer::new();
        let reads = Cell::new(0);
        let (count, waker) = witness();
        let mut future = Box::pin(timer.wait(501, || {
            let count = reads.get();
            reads.set(count + 1);
            if count == 0 { 500 } else { 501 }
        }));
        assert_eq!(future.as_mut().poll(&mut Context::from_waker(&waker)), Poll::Ready(Ok(())));
        assert_eq!(reads.get(), 2);
        assert!(!timer.due_at(501));
        assert!(!timer.service_at(501));
        assert_eq!(count.0.load(Ordering::Relaxed), 0);
    }

    #[test_case]
    fn fake_ticks_do_not_poll_waiting_executor_task() {
        let manager = Rc::new(Timer::new());
        let now = Rc::new(Cell::new(100u64));
        let done = Rc::new(Cell::new(false));
        let neighbor_polls = Rc::new(Cell::new(0));
        let mut executor = Executor::new();
        assert!(executor.spawn(Task::named("mock-timer", {
            let manager = manager.clone();
            let now = now.clone();
            let done = done.clone();
            async move {
                assert_eq!(manager.wait(105, || now.get()).await, Ok(()));
                let snap = stats::snapshot();
                let row = snap.iter().find(|row| row.name == "mock-timer").unwrap();
                assert_eq!(row.state, stats::TaskState::Running);
                assert_eq!(row.polls, 2);
                done.set(true);
            }
        })));
        assert!(executor.spawn(Task::named("mock-neighbor", poll_fn({
            let polls = neighbor_polls.clone();
            move |_| {
                polls.set(polls.get() + 1);
                Poll::Pending
            }
        }))));
        executor.run_ready_tasks();
        for tick in 101..=104 {
            now.set(tick);
            assert!(!manager.service_at(tick));
            executor.run_ready_tasks();
            let snap = stats::snapshot();
            let row = snap.iter().find(|row| row.name == "mock-timer").unwrap();
            assert_eq!(row.polls, 1);
            assert_eq!(row.state, stats::TaskState::Waiting);
        }
        now.set(105);
        assert!(manager.service_at(105));
        assert!(!manager.service_at(106));
        executor.run_ready_tasks();
        assert!(done.get());
        assert_eq!(neighbor_polls.get(), 1);
        assert!(stats::snapshot().iter().all(|row| row.name != "mock-timer"));
    }

    #[test_case]
    fn real_irq_ticks_wake_executor_after_hlt_without_polling_each_tick() {
        let mut executor = Executor::new();
        let done = Rc::new(Cell::new(false));
        let neighbor_polls = Rc::new(Cell::new(0));
        let start = crate::interrupts::ticks();
        let delay = timer::TICKS_PER_SECOND;
        assert_eq!(delay, 19);
        let deadline = start.wrapping_add(delay);
        assert!(executor.spawn(Task::named("irq-timer", {
            let done = done.clone();
            async move {
                assert_eq!(timer::wait_until(deadline).await, Ok(()));
                assert!(timer::deadline_reached(crate::interrupts::ticks(), deadline));
                let snap = stats::snapshot();
                let row = snap.iter().find(|row| row.name == "irq-timer").unwrap();
                assert_eq!(row.state, stats::TaskState::Running);
                assert_eq!(row.polls, 2);
                done.set(true);
            }
        })));
        assert!(executor.spawn(Task::named("irq-neighbor", poll_fn({
            let polls = neighbor_polls.clone();
            move |_| {
                polls.set(polls.get() + 1);
                Poll::Pending
            }
        }))));
        executor.run_ready_tasks();
        assert!(!done.get());
        let mut tick_sleeps = 0;
        for _ in 0..128 {
            if done.get() { break; }
            let snap = stats::snapshot();
            let row = snap.iter().find(|row| row.name == "irq-timer").unwrap();
            assert_eq!(row.polls, 1);
            let before = crate::interrupts::ticks();
            executor.sleep_if_idle();
            if crate::interrupts::ticks() != before {
                tick_sleeps += 1;
            }
            timer::service_due();
            executor.run_ready_tasks();
        }
        assert!(done.get());
        assert!(tick_sleeps >= 1);
        assert_eq!(neighbor_polls.get(), 1);
        assert!(!timer::service_due());
        assert!(stats::snapshot().iter().all(|row| row.name != "irq-timer"));
    }

    #[test_case]
    fn real_timer_and_genuine_scancode_ready_before_one_pass_duplicate_wakes_coalesce() {
        use crate::task::keyboard::{self, ScancodeStream};
        use core::{cell::RefCell, pin::Pin};
        use alloc::vec::Vec;
        use futures_util::stream::Stream;
        use pc_keyboard::{DecodedKey, Keyboard, ScancodeSet1, layouts, HandleControl};

        assert!(stats::snapshot().is_empty());
        // This is the only library test that initializes the production
        // ScancodeStream; key bytes enter through the real IRQ-facing queue.
        let mut input = ScancodeStream::new();
        let mut decoder = Keyboard::new(ScancodeSet1::new(), layouts::Us104Key, HandleControl::Ignore);
        let letters = Rc::new(RefCell::new(Vec::new()));
        let raw = Rc::new(Cell::new(0usize));
        let key_saved = Rc::new(RefCell::new(None::<Waker>));
        let timer_saved = Rc::new(RefCell::new(None::<Waker>));
        let key_done = Rc::new(Cell::new(0));
        let timer_done = Rc::new(Cell::new(0));
        let deadline = crate::interrupts::ticks().wrapping_add(timer::TICKS_PER_SECOND);
        let mut executor = Executor::new();

        assert!(executor.spawn(Task::named("regression-keys", {
            let letters = letters.clone();
            let raw = raw.clone();
            let saved = key_saved.clone();
            let done = key_done.clone();
            poll_fn(move |cx| {
                *saved.borrow_mut() = Some(cx.waker().clone());
                loop {
                    match Pin::new(&mut input).poll_next(cx) {
                        Poll::Pending => break,
                        Poll::Ready(Some(byte)) => {
                            raw.set(raw.get() + 1);
                            if let Some(event) = decoder.add_byte(byte).unwrap() {
                                if let Some(DecodedKey::Unicode(ch)) = decoder.process_keyevent(event) {
                                    letters.borrow_mut().push(ch);
                                }
                            }
                        }
                        Poll::Ready(None) => panic!("PS/2 stream closed"),
                    }
                }
                if raw.get() == 4 {
                    let s = stats::snapshot();
                    let row = s.iter().find(|r| r.name == "regression-keys").unwrap();
                    assert_eq!((row.state, row.polls), (stats::TaskState::Running, 2));
                    done.set(done.get() + 1);
                    Poll::Ready(())
                } else {
                    assert_eq!(raw.get(), 0);
                    Poll::Pending
                }
            })
        })));
        assert!(executor.spawn(Task::named("regression-timer", {
            let saved = timer_saved.clone();
            let done = timer_done.clone();
            async move {
                let mut wait = Box::pin(timer::wait_until(deadline));
                assert_eq!(poll_fn(|cx| {
                    *saved.borrow_mut() = Some(cx.waker().clone());
                    wait.as_mut().poll(cx)
                }).await, Ok(()));
                assert!(timer::deadline_reached(crate::interrupts::ticks(), deadline));
                let s = stats::snapshot();
                let row = s.iter().find(|r| r.name == "regression-timer").unwrap();
                assert_eq!((row.state, row.polls), (stats::TaskState::Running, 2));
                done.set(done.get() + 1);
            }
        })));

        executor.run_ready_tasks();
        assert_eq!(stats::snapshot().len(), 2);
        assert!(stats::snapshot().iter().all(|r| r.state == stats::TaskState::Waiting && r.polls == 1));
        assert!(executor.is_idle());
        let mut sleeps = 0;
        // Real IRQ0 ticks advance, but the Timer and key source stay pending
        // until deliberately made ready before the same executor pass.
        for _ in 0..128 {
            if timer::due_now() { break; }
            let start = crate::interrupts::ticks();
            executor.sleep_if_idle();
            if crate::interrupts::ticks() != start { sleeps += 1; }
            assert!(stats::snapshot().iter().all(|r| r.polls == 1));
        }
        assert!(sleeps > 0 && timer::due_now());
        // Set1 a make, a break, b make, b break. Queue notification and timer
        // service both ready before a single bounded pass.
        for byte in [0x1e, 0x9e, 0x30, 0xb0] { keyboard::add_scancode(byte); }
        assert!(timer::service_due());
        assert!(!timer::service_due());
        assert!(stats::snapshot().iter().all(|r| r.state == stats::TaskState::Ready && r.polls == 1));
        let key_waker = key_saved.borrow().as_ref().unwrap().clone();
        let timer_waker = timer_saved.borrow().as_ref().unwrap().clone();
        for _ in 0..1000 {
            key_waker.wake_by_ref();
            timer_waker.wake_by_ref();
        }
        assert_eq!(executor.tasks.values().filter(|t| t.token.is_ready()).count(), 2);
        executor.run_ready_tasks();
        assert_eq!((key_done.get(), timer_done.get(), raw.get()), (1, 1, 4));
        assert_eq!(letters.borrow().as_slice(), &['a', 'b']);
        assert!(stats::snapshot().is_empty());
        for _ in 0..1000 { key_waker.wake_by_ref(); timer_waker.wake_by_ref(); }
        assert!(!timer::service_due() && executor.is_idle());
        executor.run_ready_tasks();
        assert_eq!((key_done.get(), timer_done.get(), raw.get()), (1, 1, 4));
        assert_eq!(letters.borrow().as_slice(), &['a', 'b']);
    }

    #[test_case]
    fn cancel_pending_executor_timer_restart_reuses_slot_without_stale_wake_or_old_deadline() {
        use core::cell::RefCell;
        fn waiting_task(
            name: &'static str, deadline: u64, manager: Rc<Timer>, now: Rc<Cell<u64>>,
            saved: Rc<RefCell<Option<Waker>>>, completions: Rc<Cell<usize>>,
        ) -> Task {
            Task::named(name, async move {
                let mut wait = Box::pin(manager.wait(deadline, || now.get()));
                assert_eq!(poll_fn(|cx| {
                    *saved.borrow_mut() = Some(cx.waker().clone());
                    wait.as_mut().poll(cx)
                }).await, Ok(()));
                let snapshot = stats::snapshot();
                let row = snapshot.iter().find(|r| r.name == name).unwrap();
                assert_eq!((row.state, row.polls), (stats::TaskState::Running, 2));
                completions.set(completions.get() + 1);
            })
        }

        assert!(stats::snapshot().is_empty());
        let manager = Rc::new(Timer::new());
        let now = Rc::new(Cell::new(100u64));
        let old_saved = Rc::new(RefCell::new(None::<Waker>));
        let old_done = Rc::new(Cell::new(0));
        let mut old = Executor::new();
        let task = waiting_task("cancelled", 105, manager.clone(), now.clone(), old_saved.clone(), old_done.clone());
        let old_id = task.id;
        assert!(old.spawn(task));
        let old_token = old.tasks.get(&old_id).unwrap().token;
        old.run_ready_tasks();
        let s = stats::snapshot();
        let first = s.iter().next().unwrap();
        assert_eq!((first.state, first.polls), (stats::TaskState::Waiting, 1));
        let stale = old_saved.borrow().as_ref().unwrap().clone();
        // Destroy the actual pending Future and its timer registration before
        // the deadline. The old Waker survives to exercise slot generation.
        drop(old);
        assert!(stats::snapshot().is_empty());
        assert!(!manager.due_at(105));
        assert_eq!(old_done.get(), 0);

        let new_saved = Rc::new(RefCell::new(None::<Waker>));
        let new_done = Rc::new(Cell::new(0));
        let mut replacement = Executor::new();
        let task = waiting_task("restarted", 110, manager.clone(), now.clone(), new_saved.clone(), new_done.clone());
        let new_id = task.id;
        assert!(replacement.spawn(task));
        let new_token = replacement.tasks.get(&new_id).unwrap().token;
        assert_ne!(old_id, new_id);
        assert_eq!(old_token.slot_index(), new_token.slot_index());
        assert!(old_token != new_token);
        replacement.run_ready_tasks();
        let pending = stats::snapshot();
        let row = pending.iter().next().unwrap();
        assert_eq!((row.state, row.polls), (stats::TaskState::Waiting, 1));
        for tick in 101..110 {
            now.set(tick);
            for _ in 0..1000 { stale.wake_by_ref(); }
            // In particular tick105 is the cancelled deadline; the new
            // registration must be untouched and no extra poll must occur.
            assert!(!manager.service_at(tick));
            replacement.run_ready_tasks();
            assert_eq!(stats::snapshot(), pending);
        }
        now.set(110);
        assert!(manager.service_at(110));
        assert!(!manager.service_at(110));
        let new_waker = new_saved.borrow().as_ref().unwrap().clone();
        for _ in 0..1000 { stale.wake_by_ref(); new_waker.wake_by_ref(); }
        assert_eq!(replacement.tasks.values().filter(|t| t.token.is_ready()).count(), 1);
        replacement.run_ready_tasks();
        assert_eq!((old_done.get(), new_done.get()), (0, 1));
        assert!(stats::snapshot().is_empty() && replacement.is_idle());
        now.set(111);
        assert!(!manager.service_at(111));
        stale.wake(); new_waker.wake();
        replacement.run_ready_tasks();
        assert_eq!((old_done.get(), new_done.get()), (0, 1));
    }

    #[test_case]
    fn wake_generation_reservation_stops_at_maximum_without_global_mutation() {
        // The helper used by WakeToken::reserve is tested with owned local
        // counters only. Never exhaust or reset NEXT_GENERATION in a test.
        let ordinary = AtomicU64::new(1);
        assert_eq!(reserve_generation(&ordinary), Some(1));
        assert_eq!(ordinary.load(Ordering::Relaxed), 2);
        assert_eq!(reserve_generation(&ordinary), Some(2));
        assert_eq!(ordinary.load(Ordering::Relaxed), 3);

        let boundary = AtomicU64::new(MAX_GENERATION - 1);
        assert_eq!(reserve_generation(&boundary), Some(MAX_GENERATION - 1));
        assert_eq!(boundary.load(Ordering::Relaxed), MAX_GENERATION);
        let last = reserve_generation(&boundary).unwrap();
        assert_eq!(last, MAX_GENERATION);
        assert_eq!(boundary.load(Ordering::Relaxed), MAX_GENERATION + 1);
        let token = WakeToken((last << SLOT_BITS) | (MAX_TASKS - 1) as u64);
        assert_eq!(token.slot_index(), MAX_TASKS - 1);
        assert_eq!(token.0 >> SLOT_BITS, last);
        assert_eq!(token.0 & READY, 0);
        for _ in 0..4 {
            assert_eq!(reserve_generation(&boundary), None);
            assert_eq!(boundary.load(Ordering::Relaxed), MAX_GENERATION + 1);
        }
        let invalid = AtomicU64::new(u64::MAX);
        assert_eq!(reserve_generation(&invalid), None);
        assert_eq!(invalid.load(Ordering::Relaxed), u64::MAX);
    }

    #[test_case]
    fn required_startup_registers_both_tasks_at_empty_and_capacity_boundary() {
        for occupied in [0, MAX_TASKS - 2] {
            assert!(stats::snapshot().is_empty());
            let mut executor = Executor::new();
            for _ in 0..occupied {
                assert!(executor.spawn(Task::named("capacity-holder", core::future::pending())));
            }

            let desktop_polls = Rc::new(Cell::new(0));
            let desktop = Task::named("desktop", poll_fn({
                let polls = desktop_polls.clone();
                move |_| {
                    polls.set(polls.get() + 1);
                    Poll::Pending
                }
            }));
            let desktop_id = desktop.id;
            let clock_polls = Rc::new(Cell::new(0));
            let clock = Task::named("clock", poll_fn({
                let polls = clock_polls.clone();
                move |_| {
                    polls.set(polls.get() + 1);
                    Poll::Pending
                }
            }));
            let clock_id = clock.id;
            assert_ne!(desktop_id, clock_id);
            executor.spawn_required(desktop);
            executor.spawn_required(clock);

            let ready = stats::snapshot();
            assert_eq!(ready.len(), occupied + 2);
            assert!(ready.iter().all(|row| row.state == stats::TaskState::Ready && row.polls == 0));
            for (id, name) in [(desktop_id, "desktop"), (clock_id, "clock")] {
                assert_eq!(ready.iter().find(|row| row.id == id).unwrap().name, name);
            }
            assert!(!executor.is_idle());
            if occupied + 2 == MAX_TASKS {
                assert!(!executor.spawn(Task::named("overflow", core::future::pending())));
                assert_eq!(stats::snapshot(), ready);
            }

            executor.run_ready_tasks();
            assert_eq!((desktop_polls.get(), clock_polls.get()), (1, 1));
            let waiting = stats::snapshot();
            assert_eq!(waiting.len(), occupied + 2);
            assert!(waiting.iter().all(|row| row.state == stats::TaskState::Waiting && row.polls == 1));
            assert!(executor.is_idle());
            executor.run_ready_tasks();
            assert_eq!(stats::snapshot(), waiting);
            assert_eq!((desktop_polls.get(), clock_polls.get()), (1, 1));
            drop(executor);
            assert!(stats::snapshot().is_empty());
        }
    }
}
