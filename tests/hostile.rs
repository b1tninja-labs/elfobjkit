//! Tests for the `hostile.*` rows of `ROADMAP.md`. Rows not built yet are `#[ignore]`d stubs; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file.

#[allow(dead_code)]
mod common;

use common::Spec;
use elfreader::limits::{MAX_DYNAMIC_ENTRIES, MAX_NOTES, MAX_PROGRAM_HEADERS, MAX_SECTIONS};
use elfreader::{Error, Header, Limits};

#[test]
fn counts_beyond_the_buffer_are_refused() {
    for base in [Spec::elf32(), Spec::elf64()] {
        // e_phnum 65,535 is within the cap and far beyond a 64-byte buffer: refused before anything is sized by it.
        let mut s = base.clone();
        s.phoff = 64;
        s.phnum = 0xffff;
        let img = s.image(200);
        let h = Header::parse(&img).unwrap();
        assert!(matches!(
            h.program_table(&img, &Limits::default()),
            Err(Error::OutOfBounds {
                what: "program header table",
                ..
            })
        ));
        // e_shnum 65,535 likewise.
        let mut s = base.clone();
        s.shoff = 64;
        s.shnum = 0xffff;
        let img = s.image(200);
        let h = Header::parse(&img).unwrap();
        assert!(matches!(
            h.section_table(&img, &Limits::default()),
            Err(Error::OutOfBounds {
                what: "section header table",
                ..
            })
        ));
    }
}

#[test]
fn caps_are_named_and_lowerable() {
    let d = Limits::default();
    assert_eq!(d.max_sections, MAX_SECTIONS);
    assert_eq!(d.max_program_headers, MAX_PROGRAM_HEADERS);
    assert_eq!(d.max_dynamic_entries, MAX_DYNAMIC_ENTRIES);
    assert_eq!(d.max_notes, MAX_NOTES);
    assert_eq!(MAX_PROGRAM_HEADERS, 0xffff);

    let low = Limits {
        max_program_headers: 1,
        max_sections: 2,
        ..Limits::default()
    };
    let mut s = Spec::elf64();
    (s.phoff, s.phnum, s.shoff, s.shnum) = (64, 2, 64 + 2 * 56, 3);
    let img = s.image(64 + 2 * 56 + 3 * 64);
    let h = Header::parse(&img).unwrap();
    assert_eq!(
        h.program_table(&img, &low),
        Err(Error::TooMany {
            what: "program headers",
            count: 2,
            cap: 1
        })
    );
    assert_eq!(
        h.section_table(&img, &low),
        Err(Error::TooMany {
            what: "sections",
            count: 3,
            cap: 2
        })
    );
    // The default caps accept the same file.
    assert!(h.program_table(&img, &d).unwrap().is_some());
    assert!(h.section_table(&img, &d).unwrap().is_some());
    // A cap equal to the count is allowed (the cap is a maximum).
    let exact = Limits {
        max_program_headers: 2,
        max_sections: 3,
        ..d
    };
    assert!(h.program_table(&img, &exact).unwrap().is_some());
    assert!(h.section_table(&img, &exact).unwrap().is_some());
}

#[test]
fn offsets_that_wrap_are_refused() {
    for base in [Spec::elf32(), Spec::elf64()] {
        let big = if base.is32() {
            0xffff_fff0
        } else {
            u64::MAX - 10
        };
        let mut s = base.clone();
        s.phoff = big;
        s.phnum = 2;
        s.shoff = big;
        s.shnum = 2;
        let img = s.image(512);
        let h = Header::parse(&img).unwrap();
        let l = Limits::default();
        assert!(matches!(
            h.program_table(&img, &l),
            Err(Error::OutOfBounds { .. })
        ));
        assert!(matches!(
            h.section_table(&img, &l),
            Err(Error::OutOfBounds { .. })
        ));
    }
    // entsize * count overflows u64 only when the cap is lifted: the product is checked, not wrapped.
    let mut s = Spec::elf64();
    s.shoff = 64;
    s.shnum = 0;
    s.shentsize = 0x8000;
    let mut img = s.image(64 + 64);
    // 0x8000 * 2^49 is 2^64: a wrapping product would be 0 and the table would seem to fit.
    s.put_shdr0(&mut img, 1 << 49, 0);
    let h = Header::parse(&img).unwrap();
    let lifted = Limits {
        max_sections: u64::MAX,
        ..Limits::default()
    };
    assert!(matches!(
        h.section_table(&img, &lifted),
        Err(Error::OutOfBounds { .. })
    ));
}

#[test]
fn max_values_in_every_offset_field() {
    for base in [Spec::elf32(), Spec::elf64()] {
        let mut s = base.clone();
        s.entry = u64::MAX;
        s.phoff = u64::MAX;
        s.shoff = u64::MAX;
        s.flags = u32::MAX;
        s.ehsize = u16::MAX;
        s.phentsize = u16::MAX;
        s.phnum = u16::MAX;
        s.shentsize = u16::MAX;
        s.shnum = u16::MAX;
        s.shstrndx = u16::MAX;
        s.machine = u16::MAX;
        s.etype = u16::MAX;
        s.eversion = u32::MAX;
        for img in [s.bytes(), s.image(4096)] {
            let h = Header::parse(&img).unwrap();
            let l = Limits::default();
            assert!(h.program_table(&img, &l).is_err());
            assert!(h.section_table(&img, &l).is_err());
            assert!(h.section_names_index(&img, &l).is_err());
            assert_ne!(h.violations(), Vec::new());
        }
        // The same with every byte 0xff after the identification.
        let mut raw = vec![0xffu8; 128];
        raw[0..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
        raw[4] = base.class;
        raw[5] = 2;
        let h = Header::parse(&raw).unwrap();
        let _ = h.program_table(&raw, &Limits::default());
        let _ = h.section_table(&raw, &Limits::default());
        let _ = h.section_names_index(&raw, &Limits::default());
    }
}

#[test]
#[ignore = "hostile.divzero: not built (ROADMAP.md)"]
fn zero_divisors_never_panic() {
    unimplemented!("hostile.divzero");
}

#[test]
#[ignore = "hostile.loops: not built (ROADMAP.md)"]
fn degenerate_notes_dynamic_and_hash_terminate() {
    unimplemented!("hostile.loops");
}

#[test]
#[ignore = "hostile.truncate: not built (ROADMAP.md)"]
fn truncation_and_bitflip_sweep_never_panics() {
    unimplemented!("hostile.truncate");
}

#[test]
#[ignore = "hostile.alloc: not built (ROADMAP.md)"]
fn crafted_counts_and_lengths_error_without_allocating() {
    unimplemented!("hostile.alloc");
}
