//! The GNU hash table (`gnu-gabi`, "Hashes"). Images are hand-built; the layout is written out here, not taken from the
//! crate: words 0, 4, 8, 12 are `nbuckets`, `symoffset`, `bitmask-words`, `bloom-shift`; the bloom words (4 or 8 bytes
//! each, by class) start at 16; the 4-byte buckets follow them; the 4-byte chain follows the buckets.

#[allow(dead_code)]
mod common;

use std::cell::Cell;

use common::{DATA, Ph, Sh, Spec, all_specs};
use elfobjkit::gnuhash::{DT_GNU_HASH, GnuHash, SHT_GNU_HASH, gnu_hash};
use elfobjkit::{Class, Data, Elf, Error, Violation};

const BASE: u64 = 0x1_0000;

/// The hash of `gnu-gabi`, written again here.
fn oracle(name: &[u8]) -> u32 {
    let mut h: u64 = 5381;
    for &c in name {
        h = (h * 33 + u64::from(c)) % (1 << 32);
    }
    u32::try_from(h).unwrap()
}

fn class(s: &Spec) -> Class {
    if s.is32() { Class::Elf32 } else { Class::Elf64 }
}

fn data(s: &Spec) -> Data {
    if s.data == 2 { Data::Msb } else { Data::Lsb }
}

struct Built {
    bytes: Vec<u8>,
    /// The names by symbol index; the first `symoffset` are not in the table.
    names: Vec<String>,
    bloom_end: usize,
    buckets_end: usize,
}

/// A table over `names`, placed at indices from `symoffset` on in bucket order, as the document requires.
#[allow(clippy::many_single_char_names)]
fn build(s: &Spec, names: &[&str], nbuckets: u32, symoffset: u32, words: u32, shift: u32) -> Built {
    let c: u32 = if s.is32() { 32 } else { 64 };
    let mut sorted: Vec<&str> = names.to_vec();
    sorted.sort_by_key(|n| oracle(n.as_bytes()) % nbuckets);
    let mut bloom = vec![0u64; words as usize];
    let mut buckets = vec![0u32; nbuckets as usize];
    let mut chain = Vec::new();
    for (i, n) in sorted.iter().enumerate() {
        let h = oracle(n.as_bytes());
        let w = ((h / c) % words) as usize;
        bloom[w] |= 1 << (h % c);
        bloom[w] |= 1 << (h.checked_shr(shift).unwrap_or(0) % c);
        let b = h % nbuckets;
        if buckets[b as usize] == 0 {
            buckets[b as usize] = symoffset + u32::try_from(i).unwrap();
        }
        let last = sorted
            .get(i + 1)
            .is_none_or(|m| oracle(m.as_bytes()) % nbuckets != b);
        chain.push((h & !1) | u32::from(last));
    }
    let wb = (c / 8) as usize;
    let bloom_end = 16 + bloom.len() * wb;
    let buckets_end = bloom_end + buckets.len() * 4;
    let mut v = vec![0u8; buckets_end + chain.len() * 4];
    for (i, x) in [nbuckets, symoffset, words, shift].into_iter().enumerate() {
        s.put(&mut v, i * 4, u64::from(x), 4);
    }
    for (i, &x) in bloom.iter().enumerate() {
        s.put(&mut v, 16 + i * wb, x, wb);
    }
    for (i, &x) in buckets.iter().enumerate() {
        s.put(&mut v, bloom_end + i * 4, u64::from(x), 4);
    }
    for (i, &x) in chain.iter().enumerate() {
        s.put(&mut v, buckets_end + i * 4, u64::from(x), 4);
    }
    let mut all: Vec<String> = (0..symoffset).map(|i| format!("local{i}")).collect();
    all.extend(sorted.iter().map(|&n| n.to_owned()));
    Built {
        bytes: v,
        names: all,
        bloom_end,
        buckets_end,
    }
}

const NAMES: [&str; 12] = [
    "foo",
    "bar",
    "baz",
    "printf",
    "exit",
    "syslog",
    "memcpy",
    "memmove",
    "strlen",
    "a",
    "ab",
    "a_rather_long_symbol_name_that_wraps",
];

fn parse<'a>(s: &Spec, bytes: &'a [u8]) -> GnuHash<'a> {
    GnuHash::parse(bytes, class(s), data(s)).unwrap()
}

fn find(t: &GnuHash<'_>, names: &[String], name: &str) -> Option<u32> {
    t.lookup(name.as_bytes(), |i| {
        names.get(i as usize).is_some_and(|n| n == name)
    })
}

#[test]
fn hash_function_known_values() {
    // Computed outside the crate from the formula.
    assert_eq!(gnu_hash(b""), 5381);
    assert_eq!(gnu_hash(b"a"), 177_670);
    assert_eq!(gnu_hash(b"ab"), 5_863_208);
    assert_eq!(gnu_hash(b"printf"), 0x156b_2bb8);
    assert_eq!(gnu_hash(b"exit"), 0x7c96_7e3f);
    // Unsigned bytes.
    assert_eq!(gnu_hash(b"\xff\x80"), 5_868_452);
    // Kept to 32 bits.
    assert_eq!(
        gnu_hash(b"a_rather_long_symbol_name_that_wraps"),
        244_389_515
    );
    assert_eq!(gnu_hash(b"ab\0cd"), gnu_hash(b"ab"));
}

/// Every byte written out: ELF64 little-endian, two buckets, one bloom word, shift 6, symbols bar 1, baz 2, foo 3.
#[test]
fn literal_elf64_table() {
    #[rustfmt::skip]
    let b: [u8; 44] = [
        2, 0, 0, 0,   1, 0, 0, 0,   1, 0, 0, 0,   6, 0, 0, 0,
        0x0c, 0x42, 0, 0, 0, 0, 0, 0x04,
        1, 0, 0, 0,   3, 0, 0, 0,
        0xba, 0x60, 0x88, 0x0b,   0xc3, 0x60, 0x88, 0x0b,   0x89, 0x73, 0x88, 0x0b,
    ];
    let t = GnuHash::parse(&b, Class::Elf64, Data::Lsb).unwrap();
    assert_eq!(
        (
            t.nbuckets(),
            t.symoffset(),
            t.bloom_words(),
            t.bloom_shift()
        ),
        (2, 1, 1, 6)
    );
    assert_eq!(t.bloom_word(0), Some(0x0400_0000_0000_420c));
    assert_eq!(t.bloom_word(1), None);
    assert_eq!(
        (t.bucket(0), t.bucket(1), t.bucket(2)),
        (Some(1), Some(3), None)
    );
    assert_eq!(t.chain_len(), 3);
    assert_eq!(t.chain_value(0), None);
    assert_eq!(t.chain_value(3), Some(0x0b88_7389));
    assert_eq!(t.chain_value(4), None);
    let names = ["", "bar", "baz", "foo"].map(str::to_owned);
    for (i, n) in names.iter().enumerate().skip(1) {
        assert_eq!(find(&t, &names, n), Some(u32::try_from(i).unwrap()), "{n}");
    }
    assert_eq!(find(&t, &names, "printf"), None);
    assert_eq!(t.violations(), []);
}

#[test]
fn every_name_is_found_in_all_classes_and_orders() {
    for s in all_specs() {
        for (nb, symoffset, words, shift) in
            [(1, 1, 1, 0), (3, 5, 2, 6), (7, 2, 4, 14), (64, 1, 1, 31)]
        {
            let b = build(&s, &NAMES, nb, symoffset, words, shift);
            let t = parse(&s, &b.bytes);
            assert_eq!(t.chain_len(), NAMES.len() as u64);
            for (i, n) in b.names.iter().enumerate().skip(symoffset as usize) {
                assert!(t.may_contain(oracle(n.as_bytes())), "{n}");
                assert_eq!(
                    find(&t, &b.names, n),
                    Some(u32::try_from(i).unwrap()),
                    "{n}"
                );
            }
            for absent in ["", "nothing", "fooo", "local0", "Printf"] {
                assert_eq!(find(&t, &b.names, absent), None, "{absent}");
            }
            assert_eq!(t.violations(), []);
        }
    }
}

/// The predicate is asked only about symbols whose chain word agrees with the hash, and never past the bucket's end.
#[test]
fn predicate_sees_only_matching_hashes_of_one_bucket() {
    let s = Spec::elf64();
    let b = build(&s, &NAMES, 1, 1, 1, 6);
    let t = parse(&s, &b.bytes);
    for (i, n) in b.names.iter().enumerate().skip(1) {
        let mut asked = Vec::new();
        assert_eq!(
            t.lookup(n.as_bytes(), |j| {
                asked.push(j);
                false
            }),
            None
        );
        assert_eq!(asked, [u32::try_from(i).unwrap()], "{n}");
    }
    // Two buckets: clearing the end mark of the first lets the walk go on; with it set the walk stops.
    let b = build(&s, &["bar", "foo"], 2, 1, 1, 6);
    let mut bytes = b.bytes.clone();
    // foo's chain word copied from bar's place: a walk from bucket 0 would reach symbol 2 only past bar's end mark.
    let foo_word: [u8; 4] = bytes[b.buckets_end + 4..b.buckets_end + 8]
        .try_into()
        .unwrap();
    let t = parse(&s, &bytes);
    assert_eq!(t.bucket(0), Some(1));
    assert_eq!(t.chain_value(1).unwrap() & 1, 1);
    // Point bucket 1 (foo's) at bar, whose end mark must stop the walk before foo.
    s.put(&mut bytes, b.bloom_end + 4, 1, 4);
    let t = parse(&s, &bytes);
    assert_eq!(t.chain_value(2), Some(u32::from_le_bytes(foo_word)));
    assert_eq!(find(&t, &b.names, "foo"), None);
    // Without bar's end mark the walk reaches foo.
    bytes[b.buckets_end] &= !1;
    let t = parse(&s, &bytes);
    assert_eq!(find(&t, &b.names, "foo"), Some(2));
}

#[test]
fn bloom_filter_rejects_before_the_chain() {
    for s in all_specs() {
        let b = build(&s, &NAMES, 1, 1, 2, 6);
        let mut bytes = b.bytes.clone();
        bytes[16..b.bloom_end].fill(0);
        let t = parse(&s, &bytes);
        for n in NAMES {
            assert!(!t.may_contain(oracle(n.as_bytes())));
            assert_eq!(t.lookup(n.as_bytes(), |_| panic!("filtered")), None);
        }
    }
}

/// Each of the two bits matters, and the shift picks the second one.
#[test]
fn bloom_needs_both_bits() {
    let s = Spec::elf32();
    let h = oracle(b"printf"); // 0x156b2bb8: low 5 bits 24, (h >> 6) low 5 bits 14
    let b = build(&s, &["printf"], 1, 1, 1, 6);
    assert_eq!(
        parse(&s, &b.bytes).bloom_word(0),
        Some((1 << 24) | (1 << 14))
    );
    for only in [1u64 << 24, 1 << 14] {
        let mut bytes = b.bytes.clone();
        s.put(&mut bytes, 16, only, 4);
        assert!(!parse(&s, &bytes).may_contain(h));
    }
}

#[test]
fn zero_and_odd_counts_do_not_divide_or_shift_out_of_range() {
    for s in all_specs() {
        let b = build(&s, &NAMES, 3, 1, 2, 6);
        // No buckets.
        let mut bytes = b.bytes.clone();
        s.put(&mut bytes, 0, 0, 4);
        let t = parse(&s, &bytes);
        assert_eq!(t.lookup(b"foo", |_| true), None);
        assert_eq!(t.violations(), [Violation::GnuHashNoBuckets]);
        // No bloom words: the buckets move up to 16, and the filter passes everything.
        let mut bytes = b.bytes[..16].to_vec();
        bytes.extend_from_slice(&b.bytes[b.bloom_end..]);
        s.put(&mut bytes, 8, 0, 4);
        let t = parse(&s, &bytes);
        for n in NAMES {
            assert!(find(&t, &b.names, n).is_some(), "{n}");
        }
        assert_eq!(t.violations(), [Violation::GnuHashBloomWords { words: 0 }]);
        // Three words: reported, and no index leaves the three.
        let b3 = build(&s, &NAMES, 3, 1, 3, 6);
        let t = parse(&s, &b3.bytes);
        assert_eq!(t.violations(), [Violation::GnuHashBloomWords { words: 3 }]);
        for n in NAMES {
            let _ = find(&t, &b3.names, n);
        }
        // Shifts of the word width and above.
        for shift in [32, 33, 64, u32::MAX] {
            let b = build(&s, &NAMES, 3, 1, 2, shift);
            let t = parse(&s, &b.bytes);
            for n in NAMES {
                assert!(find(&t, &b.names, n).is_some(), "shift {shift} {n}");
            }
        }
    }
}

#[test]
fn bad_buckets_and_an_unterminated_chain() {
    for s in all_specs() {
        let b = build(&s, &NAMES, 1, 4, 1, 6);
        let mut bytes = b.bytes.clone();
        s.put(&mut bytes, b.bloom_end, 2, 4);
        let t = parse(&s, &bytes);
        assert_eq!(t.lookup(b"foo", |_| true), None);
        assert_eq!(
            t.violations(),
            [Violation::GnuHashBucketBelowSymoffset {
                bucket: 0,
                index: 2
            }]
        );
        // The last chain word loses its end mark: the walk stops at the end of the bytes.
        let mut bytes = b.bytes.clone();
        let at = bytes.len() - if s.data == 2 { 1 } else { 4 };
        bytes[at] &= !1;
        let t = parse(&s, &bytes);
        let asked = Cell::new(0u32);
        assert_eq!(
            t.lookup(b.names.last().unwrap().as_bytes(), |_| {
                asked.set(asked.get() + 1);
                false
            }),
            None
        );
        assert_eq!(asked.get(), 1);
        assert_eq!(
            t.violations(),
            [Violation::GnuHashChainUnterminated { index: 4 }]
        );
        // A bucket far past the chain.
        let mut bytes = b.bytes.clone();
        s.put(&mut bytes, b.bloom_end, u64::from(u32::MAX), 4);
        let t = parse(&s, &bytes);
        assert_eq!(t.lookup(b"foo", |_| true), None);
        assert_eq!(
            t.violations(),
            [Violation::GnuHashChainUnterminated { index: u32::MAX }]
        );
    }
}

#[test]
fn truncation_and_absurd_counts_are_errors() {
    for s in all_specs() {
        let b = build(&s, &NAMES, 3, 1, 2, 6);
        for len in 0..b.bytes.len() {
            let r = GnuHash::parse(&b.bytes[..len], class(&s), data(&s));
            if len < b.buckets_end {
                assert!(matches!(r, Err(Error::Truncated { .. })), "{len}");
            } else {
                let t = r.unwrap();
                assert_eq!(t.chain_len(), ((len - b.buckets_end) / 4) as u64);
                for n in NAMES {
                    let _ = find(&t, &b.names, n);
                }
                let _ = t.violations();
            }
        }
        for field in [0, 8] {
            for count in [0x1000, 0x4000_0000, u64::from(u32::MAX)] {
                let mut bytes = b.bytes.clone();
                s.put(&mut bytes, field, count, 4);
                assert!(matches!(
                    GnuHash::parse(&bytes, class(&s), data(&s)),
                    Err(Error::Truncated { .. })
                ));
            }
        }
    }
}

#[test]
fn flipped_bytes_never_panic_and_stay_bounded() {
    for s in all_specs() {
        let b = build(&s, &NAMES, 3, 2, 2, 6);
        for at in 0..b.bytes.len() {
            for mask in [0x01u8, 0x80, 0xff] {
                let mut bytes = b.bytes.clone();
                bytes[at] ^= mask;
                let Ok(t) = GnuHash::parse(&bytes, class(&s), data(&s)) else {
                    continue;
                };
                for n in NAMES {
                    let mut asked = 0u64;
                    let _ = t.lookup(n.as_bytes(), |_| {
                        asked += 1;
                        false
                    });
                    assert!(asked <= t.chain_len());
                }
                let _ = t.violations();
            }
        }
    }
}

/// An image with the table as a `SHT_GNU_HASH` section at `DATA`, and reachable through `DT_GNU_HASH` in a
/// `PT_DYNAMIC` segment at `DATA + 0x400`, inside one `PT_LOAD` that maps file offset 0 at `BASE`.
fn image(s: &Spec, table: &[u8], dt_addr: u64, load_filesz: u64, sh_type: u32) -> Vec<u8> {
    let entry = if s.is32() { 8 } else { 16 };
    let dyn_at = DATA + 0x400;
    let total = dyn_at + 2 * entry;
    let phs = [
        Ph {
            p_type: 1,
            vaddr: BASE,
            filesz: load_filesz,
            memsz: load_filesz,
            ..Ph::default()
        },
        Ph {
            p_type: 2,
            offset: dyn_at as u64,
            filesz: 2 * entry as u64,
            ..Ph::default()
        },
    ];
    let shs = [
        Sh::default(),
        Sh {
            sh_type,
            offset: DATA as u64,
            size: table.len() as u64,
            ..Sh::default()
        },
    ];
    let mut v = s.build(&phs, &shs, total);
    v[DATA..DATA + table.len()].copy_from_slice(table);
    s.put(&mut v, dyn_at, DT_GNU_HASH as u64, entry / 2);
    s.put(&mut v, dyn_at + entry / 2, dt_addr, entry / 2);
    v
}

fn section_table<'a>(elf: &Elf<'a>) -> Result<Option<GnuHash<'a>>, Error> {
    elf.gnu_hash(&elf.section_headers().unwrap().get(1).unwrap())
}

fn dynamic_table<'a>(elf: &Elf<'a>) -> Result<Option<GnuHash<'a>>, Error> {
    let d = elf.dynamic().unwrap().unwrap();
    elf.gnu_hash_from_dynamic(&d)
}

#[test]
fn reached_by_section_and_by_dt_gnu_hash() {
    assert_eq!((SHT_GNU_HASH, DT_GNU_HASH), (0x6fff_fff6, 0x6fff_fef5));
    for s in all_specs() {
        let b = build(&s, &NAMES, 3, 1, 2, 6);
        let v = image(&s, &b.bytes, BASE + DATA as u64, 0x900, 0x6fff_fff6);
        let elf = Elf::parse(&v).unwrap();
        let by_section = section_table(&elf).unwrap().unwrap();
        let by_tag = dynamic_table(&elf).unwrap().unwrap();
        assert_eq!(by_section.chain_len(), NAMES.len() as u64);
        // To the end of the file-backed part of the segment, or of the file when that is shorter.
        let end = v.len().min(0x900);
        assert_eq!(
            by_tag.chain_len(),
            ((end - DATA - b.buckets_end) / 4) as u64
        );
        for t in [by_section, by_tag] {
            for n in NAMES {
                assert!(find(&t, &b.names, n).is_some(), "{n}");
            }
        }
        // A segment that ends inside the file bounds the table too.
        let v = image(
            &s,
            &b.bytes,
            BASE + DATA as u64,
            (DATA + b.buckets_end + 8) as u64,
            0x6fff_fff6,
        );
        let t = dynamic_table(&Elf::parse(&v).unwrap()).unwrap().unwrap();
        assert_eq!(t.chain_len(), 2);
    }
}

#[test]
fn section_and_tag_failures() {
    let s = Spec::elf64();
    let b = build(&s, &NAMES, 3, 1, 2, 6);
    // Another section type.
    let v = image(&s, &b.bytes, BASE + DATA as u64, 0x900, 5);
    assert!(section_table(&Elf::parse(&v).unwrap()).unwrap().is_none());
    // Unmapped addresses, including the first one past the segment.
    for addr in [0, BASE - 1, BASE + 0x900, u64::MAX] {
        let v = image(&s, &b.bytes, addr, 0x900, 0x6fff_fff6);
        assert!(
            matches!(
                dynamic_table(&Elf::parse(&v).unwrap()),
                Err(Error::NotMapped { .. })
            ),
            "{addr:#x}"
        );
    }
    // A segment too short for the header or the buckets.
    for filesz in [DATA + 8, DATA + b.buckets_end - 1] {
        let v = image(&s, &b.bytes, BASE + DATA as u64, filesz as u64, 0x6fff_fff6);
        assert!(matches!(
            dynamic_table(&Elf::parse(&v).unwrap()),
            Err(Error::Truncated { .. })
        ));
    }
    // A load segment that claims more than the file holds, and an address past the file.
    let v = image(&s, &b.bytes, BASE + 0x10_0000, 0x20_0000, 0x6fff_fff6);
    assert!(dynamic_table(&Elf::parse(&v).unwrap()).is_err());
    // No tag.
    let mut v = image(&s, &b.bytes, BASE + DATA as u64, 0x900, 0x6fff_fff6);
    s.put(&mut v, DATA + 0x400, 4, 8);
    assert!(dynamic_table(&Elf::parse(&v).unwrap()).unwrap().is_none());
}

/// What a linker writes when it exports nothing (measured on real files): one empty bucket, `symoffset` 1, no chain at
/// all, although undefined symbols follow index 1.
#[test]
fn an_empty_table_has_no_chain() {
    for s in all_specs() {
        let b = build(&s, &[], 1, 1, 1, 6);
        assert_eq!(b.bytes.len(), 16 + if s.is32() { 4 } else { 8 } + 4);
        let t = parse(&s, &b.bytes);
        assert_eq!((t.chain_len(), t.chain_value(1)), (0, None));
        assert_eq!(t.lookup(b"printf", |_| true), None);
        assert_eq!(t.violations(), []);
    }
}
