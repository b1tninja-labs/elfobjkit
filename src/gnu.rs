//! GNU names and note descriptors (program header, section, dynamic-tag and note types), from the Linux extensions to
//! the gABI (`docs/sources.md`, G1 to G7).
//!
//! Everything here is additive: the `type_name` and `name` methods keep returning the gABI's names only, so a caller
//! wanting both asks for the gABI name first and the GNU one second. The GNU numbers lie in ranges the gABI leaves to
//! operating systems; the names are given whatever `EI_OSABI` says. A note type means something only together with its
//! owner name, so note names are given for the owner `GNU` alone. Padding of the notes themselves is that of
//! [`crate::note`]: by the declared alignment, as the extensions document tells a parser to do (G5).

use crate::dynamic::{DynEntry, TagKind};
use crate::elf::Elf;
use crate::error::Error;
use crate::ident::{Class, Data};
use crate::note::{Note, Notes};
use crate::phdr::ProgramHeader;
use crate::rd::Rd;
use crate::shdr::SectionHeader;
use crate::version::{DT_VERDEF, DT_VERDEFNUM, DT_VERNEED, DT_VERNEEDNUM, DT_VERSYM};

/// `PT_GNU_EH_FRAME` (the same number as `PT_SUNW_EH_FRAME`).
pub const PT_GNU_EH_FRAME: u32 = 0x6474_e550;
/// `PT_GNU_STACK`.
pub const PT_GNU_STACK: u32 = 0x6474_e551;
/// `PT_GNU_RELRO`.
pub const PT_GNU_RELRO: u32 = 0x6474_e552;
/// `PT_GNU_PROPERTY`.
pub const PT_GNU_PROPERTY: u32 = 0x6474_e553;
/// `PT_GNU_SFRAME`.
pub const PT_GNU_SFRAME: u32 = 0x6474_e554;

/// `SHT_GNU_INCREMENTAL_INPUTS`.
pub const SHT_GNU_INCREMENTAL_INPUTS: u32 = 0x6fff_4700;
/// `SHT_GNU_SFRAME`.
pub const SHT_GNU_SFRAME: u32 = 0x6fff_fff4;
/// `SHT_GNU_ATTRIBUTES`.
pub const SHT_GNU_ATTRIBUTES: u32 = 0x6fff_fff5;
/// `SHT_GNU_HASH`.
pub const SHT_GNU_HASH: u32 = 0x6fff_fff6;
/// `SHT_GNU_LIBLIST`.
pub const SHT_GNU_LIBLIST: u32 = 0x6fff_fff7;
/// `SHT_GNU_verdef`.
pub const SHT_GNU_VERDEF: u32 = 0x6fff_fffd;
/// `SHT_GNU_verneed`.
pub const SHT_GNU_VERNEED: u32 = 0x6fff_fffe;
/// `SHT_GNU_versym`.
pub const SHT_GNU_VERSYM: u32 = 0x6fff_ffff;

/// `DT_GNU_FLAGS_1`.
pub const DT_GNU_FLAGS_1: i64 = 0x6fff_fdf4;
/// `DT_GNU_PRELINKED`.
pub const DT_GNU_PRELINKED: i64 = 0x6fff_fdf5;
/// `DT_GNU_CONFLICTSZ`.
pub const DT_GNU_CONFLICTSZ: i64 = 0x6fff_fdf6;
/// `DT_GNU_LIBLISTSZ`.
pub const DT_GNU_LIBLISTSZ: i64 = 0x6fff_fdf7;
/// `DT_GNU_HASH`.
pub const DT_GNU_HASH: i64 = 0x6fff_fef5;
/// `DT_GNU_CONFLICT`.
pub const DT_GNU_CONFLICT: i64 = 0x6fff_fef8;
/// `DT_GNU_LIBLIST`.
pub const DT_GNU_LIBLIST: i64 = 0x6fff_fef9;

/// The owner name of the GNU notes, without its NUL.
pub const GNU_NOTE_NAME: &[u8] = b"GNU";
/// `NT_GNU_ABI_TAG`.
pub const NT_GNU_ABI_TAG: u32 = 1;
/// `NT_GNU_HWCAP`.
pub const NT_GNU_HWCAP: u32 = 2;
/// `NT_GNU_BUILD_ID`.
pub const NT_GNU_BUILD_ID: u32 = 3;
/// `NT_GNU_GOLD_VERSION`.
pub const NT_GNU_GOLD_VERSION: u32 = 4;
/// `NT_GNU_PROPERTY_TYPE_0`.
pub const NT_GNU_PROPERTY_TYPE_0: u32 = 5;

/// `GNU_PROPERTY_STACK_SIZE`.
pub const GNU_PROPERTY_STACK_SIZE: u32 = 1;
/// `GNU_PROPERTY_NO_COPY_ON_PROTECTED`.
pub const GNU_PROPERTY_NO_COPY_ON_PROTECTED: u32 = 2;
/// `GNU_PROPERTY_LOPROC`: first processor-specific property type.
pub const GNU_PROPERTY_LOPROC: u32 = 0xc000_0000;
/// `GNU_PROPERTY_HIPROC`: last processor-specific property type.
pub const GNU_PROPERTY_HIPROC: u32 = 0xdfff_ffff;
/// `GNU_PROPERTY_LOUSER`: first application-specific property type.
pub const GNU_PROPERTY_LOUSER: u32 = 0xe000_0000;
/// `GNU_PROPERTY_HIUSER`: last application-specific property type.
pub const GNU_PROPERTY_HIUSER: u32 = 0xffff_ffff;

/// Bytes of the ABI tag descriptor that have a meaning: four words.
const ABI_TAG_LEN: u64 = 16;
/// Bytes of `pr_type` and `pr_datasz`.
const PROPERTY_HEADER_LEN: u64 = 8;

impl ProgramHeader {
    /// The GNU name of `p_type` without `PT_` (G1); `None` for every other value, the gABI's included.
    #[must_use]
    pub const fn gnu_type_name(&self) -> Option<&'static str> {
        Some(match self.p_type {
            PT_GNU_EH_FRAME => "GNU_EH_FRAME",
            PT_GNU_STACK => "GNU_STACK",
            PT_GNU_RELRO => "GNU_RELRO",
            PT_GNU_PROPERTY => "GNU_PROPERTY",
            PT_GNU_SFRAME => "GNU_SFRAME",
            _ => return None,
        })
    }
}

impl SectionHeader {
    /// The GNU name of `sh_type` without `SHT_` (G2); `None` for every other value.
    #[must_use]
    pub const fn gnu_type_name(&self) -> Option<&'static str> {
        Some(match self.sh_type {
            SHT_GNU_INCREMENTAL_INPUTS => "GNU_INCREMENTAL_INPUTS",
            SHT_GNU_SFRAME => "GNU_SFRAME",
            SHT_GNU_ATTRIBUTES => "GNU_ATTRIBUTES",
            SHT_GNU_HASH => "GNU_HASH",
            SHT_GNU_LIBLIST => "GNU_LIBLIST",
            SHT_GNU_VERDEF => "GNU_verdef",
            SHT_GNU_VERNEED => "GNU_verneed",
            SHT_GNU_VERSYM => "GNU_versym",
            _ => return None,
        })
    }
}

impl DynEntry {
    /// The GNU name of the tag without `DT_` (G3, and G11 for the version tags); `None` for every other tag.
    #[must_use]
    pub const fn gnu_tag_name(&self) -> Option<&'static str> {
        Some(match self.tag {
            DT_GNU_FLAGS_1 => "GNU_FLAGS_1",
            DT_GNU_PRELINKED => "GNU_PRELINKED",
            DT_GNU_CONFLICTSZ => "GNU_CONFLICTSZ",
            DT_GNU_LIBLISTSZ => "GNU_LIBLISTSZ",
            DT_GNU_HASH => "GNU_HASH",
            DT_GNU_CONFLICT => "GNU_CONFLICT",
            DT_GNU_LIBLIST => "GNU_LIBLIST",
            DT_VERSYM => "VERSYM",
            DT_VERDEF => "VERDEF",
            DT_VERDEFNUM => "VERDEFNUM",
            DT_VERNEED => "VERNEED",
            DT_VERNEEDNUM => "VERNEEDNUM",
            _ => return None,
        })
    }

    /// How a GNU tag's `d_un` is read (G3, G11); `None` for every other tag. [`DynEntry::kind`] stays
    /// [`TagKind::Unspecified`] for these: they are above the gABI's operating-system range.
    #[must_use]
    pub const fn gnu_tag_kind(&self) -> Option<TagKind> {
        Some(match self.tag {
            DT_GNU_FLAGS_1 | DT_GNU_PRELINKED | DT_GNU_CONFLICTSZ | DT_GNU_LIBLISTSZ
            | DT_VERDEFNUM | DT_VERNEEDNUM => TagKind::Value,
            DT_GNU_HASH | DT_GNU_CONFLICT | DT_GNU_LIBLIST | DT_VERSYM | DT_VERDEF | DT_VERNEED => {
                TagKind::Address
            }
            _ => return None,
        })
    }
}

impl Note<'_> {
    /// The GNU name of the note type without `NT_` (G4): `None` unless the owner is `GNU`.
    #[must_use]
    pub fn gnu_type_name(&self) -> Option<&'static str> {
        if self.name != GNU_NOTE_NAME {
            return None;
        }
        Some(match self.note_type {
            NT_GNU_ABI_TAG => "GNU_ABI_TAG",
            NT_GNU_HWCAP => "GNU_HWCAP",
            NT_GNU_BUILD_ID => "GNU_BUILD_ID",
            NT_GNU_GOLD_VERSION => "GNU_GOLD_VERSION",
            NT_GNU_PROPERTY_TYPE_0 => "GNU_PROPERTY_TYPE_0",
            _ => return None,
        })
    }

    fn is_gnu(&self, note_type: u32) -> bool {
        self.name == GNU_NOTE_NAME && self.note_type == note_type
    }
}

/// The descriptor of `NT_GNU_ABI_TAG` (G6): the system and the earliest compatible kernel version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbiTag {
    /// The kernel type word.
    pub os: u32,
    /// First version word.
    pub major: u32,
    /// Second version word.
    pub minor: u32,
    /// Third version word.
    pub patch: u32,
}

impl AbiTag {
    /// The name of the kernel type without `GNU_ABI_TAG_`, for 0 to 6.
    #[must_use]
    pub const fn os_name(&self) -> Option<&'static str> {
        Some(match self.os {
            0 => "LINUX",
            1 => "HURD",
            2 => "SOLARIS",
            3 => "FREEBSD",
            4 => "NETBSD",
            5 => "SYLLABLE",
            6 => "NACL",
            _ => return None,
        })
    }
}

/// One element of a `NT_GNU_PROPERTY_TYPE_0` descriptor (G7). The data is raw; `pr_datasz` is its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GnuProperty<'a> {
    /// `pr_type`.
    pub pr_type: u32,
    /// `pr_data`: exactly `pr_datasz` bytes, without the padding.
    pub data: &'a [u8],
    class: Class,
    order: Data,
}

impl GnuProperty<'_> {
    /// The name of `pr_type` without `GNU_PROPERTY_`, for the two types the document defines. The processor and
    /// application ranges have no names here.
    #[must_use]
    pub const fn gnu_type_name(&self) -> Option<&'static str> {
        Some(match self.pr_type {
            GNU_PROPERTY_STACK_SIZE => "STACK_SIZE",
            GNU_PROPERTY_NO_COPY_ON_PROTECTED => "NO_COPY_ON_PROTECTED",
            _ => return None,
        })
    }

    /// The value of a `GNU_PROPERTY_STACK_SIZE` property: a 4-byte integer in ELF32 and an 8-byte one in ELF64, in
    /// the file's byte order. `None` for other types and for data of another size.
    #[must_use]
    pub fn stack_size(&self) -> Option<u64> {
        if self.pr_type != GNU_PROPERTY_STACK_SIZE {
            return None;
        }
        let r = Rd {
            b: self.data,
            data: self.order,
        };
        match (self.class, self.data.len()) {
            (Class::Elf32, 4) => r.u32(0).ok().map(u64::from),
            (Class::Elf64, 8) => r.u64(0).ok(),
            _ => None,
        }
    }
}

/// A walk over the properties of one descriptor. Each element is `pr_type`, `pr_datasz`, the data and zero to seven
/// padding bytes, so that the next one starts at a multiple of 4 (ELF32) or 8 (ELF64) from the start of the
/// descriptor. Yields `Err` once and then ends; every step advances at least 8 bytes, so the descriptor's length bounds
/// the walk. The order of the types (ascending, in a well-formed file) is not checked.
#[derive(Debug, Clone)]
pub struct GnuProperties<'a> {
    desc: &'a [u8],
    pos: usize,
    class: Class,
    data: Data,
    done: bool,
}

impl<'a> GnuProperties<'a> {
    /// Walks `desc`, the descriptor of a `NT_GNU_PROPERTY_TYPE_0` note from a file of this class and byte order.
    #[must_use]
    pub const fn new(desc: &'a [u8], class: Class, data: Data) -> Self {
        Self {
            desc,
            pos: 0,
            class,
            data,
            done: false,
        }
    }

    fn read(&mut self, rest: &'a [u8]) -> Result<GnuProperty<'a>, Error> {
        let short = Error::Truncated {
            need: PROPERTY_HEADER_LEN,
            have: rest.len() as u64,
        };
        let r = Rd {
            b: rest,
            data: self.data,
        };
        let (Ok(pr_type), Ok(datasz)) = (r.u32(0), r.u32(4)) else {
            return Err(short);
        };
        let Some((end, data)) = usize::try_from(datasz)
            .ok()
            .and_then(|n| n.checked_add(8))
            .and_then(|end| Some((end, rest.get(8..end)?)))
        else {
            return Err(Error::OutOfBounds {
                what: "GNU property data",
                offset: self.pos as u64 + PROPERTY_HEADER_LEN,
                len: u64::from(datasz),
                file_len: self.desc.len() as u64,
            });
        };
        let unit = match self.class {
            Class::Elf32 => 4,
            Class::Elf64 => 8,
        };
        // The last element may lack its padding, so the position stops at the end of the descriptor.
        let step = end.checked_next_multiple_of(unit).unwrap_or(rest.len());
        self.pos += step.min(rest.len());
        Ok(GnuProperty {
            pr_type,
            data,
            class: self.class,
            order: self.data,
        })
    }
}

impl<'a> Iterator for GnuProperties<'a> {
    type Item = Result<GnuProperty<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let rest = self.desc.get(self.pos..).filter(|r| !r.is_empty())?;
        let item = self.read(rest);
        self.done = item.is_err();
        Some(item)
    }
}

impl<'a> Elf<'a> {
    /// The decoded descriptor of a `NT_GNU_ABI_TAG` note of this file; `None` for any other note. Bytes past the first
    /// 16 are ignored.
    ///
    /// # Errors
    ///
    /// [`Error::Truncated`] when the descriptor is shorter than 16 bytes.
    pub fn gnu_abi_tag(&self, note: &Note<'_>) -> Result<Option<AbiTag>, Error> {
        if !note.is_gnu(NT_GNU_ABI_TAG) {
            return Ok(None);
        }
        let short = Error::Truncated {
            need: ABI_TAG_LEN,
            have: note.desc.len() as u64,
        };
        let r = Rd {
            b: note.desc,
            data: self.header.ident.data,
        };
        let (Ok(os), Ok(major), Ok(minor), Ok(patch)) = (r.u32(0), r.u32(4), r.u32(8), r.u32(12))
        else {
            return Err(short);
        };
        Ok(Some(AbiTag {
            os,
            major,
            minor,
            patch,
        }))
    }

    /// The properties of a `NT_GNU_PROPERTY_TYPE_0` note of this file; `None` for any other note.
    #[must_use]
    pub fn gnu_properties(&self, note: &Note<'a>) -> Option<GnuProperties<'a>> {
        let ident = &self.header.ident;
        note.is_gnu(NT_GNU_PROPERTY_TYPE_0)
            .then(|| GnuProperties::new(note.desc, ident.class, ident.data))
    }

    /// The raw descriptor of the first `NT_GNU_BUILD_ID` note owned by `GNU`: the `PT_NOTE` segments are searched in
    /// table order, then the `SHT_NOTE` sections. `None` when the file has no such note.
    ///
    /// A table, segment or section that cannot be read does not hide a build id found elsewhere. All the walks
    /// together read at most `Limits::max_notes` notes, because any number of headers may cover the same bytes.
    ///
    /// # Errors
    ///
    /// The first error met, only when no build id was found; [`Error::TooMany`] as soon as the note budget is spent.
    pub fn build_id(&self) -> Result<Option<&'a [u8]>, Error> {
        let mut budget = self.limits.max_notes;
        let mut first = None;
        match self.program_headers() {
            Ok(phs) => {
                for ph in phs.iter() {
                    let walk = self.segment_notes(&ph);
                    if let Some(id) = self.find_build_id(walk, &mut budget, &mut first)? {
                        return Ok(Some(id));
                    }
                }
            }
            Err(e) => first = Some(e),
        }
        match self.section_headers() {
            Ok(shs) => {
                for sh in shs.iter() {
                    let walk = self.section_notes(&sh);
                    if let Some(id) = self.find_build_id(walk, &mut budget, &mut first)? {
                        return Ok(Some(id));
                    }
                }
            }
            Err(e) => {
                first.get_or_insert(e);
            }
        }
        first.map_or(Ok(None), Err)
    }

    /// One walk of [`Elf::build_id`]: `Err` only when the budget is spent; other errors are kept in `first`.
    fn find_build_id(
        &self,
        walk: Result<Option<Notes<'a>>, Error>,
        budget: &mut u64,
        first: &mut Option<Error>,
    ) -> Result<Option<&'a [u8]>, Error> {
        let notes = match walk {
            Ok(Some(notes)) => notes,
            Ok(None) => return Ok(None),
            Err(e) => {
                first.get_or_insert(e);
                return Ok(None);
            }
        };
        for note in notes {
            let note = match note {
                Ok(note) => note,
                Err(e) => {
                    first.get_or_insert(e);
                    break;
                }
            };
            let Some(left) = budget.checked_sub(1) else {
                return Err(Error::TooMany {
                    what: "notes",
                    count: self.limits.max_notes.saturating_add(1),
                    cap: self.limits.max_notes,
                });
            };
            *budget = left;
            if note.is_gnu(NT_GNU_BUILD_ID) {
                return Ok(Some(note.desc));
            }
        }
        Ok(None)
    }
}
