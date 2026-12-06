//! Bounded, owned catalogue metadata for the desktop's file list.
use crate::ramfs::{Name, RamFs};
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

#[derive(Clone, Copy)]
pub(crate) enum SelectionKey { Up, Down, Home, End }

pub(crate) struct FileList {
    entries: [Option<Entry>; FILE_LIMIT],
    len: usize,
    total_bytes: usize,
    selected: Option<usize>,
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

    /// Move within the occupied prefix, without wrapping at either edge.
    pub(crate) fn navigate(&mut self, key: SelectionKey) -> bool {
        let Some(old) = self.selected else { return false; };
        let next = match key {
            SelectionKey::Up => old.saturating_sub(1),
            SelectionKey::Down => (old + 1).min(self.len - 1),
            SelectionKey::Home => 0,
            SelectionKey::End => self.len - 1,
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
