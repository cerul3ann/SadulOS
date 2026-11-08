//! Flat RAM-only storage. Only the occupied prefix of the reserved table is live.
use alloc::vec::Vec;

const FILE_LIMIT: usize = 16;
const CONTENT_LIMIT: usize = 512;
const NAME_LIMIT: usize = 24;

struct File {
    name: [u8; NAME_LIMIT],
    name_len: u8,
    data: [u8; CONTENT_LIMIT],
    len: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Error {
    Full,
}

pub(crate) struct RamFs {
    files: Vec<File>,
}

impl RamFs {
    // Constructed once by Shell after the kernel heap has been initialized.
    pub(crate) fn new() -> Self {
        Self { files: Vec::with_capacity(FILE_LIMIT) }
    }

    fn push_empty(&mut self) -> Result<&mut File, Error> {
        if self.files.len() >= FILE_LIMIT {
            return Err(Error::Full);
        }
        let index = self.files.len();
        self.files.push(File {
            name: [0; NAME_LIMIT], name_len: 0,
            data: [0; CONTENT_LIMIT], len: 0,
        });
        Ok(&mut self.files[index])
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
                let f = fs.push_empty().unwrap();
                assert_eq!((f.name_len, f.len), (0, 0));
                assert_eq!(f.data[0], 0);
                f.name[0] = b'A' + i as u8;
                f.name_len = 1;
                f.data.fill(i as u8 + cycle);
                f.len = CONTENT_LIMIT as u16;
            }
            assert!(matches!(fs.push_empty(), Err(Error::Full)));
            for (i, f) in fs.files.iter().enumerate() {
                assert_eq!(f.name[0], b'A' + i as u8);
                assert_eq!(f.len as usize, CONTENT_LIMIT);
                assert!(f.data.iter().all(|&b| b == i as u8 + cycle));
            }
            fs.files.clear();
            assert_eq!(fs.files.capacity(), FILE_LIMIT);
            assert_eq!(fs.files.as_ptr(), base);
        }
    }

    #[test_case]
    fn instances_are_independent_and_dropped_storage_is_reusable() {
        let mut a = RamFs::new();
        let mut b = RamFs::new();
        assert_ne!(a.files.as_ptr(), b.files.as_ptr());
        let af = a.push_empty().unwrap();
        af.data[0] = b'A';
        af.len = 1;
        assert!(b.files.is_empty());
        let bf = b.push_empty().unwrap();
        assert_eq!(bf.len, 0);
        bf.data[0] = b'B';
        bf.len = 1;
        assert_eq!(a.files[0].data[0], b'A');
        drop(a);
        // 32 reservations exceed the 100 KiB heap in total if not freed.
        for _ in 0..32 {
            let mut fresh = RamFs::new();
            assert!(fresh.files.is_empty());
            assert_eq!(fresh.push_empty().unwrap().len, 0);
        }
        assert_eq!(b.files[0].data[0], b'B');
    }
}
