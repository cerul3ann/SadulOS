pub(crate) const BANNER: &str = "SadulOS | Type help for commands";

const LINE_CAPACITY: usize = 72;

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
        if self.len == self.bytes.len() || !(b' '..=b'~').contains(&byte) {
            return false;
        }

        self.bytes[self.len] = byte;
        self.len += 1;
        true
    }

    pub(crate) fn pop(&mut self) -> bool {
        if self.len == 0 {
            return false;
        }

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

pub(crate) struct Shell {
    line: Line,
}

#[cfg_attr(test, derive(Clone, Copy, Debug, Eq, PartialEq))]
enum Output {
    Echo(u8),
    Erase,
    NewLine,
    Prompt,
}

impl Shell {
    pub(crate) const fn new() -> Self {
        Self { line: Line::new() }
    }

    pub(crate) fn on_char(&mut self, character: char) {
        self.handle_char(character, |output| match output {
            Output::Echo(byte) => crate::print!("{}", char::from(byte)),
            Output::Erase => crate::vga_buffer::erase_last(),
            Output::NewLine => crate::println!(),
            Output::Prompt => crate::vga_buffer::prompt(),
        });
    }

    fn handle_char(&mut self, character: char, mut emit: impl FnMut(Output)) {
        match character {
            '\x08' => {
                if self.line.pop() {
                    emit(Output::Erase);
                }
            }
            '\r' | '\n' => {
                self.line.clear();
                emit(Output::NewLine);
                emit(Output::Prompt);
            }
            ' '..='~' => {
                let byte = character as u8;
                if self.line.push(byte) {
                    emit(Output::Echo(byte));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BANNER, Line, Output, Shell, parse};

    struct TestOutput {
        events: [Option<Output>; 80],
        count: usize,
        row: [u8; 80],
        column: usize,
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
            }
        }

        fn type_char(&mut self, shell: &mut Shell, character: char) {
            shell.handle_char(character, |output| {
                self.events[self.count] = Some(output);
                self.count += 1;
                match output {
                    Output::Echo(byte) => {
                        self.row[self.column] = byte;
                        self.column += 1;
                    }
                    Output::Erase => {
                        self.column -= 1;
                        self.row[self.column] = b' ';
                    }
                    Output::NewLine => {
                        self.row.fill(b' ');
                        self.column = 0;
                    }
                    Output::Prompt => {
                        self.row[..4].copy_from_slice(b"os> ");
                        self.column = 4;
                    }
                }
            });
        }
    }

    #[test_case]
    fn shell_backspace_only_erases_accepted_characters() {
        let mut shell = Shell::new();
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
                Some(Output::Echo(b'A')),
                Some(Output::Echo(b'B')),
                Some(Output::Erase),
                Some(Output::Erase),
            ],
        );
    }

    #[test_case]
    fn shell_enter_resets_the_line_and_prompts_once_per_enter() {
        let mut shell = Shell::new();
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
                Some(Output::Echo(b'A')),
                Some(Output::NewLine),
                Some(Output::Prompt),
                Some(Output::NewLine),
                Some(Output::Prompt),
            ],
        );
        output.type_char(&mut shell, 'B');
        assert_eq!(shell.line.as_str(), "B");
        assert_eq!(&output.row[..5], b"os> B");
    }

    #[test_case]
    fn shell_rejections_do_not_change_the_line_or_output() {
        let mut shell = Shell::new();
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
}
