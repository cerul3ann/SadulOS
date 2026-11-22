//! The bounded live-task registry describes only Futures owned by Executor.
//! Wake notifications still update the ready slots atomically; IRQ code never
//! touches this registry. All metadata updates and copies run in task context.
use super::{TaskId, executor::{MAX_TASKS, WakeToken}};
use spin::Mutex;
use x86_64::instructions::interrupts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Ready,
    Running,
    Waiting,
}

impl TaskState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Running => "Running",
            Self::Waiting => "Waiting",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskSnapshot {
    pub id: TaskId,
    pub name: &'static str,
    pub state: TaskState,
    pub polls: u64,
}

/// An owned, bounded copy. Iterating or retaining it does not hold a lock
/// or affect task readiness or the poll counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskSnapshots {
    rows: [Option<TaskSnapshot>; MAX_TASKS],
}

impl TaskSnapshots {
    /// Sort this owned copy even when reused slots are out of ID order.
    /// No registry lock, IRQ mask or allocation is involved.
    pub fn sort_by_id(&mut self) {
        self.rows.sort_unstable_by_key(|row| row.map(|task| task.id));
    }

    pub fn iter(&self) -> impl Iterator<Item = &TaskSnapshot> {
        self.rows.iter().flatten()
    }

    pub fn len(&self) -> usize {
        self.iter().count()
    }

    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }
}

#[derive(Clone, Copy)]
struct LiveTask {
    token: WakeToken,
    id: TaskId,
    name: &'static str,
    polls: u64,
    running: bool,
}

static REGISTRY: Mutex<[Option<LiveTask>; MAX_TASKS]> =
    Mutex::new([None; MAX_TASKS]);

pub(super) fn register(token: WakeToken, id: TaskId, name: &'static str) {
    let mut registry = REGISTRY.lock();
    let slot = &mut registry[token.slot_index()];
    debug_assert!(slot.is_none(), "slot must be retired before reservation");
    *slot = Some(LiveTask { token, id, name, polls: 0, running: false });
}

pub(super) fn begin_poll(token: WakeToken) {
    let mut registry = REGISTRY.lock();
    let slot = &mut registry[token.slot_index()];
    if let Some(task) = slot.as_mut().filter(|task| task.token == token) {
        task.polls = task.polls.saturating_add(1);
        task.running = true;
    }
}

pub(super) fn pending(token: WakeToken) {
    let mut registry = REGISTRY.lock();
    let slot = &mut registry[token.slot_index()];
    if let Some(task) = slot.as_mut().filter(|task| task.token == token) {
        task.running = false;
    }
}

pub(super) fn unregister(token: WakeToken) {
    let mut registry = REGISTRY.lock();
    let slot = &mut registry[token.slot_index()];
    if slot.as_ref().is_some_and(|task| task.token == token) {
        *slot = None;
    }
}

/// Copy the live metadata and actual ready bits as one short, bounded
/// observation on the single core. Interrupts cannot change ready bits
/// during the copy. Neither the registry lock nor the interrupt mask
/// survives the function, and this function is never used in IRQ context.
pub fn snapshot() -> TaskSnapshots {
    interrupts::without_interrupts(|| {
        let registry = REGISTRY.lock();
        let mut rows = [None; MAX_TASKS];
        for (row, entry) in rows.iter_mut().zip(registry.iter()) {
            *row = entry.map(|task| TaskSnapshot {
                id: task.id,
                name: task.name,
                state: if task.running {
                    TaskState::Running
                } else if task.token.is_ready() {
                    TaskState::Ready
                } else {
                    TaskState::Waiting
                },
                polls: task.polls,
            });
        }
        TaskSnapshots { rows }
    })
}
