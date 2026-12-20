use core::fmt;
use lazy_static::lazy_static;
use spin::Mutex;
use volatile::Volatile;

pub(crate) const DEFAULT_TERMINAL_COLOR: u8 = 0x0e; // Yellow on black.

lazy_static! {
    /// A global `Writer` instance that can be used for printing to the VGA text buffer.
    ///
    /// Used by the `print!` and `println!` macros.
    pub static ref WRITER: Mutex<Writer> = Mutex::new(Writer {
        column_position: 0,
        color_code: ColorCode(DEFAULT_TERMINAL_COLOR),
        buffer: unsafe { &mut *(0xb8000 as *mut Buffer) },
    });
}


static EMERGENCY_VGA_READY: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

/// Publish readiness only after the lazy writer has completed initialization.
pub(crate) fn init_emergency_writer() {
    lazy_static::initialize(&WRITER);
    EMERGENCY_VGA_READY.store(true, core::sync::atomic::Ordering::Release);
}

/// The diagnostic text is already bounded. Never start or wait for lazy
/// initialization here, and never seek a raw alias to a borrowed VGA buffer.
pub(crate) fn try_emergency_write(text: &str) {
    if EMERGENCY_VGA_READY.load(core::sync::atomic::Ordering::Acquire) {
        if let Some(mut writer) = WRITER.try_lock() {
            writer.write_string(text);
        }
    }
}

/// The standard color palette in VGA text mode.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

/// A combination of a foreground and a background color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct ColorCode(u8);

impl ColorCode {
    /// Create a new `ColorCode` with the given foreground and background colors.
    pub fn new(foreground: Color, background: Color) -> ColorCode {
        ColorCode((background as u8) << 4 | (foreground as u8))
    }
}

/// A screen character in the VGA text buffer, consisting of an ASCII character and a `ColorCode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
struct ScreenChar {
    ascii_character: u8,
    color_code: ColorCode,
}

/// The height of the text buffer (normally 25 lines).
const BUFFER_HEIGHT: usize = 25;
/// The width of the text buffer (normally 80 columns).
const BUFFER_WIDTH: usize = 80;

/// A structure representing the VGA text buffer.
#[repr(transparent)]
struct Buffer {
    chars: [[Volatile<ScreenChar>; BUFFER_WIDTH]; BUFFER_HEIGHT],
}

/// Coordinate drawing borrows only the VGA buffer, never the console cursor or color.
pub struct Frame<'a> {
    buffer: &'a mut Buffer,
}

/// The desktop draws its own input marker. Hide the BIOS text-mode cursor once.
pub(crate) fn hide_hardware_cursor() {
    use x86_64::instructions::{interrupts, port::Port};
    interrupts::without_interrupts(|| unsafe {
        // Color VGA CRTC: bit 5 of Cursor Start disables the hardware overlay.
        // Leave the scan-line settings and the selected register unchanged.
        let mut index = Port::<u8>::new(0x3d4);
        let mut data = Port::<u8>::new(0x3d5);
        let previous = index.read();
        index.write(0x0a);
        let start = data.read();
        data.write(start | (1 << 5));
        index.write(previous);
    });
}

/// Draw one complete frame with a single writer lock. Use only frame methods inside.
pub fn with_frame(draw: impl FnOnce(&mut Frame<'_>)) {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        draw(&mut Frame { buffer: writer.buffer });
    });
}

impl Frame<'_> {
    /// Write one cell, ignoring coordinates outside the 80 by 25 screen.
    pub fn cell(&mut self, x: usize, y: usize, byte: u8, color: ColorCode) {
        if x < BUFFER_WIDTH && y < BUFFER_HEIGHT {
            self.buffer.chars[y][x].write(ScreenChar {
                ascii_character: byte,
                color_code: color,
            });
        }
    }

    /// Patch one cell only when its visible glyph or color actually differs.
    /// The return value counts a real volatile write, never an attempted one.
    pub(crate) fn cell_if_changed(&mut self, x: usize, y: usize, byte: u8, color: ColorCode) -> bool {
        if x >= BUFFER_WIDTH || y >= BUFFER_HEIGHT {
            return false;
        }
        let desired = ScreenChar { ascii_character: byte, color_code: color };
        let cell = &mut self.buffer.chars[y][x];
        if cell.read() == desired {
            return false;
        }
        cell.write(desired);
        true
    }

    /// ASCII text on a single row; never wraps or scrolls.
    pub fn text(&mut self, x: usize, y: usize, text: &str, color: ColorCode) {
        if y >= BUFFER_HEIGHT {
            return;
        }
        for (i, byte) in text.bytes().take(BUFFER_WIDTH.saturating_sub(x)).enumerate() {
            let printable = if (0x20..=0x7e).contains(&byte) { byte } else { 0xfe };
            self.cell(x + i, y, printable, color);
        }
    }

    /// Fill the visible intersection of a rectangle with the given cell.
    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, byte: u8, color: ColorCode) {
        for row in y..y.saturating_add(h).min(BUFFER_HEIGHT) {
            for col in x..x.saturating_add(w).min(BUFFER_WIDTH) {
                self.cell(col, row, byte, color);
            }
        }
    }

    /// A filled ASCII window with a one-cell shadow to the right and below.
    pub fn window(&mut self, x: usize, y: usize, w: usize, h: usize, face: ColorCode, shadow: ColorCode) {
        if w == 0 || h == 0 || x >= BUFFER_WIDTH || y >= BUFFER_HEIGHT {
            return;
        }
        let right = x.saturating_add(w);
        let bottom = y.saturating_add(h);
        self.fill(right, y + 1, 1, h, b' ', shadow);
        self.fill(x + 1, bottom, w, 1, b' ', shadow);
        for row in y..bottom.min(BUFFER_HEIGHT) {
            for col in x..right.min(BUFFER_WIDTH) {
                let horizontal = row == y || row - y == h - 1;
                let vertical = col == x || col - x == w - 1;
                let byte = match (horizontal, vertical) {
                    (true, true) => b'+',
                    (true, false) => b'-',
                    (false, true) => b'|',
                    (false, false) => b' ',
                };
                self.cell(col, row, byte, face);
            }
        }
    }
}

/// A writer type that allows writing ASCII bytes and strings to an underlying `Buffer`.
///
/// Wraps lines at `BUFFER_WIDTH`. Supports newline characters and implements the
/// `core::fmt::Write` trait.
pub struct Writer {
    column_position: usize,
    color_code: ColorCode,
    buffer: &'static mut Buffer,
}

impl ColorCode {
    fn accent(self, error: bool) -> Self {
        let bg = self.0 >> 4;
        // In the standard VGA palette, brown needs light ink, whereas green,
        // cyan and grey need dark ink. These pairs keep at least 4:1 contrast.
        let (first, second) = match (bg, error) {
            (0, true) => (12, 14),
            (2, _) => (0, 1),
            (3 | 7, false) => (0, 1),
            (3 | 7, true) => (1, 0),
            (6, false) => (15, 14),
            (_, true) => (14, 15),
            (_, false) => (11, 15),
        };
        let fg = if first == self.0 & 15 { second } else { first };
        ColorCode(bg << 4 | fg)
    }
}

#[test_case]
fn terminal_accents_keep_four_to_one_contrast_on_all_backgrounds() {
    // Relative luminance of the standard 16 VGA colors, scaled by 10000.
    const Y: [u32; 16] = [0, 290, 2875, 3165, 855, 1145, 1504, 4020, 908, 1565, 7411, 8067, 2841, 3498, 9344, 10000];
    for bg in 0..8 {
        for ink in 0..16 {
            if bg == ink { continue; }
            let normal = ColorCode(bg << 4 | ink);
            for error in [false, true] {
                let accent = normal.accent(error).0;
                let fg = accent & 15;
                assert_eq!(accent >> 4, bg);
                assert_ne!(fg, ink);
                let (a,b) = (Y[fg as usize] + 500, Y[bg as usize] + 500);
                assert!(a.max(b) >= 4 * a.min(b), "bg={bg}, ink={ink}, accent={fg}");
            }
        }
    }
}

impl Writer {
    /// Writes an ASCII byte to the buffer.
    ///
    /// Wraps lines at `BUFFER_WIDTH`. Supports the `\n` newline character.
    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.new_line(),
            byte => {
                if self.column_position >= BUFFER_WIDTH {
                    self.new_line();
                }

                let row = BUFFER_HEIGHT - 1;
                let col = self.column_position;

                let color_code = self.color_code;
                self.buffer.chars[row][col].write(ScreenChar {
                    ascii_character: byte,
                    color_code,
                });
                self.column_position += 1;
            }
        }
    }

    /// Writes the given ASCII string to the buffer.
    ///
    /// Wraps lines at `BUFFER_WIDTH`. Supports the `\n` newline character. Does **not**
    /// support strings with non-ASCII characters, since they can't be printed in the VGA text
    /// mode.
    fn write_string(&mut self, s: &str) {
        for byte in s.bytes() {
            match byte {
                // printable ASCII byte or newline
                0x20..=0x7e | b'\n' => self.write_byte(byte),
                // not part of printable ASCII range
                _ => self.write_byte(0xfe),
            }
        }
    }

    /// Shifts all lines one line up and clears the last row.
    fn new_line(&mut self) {
        for row in 1..BUFFER_HEIGHT {
            for col in 0..BUFFER_WIDTH {
                let character = self.buffer.chars[row][col].read();
                self.buffer.chars[row - 1][col].write(character);
            }
        }
        self.clear_row(BUFFER_HEIGHT - 1);
        self.column_position = 0;
    }

    fn erase_last(&mut self) {
        if self.column_position == 0 {
            return;
        }

        self.column_position -= 1;
        let col = self.column_position;
        let color_code = self.color_code;
        self.buffer.chars[BUFFER_HEIGHT - 1][col].write(ScreenChar {
            ascii_character: b' ',
            color_code,
        });
    }

    fn clear_screen(&mut self) {
        for row in 0..BUFFER_HEIGHT {
            self.clear_row(row);
        }
        self.column_position = 0;
    }

    fn prompt(&mut self) {
        let previous_color = self.color_code;
        self.color_code = self.color_code.accent(false);
        self.write_string("os> ");
        self.color_code = previous_color;
    }

    /// Clears a row by overwriting it with blank characters.
    fn clear_row(&mut self, row: usize) {
        let blank = ScreenChar {
            ascii_character: b' ',
            color_code: self.color_code,
        };
        for col in 0..BUFFER_WIDTH {
            self.buffer.chars[row][col].write(blank);
        }
    }
}

impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

#[cfg(test)]
fn expected(byte: u8, color: ColorCode) -> ScreenChar {
    ScreenChar { ascii_character: byte, color_code: color }
}

#[test_case]
fn frame_clips_coordinates_text_and_rectangles() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let spot = ColorCode::new(Color::White, Color::Blue);
        let background = ColorCode::new(Color::LightGreen, Color::Red);
        with_frame(|f| {
            f.fill(0, 0, 80, 25, b'.', background);
            f.cell(79, 24, b'A', spot);
            f.cell(80, 24, b'!', spot);
            f.cell(79, 25, b'!', spot);
            f.text(78, 4, "XYZ", spot);
            f.fill(78, 23, usize::MAX, 1, b'F', spot);
            f.fill(0, 0, 0, usize::MAX, b'!', spot);
            f.fill(0, 0, usize::MAX, 0, b'!', spot);
            f.fill(usize::MAX, usize::MAX, 2, 2, b'!', spot);
        });
        let writer = WRITER.lock();
        for y in 0..25 {
            for x in 0..80 {
                let want = match (x, y) {
                    (79, 24) => expected(b'A', spot),
                    (78, 4) => expected(b'X', spot),
                    (79, 4) => expected(b'Y', spot),
                    (78..=79, 23) => expected(b'F', spot),
                    _ => expected(b'.', background),
                };
                assert_eq!(writer.buffer.chars[y][x].read(), want);
            }
        }
    });
}

#[test_case]
fn frame_window_preserves_neighbors_and_draws_offset_shadow() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let face = ColorCode::new(Color::Black, Color::LightGray);
        let shadow = ColorCode::new(Color::DarkGray, Color::Black);
        let ground = ColorCode::new(Color::Yellow, Color::Blue);
        with_frame(|f| {
            f.fill(0, 0, 80, 25, b'.', ground);
            f.window(2, 3, 5, 3, face, shadow);
            f.window(79, 24, usize::MAX, usize::MAX, face, shadow);
            f.window(10, 10, 0, 3, face, shadow);
            f.window(10, 10, 4, 0, face, shadow);
        });
        let writer = WRITER.lock();
        for y in 0..25 {
            for x in 0..80 {
                let want = match (x, y) {
                    (2 | 6, 3 | 5) | (79, 24) => expected(b'+', face),
                    (3..=5, 3 | 5) => expected(b'-', face),
                    (2 | 6, 4) => expected(b'|', face),
                    (3..=5, 4) => expected(b' ', face),
                    (7, 4..=5) | (3..=7, 6) => expected(b' ', shadow),
                    _ => expected(b'.', ground),
                };
                assert_eq!(writer.buffer.chars[y][x].read(), want);
            }
        }
    });
}

#[test_case]
fn frame_leaves_console_position_and_color_untouched() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let style = ColorCode::new(Color::LightRed, Color::Black);
        let (column, color) = {
            let mut writer = WRITER.lock();
            let saved = (writer.column_position, writer.color_code);
            writer.column_position = 3;
            writer.color_code = style;
            saved
        };
        with_frame(|f| f.text(18, 8, "window", ColorCode::new(Color::Black, Color::Cyan)));
        crate::print!("X");
        let mut writer = WRITER.lock();
        assert_eq!(writer.column_position, 4);
        assert_eq!(writer.buffer.chars[24][3].read(), expected(b'X', style));
        writer.column_position = column;
        writer.color_code = color;
    });
}

/// Like the `print!` macro in the standard library, but prints to the VGA text buffer.
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ($crate::vga_buffer::_print(format_args!($($arg)*)));
}

/// Like the `println!` macro in the standard library, but prints to the VGA text buffer.
#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}

/// Prints the given formatted string to the VGA text buffer
/// through the global `WRITER` instance.
#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        WRITER.lock().write_fmt(args).unwrap();
    });
}

/// Erases the last character on the current line, if any.
pub(crate) fn erase_last() {
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        WRITER.lock().erase_last();
    });
}

/// Clears the visible text buffer and resets the column.
pub(crate) fn clear_screen() {
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        WRITER.lock().clear_screen();
    });
}

/// Redraw only the input cells (never the four prompt cells), without wrapping.
pub(crate) fn input_line(text: &str, pos: usize, marker: bool) {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut w=WRITER.lock();
        let normal=w.color_code;
        let caret=if normal.0 >> 4 == 7 { ColorCode(0x1f) } else { ColorCode(0x70) };
        let row=BUFFER_HEIGHT-1;
        for x in 4..BUFFER_WIDTH {
            let i=x-4;
            let byte=text.as_bytes().get(i).copied().unwrap_or(b' ');
            w.buffer.chars[row][x].write(ScreenChar {ascii_character:byte,
                color_code:if marker && i==pos {caret} else {normal}});
        }
        w.column_position=4+if marker {pos} else {text.len()};
    });
}

pub(crate) fn set_terminal_color(attr: u8) {
    x86_64::instructions::interrupts::without_interrupts(|| WRITER.lock().color_code = ColorCode(attr));
}

pub(crate) fn error_line(text: &str) {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        let normal = writer.color_code;
        writer.color_code = writer.color_code.accent(true);
        writer.write_string(text);
        writer.color_code = normal;
        writer.new_line();
    });
}

/// Writes the console prompt in its own color.
pub(crate) fn prompt() {
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        WRITER.lock().prompt();
    });
}

#[test_case]
fn test_prompt_writes_four_cells_and_restores_writer_color() {
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        let row = BUFFER_HEIGHT - 1;
        let original = ColorCode::new(Color::LightRed, Color::Blue);
        let sentinel = ScreenChar {
            ascii_character: b'@',
            color_code: ColorCode::new(Color::White, Color::Red),
        };
        let previous_color = {
            let mut writer = WRITER.lock();
            let previous_color = writer.color_code;
            writer.color_code = original;
            writer.column_position = 0;
            writer.buffer.chars[row][4].write(sentinel);
            writer.buffer.chars[row][5].write(sentinel);
            previous_color
        };

        prompt();
        let mut writer = WRITER.lock();
        assert_eq!(writer.column_position, 4, "prompt must write four cells");
        assert_eq!(writer.color_code, original);
        for (col, &byte) in b"os> ".iter().enumerate() {
            assert_eq!(
                writer.buffer.chars[row][col].read(),
                ScreenChar {
                    ascii_character: byte,
                    color_code: ColorCode(0x1b), // Original blue background is preserved.
                },
            );
        }
        assert_eq!(writer.buffer.chars[row][4].read(), sentinel);
        assert_eq!(writer.buffer.chars[row][5].read(), sentinel);

        writer.write_byte(b'X');
        assert_eq!(writer.column_position, 5);
        assert_eq!(
            writer.buffer.chars[row][4].read(),
            ScreenChar {
                ascii_character: b'X',
                color_code: original,
            },
        );
        assert_eq!(writer.buffer.chars[row][5].read(), sentinel);
        writer.color_code = previous_color;
    });
}

#[test_case]
fn test_clear_screen_clears_all_cells_and_resets_column() {
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        let color = ColorCode::new(Color::White, Color::Blue);
        let dirty = ScreenChar {
            ascii_character: b'#',
            color_code: ColorCode::new(Color::Red, Color::Black),
        };
        let previous_color = {
            let mut writer = WRITER.lock();
            let previous_color = writer.color_code;
            writer.color_code = color;
            writer.column_position = 3;
            writer.buffer.chars[0][0].write(dirty);
            writer.buffer.chars[BUFFER_HEIGHT / 2][BUFFER_WIDTH / 2].write(dirty);
            writer.buffer.chars[BUFFER_HEIGHT - 1][BUFFER_WIDTH - 1].write(dirty);
            previous_color
        };

        for _ in 0..2 {
            clear_screen();
            let writer = WRITER.lock();
            assert_eq!(
                writer.column_position, 0,
                "clear_screen must reset the column"
            );
            assert_eq!(writer.color_code, color);
            let blank = ScreenChar {
                ascii_character: b' ',
                color_code: color,
            };
            for row in &writer.buffer.chars {
                for cell in row {
                    assert_eq!(cell.read(), blank);
                }
            }
        }

        let mut writer = WRITER.lock();
        writer.write_byte(b'X');
        assert_eq!(writer.column_position, 1);
        assert_eq!(
            writer.buffer.chars[BUFFER_HEIGHT - 1][0].read(),
            ScreenChar {
                ascii_character: b'X',
                color_code: color,
            },
        );
        writer.color_code = previous_color;
    });
}

#[test_case]
fn test_erase_last_erases_one_cell_and_reuses_column() {
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        let row = BUFFER_HEIGHT - 1;
        let old_color = ColorCode::new(Color::White, Color::Red);
        let color = ColorCode::new(Color::LightGreen, Color::Blue);
        let previous_color = {
            let mut writer = WRITER.lock();
            let previous_color = writer.color_code;
            writer.color_code = old_color;
            writer.column_position = 0;
            writer.write_string("os> A");
            assert_eq!(writer.column_position, 5);
            writer.color_code = color;
            previous_color
        };

        erase_last();
        let mut writer = WRITER.lock();
        assert_eq!(
            writer.column_position, 4,
            "erase_last must step back one column"
        );
        assert_eq!(
            writer.buffer.chars[row][4].read(),
            ScreenChar {
                ascii_character: b' ',
                color_code: color,
            },
        );
        for (col, &byte) in b"os> ".iter().enumerate() {
            assert_eq!(
                writer.buffer.chars[row][col].read(),
                ScreenChar {
                    ascii_character: byte,
                    color_code: old_color,
                },
            );
        }
        writer.write_byte(b'B');
        assert_eq!(writer.column_position, 5);
        assert_eq!(
            writer.buffer.chars[row][4].read(),
            ScreenChar {
                ascii_character: b'B',
                color_code: color,
            },
        );
        writer.color_code = previous_color;
    });
}

#[test_case]
fn test_erase_last_respects_column_bounds() {
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        let row = BUFFER_HEIGHT - 1;
        let sentinel = ScreenChar {
            ascii_character: b'@',
            color_code: ColorCode::new(Color::LightCyan, Color::Black),
        };
        {
            let mut writer = WRITER.lock();
            writer.column_position = 0;
            writer.buffer.chars[row - 1][BUFFER_WIDTH - 1].write(sentinel);
            writer.buffer.chars[row][0].write(sentinel);
        }

        erase_last();
        {
            let mut writer = WRITER.lock();
            assert_eq!(writer.column_position, 0);
            assert_eq!(writer.buffer.chars[row - 1][BUFFER_WIDTH - 1].read(), sentinel);
            assert_eq!(writer.buffer.chars[row][0].read(), sentinel);
            for col in 0..BUFFER_WIDTH {
                writer.write_byte(b'A' + (col % 26) as u8);
            }
            assert_eq!(writer.column_position, BUFFER_WIDTH);
        }

        erase_last();
        let writer = WRITER.lock();
        assert_eq!(writer.column_position, BUFFER_WIDTH - 1);
        assert_eq!(writer.buffer.chars[row - 1][BUFFER_WIDTH - 1].read(), sentinel);
        for col in 0..BUFFER_WIDTH - 1 {
            assert_eq!(
                writer.buffer.chars[row][col].read(),
                ScreenChar {
                    ascii_character: b'A' + (col % 26) as u8,
                    color_code: writer.color_code,
                },
            );
        }
        assert_eq!(
            writer.buffer.chars[row][BUFFER_WIDTH - 1].read(),
            ScreenChar {
                ascii_character: b' ',
                color_code: writer.color_code,
            },
        );
    });
}

#[test_case]
fn test_println_simple() {
    println!("test_println_simple output");
}

#[test_case]
fn test_println_many() {
    for _ in 0..200 {
        println!("test_println_many output");
    }
}

#[test_case]
fn test_println_output() {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;

    let s = "Some test string that fits on a single line";
    interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writeln!(writer, "\n{}", s).expect("writeln failed");
        for (i, c) in s.chars().enumerate() {
            let screen_char = writer.buffer.chars[BUFFER_HEIGHT - 2][i].read();
            assert_eq!(char::from(screen_char.ascii_character), c);
        }
    });
}

#[test_case]
fn terminal_clock_update_is_model_only_and_preserves_writer() {
    use crate::{desktop::{Desktop, MenuKey, Screen}, stats::MemoryStats};
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut d = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        d.navigate(MenuKey::Enter);
        assert_eq!(d.screen(), Screen::Terminal);
        let old_color = WRITER.lock().color_code;
        set_terminal_color(0x0a);
        clear_screen();
        crate::println!("history entry");
        prompt();
        input_line("echo ac", 6, true);
        let before = {
            let w = WRITER.lock();
            assert_eq!(w.column_position, 10);
            assert_eq!(w.color_code, ColorCode(0x0a));
            core::array::from_fn::<_, 2000, _>(|i| w.buffer.chars[i / 80][i % 80].read())
        };
        d.update_clock(*b"12:34:56");
        d.update_clock(*b"23:45:07");
        {
            let mut w = WRITER.lock();
            assert_eq!(w.column_position, 10);
            assert_eq!(w.color_code, ColorCode(0x0a));
            for i in 0..2000 {
                assert_eq!(before[i], w.buffer.chars[i / 80][i % 80].read(), "terminal cell {}", i);
            }
            w.color_code = old_color;
        }
        d.navigate(MenuKey::Escape);
        d.render_menu();
        let writer = WRITER.lock();
        for (i, &byte) in b"23:45:07".iter().enumerate() {
            assert_eq!(writer.buffer.chars[0][56+i].read(), expected(byte, ColorCode(0x70)));
        }
    });
}

#[test_case]
fn editor_frame_keeps_console_writer_and_hidden_crtc_cursor() {
    use crate::{desktop::Desktop, editor::EditorSession, ramfs::RamFs, stats::MemoryStats};
    use x86_64::instructions::{interrupts, port::Port};
    let files = RamFs::new();
    let mut session = EditorSession::open(&files, "Cursor.txt").unwrap();
    session.buffer_mut().insert(b' ').unwrap();
    session.buffer_mut().set_cursor(0).unwrap();
    let mut desktop = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
    interrupts::without_interrupts(|| {
        // Read actual guest CRTC Cursor Start; restore the selected register.
        let read_start = || unsafe {
            let mut index = Port::<u8>::new(0x3d4);
            let mut data = Port::<u8>::new(0x3d5);
            let previous = index.read();
            index.write(0x0a);
            let start = data.read();
            index.write(previous);
            (previous, start)
        };
        let (previous_index, before) = read_start();
        hide_hardware_cursor();
        let hidden = read_start();
        assert_eq!(hidden, (previous_index, before | 0x20));
        let saved = {
            let mut writer = WRITER.lock();
            let saved = (writer.column_position, writer.color_code);
            writer.column_position = 12;
            writer.color_code = ColorCode(0x0a);
            saved
        };
        desktop.render_editor(&session, None);
        desktop.update_clock(*b"23:45:07");
        assert_eq!(read_start(), hidden);
        let mut writer = WRITER.lock();
        assert_eq!(writer.column_position, 12);
        assert_eq!(writer.color_code, ColorCode(0x0a));
        assert_eq!(writer.buffer.chars[7][8].read(), expected(b' ', ColorCode(0x30)));
        assert_eq!(writer.buffer.chars[7][9].read(), expected(b' ', ColorCode(0x70)));
        writer.column_position = saved.0;
        writer.color_code = saved.1;
    });
}

#[cfg(test)]
#[test_case]
fn breakpoint_while_both_writers_locked_resumes_without_changing_vga() {
    use x86_64::instructions::interrupts;
    assert!(interrupts::are_enabled());
    interrupts::without_interrupts(|| {
        let writer = WRITER.lock();
        let serial = crate::serial::SERIAL1.lock();
        let before: [[ScreenChar; BUFFER_WIDTH]; BUFFER_HEIGHT] =
            core::array::from_fn(|y| core::array::from_fn(|x| writer.buffer.chars[y][x].read()));
        let (column, color) = (writer.column_position, writer.color_code);

        interrupts::int3();

        assert!(!interrupts::are_enabled());
        assert!(WRITER.try_lock().is_none());
        assert!(crate::serial::SERIAL1.try_lock().is_none());
        assert_eq!((writer.column_position, writer.color_code), (column, color));
        for y in 0..BUFFER_HEIGHT {
            for x in 0..BUFFER_WIDTH {
                assert_eq!(writer.buffer.chars[y][x].read(), before[y][x]);
            }
        }
        drop(serial);
        drop(writer);
    });
    assert!(interrupts::are_enabled());
    assert!(WRITER.try_lock().is_some());
    assert!(crate::serial::SERIAL1.try_lock().is_some());
}

#[cfg(test)]
#[test_case]
fn unlocked_breakpoint_displays_diagnostic_and_preserves_enabled_interrupts() {
    use x86_64::instructions::interrupts;
    assert!(interrupts::are_enabled());
    interrupts::without_interrupts(|| WRITER.lock().clear_screen());
    interrupts::int3();
    assert!(interrupts::are_enabled());
    let writer = WRITER.lock();
    assert!((0..BUFFER_HEIGHT).any(|y| {
        let expected = b"EXCEPTION: BREAKPOINT";
        (0..=BUFFER_WIDTH - expected.len()).any(|x| {
            expected.iter().enumerate().all(|(i, b)| {
                writer.buffer.chars[y][x + i].read().ascii_character == *b
            })
        })
    }));
}

#[cfg(test)]
#[test_case]
fn frame_cell_patch_writes_only_when_glyph_or_color_differs_and_clips() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let face = ColorCode::new(Color::Black, Color::LightGray);
        let cyan = ColorCode::new(Color::Black, Color::Cyan);
        let (before, old_column, old_color, old_cell) = {
            let mut writer = WRITER.lock();
            let old_column = writer.column_position;
            let old_color = writer.color_code;
            let old_cell = writer.buffer.chars[24][79].read();
            writer.column_position = 22;
            writer.color_code = ColorCode(0x0a);
            writer.buffer.chars[24][79].write(ScreenChar { ascii_character: b'Q', color_code: face });
            (core::array::from_fn::<_, {BUFFER_WIDTH * BUFFER_HEIGHT}, _>(|i| {
                writer.buffer.chars[i / BUFFER_WIDTH][i % BUFFER_WIDTH].read()
            }), old_column, old_color, old_cell)
        };
        with_frame(|f| {
            assert!(!f.cell_if_changed(79,24,b'Q',face));
            assert!(!f.cell_if_changed(80,24,b'Q',face));
            assert!(!f.cell_if_changed(79,25,b'Q',face));
            assert!(!f.cell_if_changed(usize::MAX,usize::MAX,b'Q',face));
            assert!(f.cell_if_changed(79,24,b'X',face));
            assert!(!f.cell_if_changed(79,24,b'X',face));
            assert!(f.cell_if_changed(79,24,b'X',cyan));
            assert!(!f.cell_if_changed(79,24,b'X',cyan));
        });
        let mut writer = WRITER.lock();
        assert_eq!(writer.column_position,22);
        assert_eq!(writer.color_code,ColorCode(0x0a));
        for (i, expected) in before.iter().enumerate() {
            let actual = writer.buffer.chars[i / BUFFER_WIDTH][i % BUFFER_WIDTH].read();
            if i == BUFFER_WIDTH * BUFFER_HEIGHT - 1 {
                assert_eq!(actual,ScreenChar { ascii_character: b'X', color_code: cyan });
            } else {
                assert_eq!(actual,*expected);
            }
        }
        writer.column_position = old_column;
        writer.color_code = old_color;
        writer.buffer.chars[24][79].write(old_cell);
    });
}
