//! Flat RAM-only storage. Only the occupied prefix of the reserved table is live.
mod name;
pub(crate) use name::Name;
use alloc::vec::Vec;

const FILE_LIMIT: usize = 16;
const CONTENT_LIMIT: usize = 512;
const NAME_LIMIT: usize = 24;

struct File {
    name: Name,
    data: [u8; CONTENT_LIMIT],
    len: u16,
}

impl File {
    fn clear_content(&mut self) {
        self.data.fill(0);
        self.len = 0;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Error {
    InvalidName,
    NotFound,
    AlreadyExists,
    Full,
    TooLarge,
    InvalidText,
}

impl Error {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::InvalidName => "Invalid name",
            Self::NotFound => "Not found",
            Self::AlreadyExists => "Already exists",
            Self::Full => "Directory full",
            Self::TooLarge => "File too large",
            Self::InvalidText => "Invalid text",
        }
    }
}

pub(crate) struct RamFs {
    files: Vec<File>,
}

impl RamFs {
    // Constructed once by Shell after the kernel heap has been initialized.
    pub(crate) fn new() -> Self {
        Self { files: Vec::with_capacity(FILE_LIMIT) }
    }

    pub(crate) fn touch(&mut self, text: &str) -> Result<(), Error> {
        self.push_empty(text).map(|_| ())
    }

    pub(crate) fn write(&mut self, name: &str, text: &str) -> Result<(), Error> {
        let index = self.find(&Name::parse(name)?)?;
        let bytes = text.as_bytes();
        if bytes.len() > CONTENT_LIMIT { return Err(Error::TooLarge); }
        if !bytes.iter().all(|b| (b' '..=b'~').contains(b)) { return Err(Error::InvalidText); }
        let file = &mut self.files[index];
        file.data[..bytes.len()].copy_from_slice(bytes);
        file.len = bytes.len() as u16;
        Ok(())
    }

    pub(crate) fn read(&self, name: &str) -> Result<&str, Error> {
        let index = self.find(&Name::parse(name)?)?;
        let file = &self.files[index];
        // Occupied content is written only after checking for printable ASCII.
        Ok(core::str::from_utf8(&file.data[..usize::from(file.len)]).expect("validated ASCII text"))
    }

    /// Borrow the occupied text only during opening and copy the actual stored
    /// spelling. EditorSession owns the result and keeps no catalogue reference.
    pub(crate) fn editor_source(&self, name: &Name) -> Result<(Name, &[u8]), Error> {
        let file = &self.files[self.find(name)?];
        Ok((file.name, &file.data[..usize::from(file.len)]))
    }

    /// Commit the complete printable draft as one operation. Name has already
    /// passed Name::parse; validate all remaining conditions before mutating.
    /// A NEW document must not overwrite an intervening file; an existing
    /// document must not recreate a removed one.
    pub(crate) fn save_editor(&mut self, name: &Name, text: &[u8], is_new: bool) -> Result<(), Error> {
        if text.len() > CONTENT_LIMIT { return Err(Error::TooLarge); }
        if !text.iter().all(|b| (b' '..=b'~').contains(b)) { return Err(Error::InvalidText); }
        if is_new {
            self.vacant(name)?;
            let mut file = File { name: *name, data: [0; CONTENT_LIMIT], len: text.len() as u16 };
            file.data[..text.len()].copy_from_slice(text);
            self.files.push(file);
        } else {
            let index = self.find(name)?;
            let file = &mut self.files[index];
            file.data[..text.len()].copy_from_slice(text);
            file.len = text.len() as u16;
        }
        Ok(())
    }

    pub(crate) fn rename(&mut self, old: &str, new: &str) -> Result<(), Error> {
        let old = Name::parse(old)?;
        let new = Name::parse(new)?;
        let from = self.find(&old)?;
        if self.find(&new).is_ok() { return Err(Error::AlreadyExists); }
        self.files[from].name = new;
        Ok(())
    }

    pub(crate) fn copy(&mut self, src: &str, dst: &str) -> Result<(), Error> {
        let src = Name::parse(src)?;
        let dst = Name::parse(dst)?;
        let from = self.find(&src)?;
        let to = self.insert_empty(dst)?; // Checks duplicates and space before pushing.
        let (old, new) = self.files.split_at_mut(to);
        let source = &old[from];
        let dest = &mut new[0];
        let len = usize::from(source.len);
        dest.data[..len].copy_from_slice(&source.data[..len]);
        dest.len = source.len;
        Ok(())
    }

    pub(crate) fn delete(&mut self, name: &str) -> Result<(), Error> {
        let index = self.find(&Name::parse(name)?)?;
        // Keep the remaining files in order; wipe the whole removed buffer,
        // including bytes beyond its current length, before releasing the slot.
        self.files[index..].rotate_left(1);
        let last = self.files.len() - 1;
        self.files[last].clear_content();
        self.files.truncate(last);
        Ok(())
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = (&str, usize)> {
        self.files.iter().map(|f| (f.name.as_str(), usize::from(f.len)))
    }

    fn find(&self, name: &Name) -> Result<usize, Error> {
        self.files.iter().position(|f| f.name == *name).ok_or(Error::NotFound)
    }

    fn vacant(&self, name: &Name) -> Result<usize, Error> {
        if self.find(name).is_ok() { return Err(Error::AlreadyExists); }
        if self.files.len() >= FILE_LIMIT { return Err(Error::Full); }
        Ok(self.files.len())
    }

    fn push_empty(&mut self, text: &str) -> Result<&mut File, Error> {
        let index = self.insert_empty(Name::parse(text)?)?;
        Ok(&mut self.files[index])
    }

    fn insert_empty(&mut self, name: Name) -> Result<usize, Error> {
        let index = self.vacant(&name)?;
        self.files.push(File {
            name,
            data: [0; CONTENT_LIMIT], len: 0,
        });
        Ok(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::size_of;

    #[test_case]
    fn empty_table_has_space_for_sixteen_files() {
        let fs = RamFs::new();
        assert_eq!(fs.files.len(), 0);
        assert_eq!(fs.files.capacity(), FILE_LIMIT);
        assert_eq!(size_of::<File>(), 540);
        assert_eq!(size_of::<RamFs>(), 24);
        assert_eq!(size_of::<File>() * fs.files.capacity(), 8640);
        assert_eq!(FILE_LIMIT * CONTENT_LIMIT, 8192);
    }

    #[test_case]
    fn fixed_table_reuses_its_storage_and_rejects_seventeenth_file() {
        let mut fs = RamFs::new();
        let base = fs.files.as_ptr();
        for cycle in 0..4 {
            for i in 0..FILE_LIMIT {
                let bytes = [b'A' + i as u8];
                let name = core::str::from_utf8(&bytes).unwrap();
                let f = fs.push_empty(name).unwrap();
                assert_eq!((f.name.as_str(), f.len), (name, 0));
                assert_eq!(f.data[0], 0);
                f.data.fill(i as u8 + cycle);
                f.len = CONTENT_LIMIT as u16;
            }
            assert!(matches!(fs.push_empty("Other"), Err(Error::Full)));
            for (i, f) in fs.files.iter().enumerate() {
                assert_eq!(f.name.as_str().as_bytes(), &[b'A' + i as u8]);
                assert_eq!(f.len as usize, CONTENT_LIMIT);
                assert!(f.data.iter().all(|&b| b == i as u8 + cycle));
            }
            fs.files.clear();
            assert_eq!(fs.files.capacity(), FILE_LIMIT);
            assert_eq!(fs.files.as_ptr(), base);
        }
    }

    #[test_case]
    fn lookup_and_errors_preserve_full_table_and_original_spelling() {
        let mut fs = RamFs::new();
        let base = fs.files.as_ptr();
        fs.push_empty("Note.txt").unwrap().data[0] = 123;
        assert_eq!(fs.find(&Name::parse("NOTE.TXT").unwrap()), Ok(0));
        assert_eq!(fs.find(&Name::parse("note.tx").unwrap()), Err(Error::NotFound));
        for n in 0..15 {
            let bytes = [b'a' + n];
            let f = fs.push_empty(core::str::from_utf8(&bytes).unwrap()).unwrap();
            f.data[0] = n;
            f.len = 1;
        }
        assert!(matches!(fs.push_empty("NOTE.TXT"), Err(Error::AlreadyExists)));
        assert!(matches!(fs.push_empty("z"), Err(Error::Full)));
        assert!(matches!(fs.push_empty("bad name"), Err(Error::InvalidName)));
        assert_eq!(fs.files[0].name.as_str(), "Note.txt");
        assert_eq!(fs.files[0].data[0], 123);
        assert!(fs.files[1..].iter().enumerate().all(|(i,f)| f.len == 1 && f.data[0] == i as u8));
        assert_eq!((fs.files.len(), fs.files.capacity(), fs.files.as_ptr()), (16, 16, base));
        assert_eq!([Error::InvalidName, Error::NotFound, Error::AlreadyExists, Error::Full,
                    Error::TooLarge].map(Error::message),
                   ["Invalid name", "Not found", "Already exists", "Directory full", "File too large"]);
    }

    #[test_case]
    fn text_replacement_checks_bounds_before_changing_either_file() {
        let mut fs = RamFs::new();
        fs.touch("A").unwrap();
        fs.touch("B").unwrap();
        fs.write("b", "unchanged").unwrap();
        let base = fs.files.as_ptr();
        let data = [b'X'; CONTENT_LIMIT + 1];
        let full = core::str::from_utf8(&data[..CONTENT_LIMIT]).unwrap();
        fs.write("a", full).unwrap();
        assert_eq!(fs.write("A", core::str::from_utf8(&data).unwrap()), Err(Error::TooLarge));
        for invalid in ["bad\t", "a\n", "a\u{7f}", "é"] {
            assert_eq!(fs.write("a", invalid), Err(Error::InvalidText));
        }
        assert_eq!(fs.read("a"), Ok(full));
        assert_eq!(fs.read("missing"), Err(Error::NotFound));
        assert_eq!(fs.write("missing", "no"), Err(Error::NotFound));
        assert!(fs.entries().eq([("A", 512), ("B", 9)]));
        fs.write("A", " x  y ").unwrap();
        assert_eq!(fs.read("a"), Ok(" x  y "));
        fs.write("a", "").unwrap();
        assert_eq!(fs.read("A"), Ok(""));
        assert_eq!(fs.read("b"), Ok("unchanged"));
        assert!(fs.entries().eq([("A", 0), ("B", 9)]));
        assert_eq!((fs.files.capacity(), fs.files.as_ptr()), (FILE_LIMIT, base));
    }

    #[test_case]
    fn full_directory_rename_is_in_place_and_errors_are_atomic() {
        let mut fs = RamFs::new();
        let text = [b'~'; CONTENT_LIMIT];
        for i in 0..FILE_LIMIT {
            let bytes = [b'a' + i as u8];
            let name = core::str::from_utf8(&bytes).unwrap();
            fs.touch(name).unwrap();
            fs.write(name, if i == 7 { core::str::from_utf8(&text).unwrap() } else { name }).unwrap();
        }
        let before = fs.files.iter().map(|f| (alloc::string::String::from(f.name.as_str()), f.data, f.len))
            .collect::<Vec<_>>();
        let addr = fs.files[7].data.as_ptr();
        for (old,new,error) in [("h","h",Error::AlreadyExists), ("H","h",Error::AlreadyExists),
                                ("h","A",Error::AlreadyExists), ("missing","z",Error::NotFound),
                                (".bad","z",Error::InvalidName), ("h","bad/",Error::InvalidName)] {
            assert_eq!(fs.rename(old,new), Err(error));
        }
        assert_eq!(fs.delete("*"), Err(Error::InvalidName));
        assert_eq!(fs.delete("missing"), Err(Error::NotFound));
        for (f,(name,bytes,len)) in fs.files.iter().zip(&before) {
            assert_eq!((f.name.as_str(), &f.data, f.len), (name.as_str(), bytes, *len));
        }
        fs.rename("H", "New.txt").unwrap();
        assert_eq!(fs.files.len(), 16);
        assert_eq!(fs.files[7].data.as_ptr(), addr);
        assert_eq!(fs.read("H"), Err(Error::NotFound));
        assert_eq!(fs.read("NEW.TXT").unwrap().as_bytes(), &text);
        for (i,(f,(name,bytes,len))) in fs.files.iter().zip(&before).enumerate() {
            assert_eq!(f.name.as_str(), if i == 7 { "New.txt" } else { name.as_str() });
            assert_eq!((&f.data, f.len), (bytes, *len));
        }
    }

    #[test_case]
    fn deletion_clears_hidden_tail_and_preserves_survivor_order() {
        let mut fs = RamFs::new();
        for n in ["A", "B", "C", "D"] { fs.touch(n).unwrap(); fs.write(n,n).unwrap(); }
        fs.files[1].data.fill(b'x');
        fs.files[1].clear_content();
        assert!(fs.files[1].data.iter().all(|&b| b == 0));
        assert_eq!(fs.files[1].len, 0);
        fs.write("B", "old").unwrap();
        fs.delete("b").unwrap();
        assert!(fs.entries().eq([("A",1),("C",1),("D",1)]));
        fs.delete("A").unwrap();
        fs.delete("D").unwrap();
        assert_eq!(fs.read("C"), Ok("C"));
        fs.touch("B").unwrap();
        assert_eq!(fs.read("B"), Ok(""));
        assert!(fs.files[1].data.iter().all(|&b| b == 0));
        assert!(fs.entries().eq([("C",1),("B",0)]));
    }

    #[test_case]
    fn copy_owns_exactly_the_occupied_prefix_of_empty_short_and_full_files() {
        let mut fs = RamFs::new();
        fs.touch("source").unwrap();
        fs.copy("SOURCE", "Empty").unwrap();
        assert_eq!(fs.read("empty"), Ok(""));
        let payload = [b'#'; CONTENT_LIMIT];
        let full = core::str::from_utf8(&payload).unwrap();
        fs.write("source", full).unwrap();
        fs.copy("source", "Full").unwrap();
        assert_eq!(fs.read("FULL"), Ok(full));
        assert_ne!(fs.files[0].data.as_ptr(), fs.files[2].data.as_ptr());
        fs.write("source", "x").unwrap();
        fs.copy("source", "Short").unwrap();
        assert_eq!(fs.read("short"), Ok("x"));
        assert!(fs.files[3].data[1..].iter().all(|&b| b == 0));
        assert_eq!(fs.files[0].data[1], b'#'); // The source really had stale suffix bytes.
        fs.write("Short", "independent").unwrap();
        assert_eq!(fs.read("source"), Ok("x"));
        fs.delete("source").unwrap();
        assert_eq!(fs.read("full"), Ok(full));
        assert_eq!(fs.read("short"), Ok("independent"));
        assert_eq!(fs.read("empty"), Ok(""));
    }

    #[test_case]
    fn copy_preflights_every_error_before_changing_a_full_directory() {
        let mut fs = RamFs::new();
        for i in 0..15 {
            let bytes = [b'a' + i];
            let name = core::str::from_utf8(&bytes).unwrap();
            fs.touch(name).unwrap(); fs.write(name, name).unwrap();
        }
        let base = fs.files.as_ptr();
        fs.copy("O", "Last").unwrap();
        let before = fs.files.iter().map(|f| (alloc::string::String::from(f.name.as_str()), f.data, f.len))
            .collect::<Vec<_>>();
        for (src,dst,error) in [("a","a",Error::AlreadyExists),("a","A",Error::AlreadyExists),
                                ("a","B",Error::AlreadyExists),("missing","new",Error::NotFound),
                                (".bad","new",Error::InvalidName),("a","/bad",Error::InvalidName),
                                ("a","new",Error::Full)] {
            assert_eq!(fs.copy(src,dst), Err(error));
            assert_eq!((fs.files.len(), fs.files.capacity(), fs.files.as_ptr()), (16,16,base));
            for (file,(name,bytes,len)) in fs.files.iter().zip(&before) {
                assert_eq!((file.name.as_str(), &file.data, file.len), (name.as_str(),bytes,*len));
            }
        }
        assert_eq!(fs.read("last"), Ok("o"));
    }

    #[test_case]
    fn one_hundred_file_lifecycles_keep_counts_bytes_data_and_reservation() {
        let mut fs = RamFs::new();
        let base = fs.files.as_ptr();
        let verify = |fs: &RamFs, count, bytes| {
            let actual = fs.entries().fold((0,0), |(n,b),(_,len)| (n+1,b+len));
            assert_eq!(actual, (count,bytes));
            assert_eq!((fs.files.capacity(), fs.files.as_ptr()), (FILE_LIMIT,base));
        };
        for cycle in 0..100 {
            let buf = [b'a' + (cycle % 26) as u8; CONTENT_LIMIT];
            let n = match cycle { 98 => 0, 99 => CONTENT_LIMIT, _ => (cycle*73+1)%513 };
            let text = core::str::from_utf8(&buf[..n]).unwrap();
            verify(&fs,0,0);
            fs.touch("src").unwrap(); verify(&fs,1,0);
            fs.write("src",text).unwrap(); verify(&fs,1,n);
            fs.copy("src","copy").unwrap(); verify(&fs,2,2*n);
            assert_eq!(fs.read("copy"), Ok(text));
            fs.rename("copy","dst").unwrap(); verify(&fs,2,2*n);
            assert_eq!(fs.read("copy"), Err(Error::NotFound));
            fs.write("src","!").unwrap(); verify(&fs,2,n+1);
            assert_eq!(fs.read("dst"), Ok(text));
            fs.delete("src").unwrap(); verify(&fs,1,n);
            assert_eq!(fs.read("dst"), Ok(text));
            fs.delete("dst").unwrap(); verify(&fs,0,0);
        }
    }

    #[test_case]
    fn listing_borrows_names_and_actual_lengths_in_slot_order() {
        let mut fs = RamFs::new();
        fs.push_empty("Second").unwrap().len = 512;
        fs.push_empty("First").unwrap().len = 7;
        assert_eq!(fs.touch("FIRST"), Err(Error::AlreadyExists));
        assert!(fs.entries().eq([("Second", 512), ("First", 7)]));
    }

    #[test_case]
    fn instances_are_independent_and_dropped_storage_is_reusable() {
        let mut a = RamFs::new();
        let mut b = RamFs::new();
        assert_ne!(a.files.as_ptr(), b.files.as_ptr());
        let af = a.push_empty("a").unwrap();
        af.data[0] = b'A';
        af.len = 1;
        assert!(b.files.is_empty());
        let bf = b.push_empty("a").unwrap();
        assert_eq!(bf.len, 0);
        bf.data[0] = b'B';
        bf.len = 1;
        assert_eq!(a.files[0].data[0], b'A');
        drop(a);
        // 32 reservations exceed the 100 KiB heap in total if not freed.
        for _ in 0..32 {
            let mut fresh = RamFs::new();
            assert!(fresh.files.is_empty());
            assert_eq!(fresh.push_empty("a").unwrap().len, 0);
        }
        assert_eq!(b.files[0].data[0], b'B');
    }

    // Compare all initialized fields, including the hidden content tails,
    // rather than comparing Rust struct padding or case-insensitive Name::eq.
    fn editor_catalogue(fs: &RamFs) -> (usize, *const File, Vec<(alloc::string::String, [u8; CONTENT_LIMIT], u16)>) {
        (fs.files.capacity(), fs.files.as_ptr(), fs.files.iter().map(|file|
            (alloc::string::String::from(file.name.as_str()), file.data, file.len)).collect())
    }

    fn editor_session_state(session: &crate::editor::EditorSession) ->
        (alloc::string::String, bool, Vec<u8>, Vec<u8>, usize, bool) {
        let buffer = session.buffer();
        (alloc::string::String::from(session.name()), session.is_new(),
            buffer.original().to_vec(), buffer.bytes().to_vec(), buffer.cursor(), buffer.is_dirty())
    }

    #[test_case]
    fn editor_session_opens_owned_existing_and_new_without_catalogue_mutation() {
        use crate::editor::EditorSession;
        let mut fs = RamFs::new();
        fs.touch("Note.txt").unwrap();
        fs.write("note.txt", " a  b ").unwrap();
        let before = editor_catalogue(&fs);
        let mut session = EditorSession::open(&fs, "NOTE.TXT").unwrap();
        assert_eq!(session.name(), "Note.txt");
        assert!(!session.is_new());
        assert_eq!(session.buffer().bytes(), b" a  b ");
        assert_eq!(session.buffer().original(), b" a  b ");
        assert_eq!(session.buffer().cursor(), 0);
        assert_ne!(session.buffer().bytes().as_ptr(), fs.files[0].data.as_ptr());
        session.buffer_mut().insert(b'!').unwrap();
        assert_eq!(editor_catalogue(&fs), before);
        assert!(session.buffer().is_dirty());
        drop(session);

        let mut new = EditorSession::open(&fs, "New.txt").unwrap();
        assert_eq!(new.name(), "New.txt");
        assert!(new.is_new() && new.buffer().is_empty() && !new.buffer().is_dirty());
        new.buffer_mut().insert(b'~').unwrap();
        assert!(new.buffer().is_dirty());
        drop(new);
        for bad in ["", ".bad", "a b", "a/", "1234567890123456789012345"] {
            assert!(matches!(EditorSession::open(&fs, bad), Err(Error::InvalidName)));
        }
        assert_eq!(editor_catalogue(&fs), before);

        let owned = EditorSession::open(&fs, "note.txt").unwrap();
        fs.write("Note.txt", "changed").unwrap();
        drop(fs);
        assert_eq!(owned.name(), "Note.txt");
        assert_eq!(owned.buffer().original(), b" a  b ");
        assert_eq!(owned.buffer().bytes(), b" a  b ");
    }

    #[test_case]
    fn editor_session_saves_empty_new_once_and_repeated_edits_keep_slot_and_baseline() {
        use crate::editor::EditorSession;
        let mut fs = RamFs::new();
        let before = editor_catalogue(&fs);
        let mut session = EditorSession::open(&fs, "Empty.txt").unwrap();
        assert_eq!(editor_catalogue(&fs), before);
        session.save(&mut fs).unwrap();
        assert!(!session.is_new() && !session.buffer().is_dirty());
        assert_eq!(fs.read("EMPTY.TXT"), Ok(""));
        assert!(fs.entries().eq([("Empty.txt", 0)]));
        let saved = editor_catalogue(&fs);
        session.save(&mut fs).unwrap();
        assert_eq!(editor_catalogue(&fs), saved);
        for byte in b" x " { session.buffer_mut().insert(*byte).unwrap(); }
        session.buffer_mut().set_cursor(1).unwrap();
        session.save(&mut fs).unwrap();
        assert_eq!(session.name(), "Empty.txt");
        assert_eq!(session.buffer().original(), b" x ");
        assert_eq!(session.buffer().bytes(), b" x ");
        assert_eq!(session.buffer().cursor(), 1);
        assert!(!session.buffer().is_dirty());
        assert!(fs.entries().eq([("Empty.txt", 3)]));
        assert_eq!(fs.read("empty.txt"), Ok(" x "));
        let saved = editor_catalogue(&fs);
        session.save(&mut fs).unwrap();
        assert_eq!(editor_catalogue(&fs), saved);
        session.buffer_mut().insert(b'!').unwrap();
        assert!(session.buffer().is_dirty());
        session.buffer_mut().backspace();
        assert!(!session.buffer().is_dirty());
        drop(session);
        assert_eq!(editor_catalogue(&fs), saved);
    }

    #[test_case]
    fn editor_session_replaces_existing_full_directory_in_place_at_512_bytes() {
        use crate::editor::EditorSession;
        let mut fs = RamFs::new();
        for i in 0..FILE_LIMIT {
            let name = [b'A' + i as u8];
            let name = core::str::from_utf8(&name).unwrap();
            fs.touch(name).unwrap();
            let text = [b'a' + i as u8; CONTENT_LIMIT];
            fs.write(name, core::str::from_utf8(&text).unwrap()).unwrap();
            if i != 7 { fs.write(name, name).unwrap(); } // nonzero backing tails
        }
        let before = editor_catalogue(&fs);
        let address = fs.files[7].data.as_ptr();
        let mut session = EditorSession::open(&fs, "h").unwrap();
        assert_eq!(session.name(), "H");
        assert!(session.buffer_mut().delete());
        session.buffer_mut().insert(b' ').unwrap();
        session.buffer_mut().set_cursor(CONTENT_LIMIT).unwrap();
        session.buffer_mut().backspace();
        session.buffer_mut().insert(b'~').unwrap();
        assert_eq!(editor_catalogue(&fs), before);
        session.save(&mut fs).unwrap();
        let mut expected = [b'h'; CONTENT_LIMIT];
        expected[0] = b' ';
        expected[CONTENT_LIMIT - 1] = b'~';
        assert_eq!(fs.read("H").unwrap().as_bytes(), &expected);
        assert_eq!(session.buffer().original(), &expected);
        assert_eq!(session.buffer().cursor(), CONTENT_LIMIT);
        assert!(!session.buffer().is_dirty() && !session.is_new());
        assert_eq!(fs.files[7].data.as_ptr(), address);
        assert_eq!(fs.files[7].name.as_str(), "H");
        assert_eq!(fs.files.len(), FILE_LIMIT);
        for (i, (file, prior)) in fs.files.iter().zip(&before.2).enumerate() {
            if i != 7 { assert_eq!((file.name.as_str(), &file.data, file.len), (prior.0.as_str(), &prior.1, prior.2)); }
        }
        assert_eq!((fs.files.capacity(), fs.files.as_ptr()), (before.0, before.1));
        session.buffer_mut().backspace();
        session.save(&mut fs).unwrap();
        assert_eq!(fs.read("h").unwrap().as_bytes(), &expected[..511]);
        assert_eq!(session.buffer().original(), &expected[..511]);
        assert_eq!(session.buffer().cursor(), 511);
        assert_eq!(fs.files[7].data.as_ptr(), address);
        assert_eq!(fs.files[7].name.as_str(), "H");
    }

    #[test_case]
    fn editor_session_full_failure_preserves_every_file_field_and_draft_then_retries() {
        use crate::editor::EditorSession;
        let mut fs = RamFs::new();
        for i in 0..FILE_LIMIT {
            let name = [b'A' + i as u8];
            let name = core::str::from_utf8(&name).unwrap();
            fs.touch(name).unwrap();
            let content = [b'a' + i as u8; CONTENT_LIMIT];
            fs.write(name, core::str::from_utf8(&content).unwrap()).unwrap();
            fs.write(name, name).unwrap(); // stale suffix deliberately present
        }
        let before = editor_catalogue(&fs);
        let mut session = EditorSession::open(&fs, "Next.txt").unwrap();
        for byte in b" draft " { session.buffer_mut().insert(*byte).unwrap(); }
        session.buffer_mut().set_cursor(2).unwrap();
        let state = editor_session_state(&session);
        assert_eq!(session.save(&mut fs), Err(Error::Full));
        assert_eq!(editor_catalogue(&fs), before);
        assert_eq!(editor_session_state(&session), state);
        assert_eq!(fs.read("Next.txt"), Err(Error::NotFound));
        fs.delete("P").unwrap();
        session.save(&mut fs).unwrap();
        assert_eq!(fs.read("NEXT.TXT"), Ok(" draft "));
        assert_eq!(session.name(), "Next.txt");
        assert_eq!(session.buffer().cursor(), 2);
        assert_eq!(session.buffer().original(), b" draft ");
        assert!(!session.buffer().is_dirty() && !session.is_new());
        assert_eq!(fs.files.len(), FILE_LIMIT);
        for (f, prior) in fs.files[..15].iter().zip(&before.2[..15]) {
            assert_eq!((f.name.as_str(), &f.data, f.len), (prior.0.as_str(), &prior.1, prior.2));
        }
    }

    #[test_case]
    fn editor_session_collision_missing_and_invalid_save_preflight_preserve_bytes() {
        use crate::editor::EditorSession;
        let mut fs = RamFs::new();
        let mut new = EditorSession::open(&fs, "New.txt").unwrap();
        new.buffer_mut().insert(b'!').unwrap();
        fs.touch("NEW.TXT").unwrap();
        fs.write("NEW.TXT", "keep").unwrap();
        let before = editor_catalogue(&fs);
        let state = editor_session_state(&new);
        assert_eq!(new.save(&mut fs), Err(Error::AlreadyExists));
        assert_eq!(editor_catalogue(&fs), before);
        assert_eq!(editor_session_state(&new), state);
        let existing_name = Name::parse("new.txt").unwrap();
        let missing_name = Name::parse("missing").unwrap();
        for (name, is_new) in [(existing_name, false), (missing_name, true)] {
            assert_eq!(fs.save_editor(&name, &[b'x'; 513], is_new), Err(Error::TooLarge));
            for byte in 0u8..=u8::MAX {
                if !(b' '..=b'~').contains(&byte) {
                    assert_eq!(fs.save_editor(&name, &[b'a', byte], is_new), Err(Error::InvalidText));
                    assert_eq!(editor_catalogue(&fs), before);
                }
            }
        }
        let mut old = EditorSession::open(&fs, "NEW.TXT").unwrap();
        old.buffer_mut().insert(b'X').unwrap();
        fs.delete("new.txt").unwrap();
        let before = editor_catalogue(&fs);
        let state = editor_session_state(&old);
        assert_eq!(old.save(&mut fs), Err(Error::NotFound));
        assert_eq!(editor_catalogue(&fs), before);
        assert_eq!(editor_session_state(&old), state);
        assert_eq!(fs.read("new.txt"), Err(Error::NotFound));
    }

    #[test_case]
    fn editor_regression_full_table_save_copy_rename_delete_exact_512_with_edge_spaces() {
        use crate::editor::EditorSession;
        let mut fs = RamFs::new();
        fs.touch("Original.txt").unwrap();
        fs.write("original.txt", " seed ").unwrap();
        let mut session = EditorSession::open(&fs,"ORIGINAL.TXT").unwrap();
        for _ in 0..6 { assert!(session.buffer_mut().delete()); }
        let mut expected = [b' '; CONTENT_LIMIT];
        for i in 1..CONTENT_LIMIT-1 {
            expected[i]=if i%11==0 {b' '} else {b'!' + (i%94) as u8};
        }
        for &byte in &expected { session.buffer_mut().insert(byte).unwrap(); }
        for i in 0..15 {
            let name = [b'a'+i as u8];
            let name = core::str::from_utf8(&name).unwrap();
            fs.touch(name).unwrap();
            fs.write(name, "sentinel").unwrap();
        }
        let before = editor_catalogue(&fs);
        for _ in 0..3 { session.save(&mut fs).unwrap(); }
        assert_eq!(fs.files.len(),16);
        assert_eq!(fs.files[0].name.as_str(),"Original.txt");
        assert_eq!(&fs.files[0].data,&expected);
        assert_eq!(fs.read("ORIGINAL.txt").unwrap().as_bytes(),&expected);
        for (f,prior) in fs.files[1..].iter().zip(&before.2[1..]) {
            assert_eq!((f.name.as_str(),&f.data,f.len),(prior.0.as_str(),&prior.1,prior.2));
        }
        let saved = editor_catalogue(&fs);
        assert_eq!(fs.copy("Original.txt","Copy.txt"),Err(Error::Full));
        assert_eq!(editor_catalogue(&fs),saved);
        fs.delete("o").unwrap();
        fs.copy("Original.txt","Copy.txt").unwrap();
        fs.rename("COPY.TXT","Renamed.txt").unwrap();
        fs.delete("original.txt").unwrap();
        assert_eq!(fs.read("renamed.txt").unwrap().as_bytes(),&expected);
        assert!(matches!(fs.read("Original.txt"),Err(Error::NotFound)));
        assert!(matches!(fs.read("Copy.txt"),Err(Error::NotFound)));
        let copied = EditorSession::open(&fs,"RENAMED.TXT").unwrap();
        assert_eq!(copied.name(),"Renamed.txt");
        assert_eq!(copied.buffer().bytes(),&expected);
        assert!(!copied.buffer().is_dirty());
        assert_eq!(fs.entries().last(),Some(("Renamed.txt",512)));
        assert_eq!((fs.files.capacity(),fs.files.as_ptr()),(before.0,before.1));
    }
}
