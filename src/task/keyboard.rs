use super::clock;
use crate::{
    println,
    desktop::{Desktop, MenuKey, Screen},
    shell::{Action, BANNER, EditKey, Shell},
    stats::MemoryStats,
    vga_buffer,
};
use conquer_once::spin::OnceCell;
use core::{
    future::poll_fn,
    pin::Pin,
    task::{Context, Poll},
};
use crossbeam_queue::ArrayQueue;
use futures_util::{
    stream::Stream,
    task::AtomicWaker,
};
use pc_keyboard::{DecodedKey, HandleControl, Keyboard, ScancodeSet1, layouts};

static SCANCODE_QUEUE: OnceCell<ArrayQueue<u8>> = OnceCell::uninit();
static WAKER: AtomicWaker = AtomicWaker::new();

/// Called by the keyboard interrupt handler
///
/// Must not block or allocate.
pub(crate) fn add_scancode(scancode: u8) {
    if let Ok(queue) = SCANCODE_QUEUE.try_get() {
        // No VGA output from IRQ1, including before initialization or on overflow.
        if queue.push(scancode).is_ok() {
            WAKER.wake();
        }
    }
}

pub struct ScancodeStream {
    _private: (),
}

impl ScancodeStream {
    pub fn new() -> Self {
        SCANCODE_QUEUE
            .try_init_once(|| ArrayQueue::new(100))
            .expect("ScancodeStream::new should only be called once");
        ScancodeStream { _private: () }
    }
}

impl Stream for ScancodeStream {
    type Item = u8;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context) -> Poll<Option<u8>> {
        let queue = SCANCODE_QUEUE
            .try_get()
            .expect("scancode queue not initialized");

        // fast path
        if let Some(scancode) = queue.pop() {
            return Poll::Ready(Some(scancode));
        }

        WAKER.register(&cx.waker());
        match queue.pop() {
            Some(scancode) => {
                WAKER.take();
                Poll::Ready(Some(scancode))
            }
            None => Poll::Pending,
        }
    }
}

fn return_to_menu(desktop: &mut Desktop, shell: &mut Shell) {
    if desktop.screen() == Screen::Terminal { shell.cancel_input(); }
    if desktop.navigate(MenuKey::Escape) { desktop.render_menu(); }
}

/// Route by the screen that received the event; never redispatch an opening key.
fn route(key: DecodedKey, desktop: &mut Desktop, shell: &mut Shell) {
    use pc_keyboard::{DecodedKey::{RawKey, Unicode}, KeyCode};
    if matches!(key, Unicode('\x1b') | RawKey(KeyCode::Escape)) {
        return_to_menu(desktop, shell);
        return;
    }
    match desktop.screen() {
        Screen::Menu => {
            let action = match key {
                RawKey(KeyCode::ArrowUp) => MenuKey::Up,
                RawKey(KeyCode::ArrowDown) => MenuKey::Down,
                Unicode('\n' | '\r') => MenuKey::Enter,
                _ => return,
            };
            desktop.navigate(action);
            match desktop.screen() {
                Screen::Menu => desktop.render_menu(),
                Screen::Calculator => desktop.render_calculator(),
                Screen::SystemInfo => desktop.render_system_info(),
                Screen::TaskManager => desktop.render_task_manager(),
                Screen::Terminal => {
                    // Frame drawing never changes the ordinary writer's color.
                    vga_buffer::clear_screen();
                    println!("{}", BANNER);
                    vga_buffer::prompt();
                    shell.redraw();
                }
            }
        }
        Screen::Terminal => {
            match key {
                RawKey(KeyCode::ArrowLeft) => shell.edit(EditKey::Left),
                RawKey(KeyCode::ArrowRight) => shell.edit(EditKey::Right),
                RawKey(KeyCode::ArrowUp) => shell.edit(EditKey::Up),
                RawKey(KeyCode::ArrowDown) => shell.edit(EditKey::Down),
                Unicode('\t') | RawKey(KeyCode::Tab) => shell.edit(EditKey::Tab),
                Unicode(ch) if shell.on_char(ch) == Action::Menu => return_to_menu(desktop, shell),
                _ => {}
            }
        }
        Screen::Calculator => {
            let calculator = desktop.calculator_mut();
            let changed = match key {
                Unicode('\r' | '\n') => { calculator.enter(); true }
                Unicode('\x08') => calculator.backspace(),
                Unicode(ch) if ch.is_ascii() => calculator.push(ch as u8),
                _ => false,
            };
            if changed { desktop.render_calculator(); }
        }
        Screen::SystemInfo => {
            if let Unicode(ch) = key {
                if desktop.refresh_info(ch) { desktop.render_system_info(); }
            }
        }
        Screen::TaskManager => {
            if matches!(key, Unicode('r' | 'R')) {
                desktop.refresh_task_manager();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_keyboard::KeyCode;

    #[test_case]
    fn set1_decodes_arrows_escape_enter_backspace_and_shift_r() {
        let mut kb = Keyboard::new(ScancodeSet1::new(), layouts::Us104Key, HandleControl::Ignore);
        let expected = [
            DecodedKey::RawKey(KeyCode::ArrowUp), DecodedKey::RawKey(KeyCode::ArrowDown),
            DecodedKey::Unicode('\x1b'), DecodedKey::Unicode('\n'),
            DecodedKey::Unicode('\x08'), DecodedKey::Unicode('R'),
        ];
        let bytes = [0xe0,0x48,0xe0,0xc8,0xe0,0x50,0xe0,0xd0,0x01,0x81,
                     0x1c,0x9c,0x0e,0x8e,0x2a,0x13,0x93,0xaa];
        let mut seen = 0;
        for byte in bytes.iter() {
            if let Some(event) = kb.add_byte(*byte).unwrap() {
                if let Some(key) = kb.process_keyevent(event) {
                    if key == DecodedKey::RawKey(KeyCode::LShift) { continue; }
                    assert_eq!(key, expected[seen]);
                    seen += 1;
                }
            }
        }
        assert_eq!(seen, expected.len());
    }

    #[test_case]
    fn ps2_left_inserts_in_middle_instead_of_appending() {
        use DecodedKey::{RawKey, Unicode};
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut d=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        route(Unicode('\n'), &mut d, &mut shell);
        for c in "echo ac".chars() { route(Unicode(c), &mut d, &mut shell); }
        route(RawKey(KeyCode::ArrowLeft), &mut d, &mut shell);
        route(Unicode('b'), &mut d, &mut shell);
        route(Unicode('\n'), &mut d, &mut shell);
        // The bootloader maps the VGA aperture at 0xb8000. Row 23 and columns
        // 0..4 lie inside 80x25; u8 reads need only byte alignment. IRQ0 and
        // IRQ1 do not write VGA, so the checked guest bytes stay stable.
        for (x,expected) in b"abc ".iter().enumerate() {
            let at=(0xb8000+2*(23*80+x)) as *const u8;
            assert_eq!(unsafe { core::ptr::read_volatile(at) }, *expected);
        }
    }

    #[test_case]
    fn one_key_goes_to_one_screen_and_both_escape_forms_return() {
        use DecodedKey::{RawKey, Unicode};
        let memory = MemoryStats { regions: 2, bytes: 3_145_728 };
        let mut d = Desktop::new(memory);
        let mut shell = Shell::new(memory);
        route(RawKey(KeyCode::ArrowDown), &mut d, &mut shell);
        route(Unicode('\n'), &mut d, &mut shell);
        assert_eq!(d.screen(), Screen::Calculator);
        assert_eq!(d.calculator_mut().answer(), None);
        route(Unicode('7'), &mut d, &mut shell);
        route(RawKey(KeyCode::ArrowUp), &mut d, &mut shell);
        assert_eq!(d.calculator_mut().input(), "7");
        route(Unicode('\x08'), &mut d, &mut shell);
        assert_eq!(d.calculator_mut().input(), "");
        route(RawKey(KeyCode::Escape), &mut d, &mut shell);
        assert_eq!(d.screen(), Screen::Menu);
        assert_eq!(d.selected(), Screen::Calculator);
        route(RawKey(KeyCode::ArrowUp), &mut d, &mut shell);
        route(Unicode('\r'), &mut d, &mut shell);
        assert_eq!(d.screen(), Screen::Terminal);
        route(Unicode('x'), &mut d, &mut shell);
        route(Unicode('\x1b'), &mut d, &mut shell);
        assert_eq!(d.screen(), Screen::Menu);
        assert_eq!(d.selected(), Screen::Terminal);
    }
}

// Cap raw bytes in one actual desktop poll, including key-release bytes.
const SCANCODE_BUDGET: usize = 16;

fn poll_scancode_batch<S: Stream<Item = u8> + Unpin>(
    input: &mut S, cx: &mut Context<'_>, mut consume: impl FnMut(u8),
) -> Poll<()> {
    for _ in 0..SCANCODE_BUDGET {
        match Pin::new(&mut *input).poll_next(cx) {
            Poll::Ready(Some(scancode)) => consume(scancode),
            Poll::Ready(None) => return Poll::Ready(()),
            Poll::Pending => return Poll::Pending,
        }
    }
    // More input may remain; yield this entire desktop poll, without
    // discarding bytes or letting a ready inner future reset the budget.
    cx.waker().wake_by_ref();
    Poll::Pending
}


fn poll_desktop_events<S: Stream<Item = u8> + Unpin>(
    desktop: &mut Desktop, latest_clock: &mut clock::ClockSnapshot, input: &mut S,
    cx: &mut Context<'_>,
    mut poll_clock: impl FnMut(u64, &mut Context<'_>) -> Poll<clock::ClockSnapshot>,
    mut consume: impl FnMut(&mut Desktop, u8),
) -> Poll<()> {
    if let Poll::Ready(snapshot) = poll_clock(latest_clock.sequence, cx) {
        *latest_clock = snapshot;
        // Re-arm the notification after consuming the latest value. A second
        // ready result means a publication raced registration; consider it
        // now and self-wake to re-register on the next bounded pass.
        if let Poll::Ready(snapshot) = poll_clock(latest_clock.sequence, cx) {
            *latest_clock = snapshot;
            cx.waker().wake_by_ref();
        }
        desktop.update_clock(latest_clock.text);
    }
    // Both sources are considered in the same actual poll. Clock-only
    // notifications never scroll or redraw the terminal's input line.
    poll_scancode_batch(input, cx, |scancode| consume(desktop, scancode))
}

/// One input task owns the decoder and both persistent states outside IRQ context.
pub async fn run_desktop(memory_stats: MemoryStats) {
    let mut scancodes = ScancodeStream::new();
    vga_buffer::hide_hardware_cursor();
    let mut keyboard = Keyboard::new(
        ScancodeSet1::new(),
        layouts::Us104Key,
        HandleControl::Ignore,
    );

    let mut shell = Shell::new(memory_stats);
    let mut desktop = Desktop::new(memory_stats);
    let mut latest_clock = clock::snapshot();
    desktop.update_clock(latest_clock.text);
    desktop.render_menu();

    poll_fn(|cx| {
        poll_desktop_events(&mut desktop, &mut latest_clock, &mut scancodes, cx,
            clock::poll_changed, |desktop, scancode| {
                if let Ok(Some(key_event)) = keyboard.add_byte(scancode) {
                    if let Some(key) = keyboard.process_keyevent(key_event) {
                        route(key, desktop, &mut shell);
                    }
                }
            })
    }).await;
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    use alloc::{sync::Arc, task::Wake, vec::Vec};
    use core::sync::atomic::{AtomicUsize, Ordering};
    use core::task::Waker;
    use futures_util::stream;

    struct Count(AtomicUsize);
    impl Wake for Count {
        fn wake(self: Arc<Self>) { self.0.fetch_add(1, Ordering::Relaxed); }
        fn wake_by_ref(self: &Arc<Self>) { self.0.fetch_add(1, Ordering::Relaxed); }
    }

    #[test_case]
    fn scancode_budget_bounds_one_poll_and_preserves_order() {
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = Waker::from(count.clone());
        let mut context = Context::from_waker(&waker);
        let mut input = stream::iter(0..(2 * SCANCODE_BUDGET + 1) as u8);
        let mut observed = Vec::new();
        assert_eq!(poll_scancode_batch(&mut input, &mut context, |byte| observed.push(byte)), Poll::Pending);
        assert_eq!(observed.len(), SCANCODE_BUDGET);
        assert_eq!(count.0.load(Ordering::Relaxed), 1);
        assert_eq!(poll_scancode_batch(&mut input, &mut context, |byte| observed.push(byte)), Poll::Pending);
        assert_eq!(observed.len(), 2 * SCANCODE_BUDGET);
        assert_eq!(count.0.load(Ordering::Relaxed), 2);
        assert_eq!(poll_scancode_batch(&mut input, &mut context, |byte| observed.push(byte)), Poll::Ready(()));
        assert_eq!(observed, (0..(2 * SCANCODE_BUDGET + 1) as u8).collect::<Vec<_>>());
        assert_eq!(count.0.load(Ordering::Relaxed), 2);
    }

    #[test_case]
    fn ready_clock_and_scancode_are_processed_in_one_desktop_poll() {
        use super::super::clock::{ClockBus, ClockSnapshot};
        use crate::rtc;
        use futures_util::StreamExt;
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut desktop = Desktop::new(memory);
        desktop.navigate(MenuKey::Down);
        desktop.navigate(MenuKey::Enter);
        desktop.render_calculator();
        let mut shell = Shell::new(memory);
        let mut keyboard = Keyboard::new(ScancodeSet1::new(), layouts::Us104Key, HandleControl::Ignore);
        let bus = ClockBus::new();
        let mut latest: ClockSnapshot = bus.snapshot();
        let mut input = stream::iter([0x02u8, 0x82]).chain(stream::pending());
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = Waker::from(count.clone());
        let mut context = Context::from_waker(&waker);
        bus.publish(Some(rtc::Clock { year: 2026, month: 12, day: 28, hour: 12, minute: 34, second: 56 }));
        assert_eq!(poll_desktop_events(&mut desktop, &mut latest, &mut input, &mut context,
            |seen, cx| bus.poll_changed(seen, cx), |desktop, byte| {
                if let Ok(Some(event)) = keyboard.add_byte(byte) {
                    if let Some(key) = keyboard.process_keyevent(event) {
                        route(key, desktop, &mut shell);
                    }
                }
            }), Poll::Pending);
        assert_eq!(latest.sequence, 1);
        assert_eq!(desktop.calculator_mut().input(), "1");
        {
            let _guard = crate::vga_buffer::WRITER.lock();
            for (i, &byte) in b"12:34:56".iter().enumerate() {
                let addr = (0xb8000 + 2 * (56 + i)) as *const u16;
                assert_eq!(unsafe { core::ptr::read_volatile(addr) }, u16::from_le_bytes([byte, 0x70]));
            }
        }
        bus.publish(None);
        assert_eq!(count.0.load(Ordering::Relaxed), 1);
    }

    #[test_case]
    fn manager_clock_same_text_r_and_escape_route_updates_only_active_window() {
        use super::super::clock::ClockBus;
        use crate::task::{Task, executor::Executor, stats};
        use crate::rtc;
        use futures_util::StreamExt;
        use pc_keyboard::{DecodedKey::{RawKey,Unicode}, KeyCode};
        fn words() -> [u16;2000] {
            let _guard = crate::vga_buffer::WRITER.lock();
            core::array::from_fn(|i| unsafe { core::ptr::read_volatile((0xb8000+2*i) as *const u16) })
        }
        fn has_name(y:usize, name:&[u8]) {
            let frame=words();
            for (i,&byte) in name.iter().enumerate() {
                assert_eq!(frame[y*80+24+i],u16::from_le_bytes([byte,0x70]));
            }
        }
        let memory=MemoryStats { regions: 0, bytes: 0 };
        let mut desktop=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        let mut tasks=Executor::new();
        assert!(tasks.spawn(Task::named("first",core::future::pending())));
        route(RawKey(KeyCode::ArrowUp),&mut desktop,&mut shell);
        route(Unicode('\n'),&mut desktop,&mut shell);
        assert_eq!(desktop.screen(), Screen::TaskManager);
        has_name(8,b"first");
        assert!(tasks.spawn(Task::named("second",core::future::pending())));
        let bus=ClockBus::new();
        let mut latest=bus.snapshot();
        let count=Arc::new(Count(AtomicUsize::new(0)));
        let waker=Waker::from(count);
        let mut context=Context::from_waker(&waker);
        let mut keyboard=Keyboard::new(ScancodeSet1::new(), layouts::Us104Key, HandleControl::Ignore);
        // Same displayed unavailable clock value, a new published sequence.
        bus.publish(None);
        let mut empty=stream::pending::<u8>();
        assert_eq!(poll_desktop_events(&mut desktop,&mut latest,&mut empty,&mut context,
            |seen,cx|bus.poll_changed(seen,cx),|_,_|panic!("no keys")),Poll::Pending);
        assert_eq!(latest.sequence,1);
        has_name(9,b"second");
        assert!(tasks.spawn(Task::named("third",core::future::pending())));
        // A genuine Set1 R and its release refresh without a clock event.
        let mut input=stream::iter([0x13u8,0x93]).chain(stream::pending());
        assert_eq!(poll_desktop_events(&mut desktop,&mut latest,&mut input,&mut context,
            |seen,cx|bus.poll_changed(seen,cx),|desktop,byte|{
                if let Ok(Some(event))=keyboard.add_byte(byte) {
                    if let Some(key)=keyboard.process_keyevent(event){route(key,desktop,&mut shell);}
                }
            }),Poll::Pending);
        has_name(10,b"third");
        let before=stats::snapshot();
        // Both clock and PS/2 Escape ready in the same actual poll.
        bus.publish(Some(rtc::Clock { year:2026,month:12,day:28,hour:12,minute:34,second:56 }));
        let mut escape=stream::iter([0x01u8,0x81]).chain(stream::pending());
        assert_eq!(poll_desktop_events(&mut desktop,&mut latest,&mut escape,&mut context,
            |seen,cx|bus.poll_changed(seen,cx),|desktop,byte|{
                if let Ok(Some(event))=keyboard.add_byte(byte) {
                    if let Some(key)=keyboard.process_keyevent(event){route(key,desktop,&mut shell);}
                }
            }),Poll::Pending);
        assert_eq!(desktop.screen(),Screen::Menu);
        assert_eq!(desktop.selected(),Screen::TaskManager);
        let old=words();
        bus.publish(None);
        assert_eq!(poll_desktop_events(&mut desktop,&mut latest,&mut empty,&mut context,
            |seen,cx|bus.poll_changed(seen,cx),|_,_|panic!("no keys")),Poll::Pending);
        let new=words();
        assert_ne!(old,new);
        for i in 0..2000 {
            if !(56..64).contains(&i) {assert_eq!(old[i],new[i],"stale manager redraw at {}",i);}
        }
        assert_eq!(stats::snapshot(),before);
        drop(tasks);
    }
}
