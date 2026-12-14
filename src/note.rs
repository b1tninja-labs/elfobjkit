//! Note sections and segments (E23). M3.
//!
//! A note is three words (`namesz`, `descsz`, `type`), then the name and the descriptor, each padded. The three header words
//! are read as 4-byte words in the file's byte order in both classes (the gABI figure draws them as single words;
//! `docs/sources.md` A3). The padding unit of the name and the descriptor is a setting ([`NotePadding`]): the gABI text
//! says 4 bytes in an ELF32 object and 8 in an ELF64 one, and the default is 4 bytes in both (`docs/sources.md`, "Real
//! files"). The descriptor is returned raw and never interpreted; the Linux and GNU note types are not in the corpus.

use crate::elf::Elf;
use crate::error::Error;
use crate::ident::{Class, Data};
use crate::phdr::{PT_NOTE, ProgramHeader};
use crate::rd::Rd;
use crate::shdr::{SHT_NOTE, SectionHeader};

/// Bytes of the three header words of a note (E23): `namesz`, `descsz`, `type`.
pub const NOTE_HEADER_LEN: u64 = 12;

/// The unit the name and the descriptor of a note are each padded up to (E23, A3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotePadding {
    /// What the gABI text says: 4 bytes in an ELF32 object, 8 bytes in an ELF64 object. **Real ELF64 files do not
    /// follow it**: in 8,745 note sections and segments of 1,459 x86-64 Linux files every one is consumed exactly
    /// with 4-byte padding and none with 8 (`docs/sources.md`, "Real files", A3), so this is not the default.
    Gabi,
    /// 4-byte padding whatever the class. The default: it is what the measured real files use.
    #[default]
    Bytes4,
    /// 8-byte padding whatever the class.
    Bytes8,
}

impl NotePadding {
    /// The padding unit in bytes for a file of `class`.
    #[must_use]
    pub const fn unit(self, class: Class) -> u64 {
        match (self, class) {
            (Self::Bytes4, _) | (Self::Gabi, Class::Elf32) => 4,
            (Self::Bytes8, _) | (Self::Gabi, Class::Elf64) => 8,
        }
    }
}

/// One note: the owner name without its NUL, the raw descriptor and the type word (E23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note<'a> {
    /// The name with one trailing NUL removed when `namesz` ends in one; empty when `namesz` is 0 (no name). A name
    /// that does not end in NUL is returned as it is.
    pub name: &'a [u8],
    /// The descriptor: exactly `descsz` bytes, never interpreted.
    pub desc: &'a [u8],
    /// The `type` word, interpreted only together with the name.
    pub note_type: u32,
}

/// A walk over the notes of one section or segment. Yields `Err` once and then ends when a note cannot be read; it
/// always terminates, advancing at least [`NOTE_HEADER_LEN`] bytes per note and at most `Limits::max_notes` notes.
#[derive(Debug, Clone)]
pub struct Notes<'a> {
    bytes: &'a [u8],
    pos: u64,
    data: Data,
    unit: u64,
    seen: u64,
    cap: u64,
    done: bool,
}

impl<'a> Notes<'a> {
    /// Walks `bytes` (the contents of a note section or segment) with the given padding unit in bytes (a power of two;
    /// 4 and 8 are the readings of [`NotePadding`]; 0 is treated as 4) and note cap.
    #[must_use]
    pub const fn new(bytes: &'a [u8], data: Data, unit: u64, cap: u64) -> Self {
        Self {
            bytes,
            pos: 0,
            data,
            unit: if unit == 0 { 4 } else { unit },
            seen: 0,
            cap,
            done: false,
        }
    }

    fn fail(&mut self, e: Error) -> Result<Note<'a>, Error> {
        self.done = true;
        Err(e)
    }

    fn oob(&self, what: &'static str, offset: u64, len: u64) -> Error {
        Error::OutOfBounds {
            what,
            offset,
            len,
            file_len: self.bytes.len() as u64,
        }
    }

    /// Rounds `n` up to the unit in checked `u64`.
    fn pad(&self, n: u64) -> Option<u64> {
        let m = self.unit.checked_sub(1)?;
        n.checked_add(m).map(|v| v - v % self.unit)
    }

    /// The bytes `from .. from + len` of the walked bytes, `None` when they leave it.
    fn slice(&self, from: u64, len: u64) -> Option<&'a [u8]> {
        let end = from.checked_add(len)?;
        self.bytes
            .get(usize::try_from(from).ok()?..usize::try_from(end).ok()?)
    }
}

impl<'a> Iterator for Notes<'a> {
    type Item = Result<Note<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let total = self.bytes.len() as u64;
        let start = self.pos;
        let remaining = total.saturating_sub(start);
        if remaining == 0 {
            self.done = true;
            return None;
        }
        if self.seen >= self.cap {
            return Some(self.fail(Error::TooMany {
                what: "notes",
                count: self.seen.saturating_add(1),
                cap: self.cap,
            }));
        }
        if remaining < NOTE_HEADER_LEN {
            return Some(self.fail(Error::Truncated {
                need: NOTE_HEADER_LEN,
                have: remaining,
            }));
        }
        let Some(head) = self.slice(start, NOTE_HEADER_LEN) else {
            return Some(self.fail(self.oob("note header", start, NOTE_HEADER_LEN)));
        };
        let r = Rd {
            b: head,
            data: self.data,
        };
        let (Ok(namesz), Ok(descsz), Ok(note_type)) = (r.u32(0), r.u32(4), r.u32(8)) else {
            return Some(self.fail(self.oob("note header", start, NOTE_HEADER_LEN)));
        };
        let (namesz, descsz) = (u64::from(namesz), u64::from(descsz));
        let name_at = start + NOTE_HEADER_LEN;
        let Some(name) = self.slice(name_at, namesz) else {
            return Some(self.fail(self.oob("note name", name_at, namesz)));
        };
        // The descriptor starts after the padded name; every sum is checked.
        let Some(desc_at) = self.pad(namesz).and_then(|p| name_at.checked_add(p)) else {
            return Some(self.fail(self.oob("note name", name_at, namesz)));
        };
        // An empty descriptor needs no name padding: the last note may end right after its name.
        let Some(desc) = self.slice(desc_at.min(total), descsz) else {
            return Some(self.fail(self.oob("note descriptor", desc_at, descsz)));
        };
        // The padding after the descriptor may run past the end (the last note may be unpadded); only bytes the walk
        // can use are advanced over, so the position never leaves the buffer.
        let Some(next) = self.pad(descsz).and_then(|p| desc_at.checked_add(p)) else {
            return Some(self.fail(self.oob("note descriptor", desc_at, descsz)));
        };
        self.pos = next.min(total);
        self.seen += 1;
        let name = match name.split_last() {
            Some((0, rest)) => rest,
            _ => name,
        };
        Some(Ok(Note {
            name,
            desc,
            note_type,
        }))
    }
}

impl<'a> Elf<'a> {
    /// A walk over the notes in `bytes` (the contents of a `SHT_NOTE` section or `PT_NOTE` segment), in this file's byte
    /// order, padded as `padding` says and capped by this reader's `Limits::max_notes`.
    #[must_use]
    pub const fn notes(&self, bytes: &'a [u8], padding: NotePadding) -> Notes<'a> {
        Notes::new(
            bytes,
            self.header.ident.data,
            padding.unit(self.header.ident.class),
            self.limits.max_notes,
        )
    }

    /// The notes of a `SHT_NOTE` section with the default padding (4 bytes in both classes, see [`NotePadding`]);
    /// `None` for other sections (E23).
    ///
    /// # Errors
    ///
    /// [`Error::OutOfBounds`] when the section's bytes leave the buffer. Errors inside the walk come from the iterator.
    pub fn section_notes(&self, sh: &SectionHeader) -> Result<Option<Notes<'a>>, Error> {
        self.section_notes_with(sh, NotePadding::default())
    }

    /// As [`Elf::section_notes`] with the padding reading chosen by the caller.
    ///
    /// # Errors
    ///
    /// As [`Elf::section_notes`].
    pub fn section_notes_with(
        &self,
        sh: &SectionHeader,
        padding: NotePadding,
    ) -> Result<Option<Notes<'a>>, Error> {
        if sh.sh_type != SHT_NOTE {
            return Ok(None);
        }
        Ok(Some(self.notes(self.section_bytes(sh)?, padding)))
    }

    /// The notes of a `PT_NOTE` segment with the default padding (4 bytes in both classes, see [`NotePadding`]);
    /// `None` for other segments (E23).
    ///
    /// # Errors
    ///
    /// [`Error::OutOfBounds`] when the segment's bytes leave the buffer. Errors inside the walk come from the iterator.
    pub fn segment_notes(&self, ph: &ProgramHeader) -> Result<Option<Notes<'a>>, Error> {
        self.segment_notes_with(ph, NotePadding::default())
    }

    /// As [`Elf::segment_notes`] with the padding reading chosen by the caller.
    ///
    /// # Errors
    ///
    /// As [`Elf::segment_notes`].
    pub fn segment_notes_with(
        &self,
        ph: &ProgramHeader,
        padding: NotePadding,
    ) -> Result<Option<Notes<'a>>, Error> {
        if ph.p_type != PT_NOTE {
            return Ok(None);
        }
        Ok(Some(self.notes(self.segment_bytes(ph)?, padding)))
    }
}
