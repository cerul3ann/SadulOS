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

#[cfg(test)]
mod tests {
    use super::Line;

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
