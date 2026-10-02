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
