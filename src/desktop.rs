//! Desktop navigation and its VGA menu. Input decoding stays outside this module.
use crate::calculator::Calculator;
use crate::editor::{EditorKey, EditorSession};
use crate::file_manager::{FileList, SelectionKey};
use crate::shell::Shell;
use crate::stats::MemoryStats;
use crate::vga_buffer::{with_frame, Color, ColorCode, Frame};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Terminal,
    Calculator,
    SystemInfo,
    TaskManager,
    FileManager,
    Editor,
}

#[derive(Clone, Copy)]
pub enum MenuKey {
    Up,
    Down,
    Enter,
    Escape,
}

const APPS: [(Screen, &str); 5] = [
    (Screen::Terminal, "Terminal"),
    (Screen::Calculator, "Calculator"),
    (Screen::SystemInfo, "System Info"),
    (Screen::TaskManager, "Task Manager"),
    (Screen::FileManager, "File Manager"),
];

#[derive(Clone, Copy)]
enum EditorOrigin { Terminal, FileManager }

struct ActiveEditor {
    session: EditorSession,
    origin: EditorOrigin,
    error: Option<&'static str>,
    confirming: bool,
}

struct ActiveFiles {
    list: FileList,
    error: Option<&'static str>,
}

// These windows are mutually exclusive. Share their owned storage rather
// than retaining an inactive catalogue alongside the Editor draft.
enum ActiveWindow {
    None,
    Editor(ActiveEditor),
    Files(ActiveFiles),
}

pub struct Desktop {
    screen: Screen,
    choice: usize,
    calculator: Calculator,
    memory: MemoryStats,
    sample_ticks: u64,
    clock_text: [u8; 8],
    active: ActiveWindow,
}

fn draw_clock(f: &mut Frame<'_>, text: &[u8; 8]) -> usize {
    let face = ColorCode::new(Color::Black, Color::LightGray);
    let mut changed = 0;
    for (i, &byte) in text.iter().enumerate() {
        changed += usize::from(f.cell_if_changed(56 + i, 0, byte, face));
    }
    changed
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
pub(crate) fn field(f: &mut Frame<'_>, x: usize, y: usize, color: ColorCode, args: core::fmt::Arguments<'_>) {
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


const TASK_ROWS: usize = 10;
const TASK_FIRST_ROW: usize = 8;
const TASK_X: usize = 3;
const TASK_WIDTH: usize = 74;

// A single bounded desired row, including its trailing spaces. Formatting
// cannot spill into a neighbor or leave an old longer value on the screen.
struct TaskRow {
    bytes: [u8; TASK_WIDTH],
    used: usize,
}

impl TaskRow {
    fn new() -> Self {
        Self { bytes: [b' '; TASK_WIDTH], used: 0 }
    }
}

impl core::fmt::Write for TaskRow {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let n = text.len().min(TASK_WIDTH - self.used);
        for (cell, byte) in self.bytes[self.used..self.used + n].iter_mut().zip(text.bytes()) {
            *cell = if (0x20..=0x7e).contains(&byte) { byte } else { 0xfe };
        }
        self.used += n;
        Ok(())
    }
}

fn patch_task_row(f: &mut Frame<'_>, y: usize, bytes: &[u8; TASK_WIDTH], face: ColorCode) -> usize {
    let mut changed = 0;
    for (i, &byte) in bytes.iter().enumerate() {
        changed += usize::from(f.cell_if_changed(TASK_X + i, y, byte, face));
    }
    changed
}

fn draw_task_row(
    f: &mut Frame<'_>, y: usize, id: u64, name: &str,
    state: crate::task::stats::TaskState, polls: u64, face: ColorCode,
) -> usize {
    use core::fmt::Write;
    // Same limits and fields as ps; preserve complete decimal u64 values.
    let mut label = [b' '; 24];
    for (cell, ch) in label.iter_mut().zip(name.chars()) {
        *cell = if (' '..='~').contains(&ch) { ch as u8 } else { b'?' };
    }
    let label = core::str::from_utf8(&label).expect("ASCII task label");
    let mut desired = TaskRow::new();
    desired.write_fmt(format_args!("{:<20} {} {:<7} {:>20}", id, label, state.as_str(), polls))
        .expect("infallible task row");
    patch_task_row(f, y, &desired.bytes, face)
}

fn draw_task_rows(f: &mut Frame<'_>, snapshot: &crate::task::stats::TaskSnapshots, face: ColorCode) -> usize {
    use core::fmt::Write;
    // Patch the bounded visible prefix of the sorted copy. Do not clear the
    // table first; each stale character/color is replaced only if different.
    let mut rows = snapshot.iter().take(TASK_ROWS);
    let mut changed = 0;
    for y in TASK_FIRST_ROW..TASK_FIRST_ROW + TASK_ROWS {
        changed += if let Some(row) = rows.next() {
            draw_task_row(f, y, row.id.as_u64(), row.name, row.state, row.polls, face)
        } else {
            patch_task_row(f, y, &[b' '; TASK_WIDTH], face)
        };
    }
    // The count makes truncation explicit rather than hiding tasks.
    let total = snapshot.len();
    let mut desired = TaskRow::new();
    desired.write_fmt(format_args!("Showing {} of {}", total.min(TASK_ROWS), total))
        .expect("infallible task summary");
    changed + patch_task_row(f, 19, &desired.bytes, face)
}

fn patch_task_manager(
    f: &mut Frame<'_>, clock_text: &[u8; 8],
    snapshot: &crate::task::stats::TaskSnapshots, face: ColorCode,
) -> usize {
    draw_clock(f, clock_text) + draw_task_rows(f, snapshot, face)
}

impl Desktop {
    pub fn new(memory: MemoryStats) -> Self {
        Self { screen: Screen::Menu, choice: 0, calculator: Calculator::new(), memory, sample_ticks: 0, clock_text: *b"--:--:--", active: ActiveWindow::None }
    }

    /// The desktop is the only owner of the display. Terminal has no header:
    /// remember the latest value there without touching any VGA cell.
    pub(crate) fn update_clock(&mut self, text: [u8; 8]) {
        // A new clock publication refreshes task counters even when the RTC
        // text has not changed. All other screens retain OS-58 semantics.
        if self.screen == Screen::TaskManager {
            self.clock_text = text;
            self.refresh_task_manager();
            return;
        }
        if self.clock_text == text { return; }
        self.clock_text = text;
        if self.screen != Screen::Terminal {
            with_frame(|f| { draw_clock(f, &self.clock_text); });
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
            (Screen::Editor, _) => return false, // Only editor events may close the document.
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
            (Screen::FileManager, MenuKey::Escape) => {
                self.active = ActiveWindow::None;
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


    /// The table reads one owned snapshot before acquiring the VGA lock.
    pub fn render_task_manager(&self) {
        if self.screen != Screen::TaskManager { return; }
        let mut snapshot = crate::task::stats::snapshot();
        snapshot.sort_by_id();
        with_frame(|f| {
            let (face, cyan, shadow) = draw_base(f, &self.clock_text);
            f.window(1, 4, 78, 17, face, shadow);
            f.text(33, 4, " Task Manager ", face);
            field(f, TASK_X, 6, face, format_args!("{:<20} {:<24} {:<7} {:>20}", "ID", "NAME", "STATE", "POLLS"));
            draw_task_rows(f, &snapshot, face);
            f.text(1, 24, "R  Refresh", cyan);
            f.text(28, 24, "Esc  Menu", cyan);
        });
    }

    /// Refresh only the visible clock/table, never another screen or the shell.
    pub(crate) fn refresh_task_manager(&self) {
        if self.screen != Screen::TaskManager { return; }
        let mut snapshot = crate::task::stats::snapshot();
        snapshot.sort_by_id();
        with_frame(|f| {
            let face = ColorCode::new(Color::Black, Color::LightGray);
            patch_task_manager(f, &self.clock_text, &snapshot, face);
        });
    }

    /// The router supplies a fresh, owned snapshot from the same Shell.
    pub(crate) fn open_file_manager(&mut self, list: FileList) {
        if self.screen != Screen::FileManager { return; }
        self.active = ActiveWindow::Files(ActiveFiles { list, error: None });
        self.render_file_manager();
    }

    pub(crate) fn render_file_manager(&self) {
        if self.screen != Screen::FileManager { return; }
        let ActiveWindow::Files(files) = &self.active else { return; };
        with_frame(|f| {
            let (face, cyan, shadow) = draw_base(f, &self.clock_text);
            crate::file_manager::view::draw_file_manager(f, &files.list, files.error, face, cyan, shadow);
        });
    }

    pub(crate) fn file_manager_input(&mut self, key: SelectionKey) -> bool {
        if self.screen != Screen::FileManager { return false; }
        let ActiveWindow::Files(files) = &mut self.active else { return false; };
        let changed = files.list.navigate(key);
        if changed {
            files.error = None;
            self.render_file_manager();
        }
        changed
    }

    /// Enter uses the selected owned name, not synthetic terminal input.
    pub(crate) fn file_manager_open_selected(&mut self, shell: &Shell) {
        if self.screen != Screen::FileManager { return; }
        let ActiveWindow::Files(files) = &self.active else { return; };
        let Some(name) = files.list.selected_name() else { return; };
        match shell.open_existing_editor(name) {
            Ok(session) => self.enter_editor(session, EditorOrigin::FileManager),
            Err(error) => {
                let mut list = shell.file_list();
                list.select_name(name);
                self.active = ActiveWindow::Files(ActiveFiles { list, error: Some(error.message()) });
                self.render_file_manager();
            }
        }
    }

    /// Enter one owned document from the existing Terminal shell.
    pub(crate) fn open_editor(&mut self, session: EditorSession) {
        if self.screen != Screen::Terminal { return; }
        self.enter_editor(session, EditorOrigin::Terminal);
    }

    fn enter_editor(&mut self, session: EditorSession, origin: EditorOrigin) {
        self.active = ActiveWindow::Editor(ActiveEditor { session, origin, error: None, confirming: false });
        self.screen = Screen::Editor;
        self.render_active_editor();
    }

    fn render_active_editor(&self) {
        if let ActiveWindow::Editor(editor) = &self.active {
            let status = if editor.confirming { Some("Discard changes? Y/N") } else { editor.error };
            self.render_editor(&editor.session, status);
        }
    }

    /// Return true only when the owned document was closed. Terminal gets
    /// its ordinary prompt; File Manager gets a new snapshot of the same RAMFS.
    pub(crate) fn editor_input(&mut self, key: EditorKey, shell: &mut Shell) -> bool {
        if self.screen != Screen::Editor { return false; }
        let ActiveWindow::Editor(editor) = &mut self.active else { return false; };
        let mut close = false;
        let redraw = if editor.confirming {
            match key {
                EditorKey::Insert(b'y' | b'Y') => { close = true; true }
                EditorKey::Insert(b'n' | b'N') | EditorKey::Escape => {
                    editor.confirming = false;
                    true
                }
                _ => false, // No edits, navigation or save while awaiting Y/N.
            }
        } else {
            match key {
                EditorKey::Escape => {
                    if editor.session.buffer().is_dirty() { editor.confirming = true; }
                    else { close = true; }
                    true
                }
                EditorKey::Save => {
                    editor.error = shell.save_editor(&mut editor.session).err().map(|error| error.message());
                    true
                }
                EditorKey::Insert(byte) => {
                    editor.error = editor.session.buffer_mut().insert(byte).err().map(|error| error.message());
                    true
                }
                EditorKey::Move(direction) => editor.session.buffer_mut().move_cursor(direction),
                EditorKey::Backspace => {
                    let changed = editor.session.buffer_mut().backspace();
                    if changed { editor.error = None; }
                    changed
                }
                EditorKey::Delete => {
                    let changed = editor.session.buffer_mut().delete();
                    if changed { editor.error = None; }
                    changed
                }
            }
        };
        if close {
            let origin = editor.origin;
            let name = editor.session.owned_name();
            // Drop the unsaved draft, never write implicitly.
            self.active = ActiveWindow::None;
            match origin {
                EditorOrigin::Terminal => self.screen = Screen::Terminal,
                EditorOrigin::FileManager => {
                    let mut list = shell.file_list();
                    list.select_name(name);
                    self.screen = Screen::FileManager;
                    self.open_file_manager(list);
                }
            }
            return true;
        }
        if redraw { self.render_active_editor(); }
        false
    }

    /// Draw the Editor component using the same single VGA frame, panel and
    /// palette as the existing applications.
    pub(crate) fn render_editor(&self, session: &crate::editor::EditorSession, error: Option<&'static str>) {
        with_frame(|f| {
            let (face, cyan, shadow) = draw_base(f, &self.clock_text);
            crate::editor::view::draw_editor(f, session, error, face, cyan, shadow);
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
        assert_eq!(d.selected(), Screen::FileManager);
        assert!(d.navigate(MenuKey::Up));
        assert_eq!(d.selected(), Screen::TaskManager);
        assert!(d.navigate(MenuKey::Up));
        assert_eq!(d.selected(), Screen::SystemInfo);
        assert!(d.navigate(MenuKey::Down));
        assert_eq!(d.selected(), Screen::TaskManager);
        assert!(d.navigate(MenuKey::Down));
        assert_eq!(d.selected(), Screen::FileManager);
        assert!(d.navigate(MenuKey::Down));
        for app in [Screen::Terminal, Screen::Calculator, Screen::SystemInfo, Screen::TaskManager, Screen::FileManager].iter() {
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
        d.navigate(MenuKey::Up);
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
        d.navigate(MenuKey::Up);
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
    // Historical test name retained; now includes all five choices.
    fn menu_draws_all_three_choices_in_guest_vga() {
        let mut d = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        for selected in 0..5 {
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
                    if (11..=15).contains(&y) {
                        let labels: [&[u8]; 5] = [b"Terminal", b"Calculator", b"System Info", b"Task Manager", b"File Manager"];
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

    #[test_case]
    fn task_manager_four_menu_choices_and_twenty_entries_keep_selection() {
        use crate::task::{Task, executor::Executor, stats};
        let mut executor = Executor::new();
        assert!(executor.spawn(Task::named("one", core::future::pending())));
        assert!(executor.spawn(Task::named("two", core::future::pending())));
        let initial = stats::snapshot();
        let mut d = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        let apps = [Screen::Terminal, Screen::Calculator, Screen::SystemInfo, Screen::TaskManager, Screen::FileManager];
        for app in apps {
            assert_eq!(d.selected(), app);
            assert!(d.navigate(MenuKey::Down));
        }
        assert_eq!(d.selected(), Screen::Terminal);
        for app in apps.iter().rev() {
            assert!(d.navigate(MenuKey::Up));
            assert_eq!(d.selected(), *app);
        }
        assert_eq!(d.selected(), Screen::Terminal);
        d.navigate(MenuKey::Up);
        d.navigate(MenuKey::Up);
        for _ in 0..20 {
            assert_eq!(d.selected(), Screen::TaskManager);
            d.navigate(MenuKey::Enter);
            assert_eq!(d.screen(), Screen::TaskManager);
            d.render_task_manager();
            assert_eq!(stats::snapshot(), initial);
            assert!(d.navigate(MenuKey::Escape));
            d.render_menu();
            assert_eq!(d.selected(), Screen::TaskManager);
            let before = vga_words();
            d.refresh_task_manager();
            assert_eq!(before, vga_words());
        }
        assert_eq!(stats::snapshot(), initial);
        drop(executor);
        assert!(stats::snapshot().is_empty());
    }

    fn task_manager_row(y: usize) -> [u8; 74] {
        let words = vga_words();
        core::array::from_fn(|i| words[y * 80 + 3 + i] as u8)
    }

    #[test_case]
    fn task_manager_live_sorted_rows_and_shrinking_tail_are_bounded() {
        use crate::task::{Task, executor::Executor, stats};
        let mut fixed = Executor::new();
        assert!(fixed.spawn(Task::named("short", core::future::pending())));
        let mut many = Executor::new();
        let tasks: alloc::vec::Vec<_> = (0..11).map(|_| Task::named("abcdefghijklmnopqrstuvwxyz", core::future::pending())).collect();
        for task in tasks.into_iter().rev() { assert!(many.spawn(task)); }
        let snapshot = stats::snapshot();
        assert_eq!(snapshot.len(), 12);
        let mut d = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        d.navigate(MenuKey::Up);
        d.navigate(MenuKey::Up);
        d.navigate(MenuKey::Enter);
        assert_eq!(d.screen(), Screen::TaskManager);
        d.render_task_manager();
        assert_vga(1, 4, b"+-", 0x70);
        assert_vga(77, 4, b"-+", 0x70);
        assert_vga(1, 20, b"+-", 0x70);
        assert_vga(77, 20, b"-+", 0x70);
        assert_vga(3, 6, b"ID", 0x70);
        assert_vga(24, 6, b"NAME", 0x70);
        assert_vga(49, 6, b"STATE", 0x70);
        assert_vga(72, 6, b"POLLS", 0x70);
        assert_vga(3, 19, b"Showing 10 of 12", 0x70);
        let mut rows: alloc::vec::Vec<_> = snapshot.iter().collect();
        rows.sort_unstable_by_key(|r| r.id);
        for (i, row) in rows.iter().take(10).enumerate() {
            let text = task_manager_row(8 + i);
            let text = core::str::from_utf8(&text).unwrap();
            let parts: alloc::vec::Vec<_> = text.split_whitespace().collect();
            assert_eq!(parts.len(), 4);
            assert_eq!(parts[0].parse::<u64>().unwrap(), row.id.as_u64());
            assert_eq!(parts[1], &row.name[..row.name.len().min(24)]);
            assert_eq!(parts[2], "Ready");
            assert_eq!(parts[3], "0");
            assert_vga(1, 8 + i, b"|", 0x70);
            assert_vga(78, 8 + i, b"|", 0x70);
        }
        let full = vga_words();
        assert_eq!(stats::snapshot(), snapshot);
        drop(many);
        d.refresh_task_manager();
        let shrunk = vga_words();
        assert_vga(3, 19, b"Showing 1 of 1  ", 0x70);
        for y in 9..18 { assert_vga(3, y, &[b' '; 74], 0x70); }
        for i in 0..2000 {
            let (x,y) = (i%80,i/80);
            if !(3..77).contains(&x) || !((8..18).contains(&y) || y==19) {
                assert_eq!(full[i], shrunk[i], "outside manager rows: {}", i);
            }
        }
        drop(fixed);
        d.refresh_task_manager();
        for y in 8..18 { assert_vga(3, y, &[b' '; 74], 0x70); }
        assert_vga(3, 19, b"Showing 0 of 0  ", 0x70);
    }

    #[test_case]
    fn task_manager_maximum_numeric_fields_and_long_name_stay_inside_last_row() {
        use crate::task::stats::TaskState;
        let face = ColorCode::new(Color::Black, Color::LightGray);
        let ground = ColorCode::new(Color::LightGray, Color::Blue);
        with_frame(|f| f.fill(0,0,80,25,b'.',ground));
        let base=vga_words();
        with_frame(|f| { draw_task_row(f, 17, u64::MAX, "abcdefghijklmnopqrstuvwxyz\n", TaskState::Waiting, u64::MAX, face); });
        let after=vga_words();
        for i in 0..2000 {
            if !(17*80+3..17*80+77).contains(&i) { assert_eq!(base[i],after[i]); }
        }
        assert_vga(3,17,b"18446744073709551615",0x70);
        assert_vga(24,17,b"abcdefghijklmnopqrstuvwx",0x70);
        assert_vga(49,17,b"Waiting",0x70);
        assert_vga(57,17,b"18446744073709551615",0x70);
    }

    fn assert_editor_frame(session: &crate::editor::EditorSession, clock: &[u8; 8], status: &str) {
        let words = vga_words();
        let count = alloc::format!("{}/512", session.buffer().len());
        let cursor = session.buffer().cursor();
        for y in 0..25 {
            let mut row = [b' '; 80];
            let mut attrs = [0x17; 80];
            if y == 0 {
                attrs.fill(0x70);
                overlay(&mut row, 1, b"SadulOS");
                overlay(&mut row, 56, clock);
                overlay(&mut row, 70, b"VGA 80x25");
            } else if y == 24 {
                attrs.fill(0x30);
                overlay(&mut row, 1, b"F2 Save");
                overlay(&mut row, 28, b"Esc Close");
            }
            if (5..=21).contains(&y) { attrs[75] = 0x00; }
            if y == 21 { attrs[6..76].fill(0x00); }
            if (4..=20).contains(&y) {
                attrs[5..75].fill(0x70);
                if y == 4 || y == 20 {
                    row[5] = b'+';
                    row[74] = b'+';
                    row[6..74].fill(b'-');
                    if y == 4 { overlay(&mut row, 36, b" Editor "); }
                } else {
                    row[5] = b'|';
                    row[74] = b'|';
                }
            }
            if y == 6 {
                overlay(&mut row, 8, b"File: ");
                overlay(&mut row, 14, session.name().as_bytes());
            }
            if (7..=15).contains(&y) {
                let start = (y - 7) * 64;
                for x in 8..72 {
                    let i = start + x - 8;
                    row[x] = session.buffer().bytes().get(i).copied().unwrap_or(b' ');
                    attrs[x] = if i == cursor { 0x30 } else { 0x70 };
                }
            }
            if y == 17 {
                overlay(&mut row, 8, status.as_bytes());
                overlay(&mut row, 62, count.as_bytes());
            }
            for x in 0..80 {
                assert_eq!(words[y * 80 + x], u16::from_le_bytes([row[x], attrs[x]]),
                    "editor VGA cell ({}, {})", x, y);
            }
        }
    }

    #[test_case]
    fn editor_window_draws_all_512_bytes_and_eof_and_min_max_names_in_guest_vga() {
        use crate::{editor::EditorSession, ramfs::RamFs};
        let mut files = RamFs::new();
        let mut desktop = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        desktop.update_clock(*b"12:34:56");
        let empty = EditorSession::open(&files, "A").unwrap();
        desktop.render_editor(&empty, None);
        assert_editor_frame(&empty, b"12:34:56", "NEW");
        assert!(files.entries().next().is_none());

        let name = "123456789012345678901234";
        let mut payload = [0; 512];
        for (i, byte) in payload.iter_mut().enumerate() { *byte = b' ' + (i % 95) as u8; }
        files.touch(name).unwrap();
        files.write(name, core::str::from_utf8(&payload).unwrap()).unwrap();
        let mut full = EditorSession::open(&files, name).unwrap();
        full.buffer_mut().set_cursor(512).unwrap();
        desktop.render_editor(&full, None);
        assert_editor_frame(&full, b"12:34:56", "SAVED");
        assert_vga(8, 15, b" ", 0x30);
        assert_eq!(full.buffer().original(), &payload);
        assert_eq!(full.buffer().bytes(), &payload);
        assert_eq!(full.buffer().cursor(), 512);
        assert!(!full.is_new() && !full.buffer().is_dirty());
        assert_eq!(files.read(name).unwrap().as_bytes(), &payload);
    }

    #[test_case]
    fn editor_window_replaces_full_frame_with_short_text_and_moves_software_cursor() {
        use crate::{editor::{EditorSession, Navigation}, ramfs::RamFs};
        let mut files = RamFs::new();
        let name = "long-name-12345678901234";
        let mut payload = [b'z'; 512];
        payload[0] = b' ';
        payload[1] = b'A';
        payload[62] = b'~';
        files.touch(name).unwrap();
        files.write(name, core::str::from_utf8(&payload).unwrap()).unwrap();
        let mut full = EditorSession::open(&files, name).unwrap();
        let desktop = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        full.buffer_mut().set_cursor(512).unwrap();
        desktop.render_editor(&full, None);
        assert_editor_frame(&full, b"--:--:--", "SAVED");
        while full.buffer().len() > 63 { assert!(full.buffer_mut().backspace()); }
        full.buffer_mut().set_cursor(0).unwrap();
        desktop.render_editor(&full, None);
        assert_editor_frame(&full, b"--:--:--", "MODIFIED");
        assert_vga(8, 7, b" ", 0x30); // actual space, same ASCII, changed background
        assert_vga(8, 15, b" ", 0x70); // old EOF cursor cleared
        full.buffer_mut().move_cursor(Navigation::Right);
        desktop.render_editor(&full, None);
        assert_editor_frame(&full, b"--:--:--", "MODIFIED");
        assert_vga(8, 7, b" ", 0x70);
        assert_vga(9, 7, b"A", 0x30);
        assert_eq!(full.buffer().original(), &payload);
        assert_eq!(full.buffer().bytes(), &payload[..63]);
        assert_eq!(files.read(name).unwrap().as_bytes(), &payload);
        full.save(&mut files).unwrap();
        desktop.render_editor(&full, None);
        assert_editor_frame(&full, b"--:--:--", "SAVED");
        let short = EditorSession::open(&files, "X").unwrap();
        desktop.render_editor(&short, None);
        assert_editor_frame(&short, b"--:--:--", "NEW"); // old long name/status gone
    }

    #[test_case]
    fn editor_window_status_and_count_follow_actual_new_modified_full_saved_and_errors() {
        use crate::{editor::{EditorSession, BufferError}, ramfs::{RamFs, Error}};
        let mut files = RamFs::new();
        let mut session = EditorSession::open(&files, "New.txt").unwrap();
        let desktop = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        desktop.render_editor(&session, None);
        assert_editor_frame(&session, b"--:--:--", "NEW");
        session.buffer_mut().insert(b'!').unwrap();
        desktop.render_editor(&session, None);
        assert_editor_frame(&session, b"--:--:--", "MODIFIED");
        for _ in 1..512 { session.buffer_mut().insert(b'x').unwrap(); }
        let error = session.buffer_mut().insert(b'q').unwrap_err();
        assert_eq!(error, BufferError::Full);
        desktop.render_editor(&session, Some(error.message()));
        assert_editor_frame(&session, b"--:--:--", "Full");
        assert_vga(62, 17, b"512/512", 0x70);
        assert_eq!(session.buffer().cursor(), 512);
        assert_eq!(session.buffer().len(), 512);
        assert!(session.buffer().is_dirty() && session.is_new());
        assert!(files.entries().next().is_none());
        for i in 0..16 {
            let name = [b'A' + i as u8];
            files.touch(core::str::from_utf8(&name).unwrap()).unwrap();
        }
        let error = session.save(&mut files).unwrap_err();
        assert_eq!(error, Error::Full);
        desktop.render_editor(&session, Some(error.message()));
        assert_editor_frame(&session, b"--:--:--", "Directory full");
        assert!(session.buffer().is_dirty() && session.is_new());
        assert_eq!(files.entries().count(), 16);
        files.delete("A").unwrap();
        session.save(&mut files).unwrap();
        desktop.render_editor(&session, None);
        assert_editor_frame(&session, b"--:--:--", "SAVED");
        assert_eq!(session.buffer().original(), session.buffer().bytes());
        assert!(!session.is_new() && !session.buffer().is_dirty());
    }

    #[test_case]
    fn editor_component_clock_patch_uses_shared_header_and_keeps_all_other_words() {
        use crate::{editor::EditorSession, ramfs::RamFs};
        let files = RamFs::new();
        let mut session = EditorSession::open(&files, "Clock.txt").unwrap();
        for byte in b" a  b " { session.buffer_mut().insert(*byte).unwrap(); }
        session.buffer_mut().set_cursor(3).unwrap();
        let mut desktop = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        desktop.update_clock(*b"12:34:56");
        desktop.render_editor(&session, None);
        // OS66 explicitly draws the component, but leaves production Screen
        // routing unchanged. Exercise the exact shared clock patch used by
        // non-Terminal/non-Manager windows, without pretending to enter Editor.
        assert_clock_patch(&mut desktop, *b"12:34:56", *b"23:45:07");
        assert_clock_patch(&mut desktop, *b"23:45:07", *b"--:--:--");
        assert_editor_frame(&session, b"--:--:--", "MODIFIED");
        assert_eq!(session.name(), "Clock.txt");
        assert_eq!(session.buffer().bytes(), b" a  b ");
        assert_eq!(session.buffer().original(), b"");
        assert_eq!(session.buffer().cursor(), 3);
        assert!(session.is_new() && session.buffer().is_dirty());
        assert!(files.entries().next().is_none());
        assert_eq!(desktop.screen(), Screen::Menu);
    }

    fn assert_file_manager_frame(clock: &[u8; 8], entries: &[(&str, usize)], selected: Option<usize>) {
        let words = vga_words();
        let total: usize = entries.iter().map(|(_, size)| size).sum();
        for y in 0..25 {
            let mut row = [b' '; 80];
            let mut attrs = [0x17; 80];
            if y == 0 {
                attrs.fill(0x70);
                overlay(&mut row, 1, b"SadulOS");
                overlay(&mut row, 56, clock);
                overlay(&mut row, 70, b"VGA 80x25");
            } else if y == 24 {
                attrs.fill(0x30);
                overlay(&mut row, 1, b"Up/Down Home/End  Enter Open  F2 New  F5 Copy  F6 Rename  F8 Delete  Esc Menu");
            }
            if (2..=23).contains(&y) { attrs[71] = 0x00; }
            if y == 23 { attrs[10..72].fill(0x00); }
            if (1..=22).contains(&y) {
                attrs[9..71].fill(0x70);
                if y == 1 || y == 22 {
                    row[9] = b'+';
                    row[70] = b'+';
                    row[10..70].fill(b'-');
                    if y == 1 { overlay(&mut row, 33, b" File Manager "); }
                } else {
                    row[9] = b'|';
                    row[70] = b'|';
                }
            }
            if y == 2 {
                overlay(&mut row, 14, b"Name");
                overlay(&mut row, 63, b"Bytes");
            }
            if (3..=18).contains(&y) {
                let i = y - 3;
                if let Some((name, size)) = entries.get(i) {
                    if selected == Some(i) {
                        row[11] = b'>';
                        attrs[11..69].fill(0x30);
                    }
                    overlay(&mut row, 14, name.as_bytes());
                    let count = alloc::format!("{:>4}", size);
                    overlay(&mut row, 64, count.as_bytes());
                } else if y == 3 && entries.is_empty() {
                    overlay(&mut row, 14, b"No files. F2 New");
                }
            }
            if y == 19 {
                overlay(&mut row, 13, alloc::format!("Files {}/16", entries.len()).as_bytes());
                overlay(&mut row, 51, alloc::format!("Bytes {}/8192", total).as_bytes());
            }
            for x in 0..80 {
                assert_eq!(words[y * 80 + x], u16::from_le_bytes([row[x], attrs[x]]),
                           "file manager cell ({},{})", x, y);
            }
        }
    }

    #[test_case]
    fn file_manager_window_draws_full_sixteen_and_clears_after_shrink_and_clock() {
        use crate::file_manager::{FileList, SelectionKey};
        use crate::ramfs::RamFs;
        let mut files = RamFs::new();
        let names = ["Z", "a", "Note.TXT", "File-4", "FILE_5", "6", "B", "X", "c",
                     "K", "M", "D", "Q", "W", "E", "ABCDEFGHIJKLMNOPQRSTUVwx"];
        let full = [b'X'; 512];
        for name in names {
            files.touch(name).unwrap();
            files.write(name, core::str::from_utf8(&full).unwrap()).unwrap();
        }
        let rows: [(&str, usize); 16] = core::array::from_fn(|i| (names[i], 512));
        let mut d = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        d.update_clock(*b"12:34:56");
        d.navigate(MenuKey::Up);
        assert_eq!(d.selected(), Screen::FileManager);
        d.navigate(MenuKey::Enter);
        d.open_file_manager(FileList::from_ramfs(&files));
        assert_file_manager_frame(b"12:34:56", &rows, Some(0));
        assert!(!d.file_manager_input(SelectionKey::Up));
        assert!(d.file_manager_input(SelectionKey::Down));
        assert_file_manager_frame(b"12:34:56", &rows, Some(1));
        assert!(d.file_manager_input(SelectionKey::End));
        assert!(!d.file_manager_input(SelectionKey::Down));
        assert_file_manager_frame(b"12:34:56", &rows, Some(15));
        assert_clock_patch(&mut d, *b"12:34:56", *b"23:45:07");
        assert_file_manager_frame(b"23:45:07", &rows, Some(15));
        assert!(d.file_manager_input(SelectionKey::Home));
        assert_file_manager_frame(b"23:45:07", &rows, Some(0));
        assert!(d.navigate(MenuKey::Escape));
        d.render_menu();
        assert_eq!(d.selected(), Screen::FileManager);
        let menu = vga_words();
        d.render_file_manager();
        assert!(!d.file_manager_input(SelectionKey::End));
        assert_eq!(vga_words(), menu);

        for name in &names[..15] { files.delete(name).unwrap(); }
        files.write(names[15], "").unwrap();
        d.navigate(MenuKey::Enter);
        d.open_file_manager(FileList::from_ramfs(&files));
        assert_file_manager_frame(b"23:45:07", &[(names[15], 0)], Some(0));
        assert!(!d.file_manager_input(SelectionKey::End));
        d.navigate(MenuKey::Escape);
        files.delete(names[15]).unwrap();
        d.navigate(MenuKey::Enter);
        d.open_file_manager(FileList::from_ramfs(&files));
        assert_file_manager_frame(b"23:45:07", &[], None);
        for key in [SelectionKey::Up, SelectionKey::Down, SelectionKey::Home, SelectionKey::End] {
            assert!(!d.file_manager_input(key));
        }
        assert_file_manager_frame(b"23:45:07", &[], None);
    }

    #[test_case]
    fn task_manager_patch_writes_only_changed_glyphs_colors_and_numeric_fields() {
        use crate::task::stats::TaskState;
        let face = ColorCode::new(Color::Black, Color::LightGray);
        let cyan = ColorCode::new(Color::Black, Color::Cyan);
        let ground = ColorCode::new(Color::LightGray, Color::Blue);
        with_frame(|f| f.fill(0,0,80,25,b'.',ground));

        // Include non-ASCII and non-printable name characters, and keep the
        // full u64 ID and both expanding and shrinking polling counters.
        let mut previous = vga_words();
        let mut check = |name: &str, state: TaskState, polls: u64, color: ColorCode, expected: &[u8; 74], attr: u8| {
            let mut writes = 0;
            with_frame(|f| {
                writes = draw_task_row(f, 17, u64::MAX, name, state, polls, color);
            });
            let actual = vga_words();
            let differences = actual.iter().zip(previous.iter()).filter(|(a,b)| a != b).count();
            assert_eq!(writes, differences);
            for i in 0..2000 {
                if (17 * 80 + 3..17 * 80 + 77).contains(&i) {
                    assert_eq!(actual[i], u16::from_le_bytes([expected[i - (17 * 80 + 3)], attr]));
                } else {
                    assert_eq!(actual[i], previous[i]);
                }
            }
            previous = actual;
            writes
        };
        let mut row = [b' '; 74];
        row[..20].copy_from_slice(b"18446744073709551615");
        row[21..25].copy_from_slice(b"A??z");
        row[46..53].copy_from_slice(b"Waiting");
        row[72..74].copy_from_slice(b"99");
        assert_eq!(check("A\nЖz", TaskState::Waiting, 99, face, &row, 0x70), 74);
        assert_eq!(check("A\nЖz", TaskState::Waiting, 99, face, &row, 0x70), 0);

        row[71..74].copy_from_slice(b"100");
        assert_eq!(check("A\nЖz", TaskState::Waiting, 100, face, &row, 0x70), 3);
        row[54..74].copy_from_slice(b"18446744073709551615");
        assert!(check("A\nЖz", TaskState::Waiting, u64::MAX, face, &row, 0x70) > 0);
        row[54..74].fill(b' ');
        row[73] = b'9';
        assert_eq!(check("A\nЖz", TaskState::Waiting, 9, face, &row, 0x70), 20);
        row[21..45].fill(b' ');
        row[21] = b'X';
        row[46..53].copy_from_slice(b"Ready  ");
        assert!(check("X", TaskState::Ready, 9, face, &row, 0x70) > 0);
        assert_eq!(check("X", TaskState::Ready, 9, cyan, &row, 0x30), 74);
        assert_eq!(check("X", TaskState::Ready, 9, cyan, &row, 0x30), 0);
    }

    #[test_case]
    fn task_manager_identical_snapshot_zero_writes_and_removed_rows_reappear_cleanly() {
        use crate::task::{Task, executor::Executor, stats};
        let face = ColorCode::new(Color::Black, Color::LightGray);
        assert!(stats::snapshot().is_empty());
        let mut fixed = Executor::new();
        assert!(fixed.spawn(Task::named("short", core::future::pending())));
        let mut many = Executor::new();
        for _ in 0..11 {
            assert!(many.spawn(Task::named("abcdefghijklmnopqrstuvwxyz", core::future::pending())));
        }
        let mut d = Desktop::new(MemoryStats { regions: 0, bytes: 0 });
        d.navigate(MenuKey::Up);
        d.navigate(MenuKey::Up);
        d.navigate(MenuKey::Enter);
        assert_eq!(d.screen(), Screen::TaskManager);
        d.clock_text = *b"12:34:56";
        d.render_task_manager();
        let mut previous = vga_words();
        let mut patch = |clock: &[u8; 8]| {
            let snapshot = stats::snapshot();
            let mut sorted = snapshot;
            sorted.sort_by_id();
            let mut writes = 0;
            with_frame(|f| { writes = patch_task_manager(f, clock, &sorted, face); });
            let actual = vga_words();
            assert_eq!(writes, actual.iter().zip(previous.iter()).filter(|(a,b)| a != b).count());
            for i in 0..2000 {
                let (x,y) = (i%80,i/80);
                if !(y == 0 && (56..64).contains(&x))
                    && !((3..77).contains(&x) && ((8..18).contains(&y) || y == 19)) {
                    assert_eq!(actual[i], previous[i], "outside task table and clock: {}", i);
                }
            }
            assert_eq!(stats::snapshot(), snapshot);
            previous = actual;
            writes
        };
        let unchanged = patch(b"12:34:56");
        crate::serial_println!("Unchanged task snapshot and clock: actual VGA writes={}", unchanged);
        assert_eq!(unchanged, 0);
        assert_eq!(patch(b"12:34:57"), 1);
        assert_eq!(patch(b"12:34:57"), 0);

        drop(many);
        assert!(patch(b"12:34:57") > 0);
        assert_vga(3,19,b"Showing 1 of 1  ",0x70);
        for y in 9..18 { assert_vga(3,y,&[b' '; 74],0x70); }
        assert_eq!(patch(b"12:34:57"), 0);
        drop(fixed);
        assert!(patch(b"12:34:57") > 0);
        assert_vga(3,19,b"Showing 0 of 0  ",0x70);
        for y in 8..18 { assert_vga(3,y,&[b' '; 74],0x70); }
        assert_eq!(patch(b"12:34:57"), 0);

        let mut new = Executor::new();
        assert!(new.spawn(Task::named("new", core::future::pending())));
        assert!(patch(b"12:34:57") > 0);
        assert_vga(24,8,b"new                     ",0x70);
        assert_vga(3,19,b"Showing 1 of 1  ",0x70);
        for y in 9..18 { assert_vga(3,y,&[b' '; 74],0x70); }
        assert_eq!(patch(b"12:34:57"), 0);
        drop(new);
        assert!(stats::snapshot().is_empty());
    }
}
