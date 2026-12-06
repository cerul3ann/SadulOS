//! The file list is drawn only by the desktop through its shared VGA frame.
use super::FileList;
use crate::desktop::field;
use crate::vga_buffer::{ColorCode, Frame};

pub(crate) fn draw_file_manager(f: &mut Frame<'_>, list: &FileList, error: Option<&'static str>, face: ColorCode, cyan: ColorCode, shadow: ColorCode) {
    // All sixteen entries fit without scrolling. Rows 20 and 21 remain
    // reserved for the later file-operation dialogs.
    f.window(9, 1, 62, 22, face, shadow);
    f.text(33, 1, " File Manager ", face);
    f.text(14, 2, "Name", face);
    f.text(63, 2, "Bytes", face);
    for (index, entry) in list.iter().enumerate() {
        let y = 3 + index;
        let color = if list.selected() == Some(index) {
            f.fill(11, y, 58, 1, b' ', cyan);
            f.cell(11, y, b'>', cyan);
            cyan
        } else { face };
        f.text(14, y, entry.name(), color);
        field(f, 64, y, color, format_args!("{:>4}", entry.bytes()));
    }
    if list.len() == 0 { f.text(14, 3, "No files", face); }
    field(f, 13, 19, face, format_args!("Files {}/16", list.len()));
    field(f, 51, 19, face, format_args!("Bytes {}/8192", list.total_bytes()));
    if let Some(message) = error { f.text(14, 20, message, face); }
    // Advertise only implemented actions; future cards add the operation keys.
    f.text(1, 24, "Up/Down  Select    Home/End  First/Last    Enter  Open    Esc  Menu", cyan);
}
