//! Bounded printable ASCII editor core. No screen, session, or RAMFS ownership.

const CAPACITY: usize = 512;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BufferError {
    Full,
    InvalidText,
    InvalidPosition,
}

/// An owned saved text and independent draft, each with a fixed capacity.
/// The cursor is a byte offset in 0..=len; only the used slices are text.
pub struct EditorBuffer {
    original: [u8; CAPACITY],
    draft: [u8; CAPACITY],
    original_len: usize,
    len: usize,
    cursor: usize,
}

impl EditorBuffer {
    /// Load a complete printable ASCII text. Validate before copying.
    /// The initial cursor is at the start of the draft.
    pub fn load(text: &[u8]) -> Result<Self, BufferError> {
        if text.len() > CAPACITY {
            return Err(BufferError::Full);
        }
        if !text.iter().all(|byte| (b' '..=b'~').contains(byte)) {
            return Err(BufferError::InvalidText);
        }
        let mut original = [0; CAPACITY];
        original[..text.len()].copy_from_slice(text);
        Ok(Self {
            original,
            draft: original,
            original_len: text.len(),
            len: text.len(),
            cursor: 0,
        })
    }

    pub fn original(&self) -> &[u8] {
        &self.original[..self.original_len]
    }

    pub fn bytes(&self) -> &[u8] {
        &self.draft[..self.len]
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Reject a position past the logical end without changing anything.
    pub fn set_cursor(&mut self, position: usize) -> Result<(), BufferError> {
        if position > self.len {
            return Err(BufferError::InvalidPosition);
        }
        self.cursor = position;
        Ok(())
    }

    /// Dirty is content equality, not a sticky edit flag or cursor change.
    pub fn is_dirty(&self) -> bool {
        self.original() != self.bytes()
    }

    pub fn insert(&mut self, byte: u8) -> Result<(), BufferError> {
        if !(b' '..=b'~').contains(&byte) {
            return Err(BufferError::InvalidText);
        }
        if self.len == CAPACITY {
            return Err(BufferError::Full);
        }
        // len < capacity and cursor <= len: the overlapping right shift
        // ends at len + 1, inside the fixed draft.
        self.draft.copy_within(self.cursor..self.len, self.cursor + 1);
        self.draft[self.cursor] = byte;
        self.len += 1;
        self.cursor += 1;
        Ok(())
    }

    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.delete()
    }

    pub fn delete(&mut self) -> bool {
        if self.cursor == self.len {
            return false;
        }
        // cursor < len: move the used suffix left by exactly one byte.
        self.draft.copy_within(self.cursor + 1..self.len, self.cursor);
        self.len -= 1;
        self.draft[self.len] = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{BufferError, EditorBuffer};

    #[test_case]
    fn editor_loads_empty_single_511_and_512_exact_and_refuses_513() {
        let single = [b'~'];
        let mut long = [b'x'; 512];
        long[0] = b' ';
        long[255] = b'~';
        long[511] = b' ';
        for text in [&b""[..], &single[..], &long[..511], &long[..]] {
            let buffer = EditorBuffer::load(text).unwrap();
            assert_eq!(buffer.len(), text.len());
            assert_eq!(buffer.is_empty(), text.is_empty());
            assert_eq!(buffer.bytes(), text);
            assert_eq!(buffer.original(), text);
            assert_eq!(buffer.cursor(), 0);
            assert!(!buffer.is_dirty());
        }
        assert!(matches!(EditorBuffer::load(&[b'a'; 513]), Err(BufferError::Full)));
    }

    #[test_case]
    fn editor_rejects_every_nonprintable_byte_and_invalid_position_without_mutation() {
        let mut buffer = EditorBuffer::load(b"abc").unwrap();
        buffer.set_cursor(1).unwrap();
        buffer.insert(b' ').unwrap();
        assert_eq!(buffer.bytes(), b"a bc");
        let before = buffer.cursor();
        for byte in 0u8..=u8::MAX {
            if !(b' '..=b'~').contains(&byte) {
                assert!(matches!(EditorBuffer::load(&[b'a', byte, b'b']), Err(BufferError::InvalidText)));
                assert_eq!(buffer.insert(byte), Err(BufferError::InvalidText));
                assert_eq!(buffer.bytes(), b"a bc");
                assert_eq!(buffer.original(), b"abc");
                assert_eq!(buffer.len(), 4);
                assert_eq!(buffer.cursor(), before);
                assert!(buffer.is_dirty());
            }
        }
        for index in [buffer.len() + 1, usize::MAX] {
            assert_eq!(buffer.set_cursor(index), Err(BufferError::InvalidPosition));
            assert_eq!(buffer.cursor(), before);
            assert_eq!(buffer.bytes(), b"a bc");
            assert_eq!(buffer.original(), b"abc");
            assert!(buffer.is_dirty());
        }
    }

    #[test_case]
    fn editor_inserts_start_middle_end_and_reverse_edit_restores_exact_spaces() {
        let mut buffer = EditorBuffer::load(b" ac ").unwrap();
        buffer.set_cursor(2).unwrap();
        buffer.insert(b'B').unwrap();
        assert_eq!(buffer.bytes(), b" aBc ");
        assert_eq!(buffer.cursor(), 3);
        buffer.set_cursor(0).unwrap();
        buffer.insert(b'[').unwrap();
        assert_eq!(buffer.bytes(), b"[ aBc ");
        assert_eq!(buffer.cursor(), 1);
        buffer.set_cursor(buffer.len()).unwrap();
        buffer.insert(b']').unwrap();
        assert_eq!(buffer.bytes(), b"[ aBc ]");
        assert_eq!(buffer.cursor(), buffer.len());
        assert_eq!(buffer.original(), b" ac ");
        assert!(buffer.is_dirty());

        assert!(buffer.backspace());
        assert_eq!(buffer.bytes(), b"[ aBc ");
        assert_eq!(buffer.cursor(), buffer.len());
        buffer.set_cursor(0).unwrap();
        assert!(buffer.delete());
        assert_eq!(buffer.cursor(), 0);
        assert_eq!(buffer.bytes(), b" aBc ");
        buffer.set_cursor(3).unwrap();
        assert!(buffer.backspace());
        assert_eq!(buffer.bytes(), b" ac ");
        assert_eq!(buffer.cursor(), 2);
        assert_eq!(buffer.bytes(), buffer.original());
        assert!(!buffer.is_dirty());
    }

    #[test_case]
    fn editor_full_rejection_preserves_state_and_deletion_reuses_one_slot() {
        let initial = [b'x'; 511];
        let mut buffer = EditorBuffer::load(&initial).unwrap();
        buffer.set_cursor(255).unwrap();
        buffer.insert(b'y').unwrap();
        let mut expected = [b'x'; 512];
        expected[255] = b'y';
        assert_eq!(buffer.bytes(), &expected);
        assert_eq!(buffer.original(), &initial);
        assert_eq!(buffer.cursor(), 256);
        for position in [0, 256, 512] {
            buffer.set_cursor(position).unwrap();
            assert_eq!(buffer.insert(b'z'), Err(BufferError::Full));
            assert_eq!(buffer.len(), 512);
            assert_eq!(buffer.bytes(), &expected);
            assert_eq!(buffer.original(), &initial);
            assert_eq!(buffer.cursor(), position);
            assert!(buffer.is_dirty());
        }

        buffer.set_cursor(255).unwrap();
        assert!(buffer.delete());
        assert_eq!(buffer.bytes(), &initial);
        assert_eq!(buffer.len(), 511);
        assert_eq!(buffer.cursor(), 255);
        assert!(!buffer.is_dirty());
        buffer.insert(b'~').unwrap();
        expected[255] = b'~';
        assert_eq!(buffer.bytes(), &expected);
        assert_eq!(buffer.len(), 512);
        assert_eq!(buffer.cursor(), 256);
        assert!(buffer.is_dirty());

        let mut full = EditorBuffer::load(&expected).unwrap();
        full.set_cursor(256).unwrap();
        assert!(full.backspace());
        assert_eq!(full.len(), 511);
        assert_eq!(full.cursor(), 255);
        full.insert(b'~').unwrap();
        assert_eq!(full.bytes(), &expected);
        assert_eq!(full.original(), &expected);
        assert!(!full.is_dirty());
    }

    #[test_case]
    fn editor_owns_two_bounded_buffers_and_empty_and_edge_removals_are_noops() {
        // Exactly two byte arrays plus three machine-word positions/lengths.
        assert_eq!(core::mem::size_of::<EditorBuffer>(), 2 * 512 + 3 * core::mem::size_of::<usize>());
        let mut source = [b'a', b'b', b'c'];
        let mut buffer = EditorBuffer::load(&source).unwrap();
        source[1] = b'x';
        assert_eq!(source, *b"axc");
        assert_eq!(buffer.original(), b"abc");
        assert_eq!(buffer.bytes(), b"abc");
        assert_ne!(buffer.original().as_ptr(), buffer.bytes().as_ptr());
        assert!(!buffer.backspace());
        assert_eq!(buffer.cursor(), 0);
        buffer.set_cursor(buffer.len()).unwrap();
        assert!(!buffer.delete());
        assert_eq!(buffer.cursor(), 3);
        assert!(!buffer.is_dirty());
        buffer.set_cursor(1).unwrap();
        assert!(buffer.delete());
        assert_eq!(buffer.bytes(), b"ac");
        assert_eq!(buffer.original(), b"abc");
        assert!(buffer.is_dirty());
        buffer.insert(b'b').unwrap();
        assert_eq!(buffer.bytes(), b"abc");
        assert!(!buffer.is_dirty());

        let mut empty = EditorBuffer::load(b"").unwrap();
        assert!(!empty.backspace() && !empty.delete());
        assert_eq!(empty.cursor(), 0);
        assert!(!empty.is_dirty());
        empty.insert(b' ').unwrap();
        assert_eq!(empty.bytes(), b" ");
        assert!(empty.is_dirty());
        assert!(empty.backspace());
        assert_eq!(empty.bytes(), b"");
        assert_eq!(empty.original(), b"");
        assert_eq!(empty.cursor(), 0);
        assert!(!empty.is_dirty());
    }
}
