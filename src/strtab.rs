//! String tables (E17): a string is the bytes from an index to the first NUL, inside the table.

use crate::elf::Elf;
use crate::error::{Error, Violation};
use crate::shdr::{SHT_STRTAB, SectionHeader};

/// The string at `index` of the string table `table`, without its NUL (E17). Index 0 is the empty string even in an empty
/// table; an index at or past the table size, or a string with no NUL before the table's end, is an error.
///
/// # Errors
///
/// [`Error::BadStringIndex`] or [`Error::Unterminated`].
pub fn string_at(table: &[u8], index: u64) -> Result<&[u8], Error> {
    if index == 0 {
        return Ok(&[]);
    }
    let size = table.len() as u64;
    let start = usize::try_from(index)
        .ok()
        .filter(|&s| s < table.len())
        .ok_or(Error::BadStringIndex { index, size })?;
    let tail = &table[start..];
    let end = tail
        .iter()
        .position(|&b| b == 0)
        .ok_or(Error::Unterminated { what: "string" })?;
    Ok(&tail[..end])
}

/// A string-table section's bytes (E17) with the lookups of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringTable<'a> {
    bytes: &'a [u8],
}

impl<'a> StringTable<'a> {
    /// Wraps the bytes of a string table. Nothing is checked here; see [`StringTable::violations`].
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    /// The table's bytes.
    #[must_use]
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// The string at `index` (see [`string_at`]).
    ///
    /// # Errors
    ///
    /// [`Error::BadStringIndex`] or [`Error::Unterminated`].
    pub fn get(&self, index: u64) -> Result<&'a [u8], Error> {
        string_at(self.bytes, index)
    }

    /// The rules of E17 the bytes do not follow: the first and the last byte are NUL. An empty table is allowed and
    /// breaks neither. `section` is the section index reported.
    #[must_use]
    pub fn violations(&self, section: u64) -> Vec<Violation> {
        let mut v = Vec::new();
        if let (Some(&first), Some(&last)) = (self.bytes.first(), self.bytes.last()) {
            if first != 0 {
                v.push(Violation::StringTableFirstByte { section });
            }
            if last != 0 {
                v.push(Violation::StringTableLastByte { section });
            }
        }
        v
    }
}

impl<'a> Elf<'a> {
    /// The string table in `sh`, which must be of type `SHT_STRTAB` (E10, E17).
    ///
    /// # Errors
    ///
    /// [`Error::NotStringTable`] for any other type, and [`Error::OutOfBounds`] for the section bytes.
    pub fn string_table(&self, sh: &SectionHeader) -> Result<StringTable<'a>, Error> {
        if sh.sh_type != SHT_STRTAB {
            return Err(Error::NotStringTable {
                sh_type: sh.sh_type,
            });
        }
        self.string_table_any_type(sh)
    }

    /// The bytes of `sh` as a string table whatever its type: the caller's explicit request to look strings up in a
    /// section that is not `SHT_STRTAB`.
    ///
    /// # Errors
    ///
    /// [`Error::OutOfBounds`] for the section bytes.
    pub fn string_table_any_type(&self, sh: &SectionHeader) -> Result<StringTable<'a>, Error> {
        self.section_bytes(sh).map(StringTable::new)
    }

    /// The string table in section `index`, as [`Elf::string_table`].
    ///
    /// # Errors
    ///
    /// The errors of [`Elf::section_headers`], [`Error::IndexOutOfRange`], and those of [`Elf::string_table`].
    pub fn string_table_at(&self, index: u64) -> Result<StringTable<'a>, Error> {
        let shs = self.section_headers()?;
        let sh = shs.get(index).ok_or(Error::IndexOutOfRange {
            what: "string table",
            index,
            count: shs.len(),
        })?;
        self.string_table(&sh)
    }

    /// The E17 violations of every `SHT_STRTAB` section whose bytes can be read.
    #[must_use]
    pub fn string_table_violations(&self) -> Vec<Violation> {
        let mut v = Vec::new();
        if let Ok(shs) = self.section_headers() {
            for (i, sh) in (0u64..).zip(shs.iter()) {
                if let Ok(t) = self.string_table(&sh) {
                    v.extend(t.violations(i));
                }
            }
        }
        v
    }
}
