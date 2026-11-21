//! Desktop navigation and its VGA menu. Input decoding stays outside this module.
use crate::calculator::Calculator;
use crate::stats::MemoryStats;
use crate::vga_buffer::{with_frame, Color, ColorCode, Frame};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Terminal,
    Calculator,
    SystemInfo,
}

#[derive(Clone, Copy)]
pub enum MenuKey {
    Up,
    Down,
    Enter,
    Escape,
}

const APPS: [(Screen, &str); 3] = [
    (Screen::Terminal, "Terminal"),
    (Screen::Calculator, "Calculator"),
    (Screen::SystemInfo, "System Info"),
];

pub struct Desktop {
    screen: Screen,
    choice: usize,
    calculator: Calculator,
    memory: MemoryStats,
    sample_ticks: u64,
    clock_text: [u8; 8],
}

fn draw_clock(f: &mut Frame<'_>, text: &[u8; 8]) {
    let face = ColorCode::new(Color::Black, Color::LightGray);
    for (i, &byte) in text.iter().enumerate() {
        f.cell(56 + i, 0, byte, face);
    }
}

fn draw_base(f: &mut Frame<'_>, clock_text: &[u8; 8]) -> (ColorCode, ColorCode, ColorCode) {
    let ground = ColorCode::new(Color::LightGray, Color::Blue);
    let face = ColorCode::new(Color::Black, Color::LightGray);
    let cyan = ColorCode::new(Color::Black, Color::Cyan);
    let shadow = ColorCode::new(Color::Black, Color::Black);
    f.fill(0, 0, 80, 25, b' ', ground);
    f.fill(0, 0, 80, 1, b' ', face);
    f.text(1, 0, "SadulOS", face);
    draw_clock(f, clock_text);
    f.text(70, 0, "VGA 80x25", face);
    f.fill(0, 24, 80, 1, b' ', cyan);
    (face, cyan, shadow)
}

// Stream the formatted ASCII fields straight into the current frame. No heap,
// second writer lock, terminal print, or change to the terminal cursor.
fn field(f: &mut Frame<'_>, x: usize, y: usize, color: ColorCode, args: core::fmt::Arguments<'_>) {
    use core::fmt::{self, Write};
    struct Field<'a, 'b> {
        frame: &'a mut Frame<'b>,
        x: usize,
        y: usize,
        color: ColorCode,
    }
    impl Write for Field<'_, '_> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            self.frame.text(self.x, self.y, s, self.color);
            self.x = self.x.saturating_add(s.len());
            Ok(())
        }
    }
    let mut out = Field { frame: f, x, y, color };
    out.write_fmt(args).expect("infallible VGA field");
}

impl Desktop {
    pub fn new(memory: MemoryStats) -> Self {
        Self { screen: Screen::Menu, choice: 0, calculator: Calculator::new(), memory, sample_ticks: 0, clock_text: *b"--:--:--" }
    }

    /// The desktop is the only owner of the display. Terminal has no header:
    /// remember the latest value there without touching any VGA cell.
    pub(crate) fn update_clock(&mut self, text: [u8; 8]) {
        if self.clock_text == text { return; }
        self.clock_text = text;
        if self.screen != Screen::Terminal {
            with_frame(|f| draw_clock(f, &self.clock_text));
        }
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn selected(&self) -> Screen {
        APPS[self.choice].0
    }

    /// Return true only if the active screen or selection changed.
    pub fn navigate(&mut self, key: MenuKey) -> bool {
        match (self.screen, key) {
            (Screen::Menu, MenuKey::Up) => {
                self.choice = (self.choice + APPS.len() - 1) % APPS.len();
            }
            (Screen::Menu, MenuKey::Down) => self.choice = (self.choice + 1) % APPS.len(),
            (Screen::Menu, MenuKey::Enter) => {
                self.screen = self.selected();
                if self.screen == Screen::SystemInfo { self.sample_ticks = crate::interrupts::ticks(); }
            }
            (Screen::Menu, MenuKey::Escape) => return false,
            (Screen::Calculator, MenuKey::Escape) => {
                self.calculator = Calculator::new();
                self.screen = Screen::Menu;
            }
            (_, MenuKey::Escape) => self.screen = Screen::Menu,
            _ => return false,
        }
        true
    }

    pub fn calculator_mut(&mut self) -> &mut Calculator {
        &mut self.calculator
    }

    pub fn render_calculator(&self) {
        with_frame(|f| {
            let (face, cyan, shadow) = draw_base(f, &self.clock_text);
            f.window(16, 6, 48, 13, face, shadow);
            f.text(34, 6, " Calculator ", face);
            f.text(20, 9, "Expression:", face);
            f.fill(20, 10, 25, 1, b' ', cyan);
            let input = self.calculator.input();
            f.text(20, 10, input, cyan);
            f.cell(20 + input.len(), 10, b'_', cyan);
            match self.calculator.answer() {
                Some(Ok(value)) => field(f, 20, 13, face, format_args!("Result: {}", value)),
                Some(Err(error)) => {
                    f.text(20, 13, "Error:", face);
                    f.text(27, 13, error.message(), face);
                }
                None => f.text(20, 13, "Result:", face),
            }
            f.text(1, 24, "0-9  + - * /   Backspace  Erase   Enter  Calculate   Esc  Menu", cyan);
        });
    }

    /// Only the active System Info window reacts to a refresh request.
    pub fn refresh_info(&mut self, key: char) -> bool {
        if self.screen == Screen::SystemInfo && matches!(key, 'r' | 'R') {
            self.sample_ticks = crate::interrupts::ticks();
            true
        } else {
            false
        }
    }

    pub fn render_system_info(&self) {
        if self.screen != Screen::SystemInfo { return; }
        with_frame(|f| {
            let (face, cyan, shadow) = draw_base(f, &self.clock_text);
            f.window(16, 6, 48, 13, face, shadow);
            f.text(33, 6, " System Info ", face);
            f.text(20, 8, "OS: SadulOS", face);
            f.text(20, 9, "Architecture: x86_64", face);
            f.text(20, 10, "Display: VGA 80x25", face);
            field(f, 20, 12, face, format_args!("Usable at boot: {} MiB", self.memory.bytes / 1_048_576));
            field(f, 20, 14, face, format_args!("Regions: {}", self.memory.regions));
            field(f, 20, 16, face, format_args!("Ticks: {}", self.sample_ticks));
            f.text(1, 24, "R  Refresh", cyan);
            f.text(28, 24, "Esc  Menu", cyan);
        });
    }

    pub fn render_menu(&self) {
        with_frame(|f| {
            let (face, cyan, shadow) = draw_base(f, &self.clock_text);
            f.text(1, 24, "Up/Down  Select", cyan);
            f.text(28, 24, "Enter  Open", cyan);
            f.text(59, 24, "Esc  Menu", cyan);

            f.window(22, 8, 36, 9, face, shadow);
            f.text(33, 8, " Applications ", face);
            for (index, &(_, label)) in APPS.iter().enumerate() {
                let y = 11 + index;
                let color = if index == self.choice {
                    f.fill(24, y, 32, 1, b' ', cyan);
                    f.cell(26, y, b'>', cyan);
                    cyan
                } else {
                    face
                };
                f.text(29, y, label, color);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test_case]
    fn menu_cycles_and_keeps_selection_after_every_app() {
        let mut d = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        assert_eq!(d.screen(), Screen::Menu);
        assert_eq!(d.selected(), Screen::Terminal);
        assert!(!d.navigate(MenuKey::Escape));
        assert!(d.navigate(MenuKey::Up));
        assert_eq!(d.selected(), Screen::SystemInfo);
        assert!(d.navigate(MenuKey::Down));
        for app in [Screen::Terminal, Screen::Calculator, Screen::SystemInfo].iter() {
            assert_eq!(d.selected(), *app);
            assert!(d.navigate(MenuKey::Enter));
            assert_eq!(d.screen(), *app);
            for ignored in [MenuKey::Up, MenuKey::Down, MenuKey::Enter].iter() {
                assert!(!d.navigate(*ignored));
                assert_eq!(d.screen(), *app);
            }
            assert!(d.navigate(MenuKey::Escape));
            assert_eq!(d.screen(), Screen::Menu);
            assert_eq!(d.selected(), *app);
            assert!(!d.navigate(MenuKey::Escape));
            d.navigate(MenuKey::Down);
        }
        assert_eq!(d.selected(), Screen::Terminal);
    }

    // The test runner has no heap. Snapshot assertions read the physical text
    // buffer synchronously, with IRQs excluded from render through the last read.
    fn inspect_calculator(d: &Desktop, check: impl FnOnce()) {
        x86_64::instructions::interrupts::without_interrupts(|| {
            d.render_calculator();
            let _guard = crate::vga_buffer::WRITER.lock();
            check();
        });
    }

    fn assert_vga(x: usize, y: usize, bytes: &[u8], attr: u8) {
        assert!(y < 25 && x + bytes.len() <= 80);
        for (i, &byte) in bytes.iter().enumerate() {
            let addr = (0xb8000 + 2 * (y * 80 + x + i)) as *const u16;
            // Each VGA word contains an ASCII byte and its colour attribute.
            let actual = unsafe { core::ptr::read_volatile(addr) };
            assert_eq!(actual, u16::from_le_bytes([byte, attr]), "cell ({},{})", x + i, y);
        }
    }

    #[test_case]
    fn calculator_window_edits_clears_and_reopens_in_guest_vga() {
        let mut d = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        d.navigate(MenuKey::Down);
        d.navigate(MenuKey::Enter);
        assert_eq!(d.screen(), Screen::Calculator);
        assert!(!d.calculator_mut().backspace());
        inspect_calculator(&d, || {
            assert_vga(16, 6, b"+-", 0x70);
            assert_vga(34, 6, b" Calculator ", 0x70);
            assert_vga(62, 6, b"-+", 0x70);
            assert_vga(16, 18, b"+-", 0x70);
            assert_vga(62, 18, b"-+", 0x70);
            assert_vga(64, 18, b" ", 0);
            assert_vga(17, 19, &[b' '; 48], 0);
            assert_vga(20, 10, b"_ ", 0x30);
            assert_vga(1, 24, b"0-9  + - * /   Backspace  Erase   Enter  Calculate   Esc  Menu", 0x30);
        });
        for _ in 0..24 { d.calculator_mut().push(b'9'); }
        assert!(!d.calculator_mut().push(b'8'));
        inspect_calculator(&d, || {
            assert_vga(20, 10, &[b'9'; 24], 0x30);
            assert_vga(44, 10, b"_", 0x30);
            assert_vga(45, 10, b" ", 0x70);
        });
        d.calculator_mut().enter();
        inspect_calculator(&d, || assert_vga(20, 13, b"Error: Expected number, operator, number", 0x70));
        for byte in b"3-8" { d.calculator_mut().push(*byte); }
        d.calculator_mut().enter();
        inspect_calculator(&d, || {
            assert_vga(20, 10, b"3-8_", 0x30);
            assert_vga(24, 10, &[b' '; 21], 0x30);
            assert_vga(20, 13, b"Result: -5", 0x70);
            assert_vga(30, 13, &[b' '; 30], 0x70);
        });
        d.navigate(MenuKey::Escape);
        assert_eq!(d.selected(), Screen::Calculator);
        assert_eq!(d.screen(), Screen::Menu);
        d.navigate(MenuKey::Enter);
        inspect_calculator(&d, || {
            assert_vga(20, 10, b"_", 0x30);
            assert_vga(21, 10, &[b' '; 24], 0x30);
            assert_vga(20, 13, b"Result:    ", 0x70);
        });
    }

    #[test_case]
    fn info_samples_real_timer_only_on_entry_and_refresh() {
        fn next_tick() {
            let start = crate::interrupts::ticks();
            while crate::interrupts::ticks() == start { x86_64::instructions::hlt(); }
        }
        let mut d = Desktop::new(MemoryStats { regions: 2, bytes: 126431232 });
        assert!(!d.refresh_info('R'));
        d.navigate(MenuKey::Up);
        let before = crate::interrupts::ticks();
        d.navigate(MenuKey::Enter);
        assert!(d.sample_ticks >= before && d.sample_ticks <= crate::interrupts::ticks());
        let first = d.sample_ticks;
        next_tick();
        assert!(!d.refresh_info('x'));
        assert_eq!(d.sample_ticks, first);
        for key in ['r', 'R'].iter() {
            let old = d.sample_ticks;
            next_tick();
            assert!(d.refresh_info(*key));
            assert!(d.sample_ticks > old);
        }
        d.navigate(MenuKey::Escape);
        let last = d.sample_ticks;
        next_tick();
        assert!(!d.refresh_info('r'));
        d.navigate(MenuKey::Enter);
        assert!(d.sample_ticks > last);
    }

    #[test_case]
    fn info_displays_boot_mib_and_replaces_long_fields_without_scrolling() {
        fn check(d: &Desktop, verify: impl FnOnce()) {
            x86_64::instructions::interrupts::without_interrupts(|| {
                d.render_system_info();
                let _guard = crate::vga_buffer::WRITER.lock();
                verify();
            });
        }
        let mut d = Desktop::new(MemoryStats { regions: usize::MAX, bytes: u64::MAX });
        d.navigate(MenuKey::Up);
        d.navigate(MenuKey::Enter);
        // Controlled snapshots for exact formatting; real ticks are tested separately.
        d.sample_ticks = u64::MAX;
        check(&d, || {
            assert_vga(16, 6, b"+-", 0x70);
            assert_vga(33, 6, b" System Info ", 0x70);
            assert_vga(62, 18, b"-+", 0x70);
            assert_vga(17, 19, &[b' '; 48], 0);
            assert_vga(20, 8, b"OS: SadulOS", 0x70);
            assert_vga(20, 9, b"Architecture: x86_64", 0x70);
            assert_vga(20, 10, b"Display: VGA 80x25", 0x70);
            assert_vga(20, 12, b"Usable at boot: 17592186044415 MiB", 0x70);
            assert_vga(20, 14, b"Regions: 18446744073709551615", 0x70);
            assert_vga(20, 16, b"Ticks: 18446744073709551615", 0x70);
            assert_vga(1, 24, b"R  Refresh", 0x30);
            assert_vga(28, 24, b"Esc  Menu", 0x30);
        });
        d.memory = MemoryStats { regions: 2, bytes: 1048575 };
        d.sample_ticks = 7;
        check(&d, || {
            assert_vga(20, 12, b"Usable at boot: 0 MiB             ", 0x70);
            assert_vga(20, 14, b"Regions: 2                   ", 0x70);
            assert_vga(20, 16, b"Ticks: 7                   ", 0x70);
        });
        d.memory.bytes += 1;
        check(&d, || assert_vga(20, 12, b"Usable at boot: 1 MiB ", 0x70));
        x86_64::instructions::interrupts::without_interrupts(|| {
            crate::vga_buffer::clear_screen();
            crate::print!("abc");
            d.refresh_info('r');
            d.render_system_info();
            crate::print!("X");
            let _guard = crate::vga_buffer::WRITER.lock();
            assert_vga(1, 0, b"SadulOS", 0x70);
            let addr = (0xb8000 + 2 * (24 * 80 + 3)) as *const u8;
            assert_eq!(unsafe { core::ptr::read_volatile(addr) }, b'X');
        });
    }

    fn overlay(row: &mut [u8; 80], x: usize, s: &[u8]) {
        row[x..x + s.len()].copy_from_slice(s);
    }

    #[test_case]
    fn menu_draws_all_three_choices_in_guest_vga() {
        let mut d = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        for selected in 0..3 {
            x86_64::instructions::interrupts::without_interrupts(|| {
                d.render_menu();
                // The test runner is sequential. Exclude a writer while reading
                // the mapped, aligned VGA character/attribute words as device I/O.
                let guard = crate::vga_buffer::WRITER.lock();
                for y in 0..25 {
                    let mut row = [b' '; 80];
                    let mut attrs = [0x17; 80];
                    if y == 0 {
                        attrs = [0x70; 80];
                        overlay(&mut row, 1, b"SadulOS");
                        overlay(&mut row, 56, b"--:--:--");
                        overlay(&mut row, 70, b"VGA 80x25");
                    } else if y == 24 {
                        attrs = [0x30; 80];
                        overlay(&mut row, 1, b"Up/Down  Select");
                        overlay(&mut row, 28, b"Enter  Open");
                        overlay(&mut row, 59, b"Esc  Menu");
                    }
                    if (9..=17).contains(&y) {
                        for a in &mut attrs[23..59] { *a = 0x00; }
                    }
                    if (8..=16).contains(&y) {
                        for a in &mut attrs[22..58] { *a = 0x70; }
                        if y == 8 || y == 16 {
                            row[22] = b'+';
                            row[57] = b'+';
                            for ch in &mut row[23..57] { *ch = b'-'; }
                            if y == 8 { overlay(&mut row, 33, b" Applications "); }
                        } else {
                            row[22] = b'|';
                            row[57] = b'|';
                        }
                    }
                    if (11..=13).contains(&y) {
                        let labels: [&[u8]; 3] = [b"Terminal", b"Calculator", b"System Info"];
                        overlay(&mut row, 29, labels[y - 11]);
                        if y == 11 + selected {
                            row[26] = b'>';
                            for a in &mut attrs[24..56] { *a = 0x30; }
                        }
                    }
                    for x in 0..80 {
                        let address = (0xb8000 + 2 * (80 * y + x)) as *const u16;
                        let actual = unsafe { core::ptr::read_volatile(address) };
                        let expected = u16::from_le_bytes([row[x], attrs[x]]);
                        assert_eq!(actual, expected, "selection {}, cell ({},{})", selected, x, y);
                    }
                }
                drop(guard);
            });
            d.navigate(MenuKey::Down);
        }
    }

    fn vga_words() -> [u16; 2000] {
        let _guard = crate::vga_buffer::WRITER.lock();
        core::array::from_fn(|i| unsafe { core::ptr::read_volatile((0xb8000 + 2 * i) as *const u16) })
    }

    fn assert_clock_patch(d: &mut Desktop, from: [u8; 8], to: [u8; 8]) {
        let before = vga_words();
        d.update_clock(to);
        let after = vga_words();
        assert_ne!(before, after);
        for i in 0..2000 {
            if (56..64).contains(&i) {
                assert_eq!(before[i], u16::from_le_bytes([from[i - 56], 0x70]));
                assert_eq!(after[i], u16::from_le_bytes([to[i - 56], 0x70]));
            } else {
                assert_eq!(before[i], after[i], "clock update changed cell {}", i);
            }
        }
        d.update_clock(to);
        assert_eq!(after, vga_words());
    }

    #[test_case]
    fn clock_patch_preserves_all_other_vga_cells_and_window_state() {
        x86_64::instructions::interrupts::without_interrupts(|| {
            let mut d = Desktop::new(MemoryStats { regions: 2, bytes: 126431232 });
            d.render_menu();
            assert_clock_patch(&mut d, *b"--:--:--", *b"12:34:56");
            assert_clock_patch(&mut d, *b"12:34:56", *b"23:45:07");
            d.navigate(MenuKey::Down);
            d.navigate(MenuKey::Enter);
            for &byte in b"12+3" { d.calculator_mut().push(byte); }
            d.render_calculator();
            assert_vga(56, 0, b"23:45:07", 0x70);
            assert_clock_patch(&mut d, *b"23:45:07", *b"12:34:56");
            assert_eq!(d.calculator_mut().input(), "12+3");
            d.navigate(MenuKey::Escape);
            d.render_menu();
            assert_vga(56, 0, b"12:34:56", 0x70);
            d.navigate(MenuKey::Down);
            d.navigate(MenuKey::Enter);
            d.render_system_info();
            let ticks = d.sample_ticks;
            assert_vga(56, 0, b"12:34:56", 0x70);
            assert_clock_patch(&mut d, *b"12:34:56", *b"--:--:--");
            assert_clock_patch(&mut d, *b"--:--:--", *b"00:00:01");
            assert_eq!(d.sample_ticks, ticks);
            d.navigate(MenuKey::Escape);
            d.render_menu();
            assert_vga(56, 0, b"00:00:01", 0x70);
        });
    }
}
