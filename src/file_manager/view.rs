//! The file list is drawn only by the desktop through its shared VGA frame.
use super::{Dialog, FileList, NameOperation};
use crate::desktop::field;
use crate::vga_buffer::{ColorCode, Frame};

pub(crate) fn draw_file_manager(f: &mut Frame<'_>, list: &FileList, error: Option<&'static str>, face: ColorCode, cyan: ColorCode, shadow: ColorCode) {
    // All sixteen entries fit without scrolling. Rows 20 and 21 hold
    // the active bounded name field and its validation/operation status.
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
    if list.len() == 0 { f.text(14, 3, "No files. F2 New", face); }
    field(f, 13, 19, face, format_args!("Files {}/16", list.len()));
    field(f, 51, 19, face, format_args!("Bytes {}/8192", list.total_bytes()));
    if let Some(Dialog::Name(dialog)) = &list.dialog {
        let (start, footer) = match &dialog.operation {
            NameOperation::New => {
                f.text(13, 20, "New name:", face);
                (24, "Enter  Create    Backspace  Erase    Esc  Cancel")
            }
            NameOperation::Copy(source) => {
                // Both names can occupy all 24 bytes, with one additional
                // cursor cell in the editable destination, inside the frame.
                f.text(11, 20, "Copy", face);
                f.text(18, 20, source.as_str(), face);
                f.text(42, 20, "->", face);
                (44, "Enter  Copy    Backspace  Erase    Esc  Cancel")
            }
            NameOperation::Rename(source) => {
                f.text(11, 20, "Rename", face);
                f.text(18, 20, source.as_str(), face);
                f.text(42, 20, "->", face);
                (44, "Enter  Rename    Backspace  Erase    Esc  Cancel")
            }
        };
        f.fill(start, 20, 25, 1, b' ', cyan);
        f.text(start, 20, dialog.text(), cyan);
        f.cell(start + dialog.len, 20, b'_', face);
        if let Some(message) = dialog.error { f.text(14, 21, message, face); }
        f.text(1, 24, footer, cyan);
    } else if let Some(Dialog::Delete(dialog)) = &list.dialog {
        f.text(13, 20, dialog.name.as_str(), face);
        f.text(39, 20, "Delete? Y/N", face);
        if let Some(message) = dialog.error { f.text(14, 21, message, face); }
        f.text(1, 24, "Y Delete    N/Esc Cancel", cyan);
    } else {
        if let Some(message) = error { f.text(14, 20, message, face); }
        // Advertise only implemented actions.
        f.text(1, 24, "Up/Down Home/End  Enter Open  F2 New  F5 Copy  F6 Rename  F8 Delete  Esc Menu", cyan);
    }
}
