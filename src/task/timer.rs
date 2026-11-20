//! One deadline registration serviced by the cooperative Executor.
//! IRQ0 only advances the existing tick counter and sends EOI.
use crate::{interrupts, uptime};
use core::{
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
};
use spin::Mutex;

// Ceiling to a whole PIT tick: wait at least roughly one second using
// the same 1,193,182 Hz / 65,536 divider as the existing uptime conversion.
pub const TICKS_PER_SECOND: u64 = uptime::TICKS_PER_SECOND;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitError {
    Busy,
    IdentifierExhausted,
}

/// Absolute wrapping deadlines must be within less than half the u64
/// counter range in either direction of the observation tick.
pub(super) fn deadline_reached(now: u64, deadline: u64) -> bool {
    now.wrapping_sub(deadline) < (1u64 << 63)
}

struct Registration {
    owner: u64,
    deadline: u64,
    waker: Waker,
}

struct State {
    next_owner: Option<u64>,
    waiting: Option<Registration>,
}

pub(super) struct Timer {
    state: Mutex<State>,
}

impl Timer {
    pub(super) const fn new() -> Self {
        Self {
            state: Mutex::new(State { next_owner: Some(0), waiting: None }),
        }
    }

    pub(super) fn wait<F>(&self, deadline: u64, read_ticks: F) -> WaitUntil<'_, F> {
        // A Future owns a stable, never-reused token rather than the identity
        // of a task Waker or its own potentially moved address.
        let owner = {
            let mut state = self.state.lock();
            let owner = state.next_owner;
            state.next_owner = owner.and_then(|id| id.checked_add(1));
            owner
        };
        WaitUntil { timer: self, owner, deadline, read_ticks, result: None }
    }

    fn register(&self, owner: u64, deadline: u64, waker: &Waker) -> Result<(), WaitError> {
        // Clone before locking and drop any abandoned/replaced Waker after
        // unlocking. For the existing Executor this is a numeric RawWaker.
        let mut candidate = waker.clone();
        {
            let mut state = self.state.lock();
            match state.waiting.as_mut() {
                Some(entry) if entry.owner != owner => return Err(WaitError::Busy),
                Some(entry) => {
                    if !entry.waker.will_wake(&candidate) {
                        core::mem::swap(&mut entry.waker, &mut candidate);
                    }
                }
                None => {
                    state.waiting = Some(Registration { owner, deadline, waker: candidate });
                    return Ok(());
                }
            }
        }
        drop(candidate);
        Ok(())
    }

    fn cancel(&self, owner: u64) {
        let removed = {
            let mut state = self.state.lock();
            if state.waiting.as_ref().is_some_and(|entry| entry.owner == owner) {
                state.waiting.take()
            } else {
                None
            }
        };
        drop(removed);
    }

    pub(super) fn due_at(&self, now: u64) -> bool {
        self.state.lock().waiting.as_ref()
            .is_some_and(|entry| deadline_reached(now, entry.deadline))
    }

    pub(super) fn service_at(&self, now: u64) -> bool {
        let ready = {
            let mut state = self.state.lock();
            if state.waiting.as_ref().is_some_and(|entry| deadline_reached(now, entry.deadline)) {
                state.waiting.take()
            } else {
                None
            }
        };
        if let Some(entry) = ready {
            // Exactly one consuming wake, outside the registry lock and IRQ.
            entry.waker.wake();
            true
        } else {
            false
        }
    }
}

pub(super) struct WaitUntil<'a, F> {
    timer: &'a Timer,
    owner: Option<u64>,
    deadline: u64,
    read_ticks: F,
    result: Option<Result<(), WaitError>>,
}

impl<F> WaitUntil<'_, F> {
    fn finish(&mut self, result: Result<(), WaitError>) -> Poll<Result<(), WaitError>> {
        if let Some(owner) = self.owner {
            self.timer.cancel(owner);
        }
        self.result = Some(result);
        Poll::Ready(result)
    }
}

impl<F: Fn() -> u64 + Unpin> Future for WaitUntil<'_, F> {
    type Output = Result<(), WaitError>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        if let Some(result) = this.result {
            return Poll::Ready(result);
        }
        if deadline_reached((this.read_ticks)(), this.deadline) {
            return this.finish(Ok(()));
        }
        let Some(owner) = this.owner else {
            return this.finish(Err(WaitError::IdentifierExhausted));
        };
        if let Err(error) = this.timer.register(owner, this.deadline, cx.waker()) {
            return this.finish(Err(error));
        }
        // IRQ0 may have advanced ticks between the first check and the
        // registration. Resolve an already crossed deadline in this poll.
        // If a tick comes later, Executor service/idle recheck sees it.
        if deadline_reached((this.read_ticks)(), this.deadline) {
            return this.finish(Ok(()));
        }
        Poll::Pending
    }
}

impl<F> Drop for WaitUntil<'_, F> {
    fn drop(&mut self) {
        if let Some(owner) = self.owner {
            self.timer.cancel(owner);
        }
    }
}

static TIMER: Timer = Timer::new();

/// Wait until the absolute wrapping IRQ0 tick deadline. The caller must
/// choose a deadline less than half a u64 counter range away. There is only
/// one pending waiter; a second pending Future returns WaitError::Busy.
pub fn wait_until(deadline: u64) -> impl Future<Output = Result<(), WaitError>> {
    TIMER.wait(deadline, interrupts::ticks)
}

/// Called by Executor before polling its ready tasks, never by IRQ0.
pub(super) fn service_due() -> bool {
    TIMER.service_at(interrupts::ticks())
}

/// Called by Executor with interrupts disabled immediately before idle HLT.
pub(super) fn due_now() -> bool {
    TIMER.due_at(interrupts::ticks())
}
