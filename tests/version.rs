//! GNU symbol versioning over hand-built images (both classes, both byte orders), hostile cases, and (gated) every
//! versioned file of a WSL distribution against GNU `readelf`.
//!
//! Structure offsets are written out here from the member types the GNU text prints (Half 2, Word 4), not taken from the
//! crate.

#[allow(dead_code)]
mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Read;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{DATA, Sh, Spec, all_specs};
use elfobjkit::symbol::SHN_ABS;
use elfobjkit::version::{
    DT_VERDEFNUM, DT_VERNEEDNUM, SHT_GNU_VERDEF, SHT_GNU_VERNEED, SHT_GNU_VERSYM, VersionRef,
};
use elfobjkit::{Elf, Error, Limits, Violation};

const STRTAB: &[u8] = b"\0lib.so\0V1\0V2\0libc.so.6\0GLIBC_2\0GLIBC_3\0libm.so.6\0M1\0";

fn tag(t: i64) -> u64 {
    u64::try_from(t).unwrap()
}

fn st(name: &str) -> u64 {
    let n = format!("\0{name}\0");
    let at = STRTAB
        .windows(n.len())
        .position(|w| w == n.as_bytes())
        .unwrap();
    at as u64 + 1
}

/// Section indices of [`Img::build`].
const S_STR: u32 = 1;
const S_SYM: u32 = 2;
const S_VERSYM: u64 = 3;
const S_DEF: u64 = 4;
const S_NEED: u64 = 5;

const VERSYM: [u16; 8] = [0, 1, 2, 0x8003, 4, 5, 6, 1];

/// The parts of one image; a test changes what it needs before building.
#[derive(Clone)]
struct Img {
    spec: Spec,
    strtab: Vec<u8>,
    versym: Vec<u8>,
    verdef: Vec<u8>,
    verneed: Vec<u8>,
    symbols: usize,
    dynamic: Vec<(u64, u64)>,
    flags: u64,
    link: u32,
}

fn words(spec: &Spec, out: &mut Vec<u8>, fields: &[(u64, usize)]) {
    for &(v, n) in fields {
        let at = out.len();
        out.resize(at + n, 0);
        spec.put(out, at, v, n);
    }
}

/// `vd_version, vd_flags, vd_ndx, vd_cnt, vd_hash, vd_aux, vd_next`.
fn verdef(spec: &Spec, out: &mut Vec<u8>, flags: u64, ndx: u64, cnt: u64, next: u64) {
    words(
        spec,
        out,
        &[
            (1, 2),
            (flags, 2),
            (ndx, 2),
            (cnt, 2),
            (0x1234, 4),
            (20, 4),
            (next, 4),
        ],
    );
}

fn verdaux(spec: &Spec, out: &mut Vec<u8>, name: u64, next: u64) {
    words(spec, out, &[(name, 4), (next, 4)]);
}

fn verneed(spec: &Spec, out: &mut Vec<u8>, cnt: u64, file: u64, next: u64) {
    words(
        spec,
        out,
        &[(1, 2), (cnt, 2), (file, 4), (16, 4), (next, 4)],
    );
}

fn vernaux(spec: &Spec, out: &mut Vec<u8>, flags: u64, other: u64, name: u64, next: u64) {
    words(
        spec,
        out,
        &[(0x5678, 4), (flags, 2), (other, 2), (name, 4), (next, 4)],
    );
}

impl Img {
    fn new(spec: &Spec) -> Self {
        // Definitions at 0 (base), 28 (V1) and 56 (V2, with a parent).
        let mut d = Vec::new();
        verdef(spec, &mut d, 1, 1, 1, 28);
        verdaux(spec, &mut d, st("lib.so"), 0);
        verdef(spec, &mut d, 0, 2, 1, 28);
        verdaux(spec, &mut d, st("V1"), 0);
        verdef(spec, &mut d, 2, 3, 2, 0);
        verdaux(spec, &mut d, st("V2"), 8);
        verdaux(spec, &mut d, st("V1"), 0);
        // Requirements at 0 (two versions of libc) and 48 (one of libm).
        let mut n = Vec::new();
        verneed(spec, &mut n, 2, st("libc.so.6"), 48);
        vernaux(spec, &mut n, 0, 4, st("GLIBC_2"), 16);
        vernaux(spec, &mut n, 2, 0x8005, st("GLIBC_3"), 0);
        verneed(spec, &mut n, 1, st("libm.so.6"), 0);
        vernaux(spec, &mut n, 0, 6, st("M1"), 0);
        let mut versym = Vec::new();
        for v in VERSYM {
            words(spec, &mut versym, &[(u64::from(v), 2)]);
        }
        Self {
            spec: spec.clone(),
            strtab: STRTAB.to_vec(),
            versym,
            verdef: d,
            verneed: n,
            symbols: VERSYM.len(),
            dynamic: vec![(tag(DT_VERDEFNUM), 3), (tag(DT_VERNEEDNUM), 2)],
            flags: 2,
            link: S_STR,
        }
    }

    fn build(&self) -> Vec<u8> {
        let s = &self.spec;
        let symsize = if s.is32() { 16 } else { 24 };
        let word = if s.is32() { 4 } else { 8 };
        let mut dynamic = Vec::new();
        for &(tag, val) in self.dynamic.iter().chain([&(0, 0)]) {
            words(s, &mut dynamic, &[(tag, word), (val, word)]);
        }
        let symbols = vec![0u8; self.symbols * symsize];
        let parts: [(u32, &[u8], u32); 6] = [
            (3, &self.strtab, 0),
            (11, &symbols, S_STR),
            (SHT_GNU_VERSYM, &self.versym, S_SYM),
            (SHT_GNU_VERDEF, &self.verdef, self.link),
            (SHT_GNU_VERNEED, &self.verneed, self.link),
            (6, &dynamic, S_STR),
        ];
        let mut shs = vec![Sh::default()];
        let mut body = Vec::new();
        for (sh_type, bytes, link) in parts {
            let version = sh_type >= SHT_GNU_VERDEF;
            shs.push(Sh {
                sh_type,
                flags: if version { self.flags } else { 2 },
                offset: (DATA + body.len()) as u64,
                size: bytes.len() as u64,
                link,
                entsize: if sh_type == 11 { symsize as u64 } else { 0 },
                ..Sh::default()
            });
            body.extend_from_slice(bytes);
            body.resize(body.len().next_multiple_of(8), 0);
        }
        let mut img = s.build(&[], &shs, DATA + body.len());
        img[DATA..DATA + body.len()].copy_from_slice(&body);
        img
    }

    /// Writes `n` bytes of `val` at `at` of a section's bytes.
    fn patch(spec: &Spec, bytes: &mut [u8], at: usize, val: u64, n: usize) {
        spec.put(bytes, at, val, n);
    }
}

/// A `VersionRef` as (kind, name, file, flags): its variants are non-exhaustive, so a test cannot build one.
type View<'a> = (&'static str, Option<&'a [u8]>, Option<&'a [u8]>, u16);

fn view(v: VersionRef<'_>) -> View<'_> {
    match v {
        VersionRef::Local => ("local", None, None, 0),
        VersionRef::Global => ("global", None, None, 0),
        VersionRef::Defined { name, flags, .. } => ("defined", name, None, flags),
        VersionRef::Needed {
            name, file, flags, ..
        } => ("needed", Some(name), Some(file), flags),
        VersionRef::Reserved => ("reserved", None, None, 0),
        VersionRef::Unknown => ("unknown", None, None, 0),
        _ => ("new", None, None, 0),
    }
}

fn defined(name: &'static str, flags: u16) -> View<'static> {
    ("defined", Some(name.as_bytes()), None, flags)
}

fn needed(name: &'static str, file: &'static str, flags: u16) -> View<'static> {
    (
        "needed",
        Some(name.as_bytes()),
        Some(file.as_bytes()),
        flags,
    )
}

#[test]
fn symbols_resolve_in_every_class_and_order() {
    for spec in all_specs() {
        let img = Img::new(&spec).build();
        let elf = Elf::parse(&img).unwrap();
        let v = elf.symbol_versions().unwrap().unwrap();
        let want = [
            (false, view(VersionRef::Local)),
            (false, view(VersionRef::Global)),
            (false, defined("V1", 0)),
            (true, defined("V2", 2)),
            (false, needed("GLIBC_2", "libc.so.6", 0)),
            (false, needed("GLIBC_3", "libc.so.6", 2)),
            (false, needed("M1", "libm.so.6", 0)),
            (false, view(VersionRef::Global)),
        ];
        assert_eq!(v.versym().len(), 8);
        assert_eq!(v.versym().section(), S_VERSYM);
        assert_eq!(v.versym().iter().collect::<Vec<_>>(), VERSYM);
        for (i, (hidden, version)) in (0u64..).zip(want) {
            let got = v.get(i).unwrap().unwrap();
            assert_eq!(
                (got.is_hidden(), view(got.version)),
                (hidden, version),
                "{i}"
            );
            assert_eq!(got.index(), VERSYM[usize::try_from(i).unwrap()] & 0x7fff);
        }
        assert_eq!(v.get(8).unwrap(), None);
        assert_eq!(v.get(u64::MAX).unwrap(), None);
        assert_eq!(elf.version_violations(), []);
    }
}

#[test]
fn tables_list_every_entry_and_name() {
    for spec in all_specs() {
        let img = Img::new(&spec).build();
        let elf = Elf::parse(&img).unwrap();
        let defs = elf.version_definitions().unwrap().unwrap();
        assert_eq!(defs.section(), S_DEF);
        let got: Vec<_> = defs
            .iter()
            .map(|d| {
                let d = d.unwrap();
                let names: Vec<_> = defs
                    .aux(&d)
                    .map(|a| defs.string(a.unwrap().name).unwrap())
                    .collect();
                (d.offset, d.ndx, d.flags, d.cnt, d.hash, d.version, names)
            })
            .collect();
        let n = |s: &'static str| s.as_bytes();
        assert_eq!(
            got,
            [
                (0, 1, 1, 1, 0x1234, 1, vec![n("lib.so")]),
                (28, 2, 0, 1, 0x1234, 1, vec![n("V1")]),
                (56, 3, 2, 2, 0x1234, 1, vec![n("V2"), n("V1")]),
            ]
        );
        let needs = elf.version_needs().unwrap().unwrap();
        assert_eq!(needs.section(), S_NEED);
        let got: Vec<_> = needs
            .iter()
            .flat_map(|e| {
                let e = e.unwrap();
                needs
                    .aux(&e)
                    .map(|a| {
                        let a = a.unwrap();
                        let file = needs.string(e.file).unwrap();
                        (
                            file,
                            a.offset,
                            a.other,
                            a.flags,
                            a.hash,
                            needs.string(a.name).unwrap(),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(
            got,
            [
                (n("libc.so.6"), 16, 4, 0, 0x5678, n("GLIBC_2")),
                (n("libc.so.6"), 32, 0x8005, 2, 0x5678, n("GLIBC_3")),
                (n("libm.so.6"), 64, 6, 0, 0x5678, n("M1")),
            ]
        );
    }
}

#[test]
fn a_file_without_version_sections_has_none() {
    let img = Spec::elf64().build(&[], &[Sh::default()], DATA);
    let elf = Elf::parse(&img).unwrap();
    assert!(elf.versym().unwrap().is_none());
    assert!(elf.version_definitions().unwrap().is_none());
    assert!(elf.version_needs().unwrap().is_none());
    assert!(elf.symbol_versions().unwrap().is_none());
    assert_eq!(elf.version_violations(), []);
}

/// The items of the definition walk: offsets, then the error.
fn walk_defs(img: &[u8], limits: &Limits) -> Vec<Result<u64, Error>> {
    let elf = Elf::parse_with(img, limits).unwrap();
    let defs = elf.version_definitions().unwrap().unwrap();
    defs.iter()
        .take(1000)
        .map(|d| d.map(|d| d.offset))
        .collect()
}

fn outside(what: &'static str, offset: u64, size: usize) -> Error {
    Error::VersionEntryOutside {
        what,
        offset,
        size: size as u64,
    }
}

#[test]
fn links_that_leave_the_section_or_do_not_advance_end_the_walk() {
    for spec in all_specs() {
        let good = Img::new(&spec);
        let size = good.verdef.len();
        let limits = Limits::default();
        // Forward out of the section, and a "negative" offset (large unsigned).
        for next in [10_000u64, 0xffff_fff0] {
            let mut i = good.clone();
            Img::patch(&spec, &mut i.verdef, 28 + 16, next, 4);
            assert_eq!(
                walk_defs(&i.build(), &limits),
                [
                    Ok(0),
                    Ok(28),
                    Err(outside("version definition", 28 + next, size))
                ]
            );
        }
        // A link into the entry itself would revisit bytes.
        for next in [1u64, 19] {
            let mut i = good.clone();
            Img::patch(&spec, &mut i.verdef, 16, next, 4);
            assert_eq!(
                walk_defs(&i.build(), &limits),
                [
                    Ok(0),
                    Err(Error::VersionLinkShort {
                        what: "version definition",
                        offset: 0,
                        link: u32::try_from(next).unwrap(),
                    })
                ]
            );
        }
        // The last entry cut in the middle.
        let mut i = good.clone();
        i.verdef.truncate(56 + 19);
        assert_eq!(
            walk_defs(&i.build(), &limits),
            [Ok(0), Ok(28), Err(outside("version definition", 56, 75))]
        );
        // The name chains, and both requirement chains.
        let mut i = good.clone();
        Img::patch(&spec, &mut i.verdef, 76 + 4, 7, 4);
        Img::patch(&spec, &mut i.verneed, 16 + 12, 15, 4);
        Img::patch(&spec, &mut i.verneed, 12, 4000, 4);
        let img = i.build();
        let elf = Elf::parse(&img).unwrap();
        let defs = elf.version_definitions().unwrap().unwrap();
        let last = defs.iter().last().unwrap().unwrap();
        let names: Vec<_> = defs.aux(&last).map(|a| a.map(|a| a.offset)).collect();
        assert_eq!(
            names,
            [
                Ok(76),
                Err(Error::VersionLinkShort {
                    what: "version definition name",
                    offset: 76,
                    link: 7
                })
            ]
        );
        let needs = elf.version_needs().unwrap().unwrap();
        let tops: Vec<_> = needs.iter().map(|n| n.map(|n| n.offset)).collect();
        assert_eq!(
            tops,
            [
                Ok(0),
                Err(outside("version requirement", 4000, i.verneed.len()))
            ]
        );
        let first = needs.iter().next().unwrap().unwrap();
        let aux: Vec<_> = needs.aux(&first).map(|a| a.map(|a| a.offset)).collect();
        assert_eq!(
            aux,
            [
                Ok(16),
                Err(Error::VersionLinkShort {
                    what: "required version",
                    offset: 16,
                    link: 15
                })
            ]
        );
        let v = elf.version_violations();
        assert!(v.contains(&Violation::VersionChainUnreadable { section: S_DEF }));
        assert!(v.contains(&Violation::VersionChainUnreadable { section: S_NEED }));
    }
}

#[test]
fn a_damaged_chain_keeps_what_it_read_and_reports_the_rest() {
    let spec = Spec::elf64();
    let mut i = Img::new(&spec);
    // The walk of the definitions stops after V1: index 3 is lost, index 9 never existed.
    Img::patch(&spec, &mut i.verdef, 28 + 16, 10_000, 4);
    Img::patch(&spec, &mut i.versym, 14, 9, 2);
    let img = i.build();
    let elf = Elf::parse(&img).unwrap();
    let v = elf.symbol_versions().unwrap().unwrap();
    assert_eq!(view(v.get(2).unwrap().unwrap().version), defined("V1", 0));
    assert_eq!(
        view(v.get(6).unwrap().unwrap().version),
        needed("M1", "libm.so.6", 0)
    );
    let e = outside("version definition", 10_028, i.verdef.len());
    assert_eq!(v.get(3), Err(e.clone()));
    assert_eq!(v.get(7), Err(e));
}

#[test]
fn unknown_and_reserved_indices_are_values() {
    let spec = Spec::elf32().msb();
    let mut i = Img::new(&spec);
    Img::patch(&spec, &mut i.versym, 4, 9, 2);
    Img::patch(&spec, &mut i.versym, 6, 0xff01, 2);
    Img::patch(&spec, &mut i.versym, 8, 0x8009, 2);
    let img = i.build();
    let elf = Elf::parse(&img).unwrap();
    let v = elf.symbol_versions().unwrap().unwrap();
    assert_eq!(v.get(2).unwrap().unwrap().version, VersionRef::Unknown);
    assert_eq!(v.get(3).unwrap().unwrap().version, VersionRef::Reserved);
    assert_eq!(
        elf.version_violations(),
        [Violation::VersymUnknownIndex {
            section: S_VERSYM,
            symbol: 2,
            index: 9
        }]
    );
}

#[test]
fn the_entry_cap_bounds_every_walk() {
    let spec = Spec::elf64();
    let img = Img::new(&spec).build();
    let low = |n| {
        let mut limits = Limits::default();
        limits.max_version_entries = n;
        limits
    };
    let over = |n: u64| Error::TooMany {
        what: "version entries",
        count: n + 1,
        cap: n,
    };
    assert_eq!(walk_defs(&img, &low(2)), [Ok(0), Ok(28), Err(over(2))]);
    assert_eq!(walk_defs(&img, &low(3)).len(), 3);
    // Three definitions, two requirements and three required versions: eight entries from one budget.
    let limits = low(7);
    let elf = Elf::parse_with(&img, &limits).unwrap();
    let v = elf.symbol_versions().unwrap().unwrap();
    assert_eq!(
        view(v.get(5).unwrap().unwrap().version),
        needed("GLIBC_3", "libc.so.6", 2)
    );
    assert_eq!(v.get(6), Err(over(7)));
    let limits = low(8);
    let elf = Elf::parse_with(&img, &limits).unwrap();
    assert!(elf.symbol_versions().unwrap().unwrap().get(6).is_ok());
    // A violations pass counts definitions with their names (7) and requirements with theirs (5) from one budget,
    // so it is clean only when the lookup fits too.
    let elf = Elf::parse_with(&img, &low(12)).unwrap();
    assert_eq!(elf.version_violations(), []);
    let elf = Elf::parse_with(&img, &low(7)).unwrap();
    assert_eq!(
        elf.version_violations(),
        [Violation::VersionChainUnreadable { section: S_NEED }]
    );
    let elf = Elf::parse_with(&img, &low(6)).unwrap();
    assert_eq!(
        elf.version_violations(),
        [
            Violation::VersionChainUnreadable { section: S_DEF },
            Violation::VersionChainUnreadable { section: S_NEED },
        ]
    );
}

#[test]
fn many_definitions_over_one_name_chain_stay_within_the_cap() {
    let spec = Spec::elf64();
    let mut i = Img::new(&spec);
    let (defs, names) = (4000u64, 4000u64);
    let mut d = Vec::new();
    for k in 0..defs {
        // Every definition's name chain is the same long one after the last definition.
        let aux = (defs - k) * 20;
        words(
            &spec,
            &mut d,
            &[
                (1, 2),
                (0, 2),
                (2, 2),
                (1, 2),
                (0, 4),
                (aux, 4),
                (if k + 1 == defs { 0 } else { 20 }, 4),
            ],
        );
    }
    for k in 0..names {
        verdaux(&spec, &mut d, st("V1"), if k + 1 == names { 0 } else { 8 });
    }
    i.verdef = d;
    let img = i.build();
    let elf = Elf::parse(&img).unwrap();
    // 16 million entries without the shared budget.
    let start = std::time::Instant::now();
    let v = elf.version_violations();
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    assert!(v.contains(&Violation::VersionChainUnreadable { section: S_DEF }));
}

#[test]
fn names_need_a_string_table_and_a_name_entry() {
    let spec = Spec::elf64();
    // `sh_link` names the dynamic symbol table.
    let mut i = Img::new(&spec);
    i.link = S_SYM;
    let img = i.build();
    let elf = Elf::parse(&img).unwrap();
    let v = elf.symbol_versions().unwrap().unwrap();
    assert_eq!(v.get(2), Err(Error::NotStringTable { sh_type: 11 }));
    assert_eq!(v.get(4), Err(Error::NotStringTable { sh_type: 11 }));
    assert_eq!(v.get(1).unwrap().unwrap().version, VersionRef::Global);
    assert_eq!(
        elf.version_violations(),
        [S_DEF, S_NEED].map(|section| Violation::VersionLinkNotStringTable {
            section,
            link: S_SYM
        })
    );
    // A name outside the table.
    let mut i = Img::new(&spec);
    Img::patch(&spec, &mut i.verdef, 48, 9999, 4);
    let img = i.build();
    let elf = Elf::parse(&img).unwrap();
    let v = elf.symbol_versions().unwrap().unwrap();
    assert!(matches!(
        v.get(2),
        Err(Error::BadStringIndex { index: 9999, .. })
    ));
    // `vd_cnt` 0: no name entry, whatever follows.
    let mut i = Img::new(&spec);
    Img::patch(&spec, &mut i.verdef, 28 + 6, 0, 2);
    let img = i.build();
    let elf = Elf::parse(&img).unwrap();
    let v = elf.symbol_versions().unwrap().unwrap();
    assert_eq!(
        view(v.get(2).unwrap().unwrap().version),
        ("defined", None, None, 0)
    );
    let defs = elf.version_definitions().unwrap().unwrap();
    let d = defs.iter().nth(1).unwrap().unwrap();
    assert_eq!(defs.name(&d), Ok(None));
    assert_eq!(defs.aux(&d).count(), 0);
}

#[test]
fn each_stated_rule_is_reported() {
    let spec = Spec::elf32();
    let violations = |i: &Img| Elf::parse(&i.build()).unwrap().version_violations();
    let mut i = Img::new(&spec);
    i.flags = 0;
    assert_eq!(
        violations(&i),
        [S_DEF, S_NEED, S_VERSYM].map(|section| Violation::VersionSectionNotAlloc { section })
    );
    // One entry short, one too many, and half an entry too many.
    for (len, symbols) in [(14, 8), (16, 7), (17, 8)] {
        let mut i = Img::new(&spec);
        i.versym.resize(len, 0);
        i.symbols = symbols;
        assert_eq!(
            violations(&i),
            [Violation::VersymSize {
                section: S_VERSYM,
                got: len as u64,
                expected: symbols as u64 * 2
            }]
        );
    }
    let mut i = Img::new(&spec);
    i.dynamic = vec![(tag(DT_VERDEFNUM), 4), (tag(DT_VERNEEDNUM), 1)];
    assert_eq!(
        violations(&i),
        [
            Violation::VersionEntryCount {
                section: S_DEF,
                got: 3,
                expected: 4
            },
            Violation::VersionEntryCount {
                section: S_NEED,
                got: 2,
                expected: 1
            }
        ]
    );
    // Without the tags there is nothing to compare with.
    i.dynamic.clear();
    assert_eq!(violations(&i), []);
    let mut i = Img::new(&spec);
    Img::patch(&spec, &mut i.verdef, 56 + 6, 3, 2);
    Img::patch(&spec, &mut i.verneed, 48 + 2, 2, 2);
    assert_eq!(
        violations(&i),
        [
            Violation::VersionNameCount {
                section: S_DEF,
                offset: 56,
                cnt: 3,
                got: 2
            },
            Violation::VersionNameCount {
                section: S_NEED,
                offset: 48,
                cnt: 2,
                got: 1
            }
        ]
    );
}

#[test]
fn every_byte_damaged_and_every_prefix_end_without_panic() {
    for spec in all_specs() {
        let img = Img::new(&spec).build();
        let limits = {
            let mut limits = Limits::default();
            limits.max_version_entries = 64;
            limits
        };
        let run = |img: &[u8]| {
            let Ok(elf) = Elf::parse_with(img, &limits) else {
                return;
            };
            let _ = elf.version_violations();
            if let Ok(Some(v)) = elf.symbol_versions() {
                for i in 0..10 {
                    let _ = v.get(i);
                }
            }
            if let Ok(Some(t)) = elf.version_definitions() {
                for d in t.iter().flatten() {
                    let _ = (t.name(&d), t.aux(&d).count());
                }
            }
            if let Ok(Some(t)) = elf.version_needs() {
                for n in t.iter().flatten() {
                    let _ = (t.string(n.file), t.aux(&n).count());
                }
            }
        };
        for at in 0..img.len() {
            for byte in [0, 1, 7, 0x7f, 0x80, 0xff] {
                let mut m = img.clone();
                m[at] = byte;
                run(&m);
            }
        }
        for len in 0..img.len() {
            run(&img[..len]);
        }
    }
}

// ---------------------------------------------------------------- real files

fn wsl(distro: &str, args: &[&str]) -> String {
    let out = Command::new("wsl")
        .args(["-d", distro, "--exec", "env", "LC_ALL=C.UTF-8"])
        .args(args)
        .output()
        .expect("run wsl");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn read_chunked(path: &str) -> std::io::Result<Vec<u8>> {
    let mut f = std::fs::File::open(path)?;
    let mut out = Vec::new();
    let mut buf = vec![0u8; 8 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(out);
        }
        out.extend_from_slice(&buf[..n]);
    }
}

/// Executables and shared objects (relocatable files have no dynamic symbol table).
fn linked_files(distro: &str, root: &str) -> Vec<String> {
    let script = "find \"$1\" -path '*/wsl/drivers' -prune -o -type f -readable -print0 2>/dev/null | xargs -0 -n500 readelf -h 2>/dev/null";
    let text = wsl(distro, &["sh", "-c", script, "sh", root]);
    let mut path = "";
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("File: ") {
            path = p;
        } else if let Some((k, v)) = line.trim().split_once(':') {
            let v = v.trim();
            if k == "Type"
                && (v.starts_with("DYN") || v.starts_with("EXEC"))
                && !(path.ends_with(')') && path.contains(".a("))
            {
                out.push(path.to_owned());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[derive(Default, Debug)]
struct Count {
    files: u64,
    versioned_files: u64,
    symbols: u64,
    at: u64,
    at_at: u64,
    hidden_definitions: u64,
    definitions: u64,
    definition_names: u64,
    requirement_files: u64,
    requirements: u64,
    /// The one presentation difference: `readelf` prints no suffix on the absolute symbol that names a version itself.
    version_name_symbols: u64,
    /// Index 1 with the hidden bit, which `readelf` prints as a bare `@`.
    hidden_base_symbols: u64,
}

/// What `readelf -V` lists, one line per entry, and the same rendered from the crate.
fn readelf_tables(listing: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in listing.lines() {
        if line.starts_with("Version definition section")
            || line.starts_with("Version needs section")
        {
            inside = true;
        } else if line.is_empty() || !line.starts_with(' ') {
            inside = false;
        } else if inside && !line.starts_with(" Addr:") {
            let (offset, rest) = line.trim().split_once(':').unwrap_or(("", line));
            let offset =
                u64::from_str_radix(offset.trim_start_matches("0x"), 16).unwrap_or(u64::MAX);
            let words: Vec<&str> = rest.split_whitespace().collect();
            out.push(format!("{offset} {}", words.join(" ")));
        }
    }
    out
}

fn flag_names(flags: u16) -> String {
    let names: Vec<&str> = [(1, "BASE"), (2, "WEAK")]
        .iter()
        .filter(|(b, _)| flags & b != 0)
        .map(|&(_, n)| n)
        .collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(" | ")
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn crate_tables(elf: &Elf<'_>, c: &mut Count) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    if let Some(t) = elf.version_definitions()? {
        for d in &t {
            let d = d?;
            c.definitions += 1;
            let name = t.name(&d)?.map(text).unwrap_or_default();
            out.push(format!(
                "{} Rev: {} Flags: {} Index: {} Cnt: {} Name: {name}",
                d.offset,
                d.version,
                flag_names(d.flags),
                d.ndx,
                d.cnt
            ));
            for (i, a) in t.aux(&d).enumerate() {
                let a = a?;
                c.definition_names += 1;
                if i > 0 {
                    out.push(format!(
                        "{} Parent {i}: {}",
                        a.offset,
                        text(t.string(a.name)?)
                    ));
                }
            }
        }
    }
    if let Some(t) = elf.version_needs()? {
        for n in &t {
            let n = n?;
            c.requirement_files += 1;
            out.push(format!(
                "{} Version: {} File: {} Cnt: {}",
                n.offset,
                n.version,
                text(t.string(n.file)?),
                n.cnt
            ));
            for a in t.aux(&n) {
                let a = a?;
                c.requirements += 1;
                out.push(format!(
                    "{} Name: {} Flags: {} Version: {}",
                    a.offset,
                    text(t.string(a.name)?),
                    flag_names(a.flags),
                    a.other
                ));
            }
        }
    }
    Ok(out)
}

fn compare_file(bytes: &[u8], listing: &str, c: &mut Count) -> Result<(), String> {
    let elf = Elf::parse(bytes).map_err(|e| e.to_string())?;
    let err = |e: Error| e.to_string();
    let violations = elf.version_violations();
    if !violations.is_empty() {
        return Err(format!("violations {violations:?}"));
    }
    let ours = crate_tables(&elf, c).map_err(err)?;
    let theirs = readelf_tables(listing);
    if ours != theirs {
        let at = ours.iter().zip(&theirs).position(|(a, b)| a != b);
        let at = at.unwrap_or_else(|| ours.len().min(theirs.len()));
        return Err(format!(
            "tables differ at line {at}: crate {:?}, readelf {:?}",
            ours.get(at),
            theirs.get(at)
        ));
    }
    let versions = elf.symbol_versions().map_err(err)?;
    let Some(versions) = versions else {
        return if listing.contains("Version symbols section") {
            Err("readelf has a versym section, the crate none".into())
        } else {
            Ok(())
        };
    };
    c.versioned_files += 1;
    let table = elf.dynsym().map_err(err)?.ok_or("no dynsym")?;
    let lines: Vec<&str> = listing
        .lines()
        .skip_while(|l| !l.starts_with("Symbol table '.dynsym'"))
        .skip(2)
        .take_while(|l| !l.is_empty())
        .collect();
    if lines.len() as u64 != table.len() || versions.versym().len() != table.len() {
        return Err(format!(
            "{} symbols, {} versym entries, readelf lists {}",
            table.len(),
            versions.versym().len(),
            lines.len()
        ));
    }
    for (i, line) in (0u64..).zip(lines) {
        let sym = table.get(i).ok_or("symbol")?;
        let name = table.name(&sym).map_err(err)?.map(text).unwrap_or_default();
        let v = versions.get(i).map_err(err)?.ok_or("versym entry")?;
        let mut expected = format!(" {name}");
        match v.version {
            VersionRef::Global if v.is_hidden() => {
                c.hidden_base_symbols += 1;
                expected.push('@');
            }
            VersionRef::Local | VersionRef::Global => {}
            VersionRef::Defined { name: version, .. }
                if sym.shndx == SHN_ABS && version.map(text).as_deref() == Some(&name) =>
            {
                c.version_name_symbols += 1;
            }
            VersionRef::Defined { name, .. } => {
                let at = if v.is_hidden() { "@" } else { "@@" };
                c.hidden_definitions += u64::from(v.is_hidden());
                if v.is_hidden() {
                    c.at += 1;
                } else {
                    c.at_at += 1;
                }
                write!(expected, "{at}{}", name.map(text).unwrap_or_default()).unwrap();
            }
            VersionRef::Needed { name, .. } => {
                c.at += 1;
                write!(expected, "@{} ({})", text(name), v.index()).unwrap();
            }
            other => return Err(format!("symbol {i}: {other:?}")),
        }
        c.symbols += 1;
        // An unnamed symbol has nothing but the column before it.
        let ok = if name.is_empty() {
            !line.contains('@')
        } else {
            line.ends_with(&expected)
        };
        if !ok {
            return Err(format!("symbol {i}: crate {expected:?}, readelf {line:?}"));
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs ELFOBJKIT_REAL_DIR"]
fn symbol_versions_agree_with_readelf() {
    let dir = std::env::var("ELFOBJKIT_REAL_DIR")
        .expect("ELFOBJKIT_REAL_DIR is not set")
        .replace('\\', "/");
    let rest = dir
        .strip_prefix("//wsl$/")
        .or_else(|| dir.strip_prefix("//wsl.localhost/"))
        .expect("ELFOBJKIT_REAL_DIR is not a WSL share");
    let (distro, root) = rest.split_once('/').unwrap_or((rest, ""));
    let root = format!("/{}", root.trim_end_matches('/'));
    let files = linked_files(distro, &root);
    assert!(!files.is_empty(), "no linked ELF file under {dir}");
    let chunks: Vec<&[String]> = files.chunks(32).collect();
    let next = AtomicUsize::new(0);
    let total = Mutex::new((Count::default(), BTreeMap::new()));
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                while let Some(chunk) = chunks.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let mut args = vec!["readelf", "-W", "-V", "--dyn-syms", "--"];
                    args.extend(chunk.iter().map(String::as_str));
                    let out = wsl(distro, &args);
                    // With one file `readelf` prints no `File:` line.
                    let listings: Vec<(&str, &str)> = if chunk.len() == 1 {
                        vec![(chunk[0].as_str(), out.as_str())]
                    } else {
                        out.split("\nFile: ")
                            .skip(1)
                            .map(|p| p.split_once('\n').unwrap_or((p, "")))
                            .collect()
                    };
                    let mut c = Count::default();
                    let mut bad = BTreeMap::new();
                    if listings.len() != chunk.len() {
                        bad.insert(
                            chunk[0].clone(),
                            "listings do not match the chunk".to_owned(),
                        );
                    }
                    for (path, listing) in listings {
                        let unc = format!("\\\\wsl$\\{distro}{}", path.replace('/', "\\"));
                        c.files += 1;
                        let r = read_chunked(&unc)
                            .map_err(|e| e.to_string())
                            .and_then(|b| compare_file(&b, listing, &mut c));
                        if let Err(e) = r {
                            bad.insert(path.to_owned(), e);
                        }
                    }
                    let mut g = total.lock().unwrap();
                    let t = &mut g.0;
                    t.files += c.files;
                    t.versioned_files += c.versioned_files;
                    t.symbols += c.symbols;
                    t.at += c.at;
                    t.at_at += c.at_at;
                    t.hidden_definitions += c.hidden_definitions;
                    t.definitions += c.definitions;
                    t.definition_names += c.definition_names;
                    t.requirement_files += c.requirement_files;
                    t.requirements += c.requirements;
                    t.version_name_symbols += c.version_name_symbols;
                    t.hidden_base_symbols += c.hidden_base_symbols;
                    g.1.extend(bad);
                }
            });
        }
    });
    let (count, bad) = total.into_inner().unwrap();
    eprintln!("{count:#?}");
    let shown: Vec<_> = bad.iter().take(30).collect();
    assert!(bad.is_empty(), "{} files disagree: {shown:#?}", bad.len());
    assert!(count.versioned_files > 100 && count.at > 0 && count.at_at > 0);
}

#[test]
fn an_unreadable_version_section_is_reported() {
    for spec in all_specs() {
        let img = Img::new(&spec).build();
        let (size_at, word, entry) = if spec.is32() {
            (20, 4, 40)
        } else {
            (32, 8, 64)
        };
        let shoff = usize::try_from(Elf::parse(&img).unwrap().header().shoff).unwrap();
        for section in [u64::from(S_STR), S_VERSYM, S_DEF, S_NEED] {
            let mut bad = img.clone();
            let at = shoff + usize::try_from(section).unwrap() * entry + size_at;
            spec.put(&mut bad, at, 0xffff_ffff, word);
            let found = Elf::parse(&bad).unwrap().version_violations();

            assert!(
                found.contains(&Violation::SectionUnreadable { section }),
                "{section}: {found:?}"
            );
        }
    }
}
