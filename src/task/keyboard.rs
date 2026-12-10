use super::clock;
use crate::{
    println,
    desktop::{Desktop, MenuKey, Screen},
    editor::{EditorKey, Navigation},
    shell::{Action, BANNER, EditKey, Shell},
    stats::MemoryStats,
    vga_buffer,
};
use conquer_once::spin::OnceCell;
use core::{
    future::poll_fn,
    pin::Pin,
    sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering},
    task::{Context, Poll},
};
use futures_util::{
    stream::Stream,
    task::AtomicWaker,
};
use pc_keyboard::{DecodedKey, HandleControl, Keyboard, ScancodeSet1, layouts};
use x86_64::instructions::interrupts;

// Exactly 100 pending bytes, with one empty ring slot distinguishing full
// from empty. IRQ1 is the sole producer; desktop is the sole consumer.
const SCANCODE_CAPACITY: usize = 100;
const SCANCODE_SLOTS: usize = SCANCODE_CAPACITY + 1;

struct ScancodeQueue {
    bytes: [AtomicU8; SCANCODE_SLOTS],
    head: AtomicUsize,
    tail: AtomicUsize,
    // Nonzero means the current episode has lost at least one incoming byte.
    // While quarantined, reject all new bytes until the consumer resyncs.
    rejected: AtomicU64,
    reset_generation: AtomicU64,
    waker: AtomicWaker,
}

impl ScancodeQueue {
    const fn new() -> Self {
        Self {
            bytes: [const { AtomicU8::new(0) }; SCANCODE_SLOTS],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            rejected: AtomicU64::new(0),
            reset_generation: AtomicU64::new(0),
            waker: AtomicWaker::new(),
        }
    }

    fn next(index: usize) -> usize {
        if index + 1 == SCANCODE_SLOTS { 0 } else { index + 1 }
    }

    // Sole IRQ producer: no allocation, lock, CAS/retry loop, or need for
    // the interrupted consumer to finish. On full, conservatively reject;
    // never overwrite an occupied slot, including an unreleased head.
    fn push_irq(&self, byte: u8) -> bool {
        let rejected = self.rejected.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Relaxed);
        let next = Self::next(tail);
        let accepted = if rejected != 0 || next == self.head.load(Ordering::Acquire) {
            // Only the producer increments, and the sole consumer changes
            // this count with IRQs disabled. Saturate without a retry loop.
            self.rejected.store(rejected.saturating_add(1), Ordering::Relaxed);
            false
        } else {
            self.bytes[tail].store(byte, Ordering::Relaxed);
            self.tail.store(next, Ordering::Release);
            true
        };
        // Loss is a desktop event too, even if not a byte. A registered
        // Waker is consumed and the executor coalesces repeated wakes.
        self.waker.wake();
        accepted
    }

    fn generation(&self) -> u64 {
        self.reset_generation.load(Ordering::Relaxed)
    }

    fn poll_with(&self, cx: &mut Context<'_>, before_recheck: impl FnOnce()) -> Poll<Option<u8>> {
        // Both actual consumer paths use the same short critical section.
        if let Some(byte) = dequeue_scancode(self) {
            return Poll::Ready(Some(byte));
        }
        self.waker.register(cx.waker());
        before_recheck();
        match dequeue_scancode(self) {
            Some(byte) => {
                let _ = self.waker.take();
                Poll::Ready(Some(byte))
            }
            None => Poll::Pending,
        }
    }
}

static SCANCODE_QUEUE: OnceCell<ScancodeQueue> = OnceCell::uninit();

/// Called by the keyboard interrupt handler. Before initialization ignore
/// input as before. No VGA output, blocking, or allocation in IRQ1.
pub(crate) fn add_scancode(scancode: u8) {
    if let Ok(queue) = SCANCODE_QUEUE.try_get() {
        queue.push_irq(scancode);
    }
}

pub struct ScancodeStream {
    queue: &'static ScancodeQueue,
}

impl ScancodeStream {
    pub fn new() -> Self {
        SCANCODE_QUEUE
            .try_init_once(ScancodeQueue::new)
            .expect("ScancodeStream::new should only be called once");
        Self { queue: SCANCODE_QUEUE.try_get().expect("scancode queue not initialized") }
    }
}

fn dequeue_scancode(queue: &ScancodeQueue) -> Option<u8> {
    // IRQ1 cannot race the quarantine reset, and both the ordinary pop
    // and O(1) flush restore the caller's prior IF. No Waker, decoder,
    // drawing, allocation or await occurs in this critical section.
    interrupts::without_interrupts(|| {
        #[cfg(test)]
        assert!(!interrupts::are_enabled(),
            "IRQ1 consumer pop must run with interrupts disabled");
        let tail = queue.tail.load(Ordering::Acquire);
        if queue.rejected.load(Ordering::Relaxed) != 0 {
            // The stream may have lost a make/release or extended prefix.
            // Invalidate all not-yet-consumed bytes without replaying them.
            // Producer is excluded until head, loss latch and generation
            // agree; a new byte can only be published after this reset.
            queue.head.store(tail, Ordering::Release);
            queue.rejected.store(0, Ordering::Relaxed);
            queue.reset_generation.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        let head = queue.head.load(Ordering::Relaxed);
        if head == tail {
            return None;
        }
        let byte = queue.bytes[head].load(Ordering::Relaxed);
        queue.head.store(ScancodeQueue::next(head), Ordering::Release);
        Some(byte)
    })
}

impl Stream for ScancodeStream {
    type Item = u8;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<u8>> {
        self.queue.poll_with(cx, || {})
    }
}

fn return_to_menu(desktop: &mut Desktop, shell: &mut Shell) {
    if desktop.screen() == Screen::Terminal { shell.cancel_input(); }
    if desktop.navigate(MenuKey::Escape) { desktop.render_menu(); }
}

fn render_terminal(shell: &Shell) {
    // Coordinate frames never change the normal writer palette.
    vga_buffer::clear_screen();
    println!("{}", BANNER);
    vga_buffer::prompt();
    shell.redraw();
}

fn editor_key(key: DecodedKey) -> Option<EditorKey> {
    use pc_keyboard::{DecodedKey::{RawKey, Unicode}, KeyCode};
    Some(match key {
        Unicode('\x1b') | RawKey(KeyCode::Escape) => EditorKey::Escape,
        RawKey(KeyCode::F2) => EditorKey::Save,
        RawKey(KeyCode::ArrowLeft) => EditorKey::Move(Navigation::Left),
        RawKey(KeyCode::ArrowRight) => EditorKey::Move(Navigation::Right),
        RawKey(KeyCode::ArrowUp) => EditorKey::Move(Navigation::Up),
        RawKey(KeyCode::ArrowDown) => EditorKey::Move(Navigation::Down),
        RawKey(KeyCode::Home) => EditorKey::Move(Navigation::Home),
        RawKey(KeyCode::End) => EditorKey::Move(Navigation::End),
        Unicode('\x08') | RawKey(KeyCode::Backspace) => EditorKey::Backspace,
        // The US104 layout decodes the Set1 E0 53 Delete key as DEL.
        Unicode('\x7f') | RawKey(KeyCode::Delete) => EditorKey::Delete,
        Unicode(ch @ ' '..='~') => EditorKey::Insert(ch as u8),
        _ => return None, // Enter, Tab, modifier and nonprintable events.
    })
}

/// Route by the screen that received the event; never redispatch an opening key.
fn route(key: DecodedKey, desktop: &mut Desktop, shell: &mut Shell) {
    use pc_keyboard::{DecodedKey::{RawKey, Unicode}, KeyCode};
    // Editor owns Escape before the generic desktop-menu branch.
    if desktop.screen() == Screen::Editor {
        if let Some(key) = editor_key(key) {
            if desktop.editor_input(key, shell) && desktop.screen() == Screen::Terminal {
                shell.cancel_input();
                render_terminal(shell);
            }
        }
        return;
    }
    if matches!(key, Unicode('\x1b') | RawKey(KeyCode::Escape)) {
        if desktop.screen() == Screen::FileManager
            && desktop.file_manager_input(crate::file_manager::SelectionKey::Cancel) {
            return;
        }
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
                Screen::FileManager => desktop.open_file_manager(shell.file_list()),
                Screen::Terminal => render_terminal(shell),
                Screen::Editor => {} // Not a menu entry.
            }
        }
        Screen::Terminal => {
            match key {
                RawKey(KeyCode::ArrowLeft) => shell.edit(EditKey::Left),
                RawKey(KeyCode::ArrowRight) => shell.edit(EditKey::Right),
                RawKey(KeyCode::ArrowUp) => shell.edit(EditKey::Up),
                RawKey(KeyCode::ArrowDown) => shell.edit(EditKey::Down),
                Unicode('\t') | RawKey(KeyCode::Tab) => shell.edit(EditKey::Tab),
                Unicode(ch) => match shell.on_char(ch) {
                    Action::Stay => {}
                    Action::Menu => return_to_menu(desktop, shell),
                    Action::Edit(name) => match shell.open_editor(name.as_str()) {
                        Ok(session) => desktop.open_editor(session),
                        Err(error) => {
                            println!();
                            vga_buffer::error_line(error.message());
                            vga_buffer::prompt();
                            shell.redraw();
                        }
                    }
                },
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
        Screen::FileManager => {
            use crate::file_manager::SelectionKey;
            let action = match key {
                RawKey(KeyCode::ArrowUp) => SelectionKey::Up,
                RawKey(KeyCode::ArrowDown) => SelectionKey::Down,
                RawKey(KeyCode::Home) => SelectionKey::Home,
                RawKey(KeyCode::End) => SelectionKey::End,
                RawKey(KeyCode::F2) => SelectionKey::New,
                RawKey(KeyCode::F5) => SelectionKey::Copy,
                RawKey(KeyCode::F6) => SelectionKey::Rename,
                RawKey(KeyCode::F8) => SelectionKey::Delete,
                Unicode('\x08') | RawKey(KeyCode::Backspace) => SelectionKey::Backspace,
                Unicode('\n' | '\r') => {
                    if !desktop.file_manager_input(SelectionKey::Submit(shell)) {
                        desktop.file_manager_open_selected(shell);
                    }
                    return;
                }
                Unicode(ch @ ' '..='~') => SelectionKey::Insert(ch as u8, shell),
                _ => return,
            };
            desktop.file_manager_input(action);
        }
        Screen::Editor => {} // Handled above, including both Escape encodings.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_keyboard::KeyCode;

    #[test_case]
    fn irq1_queue_dequeue_masks_if_and_restores_prior_state() {
        use x86_64::instructions::interrupts;
        let queue = ScancodeQueue::new();
        assert!(interrupts::are_enabled());
        assert!(interrupts::without_interrupts(|| queue.push_irq(0x1e)));
        assert_eq!(dequeue_scancode(&queue), Some(0x1e));
        assert!(interrupts::are_enabled());
        assert_eq!(dequeue_scancode(&queue), None);
        assert!(interrupts::are_enabled());
        interrupts::without_interrupts(|| {
            assert!(queue.push_irq(0x9e));
            assert_eq!(dequeue_scancode(&queue), Some(0x9e));
            assert!(!interrupts::are_enabled());
            assert_eq!(dequeue_scancode(&queue), None);
            assert!(!interrupts::are_enabled());
        });
        assert!(interrupts::are_enabled());
    }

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

    // Exercise genuine Set1 make/break through the desktop decoder and the
    // same route used by the running desktop. External QEMU tests separately
    // send physical emulated PS/2 keys, rather than calling this helper.
    pub(super) fn edit_raw(decoder: &mut DesktopDecoder, desktop: &mut Desktop, shell: &mut Shell, code: u16) {
        let byte = code as u8;
        for data in [byte, byte | 0x80] {
            if code >> 8 == 0xe0 {
                assert!(decoder.decode(0, 0xe0).is_none());
            }
            if let Some(key) = decoder.decode(0, data) { route(key, desktop, shell); }
        }
    }

    pub(super) fn edit_text(decoder: &mut DesktopDecoder, desktop: &mut Desktop, shell: &mut Shell, text: &str) {
        for byte in text.bytes() {
            let code = match byte {
                _ if b"qwertyuiop".contains(&byte) => 0x10 + b"qwertyuiop".iter().position(|&b| b == byte).unwrap() as u16,
                _ if b"asdfghjkl".contains(&byte) => 0x1e + b"asdfghjkl".iter().position(|&b| b == byte).unwrap() as u16,
                _ if b"zxcvbnm".contains(&byte) => 0x2c + b"zxcvbnm".iter().position(|&b| b == byte).unwrap() as u16,
                b'1'..=b'9' => 0x02 + (byte - b'1') as u16,
                b'0' => 0x0b, b' ' => 0x39, b'.' => 0x34, b'\n' => 0x1c,
                _ => panic!("unsupported test key"),
            };
            edit_raw(decoder, desktop, shell, code);
        }
    }

    pub(super) fn editor_vga() -> [u16; 2000] {
        let _guard = crate::vga_buffer::WRITER.lock();
        core::array::from_fn(|i| unsafe { core::ptr::read_volatile((0xb8000 + 2 * i) as *const u16) })
    }

    pub(super) fn editor_text_at(x: usize, y: usize, text: &[u8]) {
        let words = editor_vga();
        for (i, &byte) in text.iter().enumerate() {
            assert_eq!(words[y * 80 + x + i] as u8, byte, "editor text at ({},{})", x+i, y);
        }
    }


    #[test_case]
    fn set1_file_manager_entry_navigation_inert_operations_and_fresh_shell_catalogue() {
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut d = Desktop::new(memory);
        let mut shell = Shell::new(memory);
        let mut decoder = DesktopDecoder::new(0);
        edit_raw(&mut decoder, &mut d, &mut shell, 0x1c);
        edit_text(&mut decoder, &mut d, &mut shell, "touch zed.txt\nwrite zed.txt abc\ntouch alpha\n");
        assert_eq!(d.screen(), Screen::Terminal);
        edit_raw(&mut decoder, &mut d, &mut shell, 0x01);
        edit_raw(&mut decoder, &mut d, &mut shell, 0xe048);
        assert_eq!(d.selected(), Screen::FileManager);
        edit_raw(&mut decoder, &mut d, &mut shell, 0x1c);
        assert_eq!(d.screen(), Screen::FileManager);
        editor_text_at(33, 1, b" File Manager ");
        editor_text_at(11, 3, b">");
        editor_text_at(14, 3, b"zed.txt");
        editor_text_at(64, 3, b"   3");
        editor_text_at(14, 4, b"alpha");
        editor_text_at(13, 19, b"Files 2/16");
        editor_text_at(51, 19, b"Bytes 3/8192");
        edit_raw(&mut decoder, &mut d, &mut shell, 0xe050);
        editor_text_at(11, 4, b">");
        let selected = editor_vga();
        for scancode in [0xe050, 0xe04f, 0x2d] {
            edit_raw(&mut decoder, &mut d, &mut shell, scancode);
            assert_eq!(d.screen(), Screen::FileManager);
            assert_eq!(editor_vga(), selected);
        }
        edit_raw(&mut decoder, &mut d, &mut shell, 0x42);
        editor_text_at(13, 20, b"alpha");
        editor_text_at(39, 20, b"Delete? Y/N");
        edit_raw(&mut decoder, &mut d, &mut shell, 0x01);
        assert_eq!(d.screen(), Screen::FileManager);
        assert_eq!(editor_vga(), selected);
        for (code, label) in [(0x3f, b"Copy".as_slice()), (0x40, b"Rename".as_slice())] {
            edit_raw(&mut decoder, &mut d, &mut shell, code);
            editor_text_at(11, 20, label);
            editor_text_at(18, 20, b"alpha");
            edit_raw(&mut decoder, &mut d, &mut shell, 0x01);
            assert_eq!(d.screen(), Screen::FileManager);
            assert_eq!(editor_vga(), selected);
        }
        edit_raw(&mut decoder, &mut d, &mut shell, 0x3c);
        editor_text_at(13, 20, b"New name:");
        edit_raw(&mut decoder, &mut d, &mut shell, 0x01);
        assert_eq!(d.screen(), Screen::FileManager);
        assert_eq!(editor_vga(), selected);
        edit_raw(&mut decoder, &mut d, &mut shell, 0x1c);
        assert_eq!(d.screen(), Screen::Editor);
        editor_text_at(14, 6, b"alpha");
        editor_text_at(8, 17, b"SAVED");
        edit_raw(&mut decoder, &mut d, &mut shell, 0x01);
        assert_eq!(d.screen(), Screen::FileManager);
        assert_eq!(editor_vga(), selected);
        assert_eq!(shell.file_list().iter().map(|e| (e.name(), e.bytes())).collect::<alloc::vec::Vec<_>>(),
                   [("zed.txt", 3), ("alpha", 0)]);
        edit_raw(&mut decoder, &mut d, &mut shell, 0xe047);
        editor_text_at(11, 3, b">");
        edit_raw(&mut decoder, &mut d, &mut shell, 0xe04f);
        editor_text_at(11, 4, b">");
        edit_raw(&mut decoder, &mut d, &mut shell, 0xe048);
        editor_text_at(11, 3, b">");
        edit_raw(&mut decoder, &mut d, &mut shell, 0x01);
        assert_eq!(d.screen(), Screen::Menu);
        assert_eq!(d.selected(), Screen::FileManager);
        edit_raw(&mut decoder, &mut d, &mut shell, 0xe050);
        edit_raw(&mut decoder, &mut d, &mut shell, 0x1c);
        edit_text(&mut decoder, &mut d, &mut shell, "del zed.txt\nwrite alpha longer\ntouch beta\n");
        edit_raw(&mut decoder, &mut d, &mut shell, 0x01);
        edit_raw(&mut decoder, &mut d, &mut shell, 0xe048);
        edit_raw(&mut decoder, &mut d, &mut shell, 0x1c);
        assert_eq!(d.screen(), Screen::FileManager);
        editor_text_at(11, 3, b">");
        editor_text_at(14, 3, b"alpha  ");
        editor_text_at(64, 3, b"   6");
        editor_text_at(14, 4, b"beta ");
        editor_text_at(51, 19, b"Bytes 6/8192");
        assert_eq!(shell.file_list().total_bytes(), 6);
    }


    #[test_case]
    fn set1_file_manager_existing_editor_preserves_origin_save_discard_and_history() {
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut d=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        let mut decoder=DesktopDecoder::new(0);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(), Screen::FileManager);
        let empty=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(), Screen::FileManager);
        assert_eq!(editor_vga(),empty);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_text(&mut decoder,&mut d,&mut shell,"color 0a\ntouch zed.txt\nwrite zed.txt abc\ntouch alpha\n");
        let mut full=shell.open_editor("Note.TXT").unwrap();
        for _ in 0..512 { full.buffer_mut().insert(b'z').unwrap(); }
        shell.save_editor(&mut full).unwrap();
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(), Screen::Editor);
        editor_text_at(14,6,b"alpha");
        editor_text_at(8,17,b"SAVED");
        editor_text_at(62,17,b"0/512");
        edit_text(&mut decoder,&mut d,&mut shell,"hello");
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        assert_eq!(d.screen(), Screen::Editor);
        assert_eq!(shell.open_editor("alpha").unwrap().buffer().bytes(),b"hello");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(), Screen::FileManager);
        editor_text_at(11,4,b">");
        editor_text_at(64,4,b"   5");
        editor_text_at(51,19,b"Bytes 520/8192");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe04f);
        edit_text(&mut decoder,&mut d,&mut shell,"x");
        let dirty=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        editor_text_at(8,17,b"Discard changes? Y/N");
        edit_text(&mut decoder,&mut d,&mut shell,"n");
        assert_eq!(editor_vga(),dirty);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(editor_vga(),dirty);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_text(&mut decoder,&mut d,&mut shell,"y");
        assert_eq!(d.screen(), Screen::FileManager);
        editor_text_at(11,4,b">");
        assert_eq!(shell.open_editor("alpha").unwrap().buffer().bytes(),b"hello");
        edit_raw(&mut decoder,&mut d,&mut shell,0xe04f);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(), Screen::Editor);
        editor_text_at(14,6,b"Note.TXT");
        editor_text_at(62,17,b"512/512");
        for _ in 0..8 { edit_raw(&mut decoder,&mut d,&mut shell,0xe050); }
        edit_text(&mut decoder,&mut d,&mut shell,"q");
        editor_text_at(8,17,b"Full");
        edit_raw(&mut decoder,&mut d,&mut shell,0x0e);
        edit_text(&mut decoder,&mut d,&mut shell,"q");
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        let bytes=shell.open_editor("note.txt").unwrap();
        assert_eq!(bytes.buffer().len(),512);
        assert!(bytes.buffer().bytes()[..511].iter().all(|&b| b==b'z'));
        assert_eq!(bytes.buffer().bytes()[511],b'q');
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(), Screen::FileManager);
        editor_text_at(11,5,b">");
        editor_text_at(64,5,b" 512");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(), Screen::Menu);
        assert_eq!(d.selected(), Screen::FileManager);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(), Screen::Terminal);
        let frame=editor_vga();
        let plain=frame.iter().map(|w| *w as u8).collect::<alloc::vec::Vec<_>>();
        assert_eq!(plain.windows(4).filter(|s| *s==b"os> ").count(),1);
        assert_eq!(frame[24*80+5]>>8,0x0a);
        edit_text(&mut decoder,&mut d,&mut shell,"history\n");
        for (i,line) in [b"color 0a".as_slice(),b"touch zed.txt",b"write zed.txt abc",b"touch alpha"].iter().enumerate() {
            editor_text_at(0,20+i,line);
        }
        edit_text(&mut decoder,&mut d,&mut shell,"type alpha\n");
        editor_text_at(0,23,b"hello");
        edit_text(&mut decoder,&mut d,&mut shell,"edit alpha\n");
        assert_eq!(d.screen(), Screen::Editor);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(), Screen::Terminal);
    }

    #[test_case]
    fn set1_file_manager_stale_selection_refuses_missing_and_reselects_name_after_order_changes() {
        let memory=MemoryStats { regions:0, bytes:0 };
        let mut d=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        let mut decoder=DesktopDecoder::new(0);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_text(&mut decoder,&mut d,&mut shell,"touch first\ntouch middle\ntouch last\n");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(), Screen::Editor);
        editor_text_at(14,6,b"middle");
        // Test an out-of-band catalogue change through the very same Shell.
        // Production has one desktop owner, so these changes do not interleave.
        for ch in "del first\n".chars() { shell.on_char(ch); }
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(), Screen::FileManager);
        editor_text_at(11,3,b">");
        editor_text_at(14,3,b"middle");
        editor_text_at(14,4,b"last");
        for ch in "del middle\n".chars() { shell.on_char(ch); }
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(), Screen::FileManager);
        editor_text_at(14,20,b"Not found");
        editor_text_at(11,3,b">");
        editor_text_at(14,3,b"last");
        assert!(shell.open_editor("middle").unwrap().is_new());
        assert_eq!(shell.file_list().len(),1);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(), Screen::Editor);
        editor_text_at(14,6,b"last");
        for ch in "del last\n".chars() { shell.on_char(ch); }
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(), Screen::FileManager);
        editor_text_at(14,3,b"No files");
        assert_eq!(shell.file_list().len(),0);
    }


    fn file_create_frame(d: &Desktop, entries: &[(&str, usize)], selected: Option<usize>, name: &str, error: Option<&str>, clock: &[u8; 8]) {
        file_name_frame(d,entries,selected,"New","",name,error,clock);
    }

    fn file_name_frame(d: &Desktop, entries: &[(&str, usize)], selected: Option<usize>, mode: &str, source: &str, name: &str, error: Option<&str>, clock: &[u8; 8]) {
        assert_eq!(d.screen(), Screen::FileManager);
        let mut expected = [u16::from_le_bytes([b' ', 0x17]); 2000];
        let put = |cells: &mut [u16;2000], x, y, text: &[u8], attr| {
            for (i,&byte) in text.iter().enumerate() { cells[y*80+x+i]=u16::from_le_bytes([byte,attr]); }
        };
        expected[..80].fill(0x7020);
        expected[24*80..].fill(0x3020);
        put(&mut expected,1,0,b"SadulOS",0x70);
        put(&mut expected,56,0,clock,0x70);
        put(&mut expected,70,0,b"VGA 80x25",0x70);
        for y in 2..=23 { expected[y*80+71]=0x20; }
        expected[23*80+10..23*80+72].fill(0x20);
        for y in 1..=22 {
            expected[y*80+9..y*80+71].fill(0x7020);
            if y==1 || y==22 {
                expected[y*80+10..y*80+70].fill(u16::from_le_bytes([b'-',0x70]));
                put(&mut expected,9,y,b"+",0x70);
                put(&mut expected,70,y,b"+",0x70);
            } else {
                put(&mut expected,9,y,b"|",0x70);
                put(&mut expected,70,y,b"|",0x70);
            }
        }
        put(&mut expected,33,1,b" File Manager ",0x70);
        put(&mut expected,14,2,b"Name",0x70);
        put(&mut expected,63,2,b"Bytes",0x70);
        for (i,(entry,size)) in entries.iter().enumerate() {
            let y=3+i;
            let attr=if selected==Some(i) {
                expected[y*80+11..y*80+69].fill(0x3020);
                put(&mut expected,11,y,b">",0x30);
                0x30
            } else {0x70};
            put(&mut expected,14,y,entry.as_bytes(),attr);
            put(&mut expected,64,y,alloc::format!("{:>4}",size).as_bytes(),attr);
        }
        if entries.is_empty() { put(&mut expected,14,3,b"No files. F2 New",0x70); }
        put(&mut expected,13,19,alloc::format!("Files {}/16",entries.len()).as_bytes(),0x70);
        put(&mut expected,51,19,alloc::format!("Bytes {}/8192",entries.iter().map(|(_,size)|size).sum::<usize>()).as_bytes(),0x70);
        let start = if mode == "New" {
            put(&mut expected,13,20,b"New name:",0x70);
            24
        } else {
            put(&mut expected,11,20,mode.as_bytes(),0x70);
            put(&mut expected,18,20,source.as_bytes(),0x70);
            put(&mut expected,42,20,b"->",0x70);
            44
        };
        expected[20*80+start..20*80+start+25].fill(0x3020);
        put(&mut expected,start,20,name.as_bytes(),0x30);
        put(&mut expected,start+name.len(),20,b"_",0x70);
        if let Some(message)=error {put(&mut expected,14,21,message.as_bytes(),0x70);}
        let footer=alloc::format!("Enter  {}    Backspace  Erase    Esc  Cancel",if mode=="New" {"Create"} else {mode});
        put(&mut expected,1,24,footer.as_bytes(),0x30);
        let actual=editor_vga();
        for i in 0..2000 {
            assert_eq!(actual[i],expected[i],"file name dialog cell {}",i);
        }
    }

    #[test_case]
    fn set1_file_manager_create_validates_name_overflow_and_consumes_one_key() {
        let memory=MemoryStats { regions:0, bytes:0 };
        let mut d=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        let mut decoder=DesktopDecoder::new(0);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_text(&mut decoder,&mut d,&mut shell,"color 0a\necho seed\n");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        file_create_frame(&d,&[],None,"",None,b"--:--:--");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        file_create_frame(&d,&[],None,"",Some("Invalid name"),b"--:--:--");
        edit_raw(&mut decoder,&mut d,&mut shell,0x35); // /
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        file_create_frame(&d,&[],None,"/",Some("Invalid name"),b"--:--:--");
        edit_raw(&mut decoder,&mut d,&mut shell,0x0e);
        let prefix="abcdefghijklmnopqrstuvwx";
        edit_text(&mut decoder,&mut d,&mut shell,prefix);
        file_create_frame(&d,&[],None,prefix,None,b"--:--:--");
        edit_text(&mut decoder,&mut d,&mut shell,"q");
        file_create_frame(&d,&[],None,prefix,Some("Name too long"),b"--:--:--");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert!(shell.file_list().len()==0);
        file_create_frame(&d,&[],None,prefix,Some("Name too long"),b"--:--:--");
        let before=editor_vga();
        d.update_clock(*b"12:34:56");
        let after=editor_vga();
        assert_ne!(before,after);
        for i in 0..2000 { if !(56..64).contains(&i) {assert_eq!(before[i],after[i]);} }
        file_create_frame(&d,&[],None,prefix,Some("Name too long"),b"12:34:56");
        for key in [0x3c,0x3f,0x40,0x42,0xe048,0xe050,0xe047,0xe04f,0x0f] {
            edit_raw(&mut decoder,&mut d,&mut shell,key);
            assert_eq!(editor_vga(),after);
        }
        edit_raw(&mut decoder,&mut d,&mut shell,0x0e); // explicitly remove rejected overflow attempt
        file_create_frame(&d,&[],None,prefix,None,b"12:34:56");
        edit_raw(&mut decoder,&mut d,&mut shell,0x0e); // deliberate accepted-byte edit
        edit_text(&mut decoder,&mut d,&mut shell,"z");
        let name="abcdefghijklmnopqrstuvwz";
        file_create_frame(&d,&[],None,name,None,b"12:34:56");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(),Screen::FileManager);
        editor_text_at(11,3,b">");
        editor_text_at(14,3,name.as_bytes());
        assert_eq!(shell.file_list().get(0).map(|e|(e.name(),e.bytes())),Some((name,0)));
        assert_eq!(shell.file_list().len(),1);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(),Screen::Editor);
        editor_text_at(8,17,b"SAVED");
        edit_text(&mut decoder,&mut d,&mut shell,"abc");
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        assert_eq!(d.screen(),Screen::Editor);
        editor_text_at(8,17,b"SAVED");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(),Screen::FileManager);
        let list_frame=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        // Produce an uppercase spelling of the same name with real Set1
        // Shift make/release surrounding the regular make/break keys.
        for data in [0x2a,0x1e,0x9e,0xaa] {
            if let Some(key)=decoder.decode(0,data) {route(key,&mut d,&mut shell);}
        }
        edit_text(&mut decoder,&mut d,&mut shell,&name[1..]);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        let duplicate="Abcdefghijklmnopqrstuvwz";
        file_create_frame(&d,&[(name,3)],Some(0),duplicate,Some("Already exists"),b"12:34:56");
        assert_eq!(shell.file_list().len(),1);
        assert_eq!(shell.open_editor(name).unwrap().buffer().bytes(),b"abc");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(),Screen::FileManager);
        assert_eq!(editor_vga(),list_frame);
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        edit_text(&mut decoder,&mut d,&mut shell,"cancel");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(editor_vga(),list_frame);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(),Screen::Menu);
        assert_eq!(d.selected(),Screen::FileManager);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_text(&mut decoder,&mut d,&mut shell,"history\n");
        editor_text_at(0,22,b"color 0a");
        editor_text_at(0,23,b"echo seed");
        assert_eq!(shell.file_list().len(),1);
    }

    #[test_case]
    fn set1_file_manager_create_full_directory_preserves_selection_and_retries_after_space() {
        let memory=MemoryStats { regions:0, bytes:0 };
        let mut d=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        let mut decoder=DesktopDecoder::new(0);
        let names=["a","b","c","d","e","f","g","h","i","j","k","l","m","n","o","p"];
        for (i,name) in names.iter().enumerate() {
            let mut session=shell.open_editor(name).unwrap();
            session.buffer_mut().insert(b'A'+i as u8).unwrap();
            shell.save_editor(&mut session).unwrap();
        }
        let rows: [(&str, usize);16]=core::array::from_fn(|i|(names[i],1));
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe04f);
        let before=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        edit_text(&mut decoder,&mut d,&mut shell,"spare");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        file_create_frame(&d,&rows,Some(15),"spare",Some("Directory full"),b"--:--:--");
        assert_eq!(shell.file_list().len(),16);
        assert_eq!(shell.file_list().total_bytes(),16);
        for (i,name) in names.iter().enumerate() {
            assert_eq!(shell.open_editor(name).unwrap().buffer().bytes(),&[b'A'+i as u8]);
        }
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(),Screen::FileManager);
        assert_eq!(before,editor_vga());
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_text(&mut decoder,&mut d,&mut shell,"del a\n");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        edit_text(&mut decoder,&mut d,&mut shell,"spare");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(),Screen::FileManager);
        editor_text_at(11,18,b">");
        editor_text_at(14,18,b"spare");
        assert_eq!(shell.file_list().get(15).map(|e|(e.name(),e.bytes())),Some(("spare",0)));
        assert_eq!(shell.file_list().total_bytes(),15);
        for (i,name) in names.iter().enumerate().skip(1) {
            assert_eq!(shell.open_editor(name).unwrap().buffer().bytes(),&[b'A'+i as u8]);
        }
    }


    #[test_case]
    fn set1_file_manager_copy_rename_preserve_independent_bytes_and_canonical_selection() {
        let memory=MemoryStats { regions:0, bytes:0 };
        let mut d=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        let mut decoder=DesktopDecoder::new(0);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        let empty=editor_vga();
        for code in [0x3f,0x40,0x42] {
            edit_raw(&mut decoder,&mut d,&mut shell,code);
            assert_eq!(d.screen(),Screen::FileManager);
            assert_eq!(editor_vga(),empty);
        }
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_text(&mut decoder,&mut d,&mut shell,"color 0a\ntouch keep\nwrite keep seed\n");
        let source="abcdefghijklmnopqrstuvwx";
        let target="zyxwvutsrqponmlkjihgfedc";
        assert_eq!((source.len(),target.len()),(24,24));
        let payload: [u8;512]=core::array::from_fn(|i|b'a'+(i%26) as u8);
        let mut session=shell.open_editor(source).unwrap();
        for &b in &payload {session.buffer_mut().insert(b).unwrap();}
        shell.save_editor(&mut session).unwrap();
        let mut occupied=shell.open_editor("Occupied").unwrap();
        occupied.buffer_mut().insert(b'!').unwrap();
        shell.save_editor(&mut occupied).unwrap();
        let rows=[("keep",4),(source,512),("Occupied",1)];
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        let original_frame=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x3f); // F5
        file_name_frame(&d,&rows,Some(1),"Copy",source,"",None,b"--:--:--");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        file_name_frame(&d,&rows,Some(1),"Copy",source,"",Some("Invalid name"),b"--:--:--");
        edit_raw(&mut decoder,&mut d,&mut shell,0x35);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        file_name_frame(&d,&rows,Some(1),"Copy",source,"/",Some("Invalid name"),b"--:--:--");
        edit_raw(&mut decoder,&mut d,&mut shell,0x0e);
        edit_text(&mut decoder,&mut d,&mut shell,"occupied");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        file_name_frame(&d,&rows,Some(1),"Copy",source,"occupied",Some("Already exists"),b"--:--:--");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(editor_vga(),original_frame);
        edit_raw(&mut decoder,&mut d,&mut shell,0x3f);
        edit_text(&mut decoder,&mut d,&mut shell,target);
        edit_text(&mut decoder,&mut d,&mut shell,"q");
        file_name_frame(&d,&rows,Some(1),"Copy",source,target,Some("Name too long"),b"--:--:--");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(shell.file_list().len(),3);
        let before=editor_vga();
        d.update_clock(*b"12:34:56");
        let after=editor_vga();
        for i in 0..2000 {if !(56..64).contains(&i) {assert_eq!(before[i],after[i]);}}
        file_name_frame(&d,&rows,Some(1),"Copy",source,target,Some("Name too long"),b"12:34:56");
        for key in [0x3c,0x3f,0x40,0x42,0xe048,0xe050,0xe047,0xe04f,0x0f] {
            edit_raw(&mut decoder,&mut d,&mut shell,key);
            assert_eq!(editor_vga(),after);
        }
        edit_raw(&mut decoder,&mut d,&mut shell,0x0e);
        file_name_frame(&d,&rows,Some(1),"Copy",source,target,None,b"12:34:56");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(),Screen::FileManager);
        editor_text_at(11,6,b">");
        editor_text_at(14,6,target.as_bytes());
        assert_eq!(shell.file_list().total_bytes(),1029);
        assert_eq!(shell.open_editor(target).unwrap().buffer().bytes(),&payload);
        // Select the original and change its first byte in the actual Editor.
        edit_raw(&mut decoder,&mut d,&mut shell,0xe047);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(),Screen::Editor);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe053);
        edit_text(&mut decoder,&mut d,&mut shell,"q");
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(),Screen::FileManager);
        editor_text_at(11,4,b">");
        let mut modified=payload;
        modified[0]=b'q';
        assert_eq!(shell.open_editor(source).unwrap().buffer().bytes(),&modified);
        assert_eq!(shell.open_editor(target).unwrap().buffer().bytes(),&payload);
        let rows4=[("keep",4),(source,512),("Occupied",1),(target,512)];
        let before=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x40); // F6
        file_name_frame(&d,&rows4,Some(1),"Rename",source,"",None,b"12:34:56");
        for data in [0x2a,0x1e,0x9e,0xaa] {
            if let Some(key)=decoder.decode(0,data) {route(key,&mut d,&mut shell);}
        }
        edit_text(&mut decoder,&mut d,&mut shell,&source[1..]);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        file_name_frame(&d,&rows4,Some(1),"Rename",source,"Abcdefghijklmnopqrstuvwx",Some("Already exists"),b"12:34:56");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(editor_vga(),before);
        edit_raw(&mut decoder,&mut d,&mut shell,0x40);
        edit_text(&mut decoder,&mut d,&mut shell,"occupied");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        file_name_frame(&d,&rows4,Some(1),"Rename",source,"occupied",Some("Already exists"),b"12:34:56");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0x40);
        edit_text(&mut decoder,&mut d,&mut shell,"renamed.txt");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(),Screen::FileManager);
        editor_text_at(11,4,b">");
        editor_text_at(14,4,b"renamed.txt");
        assert_eq!(shell.file_list().iter().map(|e|(e.name(),e.bytes())).collect::<alloc::vec::Vec<_>>(),
                   [("keep",4),("renamed.txt",512),("Occupied",1),(target,512)]);
        assert!(shell.open_editor(source).unwrap().is_new());
        assert_eq!(shell.open_editor("renamed.txt").unwrap().buffer().bytes(),&modified);
        assert_eq!(shell.open_editor(target).unwrap().buffer().bytes(),&payload);
        assert_eq!(shell.open_editor("occupied").unwrap().buffer().bytes(),b"!");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_text(&mut decoder,&mut d,&mut shell,"history\n");
        editor_text_at(0,21,b"color 0a");
        editor_text_at(0,22,b"touch keep");
        editor_text_at(0,23,b"write keep seed");
    }

    #[test_case]
    fn set1_file_manager_copy_rename_full_directory_and_stale_source_are_atomic() {
        let memory=MemoryStats { regions:0, bytes:0 };
        let mut d=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        let mut decoder=DesktopDecoder::new(0);
        let names=["a","b","c","d","e","f","g","h","i","j","k","l","m","n","o","p"];
        for (i,name) in names.iter().enumerate() {
            let mut session=shell.open_editor(name).unwrap();
            session.buffer_mut().insert(b'A'+i as u8).unwrap();
            shell.save_editor(&mut session).unwrap();
        }
        let rows: [(&str,usize);16]=core::array::from_fn(|i|(names[i],1));
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe04f);
        let before=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x3f);
        edit_text(&mut decoder,&mut d,&mut shell,"spare");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        file_name_frame(&d,&rows,Some(15),"Copy","p","spare",Some("Directory full"),b"--:--:--");
        assert_eq!(shell.file_list().total_bytes(),16);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(editor_vga(),before);
        edit_raw(&mut decoder,&mut d,&mut shell,0x40);
        edit_text(&mut decoder,&mut d,&mut shell,"spare");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(),Screen::FileManager);
        editor_text_at(11,18,b">");
        editor_text_at(14,18,b"spare");
        assert_eq!(shell.file_list().get(15).map(|e|(e.name(),e.bytes())),Some(("spare",1)));
        assert!(shell.open_editor("p").unwrap().is_new());
        assert_eq!(shell.open_editor("spare").unwrap().buffer().bytes(),b"P");
        for (i,name) in names[..15].iter().enumerate() {
            assert_eq!(shell.open_editor(name).unwrap().buffer().bytes(),&[b'A'+i as u8]);
        }
        // Test a missing captured source, by synchronous out-of-band mutation
        // through the same Shell (production is single-owner, not concurrent).
        edit_raw(&mut decoder,&mut d,&mut shell,0x3f);
        edit_text(&mut decoder,&mut d,&mut shell,"newcopy");
        for ch in "del spare\n".chars() {shell.on_char(ch);}
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(),Screen::FileManager);
        editor_text_at(14,21,b"Not found");
        assert!(shell.open_editor("newcopy").unwrap().is_new());
        assert_eq!(shell.file_list().len(),15);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(d.screen(),Screen::FileManager);
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe04f);
        edit_raw(&mut decoder,&mut d,&mut shell,0x3f);
        edit_text(&mut decoder,&mut d,&mut shell,"newcopy");
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        assert_eq!(d.screen(),Screen::FileManager);
        editor_text_at(11,18,b">");
        assert_eq!(shell.file_list().get(15).map(|e|(e.name(),e.bytes())),Some(("newcopy",1)));
        assert_eq!(shell.open_editor("newcopy").unwrap().buffer().bytes(),b"O");
        assert_eq!(shell.open_editor("o").unwrap().buffer().bytes(),b"O");
    }

    #[test_case]
    fn set1_editor_edit_save_close_single_shell_history_and_special_keys() {
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut desktop = Desktop::new(memory);
        let mut shell = Shell::new(memory);
        let mut decoder = DesktopDecoder::new(0);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x1c);
        edit_text(&mut decoder, &mut desktop, &mut shell, "color 0a\nedit note.txt\n");
        assert_eq!(desktop.screen(), Screen::Editor);
        editor_text_at(8, 17, b"NEW");
        edit_text(&mut decoder, &mut desktop, &mut shell, "helo");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe04b); // left
        edit_text(&mut decoder, &mut desktop, &mut shell, "l");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe047); // home
        edit_text(&mut decoder, &mut desktop, &mut shell, "x");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe047);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe053); // Delete -> Unicode DEL
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe04f); // end
        edit_text(&mut decoder, &mut desktop, &mut shell, "z");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x0e); // backspace
        editor_text_at(8, 7, b"hello ");
        editor_text_at(8, 17, b"MODIFIED");
        let before = editor_vga();
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x1c);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x0f);
        assert_eq!(editor_vga(), before); // Enter and Tab are inert
        assert!(shell.open_editor("note.txt").unwrap().is_new());
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x3c); // F2
        assert_eq!(desktop.screen(), Screen::Editor);
        editor_text_at(8, 17, b"SAVED");
        assert_eq!(shell.open_editor("NOTE.TXT").unwrap().buffer().bytes(), b"hello");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01); // escape
        assert_eq!(desktop.screen(), Screen::Terminal);
        let frame = editor_vga();
        assert_eq!(&frame[24*80..24*80+4].iter().map(|w| *w as u8).collect::<alloc::vec::Vec<_>>(), b"os> ");
        assert_eq!(frame[24*80+5] >> 8, 0x0a);
        let plain = frame.iter().map(|w| *w as u8).collect::<alloc::vec::Vec<_>>();
        assert_eq!(plain.windows(4).filter(|s| *s == b"os> ").count(), 1);
        edit_text(&mut decoder, &mut desktop, &mut shell, "history\n");
        let frame = editor_vga();
        let plain = frame.iter().map(|w| *w as u8).collect::<alloc::vec::Vec<_>>();
        assert_eq!(plain.windows(13).filter(|s| *s == b"edit note.txt").count(), 1);
        assert_eq!(plain.windows(5).filter(|s| *s == b"hello").count(), 0);
        edit_text(&mut decoder, &mut desktop, &mut shell, "type note.txt\n");
        editor_text_at(0, 23, b"hello");
    }

    #[test_case]
    fn set1_editor_new_empty_and_dirty_confirmation_cancels_or_discards_only_unsaved() {
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut desktop = Desktop::new(memory);
        let mut shell = Shell::new(memory);
        let mut decoder = DesktopDecoder::new(0);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x1c);
        edit_text(&mut decoder, &mut desktop, &mut shell, "edit empty.txt\n");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
        assert_eq!(desktop.screen(), Screen::Terminal);
        assert!(shell.open_editor("empty.txt").unwrap().is_new());
        edit_text(&mut decoder, &mut desktop, &mut shell, "edit empty.txt\n");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x3c);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x3c);
        assert!(!shell.open_editor("empty.txt").unwrap().is_new());
        assert!(shell.open_editor("empty.txt").unwrap().buffer().is_empty());
        edit_text(&mut decoder, &mut desktop, &mut shell, "base");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x3c);
        edit_text(&mut decoder, &mut desktop, &mut shell, "new");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe04b);
        let modified = editor_vga();
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
        assert_eq!(desktop.screen(), Screen::Editor);
        editor_text_at(8, 17, b"Discard changes? Y/N");
        let confirm = editor_vga();
        assert!(!desktop.navigate(MenuKey::Escape)); // generic menu route cannot bypass modal
        for code in [0x3c, 0xe04b, 0xe053, 0x1c, 0x0f, 0x2d] {
            edit_raw(&mut decoder, &mut desktop, &mut shell, code);
            assert_eq!(editor_vga(), confirm);
        }
        edit_text(&mut decoder, &mut desktop, &mut shell, "n");
        assert_eq!(editor_vga(), modified);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
        assert_eq!(editor_vga(), modified);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
        edit_text(&mut decoder, &mut desktop, &mut shell, "y");
        assert_eq!(desktop.screen(), Screen::Terminal);
        assert_eq!(shell.open_editor("EMPTY.TXT").unwrap().buffer().bytes(), b"base");
        edit_text(&mut decoder, &mut desktop, &mut shell, "dir\n");
        editor_text_at(0, 22, b"empty.txt  4 bytes");
        editor_text_at(0, 23, b"Files: 1  Bytes: 4");
    }

    #[test_case]
    fn set1_editor_failed_f2_retains_draft_and_error_across_confirmation_and_clock() {
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut desktop = Desktop::new(memory);
        let mut shell = Shell::new(memory);
        let mut decoder = DesktopDecoder::new(0);
        for i in 0..16 {
            let name = [b'A' + i as u8];
            let mut session = shell.open_editor(core::str::from_utf8(&name).unwrap()).unwrap();
            session.buffer_mut().insert(b'z').unwrap();
            shell.save_editor(&mut session).unwrap();
        }
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x1c);
        edit_text(&mut decoder, &mut desktop, &mut shell, "edit next.txt\ndraft");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe04b);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x3c);
        assert_eq!(desktop.screen(), Screen::Editor);
        editor_text_at(8, 17, b"Directory full");
        editor_text_at(8, 7, b"draft ");
        let before = editor_vga();
        desktop.update_clock(*b"12:34:56");
        let after = editor_vga();
        for i in 0..2000 {
            if (56..64).contains(&i) { assert_eq!(after[i], u16::from_le_bytes([b"12:34:56"[i-56],0x70])); }
            else { assert_eq!(before[i], after[i]); }
        }
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
        let confirm = editor_vga();
        desktop.update_clock(*b"23:45:07");
        let next = editor_vga();
        for i in 0..2000 {
            if (56..64).contains(&i) { assert_eq!(next[i], u16::from_le_bytes([b"23:45:07"[i-56],0x70])); }
            else { assert_eq!(confirm[i], next[i]); }
        }
        edit_text(&mut decoder, &mut desktop, &mut shell, "n");
        editor_text_at(8, 17, b"Directory full");
        let resumed = editor_vga();
        for i in 0..2000 {
            if !(56..64).contains(&i) { assert_eq!(after[i], resumed[i]); }
        }
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
        edit_text(&mut decoder, &mut desktop, &mut shell, "y");
        assert_eq!(desktop.screen(), Screen::Terminal);
        assert!(shell.open_editor("next.txt").unwrap().is_new());
        for i in 0..16 {
            let name = [b'A' + i as u8];
            assert_eq!(shell.open_editor(core::str::from_utf8(&name).unwrap()).unwrap().buffer().bytes(), b"z");
        }
    }

    #[test_case]
    fn set1_editor_full_512_eof_vertical_home_end_and_513th_rejection() {
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut desktop = Desktop::new(memory);
        let mut shell = Shell::new(memory);
        let mut decoder = DesktopDecoder::new(0);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x1c);
        edit_text(&mut decoder, &mut desktop, &mut shell, "edit full.txt\n");
        for _ in 0..512 { edit_raw(&mut decoder, &mut desktop, &mut shell, 0x1e); }
        editor_text_at(62, 17, b"512/512");
        assert_eq!(editor_vga()[15*80+8], u16::from_le_bytes([b' ',0x30]));
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x30); // 513th
        editor_text_at(8, 17, b"Full");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe048); // up row7 col0
        assert_eq!(editor_vga()[14*80+8], u16::from_le_bytes([b'a',0x30]));
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe04f); // end row7 col63
        assert_eq!(editor_vga()[14*80+71], u16::from_le_bytes([b'a',0x30]));
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe050); // down clamp EOF
        assert_eq!(editor_vga()[15*80+8], u16::from_le_bytes([b' ',0x30]));
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe04d); // right no-op
        assert_eq!(editor_vga()[15*80+8], u16::from_le_bytes([b' ',0x30]));
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x0e);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x30);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x3c);
        let file = shell.open_editor("FULL.TXT").unwrap();
        assert!(!file.is_new());
        assert_eq!(file.buffer().len(), 512);
        assert!(file.buffer().bytes()[..511].iter().all(|&b| b == b'a'));
        assert_eq!(file.buffer().bytes()[511], b'b');
        editor_text_at(8, 17, b"SAVED");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
        assert_eq!(desktop.screen(), Screen::Terminal);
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

struct DesktopDecoder {
    keyboard: Keyboard<layouts::Us104Key, ScancodeSet1>,
    generation: u64,
}

impl DesktopDecoder {
    fn new(generation: u64) -> Self {
        Self {
            keyboard: Keyboard::new(ScancodeSet1::new(), layouts::Us104Key, HandleControl::Ignore),
            generation,
        }
    }

    fn resync(&mut self, generation: u64) {
        if self.generation != generation {
            // Recreate both scancode and event decoders (partial E0/E1 and
            // held modifiers). Do not synthesize, replay, or undo keys.
            *self = Self::new(generation);
        }
    }

    fn decode(&mut self, generation: u64, byte: u8) -> Option<DecodedKey> {
        // The first newly accepted byte after a flush must see the reset,
        // even if it arrived before the register/recheck finished.
        self.resync(generation);
        self.keyboard.add_byte(byte).ok().flatten()
            .and_then(|event| self.keyboard.process_keyevent(event))
    }
}

/// One input task owns the decoder and both persistent states outside IRQ context.
pub async fn run_desktop(memory_stats: MemoryStats) {
    let mut scancodes = ScancodeStream::new();
    vga_buffer::hide_hardware_cursor();
    let queue = scancodes.queue;
    let mut decoder = DesktopDecoder::new(queue.generation());

    let mut shell = Shell::new(memory_stats);
    let mut desktop = Desktop::new(memory_stats);
    let mut latest_clock = clock::snapshot();
    desktop.update_clock(latest_clock.text);
    desktop.render_menu();

    poll_fn(|cx| {
        let result = poll_desktop_events(&mut desktop, &mut latest_clock, &mut scancodes, cx,
            clock::poll_changed, |desktop, scancode| {
                if let Some(key) = decoder.decode(queue.generation(), scancode) {
                    route(key, desktop, &mut shell);
                }
            });
        // A quarantined stream may have flushed and returned Pending with
        // no byte available. Reset the live decoder in that case as well.
        decoder.resync(queue.generation());
        result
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

    fn irq_push(queue: &ScancodeQueue, byte: u8) -> bool {
        // Inject through the same actual sole-producer function in a local
        // queue, with IF clear just like IRQ1. No second global stream init.
        interrupts::without_interrupts(|| queue.push_irq(byte))
    }

    #[test_case]
    fn irq1_ring_wrap_and_full_quarantine_are_bounded_and_do_not_replay() {
        let queue = ScancodeQueue::new();
        assert_eq!(queue.generation(), 0);
        for byte in 0..100 { assert!(irq_push(&queue, byte)); }
        for byte in 0..37 { assert_eq!(dequeue_scancode(&queue), Some(byte)); }
        for byte in 100..137 { assert!(irq_push(&queue, byte)); }
        for byte in 37..137 { assert_eq!(dequeue_scancode(&queue), Some(byte)); }
        assert_eq!(dequeue_scancode(&queue), None);
        assert_eq!(queue.generation(), 0);

        for byte in 0..100 { assert!(irq_push(&queue, byte)); }
        let head = queue.head.load(Ordering::Relaxed);
        let tail = queue.tail.load(Ordering::Relaxed);
        assert_eq!(ScancodeQueue::next(tail), head);
        // Read a still-occupied head without publishing its release. A
        // producer observing this state must return, not wait or overwrite.
        assert_eq!(queue.bytes[head].load(Ordering::Relaxed), 0);
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = Waker::from(count.clone());
        queue.waker.register(&waker);
        assert!(!irq_push(&queue, 0xfd));  // full: loss starts the episode
        assert_eq!(count.0.load(Ordering::Relaxed), 1);
        assert_eq!(queue.rejected.load(Ordering::Relaxed), 1);
        assert_eq!(queue.head.load(Ordering::Relaxed), head);
        assert_eq!(queue.tail.load(Ordering::Relaxed), tail);
        assert_eq!(queue.bytes[head].load(Ordering::Relaxed), 0);
        queue.waker.register(&waker);
        assert!(!irq_push(&queue, 0xfe));  // quarantine: still reject
        assert_eq!(count.0.load(Ordering::Relaxed), 2);
        assert!(!irq_push(&queue, 0xff));
        assert_eq!(count.0.load(Ordering::Relaxed), 2); // coalesced wake
        assert_eq!(queue.rejected.load(Ordering::Relaxed), 3);
        assert_eq!(queue.generation(), 0);
        assert!(interrupts::are_enabled());
        assert_eq!(dequeue_scancode(&queue), None); // O(1) invalidates all 100
        assert!(interrupts::are_enabled());
        assert_eq!(queue.head.load(Ordering::Relaxed), tail);
        assert_eq!(queue.rejected.load(Ordering::Relaxed), 0);
        assert_eq!(queue.generation(), 1);
        assert_eq!(dequeue_scancode(&queue), None);
        assert_eq!(queue.generation(), 1);

        // Full useful capacity is available again, including wrap, and
        // every accepted byte since the reset is delivered exactly once.
        for byte in 100..200 { assert!(irq_push(&queue, byte)); }
        for byte in 100..200 { assert_eq!(dequeue_scancode(&queue), Some(byte)); }
        assert_eq!(dequeue_scancode(&queue), None);
        assert_eq!(queue.generation(), 1);
        for byte in 0..100 { assert!(irq_push(&queue, byte)); }
        assert!(!irq_push(&queue, 0xaa));
        interrupts::without_interrupts(|| {
            // Explicit boundary fixture for the counter only; the ring has
            // genuinely overflowed above. The real producer must saturate.
            queue.rejected.store(u64::MAX, Ordering::Relaxed);
            assert!(!queue.push_irq(0xab));
            assert_eq!(queue.rejected.load(Ordering::Relaxed), u64::MAX);
            assert_eq!(dequeue_scancode(&queue), None);
            assert!(!interrupts::are_enabled());
        });
        assert!(interrupts::are_enabled());
        assert_eq!(queue.rejected.load(Ordering::Relaxed), 0);
        assert_eq!(queue.generation(), 2);
        assert!(irq_push(&queue, 0x30));
        assert_eq!(dequeue_scancode(&queue), Some(0x30));
        assert_eq!(dequeue_scancode(&queue), None);
    }

    #[test_case]
    fn irq1_fast_register_recheck_and_loss_notifications_restore_if() {
        let queue = ScancodeQueue::new();
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = Waker::from(count.clone());
        let mut cx = Context::from_waker(&waker);

        assert_eq!(queue.poll_with(&mut cx, || {}), Poll::Pending);
        assert!(interrupts::are_enabled());
        assert!(irq_push(&queue, 0x1e));
        assert_eq!(count.0.load(Ordering::Relaxed), 1);
        assert_eq!(queue.poll_with(&mut cx, || panic!("not the fast path")),
            Poll::Ready(Some(0x1e)));
        assert!(interrupts::are_enabled());

        // An arrival after registration, before the second real pop.
        assert_eq!(queue.poll_with(&mut cx, || {
            assert!(interrupts::are_enabled()); // not inside the pop mask
            assert!(irq_push(&queue, 0x9e));
        }), Poll::Ready(Some(0x9e)));
        assert!(interrupts::are_enabled());
        assert_eq!(count.0.load(Ordering::Relaxed), 2);

        // A full episode formed between registration and recheck must
        // invalidate the backlog, notify once, and not return a stale byte.
        assert_eq!(queue.poll_with(&mut cx, || {
            for byte in 0..100 { assert!(irq_push(&queue, byte)); }
            assert!(!irq_push(&queue, 0xaa));
        }), Poll::Pending);
        assert!(interrupts::are_enabled());
        assert_eq!(count.0.load(Ordering::Relaxed), 3);
        assert_eq!(queue.generation(), 1);
        assert_eq!(queue.rejected.load(Ordering::Relaxed), 0);
        assert_eq!(dequeue_scancode(&queue), None);

        interrupts::without_interrupts(|| {
            assert_eq!(queue.poll_with(&mut cx, || {
                assert!(!interrupts::are_enabled());
                assert!(queue.push_irq(0x30));
            }), Poll::Ready(Some(0x30)));
            assert!(!interrupts::are_enabled());
        });
        assert!(interrupts::are_enabled());
        assert_eq!(count.0.load(Ordering::Relaxed), 4);
        assert_eq!(queue.generation(), 1);
    }

    #[test_case]
    fn irq1_loss_resets_live_shift_and_extended_prefix_before_new_input() {
        let queue = ScancodeQueue::new();
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = Waker::from(count);
        let mut cx = Context::from_waker(&waker);
        let mut decoder = DesktopDecoder::new(queue.generation());
        // Genuine Set1 make: without a later release, Shift is held.
        let _ = decoder.decode(queue.generation(), 0x2a);
        assert_eq!(decoder.decode(queue.generation(), 0x1e), Some(DecodedKey::Unicode('A')));
        let _ = decoder.decode(queue.generation(), 0x9e);
        for _ in 0..100 { assert!(irq_push(&queue, 0x1e)); }
        assert!(!irq_push(&queue, 0xaa)); // lost Shift release
        assert_eq!(queue.rejected.load(Ordering::Relaxed), 1);

        // A fresh make arrives after the real flush, during register/recheck,
        // before any empty-poll decoder resync. decode() itself must reset.
        let byte = match queue.poll_with(&mut cx, || {
            assert_eq!(queue.generation(), 1);
            assert!(irq_push(&queue, 0x1e));
        }) {
            Poll::Ready(Some(byte)) => byte,
            _ => panic!("new byte must survive recovery"),
        };
        assert_eq!(decoder.generation, 0);
        assert_eq!(decoder.decode(queue.generation(), byte), Some(DecodedKey::Unicode('a')));
        assert_eq!(decoder.generation, 1);
        for byte in [0x9e, 0x30, 0xb0] { assert!(irq_push(&queue, byte)); }
        let mut seen = Vec::new();
        let mut input = stream::poll_fn(|cx| queue.poll_with(cx, || {}));
        assert_eq!(poll_scancode_batch(&mut input, &mut cx, |byte| {
            if let Some(DecodedKey::Unicode(ch)) = decoder.decode(queue.generation(), byte) {
                seen.push(ch);
            }
        }), Poll::Pending);
        decoder.resync(queue.generation()); // same end-of-poll path as desktop
        assert_eq!(seen, ['b']);

        // Now lose the continuation of an E0 sequence. An empty poll also
        // resets the live decoder before any later physical key is accepted.
        assert_eq!(decoder.decode(queue.generation(), 0xe0), None);
        for _ in 0..100 { assert!(irq_push(&queue, 0x30)); }
        assert!(!irq_push(&queue, 0x48));
        assert_eq!(poll_scancode_batch(&mut input, &mut cx, |_| panic!("no stale replay")),
            Poll::Pending);
        assert_eq!(decoder.generation, 1);
        assert_eq!(queue.generation(), 2);
        decoder.resync(queue.generation());
        assert_eq!(decoder.generation, 2);
        for byte in [0x1e, 0x9e, 0x30, 0xb0] { assert!(irq_push(&queue, byte)); }
        seen.clear();
        assert_eq!(poll_scancode_batch(&mut input, &mut cx, |byte| {
            if let Some(DecodedKey::Unicode(ch)) = decoder.decode(queue.generation(), byte) {
                seen.push(ch);
            }
        }), Poll::Pending);
        decoder.resync(queue.generation());
        assert_eq!(seen, ['a', 'b']);
        assert_eq!(queue.generation(), 2);

        // Set1 also has a distinct Extended2 state for E1 (Pause sequence).
        // Lose its genuine 0x1d continuation, then ensure the first new
        // normal make is decoded normally rather than as an E1 suffix.
        assert_eq!(decoder.decode(queue.generation(), 0xe1), None);
        for _ in 0..100 { assert!(irq_push(&queue, 0x30)); }
        assert!(!irq_push(&queue, 0x1d));
        let byte = match queue.poll_with(&mut cx, || {
            assert_eq!(queue.generation(), 3);
            assert!(irq_push(&queue, 0x1e));
        }) {
            Poll::Ready(Some(byte)) => byte,
            _ => panic!("new byte must survive E1 recovery"),
        };
        assert_eq!(decoder.decode(queue.generation(), byte), Some(DecodedKey::Unicode('a')));
        for byte in [0x9e, 0x30, 0xb0] { assert!(irq_push(&queue, byte)); }
        seen.clear();
        assert_eq!(poll_scancode_batch(&mut input, &mut cx, |byte| {
            if let Some(DecodedKey::Unicode(ch)) = decoder.decode(queue.generation(), byte) {
                seen.push(ch);
            }
        }), Poll::Pending);
        decoder.resync(queue.generation());
        assert_eq!(seen, ['b']);
        assert_eq!(queue.generation(), 3);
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

#[cfg(test)]
mod editor_regression_tests {
    use super::*;
    use super::tests::{edit_raw, edit_text, editor_vga, editor_text_at};

    #[test_case]
    fn editor_regression_actual_owned_state_and_future_size_are_bounded() {
        use core::mem::{size_of, size_of_val};
        use crate::editor::{EditorBuffer, EditorSession};
        let memory = MemoryStats { regions: 0, bytes: 0 };
        // Construct the real Future without polling: no global queue
        // initialization, extra executor task, or new production instrumentation.
        let future = run_desktop(memory);
        let clock_future = clock::run_clock();
        let buffer_size = size_of::<EditorBuffer>();
        let session_size = size_of::<EditorSession>();
        let desktop_size = size_of::<Desktop>();
        let shell_size = size_of::<Shell>();
        let desktop_future_size = size_of_val(&future);
        let clock_future_size = size_of_val(&clock_future);
        assert_eq!(buffer_size, 1048);
        assert!(session_size >= buffer_size && session_size <= buffer_size + 64);
        assert!(desktop_size >= session_size && desktop_size <= session_size + 256);
        assert!(shell_size <= 2048);
        assert!(desktop_future_size >= desktop_size && desktop_future_size <= 8192);
        assert!(clock_future_size > 0 && clock_future_size <= 1024);
        // Inline actual measurements before the runner prints its own [ok].
        crate::serial_print!("OS68_SIZE buffer={} session={} desktop={} shell={} desktop_future={} clock_future={} heap={}...\t",
            buffer_size, session_size, desktop_size, shell_size, desktop_future_size, clock_future_size, crate::allocator::HEAP_SIZE);
        drop(future);
        drop(clock_future);
    }

    #[test_case]
    fn editor_regression_twenty_set1_open_save_close_cycles_keep_one_file_and_palette() {
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut desktop = Desktop::new(memory);
        let mut shell = Shell::new(memory);
        let mut decoder = DesktopDecoder::new(0);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x1c);
        edit_text(&mut decoder, &mut desktop, &mut shell, "color 0a\n");
        for cycle in 0..20 {
            edit_text(&mut decoder, &mut desktop, &mut shell, "edit cycle.txt\n");
            assert_eq!(desktop.screen(), Screen::Editor);
            // Existing document starts at cursor0. Replace the exact previous
            // three bytes, or do nothing on the initial empty NEW.
            for _ in 0..3 { edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe053); }
            let text = alloc::format!("v{:02}",cycle);
            edit_text(&mut decoder, &mut desktop, &mut shell, &text);
            edit_raw(&mut decoder, &mut desktop, &mut shell, 0x3c);
            edit_raw(&mut decoder, &mut desktop, &mut shell, 0x3c);
            editor_text_at(8,17,b"SAVED");
            if cycle % 2 == 0 {
                edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
            } else {
                edit_raw(&mut decoder, &mut desktop, &mut shell, 0x2d); // unsaved x
                edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
                edit_text(&mut decoder, &mut desktop, &mut shell, "n");
                edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
                edit_text(&mut decoder, &mut desktop, &mut shell, "y");
            }
            assert_eq!(desktop.screen(), Screen::Terminal);
            let session = shell.open_editor("CYCLE.TXT").unwrap();
            assert_eq!(session.name(), "cycle.txt");
            assert_eq!(session.buffer().bytes(), text.as_bytes());
            assert!(!session.is_new());
            let frame = editor_vga();
            let plain: alloc::vec::Vec<_> = frame.iter().map(|w| *w as u8).collect();
            assert_eq!(plain.windows(4).filter(|s| *s == b"os> ").count(),1);
            assert_eq!(frame[24*80+5]>>8,0x0a);
            edit_text(&mut decoder, &mut desktop, &mut shell, "dir\n");
            editor_text_at(0,22,b"cycle.txt  3 bytes");
            editor_text_at(0,23,b"Files: 1  Bytes: 3");
        }
        edit_text(&mut decoder, &mut desktop, &mut shell, "history\n");
        for y in 16..24 {
            editor_text_at(0,y,if (y-16)%2==0 {b"edit cycle.txt"} else {b"dir"});
        }
    }

    #[test_case]
    fn editor_regression_set1_write_edit_copy_rename_delete_and_wrapped_type_exact_bytes() {
        let memory = MemoryStats { regions: 0, bytes: 0 };
        let mut desktop = Desktop::new(memory);
        let mut shell = Shell::new(memory);
        let mut decoder = DesktopDecoder::new(0);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x1c);
        edit_text(&mut decoder, &mut desktop, &mut shell, "touch src\nwrite src seed\nedit src\n");
        for _ in 0..4 { edit_raw(&mut decoder, &mut desktop, &mut shell, 0xe053); }
        let mut payload = [b' ';130];
        for i in 1..129 { payload[i] = if i%7==0 {b' '} else {b'a'+(i%26) as u8}; }
        // Edge spaces must survive, even when crossing both 64-char visual
        // editor rows and the 80-char terminal wrap.
        edit_text(&mut decoder, &mut desktop, &mut shell, core::str::from_utf8(&payload).unwrap());
        editor_text_at(62,17,b"130/512");
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x3c);
        edit_raw(&mut decoder, &mut desktop, &mut shell, 0x01);
        edit_text(&mut decoder, &mut desktop, &mut shell, "copy src spare\nrename spare renamed\ndel src\ntype renamed\n");
        let saved = shell.open_editor("RENAMED").unwrap();
        assert_eq!(saved.name(),"renamed");
        assert_eq!(saved.buffer().bytes(), &payload);
        assert!(shell.open_editor("src").unwrap().is_new());
        assert!(shell.open_editor("spare").unwrap().is_new());
        let words = editor_vga();
        for x in 0..80 {
            assert_eq!(words[22*80+x] as u8, payload[x]);
            assert_eq!(words[23*80+x] as u8, payload.get(80+x).copied().unwrap_or(b' '));
        }
        editor_text_at(0,24,b"os> ");
        edit_text(&mut decoder, &mut desktop, &mut shell, "dir\n");
        editor_text_at(0,22,b"renamed  130 bytes");
        editor_text_at(0,23,b"Files: 1  Bytes: 130");
    }

    fn file_delete_frame(d: &Desktop, base: &[u16;2000], name: &str, error: Option<&str>, clock: &[u8;8]) {
        assert_eq!(d.screen(), Screen::FileManager);
        let mut expected = *base;
        let put = |cells: &mut [u16;2000], x: usize, y: usize, text: &[u8], attr: u8| {
            for (i,&byte) in text.iter().enumerate() { cells[y*80+x+i]=u16::from_le_bytes([byte,attr]); }
        };
        put(&mut expected,56,0,clock,0x70);
        put(&mut expected,13,20,name.as_bytes(),0x70);
        put(&mut expected,39,20,b"Delete? Y/N",0x70);
        if let Some(message)=error {put(&mut expected,14,21,message.as_bytes(),0x70);}
        expected[24*80..].fill(0x3020);
        put(&mut expected,1,24,b"Y Delete    N/Esc Cancel",0x30);
        let actual=editor_vga();
        for i in 0..2000 {
            assert_eq!(actual[i],expected[i],"file delete dialog cell {}",i);
        }
    }

    #[test_case]
    fn set1_file_manager_delete_modal_exact_cancel_and_selection_after_each_removal() {
        let memory=MemoryStats { regions:0, bytes:0 };
        let mut d=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        let mut decoder=DesktopDecoder::new(0);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_text(&mut decoder,&mut d,&mut shell,"color 0a\necho seed\n");
        let canonical="MixedCaseAbcdefghijk1234";
        assert_eq!(canonical.len(),24);
        for (name, byte) in [("first",b'A'),(canonical,b'B'),("third",b'C'),("last",b'D')] {
            let mut session=shell.open_editor(name).unwrap();
            session.buffer_mut().insert(byte).unwrap();
            shell.save_editor(&mut session).unwrap();
        }
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        let selected=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x42);
        file_delete_frame(&d,&selected,canonical,None,b"--:--:--");
        let before=editor_vga();
        for code in [0x42,0x1c,0xe048,0xe050,0xe047,0xe04f,0x3c,0x3f,0x40,0x2d,0x0e,0x0f] {
            edit_raw(&mut decoder,&mut d,&mut shell,code);
            assert_eq!(editor_vga(),before);
        }
        d.update_clock(*b"12:34:56");
        file_delete_frame(&d,&selected,canonical,None,b"12:34:56");
        edit_text(&mut decoder,&mut d,&mut shell,"n");
        let mut updated=selected;
        for (i,&b) in b"12:34:56".iter().enumerate(){updated[56+i]=u16::from_le_bytes([b,0x70]);}
        assert_eq!(editor_vga(),updated);
        for code in [0x31,0x01] {
            edit_raw(&mut decoder,&mut d,&mut shell,0x42);
            if code==0x31 {
                for b in [0x2a,0x31,0xb1,0xaa] {if let Some(k)=decoder.decode(0,b){route(k,&mut d,&mut shell);}}
            } else {edit_raw(&mut decoder,&mut d,&mut shell,code);}
            assert_eq!(editor_vga(),updated);
        }
        assert_eq!(shell.file_list().len(),4);
        for (name, byte) in [("first",b'A'),(canonical,b'B'),("third",b'C'),("last",b'D')] {
            assert_eq!(shell.open_editor(name).unwrap().buffer().bytes(),&[byte]);
        }
        edit_raw(&mut decoder,&mut d,&mut shell,0x42);
        for b in [0x2a,0x15,0x95,0xaa] {if let Some(k)=decoder.decode(0,b){route(k,&mut d,&mut shell);}}
        assert_eq!(shell.file_list().iter().map(|e|e.name()).collect::<alloc::vec::Vec<_>>(),["first","third","last"]);
        editor_text_at(11,4,b">");
        editor_text_at(14,4,b"third");
        let after=editor_vga();
        edit_text(&mut decoder,&mut d,&mut shell,"yy");
        assert_eq!(editor_vga(),after);
        assert!(shell.open_existing_editor(crate::ramfs::Name::parse(canonical).unwrap()).is_err());
        edit_raw(&mut decoder,&mut d,&mut shell,0xe047);
        edit_raw(&mut decoder,&mut d,&mut shell,0x42);
        edit_text(&mut decoder,&mut d,&mut shell,"y");
        editor_text_at(11,3,b">");
        editor_text_at(14,3,b"third");
        assert_eq!(shell.open_editor("third").unwrap().buffer().bytes(),b"C");
        assert_eq!(shell.open_editor("last").unwrap().buffer().bytes(),b"D");
        edit_raw(&mut decoder,&mut d,&mut shell,0xe04f);
        edit_raw(&mut decoder,&mut d,&mut shell,0x42);
        edit_text(&mut decoder,&mut d,&mut shell,"y");
        editor_text_at(11,3,b">");
        editor_text_at(14,3,b"third");
        edit_raw(&mut decoder,&mut d,&mut shell,0x42);
        edit_text(&mut decoder,&mut d,&mut shell,"y");
        assert_eq!(shell.file_list().len(),0);
        editor_text_at(14,3,b"No files. F2 New");
        let empty=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x42);
        edit_text(&mut decoder,&mut d,&mut shell,"y");
        assert_eq!(editor_vga(),empty);
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        edit_text(&mut decoder,&mut d,&mut shell,"new\n");
        editor_text_at(11,3,b">");
        assert_eq!(shell.file_list().len(),1);
        assert_eq!(shell.file_list().get(0).unwrap().name(),"new");
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_text(&mut decoder,&mut d,&mut shell,"history\n");
        editor_text_at(0,22,b"color 0a");
        editor_text_at(0,23,b"echo seed");
    }

    #[test_case]
    fn set1_file_manager_delete_full_directory_and_stale_captured_name() {
        let memory=MemoryStats { regions:0, bytes:0 };
        let mut d=Desktop::new(memory);
        let mut shell=Shell::new(memory);
        let mut decoder=DesktopDecoder::new(0);
        let names=["a","b","c","d","e","f","g","h","i","j","k","l","m","n","o","p"];
        for (i,name) in names.iter().enumerate() {
            let mut session=shell.open_editor(name).unwrap();
            session.buffer_mut().insert(b'A'+i as u8).unwrap();
            shell.save_editor(&mut session).unwrap();
        }
        edit_raw(&mut decoder,&mut d,&mut shell,0xe048);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0xe050);
        let original=editor_vga();
        edit_raw(&mut decoder,&mut d,&mut shell,0x42);
        file_delete_frame(&d,&original,"b",None,b"--:--:--");
        // Controlled same-Shell change after capturing b: no real second
        // task can modify the catalogue during this modal. Exercise the
        // missing-name error, rather than mistakenly deleting by its index.
        for ch in "del b\n".chars() {let _=shell.on_char(ch);}
        edit_text(&mut decoder,&mut d,&mut shell,"y");
        file_delete_frame(&d,&original,"b",Some("Not found"),b"--:--:--");
        assert_eq!(shell.file_list().len(),15);
        for (i,name) in names.iter().enumerate().filter(|(i,_)|*i!=1) {
            assert_eq!(shell.open_editor(name).unwrap().buffer().bytes(),&[b'A'+i as u8]);
        }
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        assert_eq!(editor_vga(),original);
        // Reenter the list from menu to refresh stale metadata and fill it.
        edit_raw(&mut decoder,&mut d,&mut shell,0x01);
        edit_raw(&mut decoder,&mut d,&mut shell,0x1c);
        edit_raw(&mut decoder,&mut d,&mut shell,0x3c);
        edit_text(&mut decoder,&mut d,&mut shell,"new\n");
        assert_eq!(shell.file_list().len(),16);
        editor_text_at(11,18,b">");
        edit_raw(&mut decoder,&mut d,&mut shell,0xe047);
        edit_raw(&mut decoder,&mut d,&mut shell,0x42);
        edit_text(&mut decoder,&mut d,&mut shell,"y");
        assert_eq!(shell.file_list().len(),15);
        assert_eq!(shell.file_list().get(0).unwrap().name(),"c");
        editor_text_at(11,3,b">");
        assert_eq!(shell.open_editor("c").unwrap().buffer().bytes(),b"C");
    }
}

#[cfg(test)]
mod file_manager_regression_tests {
    use super::*;
    use super::tests::{edit_raw, edit_text, editor_vga, editor_text_at};

    fn assert_catalogue(shell:&Shell, expected:&[(&str,&str)]) {
        let list=shell.file_list();
        assert_eq!(list.len(),expected.len());
        assert_eq!(list.total_bytes(),expected.iter().map(|(_,text)|text.len()).sum::<usize>());
        for (i,(name,text)) in expected.iter().enumerate() {
            let entry=list.get(i).unwrap();
            assert_eq!((entry.name(),entry.bytes()),(*name,text.len()));
            let session=shell.open_existing_editor(crate::ramfs::Name::parse(name).unwrap()).unwrap();
            assert_eq!(session.name(),*name);
            assert_eq!(session.buffer().bytes(),text.as_bytes());
        }
        assert!(list.get(expected.len()).is_none());
    }

    fn assert_selected(d:&Desktop,index:usize,name:&str) {
        assert_eq!(d.screen(),Screen::FileManager);
        let frame=editor_vga();
        for row in 3..19 {
            assert_eq!(frame[row*80+11] as u8,if row==3+index{b'>'}else{b' '});
        }
        assert_eq!(frame[(3+index)*80+11]>>8,0x30);
        editor_text_at(14,3+index,name.as_bytes());
    }

    #[test_case]
    fn file_manager_regression_twenty_set1_full_lifecycles_one_shell_and_history() {
        let memory=MemoryStats { regions:0, bytes:0 };
        let mut d=Desktop::new(memory);
        let mut s=Shell::new(memory);
        let mut decoder=DesktopDecoder::new(0);
        edit_raw(&mut decoder,&mut d,&mut s,0x1c);
        edit_text(&mut decoder,&mut d,&mut s,"color 0a\ntouch keep\nwrite keep sentinel\n");
        edit_raw(&mut decoder,&mut d,&mut s,0x01);
        edit_raw(&mut decoder,&mut d,&mut s,0xe048);
        edit_raw(&mut decoder,&mut d,&mut s,0x1c);
        assert_selected(&d,0,"keep");
        let initial=editor_vga();
        for i in 0..20 {
            let text=alloc::format!("cycle{:02}",i);
            let modified=alloc::format!("{}x",text);
            // Create then save the actual content via the same File Manager
            // and existing Editor; the create-Enter must not open it itself.
            edit_raw(&mut decoder,&mut d,&mut s,0x3c);
            edit_text(&mut decoder,&mut d,&mut s,"source\n");
            assert_selected(&d,1,"source");
            assert_catalogue(&s,&[("keep","sentinel"),("source","")]);
            edit_raw(&mut decoder,&mut d,&mut s,0x1c);
            assert_eq!(d.screen(),Screen::Editor);
            edit_text(&mut decoder,&mut d,&mut s,&text);
            edit_raw(&mut decoder,&mut d,&mut s,0x3c);
            editor_text_at(8,17,b"SAVED");
            edit_raw(&mut decoder,&mut d,&mut s,0x01);
            assert_selected(&d,1,"source");
            assert_catalogue(&s,&[("keep","sentinel"),("source",&text)]);
            edit_raw(&mut decoder,&mut d,&mut s,0x3f);
            edit_text(&mut decoder,&mut d,&mut s,"copy\n");
            assert_selected(&d,2,"copy");
            assert_catalogue(&s,&[("keep","sentinel"),("source",&text),("copy",&text)]);
            edit_raw(&mut decoder,&mut d,&mut s,0xe048);
            edit_raw(&mut decoder,&mut d,&mut s,0x1c);
            edit_raw(&mut decoder,&mut d,&mut s,0xe04f);
            edit_text(&mut decoder,&mut d,&mut s,"x");
            edit_raw(&mut decoder,&mut d,&mut s,0x3c);
            edit_raw(&mut decoder,&mut d,&mut s,0x01);
            assert_selected(&d,1,"source");
            assert_catalogue(&s,&[("keep","sentinel"),("source",&modified),("copy",&text)]);
            edit_raw(&mut decoder,&mut d,&mut s,0xe050);
            edit_raw(&mut decoder,&mut d,&mut s,0x40);
            edit_text(&mut decoder,&mut d,&mut s,"renamed\n");
            assert_selected(&d,2,"renamed");
            assert_catalogue(&s,&[("keep","sentinel"),("source",&modified),("renamed",&text)]);
            let before=editor_vga();
            // Cancel a deletion every cycle and verify all words/contents.
            edit_raw(&mut decoder,&mut d,&mut s,0x42);
            edit_text(&mut decoder,&mut d,&mut s,"n");
            assert_eq!(editor_vga(),before);
            assert_catalogue(&s,&[("keep","sentinel"),("source",&modified),("renamed",&text)]);
            edit_raw(&mut decoder,&mut d,&mut s,0xe048);
            edit_raw(&mut decoder,&mut d,&mut s,0x42);
            edit_text(&mut decoder,&mut d,&mut s,"y");
            assert_selected(&d,1,"renamed");
            assert_catalogue(&s,&[("keep","sentinel"),("renamed",&text)]);
            edit_text(&mut decoder,&mut d,&mut s,"yy");
            assert_catalogue(&s,&[("keep","sentinel"),("renamed",&text)]);
            edit_raw(&mut decoder,&mut d,&mut s,0x42);
            edit_text(&mut decoder,&mut d,&mut s,"y");
            assert_selected(&d,0,"keep");
            assert_catalogue(&s,&[("keep","sentinel")]);
            // Stale status, field, cursor or marker must never survive.
            assert_eq!(editor_vga(),initial);
        }
        edit_raw(&mut decoder,&mut d,&mut s,0x01);
        edit_raw(&mut decoder,&mut d,&mut s,0xe050);
        edit_raw(&mut decoder,&mut d,&mut s,0x1c);
        assert_eq!(d.screen(),Screen::Terminal);
        let frame=editor_vga();
        assert_eq!(frame[24*80+5]>>8,0x0a);
        edit_text(&mut decoder,&mut d,&mut s,"history\n");
        editor_text_at(0,21,b"color 0a");
        editor_text_at(0,22,b"touch keep");
        editor_text_at(0,23,b"write keep sentinel");
        edit_text(&mut decoder,&mut d,&mut s,"dir\n");
        editor_text_at(0,22,b"keep  8 bytes");
        editor_text_at(0,23,b"Files: 1  Bytes: 8");
        edit_text(&mut decoder,&mut d,&mut s,"type keep\n");
        editor_text_at(0,23,b"sentinel");
        editor_text_at(0,24,b"os> ");
    }
}
