//! GNU names and note descriptors (`docs/sources.md`, G1 to G7). Every number here is written out from the Linux
//! extensions to the gABI, not taken from the crate's constants; the images are hand-built.

#[allow(dead_code)]
mod common;

use common::{DATA, Ph, Sh, Spec, all_specs};
use elfobjkit::dynamic::{DynEntry, TagKind};
use elfobjkit::gnu::{AbiTag, GnuProperties, GnuProperty};
use elfobjkit::note::{Note, NotePadding};
use elfobjkit::{Class, Data, Elf, Error, Limits, ProgramHeader, SectionHeader};

const PT_NOTE: u32 = 4;
const SHT_NOTE: u32 = 7;

fn class(spec: &Spec) -> Class {
    if spec.is32() {
        Class::Elf32
    } else {
        Class::Elf64
    }
}

fn order(spec: &Spec) -> Data {
    if spec.data == 2 { Data::Msb } else { Data::Lsb }
}

fn word(spec: &Spec, v: u64, n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    spec.put(&mut b, 0, v, n);
    b
}

fn words(spec: &Spec, w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|&x| word(spec, x.into(), 4)).collect()
}

/// A note padded to `unit`.
fn note(spec: &Spec, unit: usize, name: &[u8], ty: u32, desc: &[u8]) -> Vec<u8> {
    let mut v = words(
        spec,
        &[
            u32::try_from(name.len() + 1).unwrap(),
            u32::try_from(desc.len()).unwrap(),
            ty,
        ],
    );
    v.extend_from_slice(name);
    v.push(0);
    v.resize(v.len().next_multiple_of(unit), 0);
    v.extend_from_slice(desc);
    v.resize(v.len().next_multiple_of(unit), 0);
    v
}

/// One property, padded to `unit`.
fn prop(spec: &Spec, unit: usize, ty: u32, data: &[u8]) -> Vec<u8> {
    let mut v = words(spec, &[ty, u32::try_from(data.len()).unwrap()]);
    v.extend_from_slice(data);
    v.resize(v.len().next_multiple_of(unit), 0);
    v
}

/// An image whose `PT_NOTE` segments hold `segs` and whose `SHT_NOTE` sections hold `secs`, each with its alignment.
fn image(spec: &Spec, segments: &[(Vec<u8>, u64)], sections: &[(Vec<u8>, u64)]) -> Vec<u8> {
    let mut at = DATA;
    let mut body = Vec::new();
    let mut phs = Vec::new();
    let mut shs = vec![Sh::default()];
    for (bytes, align) in segments {
        phs.push(Ph {
            p_type: PT_NOTE,
            offset: at as u64,
            filesz: bytes.len() as u64,
            align: *align,
            ..Ph::default()
        });
        at += bytes.len();
        body.extend_from_slice(bytes);
    }
    for (bytes, align) in sections {
        shs.push(Sh {
            sh_type: SHT_NOTE,
            offset: at as u64,
            size: bytes.len() as u64,
            addralign: *align,
            ..Sh::default()
        });
        at += bytes.len();
        body.extend_from_slice(bytes);
    }
    let mut v = spec.build(&phs, &shs, at);
    v[DATA..at].copy_from_slice(&body);
    v
}

fn ph(p_type: u32) -> ProgramHeader {
    ProgramHeader {
        p_type,
        flags: 0,
        offset: 0,
        vaddr: 0,
        paddr: 0,
        filesz: 0,
        memsz: 0,
        align: 0,
    }
}

fn sh(sh_type: u32) -> SectionHeader {
    let spec = Spec::elf64();
    let v = spec.build(
        &[],
        &[Sh {
            sh_type,
            ..Sh::default()
        }],
        0,
    );
    Elf::parse(&v)
        .unwrap()
        .section_headers()
        .unwrap()
        .get(0)
        .unwrap()
}

#[test]
fn segment_type_names() {
    let named = [
        (0x6474_e550, "GNU_EH_FRAME"),
        (0x6474_e551, "GNU_STACK"),
        (0x6474_e552, "GNU_RELRO"),
        (0x6474_e553, "GNU_PROPERTY"),
        (0x6474_e554, "GNU_SFRAME"),
    ];
    for (t, name) in named {
        assert_eq!(ph(t).gnu_type_name(), Some(name), "{t:#x}");
        assert_eq!(ph(t).type_name(), None, "{t:#x}");
    }
    for t in [0, 1, 4, 0x6474_e54f, 0x6474_e555] {
        assert_eq!(ph(t).gnu_type_name(), None, "{t:#x}");
    }
}

#[test]
fn section_type_names() {
    let named = [
        (0x6fff_4700, "GNU_INCREMENTAL_INPUTS"),
        (0x6fff_fff4, "GNU_SFRAME"),
        (0x6fff_fff5, "GNU_ATTRIBUTES"),
        (0x6fff_fff6, "GNU_HASH"),
        (0x6fff_fff7, "GNU_LIBLIST"),
        (0x6fff_fffd, "GNU_verdef"),
        (0x6fff_fffe, "GNU_verneed"),
        (0x6fff_ffff, "GNU_versym"),
    ];
    for (t, name) in named {
        assert_eq!(sh(t).gnu_type_name(), Some(name), "{t:#x}");
        assert_eq!(sh(t).type_name(), None, "{t:#x}");
    }
    for t in [1, 7, 0x6fff_fff3, 0x6fff_fff8, 0x6fff_fffc] {
        assert_eq!(sh(t).gnu_type_name(), None, "{t:#x}");
    }
}

#[test]
fn dynamic_tag_names_and_kinds() {
    let named = [
        (0x6fff_fdf4, "GNU_FLAGS_1", TagKind::Value),
        (0x6fff_fdf5, "GNU_PRELINKED", TagKind::Value),
        (0x6fff_fdf6, "GNU_CONFLICTSZ", TagKind::Value),
        (0x6fff_fdf7, "GNU_LIBLISTSZ", TagKind::Value),
        (0x6fff_fef5, "GNU_HASH", TagKind::Address),
        (0x6fff_fef8, "GNU_CONFLICT", TagKind::Address),
        (0x6fff_fef9, "GNU_LIBLIST", TagKind::Address),
        (0x6fff_fff0, "VERSYM", TagKind::Address),
        (0x6fff_fffc, "VERDEF", TagKind::Address),
        (0x6fff_fffd, "VERDEFNUM", TagKind::Value),
        (0x6fff_fffe, "VERNEED", TagKind::Address),
        (0x6fff_ffff, "VERNEEDNUM", TagKind::Value),
    ];
    for (tag, name, kind) in named {
        let e = DynEntry { tag, value: 0 };
        assert_eq!(e.gnu_tag_name(), Some(name), "{tag:#x}");
        assert_eq!(e.gnu_tag_kind(), Some(kind), "{tag:#x}");
        assert_eq!(e.name(), None);
        assert_eq!(e.kind(), TagKind::Unspecified);
    }
    for tag in [0, 4, 0x6fff_fdf3, 0x6fff_fdf8, 0x6fff_fef6] {
        let e = DynEntry { tag, value: 0 };
        assert_eq!((e.gnu_tag_name(), e.gnu_tag_kind()), (None, None));
    }
}

#[test]
fn note_type_names_need_the_gnu_owner() {
    let named = [
        (1, "GNU_ABI_TAG"),
        (2, "GNU_HWCAP"),
        (3, "GNU_BUILD_ID"),
        (4, "GNU_GOLD_VERSION"),
        (5, "GNU_PROPERTY_TYPE_0"),
    ];
    for (note_type, name) in named {
        let mut n = Note {
            name: b"GNU",
            desc: b"",
            note_type,
        };
        assert_eq!(n.gnu_type_name(), Some(name));
        n.name = b"GNU2";
        assert_eq!(n.gnu_type_name(), None);
    }
    for note_type in [0, 6] {
        let n = Note {
            name: b"GNU",
            desc: b"",
            note_type,
        };
        assert_eq!(n.gnu_type_name(), None);
    }
}

#[test]
fn abi_tag_in_both_classes_and_orders() {
    for spec in all_specs() {
        let desc = words(&spec, &[0, 2, 6, 32]);
        let v = spec.build(&[], &[], 0);
        let elf = Elf::parse(&v).unwrap();
        let mut n = Note {
            name: b"GNU",
            desc: &desc,
            note_type: 1,
        };
        let want = AbiTag {
            os: 0,
            major: 2,
            minor: 6,
            patch: 32,
        };
        assert_eq!(elf.gnu_abi_tag(&n), Ok(Some(want)));
        assert_eq!(want.os_name(), Some("LINUX"));
        // Another owner or type is not an ABI tag.
        n.name = b"XYZ";
        assert_eq!(elf.gnu_abi_tag(&n), Ok(None));
        n.name = b"GNU";
        n.note_type = 3;
        assert_eq!(elf.gnu_abi_tag(&n), Ok(None));
        // More than 16 bytes is allowed; fewer is not.
        n.note_type = 1;
        let longer = [desc.clone(), vec![9; 4]].concat();
        n.desc = &longer;
        assert_eq!(elf.gnu_abi_tag(&n), Ok(Some(want)));
        for have in [0, 15] {
            n.desc = &desc[..have];
            assert_eq!(
                elf.gnu_abi_tag(&n),
                Err(Error::Truncated {
                    need: 16,
                    have: have as u64
                })
            );
        }
    }
    let names: Vec<_> = (0..8)
        .map(|os| {
            AbiTag {
                os,
                major: 0,
                minor: 0,
                patch: 0,
            }
            .os_name()
        })
        .collect();
    let want = [
        "LINUX", "HURD", "SOLARIS", "FREEBSD", "NETBSD", "SYLLABLE", "NACL",
    ];
    assert_eq!(names[..7], want.map(Some));
    assert_eq!(names[7], None);
}

fn collect<'a>(spec: &Spec, desc: &'a [u8]) -> Vec<Result<GnuProperty<'a>, Error>> {
    GnuProperties::new(desc, class(spec), order(spec)).collect()
}

#[test]
fn properties_are_padded_by_class() {
    for spec in all_specs() {
        let unit = if spec.is32() { 4 } else { 8 };
        let stack = word(&spec, 0x0080_0000, unit);
        let mut desc = prop(&spec, unit, 1, &stack);
        desc.extend(prop(&spec, unit, 2, &[]));
        desc.extend(prop(&spec, unit, 0xc000_0002, &[1, 2, 3, 4, 5]));
        desc.extend(prop(&spec, unit, 0xe000_0000, &[7; 4]));
        let got = collect(&spec, &desc);
        let got: Vec<_> = got.into_iter().map(Result::unwrap).collect();
        assert_eq!(
            got.iter().map(|p| (p.pr_type, p.data)).collect::<Vec<_>>(),
            [
                (1, &stack[..]),
                (2, &[][..]),
                (0xc000_0002, &[1, 2, 3, 4, 5][..]),
                (0xe000_0000, &[7; 4][..]),
            ]
        );
        assert_eq!(got[0].gnu_type_name(), Some("STACK_SIZE"));
        assert_eq!(got[0].stack_size(), Some(0x0080_0000));
        assert_eq!(got[1].gnu_type_name(), Some("NO_COPY_ON_PROTECTED"));
        assert_eq!(got[1].stack_size(), None);
        assert_eq!(got[2].gnu_type_name(), None);
        // The last element's padding may be absent.
        let short = &desc[..desc.len() - (unit - 4)];
        assert_eq!(collect(&spec, short).len(), 4);
        assert!(collect(&spec, short).iter().all(Result::is_ok));
    }
}

#[test]
fn stack_size_needs_the_native_width() {
    for spec in all_specs() {
        let (unit, wrong) = if spec.is32() { (4, 8) } else { (8, 4) };
        let desc = prop(&spec, unit, 1, &vec![1; wrong]);
        let p = collect(&spec, &desc)[0].clone().unwrap();
        assert_eq!(p.stack_size(), None);
    }
}

#[test]
fn hostile_properties_end_with_one_error() {
    for spec in all_specs() {
        let unit = if spec.is32() { 4 } else { 8 };
        assert_eq!(collect(&spec, &[]).len(), 0);
        // A partial header after a good element.
        let mut desc = prop(&spec, unit, 2, &[]);
        desc.extend_from_slice(&[0; 7]);
        let got = collect(&spec, &desc);
        assert_eq!(got.len(), 2);
        assert!(got[0].is_ok());
        assert_eq!(got[1], Err(Error::Truncated { need: 8, have: 7 }));
        // pr_datasz past the end, by one byte and by everything.
        for datasz in [5, u32::MAX, u32::MAX - 7] {
            let mut desc = words(&spec, &[1, datasz]);
            desc.extend_from_slice(&[0; 4]);
            let got = collect(&spec, &desc);
            assert_eq!(
                got,
                [Err(Error::OutOfBounds {
                    what: "GNU property data",
                    offset: 8,
                    len: datasz.into(),
                    file_len: 12,
                })]
            );
        }
        // Many empty elements: each takes at least 8 bytes.
        let desc = vec![0; 8 * 1000];
        assert_eq!(collect(&spec, &desc).len(), 1000);
    }
}

#[test]
fn properties_and_tags_from_a_note_walk() {
    for spec in all_specs() {
        let unit = if spec.is32() { 4 } else { 8 };
        let desc = prop(&spec, unit, 0xc000_0002, &words(&spec, &[3]));
        let notes = note(&spec, unit, b"GNU", 5, &desc);
        let v = image(&spec, &[(notes, unit as u64)], &[]);
        let elf = Elf::parse(&v).unwrap();
        let p = elf.program_headers().unwrap().get(0).unwrap();
        let n = elf
            .segment_notes(&p)
            .unwrap()
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let got: Vec<_> = elf
            .gnu_properties(&n)
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].pr_type, 0xc000_0002);
        assert_eq!(got[0].data, words(&spec, &[3]));
        assert!(elf.gnu_properties(&Note { note_type: 1, ..n }).is_none());
        assert!(elf.gnu_properties(&Note { name: b"", ..n }).is_none());
        // Raw bytes keep working with the unit given by hand.
        let raw = note(&spec, unit, b"GNU", 5, &desc);
        let padding = if spec.is32() {
            NotePadding::Bytes4
        } else {
            NotePadding::Bytes8
        };
        assert_eq!(elf.notes(&raw, padding).count(), 1);
    }
}

fn build_id(v: &[u8]) -> Result<Option<&[u8]>, Error> {
    Elf::parse(v).unwrap().build_id()
}

#[test]
fn build_id_comes_from_segments_first_then_sections() {
    for spec in all_specs() {
        let id = |b: u8| note(&spec, 4, b"GNU", 3, &[b; 20]);
        let other = [
            note(&spec, 4, b"XYZ", 3, &[1; 4]),
            note(&spec, 4, b"GNU", 1, &[2; 16]),
        ]
        .concat();
        let both = image(
            &spec,
            &[(other.clone(), 4), (id(0xaa), 4)],
            &[(id(0xbb), 4)],
        );
        assert_eq!(build_id(&both), Ok(Some(&[0xaa; 20][..])));
        let sections = image(
            &spec,
            &[(other.clone(), 4)],
            &[(id(0xbb), 4), (id(0xcc), 4)],
        );
        assert_eq!(build_id(&sections), Ok(Some(&[0xbb; 20][..])));
        assert_eq!(build_id(&image(&spec, &[(other, 4)], &[])), Ok(None));
        assert_eq!(build_id(&spec.build(&[], &[], 0)), Ok(None));
    }
}

#[test]
fn build_id_follows_the_declared_alignment() {
    for spec in all_specs() {
        // A name of one byte puts the descriptor at 16 when the unit is 8 and at 16 or 14 otherwise.
        let first = note(&spec, 8, b"a", 9, &[0; 4]);
        let notes = [first, note(&spec, 8, b"GNU", 3, &[5; 4])].concat();
        let v = image(&spec, &[(notes, 8)], &[]);
        assert_eq!(build_id(&v), Ok(Some(&[5; 4][..])));
    }
}

#[test]
fn a_damaged_part_does_not_hide_the_build_id() {
    for spec in all_specs() {
        let id = note(&spec, 4, b"GNU", 3, &[7; 8]);
        let bad = words(&spec, &[100, 0, 0]);
        // A bad segment before a good one.
        let v = image(&spec, &[(bad.clone(), 4), (id.clone(), 4)], &[]);
        assert_eq!(build_id(&v), Ok(Some(&[7; 8][..])));
        // A segment whose bytes are outside the file is passed over too.
        let mut v = image(&spec, &[(id.clone(), 4), (id.clone(), 4)], &[]);
        let (at, len) = if spec.is32() {
            (spec.header_len() + 4, 4)
        } else {
            (spec.header_len() + 8, 8)
        };
        spec.put(&mut v, at, 0x10_0000, len);
        assert_eq!(build_id(&v), Ok(Some(&[7; 8][..])));
        // With nothing found the first error is returned: the segment's, not the section's.
        let v = image(&spec, &[(bad, 4)], &[(vec![0; 5], 4)]);
        assert!(matches!(
            build_id(&v),
            Err(Error::OutOfBounds {
                what: "note name",
                ..
            })
        ));
        // A program header table outside the file leaves the sections.
        let mut v = image(&spec, &[], &[(id, 4)]);
        let (phoff, phnum) = if spec.is32() { (28, 44) } else { (32, 56) };
        let phoff_len = if spec.is32() { 4 } else { 8 };
        spec.put(&mut v, phoff, 0x10_0000, phoff_len);
        spec.put(&mut v, phnum, 3, 2);
        assert!(Elf::parse(&v).unwrap().program_headers().is_err());
        assert_eq!(build_id(&v), Ok(Some(&[7; 8][..])));
    }
}

#[test]
fn build_id_has_one_note_budget_for_all_walks() {
    for spec in all_specs() {
        let two = [note(&spec, 4, b"a", 9, &[]), note(&spec, 4, b"b", 9, &[])].concat();
        let id = note(&spec, 4, b"GNU", 3, &[1; 4]);
        let v = image(&spec, &[(two.clone(), 4), (two, 4)], &[(id, 4)]);
        let with = |max_notes| {
            let limits = {
                let mut limits = Limits::default();
                limits.max_notes = max_notes;
                limits
            };
            Elf::parse_with(&v, &limits).unwrap().build_id()
        };
        assert_eq!(with(5), Ok(Some(&[1; 4][..])));
        assert_eq!(
            with(4),
            Err(Error::TooMany {
                what: "notes",
                count: 5,
                cap: 4
            })
        );
    }
}

#[test]
fn every_truncation_is_survived() {
    for spec in all_specs() {
        let unit = if spec.is32() { 4 } else { 8 };
        let desc = prop(&spec, unit, 1, &vec![1; unit]);
        let notes = [
            note(&spec, unit, b"GNU", 5, &desc),
            note(&spec, unit, b"GNU", 3, &[3; 20]),
        ]
        .concat();
        let v = image(
            &spec,
            &[(notes.clone(), unit as u64)],
            &[(notes, unit as u64)],
        );
        for n in 0..v.len() {
            if let Ok(elf) = Elf::parse(&v[..n]) {
                let _ = elf.build_id();
            }
        }
        for n in 0..desc.len() {
            assert!(collect(&spec, &desc[..n]).len() <= 1);
        }
    }
}
