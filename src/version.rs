//! GNU symbol versioning (`.gnu.version`, `.gnu.version_d`, `.gnu.version_r`), from the Linux extensions to the gABI.
//!
//! The structures and their member order are printed there; offsets and sizes are **derived** from the member types
//! (Half 2, Word 4, E1). The dynamic tag numbers are printed by the Arm ELF supplement (AAELF32 4.1.1.2), not by the
//! GNU text. Sections are found by type. Chains (`vd_next`, `vda_next`, `vn_next`, `vna_next`) are unsigned offsets
//! from the current entry: a link must advance past the entry it leaves and stay in the section, and no walk reads more
//! than [`Limits::max_version_entries`](crate::Limits) entries, so every walk ends.

use crate::elf::Elf;
use crate::error::{Error, Violation};
use crate::ident::Data;
use crate::rd::Rd;
use crate::shdr::{SHF_ALLOC, SHT_DYNSYM, SHT_STRTAB, SectionHeader};
use crate::strtab::{lookup, terminated_len};
use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::sync::OnceLock;

pub use crate::gnu::SHT_GNU_VERDEF;
pub use crate::gnu::SHT_GNU_VERNEED;
pub use crate::gnu::SHT_GNU_VERSYM;
/// `DT_VERSYM`: address of the version symbol table (AAELF32).
pub const DT_VERSYM: i64 = 0x6fff_fff0;
/// `DT_VERDEF`: address of the version definitions (AAELF32).
pub const DT_VERDEF: i64 = 0x6fff_fffc;
/// `DT_VERDEFNUM`: number of version definitions (AAELF32).
pub const DT_VERDEFNUM: i64 = 0x6fff_fffd;
/// `DT_VERNEED`: address of the version requirements (AAELF32).
pub const DT_VERNEED: i64 = 0x6fff_fffe;
/// `DT_VERNEEDNUM`: number of files versions are required from (AAELF32).
pub const DT_VERNEEDNUM: i64 = 0x6fff_ffff;
/// `VER_DEF_NONE`.
pub const VER_DEF_NONE: u16 = 0;
/// `VER_DEF_CURRENT`.
pub const VER_DEF_CURRENT: u16 = 1;
/// `VER_FLG_BASE`: the version of the object itself.
pub const VER_FLG_BASE: u16 = 0x1;
/// `VER_FLG_WEAK`.
pub const VER_FLG_WEAK: u16 = 0x2;
/// `VER_NDX_LOCAL`: the symbol is private.
pub const VER_NDX_LOCAL: u16 = 0;
/// `VER_NDX_GLOBAL`: the symbol is global, with the base version.
pub const VER_NDX_GLOBAL: u16 = 1;
/// `VER_NDX_LORESERVE`: the first reserved entry value.
pub const VER_NDX_LORESERVE: u16 = 0xff00;
/// `VER_NDX_ELIMINATE`.
pub const VER_NDX_ELIMINATE: u16 = 0xff01;
/// Bit 15 of a version index: the symbol is hidden.
pub const VERSYM_HIDDEN: u16 = 0x8000;
/// The index bits of a version index.
pub const VERSYM_INDEX: u16 = 0x7fff;

mod sealed {
    use crate::error::Error;
    use crate::ident::Data;

    pub trait Sealed: Sized {
        /// Structure size, derived.
        const SIZE: u64;
        const WHAT: &'static str;
        fn read(entry: &[u8], data: Data, offset: u64) -> Result<Self, Error>;
        fn link(&self) -> u32;
    }
}

/// One entry of a version chain: [`Verdef`], [`Verdaux`], [`Verneed`] or [`Vernaux`].
pub trait ChainEntry: sealed::Sealed {}

macro_rules! entry {
    ($(#[$doc:meta])* $name:ident, $size:expr, $what:expr, $link:ident,
     { $($(#[$fdoc:meta])* $field:ident: $ty:ident at $off:expr,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $name {
            /// Offset of the entry in its section.
            pub offset: u64,
            $($(#[$fdoc])* pub $field: $ty,)*
        }

        impl sealed::Sealed for $name {
            const SIZE: u64 = $size;
            const WHAT: &'static str = $what;
            fn read(entry: &[u8], data: Data, offset: u64) -> Result<Self, Error> {
                let r = Rd { b: entry, data };
                Ok(Self { offset, $($field: r.$ty($off)?,)* })
            }
            fn link(&self) -> u32 {
                self.$link
            }
        }

        impl ChainEntry for $name {}
    };
}

entry!(
    /// `ElfW(Verdef)`: a version definition (20 bytes, derived).
    Verdef, 20, "version definition", next, {
    /// `vd_version`: 0, 1 or 2.
    version: u16 at 0,
    /// `vd_flags`.
    flags: u16 at 2,
    /// `vd_ndx`: the index `versym` entries refer to.
    ndx: u16 at 4,
    /// `vd_cnt`: number of [`Verdaux`] entries.
    cnt: u16 at 6,
    /// `vd_hash`: ELF hash of the version name.
    hash: u32 at 8,
    /// `vd_aux`: offset from this entry to its first [`Verdaux`].
    aux: u32 at 12,
    /// `vd_next`: offset from this entry to the next; 0 for the last.
    next: u32 at 16,
});

entry!(
    /// `ElfW(Verdaux)`: a version name (8 bytes, derived).
    Verdaux, 8, "version definition name", next, {
    /// `vda_name`: offset of the name in the string table.
    name: u32 at 0,
    /// `vda_next`: offset from this entry to the next; 0 for the last.
    next: u32 at 4,
});

entry!(
    /// `ElfW(Verneed)`: versions required from one file (16 bytes, derived).
    Verneed, 16, "version requirement", next, {
    /// `vn_version`.
    version: u16 at 0,
    /// `vn_cnt`: number of [`Vernaux`] entries.
    cnt: u16 at 2,
    /// `vn_file`: offset of the required file's name in the string table.
    file: u32 at 4,
    /// `vn_aux`: offset from this entry to its first [`Vernaux`].
    aux: u32 at 8,
    /// `vn_next`: offset from this entry to the next; 0 for the last.
    next: u32 at 12,
});

entry!(
    /// `ElfW(Vernaux)`: one required version (16 bytes, derived).
    Vernaux, 16, "required version", next, {
    /// `vna_hash`: ELF hash of the version name.
    hash: u32 at 0,
    /// `vna_flags`.
    flags: u16 at 4,
    /// `vna_other`: the index `versym` entries refer to; bit 15 is a flag.
    other: u16 at 6,
    /// `vna_name`: offset of the version name in the string table.
    name: u32 at 8,
    /// `vna_next`: offset from this entry to the next; 0 for the last.
    next: u32 at 12,
});

/// Reads the entry at `offset` of a section's bytes.
fn entry_at<E: ChainEntry>(bytes: &[u8], data: Data, offset: u64) -> Result<E, Error> {
    let outside = Error::VersionEntryOutside {
        what: E::WHAT,
        offset,
        size: bytes.len() as u64,
    };
    let entry = offset
        .checked_add(E::SIZE)
        .filter(|&end| end <= bytes.len() as u64)
        .and_then(|end| bytes.get(usize::try_from(offset).ok()?..usize::try_from(end).ok()?))
        .ok_or(outside)?;
    E::read(entry, data, offset)
}

/// A walk along one chain. An item is an entry or the reason the walk stopped; nothing follows an error.
#[derive(Debug, Clone)]
pub struct Chain<'a, E> {
    bytes: &'a [u8],
    data: Data,
    next: Option<Result<u64, Error>>,
    seen: u64,
    cap: u64,
    entry: PhantomData<E>,
}

impl<'a, E: ChainEntry> Chain<'a, E> {
    fn new(bytes: &'a [u8], data: Data, start: Option<u64>, cap: u64) -> Self {
        Self {
            bytes,
            data,
            next: start.map(Ok),
            seen: 0,
            cap,
            entry: PhantomData,
        }
    }
}

impl<E: ChainEntry> Iterator for Chain<'_, E> {
    type Item = Result<E, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let offset = match self.next.take()? {
            Ok(o) => o,
            Err(e) => return Some(Err(e)),
        };
        if self.seen >= self.cap {
            return Some(Err(Error::TooMany {
                what: "version entries",
                count: self.seen.saturating_add(1),
                cap: self.cap,
            }));
        }
        self.seen += 1;
        let entry: E = match entry_at(self.bytes, self.data, offset) {
            Ok(e) => e,
            Err(e) => return Some(Err(e)),
        };
        let link = entry.link();
        if link != 0 {
            // `offset` is inside the section and `link` is 32 bits, so the sum cannot overflow.
            self.next = Some(if u64::from(link) < E::SIZE {
                Err(Error::VersionLinkShort {
                    what: E::WHAT,
                    offset,
                    link,
                })
            } else {
                Ok(offset + u64::from(link))
            });
        }
        Some(Ok(entry))
    }
}

/// The `.gnu.version` section: one Half per dynamic symbol.
#[derive(Debug, Clone, Copy)]
pub struct Versym<'a> {
    section: u64,
    bytes: &'a [u8],
    data: Data,
}

impl Versym<'_> {
    /// The section index.
    #[must_use]
    pub const fn section(&self) -> u64 {
        self.section
    }

    /// Number of whole entries.
    #[must_use]
    pub const fn len(&self) -> u64 {
        self.bytes.len() as u64 / 2
    }

    /// Whether there is no whole entry.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The raw entry of dynamic symbol `index`, hidden bit included.
    #[must_use]
    pub fn get(&self, index: u64) -> Option<u16> {
        if index >= self.len() {
            return None;
        }
        let off = usize::try_from(index.checked_mul(2)?).ok()?;
        Rd {
            b: self.bytes,
            data: self.data,
        }
        .u16(off)
        .ok()
    }

    /// All raw entries in order.
    pub fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        (0..self.len()).map_while(|i| self.get(i))
    }
}

/// The bytes of a version section with the string table its `sh_link` names.
#[derive(Debug, Clone)]
struct Section<'a> {
    index: u64,
    header: SectionHeader,
    bytes: &'a [u8],
    data: Data,
    strtab: Result<&'a [u8], Error>,
    /// `terminated_len` of the string table, found at the first name lookup and kept.
    strtab_end: OnceLock<usize>,
    cap: u64,
    max_name_len: u64,
}

impl<'a> Section<'a> {
    fn string(&self, offset: u32) -> Result<&'a [u8], Error> {
        let table = self.strtab.clone()?;
        let end = *self.strtab_end.get_or_init(|| terminated_len(table));
        lookup(table, end, u64::from(offset), self.max_name_len)
    }

    fn chain<E: ChainEntry>(&self, start: Option<u64>, cap: u64) -> Chain<'a, E> {
        Chain::new(self.bytes, self.data, start, cap)
    }

    fn first(&self) -> Option<u64> {
        (!self.bytes.is_empty()).then_some(0)
    }
}

/// The `.gnu.version_d` section.
#[derive(Debug, Clone)]
pub struct VerdefTable<'a>(Section<'a>);

impl<'a> VerdefTable<'a> {
    /// The section index.
    #[must_use]
    pub const fn section(&self) -> u64 {
        self.0.index
    }

    /// The section header.
    #[must_use]
    pub const fn header(&self) -> &SectionHeader {
        &self.0.header
    }

    /// The definitions, following `vd_next`.
    #[must_use]
    pub fn iter(&self) -> Chain<'a, Verdef> {
        self.0.chain(self.0.first(), self.0.cap)
    }

    /// The names of `def`, following `vda_next`: its own first, then its predecessors. None when `vd_cnt` is 0.
    #[must_use]
    pub fn aux(&self, def: &Verdef) -> Chain<'a, Verdaux> {
        self.aux_capped(def, self.0.cap)
    }

    fn aux_capped(&self, def: &Verdef, cap: u64) -> Chain<'a, Verdaux> {
        let start = (def.cnt != 0).then(|| def.offset.saturating_add(u64::from(def.aux)));
        self.0.chain(start, cap)
    }

    /// The string at `offset` of the linked string table.
    ///
    /// # Errors
    ///
    /// The errors of [`Elf::string_table`] and [`StringTable::get`](crate::strtab::StringTable::get).
    pub fn string(&self, offset: u32) -> Result<&'a [u8], Error> {
        self.0.string(offset)
    }

    /// The name of `def`: that of its first [`Verdaux`]; `None` when `vd_cnt` is 0.
    ///
    /// # Errors
    ///
    /// The error of reading that entry, then those of [`VerdefTable::string`].
    pub fn name(&self, def: &Verdef) -> Result<Option<&'a [u8]>, Error> {
        self.aux(def)
            .next()
            .map(|a| a.and_then(|a| self.string(a.name)))
            .transpose()
    }
}

/// The `.gnu.version_r` section.
#[derive(Debug, Clone)]
pub struct VerneedTable<'a>(Section<'a>);

impl<'a> VerneedTable<'a> {
    /// The section index.
    #[must_use]
    pub const fn section(&self) -> u64 {
        self.0.index
    }

    /// The section header.
    #[must_use]
    pub const fn header(&self) -> &SectionHeader {
        &self.0.header
    }

    /// The requirements, one per file, following `vn_next`.
    #[must_use]
    pub fn iter(&self) -> Chain<'a, Verneed> {
        self.0.chain(self.0.first(), self.0.cap)
    }

    /// The versions required by `need`, following `vna_next`. None when `vn_cnt` is 0.
    #[must_use]
    pub fn aux(&self, need: &Verneed) -> Chain<'a, Vernaux> {
        self.aux_capped(need, self.0.cap)
    }

    fn aux_capped(&self, need: &Verneed, cap: u64) -> Chain<'a, Vernaux> {
        let start = (need.cnt != 0).then(|| need.offset.saturating_add(u64::from(need.aux)));
        self.0.chain(start, cap)
    }

    /// The string at `offset` of the linked string table (`vn_file`, `vna_name`).
    ///
    /// # Errors
    ///
    /// As [`VerdefTable::string`].
    pub fn string(&self, offset: u32) -> Result<&'a [u8], Error> {
        self.0.string(offset)
    }
}

impl<'a> IntoIterator for &VerdefTable<'a> {
    type Item = Result<Verdef, Error>;
    type IntoIter = Chain<'a, Verdef>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &VerneedTable<'a> {
    type Item = Result<Verneed, Error>;
    type IntoIter = Chain<'a, Verneed>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// What a dynamic symbol's version index refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum VersionRef<'a> {
    /// Index 0: the symbol is local to the object.
    Local,
    /// Index 1: global, with the base version.
    Global,
    #[non_exhaustive]
    /// A version this file defines.
    Defined {
        /// The version's name; `None` when the definition has no name entry.
        name: Option<&'a [u8]>,
        /// `vd_flags`.
        flags: u16,
    },
    #[non_exhaustive]
    /// A version this file requires from another.
    Needed {
        /// The version's name.
        name: &'a [u8],
        /// The file it is required from.
        file: &'a [u8],
        /// `vna_flags`.
        flags: u16,
    },
    /// A raw entry of [`VER_NDX_LORESERVE`] or above. The hidden bit is part of the comparison, so a hidden symbol
    /// whose index is 0x7f00 or more reads as this too.
    Reserved,
    /// No definition and no requirement has this index.
    Unknown,
}

/// The version of one dynamic symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct SymbolVersion<'a> {
    /// The `versym` entry as it stands.
    pub raw: u16,
    /// What its index refers to.
    pub version: VersionRef<'a>,
}

impl SymbolVersion<'_> {
    /// The index: the entry without the hidden bit.
    #[must_use]
    pub const fn index(&self) -> u16 {
        self.raw & VERSYM_INDEX
    }

    /// Whether bit 15 is set.
    #[must_use]
    pub const fn is_hidden(&self) -> bool {
        self.raw & VERSYM_HIDDEN != 0
    }
}

#[derive(Debug, Clone, Copy)]
enum Slot {
    Defined { name: Option<u32>, flags: u16 },
    Needed { name: u32, file: u32, flags: u16 },
}

/// Version index to entry, at most one slot per 15-bit index, and the first reason the walk was cut short.
#[derive(Debug, Clone)]
struct Slots {
    map: BTreeMap<u16, Slot>,
    error: Option<Error>,
}

/// The versions of the dynamic symbols. The first lookup of an index above 1 walks the definitions and requirements
/// once (at most `Limits::max_version_entries` entries together) and keeps one small slot per distinct index, so
/// later lookups do not walk. A definition wins over a requirement with the same index, and the first of each wins.
#[derive(Debug, Clone)]
pub struct SymbolVersions<'a> {
    versym: Versym<'a>,
    defs: Result<Option<VerdefTable<'a>>, Error>,
    needs: Result<Option<VerneedTable<'a>>, Error>,
    cap: u64,
    slots: OnceLock<Slots>,
}

impl<'a> SymbolVersions<'a> {
    /// The `.gnu.version` section.
    #[must_use]
    pub const fn versym(&self) -> &Versym<'a> {
        &self.versym
    }

    /// The version of dynamic symbol `index`; `Ok(None)` past the last `versym` entry.
    ///
    /// # Errors
    ///
    /// For an index no readable entry has: the first error of the walk, if there was one. For an index that has an
    /// entry: the errors of [`VerdefTable::string`].
    pub fn get(&self, index: u64) -> Result<Option<SymbolVersion<'a>>, Error> {
        let Some(raw) = self.versym.get(index) else {
            return Ok(None);
        };
        let version = self.resolve(raw)?;
        Ok(Some(SymbolVersion { raw, version }))
    }

    fn resolve(&self, raw: u16) -> Result<VersionRef<'a>, Error> {
        if raw >= VER_NDX_LORESERVE {
            return Ok(VersionRef::Reserved);
        }
        match raw & VERSYM_INDEX {
            VER_NDX_LOCAL => return Ok(VersionRef::Local),
            VER_NDX_GLOBAL => return Ok(VersionRef::Global),
            _ => {}
        }
        let slots = self.slots.get_or_init(|| self.walk());
        let unknown = || slots.error.clone().map_or(Ok(VersionRef::Unknown), Err);
        match slots.map.get(&(raw & VERSYM_INDEX)) {
            Some(&Slot::Defined { name, flags }) => match &self.defs {
                Ok(Some(t)) => Ok(VersionRef::Defined {
                    name: name.map(|n| t.string(n)).transpose()?,
                    flags,
                }),
                _ => unknown(),
            },
            Some(&Slot::Needed { name, file, flags }) => match &self.needs {
                Ok(Some(t)) => Ok(VersionRef::Needed {
                    name: t.string(name)?,
                    file: t.string(file)?,
                    flags,
                }),
                _ => unknown(),
            },
            None => unknown(),
        }
    }

    fn walk(&self) -> Slots {
        let mut slots = Slots {
            map: BTreeMap::new(),
            error: None,
        };
        let mut left = self.cap;
        let defs = match &self.defs {
            Ok(Some(t)) => walk_defs(t, &mut left, &mut slots.map),
            Ok(None) => Ok(()),
            Err(e) => Err(e.clone()),
        };
        let needs = match &self.needs {
            Ok(Some(t)) => walk_needs(t, &mut left, &mut slots.map),
            Ok(None) => Ok(()),
            Err(e) => Err(e.clone()),
        };
        slots.error = defs.and(needs).err();
        slots
    }
}

/// Takes one entry out of the budget shared by the walks of one pass.
fn spend(left: &mut u64, cap_hit: u64) -> Result<(), Error> {
    *left = left.checked_sub(1).ok_or(Error::TooMany {
        what: "version entries",
        count: cap_hit.saturating_add(1),
        cap: cap_hit,
    })?;
    Ok(())
}

fn walk_defs(
    t: &VerdefTable<'_>,
    left: &mut u64,
    map: &mut BTreeMap<u16, Slot>,
) -> Result<(), Error> {
    for def in t {
        let def = def?;
        spend(left, t.0.cap)?;
        // Only the first name is needed, so the name chain is not walked.
        let name = t.aux(&def).next().transpose()?.map(|a| a.name);
        map.entry(def.ndx & VERSYM_INDEX).or_insert(Slot::Defined {
            name,
            flags: def.flags,
        });
    }
    Ok(())
}

fn walk_needs(
    t: &VerneedTable<'_>,
    left: &mut u64,
    map: &mut BTreeMap<u16, Slot>,
) -> Result<(), Error> {
    for need in t {
        let need = need?;
        spend(left, t.0.cap)?;
        for aux in t.aux(&need) {
            let aux = aux?;
            spend(left, t.0.cap)?;
            map.entry(aux.other & VERSYM_INDEX).or_insert(Slot::Needed {
                name: aux.name,
                file: need.file,
                flags: aux.flags,
            });
        }
    }
    Ok(())
}

/// One bit per 15-bit version index.
struct IndexSet([u64; 512]);

impl IndexSet {
    fn insert(&mut self, i: u16) {
        let i = usize::from(i & VERSYM_INDEX);
        self.0[i / 64] |= 1 << (i % 64);
    }

    fn contains(&self, i: u16) -> bool {
        let i = usize::from(i & VERSYM_INDEX);
        self.0[i / 64] & (1 << (i % 64)) != 0
    }
}

/// What a checking walk of one section found.
struct Checked {
    /// Entries in the top-level chain; `None` when a walk did not finish.
    count: Option<u64>,
    /// The first entry whose name chain is not as long as its count field: (offset, count field, length).
    aux_count: Option<(u64, u16, u64)>,
}

/// Walks a top-level chain and every name chain, taking each entry from `left`.
fn check_chain<'a, E: ChainEntry, A: ChainEntry>(
    top: Chain<'a, E>,
    cap: u64,
    left: &mut u64,
    mut aux: impl FnMut(&E) -> (u64, u16, Chain<'a, A>),
    mut seen: impl FnMut(&E, Option<&A>),
) -> Checked {
    let mut out = Checked {
        count: None,
        aux_count: None,
    };
    let mut count = 0u64;
    for e in top {
        let Ok(e) = e else { return out };
        if spend(left, cap).is_err() {
            return out;
        }
        count += 1;
        seen(&e, None);
        let (offset, cnt, names) = aux(&e);
        let mut n = 0u64;
        for a in names {
            let Ok(a) = a else { return out };
            if spend(left, cap).is_err() {
                return out;
            }
            n += 1;
            seen(&e, Some(&a));
        }
        if n != u64::from(cnt) && out.aux_count.is_none() {
            out.aux_count = Some((offset, cnt, n));
        }
    }
    out.count = Some(count);
    out
}

impl<'a> Elf<'a> {
    /// The first section of type `sh_type` and its index.
    fn version_header(&self, sh_type: u32) -> Result<Option<(u64, SectionHeader)>, Error> {
        Ok(self.sections_of_type(sh_type)?.next())
    }

    fn version_section(&self, sh_type: u32) -> Result<Option<Section<'a>>, Error> {
        let Some((index, header)) = self.version_header(sh_type)? else {
            return Ok(None);
        };
        // `linked_section` knows the gABI's types only; the GNU text makes `sh_link` the string table.
        let strtab = if header.link == 0 {
            Err(Error::MissingSection {
                what: "version string table",
            })
        } else {
            self.string_table_bytes(u64::from(header.link))
        };
        Ok(Some(Section {
            index,
            header,
            bytes: self.section_bytes(&header)?,
            data: self.header.ident.data,
            strtab,
            strtab_end: OnceLock::new(),
            cap: self.limits.max_version_entries,
            max_name_len: self.limits.max_name_len,
        }))
    }

    /// The first `SHT_GNU_versym` section, if any.
    ///
    /// # Errors
    ///
    /// The errors of [`Elf::section_headers`], and [`Error::OutOfBounds`] for the section's bytes.
    pub fn versym(&self) -> Result<Option<Versym<'a>>, Error> {
        let Some((section, header)) = self.version_header(SHT_GNU_VERSYM)? else {
            return Ok(None);
        };
        Ok(Some(Versym {
            section,
            bytes: self.section_bytes(&header)?,
            data: self.header.ident.data,
        }))
    }

    /// The first `SHT_GNU_verdef` section, if any. Problems of its string table are reported when a name is asked for.
    ///
    /// # Errors
    ///
    /// As [`Elf::versym`].
    pub fn version_definitions(&self) -> Result<Option<VerdefTable<'a>>, Error> {
        Ok(self.version_section(SHT_GNU_VERDEF)?.map(VerdefTable))
    }

    /// The first `SHT_GNU_verneed` section, if any.
    ///
    /// # Errors
    ///
    /// As [`Elf::versym`].
    pub fn version_needs(&self) -> Result<Option<VerneedTable<'a>>, Error> {
        Ok(self.version_section(SHT_GNU_VERNEED)?.map(VerneedTable))
    }

    /// The versions of the dynamic symbols; `Ok(None)` when there is no `SHT_GNU_versym` section. A definition or
    /// requirement section that cannot be read is reported by [`SymbolVersions::get`] when an index needs it.
    ///
    /// # Errors
    ///
    /// As [`Elf::versym`].
    pub fn symbol_versions(&self) -> Result<Option<SymbolVersions<'a>>, Error> {
        let Some(versym) = self.versym()? else {
            return Ok(None);
        };
        Ok(Some(SymbolVersions {
            versym,
            defs: self.version_definitions(),
            needs: self.version_needs(),
            cap: self.limits.max_version_entries,
            slots: OnceLock::new(),
        }))
    }

    /// The rules of the GNU text the first section of each version type does not follow:
    ///
    /// * all three have `SHF_ALLOC`;
    /// * the definition and requirement sections link to a `SHT_STRTAB`;
    /// * `versym` has as many entries as the first `SHT_DYNSYM`;
    /// * `DT_VERDEFNUM` and `DT_VERNEEDNUM`, when present, give the number of entries of their chain;
    /// * `vd_cnt` and `vn_cnt` give the length of each name chain;
    /// * every `versym` index above 1 is that of a definition or a requirement (the first offender only; not checked
    ///   when a chain cannot be walked).
    ///
    /// Per-entry rules report the first offender only. A section header table, version section or linked string table
    /// that cannot be read is reported too, so an empty list never means unread. Both chains are walked from one
    /// `Limits::max_version_entries` budget, as [`SymbolVersions::get`] walks them.
    #[must_use]
    pub fn version_violations(&self) -> Vec<Violation> {
        if self.section_headers().is_err() {
            return vec![Violation::SectionHeaderTableUnreadable];
        }
        let mut v = Vec::new();
        let dynamic = self.dynamic().ok().flatten();
        let cap = self.limits.max_version_entries;
        let mut known = IndexSet([0; 512]);
        let mut complete = true;
        let mut left = cap;
        self.version_section_violations(&mut v);
        let mut chains: [Option<(u64, i64, Checked)>; 2] = [None, None];
        match self.version_definitions() {
            Ok(Some(t)) => {
                let checked = check_chain(
                    t.iter(),
                    cap,
                    &mut left,
                    |d| (d.offset, d.cnt, t.aux(d)),
                    |d, a: Option<&Verdaux>| {
                        if a.is_none() {
                            known.insert(d.ndx);
                        }
                    },
                );
                chains[0] = Some((t.section(), DT_VERDEFNUM, checked));
            }
            Ok(None) => {}
            Err(_) => complete = false,
        }
        match self.version_needs() {
            Ok(Some(t)) => {
                let checked = check_chain(
                    t.iter(),
                    cap,
                    &mut left,
                    |n| (n.offset, n.cnt, t.aux(n)),
                    |_, a: Option<&Vernaux>| {
                        if let Some(a) = a {
                            known.insert(a.other);
                        }
                    },
                );
                chains[1] = Some((t.section(), DT_VERNEEDNUM, checked));
            }
            Ok(None) => {}
            Err(_) => complete = false,
        }
        for (section, tag, checked) in chains.into_iter().flatten() {
            if let Some((offset, cnt, got)) = checked.aux_count {
                v.push(Violation::VersionNameCount {
                    section,
                    offset,
                    cnt,
                    got,
                });
            }
            let Some(got) = checked.count else {
                complete = false;
                v.push(Violation::VersionChainUnreadable { section });
                continue;
            };
            if let Some(expected) = dynamic.as_ref().and_then(|d| d.value_of(tag)) {
                if expected != got {
                    v.push(Violation::VersionEntryCount {
                        section,
                        got,
                        expected,
                    });
                }
            }
        }
        self.versym_violations(complete.then_some(&known), &mut v);
        v
    }

    /// The rules about the version sections themselves and their string tables.
    fn version_section_violations(&self, v: &mut Vec<Violation>) {
        let mut unreadable = Vec::new();
        for sh_type in [SHT_GNU_VERDEF, SHT_GNU_VERNEED, SHT_GNU_VERSYM] {
            let Ok(Some((section, sh))) = self.version_header(sh_type) else {
                continue;
            };
            if sh.flags & SHF_ALLOC == 0 {
                v.push(Violation::VersionSectionNotAlloc { section });
            }
            if self.section_bytes(&sh).is_err() {
                unreadable.push(section);
            }
            if sh_type == SHT_GNU_VERSYM {
                continue;
            }
            let linked_strtab = self
                .section_headers()
                .ok()
                .and_then(|s| s.get(u64::from(sh.link)))
                .filter(|s| s.sh_type == SHT_STRTAB);
            if linked_strtab.is_some_and(|s| self.section_bytes(&s).is_err()) {
                unreadable.push(u64::from(sh.link));
            }
            if linked_strtab.is_none() {
                v.push(Violation::VersionLinkNotStringTable {
                    section,
                    link: sh.link,
                });
            }
        }
        unreadable.sort_unstable();
        unreadable.dedup();
        v.extend(
            unreadable
                .into_iter()
                .map(|section| Violation::SectionUnreadable { section }),
        );
    }

    fn versym_violations(&self, known: Option<&IndexSet>, v: &mut Vec<Violation>) {
        let Ok(Some(versym)) = self.versym() else {
            return;
        };
        let section = versym.section();
        let symbols = match self.dynsym() {
            Ok(Some(t)) => Some(t.len()),
            Ok(None) => Some(0),
            // A dynamic symbol table that cannot be read is reported elsewhere.
            Err(_) => self
                .version_header(SHT_DYNSYM)
                .ok()
                .flatten()
                .is_none()
                .then_some(0),
        };
        if let Some(n) = symbols {
            let expected = n.saturating_mul(2);
            let got = versym.bytes.len() as u64;
            if got != expected {
                v.push(Violation::VersymSize {
                    section,
                    got,
                    expected,
                });
            }
        }
        let Some(known) = known else { return };
        let bad = (0u64..).zip(versym.iter()).find(|&(_, raw)| {
            raw < VER_NDX_LORESERVE && raw & VERSYM_INDEX > VER_NDX_GLOBAL && !known.contains(raw)
        });
        if let Some((symbol, raw)) = bad {
            v.push(Violation::VersymUnknownIndex {
                section,
                symbol,
                index: raw & VERSYM_INDEX,
            });
        }
    }
}
