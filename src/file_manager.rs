//! Bounded, owned catalogue metadata for the desktop's file list.
use crate::ramfs::{Name, RamFs};
use crate::shell::Shell;
pub(crate) mod view;

const FILE_LIMIT: usize = 16;

#[derive(Clone, Copy)]
pub(crate) struct Entry {
    name: Name,
    bytes: u16,
}

impl Entry {
    pub(crate) fn name(&self) -> &str { self.name.as_str() }
    pub(crate) fn bytes(&self) -> usize { usize::from(self.bytes) }
}

/// Events borrow the Shell only during submission, never across input events.
pub(crate) enum SelectionKey<'a> {
    Up, Down, Home, End,
    New, Copy, Rename, Delete,
    Insert(u8, &'a mut Shell), Backspace, Cancel, Submit(&'a mut Shell),
}

const NAME_LIMIT: usize = 24;

#[derive(Clone, Copy)]
enum NameOperation { New, Copy(Name), Rename(Name) }

struct NameDialog {
    operation: NameOperation,
    bytes: [u8; NAME_LIMIT],
    len: usize,
    overflow: bool,
    error: Option<&'static str>,
}

impl NameDialog {
    fn new(operation: NameOperation) -> Self {
        Self { operation, bytes: [0; NAME_LIMIT], len: 0, overflow: false, error: None }
    }

    fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).expect("printable ASCII input")
    }

    fn insert(&mut self, byte: u8) -> bool {
        if !(b' '..=b'~').contains(&byte) { return false; }
        if self.overflow || self.len == NAME_LIMIT {
            // Reject additional input visibly, and block confirmation until
            // an explicit Backspace acknowledges the rejected overflow.
            self.overflow = true;
            self.error = Some("Name too long");
        } else {
            self.bytes[self.len] = byte;
            self.len += 1;
            self.error = None;
        }
        true
    }

    fn backspace(&mut self) -> bool {
        if self.overflow {
            self.overflow = false; // Discard the rejected input, retain the accepted prefix.
        } else if self.len != 0 {
            self.len -= 1;
            self.bytes[self.len] = 0;
        } else if self.error.is_none() {
            return false;
        }
        self.error = None;
        true
    }

    fn submit(&mut self, shell: &mut Shell) -> Option<Name> {
        if self.overflow {
            self.error = Some("Name too long");
            return None;
        }
        match Name::parse(self.text()).and_then(|name| {
            match self.operation {
                NameOperation::New => shell.create_file(name)?,
                NameOperation::Copy(source) => shell.copy_file(source, name)?,
                NameOperation::Rename(source) => shell.rename_file(source, name)?,
            }
            Ok(name)
        }) {
            Ok(name) => Some(name),
            Err(error) => {
                self.error = Some(error.message());
                None
            }
        }
    }
}

struct DeleteDialog {
    name: Name,
    old_index: usize,
    error: Option<&'static str>,
}

enum Dialog {
    Name(NameDialog),
    Delete(DeleteDialog),
}

pub(crate) struct FileList {
    entries: [Option<Entry>; FILE_LIMIT],
    len: usize,
    total_bytes: usize,
    selected: Option<usize>,
    dialog: Option<Dialog>,
}

impl FileList {
    /// Read the actual RAMFS in dir order. The only copied data is metadata;
    /// no borrow of the catalogue or file contents escapes this operation.
    pub(crate) fn from_ramfs(files: &RamFs) -> Self {
        let mut list = Self {
            entries: [None; FILE_LIMIT],
            len: 0,
            total_bytes: 0,
            selected: None,
            dialog: None,
        };
        // RamFs::entries yields at most 16 validated names with lengths <= 512.
        for (name, bytes) in files.entries() {
            list.entries[list.len] = Some(Entry {
                name: Name::parse(name).expect("stored RAMFS name is validated"),
                bytes: bytes as u16,
            });
            list.len += 1;
            list.total_bytes += bytes;
        }
        if list.len != 0 { list.selected = Some(0); }
        list
    }

    pub(crate) fn len(&self) -> usize { self.len }
    pub(crate) fn total_bytes(&self) -> usize { self.total_bytes }
    pub(crate) fn selected(&self) -> Option<usize> { self.selected }

    /// Copy the validated name before replacing the active list with Editor.
    pub(crate) fn selected_name(&self) -> Option<Name> {
        self.get(self.selected?).map(|entry| entry.name)
    }

    /// A refreshed catalogue may have changed order. Keep the actual file,
    /// not its old index; a missing name falls back to the first row or None.
    pub(crate) fn select_name(&mut self, name: Name) {
        let found = self.iter().position(|entry| entry.name == name);
        self.selected = found.or(if self.len == 0 { None } else { Some(0) });
    }

    /// Consume a dialog Cancel/Submit even on failure. Outside the dialog
    /// return false for those events so the router may close/open the list.
    /// This preserves the existing desktop's synchronous input/redraw path.
    pub(crate) fn navigate(&mut self, key: SelectionKey<'_>) -> bool {
        if let Some(dialog) = &mut self.dialog {
            return match (dialog, key) {
                (_, SelectionKey::Cancel) |
                (Dialog::Delete(_), SelectionKey::Insert(b'n' | b'N', _)) => {
                    self.dialog = None;
                    true
                }
                (Dialog::Name(dialog), SelectionKey::Submit(shell)) => {
                    if let Some(name) = dialog.submit(shell) {
                        let mut refreshed = shell.file_list();
                        refreshed.select_name(name);
                        *self = refreshed;
                    }
                    true
                }
                (Dialog::Name(dialog), SelectionKey::Insert(byte, _)) => dialog.insert(byte),
                (Dialog::Name(dialog), SelectionKey::Backspace) => dialog.backspace(),
                (Dialog::Delete(dialog), SelectionKey::Insert(b'y' | b'Y', shell)) => {
                    // Delete only the captured name, never whichever file
                    // happens to occupy its old row. No second operation
                    // can run for the same key event after the modal closes.
                    match shell.delete_file(dialog.name) {
                        Ok(()) => {
                            let mut refreshed = shell.file_list();
                            refreshed.selected = if refreshed.len == 0 { None }
                                else { Some(dialog.old_index.min(refreshed.len - 1)) };
                            *self = refreshed;
                        }
                        Err(error) => dialog.error = Some(error.message()),
                    }
                    true
                }
                (Dialog::Delete(_), SelectionKey::Submit(_)) => true,
                _ => false,
            };
        }
        if matches!(key, SelectionKey::Delete) {
            if let (Some(name), Some(old_index)) = (self.selected_name(), self.selected) {
                self.dialog = Some(Dialog::Delete(DeleteDialog { name, old_index, error: None }));
                return true;
            }
            return false;
        }
        // Capture the actual selected name once. The modal ignores all
        // navigation and competing operation keys until submit or cancel.
        let operation = match key {
            SelectionKey::New => Some(NameOperation::New),
            SelectionKey::Copy => self.selected_name().map(NameOperation::Copy),
            SelectionKey::Rename => self.selected_name().map(NameOperation::Rename),
            _ => None,
        };
        if let Some(operation) = operation {
            self.dialog = Some(Dialog::Name(NameDialog::new(operation)));
            return true;
        }

        // Move only within the occupied prefix, without wrapping.
        let Some(old) = self.selected else { return false; };
        let next = match key {
            SelectionKey::Up => old.saturating_sub(1),
            SelectionKey::Down => (old + 1).min(self.len - 1),
            SelectionKey::Home => 0,
            SelectionKey::End => self.len - 1,
            _ => return false,
        };
        self.selected = Some(next);
        next != old
    }

    pub(crate) fn get(&self, index: usize) -> Option<&Entry> {
        self.entries.get(index).and_then(Option::as_ref)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries[..self.len].iter().flatten()
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;
    use crate::ramfs::Error;

    #[test_case]
    fn file_manager_regression_owned_snapshots_across_full_catalogue_reuse() {
        let mut files=RamFs::new();
        let empty=FileList::from_ramfs(&files);
        assert!(empty.iter().next().is_none());
        assert_eq!((empty.len(),empty.total_bytes(),empty.selected()),(0,0,None));
        let canonical="MixedCaseAbcdefghijk1234";
        assert_eq!(canonical.len(),24);
        files.touch(canonical).unwrap();
        let payload=alloc::string::String::from_utf8(alloc::vec![b'a';512]).unwrap();
        files.write(canonical,&payload).unwrap();
        for i in 1..16 {
            let name=alloc::format!("f{:02}",i);
            files.touch(&name).unwrap();
            files.write(&name,"b").unwrap();
        }
        let mut old=FileList::from_ramfs(&files);
        old.select_name(Name::parse("f08").unwrap());
        assert_eq!((old.len(),old.total_bytes(),old.selected()),(16,527,Some(8)));
        assert_eq!(old.get(0).map(|e|(e.name(),e.bytes())),Some((canonical,512)));
        assert_eq!(files.touch("extra"),Err(Error::Full));
        assert_eq!(files.copy(canonical,"extra"),Err(Error::Full));
        assert_eq!(files.rename(canonical,"F08"),Err(Error::AlreadyExists));
        assert_eq!(files.read(canonical).unwrap(),payload);
        assert_eq!(files.read("f08"),Ok("b"));
        files.delete("f08").unwrap();
        files.copy(canonical,"extra").unwrap();
        files.rename(canonical,"renamed").unwrap();
        files.write("renamed","short").unwrap();
        let mut fresh=FileList::from_ramfs(&files);
        assert_eq!((fresh.len(),fresh.total_bytes(),fresh.selected()),(16,531,Some(0)));
        assert_eq!(fresh.get(0).map(|e|(e.name(),e.bytes())),Some(("renamed",5)));
        assert_eq!(fresh.get(8).map(|e|(e.name(),e.bytes())),Some(("f09",1)));
        assert_eq!(fresh.get(15).map(|e|(e.name(),e.bytes())),Some(("extra",512)));
        fresh.select_name(Name::parse("EXTRA").unwrap());
        assert_eq!(fresh.selected(),Some(15));
        assert_eq!(files.read("extra").unwrap(),payload);
        assert_eq!(files.read("renamed"),Ok("short"));
        // Metadata copies remain exact independent of mutation or dropping
        // the one actual catalogue; neither snapshot owns file contents.
        drop(files);
        assert_eq!((empty.len(),empty.selected()),(0,None));
        assert_eq!((old.len(),old.total_bytes(),old.selected()),(16,527,Some(8)));
        assert_eq!(old.get(0).map(|e|(e.name(),e.bytes())),Some((canonical,512)));
        assert_eq!(old.get(8).map(|e|(e.name(),e.bytes())),Some(("f08",1)));
        assert_eq!(old.get(15).map(|e|(e.name(),e.bytes())),Some(("f15",1)));
        assert_eq!(fresh.selected_name().unwrap().as_str(),"extra");
        assert_eq!(fresh.get(15).unwrap().bytes(),512);
    }
}
