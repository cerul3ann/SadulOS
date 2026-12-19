//! The background clock reads RTC only in ordinary task context and publishes
//! one copy of the latest display value. It never writes the user screen.
use super::timer;
use crate::{interrupts, rtc, uptime};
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

// The PIT's rational period is 18 + 13,534/65,536 ticks per RTC second.
// Keep the exact remainder and carry it between absolute deadlines.
const WHOLE_TICKS: u64 = (uptime::PIT_INPUT_HZ / uptime::RELOAD) as u64;
const TICK_FRACTION: u64 = (uptime::PIT_INPUT_HZ % uptime::RELOAD) as u64;
const DENOMINATOR: u64 = uptime::RELOAD as u64;
const ACQUIRE_TICKS: u64 = timer::TICKS_PER_SECOND + 1;
const EARLY_TICKS: u64 = 4;
const REPHASE_PERIODS: u8 = 64;
const MAX_LATE_TICKS: u64 = 2;

#[derive(Clone, Copy)]
enum Phase {
    Initial,
    Acquire { until: u64 },
    Locked { fraction: u64, remaining: u8 },
    Coarse,
}

pub(super) struct Cadence {
    next: u64,
    phase: Phase,
    last_second: Option<u32>,
    last_read_tick: u64,
}

impl Cadence {
    pub(super) fn new(now: u64) -> Self {
        Self { next: now, phase: Phase::Initial, last_second: None, last_read_tick: now }
    }

    pub(super) fn deadline(&self) -> u64 {
        self.next
    }

    fn acquire(&mut self, now: u64, ticks: u64) {
        self.phase = Phase::Acquire { until: now.wrapping_add(ticks) };
        self.next = now.wrapping_add(1);
    }

    fn coarse(&mut self, now: u64) {
        // A stopped or unavailable RTC still permits a low-rate heartbeat
        // for the desktop, without keeping the clock task ready.
        self.phase = Phase::Coarse;
        self.next = now.wrapping_add(timer::TICKS_PER_SECOND);
    }

    fn advance(deadline: u64, fraction: u64) -> (u64, u64) {
        let sum = fraction + TICK_FRACTION;
        (deadline.wrapping_add(WHOLE_TICKS + sum / DENOMINATOR), sum % DENOMINATOR)
    }

    fn anchor(&mut self, observed: u64) {
        // The actual RTC transition was seen between two close samples.
        // Leave one guard tick so the subsequent read is past the boundary.
        // Starting with denominator-1 implements ceil(k * rational period).
        let (next, fraction) = Self::advance(observed.wrapping_add(1), DENOMINATOR - 1);
        self.next = next;
        self.phase = Phase::Locked { fraction, remaining: REPHASE_PERIODS };
    }

    pub(super) fn refresh_if_due(
        &mut self, bus: &ClockBus, read_ticks: impl Fn() -> u64,
        read_rtc: impl FnOnce() -> Option<rtc::Clock>,
    ) -> bool {
        let before = read_ticks();
        if !timer::deadline_reached(before, self.next) {
            return false;
        }
        let sample = read_rtc();
        let now = read_ticks();
        let second = sample.map(|clock| {
            u32::from(clock.hour) * 3600 + u32::from(clock.minute) * 60 + u32::from(clock.second)
        });
        let same = second == self.last_second;
        let adjacent = match (self.last_second, second) {
            (Some(old), Some(new)) => (old + 1) % 86_400 == new,
            _ => false,
        };
        let close = now.wrapping_sub(self.last_read_tick) <= MAX_LATE_TICKS
            && now.wrapping_sub(before) <= 1;
        let late = now.wrapping_sub(self.next) > MAX_LATE_TICKS;
        let mut publish = true;

        match (self.phase, second) {
            (_, None) => self.coarse(now),
            (Phase::Initial, Some(_)) => self.acquire(now, ACQUIRE_TICKS),
            (Phase::Coarse, Some(_)) => {
                if same { self.coarse(now); }
                else { self.acquire(now, ACQUIRE_TICKS); }
            }
            (Phase::Acquire { until }, Some(_)) => {
                if same {
                    if timer::deadline_reached(now, until) {
                        // Bounded phase search; never sample a frozen RTC at
                        // the PIT rate indefinitely.
                        self.coarse(now);
                    } else {
                        publish = false;
                        self.next = now.wrapping_add(1);
                    }
                } else if adjacent && close {
                    self.anchor(now);
                } else if adjacent && !timer::deadline_reached(now, until) {
                    // A late observation is not a phase measurement. Keep
                    // the original search limit while seeking a transition.
                    self.next = now.wrapping_add(1);
                } else {
                    // Neither late probes nor discontinuities can renew an
                    // active phase search indefinitely.
                    self.coarse(now);
                }
            }
            (Phase::Locked { fraction, remaining }, Some(_)) => {
                if same && !late {
                    publish = false;
                    self.acquire(now, EARLY_TICKS);
                } else if adjacent && !late && remaining > 1 {
                    let (next, fraction) = Self::advance(self.next, fraction);
                    self.next = next;
                    self.phase = Phase::Locked { fraction, remaining: remaining - 1 };
                } else {
                    // Reacquire after a large delay, RTC discontinuity, or
                    // occasional completed run of absolute periods. Periodic
                    // phase measurement bounds gradual RTC/PIT drift.
                    self.acquire(now, ACQUIRE_TICKS);
                }
            }
        }
        if publish {
            bus.publish(sample);
        }
        self.last_second = second;
        self.last_read_tick = now;

        // A wake or rendering-independent publication can cross a tick.
        // Never replay expired periods or return an already due deadline.
        let after = read_ticks();
        if timer::deadline_reached(after, self.next) {
            match self.phase {
                Phase::Acquire { until } => {
                    // Crossing the next probe is not a new acquisition:
                    // retain the elapsed bound, including early retries.
                    if timer::deadline_reached(after, until) {
                        if !publish { bus.publish(sample); }
                        self.coarse(read_ticks());
                    } else {
                        self.next = after.wrapping_add(1);
                    }
                }
                Phase::Coarse => self.coarse(after),
                _ => self.acquire(after, ACQUIRE_TICKS),
            }
        }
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
