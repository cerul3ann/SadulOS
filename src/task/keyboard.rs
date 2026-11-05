use crate::{
    println,
    desktop::{Desktop, MenuKey, Screen},
    shell::{Action, BANNER, EditKey, Shell},
    stats::MemoryStats,
    vga_buffer,
};
use conquer_once::spin::OnceCell;
use core::{
    pin::Pin,
    task::{Context, Poll},
};
use crossbeam_queue::ArrayQueue;
use futures_util::{
    stream::{Stream, StreamExt},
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
    desktop.render_menu();

    while let Some(scancode) = scancodes.next().await {
        if let Ok(Some(key_event)) = keyboard.add_byte(scancode) {
            if let Some(key) = keyboard.process_keyevent(key_event) {
                route(key, &mut desktop, &mut shell);
            }
        }
    }
}
