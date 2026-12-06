//! Bounded printable ASCII editor, owned RAMFS session and coordinate view.

mod layout;
pub(crate) mod view;
pub use layout::{Navigation, ROW_WIDTH, TEXT_ROWS};

use crate::ramfs::{Error as FileError, Name, RamFs};

const CAPACITY: usize = 512;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BufferError {
    Full,
    InvalidText,
    InvalidPosition,
}

impl BufferError {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::Full => "Full",
            Self::InvalidText => "Invalid text",
            Self::InvalidPosition => "Invalid position",
        }
    }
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

    /// Zero-based row/column for the current byte position, including EOF.
    pub fn cursor_cell(&self) -> (usize, usize) {
        layout::cell(self.cursor)
    }

    /// The number of visual rows, including the row containing EOF.
    pub fn row_count(&self) -> usize {
        layout::row_count(self.len)
    }

    /// Exact occupied bytes on a row. The EOF-only row is an empty slice;
    /// no padding or newline is introduced into the file.
    pub fn row_bytes(&self, row: usize) -> Option<&[u8]> {
        layout::row_bytes(self.bytes(), row)
    }

    /// Move only the cursor; return false for a boundary no-op. A vertical
    /// step from a clamped position uses its actual column next time.
    pub fn move_cursor(&mut self, direction: Navigation) -> bool {
        let next = layout::moved(self.cursor, self.len, direction);
        let changed = next != self.cursor;
        self.cursor = next;
        changed
    }

    /// Dirty is content equality, not a sticky edit flag or cursor change.
    pub fn is_dirty(&self) -> bool {
        self.original() != self.bytes()
    }

    // Called only after RAMFS has committed the complete draft.
    fn mark_saved(&mut self) {
        self.original = self.draft;
        self.original_len = self.len;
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

/// A decoded editor event, independent of the PS/2 decoder's key layout.
#[derive(Clone, Copy)]
pub(crate) enum EditorKey {
    Insert(u8),
    Move(Navigation),
    Backspace,
    Delete,
    Save,
    Escape,
}

/// One document owns its name and both texts across input events. Opening
/// an absent valid name is not a filesystem operation until save succeeds.
pub(crate) struct EditorSession {
    name: Name,
    buffer: EditorBuffer,
    is_new: bool,
}

impl EditorSession {
    pub(crate) fn open(files: &RamFs, name: &str) -> Result<Self, FileError> {
        let requested = Name::parse(name)?;
        let (name, text, is_new) = match files.editor_source(&requested) {
            Ok((stored, text)) => (stored, text, false),
            Err(FileError::NotFound) => (requested, &b""[..], true),
            Err(error) => return Err(error),
        };
        Self::load(name, text, is_new)
    }

    /// The file list opens only an already existing file; a stale selection
    /// cannot produce a NEW session.
    pub(crate) fn open_existing(files: &RamFs, requested: Name) -> Result<Self, FileError> {
        let (name, text) = files.editor_source(&requested)?;
        Self::load(name, text, false)
    }

    fn load(name: Name, text: &[u8], is_new: bool) -> Result<Self, FileError> {
        let buffer = EditorBuffer::load(text).map_err(|error| match error {
            BufferError::Full => FileError::TooLarge,
            _ => FileError::InvalidText,
        })?;
        Ok(Self { name, buffer, is_new })
    }

    pub(crate) fn name(&self) -> &str {
        self.name.as_str()
    }

    pub(crate) fn owned_name(&self) -> Name { self.name }

    pub(crate) fn is_new(&self) -> bool {
        self.is_new
    }

    pub(crate) fn buffer(&self) -> &EditorBuffer {
        &self.buffer
    }

    pub(crate) fn buffer_mut(&mut self) -> &mut EditorBuffer {
        &mut self.buffer
    }

    pub(crate) fn save(&mut self, files: &mut RamFs) -> Result<(), FileError> {
        files.save_editor(&self.name, self.buffer.bytes(), self.is_new)?;
        self.buffer.mark_saved();
        self.is_new = false;
        Ok(())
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


#[cfg(test)]
mod navigation_tests {
    use super::{EditorBuffer, Navigation, ROW_WIDTH, TEXT_ROWS};

    #[test_case]
    fn editor_layout_maps_every_cursor_and_reads_exact_rows_including_eof() {
        let mut original = [0; 512];
        for (i, byte) in original.iter_mut().enumerate() {
            *byte = b' ' + (i % 95) as u8;
        }
        let mut buffer = EditorBuffer::load(&original).unwrap();
        assert_eq!((ROW_WIDTH, TEXT_ROWS), (64, 9));
        for (position, cell) in [(0, (0, 0)), (63, (0, 63)), (64, (1, 0)),
            (127, (1, 63)), (511, (7, 63)), (512, (8, 0))] {
            buffer.set_cursor(position).unwrap();
            assert_eq!(buffer.cursor_cell(), cell);
        }
        for position in 0..=512 {
            buffer.set_cursor(position).unwrap();
            let (row, col) = buffer.cursor_cell();
            assert!(row < TEXT_ROWS && col < ROW_WIDTH);
            assert_eq!(row * ROW_WIDTH + col, position);
        }
        for len in [0, 1, 63, 64, 65, 127, 130, 511, 512] {
            let buffer = EditorBuffer::load(&original[..len]).unwrap();
            assert_eq!(buffer.row_count(), len / 64 + 1);
            let mut reconstructed = alloc::vec::Vec::new();
            for row in 0..buffer.row_count() {
                let start = row * 64;
                let end = (start + 64).min(len);
                let bytes = buffer.row_bytes(row).unwrap();
                assert_eq!(bytes, &original[start..end]);
                reconstructed.extend_from_slice(bytes);
            }
            assert_eq!(reconstructed, original[..len]);
            assert_eq!(buffer.row_bytes(buffer.row_count()), None);
            assert_eq!(buffer.row_bytes(usize::MAX), None);
            assert_eq!(buffer.original(), &original[..len]);
            assert!(!buffer.is_dirty());
        }
        assert_eq!(buffer.row_count(), 9);
        assert_eq!(buffer.row_bytes(8), Some(&b""[..]));
        assert_eq!(buffer.bytes(), &original);
    }

    #[test_case]
    fn editor_horizontal_home_end_respect_row_boundaries_and_eof() {
        use Navigation::*;
        let mut buffer = EditorBuffer::load(&[b'x'; 512]).unwrap();
        assert!(!buffer.move_cursor(Left));
        assert!(!buffer.move_cursor(Home));
        assert!(buffer.move_cursor(End));
        assert_eq!(buffer.cursor(), 63);
        assert!(!buffer.move_cursor(End));
        assert!(buffer.move_cursor(Right));
        assert_eq!(buffer.cursor_cell(), (1, 0));
        assert!(buffer.move_cursor(Left));
        assert_eq!(buffer.cursor_cell(), (0, 63));
        assert!(buffer.move_cursor(Right));
        assert!(buffer.move_cursor(End));
        assert_eq!(buffer.cursor(), 127);
        assert!(buffer.move_cursor(Home));
        assert_eq!(buffer.cursor(), 64);
        buffer.set_cursor(511).unwrap();
        assert!(!buffer.move_cursor(End));
        assert!(buffer.move_cursor(Right));
        assert_eq!(buffer.cursor_cell(), (8, 0));
        assert!(!buffer.move_cursor(Right));
        assert!(!buffer.move_cursor(Home));
        assert!(!buffer.move_cursor(End));
        assert!(!buffer.move_cursor(Down));
        assert!(buffer.move_cursor(Left));
        assert_eq!(buffer.cursor(), 511);

        for len in [0, 1, 63, 64, 65, 511] {
            let mut buffer = EditorBuffer::load(&[b'x'; 512][..len]).unwrap();
            buffer.set_cursor(len).unwrap();
            let start = len / 64 * 64;
            assert!(!buffer.move_cursor(Right));
            assert!(!buffer.move_cursor(End)); // EOF belongs to this row
            buffer.move_cursor(Home);
            assert_eq!(buffer.cursor(), start);
            assert!(!buffer.move_cursor(Home));
            buffer.move_cursor(End);
            assert_eq!(buffer.cursor(), len);
            assert!(!buffer.is_dirty());
        }
    }

    #[test_case]
    fn editor_vertical_navigation_clamps_short_row_and_uses_actual_column() {
        use Navigation::*;
        let mut buffer = EditorBuffer::load(&[b'a'; 130]).unwrap();
        buffer.set_cursor(63).unwrap();
        assert!(!buffer.move_cursor(Up));
        assert!(buffer.move_cursor(Down));
        assert_eq!(buffer.cursor_cell(), (1, 63));
        assert!(buffer.move_cursor(Down));
        assert_eq!(buffer.cursor(), 130);
        assert_eq!(buffer.cursor_cell(), (2, 2));
        assert!(!buffer.move_cursor(Down));
        assert!(buffer.move_cursor(Up));
        assert_eq!(buffer.cursor(), 66); // clamped col2, not old col63
        assert!(buffer.move_cursor(Up));
        assert_eq!(buffer.cursor(), 2);
        assert!(!buffer.move_cursor(Up));
        buffer.set_cursor(130).unwrap();
        assert!(buffer.move_cursor(Home));
        assert_eq!(buffer.cursor(), 128);
        assert!(buffer.move_cursor(End));
        assert_eq!(buffer.cursor(), 130);

        let mut exact = EditorBuffer::load(&[b'a'; 64]).unwrap();
        exact.set_cursor(63).unwrap();
        assert!(exact.move_cursor(Down));
        assert_eq!(exact.cursor_cell(), (1, 0));
        assert!(!exact.move_cursor(Down));
        assert!(exact.move_cursor(Up));
        assert_eq!(exact.cursor(), 0);

        let mut full = EditorBuffer::load(&[b'a'; 512]).unwrap();
        full.set_cursor(512).unwrap();
        assert!(full.move_cursor(Up));
        assert_eq!(full.cursor(), 448);
        assert!(full.move_cursor(Down));
        assert_eq!(full.cursor(), 512);
        assert!(!full.move_cursor(Down));
        let mut empty = EditorBuffer::load(b"").unwrap();
        for action in [Left, Right, Up, Down, Home, End] {
            assert!(!empty.move_cursor(action));
            assert_eq!(empty.cursor(), 0);
        }
    }

    #[test_case]
    fn editor_navigation_preserves_original_draft_length_and_both_dirty_states() {
        use Navigation::*;
        let mut original = [b' '; 65];
        original[0] = b'a';
        original[63] = b'~';
        original[64] = b'z';
        let mut buffer = EditorBuffer::load(&original).unwrap();
        assert_eq!(core::mem::size_of::<EditorBuffer>(), 1048);
        let actions = [Right, Down, Up, End, Left, Home, Down, End, Right, Up];
        for _ in 0..20 {
            for action in actions {
                buffer.move_cursor(action);
                assert!(buffer.cursor() <= buffer.len());
                assert_eq!(buffer.original(), &original);
                assert_eq!(buffer.bytes(), &original);
                assert_eq!(buffer.len(), 65);
                assert!(!buffer.is_dirty());
            }
        }
        buffer.set_cursor(63).unwrap();
        buffer.insert(b'!').unwrap();
        let mut edited = [0; 66];
        edited.copy_from_slice(buffer.bytes());
        for _ in 0..20 {
            for action in actions {
                buffer.move_cursor(action);
                assert!(buffer.cursor() <= buffer.len());
                assert_eq!(buffer.original(), &original);
                assert_eq!(buffer.bytes(), &edited);
                assert_eq!(buffer.len(), 66);
                assert!(buffer.is_dirty());
            }
        }
        let mut reconstructed = alloc::vec::Vec::new();
        for row in 0..buffer.row_count() {
            reconstructed.extend_from_slice(buffer.row_bytes(row).unwrap());
        }
        assert_eq!(reconstructed, edited);
        assert!(reconstructed.iter().all(|byte| (b' '..=b'~').contains(byte)));
        buffer.set_cursor(63).unwrap();
        assert!(buffer.delete());
        assert_eq!(buffer.bytes(), &original);
        assert!(!buffer.is_dirty());
    }
}
