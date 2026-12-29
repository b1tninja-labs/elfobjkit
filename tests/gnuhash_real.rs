//! The GNU hash table over real files (gated on `ELFOBJKIT_REAL_DIR`, read-only, nothing copied). Every ELF file with a
//! `SHT_GNU_HASH` section or a `DT_GNU_HASH` tag: each defined, non-local `.dynsym` symbol from `symoffset` on is found
//! by name, names that are not there are not, and what `gnu-gabi` leaves open is measured. `ELFOBJKIT_REAL_REPORT`
//! (optional, outside the repository) receives one tab-separated line per table with its chain-length histogram.
//! `ELFOBJKIT_REAL_LIST` (optional) is a file of paths, one per line, read instead of walking the directory: listing a
//! large tree is slow over a network or WSL share, and can be done on the machine that holds it.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use elfobjkit::Elf;
use elfobjkit::gnuhash::{DT_GNU_HASH, GnuHash, SHT_GNU_HASH, gnu_hash};
use elfobjkit::symbol::Symbol;

#[derive(Default)]
struct Totals {
    elf: u64,
    unopenable: u64,
    tables: u64,
    empty_tables: u64,
    by_tag: u64,
    must_find: u64,
    absent: u64,
    undefined_covered: u64,
    below_undefined_named: u64,
    local_covered: u64,
    chain_words: u64,
    report: Vec<String>,
    problems: Vec<String>,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&e.path(), out),
            Ok(t) if t.is_file() => out.push(e.path()),
            _ => {}
        }
    }
}

/// A symbol index of a table read from a file of this run.
fn index32(i: usize) -> u32 {
    u32::try_from(i).expect("fewer than 2^32 symbols")
}

/// The chain length of every bucket, as a length to bucket-count map.
fn histogram(t: &GnuHash<'_>) -> BTreeMap<u32, u32> {
    let mut h = BTreeMap::new();
    for b in 0..t.nbuckets() {
        let first = t.bucket(b).unwrap();
        let mut len = 0;
        if first != 0 {
            let mut s = first;
            while let Some(v) = t.chain_value(s) {
                len += 1;
                if v & 1 != 0 {
                    break;
                }
                s += 1;
            }
        }
        *h.entry(len).or_insert(0) += 1;
    }
    h
}

/// The table found through `DT_GNU_HASH` reads as the section's does, as far as the section goes.
fn compare_with_tag(path: &str, table: &GnuHash<'_>, d: &GnuHash<'_>, t: &mut Totals) {
    let header = |h: &GnuHash<'_>| {
        (
            h.nbuckets(),
            h.symoffset(),
            h.bloom_words(),
            h.bloom_shift(),
        )
    };
    let end = u64::from(table.symoffset()) + table.chain_len();
    let same = header(table) == header(d)
        && (0..table.bloom_words()).all(|i| d.bloom_word(i) == table.bloom_word(i))
        && (0..table.nbuckets()).all(|b| d.bucket(b) == table.bucket(b))
        && (u64::from(table.symoffset())..end)
            .all(|i| u32::try_from(i).is_ok_and(|i| d.chain_value(i) == table.chain_value(i)));
    if !same {
        t.problems
            .push(format!("{path}: the tag's table differs from the section"));
    }
}

/// A table with entries: one chain word per symbol from `symoffset` on, in bucket order, and every defined non-local one
/// found by name.
fn check_symbols(
    path: &str,
    table: &GnuHash<'_>,
    symbols: &[Symbol],
    names: &[&[u8]],
    t: &mut Totals,
) {
    let so = table.symoffset() as usize;
    if table.chain_len() != (names.len() - so) as u64 {
        t.problems.push(format!(
            "{path}: {} chain words, {} symbols, symoffset {so}",
            table.chain_len(),
            names.len()
        ));
    }
    let mut previous = 0;
    for (i, sym) in symbols.iter().enumerate().skip(so) {
        let index = index32(i);
        let name = names[i];
        let hash = gnu_hash(name);
        t.chain_words += 1;
        if table.chain_value(index).map(|v| v | 1) != Some(hash | 1) {
            t.problems
                .push(format!("{path}: symbol {i} chain word is not its hash"));
        }
        let bucket = hash % table.nbuckets();
        if bucket < previous {
            t.problems
                .push(format!("{path}: symbol {i} is out of bucket order"));
        }
        previous = bucket;
        if sym.shndx == 0 {
            t.undefined_covered += 1;
        }
        if sym.bind() == 0 {
            t.local_covered += 1;
        }
        if sym.shndx == 0 || sym.bind() == 0 {
            continue;
        }
        t.must_find += 1;
        let by_name = table.lookup(name, |j| names.get(j as usize) == Some(&name));
        let exact = table.lookup(name, |j| j == index);
        if by_name.is_none() || exact != Some(index) {
            t.problems.push(format!(
                "{path}: symbol {i} {} not found ({by_name:?}, {exact:?})",
                String::from_utf8_lossy(name)
            ));
        }
    }
}

/// Names that are not among the covered symbols: near misses and every uncovered symbol's name.
fn check_absent(path: &str, table: &GnuHash<'_>, names: &[&[u8]], t: &mut Totals) {
    let so = table.symoffset() as usize;
    let covered: HashSet<&[u8]> = names.iter().skip(so).copied().collect();
    let mut probes: Vec<Vec<u8>> = names
        .iter()
        .flat_map(|n| {
            let mut longer = n.to_vec();
            longer.push(b'_');
            let mut other = b"_q".to_vec();
            other.extend_from_slice(n);
            [longer, other, n[..n.len().saturating_sub(1)].to_vec()]
        })
        .collect();
    probes.extend(names.iter().take(so).map(|n| n.to_vec()));
    for p in probes {
        if covered.contains(p.as_slice()) {
            continue;
        }
        t.absent += 1;
        let got = table.lookup(&p, |j| names.get(j as usize) == Some(&p.as_slice()));
        if let Some(j) = got {
            t.problems.push(format!("{path}: absent name found at {j}"));
        }
    }
}

fn check(path: &str, elf: &Elf<'_>, t: &mut Totals) {
    let shs = match elf.section_headers() {
        Ok(s) => s,
        Err(e) => return t.problems.push(format!("{path}: sections: {e}")),
    };
    let tag_table = match elf.dynamic() {
        Ok(Some(d)) if d.value_of(DT_GNU_HASH).is_some() => match elf.gnu_hash_from_dynamic(&d) {
            Ok(h) => h,
            Err(e) => {
                t.problems.push(format!("{path}: DT_GNU_HASH: {e}"));
                None
            }
        },
        _ => None,
    };
    let Some(sh) = shs.iter().find(|s| s.sh_type == SHT_GNU_HASH) else {
        if tag_table.is_some() {
            t.problems.push(format!("{path}: tag without section"));
        }
        return;
    };
    let table = match elf.gnu_hash(&sh) {
        Ok(h) => h.unwrap(),
        Err(e) => return t.problems.push(format!("{path}: section: {e}")),
    };
    let syms = match elf.symbol_table_at(u64::from(sh.link)) {
        Ok(s) => s,
        Err(e) => return t.problems.push(format!("{path}: sh_link symbols: {e}")),
    };
    t.tables += 1;
    let violations = table.violations();
    if !violations.is_empty() {
        t.problems.push(format!("{path}: {violations:?}"));
    }
    let symbols: Vec<Symbol> = syms.iter().collect();
    let names: Vec<&[u8]> = symbols
        .iter()
        .map(|s| syms.name(s).ok().flatten().unwrap_or(b""))
        .collect();
    let so = table.symoffset() as usize;
    if so > names.len() {
        return t
            .problems
            .push(format!("{path}: symoffset {so} above the symbol count"));
    }
    if let Some(d) = tag_table {
        t.by_tag += 1;
        compare_with_tag(path, &table, &d, t);
    }
    t.below_undefined_named += symbols
        .iter()
        .take(so)
        .filter(|s| s.shndx == 0 && s.name != 0)
        .count() as u64;
    // Every bucket empty: the linker writes no chain, whatever symbols follow `symoffset`.
    if (0..table.nbuckets()).all(|b| table.bucket(b) == Some(0)) {
        t.empty_tables += 1;
        let defined = symbols
            .iter()
            .skip(so)
            .any(|s| s.shndx != 0 && s.bind() != 0);
        if defined {
            t.problems
                .push(format!("{path}: empty table with a defined symbol covered"));
        }
    } else {
        check_symbols(path, &table, &symbols, &names, t);
    }
    check_absent(path, &table, &names, t);
    let mut line = format!(
        "{path}\t{}\t{}\t{}\t{}\t",
        table.nbuckets(),
        table.symoffset(),
        table.bloom_words(),
        table.bloom_shift()
    );
    for (len, n) in histogram(&table) {
        let _ = write!(line, "{len}:{n},");
    }
    t.report.push(line);
}

#[test]
#[ignore = "needs ELFOBJKIT_REAL_DIR"]
fn every_covered_symbol_in_the_directory_is_found() {
    let dir = PathBuf::from(
        std::env::var_os("ELFOBJKIT_REAL_DIR").expect("ELFOBJKIT_REAL_DIR is not set"),
    );
    let mut files = Vec::new();
    match std::env::var_os("ELFOBJKIT_REAL_LIST") {
        Some(list) => files.extend(
            fs::read_to_string(list)
                .expect("read the list")
                .lines()
                .map(PathBuf::from),
        ),
        None => walk(&dir, &mut files),
    }
    let next = AtomicUsize::new(0);
    let totals = Mutex::new(Totals::default());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = files.get(i) else { break };
                    if i % 500 == 0 {
                        eprintln!("{i} of {} files", files.len());
                    }
                    let mut magic = [0u8; 4];
                    match fs::File::open(path).and_then(|mut f| f.read_exact(&mut magic)) {
                        Ok(()) if magic == *b"\x7fELF" => {}
                        Err(e) if e.kind() != std::io::ErrorKind::UnexpectedEof => {
                            totals.lock().unwrap().unopenable += 1;
                            continue;
                        }
                        _ => continue,
                    }
                    let shown = path.display().to_string();
                    let mut one = Totals {
                        elf: 1,
                        ..Totals::default()
                    };
                    match fs::read(path) {
                        Ok(bytes) => match Elf::parse(&bytes) {
                            Ok(elf) => check(&shown, &elf, &mut one),
                            Err(e) => one.problems.push(format!("{shown}: parse: {e}")),
                        },
                        Err(e) => one.problems.push(format!("{shown}: read: {e}")),
                    }
                    let mut t = totals.lock().unwrap();
                    t.elf += one.elf;
                    t.tables += one.tables;
                    t.empty_tables += one.empty_tables;
                    t.by_tag += one.by_tag;
                    t.must_find += one.must_find;
                    t.absent += one.absent;
                    t.undefined_covered += one.undefined_covered;
                    t.below_undefined_named += one.below_undefined_named;
                    t.local_covered += one.local_covered;
                    t.chain_words += one.chain_words;
                    t.report.append(&mut one.report);
                    t.problems.append(&mut one.problems);
                }
            });
        }
    });
    let mut t = totals.into_inner().unwrap();
    t.report.sort();
    t.problems.sort();
    if let Some(p) = std::env::var_os("ELFOBJKIT_REAL_REPORT") {
        let mut s = t.report.join("\n");
        let _ = write!(s, "\n== problems\n{}\n", t.problems.join("\n"));
        fs::write(p, s).expect("write the report");
    }
    eprintln!(
        "ELF files {}; files that could not be opened or read {}; GNU hash tables {} (also reached by DT_GNU_HASH: {}); symbols that must be found {}; absent \
         names probed {}; chain words checked {}; covered symbols that are undefined {}, local {}; tables with every \
         bucket empty {}; named undefined symbols below symoffset {}; problems {}",
        t.elf,
        t.unopenable,
        t.tables,
        t.by_tag,
        t.must_find,
        t.absent,
        t.chain_words,
        t.undefined_covered,
        t.local_covered,
        t.empty_tables,
        t.below_undefined_named,
        t.problems.len()
    );
    assert!(t.tables > 0, "no GNU hash table: nothing was measured");
    assert!(
        t.problems.is_empty(),
        "{}",
        t.problems[..t.problems.len().min(40)].join("\n")
    );
}
