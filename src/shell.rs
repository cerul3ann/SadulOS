mod commands;
mod files;
mod style;

use crate::stats::MemoryStats;

pub(crate) const BANNER: &str = "SadulOS | Type help for commands";

const LINE_CAPACITY: usize = 72;
const BYTES_PER_MIB: u64 = 1_048_576;

#[derive(Clone)]
pub(crate) struct Line {
    bytes: [u8; LINE_CAPACITY],
    len: usize,
}

impl Line {
    pub(crate) const fn new() -> Self {
        Self {
            bytes: [0; LINE_CAPACITY],
            len: 0,
        }
    }

    pub(crate) fn push(&mut self, byte: u8) -> bool {
        self.insert(self.len, byte)
    }

    fn insert(&mut self, at: usize, byte: u8) -> bool {
        if at > self.len || self.len == self.bytes.len() || !(b' '..=b'~').contains(&byte) {
            return false;
        }

        self.bytes.copy_within(at..self.len, at + 1);
        self.bytes[at] = byte;
        self.len += 1;
        true
    }

    #[cfg(test)]
    pub(crate) fn pop(&mut self) -> bool {
        self.remove_before(self.len)
    }

    fn remove_before(&mut self, at: usize) -> bool {
        if at == 0 || at > self.len { return false; }
        self.bytes.copy_within(at..self.len, at - 1);
        self.len -= 1;
        true
    }

    pub(crate) fn clear(&mut self) {
        self.len = 0;
    }

    pub(crate) fn as_str(&self) -> &str {
        // Only printable ASCII can be added to the occupied prefix.
        core::str::from_utf8(&self.bytes[..self.len]).expect("line contains only printable ASCII")
    }
}

/// Borrows the command and its argument after trimming literal ASCII spaces.
pub(crate) fn parse(line: &str) -> (&str, &str) {
    let line = line.trim_matches(' ');
    match line.split_once(' ') {
        Some((command, argument)) => (command, argument.trim_start_matches(' ')),
        None => (line, &line[line.len()..]),
    }
}

const HISTORY_CAPACITY: usize = 8;

struct History {
    entries: [Line; HISTORY_CAPACITY],
    next: usize,
    len: usize,
}

impl History {
    const fn new() -> Self {
        Self {
            entries: [const { Line::new() }; HISTORY_CAPACITY],
            next: 0,
            len: 0,
        }
    }

    fn record(&mut self, line: &Line) {
        // Trimming an input Line cannot introduce non-ASCII bytes or exceed its capacity.
        let input = line.as_str().trim_matches(' ').as_bytes();
        let entry = &mut self.entries[self.next];
        entry.bytes[..input.len()].copy_from_slice(input);
        entry.len = input.len();

        self.next = (self.next + 1) % HISTORY_CAPACITY;
        self.len = (self.len + 1).min(HISTORY_CAPACITY);
    }

    fn iter(&self) -> impl Iterator<Item = &str> {
        let oldest = (self.next + HISTORY_CAPACITY - self.len) % HISTORY_CAPACITY;
        (0..self.len).map(move |offset| self.entries[(oldest + offset) % HISTORY_CAPACITY].as_str())
    }
}

pub(crate) struct Shell {
    line: Line,
    cursor: usize,
    browsing: usize, // 0 = draft, 1 = newest entry
    draft: Option<(Line, usize)>,
    memory_stats: MemoryStats,
    history: History,
    files: crate::ramfs::RamFs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action { Stay, Menu, Edit(crate::ramfs::Name) }
#[derive(Clone, Copy)]
pub(crate) enum EditKey { Left, Right, Up, Down, Tab }

fn calculate(arg: &str) -> Result<i32, &'static str> {
    if arg.len() > 24 { return Err("Expression exceeds 24 characters"); }
    crate::calculator::evaluate(arg).map_err(|error| error.message())
}

enum Output<'a> {
    Echo(u8),
    Erase,
    NewLine,
    Prompt,
    TextLine(&'a str),
    Error(&'a str),
    Palette(u8),
    Power(crate::power::Request),
    Formatted(core::fmt::Arguments<'a>),
    TickLine(u64),
    MemoryLine { regions: usize, bytes: u64, mib: u64 },
    ClearScreen,
}

fn clock_output(command: &str, clock: Option<crate::rtc::Clock>, mut emit: impl for<'a> FnMut(Output<'a>)) {
    match clock {
        None => emit(Output::Error("RTC unavailable")),
        Some(c) if command == "date" => emit(Output::Formatted(format_args!("{:04}-{:02}-{:02}", c.year, c.month, c.day))),
        Some(c) => emit(Output::Formatted(format_args!("{:02}:{:02}:{:02}", c.hour, c.minute, c.second))),
    }
}


fn ps_task_line(
    id: u64, name: &str, state: crate::task::stats::TaskState, polls: u64,
    mut emit: impl for<'a> FnMut(Output<'a>),
) {
    // At most 24 printable ASCII cells for the label, even for an unusually
    // long or non-ASCII static task name. The registry name/identity is unchanged.
    let mut label = [b' '; 24];
    for (cell, ch) in label.iter_mut().zip(name.chars()) {
        *cell = if (' '..='~').contains(&ch) { ch as u8 } else { b'?' };
    }
    let label = core::str::from_utf8(&label).expect("ASCII task label");
    // 20 decimal ID + 24 name + 7 state + 20 decimal polls + 3 spaces = 74.
    // The full u64 values fit without wrapping or truncation.
    emit(Output::Formatted(format_args!("{:<20} {} {:<7} {:>20}", id, label, state.as_str(), polls)));
}

fn ps_output(mut snapshot: crate::task::stats::TaskSnapshots, mut emit: impl for<'a> FnMut(Output<'a>)) {
    // Sort only the owned bounded copy, outside the registry lock and IRQ mask.
    snapshot.sort_by_id();
    emit(Output::Formatted(format_args!("{:<20} {:<24} {:<7} {:>20}", "ID", "NAME", "STATE", "POLLS")));
    for row in snapshot.iter() {
        ps_task_line(row.id.as_u64(), row.name, row.state, row.polls, &mut emit);
    }
}

fn memory_line(memory: &MemoryStats) -> Output<'static> {
    Output::MemoryLine { regions: memory.regions, bytes: memory.bytes, mib: memory.bytes / BYTES_PER_MIB }
}

impl Shell {
    pub(crate) fn new(memory_stats: MemoryStats) -> Self {
        Self {
            line: Line::new(),
            cursor: 0, browsing: 0, draft: None,
            memory_stats,
            history: History::new(),
            files: crate::ramfs::RamFs::new(),
        }
    }

    /// The editor opens and saves through the same file table as dir and type.
    pub(crate) fn open_editor(&self, name: &str) -> Result<crate::editor::EditorSession, crate::ramfs::Error> {
        crate::editor::EditorSession::open(&self.files, name)
    }

    pub(crate) fn open_existing_editor(&self, name: crate::ramfs::Name) -> Result<crate::editor::EditorSession, crate::ramfs::Error> {
        crate::editor::EditorSession::open_existing(&self.files, name)
    }

    pub(crate) fn save_editor(&mut self, session: &mut crate::editor::EditorSession) -> Result<(), crate::ramfs::Error> {
        session.save(&mut self.files)
    }

    /// File Manager creates exactly one empty entry through the same RAMFS.
    pub(crate) fn create_file(&mut self, name: crate::ramfs::Name) -> Result<(), crate::ramfs::Error> {
        self.files.touch(name.as_str())
    }

    pub(crate) fn copy_file(&mut self, source: crate::ramfs::Name, destination: crate::ramfs::Name) -> Result<(), crate::ramfs::Error> {
        self.files.copy(source.as_str(), destination.as_str())
    }

    pub(crate) fn rename_file(&mut self, source: crate::ramfs::Name, destination: crate::ramfs::Name) -> Result<(), crate::ramfs::Error> {
        self.files.rename(source.as_str(), destination.as_str())
    }

    pub(crate) fn delete_file(&mut self, name: crate::ramfs::Name) -> Result<(), crate::ramfs::Error> {
        self.files.delete(name.as_str())
    }

    /// Snapshot only the metadata of the same RAMFS used by terminal commands.
    pub(crate) fn file_list(&self) -> crate::file_manager::FileList {
        crate::file_manager::FileList::from_ramfs(&self.files)
    }

    /// Discard an unfinished line without touching submitted command history.
    pub(crate) fn cancel_input(&mut self) {
        self.line.clear();
        self.cursor = 0;
        self.browsing = 0;
        self.draft = None;
    }

    pub(crate) fn redraw(&self) {
        crate::vga_buffer::input_line(self.line.as_str(), self.cursor, true);
    }

    fn move_cursor(&mut self, key: EditKey) {
        match key {
            EditKey::Left => self.cursor = self.cursor.saturating_sub(1),
            EditKey::Right => self.cursor = (self.cursor+1).min(self.line.len),
            EditKey::Up | EditKey::Down => {
                match key {
                    EditKey::Up if self.browsing < self.history.len => {
                        if self.browsing == 0 { self.draft = Some((self.line.clone(), self.cursor)); }
                        self.browsing += 1;
                    }
                    EditKey::Down if self.browsing > 0 => self.browsing -= 1,
                    _ => return,
                }
                if self.browsing == 0 {
                    if let Some((line,pos)) = self.draft.take() { self.line=line; self.cursor=pos; }
                } else {
                    let i=(self.history.next+HISTORY_CAPACITY-self.browsing)%HISTORY_CAPACITY;
                    self.line=self.history.entries[i].clone(); self.cursor=self.line.len;
                }
            }
            EditKey::Tab => {}
        }
    }

    fn complete(&mut self, mut suggest: impl FnMut(&str)) {
        let copy = self.line.clone();
        let text = copy.as_str();
        let start = text.len() - text.trim_start_matches(' ').len();
        let end = text[start..].find(' ').map_or(copy.len, |n| start+n);
        if self.cursor < start || self.cursor > end { return; }
        let prefix=&text[start..self.cursor];
        let tail=&text[self.cursor..end];
        let matches=|| commands::all().filter(|cmd| {
            cmd.name.strip_prefix(prefix).is_some_and(|rest| rest.ends_with(tail))
        });
        let mut it=matches();
        let Some(first)=it.next() else { return };
        if it.next().is_none() {
            let extra=&first.name[prefix.len()..first.name.len()-tail.len()];
            if copy.len+extra.len() > LINE_CAPACITY { return; }
            for b in extra.bytes() { self.line.insert(self.cursor,b); self.cursor+=1; }
        } else {
            // One line per group of matching names; keep both draft and cursor.
            let mut row=Line::new();
            for cmd in matches() {
                if row.len>0 {
                    if row.len+1+cmd.name.len()>LINE_CAPACITY { suggest(row.as_str());row.clear(); }
                    else { row.push(b' '); }
                }
                for b in cmd.name.bytes() { row.push(b); }
            }
            if row.len>0 { suggest(row.as_str()); }
        }
    }

    pub(crate) fn edit(&mut self, key: EditKey) {
        if matches!(key,EditKey::Tab) {
            crate::vga_buffer::input_line(self.line.as_str(), self.cursor, false);
            let mut shown=false;
            self.complete(|row| {
                if !shown { crate::println!(); shown=true; }
                crate::println!("{}",row);
            });
            if shown { crate::vga_buffer::prompt(); }
        } else { self.move_cursor(key); }
        self.redraw();
    }

    pub(crate) fn on_char(&mut self, character: char) -> Action {
        if matches!(character, '\r' | '\n') {
            crate::vga_buffer::input_line(self.line.as_str(), self.cursor, false);
        }
        let action = self.handle_char(character, |output| match output {
            Output::Echo(byte) => crate::print!("{}", char::from(byte)),
            Output::Erase => crate::vga_buffer::erase_last(),
            Output::NewLine => crate::println!(),
            Output::Prompt => crate::vga_buffer::prompt(),
            Output::TextLine(text) => crate::println!("{}", text),
            Output::Error(text) => crate::vga_buffer::error_line(text),
            Output::Palette(attr) => crate::vga_buffer::set_terminal_color(attr),
            Output::Power(request) => crate::vga_buffer::error_line(crate::power::perform(request)),
            Output::Formatted(args) => crate::println!("{}", args),
            Output::TickLine(value) => crate::println!("Ticks: {}", value),
            Output::MemoryLine { regions, bytes, mib } => crate::println!(
                "Usable at boot: {} regions, {} bytes, {} MiB",
                regions, bytes, mib
            ),
            Output::ClearScreen => crate::vga_buffer::clear_screen(),
        });
        if action == Action::Stay { self.redraw(); }
        action
    }

    fn handle_char(&mut self, character: char, mut emit: impl for<'a> FnMut(Output<'a>)) -> Action {
        match character {
            '\x08' => {
                if self.line.remove_before(self.cursor) {
                    self.cursor -= 1;
                    emit(Output::Erase);
                }
            }
            '\r' | '\n' => {
                let (command, argument) = parse(self.line.as_str());
                if !command.is_empty() && command != "history" {
                    self.history.record(&self.line);
                }
                if command == "menu" && argument.is_empty() {
                    self.cancel_input();
                    return Action::Menu; // The router draws the menu; no terminal prompt.
                }
                if command == "edit" {
                    // Validate one complete filename before emitting an opening
                    // action. The existing parser already trims outer spaces.
                    let name = if argument.is_empty() || argument.contains(' ') {
                        Err("Usage: edit NAME")
                    } else {
                        crate::ramfs::Name::parse(argument).map_err(crate::ramfs::Error::message)
                    };
                    self.cancel_input();
                    return match name {
                        Ok(name) => Action::Edit(name), // No prompt until Editor closes.
                        Err(message) => {
                            emit(Output::NewLine);
                            emit(Output::Error(message));
                            emit(Output::Prompt);
                            Action::Stay
                        }
                    };
                }
                if command == "clear" && argument.is_empty() {
                    emit(Output::ClearScreen);
                } else {
                    emit(Output::NewLine);
                    match command {
                        "" => {}
                        "clear" => emit(Output::Error("Usage: clear")),
                        "help" => {
                            if let Err(message) = commands::help(argument, |s| emit(Output::TextLine(s))) {
                                emit(Output::Error(message));
                            }
                        }
                        "ps" if argument.is_empty() => {
                            ps_output(crate::task::stats::snapshot(), &mut emit);
                        }
                        "ps" => emit(Output::Error("Usage: ps")),
                        "dir" => files::dir(&self.files, argument, &mut emit),
                        "touch" => files::touch(&mut self.files, argument, &mut emit),
                        "write" => files::write(&mut self.files, argument, &mut emit),
                        "type" => files::display(&self.files, argument, &mut emit),
                        "del" => files::delete(&mut self.files, argument, &mut emit),
                        "rename" => files::rename(&mut self.files, argument, &mut emit),
                        "copy" => files::copy(&mut self.files, argument, &mut emit),
                        "color" => match style::parse(argument) {
                            Some(attr) => emit(Output::Palette(attr)),
                            None => emit(Output::Error("Usage: color [BGFG] (different colors, BG 0-7)")),
                        },
                        "ver" if argument.is_empty() => emit(Output::TextLine(commands::VERSION)),
                        "ver" => emit(Output::Error("Usage: ver")),
                        "history" if argument.is_empty() => {
                            for entry in self.history.iter() {
                                emit(Output::TextLine(entry));
                            }
                        }
                        "history" => emit(Output::Error("Usage: history")),
                        "menu" => emit(Output::Error("Usage: menu")),
                        "reboot" if argument.is_empty() => emit(Output::Power(crate::power::Request::Reboot)),
                        "shutdown" if argument.is_empty() => emit(Output::Power(crate::power::Request::Shutdown)),
                        "reboot" => emit(Output::Error("Usage: reboot")),
                        "shutdown" => emit(Output::Error("Usage: shutdown")),
                        "calc" => match calculate(argument) {
                            Ok(value) => emit(Output::Formatted(format_args!("Result: {}", value))),
                            Err(message) => emit(Output::Error(message)),
                        },
                        "echo" => emit(Output::TextLine(argument)),
                        "uptime" if argument.is_empty() => {
                            let uptime = crate::uptime::Uptime::from_ticks(crate::interrupts::ticks());
                            emit(Output::Formatted(format_args!("{}", uptime)));
                        }
                        "uptime" => emit(Output::Error("Usage: uptime")),
                        "ticks" if argument.is_empty() => emit(Output::TickLine(crate::interrupts::ticks())),
                        "ticks" => emit(Output::Error("Usage: ticks")),
                        "mem" if argument.is_empty() => emit(memory_line(&self.memory_stats)),
                        "mem" => emit(Output::Error("Usage: mem")),
                        "date" | "time" if argument.is_empty() => {
                            clock_output(command, crate::rtc::read(), &mut emit);
                        }
                        "date" => emit(Output::Error("Usage: date")),
                        "time" => emit(Output::Error("Usage: time")),
                        "cpu" | "sysinfo" | "neofetch" if argument.is_empty() => {
                            let summary = command != "cpu";
                            if command == "neofetch" {
                                for line in style::LOGO { emit(Output::TextLine(line)); }
                            }
                            if summary { emit(Output::TextLine(commands::VERSION)); }
                            crate::cpu::CpuInfo::read().report(|args| emit(Output::Formatted(args)));
                            if summary {
                                let up = crate::uptime::Uptime::from_ticks(crate::interrupts::ticks());
                                emit(Output::Formatted(format_args!("Uptime: {}", up)));
                                emit(memory_line(&self.memory_stats));
                            }
                            if command == "neofetch" { emit(Output::TextLine("Display: VGA 80x25")); }
                        }
                        "neofetch" => emit(Output::Error("Usage: neofetch")),
                        "cpu" => emit(Output::Error("Usage: cpu")),
                        "sysinfo" => emit(Output::Error("Usage: sysinfo")),
                        "about" if argument.is_empty() => {
                            emit(Output::TextLine(
                                "SadulOS | Based on Phil Opp's Writing an OS in Rust",
                            ));
                        }
                        "about" => emit(Output::Error("Usage: about")),
                        _ => emit(Output::Error("Unknown command. Try help.")),
                    }
                }
                self.cancel_input();
                emit(Output::Prompt);
            }
            ' '..='~' => {
                let byte = character as u8;
                if self.line.insert(self.cursor, byte) {
                    self.cursor += 1;
                    emit(Output::Echo(byte));
                }
            }
            _ => {}
        }
        Action::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::{BANNER, Line, Output, Shell, parse};
    use crate::stats::MemoryStats;

    const TEST_MEMORY: MemoryStats = MemoryStats {
        regions: 0,
        bytes: 0,
    };

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Event {
        Echo(u8),
        Erase,
        NewLine,
        Prompt,
        TextLine,
        Palette,
        Power,
        Formatted,
        TickLine(u64),
        MemoryLine { regions: usize, bytes: u64, mib: u64 },
        ClearScreen,
    }

    struct TestOutput {
        events: [Option<Event>; 80],
        count: usize,
        row: [u8; 80],
        column: usize,
        last_line: [u8; 80],
        last_line_len: usize,
    }

    impl TestOutput {
        fn new() -> Self {
            let mut row = [b' '; 80];
            row[..4].copy_from_slice(b"os> ");
            Self {
                events: [None; 80],
                count: 0,
                row,
                column: 4,
                last_line: [0; 80],
                last_line_len: 0,
            }
        }

        fn submit(&mut self, shell: &mut Shell, command: &str) {
            for character in command.chars() {
                self.type_char(shell, character);
            }
            self.type_char(shell, '\n');
        }

        fn last_response(&self) -> &[u8] {
            &self.last_line[..self.last_line_len]
        }

        fn type_char(&mut self, shell: &mut Shell, character: char) {
            shell.handle_char(character, |output| {
                let event = match output {
                    Output::Echo(byte) => {
                        self.row[self.column] = byte;
                        self.column += 1;
                        Event::Echo(byte)
                    }
                    Output::Erase => {
                        self.column -= 1;
                        self.row[self.column] = b' ';
                        Event::Erase
                    }
                    Output::NewLine => {
                        self.row.fill(b' ');
                        self.column = 0;
                        Event::NewLine
                    }
                    Output::Prompt => {
                        self.row[..4].copy_from_slice(b"os> ");
                        self.column = 4;
                        Event::Prompt
                    }
                    Output::Palette(_) => Event::Palette,
                    Output::Power(_) => Event::Power,
                    Output::TextLine(text) | Output::Error(text) => {
                        self.last_line_len = text.len();
                        self.last_line[..text.len()].copy_from_slice(text.as_bytes());
                        self.row.fill(b' ');
                        self.column = 0;
                        Event::TextLine
                    }
                    Output::Formatted(_) => Event::Formatted,
                    Output::TickLine(value) => {
                        self.row.fill(b' ');
                        self.column = 0;
                        Event::TickLine(value)
                    }
                    Output::MemoryLine { regions, bytes, mib } => {
                        self.row.fill(b' ');
                        self.column = 0;
                        Event::MemoryLine { regions, bytes, mib }
                    }
                    Output::ClearScreen => {
                        self.row.fill(b' ');
                        self.column = 0;
                        Event::ClearScreen
                    }
                };
                self.events[self.count] = Some(event);
                self.count += 1;
            });
        }
    }

    fn submit_without_capture(shell: &mut Shell, command: &str) {
        for character in command.chars().chain(core::iter::once('\n')) {
            shell.handle_char(character, |_| {});
        }
    }

    fn assert_text_rows(shell: &mut Shell, request: &str, expected: &[&str]) {
        for character in request.chars() {
            shell.handle_char(character, |_| {});
        }

        let mut rows = expected.iter().copied();
        let mut stage = 0;
        shell.handle_char('\n', |output| match output {
            Output::NewLine => {
                assert_eq!(stage, 0);
                stage = 1;
            }
            Output::TextLine(line) | Output::Error(line) => {
                assert_eq!(stage, 1);
                assert_eq!(Some(line), rows.next());
            }
            Output::Formatted(args) => {
                assert_eq!(stage, 1);
                let text = alloc::fmt::format(args);
                assert_eq!(Some(text.as_str()), rows.next());
            }
            Output::Prompt => {
                assert_eq!(stage, 1);
                stage = 2;
            }
            _ => panic!("unexpected output"),
        });
        assert_eq!(stage, 2);
        assert!(rows.next().is_none());
        assert_eq!(shell.line.as_str(), "");
    }

    #[test_case]
    fn file_commands_create_and_list_without_replacing_duplicates() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "dir", &["Files: 0  Bytes: 0"]);
        assert_text_rows(&mut shell, "touch", &["Usage: touch NAME"]);
        assert_text_rows(&mut shell, "touch one two", &["Usage: touch NAME"]);
        assert_text_rows(&mut shell, "dir extra", &["Usage: dir"]);
        assert_text_rows(&mut shell, "touch Test.txt", &["Created"]);
        assert_text_rows(&mut shell, "touch TEST.TXT", &["Already exists"]);
        assert_text_rows(&mut shell, "dir", &["Test.txt  0 bytes", "Files: 1  Bytes: 0"]);
    }

    #[test_case]
    fn shell_writes_reads_replaces_and_clears_text() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "write", &["Usage: write NAME [TEXT]"]);
        assert_text_rows(&mut shell, "type a b", &["Usage: type NAME"]);
        assert_text_rows(&mut shell, "write absent x", &["Not found"]);
        assert_text_rows(&mut shell, "type absent", &["Not found"]);
        assert_text_rows(&mut shell, "touch hello.txt", &["Created"]);
        assert_text_rows(&mut shell, "write hello.txt Hello SadulOS!", &["Written"]);
        assert_text_rows(&mut shell, "dir", &["hello.txt  14 bytes", "Files: 1  Bytes: 14"]);
        assert_text_rows(&mut shell, "type HELLO.txt", &["Hello SadulOS!"]);
        assert_text_rows(&mut shell, "write   Hello.txt   a  b    ", &["Written"]);
        assert_text_rows(&mut shell, "type hello.txt", &["a  b"]);
        assert_text_rows(&mut shell, "write hello.txt", &["Written"]);
        assert_text_rows(&mut shell, "type hello.txt", &[""]);
    }

    #[test_case]
    fn delete_and_rename_validate_arity_and_preserve_files_on_error() {
        let mut shell = Shell::new(TEST_MEMORY);
        for cmd in ["del", "del a b"] { assert_text_rows(&mut shell, cmd, &["Usage: del NAME"]); }
        for cmd in ["rename", "rename a", "rename a b c"] {
            assert_text_rows(&mut shell, cmd, &["Usage: rename OLD NEW"]);
        }
        assert_text_rows(&mut shell, "touch Note", &["Created"]);
        assert_text_rows(&mut shell, "write note keep", &["Written"]);
        assert_text_rows(&mut shell, "rename Note NOTE", &["Already exists"]);
        assert_text_rows(&mut shell, "rename Note .bad", &["Invalid name"]);
        assert_text_rows(&mut shell, "rename   Note    Spare", &["Renamed"]);
        assert_text_rows(&mut shell, "type Note", &["Not found"]);
        assert_text_rows(&mut shell, "type spare", &["keep"]);
        assert_text_rows(&mut shell, "del Spare", &["Deleted"]);
        assert_text_rows(&mut shell, "del spare", &["Not found"]);
        assert_text_rows(&mut shell, "dir", &["Files: 0  Bytes: 0"]);
    }

    #[test_case]
    fn copied_file_keeps_its_text_after_other_commands() {
        let mut shell = Shell::new(TEST_MEMORY);
        for cmd in ["copy", "copy a", "copy a b c"] {
            assert_text_rows(&mut shell, cmd, &["Usage: copy SRC DST"]);
        }
        assert_text_rows(&mut shell, "copy absent b", &["Not found"]);
        assert_text_rows(&mut shell, "touch a", &["Created"]);
        assert_text_rows(&mut shell, "write a orig", &["Written"]);
        assert_text_rows(&mut shell, "copy a B", &["Copied"]);
        assert_text_rows(&mut shell, "copy a b", &["Already exists"]);
        assert_text_rows(&mut shell, "dir", &["a  4 bytes", "B  4 bytes", "Files: 2  Bytes: 8"]);
        assert_text_rows(&mut shell, "write a newer", &["Written"]);
        assert_text_rows(&mut shell, "del a", &["Deleted"]);
        assert_text_rows(&mut shell, "type b", &["orig"]);
        assert_text_rows(&mut shell, "dir", &["B  4 bytes", "Files: 1  Bytes: 4"]);
    }

    #[test_case]
    fn file_demo_sequence_survives_clear_and_stays_out_of_another_shell() {
        let mut shell = Shell::new(TEST_MEMORY);
        for (request, reply) in [
            ("touch hello.txt","Created"), ("write hello.txt Hello SadulOS!","Written"),
            ("copy hello.txt backup.txt","Copied"), ("rename backup.txt demo.txt","Renamed"),
            ("del hello.txt","Deleted"),
        ] { assert_text_rows(&mut shell,request,&[reply]); }
        assert_text_rows(&mut shell, "dir", &["demo.txt  14 bytes","Files: 1  Bytes: 14"]);
        submit_without_capture(&mut shell,"clear");
        for ch in "unsent".chars() { shell.handle_char(ch, |_| {}); }
        shell.cancel_input();
        assert_text_rows(&mut shell,"type demo.txt",&["Hello SadulOS!"]);
        let mut other = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut other,"dir",&["Files: 0  Bytes: 0"]);
        assert_text_rows(&mut shell,"dir",&["demo.txt  14 bytes","Files: 1  Bytes: 14"]);
    }

    #[test_case]
    fn history_caps_nine_commands_to_the_latest_eight() {
        let mut shell = Shell::new(TEST_MEMORY);
        let commands = [
            "echo h01", "echo h02", "echo h03", "echo h04", "echo h05",
            "echo h06", "echo h07", "echo h08", "echo h09",
        ];
        for command in commands {
            submit_without_capture(&mut shell, command);
        }
        assert_text_rows(&mut shell, "history", &commands[1..]);
        assert_text_rows(&mut shell, "history", &commands[1..]);
    }

    #[test_case]
    fn history_keeps_order_from_empty_to_multiple_wraps() {
        let mut shell = Shell::new(TEST_MEMORY);
        let commands = [
            "echo a", "echo b", "echo c", "echo d", "echo e", "echo f", "echo g",
            "echo h", "echo i", "echo j", "echo k", "echo l", "echo m", "echo n",
            "echo o", "echo p", "echo q", "echo r", "echo s", "echo t", "echo u",
            "echo v", "echo w", "echo x", "echo y", "echo z",
        ];
        assert_text_rows(&mut shell, "history", &[]);
        for (index, &command) in commands.iter().enumerate() {
            submit_without_capture(&mut shell, command);
            let count = index + 1;
            if matches!(count, 1 | 8 | 26) {
                assert_text_rows(&mut shell, "history", &commands[count.saturating_sub(8)..count]);
            }
        }
    }

    #[test_case]
    fn history_overwrites_a_full_length_entry_without_showing_stale_bytes() {
        let mut shell = Shell::new(TEST_MEMORY);
        let long = "abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789";
        assert_eq!(long.len(), 72);
        submit_without_capture(&mut shell, long);
        assert_text_rows(&mut shell, "history", &[long]);

        let newest = ["a", "b", "c", "d", "e", "f", "g", "z"];
        for command in newest {
            submit_without_capture(&mut shell, command);
        }
        assert_text_rows(&mut shell, "history", &newest);
    }

    #[test_case]
    fn history_preserves_command_text_and_skips_blank_and_history_queries() {
        let mut shell = Shell::new(TEST_MEMORY);
        for command in ["  EcHo  One  TWO  ", "echo  ok", "echo  ok", "clear", "", "   "] {
            submit_without_capture(&mut shell, command);
        }
        let expected = ["EcHo  One  TWO", "echo  ok", "echo  ok", "clear"];
        assert_text_rows(&mut shell, "history", &expected);
        assert_text_rows(&mut shell, "  history  ", &expected);
        assert_text_rows(&mut shell, "history ignored", &["Usage: history"]);
        assert_text_rows(&mut shell, "history", &expected);
    }

    #[test_case]
    fn shell_accepts_mem_and_keeps_the_boot_snapshot() {
        let memory_stats = MemoryStats {
            regions: 7,
            bytes: 0x1_0000_1000,
        };
        let mut shell = Shell::new(memory_stats);
        let mut output = TestOutput::new();
        let wanted = [
            Some(Event::NewLine),
            Some(Event::MemoryLine {
                regions: 7,
                bytes: 0x1_0000_1000,
                mib: 4096,
            }),
            Some(Event::Prompt),
        ];

        output.submit(&mut shell, "mem");
        assert_eq!(&output.events[3..output.count], &wanted);
        assert_eq!(shell.line.as_str(), "");
        assert_eq!(output.column, 4);
        assert_eq!(&output.row[..4], b"os> ");

        output.submit(&mut shell, "echo ok");
        assert_eq!(output.last_response(), b"ok");
        let before = output.count;
        output.submit(&mut shell, "mem");
        assert_eq!(&output.events[before + 3..output.count], &wanted);
        assert_eq!(shell.memory_stats, memory_stats);
    }

    #[test_case]
    fn shell_mem_rounds_mib_down_at_binary_boundaries() {
        for (bytes, mib) in [(1_048_575, 0), (1_048_576, 1), (1_048_577, 1)] {
            let memory_stats = MemoryStats { regions: 1, bytes };
            let mut shell = Shell::new(memory_stats);
            let mut output = TestOutput::new();
            output.submit(&mut shell, "mem");
            assert_eq!(
                &output.events[3..output.count],
                &[
                    Some(Event::NewLine),
                    Some(Event::MemoryLine { regions: 1, bytes, mib }),
                    Some(Event::Prompt),
                ],
            );
        }
    }

    #[test_case]
    fn shell_accepts_ticks_and_restores_prompt() {
        let mut shell = Shell::new(TEST_MEMORY);
        let mut output = TestOutput::new();
        output.submit(&mut shell, "ticks");
        let effects = &output.events[5..output.count];
        assert!(
            matches!(
                effects,
                [Some(Event::NewLine), Some(Event::TickLine(_)), Some(Event::Prompt)]
            ),
            "expected newline, one ticks value and one prompt: {effects:?}"
        );
        assert_eq!(shell.line.as_str(), "");
        assert_eq!(output.column, 4);
        assert_eq!(&output.row[..4], b"os> ");
    }

    #[test_case]
    fn shell_backspace_only_erases_accepted_characters() {
        let mut shell = Shell::new(TEST_MEMORY);
        let mut output = TestOutput::new();
        output.type_char(&mut shell, '\x08');
        output.type_char(&mut shell, '\x08');
        assert_eq!(output.count, 0);
        assert_eq!(output.column, 4);
        assert_eq!(&output.row[..4], b"os> ");

        output.type_char(&mut shell, 'A');
        output.type_char(&mut shell, 'B');
        assert_eq!(shell.line.as_str(), "AB");
        assert_eq!(&output.row[..6], b"os> AB");

        output.type_char(&mut shell, '\x08');
        assert_eq!(shell.line.as_str(), "A");
        assert_eq!(&output.row[..6], b"os> A ");
        output.type_char(&mut shell, '\x08');
        assert_eq!(shell.line.as_str(), "");
        assert_eq!(&output.row[..6], b"os>   ");

        output.type_char(&mut shell, '\x08');
        assert_eq!(output.column, 4);
        assert_eq!(&output.row[..6], b"os>   ");
        assert_eq!(
            &output.events[..output.count],
            &[
                Some(Event::Echo(b'A')),
                Some(Event::Echo(b'B')),
                Some(Event::Erase),
                Some(Event::Erase),
            ],
        );
    }

    #[test_case]
    fn shell_enter_resets_the_line_and_prompts_once_per_enter() {
        let mut shell = Shell::new(TEST_MEMORY);
        let mut output = TestOutput::new();
        output.type_char(&mut shell, 'A');
        output.type_char(&mut shell, '\r');
        assert_eq!(shell.line.as_str(), "");
        assert_eq!(&output.row[..5], b"os>  ");
        output.type_char(&mut shell, '\n');
        assert_eq!(shell.line.as_str(), "");
        assert_eq!(output.column, 4);
        assert_eq!(&output.row[..5], b"os>  ");
        assert_eq!(
            &output.events[..output.count],
            &[
                Some(Event::Echo(b'A')),
                Some(Event::NewLine),
                Some(Event::TextLine),
                Some(Event::Prompt),
                Some(Event::NewLine),
                Some(Event::Prompt),
            ],
        );
        assert_eq!(output.last_response(), b"Unknown command. Try help.");
        output.type_char(&mut shell, 'B');
        assert_eq!(shell.line.as_str(), "B");
        assert_eq!(&output.row[..5], b"os> B");
    }

    #[test_case]
    fn shell_rejections_do_not_change_the_line_or_output() {
        let mut shell = Shell::new(TEST_MEMORY);
        let mut output = TestOutput::new();
        let expected: &[u8; 72] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789abcdefghXY";
        for &byte in &expected[..2] {
            output.type_char(&mut shell, char::from(byte));
        }

        for character in ['\x1f', '\x7f', '\u{0141}'] {
            output.type_char(&mut shell, character);
            assert_eq!(output.count, 2);
            assert_eq!(shell.line.as_str(), "AB");
            assert_eq!(&output.row[..7], b"os> AB ");
        }

        for &byte in &expected[2..] {
            output.type_char(&mut shell, char::from(byte));
        }
        let row_before = output.row;
        output.type_char(&mut shell, 'Z');
        assert_eq!(output.count, 72);
        assert_eq!(output.column, 76);
        assert_eq!(shell.line.as_str().as_bytes(), expected);
        assert_eq!(&output.row[..4], b"os> ");
        assert_eq!(&output.row[4..76], expected);
        assert_eq!(output.row, row_before);
    }

    #[test_case]
    fn shell_commands_report_only_supported_commands_and_preserve_arguments() {
        let mut shell = Shell::new(TEST_MEMORY);
        let mut output = TestOutput::new();
        assert_text_rows(&mut shell, "help", &["help echo clear about ticks mem history", "ver uptime cpu sysinfo date time ps", "calc menu color neofetch", "reboot shutdown", "dir touch write type del rename copy edit"]);
        output.submit(&mut shell, "echo  one  two");
        assert_eq!(output.last_response(), b"one  two");
        output.submit(&mut shell, "about");
        let text = core::str::from_utf8(output.last_response()).unwrap();
        assert!(text.contains("SadulOS"));
        assert!(text.contains("Phil Opp"));
    }

    #[test_case]
    fn every_help_topic_is_unique_ascii_and_fits_vga() {
        use super::commands;
        let mut shell = Shell::new(TEST_MEMORY);
        for cmd in commands::all() {
            assert_eq!(commands::all().filter(|c| c.name == cmd.name).count(), 1);
            assert_eq!(cmd.syntax.split(' ').next(), Some(cmd.name));
            for s in [cmd.name, cmd.syntax, cmd.description] {
                assert!(!s.is_empty() && s.len() <= 79);
                assert!(s.bytes().all(|b| (b' '..=b'~').contains(&b)));
            }
            assert!(cmd.name.len() + 5 <= super::LINE_CAPACITY);
            let mut request = Line::new();
            for b in b"help ".iter().copied().chain(cmd.name.bytes()) { assert!(request.push(b)); }
            assert_text_rows(&mut shell, request.as_str(), &[cmd.syntax, cmd.description]);
        }
    }

    #[test_case]
    fn editor_history_restores_draft_position_and_only_enter_records() {
        use super::EditKey::*;
        let mut s=Shell::new(TEST_MEMORY);
        for cmd in ["a","b","c","d","e","f","g","h","i"] { submit_without_capture(&mut s,cmd); }
        for c in "draft".chars() { s.handle_char(c, |_| {}); }
        s.move_cursor(Left); s.move_cursor(Left);
        for expected in ["i","h","g","f","e","d","c","b","b"] {
            s.move_cursor(Up); assert_eq!(s.line.as_str(),expected);
        }
        for _ in 0..8 { s.move_cursor(Down); }
        assert_eq!((s.line.as_str(),s.cursor),("draft",3));
        s.move_cursor(Up);s.handle_char('x', |_| {});
        assert_eq!(s.history.iter().last(),Some("i"));
        s.handle_char('\n', |_| {});assert_eq!(s.history.iter().last(),Some("ix"));
        s.move_cursor(Up);s.cancel_input();s.move_cursor(Down);
        assert!(s.line.as_str().is_empty() && s.cursor==0);
    }

    #[test_case]
    fn editor_bounds_and_completion_preserve_suffix_and_draft() {
        use super::EditKey::*;
        let mut s=Shell::new(TEST_MEMORY);
        for c in "ec tail".chars() {s.handle_char(c, |_| {});}
        for _ in 0..5 {s.move_cursor(Left);}
        s.complete(|_|panic!("one match"));assert_eq!(s.line.as_str(),"echo tail");
        for _ in 0..20 {s.move_cursor(Left);} assert_eq!(s.cursor,0);
        s.handle_char('\x08', |_| panic!("nothing to erase"));assert_eq!(s.line.as_str(),"echo tail");
        for _ in 0..20 {s.move_cursor(Right);} assert_eq!(s.cursor,9);
        s.complete(|_|panic!("argument must not complete"));assert_eq!(s.line.as_str(),"echo tail");
        s.cancel_input();s.handle_char('c', |_| {});
        let mut rows=0;s.complete(|r| {assert_eq!(r,"clear cpu calc color copy"); rows+=1;});
        assert_eq!((s.line.as_str(),s.cursor,rows),("c",1,1));
        s.cancel_input();s.handle_char('z', |_| {});s.complete(|_|panic!("no matches"));
        assert_eq!((s.line.as_str(),s.cursor),("z",1));
        s.cancel_input();for c in "n ".chars().chain(core::iter::repeat_n('x',70)) {s.handle_char(c, |_| {});}
        for _ in 0..71 {s.move_cursor(Left);}assert_eq!((s.cursor,s.line.len),(1,72));
        s.complete(|_|panic!("no room")); s.handle_char('b', |_|panic!("full"));
        assert_eq!((s.cursor,s.line.len,s.line.as_str().as_bytes()[0]),(1,72,b'n'));
        s.handle_char('\x08', |_| {});assert_eq!((s.cursor,s.line.len),(0,71));
    }

    #[test_case]
    fn power_rejects_arguments_without_dispatch_or_port_access() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "reboot x", &["Usage: reboot"]);
        assert_text_rows(&mut shell, "shutdown x", &["Usage: shutdown"]);
        for (cmd, wanted) in [("reboot",crate::power::Request::Reboot),("shutdown",crate::power::Request::Shutdown)] {
            let mut observed = None;
            for ch in cmd.chars().chain(core::iter::once('\n')) {
                shell.handle_char(ch, |event| if let Output::Power(req) = event {
                    assert!(observed.replace(req).is_none());
                });
            }
            assert_eq!(observed,Some(wanted)); // Observe intent only, never perform it here.
        }
    }

    #[test_case]
    fn color_and_neofetch_reject_invalid_arguments() {
        let mut shell = Shell::new(TEST_MEMORY);
        for bad in ["color 00", "color 77", "color gg", "color 8a", "color 00f", "color 0A x"] {
            assert_text_rows(&mut shell, bad, &["Usage: color [BGFG] (different colors, BG 0-7)"]);
        }
        assert_text_rows(&mut shell, "neofetch x", &["Usage: neofetch"]);
    }

    #[test_case]
    fn calculator_and_menu_reject_bad_inputs_without_leaving_terminal() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "calc", &["Enter an expression"]);
        assert_text_rows(&mut shell, "calc 1/0", &["Cannot divide by zero"]);
        assert_text_rows(&mut shell, "calc 00000000000000000000001+0", &["Expression exceeds 24 characters"]);
        assert_text_rows(&mut shell, "menu extra", &["Usage: menu"]);
    }

    #[test_case]
    fn terminal_calc_checks_exact_length_and_uses_window_arithmetic() {
        use super::calculate;
        for (expr,value) in [("12+30",42),("3-8",-5),("7/2",3),("0000000000000000000001+0",1)] {
            assert_eq!(calculate(expr), Ok(value));
        }
        assert_eq!(calculate("00000000000000000000001+0"), Err("Expression exceeds 24 characters"));
        assert_eq!(calculate("1/0"), Err(crate::calculator::CalcError::DivideByZero.message()));
        assert_eq!(calculate("2147483647+1"), Err(crate::calculator::CalcError::Overflow.message()));
    }

    #[test_case]
    fn menu_returns_one_action_without_a_prompt_and_preserves_history() {
        let mut shell = Shell::new(TEST_MEMORY);
        for ch in "menu".chars() { shell.handle_char(ch, |_| {}); }
        let action = shell.handle_char('\n', |_| panic!("unexpected terminal output on menu"));
        assert_eq!(action, super::Action::Menu);
        assert!(shell.line.as_str().is_empty());
        assert_text_rows(&mut shell, "history", &["menu"]);
    }

    #[test_case]
    fn date_time_reject_arguments_without_accessing_the_clock() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "date x", &["Usage: date"]);
        assert_text_rows(&mut shell, "time x", &["Usage: time"]);
        for name in ["date", "time"] {
            let mut rows = 0;
            super::clock_output(name, None, |ev| {
                assert!(matches!(ev, Output::Error("RTC unavailable"))); rows += 1;
            });
            assert_eq!(rows, 1);
        }
    }

    #[test_case]
    fn cpu_sysinfo_reject_extra_arguments_without_a_report() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "cpu x", &["Usage: cpu"]);
        assert_text_rows(&mut shell, "sysinfo x", &["Usage: sysinfo"]);
    }

    #[test_case]
    fn uptime_command_validates_arguments_and_has_help() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "uptime extra", &["Usage: uptime"]);
        assert_text_rows(&mut shell, "help uptime", &["uptime", "Show elapsed kernel time as HH:MM:SS."]);
    }

    #[test_case]
    fn help_topic_errors_and_version_are_distinct() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "help mem", &["mem", "Show usable memory at boot."]);
        assert_text_rows(&mut shell, "help bogus", &["Unknown help topic. Type help."]);
        assert_text_rows(&mut shell, "help mem x", &["Usage: help [name]"]);
        assert_text_rows(&mut shell, "ver", &[concat!("SadulOS | package ", env!("CARGO_PKG_VERSION"), " | x86_64")]);
        assert_text_rows(&mut shell, "ver x", &["Usage: ver"]);
    }

    #[test_case]
    fn shell_clear_requests_a_clean_screen_then_one_prompt() {
        let mut shell = Shell::new(TEST_MEMORY);
        let mut output = TestOutput::new();
        output.submit(&mut shell, "clear");
        assert_eq!(
            &output.events[5..output.count],
            &[Some(Event::ClearScreen), Some(Event::Prompt)],
        );
        assert_eq!(shell.line.as_str(), "");
        assert_eq!(output.column, 4);
        assert_eq!(&output.row[..4], b"os> ");
        assert!(output.row[4..].iter().all(|&byte| byte == b' '));
    }

    #[test_case]
    fn shell_blank_input_is_silent_and_unknown_commands_do_not_block_echo() {
        let mut shell = Shell::new(TEST_MEMORY);
        let mut output = TestOutput::new();
        output.submit(&mut shell, "");
        output.submit(&mut shell, "   ");
        assert_eq!(
            &output.events[..output.count],
            &[
                Some(Event::NewLine),
                Some(Event::Prompt),
                Some(Event::Echo(b' ')),
                Some(Event::Echo(b' ')),
                Some(Event::Echo(b' ')),
                Some(Event::NewLine),
                Some(Event::Prompt),
            ],
        );
        output.submit(&mut shell, "oops");
        assert_eq!(output.last_response(), b"Unknown command. Try help.");
        output.submit(&mut shell, "echo ok");
        assert_eq!(output.last_response(), b"ok");
        assert_eq!(shell.line.as_str(), "");
    }

    #[test_case]
    fn banner_names_the_console_and_fits_one_ascii_row() {
        assert!(BANNER.starts_with("SadulOS"), "banner must identify SadulOS");
        assert!(BANNER.split(' ').any(|word| word == "help"));
        assert!(BANNER.len() <= 80);
        assert!(BANNER.bytes().all(|byte| (b' '..=b'~').contains(&byte)));
    }

    #[test_case]
    fn parse_command_without_argument_trims_edge_spaces() {
        assert_eq!(parse("help"), ("help", ""));
        assert_eq!(parse("  help   "), ("help", ""));
    }

    #[test_case]
    fn parse_empty_and_space_only_lines() {
        assert_eq!(parse(""), ("", ""));
        assert_eq!(parse("   "), ("", ""));
    }

    #[test_case]
    fn parse_preserves_inner_spaces_in_the_argument() {
        assert_eq!(parse("echo  one  two"), ("echo", "one  two"));
        assert_eq!(parse("  echo  one  two  "), ("echo", "one  two"));
    }

    #[test_case]
    fn parse_only_uses_literal_spaces() {
        assert_eq!(
            parse("\thelp\t one\t  two\t"),
            ("\thelp\t", "one\t  two\t"),
        );
    }

    #[test_case]
    fn parse_returns_subslices_of_its_input() {
        let data = *b"  echo  one  two  ";
        let input = core::str::from_utf8(&data).unwrap();
        let (command, argument) = parse(input);
        assert_eq!(command.as_ptr(), input[2..6].as_ptr());
        assert_eq!(argument.as_ptr(), input[8..16].as_ptr());

        let data = *b"  help  ";
        let input = core::str::from_utf8(&data).unwrap();
        let (command, argument) = parse(input);
        assert_eq!(command.as_ptr(), input[2..6].as_ptr());
        assert!(argument.is_empty());
        let start = input.as_ptr() as usize;
        assert!((start..=start + input.len()).contains(&(argument.as_ptr() as usize)));

        let data = *b"   ";
        let spaces = core::str::from_utf8(&data).unwrap();
        for input in [spaces, &spaces[1..1]] {
            let (command, argument) = parse(input);
            assert_eq!((command, argument), ("", ""));
            let start = input.as_ptr() as usize;
            let source = start..=start + input.len();
            assert!(source.contains(&(command.as_ptr() as usize)));
            assert!(source.contains(&(argument.as_ptr() as usize)));
        }
    }

    #[test_case]
    fn line_accepts_printable_ascii_boundaries() {
        let mut line = Line::new();
        assert_eq!(line.as_str(), "");
        assert!(line.push(b' '), "space must be accepted");
        assert!(line.push(b'~'), "tilde must be accepted");
        assert_eq!(line.as_str(), " ~");
    }

    #[test_case]
    fn line_clear_is_idempotent_and_reuses_the_buffer() {
        let mut line = Line::new();
        for &byte in b"previous text" {
            assert!(line.push(byte));
        }

        line.clear();
        assert_eq!(line.as_str(), "", "clear must remove visible content");
        line.clear();
        assert_eq!(line.as_str(), "");
        assert!(!line.pop());

        assert!(line.push(b'O'));
        assert!(line.push(b'K'));
        assert_eq!(line.as_str(), "OK");
    }

    #[test_case]
    fn line_pop_handles_empty_and_single_byte() {
        let mut line = Line::new();
        assert!(!line.pop());
        assert!(!line.pop());
        assert_eq!(line.as_str(), "");

        assert!(line.push(b'X'));
        assert!(line.pop(), "pop must report removal");
        assert_eq!(line.as_str(), "");
        assert!(!line.pop());
    }

    #[test_case]
    fn line_pop_reopens_one_slot_in_a_full_line() {
        let mut line = Line::new();
        let original: &[u8; 72] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789abcdefghXY";
        let replaced: &[u8; 72] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789abcdefghXZ";
        for &byte in original {
            assert!(line.push(byte));
        }

        assert!(!line.push(b'!'));
        assert_eq!(line.as_str().as_bytes(), original);
        assert!(line.pop(), "pop must report removal from a full line");
        assert_eq!(line.as_str().as_bytes(), &original[..71]);
        assert!(line.push(b'Z'));
        assert_eq!(line.as_str().as_bytes(), replaced);
        assert!(!line.push(b'?'));
        assert_eq!(line.as_str().as_bytes(), replaced);
    }

    #[test_case]
    fn line_rejects_nonprintable_bytes_with_free_capacity() {
        let mut line = Line::new();
        assert!(line.push(b'A'));
        assert!(line.push(b'~'));

        for byte in [31, 127, 255] {
            assert!(!line.push(byte));
            assert_eq!(line.as_str().as_bytes(), b"A~");
        }

        assert!(line.push(b'!'));
        assert_eq!(line.as_str().as_bytes(), b"A~!");
    }

    #[test_case]
    fn line_rejects_the_73rd_byte_without_changing_content() {
        let mut line = Line::new();
        let expected: &[u8; 72] =
            b"0123456789012345678901234567890123456789012345678901234567890123456789XY";
        for &byte in expected {
            assert!(line.push(byte));
        }

        assert_eq!(line.as_str().as_bytes(), expected);
        assert!(!line.push(b'Z'));
        assert_eq!(line.as_str().as_bytes(), expected);
    }

    fn ps_rows(snapshot: crate::task::stats::TaskSnapshots) -> alloc::vec::Vec<alloc::string::String> {
        let mut rows = alloc::vec::Vec::new();
        super::ps_output(snapshot, |output| match output {
            Output::TextLine(s) => rows.push(alloc::string::String::from(s)),
            Output::Formatted(args) => rows.push(alloc::fmt::format(args)),
            _ => panic!("unexpected ps output"),
        });
        rows
    }

    fn assert_ps_matches_snapshot(snapshot: crate::task::stats::TaskSnapshots) {
        use alloc::vec::Vec;
        use crate::task::stats::TaskState;
        let rows = ps_rows(snapshot);
        assert_eq!(rows.len(), 1 + snapshot.len());
        assert_eq!(rows[0].split_whitespace().collect::<Vec<_>>(), ["ID", "NAME", "STATE", "POLLS"]);
        let mut expected = snapshot.iter().collect::<Vec<_>>();
        expected.sort_unstable_by_key(|row| row.id);
        for (line, row) in rows[1..].iter().zip(expected) {
            assert!(line.len() <= 80 && line.bytes().all(|b| (b' '..=b'~').contains(&b)));
            let fields: Vec<_> = line.split_whitespace().collect();
            assert_eq!(fields.len(), 4);
            assert_eq!(fields[0].parse::<u64>().unwrap(), row.id.as_u64());
            assert_eq!(fields[1], row.name);
            let expected_state = match row.state {
                TaskState::Ready => "Ready",
                TaskState::Running => "Running",
                TaskState::Waiting => "Waiting",
            };
            assert_eq!(fields[2], expected_state);
            assert_eq!(fields[3].parse::<u64>().unwrap(), row.polls);
        }
    }

    #[test_case]
    fn ps_formats_empty_single_full_and_reused_slot_actual_snapshots() {
        use crate::task::{Task, executor::Executor, stats};
        use core::future::pending;
        assert!(stats::snapshot().is_empty());
        assert_ps_matches_snapshot(stats::snapshot());
        let mut first = Executor::new();
        assert!(first.spawn(Task::named("first", pending())));
        let single = stats::snapshot();
        assert_eq!(single.len(), 1);
        assert_ps_matches_snapshot(single);
        assert_eq!(stats::snapshot(), single);

        let mut second = Executor::new();
        assert!(second.spawn(Task::named("same", pending())));
        drop(first);
        assert!(second.spawn(Task::named("same", pending())));
        let reused = stats::snapshot();
        let mut raw = reused.iter();
        assert!(raw.next().unwrap().id > raw.next().unwrap().id);
        assert_ps_matches_snapshot(reused);
        assert_eq!(stats::snapshot(), reused);
        drop(second);
        assert!(stats::snapshot().is_empty());

        let mut full = Executor::new();
        let tasks: alloc::vec::Vec<_> = (0..100).map(|_| Task::named("same", pending())).collect();
        for task in tasks.into_iter().rev() { assert!(full.spawn(task)); }
        let snapshot = stats::snapshot();
        assert_eq!(snapshot.len(), 100);
        assert_ps_matches_snapshot(snapshot);
        assert_eq!(stats::snapshot(), snapshot);
        drop(full);
        assert!(stats::snapshot().is_empty());
    }

    #[test_case]
    fn ps_row_fits_vga_without_truncating_ids_or_poll_counts() {
        use crate::task::stats::TaskState;
        use alloc::vec::Vec;
        let name = "abcdefghijklmnopqrstuvwxyz0123456789";
        for (state, expected) in [(TaskState::Ready,"Ready"), (TaskState::Running,"Running"), (TaskState::Waiting,"Waiting")] {
            let mut rows = Vec::new();
            super::ps_task_line(u64::MAX, name, state, u64::MAX, |output| match output {
                Output::Formatted(args) => rows.push(alloc::fmt::format(args)),
                _ => panic!("expected formatted row"),
            });
            assert_eq!(rows.len(), 1);
            let row = &rows[0];
            assert_eq!(row.len(), 74);
            assert!(row.bytes().all(|b| (b' '..=b'~').contains(&b)));
            assert_eq!(row.split_whitespace().collect::<Vec<_>>(), ["18446744073709551615","abcdefghijklmnopqrstuvwx",expected,"18446744073709551615"]);
        }
        let mut rows = Vec::new();
        super::ps_task_line(42, "a\n\u{0416}b", TaskState::Ready, 9, |output| match output {
            Output::Formatted(args) => rows.push(alloc::fmt::format(args)),
            _ => panic!("expected formatted row"),
        });
        assert_eq!(rows[0].split_whitespace().collect::<Vec<_>>(), ["42","a??b","Ready","9"]);
    }

    #[test_case]
    fn ps_is_one_help_topic_completes_and_rejects_argument_without_mutating_tasks() {
        use crate::task::{Task, executor::Executor, stats};
        assert_eq!(super::commands::all().count(), 28);
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "help ps", &["ps", "List live tasks and executor poll counts."]);
        shell.handle_char('p', |_| {});
        shell.complete(|_| panic!("ps must be the unique completion"));
        assert_eq!(shell.line.as_str(), "ps");
        assert_eq!(shell.cursor, 2);
        shell.cancel_input();
        let mut executor = Executor::new();
        assert!(executor.spawn(Task::named("witness", core::future::pending())));
        let before = stats::snapshot();
        let expected = ps_rows(before);
        let rows = expected.iter().map(|s| s.as_str()).collect::<alloc::vec::Vec<_>>();
        assert_text_rows(&mut shell, "ps", &rows);
        assert_text_rows(&mut shell, "ps extra", &["Usage: ps"]);
        assert_eq!(stats::snapshot(), before);
        drop(executor);
        assert!(stats::snapshot().is_empty());
    }

    #[test_case]
    fn shell_editor_session_shares_command_ramfs_without_a_second_store() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "touch Note.txt", &["Created"]);
        assert_text_rows(&mut shell, "write note.txt keep", &["Written"]);
        let mut session = shell.open_editor("NOTE.TXT").unwrap();
        assert_eq!(session.name(), "Note.txt");
        assert_eq!(session.buffer().bytes(), b"keep");
        session.buffer_mut().insert(b'!').unwrap();
        assert_text_rows(&mut shell, "type Note.txt", &["keep"]);
        shell.save_editor(&mut session).unwrap();
        assert_text_rows(&mut shell, "type note.txt", &["!keep"]);
        assert_text_rows(&mut shell, "dir", &["Note.txt  5 bytes", "Files: 1  Bytes: 5"]);
        let mut new = shell.open_editor("Blank").unwrap();
        assert_text_rows(&mut shell, "type blank", &["Not found"]);
        shell.save_editor(&mut new).unwrap();
        shell.save_editor(&mut new).unwrap();
        assert_text_rows(&mut shell, "dir", &["Note.txt  5 bytes", "Blank  0 bytes", "Files: 2  Bytes: 5"]);
        assert_text_rows(&mut shell, "type blank", &[""]);
        let mut discarded = shell.open_editor("note.txt").unwrap();
        discarded.buffer_mut().insert(b'x').unwrap();
        drop(discarded);
        assert_text_rows(&mut shell, "type Note.txt", &["!keep"]);
    }

    #[test_case]
    fn edit_command_validates_before_action_and_records_once_without_prompt() {
        use super::Action;
        let mut shell = Shell::new(TEST_MEMORY);
        assert_eq!(super::commands::all().count(), 28);
        assert_text_rows(&mut shell, "help edit", &["edit NAME", "Open a RAM file in the text editor."]);
        for request in ["edit", "edit a b", "edit a  b"] {
            assert_text_rows(&mut shell, request, &["Usage: edit NAME"]);
        }
        for request in ["edit .bad", "edit a/b", "edit 1234567890123456789012345"] {
            assert_text_rows(&mut shell, request, &["Invalid name"]);
        }
        assert!(shell.files.entries().next().is_none());
        for ch in "edi".chars() { shell.handle_char(ch, |_| {}); }
        shell.complete(|_| panic!("edit unique completion"));
        assert_eq!(shell.line.as_str(), "edit");
        for ch in " NoTe.TXT".chars() { shell.handle_char(ch, |_| {}); }
        let action = shell.handle_char('\n', |_| panic!("opening must not emit terminal output"));
        match action {
            Action::Edit(name) => assert_eq!(name.as_str(), "NoTe.TXT"),
            _ => panic!("expected owned edit name"),
        }
        assert!(shell.line.as_str().is_empty());
        assert_eq!(shell.cursor, 0);
        assert_eq!(shell.history.iter().filter(|s| *s == "edit NoTe.TXT").count(), 1);
        assert!(shell.files.entries().next().is_none());
    }

    #[test_case]
    fn file_list_empty_single_exact_name_length_selection_and_owned_snapshot() {
        let mut shell = Shell::new(TEST_MEMORY);
        let empty = shell.file_list();
        assert_eq!((empty.len(), empty.total_bytes(), empty.selected()), (0, 0, None));
        assert!(empty.iter().next().is_none());
        assert!(empty.get(0).is_none());
        assert!(empty.get(usize::MAX).is_none());
        let name = "ABCDEFGHIJKLMNOPQRSTUVwx";
        assert_eq!(name.len(), 24);
        assert_text_rows(&mut shell, &alloc::format!("touch {name}"), &["Created"]);
        let single = shell.file_list();
        assert_eq!((single.len(), single.total_bytes(), single.selected()), (1, 0, Some(0)));
        assert_eq!(single.get(0).map(|e| (e.name(), e.bytes())), Some((name, 0)));
        assert!(single.get(1).is_none());
        assert_eq!(single.iter().count(), 1);
        assert_text_rows(&mut shell, "dir", &["ABCDEFGHIJKLMNOPQRSTUVwx  0 bytes", "Files: 1  Bytes: 0"]);
        assert_text_rows(&mut shell, &alloc::format!("del {name}"), &["Deleted"]);
        let again = shell.file_list();
        assert_eq!((again.len(), again.total_bytes(), again.selected()), (0, 0, None));
        assert!(again.iter().next().is_none());
        drop(shell);
        assert_eq!(single.get(0).map(|e| (e.name(), e.bytes())), Some((name, 0)));
        assert_eq!(empty.len(), 0);
    }

    #[test_case]
    fn file_list_full_sixteen_exact_order_bytes_and_seventeenth_rejected() {
        let mut shell = Shell::new(TEST_MEMORY);
        let names = ["Z", "a", "Note.TXT", "File-4", "FILE_5", "6", "B", "X", "c",
                     "K", "M", "D", "Q", "W", "E", "ABCDEFGHIJKLMNOPQRSTUVwx"];
        for (i, name) in names.iter().enumerate() {
            assert_text_rows(&mut shell, &alloc::format!("touch {name}"), &["Created"]);
            let mut session = shell.open_editor(name).unwrap();
            for _ in 0..512 { session.buffer_mut().insert(b'A' + i as u8).unwrap(); }
            shell.save_editor(&mut session).unwrap();
        }
        let full = shell.file_list();
        assert_eq!((full.len(), full.total_bytes(), full.selected()), (16, 8192, Some(0)));
        assert_eq!(full.iter().map(|e| (e.name(), e.bytes())).collect::<alloc::vec::Vec<_>>(),
                   names.iter().copied().map(|name| (name, 512)).collect::<alloc::vec::Vec<_>>());
        for (i, name) in names.iter().enumerate() {
            assert_eq!(full.get(i).map(|e| (e.name(), e.bytes())), Some((*name, 512)));
        }
        assert!(full.get(16).is_none());
        assert_text_rows(&mut shell, "touch overflow", &["Directory full"]);
        assert_eq!(shell.file_list().iter().map(|e| (e.name(), e.bytes())).collect::<alloc::vec::Vec<_>>(),
                   full.iter().map(|e| (e.name(), e.bytes())).collect::<alloc::vec::Vec<_>>());
        assert_eq!(shell.file_list().total_bytes(), 8192);
        // File contents are not part of this metadata snapshot.
        let size = core::mem::size_of_val(&full);
        assert!(size <= 1024);
        crate::serial_print!("OS70_LIST_SIZE {} bytes\t", size);
    }

    #[test_case]
    fn file_list_refresh_reuses_actual_shell_catalogue_after_commands_and_editor() {
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "touch Zed.TXT", &["Created"]);
        assert_text_rows(&mut shell, "write zed.txt abc", &["Written"]);
        assert_text_rows(&mut shell, "touch Alpha", &["Created"]);
        let before = shell.file_list();
        assert_eq!(before.iter().map(|e| (e.name(), e.bytes())).collect::<alloc::vec::Vec<_>>(),
                   [("Zed.TXT", 3), ("Alpha", 0)]);
        assert_text_rows(&mut shell, "copy ZED.TXT Copy", &["Copied"]);
        assert_text_rows(&mut shell, "rename Alpha Beta", &["Renamed"]);
        let mut session = shell.open_editor("beta").unwrap();
        session.buffer_mut().insert(b'!').unwrap();
        assert_eq!(shell.file_list().get(1).unwrap().bytes(), 0);
        shell.save_editor(&mut session).unwrap();
        assert_text_rows(&mut shell, "del zed.txt", &["Deleted"]);
        assert_text_rows(&mut shell, "write Copy longer", &["Written"]);
        assert_text_rows(&mut shell, "dir", &["Beta  1 bytes", "Copy  6 bytes", "Files: 2  Bytes: 7"]);
        assert_text_rows(&mut shell, "type beta", &["!"]);
        assert_text_rows(&mut shell, "type copy", &["longer"]);
        let after = shell.file_list();
        assert_eq!((after.len(), after.total_bytes(), after.selected()), (2, 7, Some(0)));
        assert_eq!(after.iter().map(|e| (e.name(), e.bytes())).collect::<alloc::vec::Vec<_>>(),
                   [("Beta", 1), ("Copy", 6)]);
        assert!(after.get(2).is_none());
        drop(shell);
        assert_eq!(before.iter().map(|e| (e.name(), e.bytes())).collect::<alloc::vec::Vec<_>>(),
                   [("Zed.TXT", 3), ("Alpha", 0)]);
        assert_eq!(before.total_bytes(), 3);
    }

    #[test_case]
    fn zero_argument_commands_reject_extra_once_before_effects() {
        use alloc::{format, string::String, vec::Vec};
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "touch keep.txt", &["Created"]);
        assert_text_rows(&mut shell, "write keep.txt retained", &["Written"]);
        submit_without_capture(&mut shell, "echo witness");
        let files = shell.file_list();
        let requests = ["clear x", "about x", "ticks x", "mem x", "  history x  "];
        let expected_history = [
            "touch keep.txt", "write keep.txt retained", "echo witness",
            "clear x", "about x", "ticks x", "mem x",
        ];
        let mut all_correct = true;
        for (request, command) in requests.into_iter().zip(["clear", "about", "ticks", "mem", "history"]) {
            for ch in request.chars() { shell.handle_char(ch, |_| {}); }
            let mut observed: Vec<String> = Vec::new();
            let action = shell.handle_char('\n', |event| {
                observed.push(match event {
                    Output::NewLine => "NewLine".into(),
                    Output::Prompt => "Prompt".into(),
                    Output::ClearScreen => "ClearScreen".into(),
                    Output::Error(s) => format!("Error:{s}"),
                    Output::TextLine(s) => format!("TextLine:{s}"),
                    Output::TickLine(n) => format!("TickLine:{n}"),
                    Output::MemoryLine { regions, bytes, mib } => format!("MemoryLine:{regions},{bytes},{mib}"),
                    _ => "unexpected effect".into(),
                });
            });
            let expected = ["NewLine".into(), format!("Error:Usage: {command}"), "Prompt".into()];
            let correct = observed == expected && action == super::Action::Stay
                && shell.line.as_str().is_empty() && shell.cursor == 0
                && shell.browsing == 0 && shell.draft.is_none();
            crate::serial_print!("CLI_ARG {} {:?} correct={} ; ", command, observed, correct);
            all_correct &= correct;
        }
        let history: Vec<_> = shell.history.iter().collect();
        all_correct &= history == expected_history;
        assert_eq!(shell.file_list().iter().map(|f| (f.name(),f.bytes())).collect::<Vec<_>>(),
                   files.iter().map(|f| (f.name(),f.bytes())).collect::<Vec<_>>());
        assert_eq!(shell.open_existing_editor(crate::ramfs::Name::parse("keep.txt").unwrap()).unwrap().buffer().bytes(), b"retained");
        assert!(all_correct, "zero-argument command accepted a nonempty argument or changed submission state");
    }

    #[test_case]
    fn zero_argument_commands_accept_outer_spaces_and_keep_history_and_files() {
        use alloc::vec::Vec;
        let mut shell = Shell::new(TEST_MEMORY);
        assert_text_rows(&mut shell, "touch keep.txt", &["Created"]);
        assert_text_rows(&mut shell, "write keep.txt retained", &["Written"]);
        assert_text_rows(&mut shell, "  about  ", &["SadulOS | Based on Phil Opp's Writing an OS in Rust"]);
        let mut ticks = TestOutput::new();
        ticks.submit(&mut shell, "  ticks  ");
        assert!(matches!(&ticks.events[9..ticks.count], [Some(Event::NewLine), Some(Event::TickLine(_)), Some(Event::Prompt)]));
        let mut mem = TestOutput::new();
        mem.submit(&mut shell, " mem ");
        assert_eq!(&mem.events[5..mem.count], &[Some(Event::NewLine), Some(Event::MemoryLine { regions: 0, bytes: 0, mib: 0 }), Some(Event::Prompt)]);
        let mut clear = TestOutput::new();
        clear.submit(&mut shell, "  clear  ");
        assert_eq!(&clear.events[9..clear.count], &[Some(Event::ClearScreen), Some(Event::Prompt)]);
        let expected = ["touch keep.txt", "write keep.txt retained", "about", "ticks", "mem", "clear"];
        assert_text_rows(&mut shell, "  history  ", &expected);
        assert_eq!(shell.history.iter().collect::<Vec<_>>(), expected);
        assert_text_rows(&mut shell, "type keep.txt", &["retained"]);
    }
}
