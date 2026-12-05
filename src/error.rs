//! Errors (bytes that cannot be read) and violations (rules the gABI states about well-formed files, reported and never
//! refused: `AGENTS.md` invariant 6).

use core::fmt;

/// Bytes that cannot be read as the structure asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The first four bytes are not the ELF magic.
    NotElf,
    /// The buffer ends before a fixed-size structure does.
    Truncated {
        /// Bytes the structure needs.
        need: u64,
        /// Bytes the buffer has.
        have: u64,
    },
    /// `EI_CLASS` is neither 1 nor 2; the byte is kept.
    BadClass(u8),
    /// `EI_DATA` is neither 1 nor 2; the byte is kept.
    BadData(u8),
    /// A table's entry size is smaller than the structure it must hold (read only when the table is read).
    EntrySize {
        /// Which table.
        what: &'static str,
        /// The size the file gives.
        got: u64,
        /// The smallest size that holds the structure.
        need: u64,
    },
    /// An offset plus a length leaves the buffer, or the arithmetic overflows.
    OutOfBounds {
        /// What was being located.
        what: &'static str,
        /// The offset the file gives.
        offset: u64,
        /// The length, as far as it could be computed.
        len: u64,
        /// The buffer length.
        file_len: u64,
    },
    /// A count is above the cap in [`crate::Limits`].
    TooMany {
        /// What is counted.
        what: &'static str,
        /// The count the file gives.
        count: u64,
        /// The cap.
        cap: u64,
    },
    /// A section index is not below the section count.
    IndexOutOfRange {
        /// What the index names.
        what: &'static str,
        /// The index.
        index: u64,
        /// The number of sections.
        count: u64,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotElf => write!(f, "not an ELF file (bad magic)"),
            Self::Truncated { need, have } => {
                write!(f, "truncated: need {need} bytes, have {have}")
            }
            Self::BadClass(b) => write!(f, "invalid EI_CLASS {b}"),
            Self::BadData(b) => write!(f, "invalid EI_DATA {b}"),
            Self::EntrySize { what, got, need } => {
                write!(
                    f,
                    "{what} entry size {got} is smaller than the {need} bytes of the structure"
                )
            }
            Self::OutOfBounds {
                what,
                offset,
                len,
                file_len,
            } => {
                write!(
                    f,
                    "{what} at offset {offset} length {len} leaves the {file_len}-byte buffer"
                )
            }
            Self::TooMany { what, count, cap } => {
                write!(f, "{count} {what} is above the cap {cap}")
            }
            Self::IndexOutOfRange { what, index, count } => {
                write!(
                    f,
                    "{what} index {index} is not below the section count {count}"
                )
            }
        }
    }
}

impl core::error::Error for Error {}

/// A rule the gABI states about well-formed files that this file does not follow. Never an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Violation {
    /// `EI_VERSION` is not 1 (E7).
    IdentVersion(u8),
    /// The padding bytes of `e_ident` (index 9 to 15) are not all zero (E7).
    IdentPadNonZero,
    /// `e_ehsize` is not the size of the ELF header of the file's class (E2).
    EhSize {
        /// The value in the file.
        got: u16,
        /// The header size for the class.
        expected: u16,
    },
    /// The section count escape (`e_shnum` 0) holds a count below 0xff00 (E6).
    SmallEscapedSectionCount(u64),
}
