//! Original spelling of a single ASCII filename.
use super::{Error, NAME_LIMIT};

#[derive(Clone, Copy, Debug, Eq)]
pub(super) struct Name {
    bytes: [u8; NAME_LIMIT],
    len: u8,
}

impl Name {
    pub(super) fn parse(text: &str) -> Result<Self, Error> {
        let input = text.as_bytes();
        if input.is_empty() || input.len() > NAME_LIMIT || !input[0].is_ascii_alphanumeric()
            || !input[1..].iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        {
            return Err(Error::InvalidName);
        }
        let mut bytes = [0; NAME_LIMIT];
        bytes[..text.len()].copy_from_slice(text.as_bytes());
        Ok(Self { bytes, len: text.len() as u8 })
    }
    pub(super) fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len as usize]).expect("validated ASCII name")
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.as_str().eq_ignore_ascii_case(other.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test_case]
    fn preserves_spelling_and_compares_complete_ascii_names() {
        for s in ["a", "0", "Test.TXT", "1a..b-c_d.", "a-", "a_", "123456789012345678901234"] {
            assert_eq!(Name::parse(s).unwrap().as_str(), s);
        }
        let mixed = Name::parse("Note.txt").unwrap();
        assert_eq!(mixed, Name::parse("NOTE.TXT").unwrap());
        for distinct in ["Note.tx", "Note.txtx", "Nate.txt"] {
            assert_ne!(mixed, Name::parse(distinct).unwrap());
        }
    }

    #[test_case]
    fn rejects_invalid_names_without_trimming_or_truncating() {
        for s in ["", ".", "..", ".a", "-a", "_a", " a", "a ", "a b", "a/b", "a\\b",
                  "a:b", "a\t", "a\0", "é", "aЖ", "1234567890123456789012345"] {
            assert_eq!(Name::parse(s), Err(Error::InvalidName), "{:?}", s);
        }
    }
}
