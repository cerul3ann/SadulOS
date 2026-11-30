//! Coordinate renderer for the owned EditorSession. The desktop supplies
//! its shared header and palette; no filesystem, keyboard, or clock I/O.
use super::{EditorSession, ROW_WIDTH, TEXT_ROWS, CAPACITY};
use crate::vga_buffer::{ColorCode, Frame};

pub(crate) fn draw_editor(
    f: &mut Frame<'_>, session: &EditorSession, error: Option<&'static str>,
    face: ColorCode, cyan: ColorCode, shadow: ColorCode,
) {
    let buffer = session.buffer();
    f.window(5, 4, 70, 17, face, shadow);
    f.text(36, 4, " Editor ", face);
    f.text(8, 6, "File: ", face);
    f.text(14, 6, session.name(), face);

    // Every visible text cell is either an occupied byte or display-only
    // blank. The ninth row includes the legal cursor at position 512.
    f.fill(8, 7, ROW_WIDTH, TEXT_ROWS, b' ', face);
    for row in 0..buffer.row_count() {
        if let Some(bytes) = buffer.row_bytes(row) {
            for (col, &byte) in bytes.iter().enumerate() {
                f.cell(8 + col, 7 + row, byte, face);
            }
        }
    }
    let (row, col) = buffer.cursor_cell();
    let glyph = buffer.bytes().get(buffer.cursor()).copied().unwrap_or(b' ');
    f.cell(8 + col, 7 + row, glyph, cyan);

    let status = error.unwrap_or(if buffer.is_dirty() { "MODIFIED" }
        else if session.is_new() { "NEW" } else { "SAVED" });
    // The status field is bounded separately from the count. Even a future
    // longer diagnostic cannot overwrite the counter or frame border.
    for (col, byte) in status.bytes().take(48).enumerate() {
        f.cell(8 + col, 17, if byte.is_ascii_graphic() || byte == b' ' { byte } else { b'?' }, face);
    }
    crate::desktop::field(f, 62, 17, face, format_args!("{}/{}", buffer.len(), CAPACITY));
    f.text(1, 24, "F2 Save", cyan);
    f.text(28, 24, "Esc Close", cyan);
}
