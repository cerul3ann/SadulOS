//! The background clock reads RTC only in ordinary task context and publishes
//! one copy of the latest display value. It never writes the user screen.
use super::timer;
use crate::{interrupts, rtc};
use core::{sync::atomic::{AtomicU64, Ordering}, task::{Context, Poll}};
use futures_util::task::AtomicWaker;
use spin::Mutex;

const UNAVAILABLE: [u8; 8] = *b"--:--:--";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockSnapshot {
    pub sequence: u64,
    pub text: [u8; 8],
}

fn display_value(sample: Option<rtc::Clock>) -> [u8; 8] {
    let Some(value) = sample else { return UNAVAILABLE; };
    let mut text = UNAVAILABLE;
    for (index, number) in [(0, value.hour), (3, value.minute), (6, value.second)] {
        text[index] = b'0' + number / 10;
        text[index + 1] = b'0' + number % 10;
    }
    text[2] = b':';
    text[5] = b':';
    text
}

/// One coherent value, one generation, and at most one waiting desktop Waker.
/// The atomic generation is the first field; the value lock pairs it with
/// the eight display bytes. The sequence wraps after u64::MAX.
#[repr(C)]
pub(super) struct ClockBus {
    sequence: AtomicU64,
    value: Mutex<[u8; 8]>,
    waker: AtomicWaker,
}

impl ClockBus {
    pub(super) const fn new() -> Self {
        Self {
            sequence: AtomicU64::new(0),
            value: Mutex::new(UNAVAILABLE),
            waker: AtomicWaker::new(),
        }
    }

    pub(super) fn snapshot(&self) -> ClockSnapshot {
        let value = self.value.lock();
        ClockSnapshot { sequence: self.sequence.load(Ordering::Acquire), text: *value }
    }

    pub(super) fn publish(&self, sample: Option<rtc::Clock>) {
        let text = display_value(sample);
        {
            let mut value = self.value.lock();
            *value = text;
            self.sequence.fetch_add(1, Ordering::Release);
        }
        // Consuming one desktop registration coalesces updates. The value
        // lock has been released before the Waker is called.
        self.waker.wake();
    }

    pub(super) fn poll_changed(&self, seen: u64, cx: &mut Context<'_>) -> Poll<ClockSnapshot> {
        self.poll_changed_with(seen, cx, || {})
    }

    pub(super) fn poll_changed_with(
        &self, seen: u64, cx: &mut Context<'_>, before_register: impl FnOnce(),
    ) -> Poll<ClockSnapshot> {
        let first = self.snapshot();
        if first.sequence != seen {
            let _ = self.waker.take();
            return Poll::Ready(first);
        }
        // The extra observation also covers a publication after the first
        // check but before the desktop registers its own Waker.
        before_register();
        self.waker.register(cx.waker());
        let latest = self.snapshot();
        if latest.sequence != seen {
            let _ = self.waker.take();
            Poll::Ready(latest)
        } else {
            Poll::Pending
        }
    }
}

pub(super) struct Cadence {
    next: u64,
}

impl Cadence {
    pub(super) fn new(now: u64) -> Self {
        Self { next: now }
    }

    pub(super) fn deadline(&self) -> u64 {
        self.next
    }

    pub(super) fn refresh_if_due(
        &mut self, bus: &ClockBus, read_ticks: impl Fn() -> u64,
        read_rtc: impl FnOnce() -> Option<rtc::Clock>,
    ) -> bool {
        if !timer::deadline_reached(read_ticks(), self.next) {
            return false;
        }
        // One actual attempted read, even after multiple elapsed periods.
        // Set the next deadline from a fresh tick after publication, so
        // delay in scheduling or reading RTC cannot cause a catch-up burst.
        bus.publish(read_rtc());
        self.next = read_ticks().wrapping_add(timer::TICKS_PER_SECOND);
        true
    }
}

static CLOCK: ClockBus = ClockBus::new();

pub fn snapshot() -> ClockSnapshot {
    CLOCK.snapshot()
}

pub(super) fn poll_changed(seen: u64, cx: &mut Context<'_>) -> Poll<ClockSnapshot> {
    CLOCK.poll_changed(seen, cx)
}

pub async fn run_clock() {
    let mut cadence = Cadence::new(interrupts::ticks());
    loop {
        cadence.refresh_if_due(&CLOCK, interrupts::ticks, rtc::read);
        // Clock owns the only timer registration in the normal system. An
        // unexpected timer error ends this task rather than spinning/panicking.
        if timer::wait_until(cadence.deadline()).await.is_err() {
            return;
        }
    }
}
