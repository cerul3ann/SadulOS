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

        now.set(100 + period);
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(bus.snapshot().sequence, 2);
        assert_eq!(bus.snapshot().text, *b"12:34:57");
        now.set(100 + 2 * period);
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(bus.snapshot().sequence, 3);
        assert_eq!(bus.snapshot().text, *b"--:--:--");
        now.set(100 + 3 * period);
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(bus.snapshot().sequence, 4);
        assert_eq!(bus.snapshot().text, *b"12:34:59");

        now.set(100 + 8 * period);
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(reads.get(), 5);
        assert_eq!(bus.snapshot().sequence, 5);
        assert_eq!(bus.snapshot().text, *b"13:00:03");
        assert_eq!(cadence.deadline(), now.get().wrapping_add(period));
        assert!(!cadence.refresh_if_due(&bus, || now.get(), source));
        // Even a repeated RTC value is one real attempted sample.
        now.set(cadence.deadline());
        assert!(cadence.refresh_if_due(&bus, || now.get(), source));
        assert_eq!(reads.get(), 6);
        assert_eq!(bus.snapshot().sequence, 6);
        assert_eq!(bus.snapshot().text, *b"13:00:03");

        // Test a delayed read plus wrap without a catch-up burst.
        let bus2 = ClockBus::new();
        now.set(u64::MAX - 4);
        let mut wrap = Cadence::new(now.get());
        assert!(wrap.refresh_if_due(&bus2, || now.get(), || {
            now.set(now.get().wrapping_add(3 * period));
            Some(sample(0, 0, 0))
        }));
        assert_eq!(bus2.snapshot().sequence, 1);
        assert_eq!(wrap.deadline(), now.get().wrapping_add(period));
        assert!(!wrap.refresh_if_due(&bus2, || now.get(), source));
        now.set(wrap.deadline());
        assert!(wrap.refresh_if_due(&bus2, || now.get(), source));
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
