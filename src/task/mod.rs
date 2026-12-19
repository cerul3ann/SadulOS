use alloc::boxed::Box;
use core::{
    future::Future,
    pin::Pin,
    sync::atomic::{AtomicU64, Ordering},
    task::{Context, Poll},
};

pub mod clock;
pub mod executor;
pub mod keyboard;
pub mod simple_executor;
pub mod stats;
pub mod timer;

pub struct Task {
    id: TaskId,
    name: &'static str,
    future: Pin<Box<dyn Future<Output = ()>>>,
}

impl Task {
    pub fn new(future: impl Future<Output = ()> + 'static) -> Task {
        Self::named("task", future)
    }

    pub fn named(name: &'static str, future: impl Future<Output = ()> + 'static) -> Task {
        Task {
            id: TaskId::new(),
            name,
            future: Box::pin(future),
        }
    }

    fn poll(&mut self, context: &mut Context) -> Poll<()> {
        self.future.as_mut().poll(context)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TaskId(u64);

impl TaskId {
    pub fn as_u64(self) -> u64 {
        self.0
    }

    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        TaskId(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }
}

#[cfg(test)]
mod clock_tests {
    use super::clock::{Cadence, ClockBus};
    use crate::rtc;
    use alloc::{sync::Arc, task::Wake};
    use core::{cell::Cell, sync::atomic::{AtomicUsize, Ordering}, task::{Context, Poll, Waker}};

    fn sample(hour: u8, minute: u8, second: u8) -> rtc::Clock {
        rtc::Clock { year: 2026, month: 12, day: 28, hour, minute, second }
    }

    struct WakeCount(AtomicUsize);
    impl Wake for WakeCount {
        fn wake(self: Arc<Self>) { self.0.fetch_add(1, Ordering::Relaxed); }
        fn wake_by_ref(self: &Arc<Self>) { self.0.fetch_add(1, Ordering::Relaxed); }
    }

    fn witness() -> (Arc<WakeCount>, Waker) {
        let count = Arc::new(WakeCount(AtomicUsize::new(0)));
        (count.clone(), Waker::from(count))
    }

    #[test_case]
    fn fake_rtc_initial_tick_error_recovery_and_skip_late_periods() {
        let bus = ClockBus::new();
        let now = Cell::new(100u64);
        let reads = Cell::new(0);
        let mut cadence = Cadence::new(now.get());
        let source = || {
            let count = reads.get() + 1;
            reads.set(count);
            match count {
                1 => Some(sample(12, 34, 56)),
                2 => Some(sample(12, 34, 57)),
                3 => None,
                4 => Some(sample(12, 34, 59)),
                _ => Some(sample(13, 0, 3)),
            }
        };
        assert_eq!(bus.snapshot().sequence, 0);
        assert_eq!(bus.snapshot().text, *b"--:--:--");
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(bus.snapshot().sequence, 1);
        assert_eq!(bus.snapshot().text, *b"12:34:56");
        assert!(!cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(reads.get(), 1);
        let period = super::timer::TICKS_PER_SECOND;

        assert_eq!(cadence.deadline(), 101);
        now.set(cadence.deadline());
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(bus.snapshot().sequence, 2);
        assert_eq!(bus.snapshot().text, *b"12:34:57");
        assert_eq!(cadence.deadline(), 102 + period);
        now.set(cadence.deadline());
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(bus.snapshot().sequence, 3);
        assert_eq!(bus.snapshot().text, *b"--:--:--");
        assert_eq!(cadence.deadline(), now.get().wrapping_add(period));
        now.set(cadence.deadline());
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(bus.snapshot().sequence, 4);
        assert_eq!(bus.snapshot().text, *b"12:34:59");

        // Several missed periods produce only the current actual RTC sample.
        now.set(cadence.deadline().wrapping_add(5 * period));
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(reads.get(), 5);
        assert_eq!(bus.snapshot().sequence, 5);
        assert_eq!(bus.snapshot().text, *b"13:00:03");
        assert_eq!(cadence.deadline(), now.get().wrapping_add(period));
        assert!(!cadence.refresh_if_due(&bus, || now.get(), source));
        // The expired phase search fell back to coarse sampling. A repeated
        // value is still a real read and one low-rate desktop heartbeat.
        now.set(cadence.deadline());
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(reads.get(), 6);
        assert_eq!(bus.snapshot().sequence, 6);
        assert_eq!(bus.snapshot().text, *b"13:00:03");
        assert_eq!(cadence.deadline(), now.get().wrapping_add(period));

        // Test a delayed read plus wrap without a catch-up burst.
        let bus2 = ClockBus::new();
        now.set(u64::MAX - 4);
        let mut wrap = Cadence::new(now.get());
        assert!(wrap.refresh_if_due(&bus2, || now.get(), || {
            now.set(now.get().wrapping_add(3 * period));
            Some(sample(0, 0, 0))
        }));
        assert_eq!(bus2.snapshot().sequence, 1);
        assert_eq!(wrap.deadline(), now.get().wrapping_add(1));
        assert!(!wrap.refresh_if_due(&bus2, || now.get(), source));
        now.set(wrap.deadline());
        assert!(wrap.refresh_if_due(&bus2, || now.get(), source));
        assert_eq!(bus2.snapshot().sequence, 2);
    }

    #[test_case]
    fn latest_clock_signal_coalesces_and_registration_rechecks() {
        let bus = ClockBus::new();
        let (count, waker) = witness();
        let mut cx = Context::from_waker(&waker);
        assert_eq!(bus.poll_changed(0, &mut cx), Poll::Pending);
        bus.publish(Some(sample(12, 34, 56)));
        bus.publish(None);
        bus.publish(Some(sample(12, 34, 58)));
        assert_eq!(count.0.load(Ordering::Relaxed), 1);
        let snapshot = match bus.poll_changed(0, &mut cx) {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("latest clock value missing"),
        };
        assert_eq!(snapshot.sequence, 3);
        assert_eq!(snapshot.text, *b"12:34:58");
        assert_eq!(bus.poll_changed(3, &mut cx), Poll::Pending);
        bus.publish(Some(sample(12, 34, 59)));
        assert_eq!(count.0.load(Ordering::Relaxed), 2);
        assert_eq!(snapshot.sequence, 3);
        assert_eq!(snapshot.text, *b"12:34:58");
        assert_eq!(bus.poll_changed(3, &mut cx), Poll::Ready(bus.snapshot()));

        let race = ClockBus::new();
        let (race_count, race_waker) = witness();
        let mut race_cx = Context::from_waker(&race_waker);
        let update = race.poll_changed_with(0, &mut race_cx, || {
            // Publish after the first snapshot but before registration.
            race.publish(None);
        });
        assert_eq!(update, Poll::Ready(race.snapshot()));
        assert_eq!(race.snapshot().sequence, 1);
        assert_eq!(race.snapshot().text, *b"--:--:--");
        assert_eq!(race_count.0.load(Ordering::Relaxed), 0);
        assert_eq!(race.poll_changed(1, &mut race_cx), Poll::Pending);
        race.publish(Some(sample(0, 0, 0)));
        assert_eq!(race_count.0.load(Ordering::Relaxed), 1);
    }
}

#[cfg(test)]
mod cadence_model_tests {
    use super::clock::{Cadence, ClockBus};
    use crate::rtc;
    use super::timer::deadline_reached;

    fn rtc_sample(seconds: u64) -> rtc::Clock {
        // Start five seconds before midnight; compare real displayed HH:MM:SS.
        let seconds = 86_395 + seconds;
        let day = seconds / 86_400;
        let time = seconds % 86_400;
        rtc::Clock {
            year: if day == 0 { 2026 } else { 2027 },
            month: if day == 0 { 12 } else { 1 },
            day: if day == 0 { 31 } else { day as u8 },
            hour: (time / 3600) as u8,
            minute: (time / 60 % 60) as u8,
            second: (time % 60) as u8,
        }
    }

    fn timestamp_text(sample: rtc::Clock) -> [u8; 8] {
        let digit = |n: u8| b'0' + n;
        [digit(sample.hour / 10), digit(sample.hour % 10), b':',
         digit(sample.minute / 10), digit(sample.minute % 10), b':',
         digit(sample.second / 10), digit(sample.second % 10)]
    }

    #[test_case]
    fn clock_cadence_keeps_every_rtc_second_over_long_phases() {
        // Independent RTC model: physical time from the BIOS PIT reload,
        // not from Cadence's chosen intervals or accumulated deadlines.
        const HZ: u64 = 1_193_182;
        const RELOAD: u64 = 65_536;
        const SECONDS: u64 = 900;
        let mut skipped = 0u64;
        let mut repeated = 0u64;
        let mut phases_with_skips = 0u64;
        let mut max_reads = 0u64;
        for phase in 0..=32u64 {
            let start = if phase % 2 == 0 { u64::MAX - 320 } else { 12_345 };
            let phase = phase * (HZ - 1) / 32;
            let bus = ClockBus::new();
            let mut cadence = Cadence::new(start);
            let mut tick = start;
            let mut observed = None;
            let mut sequence = 0u64;
            let mut reads = 0u64;
            let before = skipped;
            let limit = SECONDS * HZ / RELOAD;
            while tick.wrapping_sub(start) <= limit {
                let elapsed = tick.wrapping_sub(start);
                let actual = (elapsed * RELOAD + phase) / HZ;
                let sample = rtc_sample(actual);
                assert!(cadence.refresh_if_due(&bus, || tick, || { reads += 1; Some(sample) }));
                let value = bus.snapshot();
                if value.sequence != sequence {
                    assert_eq!(value.sequence, sequence + 1);
                    assert_eq!(value.text, timestamp_text(sample));
                    if let Some(previous) = observed {
                        if actual == previous { repeated += 1; }
                        else if actual > previous + 1 { skipped += actual - previous - 1; }
                        else { assert_eq!(actual, previous + 1); }
                    } else { assert_eq!(actual, 0); }
                    observed = Some(actual);
                    sequence = value.sequence;
                }
                let next = cadence.deadline();
                assert!(!deadline_reached(tick, next), "due deadline was not advanced");
                assert!(next.wrapping_sub(tick) <= 20);
                tick = next;
            }
            if skipped != before { phases_with_skips += 1; }
            max_reads = max_reads.max(reads);
            assert!(observed.unwrap() >= SECONDS - 2, "clock stopped publishing");
        }
        crate::serial_println!(
            "Clock model: phases=33, 900s each, phases_with_skips={}, skipped={}, repeated={}, max_reads={}",
            phases_with_skips, skipped, repeated, max_reads
        );
        assert_eq!(skipped, 0, "healthy RTC seconds were skipped");
        assert_eq!(repeated, 0, "healthy RTC seconds were published twice");
        // Even periodic short phase acquisition must not become tick-rate polling.
        assert!(max_reads <= 1_500);
    }

    #[test_case]
    fn clock_absolute_deadlines_keep_fraction_through_wrap_and_short_delays() {
        const HZ: u64 = 1_193_182;
        const RELOAD: u64 = 65_536;
        let start = u64::MAX - 12;
        let bus = ClockBus::new();
        let mut cadence = Cadence::new(start);
        assert!(cadence.refresh_if_due(&bus, || start, || Some(rtc_sample(0))));
        let boundary = start.wrapping_add(1);
        assert_eq!(cadence.deadline(), boundary);
        assert!(cadence.refresh_if_due(&bus, || boundary, || Some(rtc_sample(1))));
        let anchor = boundary.wrapping_add(1);
        for period in 1..=64 {
            let expected = anchor.wrapping_add((period * HZ + RELOAD - 1) / RELOAD);
            assert_eq!(cadence.deadline(), expected);
            let delay = if period % 7 == 0 { 2 } else { 0 };
            let now = expected.wrapping_add(delay);
            assert!(cadence.refresh_if_due(&bus, || now, || Some(rtc_sample(period + 1))));
            assert_eq!(bus.snapshot().sequence, period + 2);
            assert_eq!(bus.snapshot().text, timestamp_text(rtc_sample(period + 1)));
            assert!(!deadline_reached(now, cadence.deadline()));
            if period == 64 {
                // A scheduled bounded phase search starts periodically.
                assert_eq!(cadence.deadline(), now.wrapping_add(1));
            }
        }
    }

    #[test_case]
    fn clock_phase_probe_is_bounded_and_frozen_failure_and_recovery_keep_heartbeat() {
        let bus = ClockBus::new();
        let start = u64::MAX - 8;
        let mut cadence = Cadence::new(start);
        let fixed = rtc_sample(0);
        assert!(cadence.refresh_if_due(&bus, || start, || Some(fixed)));
        for elapsed in 1..=20 {
            let tick = start.wrapping_add(elapsed);
            assert_eq!(cadence.deadline(), tick);
            assert!(cadence.refresh_if_due(&bus, || tick, || Some(fixed)));
            assert_eq!(bus.snapshot().sequence, if elapsed < 20 { 1 } else { 2 });
        }
        let mut tick = start.wrapping_add(20);
        for i in 0..3 {
            tick = tick.wrapping_add(19);
            assert_eq!(cadence.deadline(), tick);
            assert!(cadence.refresh_if_due(&bus, || tick, || Some(fixed)));
            assert_eq!(bus.snapshot().sequence, 3 + i);
        }
        for i in 0..2 {
            tick = tick.wrapping_add(19);
            assert_eq!(cadence.deadline(), tick);
            assert!(cadence.refresh_if_due(&bus, || tick, || None));
            assert_eq!(bus.snapshot().sequence, 6 + i);
            assert_eq!(bus.snapshot().text, *b"--:--:--");
        }
        tick = cadence.deadline();
        assert!(cadence.refresh_if_due(&bus, || tick, || Some(rtc_sample(100))));
        assert_eq!(bus.snapshot().sequence, 8);
        tick = tick.wrapping_add(1);
        assert_eq!(cadence.deadline(), tick);
        assert!(cadence.refresh_if_due(&bus, || tick, || Some(rtc_sample(101))));
        assert_eq!(bus.snapshot().sequence, 9);
        tick = cadence.deadline();
        assert!(cadence.refresh_if_due(&bus, || tick, || Some(rtc_sample(101))));
        assert_eq!(bus.snapshot().sequence, 9);
        // Early sample retries only at scheduled ticks, including recovery
        // to an actual adjacent second without a duplicate notification.
        let early = tick;
        for i in 1..=2 {
            tick = early.wrapping_add(i);
            assert_eq!(cadence.deadline(), tick);
            assert!(cadence.refresh_if_due(&bus, || tick, || Some(rtc_sample(101))));
            assert_eq!(bus.snapshot().sequence, 9);
        }
        tick = early.wrapping_add(3);
        assert_eq!(cadence.deadline(), tick);
        assert!(cadence.refresh_if_due(&bus, || tick, || Some(rtc_sample(102))));
        assert_eq!(bus.snapshot().sequence, 10);
        assert_eq!(cadence.deadline(), tick.wrapping_add(20));

        // A second early probe that stays frozen exhausts its own bound.
        let probe = cadence.deadline();
        assert!(cadence.refresh_if_due(&bus, || probe, || Some(rtc_sample(102))));
        for i in 1..=4 {
            tick = probe.wrapping_add(i);
            assert_eq!(cadence.deadline(), tick);
            assert!(cadence.refresh_if_due(&bus, || tick, || Some(rtc_sample(102))));
            assert_eq!(bus.snapshot().sequence, if i < 4 { 10 } else { 11 });
        }
        assert_eq!(cadence.deadline(), tick.wrapping_add(19));

        // A long late observation/read yields the latest value once, never
        // replaying an expired heartbeat or inventing a missing second.
        let now = core::cell::Cell::new(cadence.deadline().wrapping_add(100));
        assert!(cadence.refresh_if_due(&bus, || now.get(), || {
            now.set(now.get().wrapping_add(82));
            Some(rtc_sample(200))
        }));
        assert_eq!(bus.snapshot().sequence, 12);
        assert_eq!(bus.snapshot().text, timestamp_text(rtc_sample(200)));
        assert_eq!(cadence.deadline(), now.get().wrapping_add(1));
        assert!(!cadence.refresh_if_due(&bus, || now.get(), || panic!("read before deadline")));
        // A scheduler delay during acquisition must not be mistaken for an
        // observed transition close to the previous RTC sample.
        now.set(cadence.deadline().wrapping_add(50));
        assert!(cadence.refresh_if_due(&bus, || now.get(), || Some(rtc_sample(201))));
        assert_eq!(bus.snapshot().sequence, 13);
        assert_eq!(cadence.deadline(), now.get().wrapping_add(19));
    }

    #[test_case]
    fn clock_periodic_phase_search_handles_small_rtc_drift_and_read_delays() {
        const HZ: u64 = 1_193_182;
        const RELOAD: u64 = 65_536;
        const LIMIT: u64 = 7200 * HZ / RELOAD;
        let mut max_reads = 0u64;
        for rate in [999_000, 1_001_000] {
            for phase in 0..=8u64 {
                let start = u64::MAX - 100;
                let bus = ClockBus::new();
                let mut cadence = Cadence::new(start);
                let mut observed = None;
                let mut sequence = 0;
                let mut reads = 0;
                while cadence.deadline().wrapping_sub(start) <= LIMIT {
                    let delay = if reads % 149 == 148 { 3 } else { 0 };
                    let now = core::cell::Cell::new(cadence.deadline().wrapping_add(delay));
                    let value = core::cell::Cell::new(0u64);
                    assert!(cadence.refresh_if_due(&bus, || now.get(), || {
                        if reads % 97 == 96 { now.set(now.get().wrapping_add(1)); }
                        let elapsed = now.get().wrapping_sub(start);
                        let actual = (elapsed * RELOAD * rate / 1_000_000 + phase * (HZ - 1) / 8) / HZ;
                        value.set(actual);
                        reads += 1;
                        Some(rtc_sample(actual))
                    }));
                    let snap = bus.snapshot();
                    if snap.sequence != sequence {
                        assert_eq!(snap.sequence, sequence + 1);
                        let actual = value.get();
                        assert_eq!(snap.text, timestamp_text(rtc_sample(actual)));
                        if let Some(previous) = observed { assert_eq!(actual, previous + 1); }
                        observed = Some(actual);
                        sequence = snap.sequence;
                    }
                    assert!(!deadline_reached(now.get(), cadence.deadline()));
                    assert!(cadence.deadline().wrapping_sub(now.get()) <= 20);
                }
                assert!(sequence >= 7_190 && sequence <= 7_210);
                max_reads = max_reads.max(reads);
            }
        }
        crate::serial_println!("Clock drift model: 18 phases/rates x 7200s, max_reads={}", max_reads);
        assert!(max_reads <= 10_800);
    }

    #[test_case]
    fn clock_fine_phase_elapsed_bound_survives_postread_tick_crossings() {
        use core::cell::Cell;
        let start = u64::MAX - 6;
        let bus = ClockBus::new();
        let mut cadence = Cadence::new(start);
        assert!(cadence.refresh_if_due(&bus, || start, || Some(rtc_sample(0))));
        // The third tick observation (after the read/publication) crosses
        // the next scheduled fine probe, repeatedly and through wrap.
        // Expiring the original acquisition window must publish one actual
        // heartbeat and use the fresh tick for the coarse deadline.
        for elapsed in (1..=19).step_by(2) {
            let now = Cell::new(start.wrapping_add(elapsed));
            let calls = Cell::new(0);
            assert_eq!(cadence.deadline(), now.get());
            assert!(cadence.refresh_if_due(&bus, || {
                let call = calls.get() + 1;
                calls.set(call);
                if call >= 3 { now.set(now.get().wrapping_add(1)); }
                now.get()
            }, || Some(rtc_sample(0))));
            assert_eq!(bus.snapshot().sequence, if elapsed < 19 { 1 } else { 2 },
                "fine acquisition must expire even when the next tick crosses after the read");
            let interval = if elapsed < 19 { 1 } else { 19 };
            assert_eq!(cadence.deadline(), now.get().wrapping_add(interval));
        }

        // Exercise the same cross-tick expiration on the shorter early
        // phase search after initial alignment.
        let bus = ClockBus::new();
        let mut cadence = Cadence::new(start);
        assert!(cadence.refresh_if_due(&bus, || start, || Some(rtc_sample(0))));
        let boundary = cadence.deadline();
        assert!(cadence.refresh_if_due(&bus, || boundary, || Some(rtc_sample(1))));
        let early = cadence.deadline();
        assert!(cadence.refresh_if_due(&bus, || early, || Some(rtc_sample(1))));
        for elapsed in [1, 3] {
            let now = Cell::new(early.wrapping_add(elapsed));
            let calls = Cell::new(0);
            assert_eq!(cadence.deadline(), now.get());
            assert!(cadence.refresh_if_due(&bus, || {
                let call = calls.get() + 1;
                calls.set(call);
                if call >= 3 { now.set(now.get().wrapping_add(1)); }
                now.get()
            }, || Some(rtc_sample(1))));
            assert_eq!(bus.snapshot().sequence, if elapsed == 1 { 2 } else { 3 });
            let interval = if elapsed == 1 { 1 } else { 19 };
            assert_eq!(cadence.deadline(), now.get().wrapping_add(interval));
        }

        // Repeated discontinuous RTC samples in late probes also cannot
        // renew the same active fine search indefinitely.
        let bus = ClockBus::new();
        let mut cadence = Cadence::new(start);
        assert!(cadence.refresh_if_due(&bus, || start, || Some(rtc_sample(0))));
        for cycle in 0..3 {
            let late = cadence.deadline().wrapping_add(7);
            assert!(cadence.refresh_if_due(&bus, || late, || Some(rtc_sample(100 + cycle * 20))));
            assert_eq!(cadence.deadline(), late.wrapping_add(19));
            assert_eq!(bus.snapshot().sequence, 2 + cycle * 2);
            let coarse = cadence.deadline();
            assert!(cadence.refresh_if_due(&bus, || coarse, || Some(rtc_sample(110 + cycle * 20))));
            assert_eq!(cadence.deadline(), coarse.wrapping_add(1));
            assert_eq!(bus.snapshot().sequence, 3 + cycle * 2);
        }
    }
}
