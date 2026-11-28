//! Pure fixed-width layout; visual wrapping never changes the stored bytes.

pub const ROW_WIDTH: usize = 64;
pub const TEXT_ROWS: usize = super::CAPACITY / ROW_WIDTH + 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Navigation {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

// Called only for a valid EditorBuffer byte position, including EOF.
pub(super) fn cell(position: usize) -> (usize, usize) {
    (position / ROW_WIDTH, position % ROW_WIDTH)
}

pub(super) fn row_count(len: usize) -> usize {
    // When len is an exact multiple of ROW_WIDTH, EOF has its own row,
    // including the empty (ninth) cursor row for a full 512-byte file.
    len / ROW_WIDTH + 1
}

pub(super) fn row_bytes(text: &[u8], row: usize) -> Option<&[u8]> {
    // Test the row bound before multiplication (including huge indices).
    if row >= row_count(text.len()) {
        return None;
    }
    let start = row * ROW_WIDTH;
    Some(&text[start..(start + ROW_WIDTH).min(text.len())])
}

pub(super) fn moved(position: usize, len: usize, direction: Navigation) -> usize {
    let (row, col) = cell(position);
    let start = row * ROW_WIDTH;
    match direction {
        Navigation::Left => position.saturating_sub(1),
        Navigation::Right => (position + 1).min(len),
        Navigation::Up if row > 0 => (row - 1) * ROW_WIDTH + col,
        Navigation::Down if row + 1 < row_count(len) => ((row + 1) * ROW_WIDTH + col).min(len),
        Navigation::Up | Navigation::Down => position,
        Navigation::Home => start,
        Navigation::End => (start + ROW_WIDTH - 1).min(len),
    }
}
