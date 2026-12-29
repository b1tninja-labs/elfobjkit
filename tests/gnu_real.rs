//! `crate::gnu` against GNU `readelf -n -W` and `readelf -l -W` over every ELF file of a WSL share. Read-only on the
//! distribution: files are read through the share and by `readelf`. `ELFOBJKIT_GNU_STEP` (optional, default 1) takes
//! every n-th file.
//!
//! `readelf` decodes property types into words this crate has no source for, so a property list is compared by count and
//! order, by the printed label standing for one `pr_type` everywhere (and the reverse, per machine), by the stack size,
//! and by the number of printed flag words being the number of bits set in the 4-byte data.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Read;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use elfobjkit::Elf;
use elfobjkit::gnu::GnuProperty;
use elfobjkit::note::Note;

/// The segment names the extensions document defines, as `readelf` prints them.
const SEGMENT_NAMES: [&str; 5] = [
    "GNU_EH_FRAME",
    "GNU_STACK",
    "GNU_RELRO",
    "GNU_PROPERTY",
    "GNU_SFRAME",
];

#[derive(Default)]
struct Tally {
    files: u64,
    segments: u64,
    gnu_segments: BTreeMap<String, u64>,
    gnu_notes: BTreeMap<String, u64>,
    build_ids: u64,
    abi_tags: u64,
    property_notes: u64,
    properties: u64,
    flag_words: u64,
    /// label -> (machine, `pr_type`)
    labels: BTreeSet<(String, u16, u32)>,
    mismatches: Vec<String>,
}

impl Tally {
    fn merge(&mut self, o: Self) {
        self.files += o.files;
        self.segments += o.segments;
        for (k, v) in o.gnu_segments {
            *self.gnu_segments.entry(k).or_default() += v;
        }
        for (k, v) in o.gnu_notes {
            *self.gnu_notes.entry(k).or_default() += v;
        }
        self.build_ids += o.build_ids;
        self.abi_tags += o.abi_tags;
        self.property_notes += o.property_notes;
        self.properties += o.properties;
        self.flag_words += o.flag_words;
        self.labels.extend(o.labels);
        self.mismatches.extend(o.mismatches);
    }
}

#[derive(Default)]
struct Listing {
    segments: Vec<String>,
    /// The printed type of each note owned by `GNU`, with the rest of its line.
    notes: Vec<(String, String)>,
}

fn parse(lines: &[&str]) -> Listing {
    let mut l = Listing::default();
    let mut in_segments = false;
    for line in lines {
        if line.starts_with("Program Headers:") {
            in_segments = true;
        } else if in_segments {
            let t = line.trim();
            if t.is_empty() || t.starts_with("Section to Segment") {
                in_segments = false;
            } else if !t.starts_with('[') && !t.starts_with("Type ") {
                l.segments
                    .push(t.split_whitespace().next().unwrap_or("").to_owned());
            }
        } else if let Some(rest) = line.strip_prefix("  GNU ") {
            let mut parts = rest.split('\t');
            parts.next();
            let kind = parts.next().unwrap_or("");
            let kind = kind.split_whitespace().next().unwrap_or("").to_owned();
            let detail = parts.collect::<Vec<_>>().join("\t").trim().to_owned();
            l.notes.push((kind, detail));
        }
    }
    l
}

/// `readelf`'s property text as (label, words).
fn property_labels(text: &str) -> Vec<(String, Vec<&str>)> {
    let mut out: Vec<(String, Vec<&str>)> = Vec::new();
    for piece in text.split(", ") {
        if let Some((label, word)) = piece.split_once(": ") {
            out.push((label.to_owned(), vec![word]));
        } else if let Some(label) = piece.strip_suffix(':') {
            // A label with no words: the line's trailing space was trimmed.
            out.push((label.to_owned(), Vec::new()));
        } else if piece.starts_with("no copy on protected")
            || piece.starts_with('<') && out.is_empty()
        {
            out.push((piece.to_owned(), Vec::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push(piece);
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The GNU notes in the order `readelf` lists them: by sections, or by segments when there are no sections.
fn gnu_notes<'a>(elf: &Elf<'a>) -> Result<Vec<Note<'a>>, elfobjkit::Error> {
    let shs = elf.section_headers()?;
    let mut out = Vec::new();
    let mut take = |walk: Option<elfobjkit::note::Notes<'a>>| -> Result<(), elfobjkit::Error> {
        for n in walk.into_iter().flatten() {
            let n = n?;
            if n.name == b"GNU" {
                out.push(n);
            }
        }
        Ok(())
    };
    if shs.is_empty() {
        for ph in elf.program_headers()?.iter() {
            take(elf.segment_notes(&ph)?)?;
        }
    } else {
        for sh in shs.iter() {
            take(elf.section_notes(&sh)?)?;
        }
    }
    Ok(out)
}

fn compare_properties(
    t: &mut Tally,
    path: &str,
    machine: u16,
    ours: &[GnuProperty<'_>],
    theirs: &str,
) {
    let theirs = property_labels(theirs);
    if theirs.len() != ours.len() {
        t.mismatches.push(format!(
            "{path}: {} properties, readelf {theirs:?}",
            ours.len()
        ));
        return;
    }
    for (p, (label, words)) in ours.iter().zip(theirs) {
        t.properties += 1;
        t.labels.insert((label.clone(), machine, p.pr_type));
        if let Some(size) = p.stack_size() {
            if words != [format!("{size:#x}")] {
                t.mismatches
                    .push(format!("{path}: stack size {size:#x}, readelf {words:?}"));
            }
        } else if let Ok(word) = <[u8; 4]>::try_from(p.data) {
            // Byte order does not change the number of bits set.
            let bits = u32::from_le_bytes(word).count_ones() as usize;
            // `<None>` or nothing at all is printed for a word with no bit set.
            let printed = words
                .iter()
                .filter(|w| !w.is_empty() && **w != "<None>")
                .count();
            t.flag_words += 1;
            if bits != printed {
                t.mismatches.push(format!(
                    "{path}: {bits} bits in {:x} {:?}, readelf {words:?}",
                    p.pr_type, p.data
                ));
            }
        }
    }
}

fn compare_notes(t: &mut Tally, path: &str, elf: &Elf<'_>, l: &Listing) {
    let notes = match gnu_notes(elf) {
        Ok(n) => n,
        Err(e) => {
            t.mismatches.push(format!("{path}: notes: {e:?}"));
            return;
        }
    };
    if notes.len() != l.notes.len() {
        t.mismatches.push(format!(
            "{path}: {} GNU notes, readelf {}",
            notes.len(),
            l.notes.len()
        ));
        return;
    }
    let mut first_id = None;
    for (n, (kind, detail)) in notes.iter().zip(&l.notes) {
        let name = n.gnu_type_name();
        if name.map(|x| format!("NT_{x}")).as_ref() != Some(kind) {
            t.mismatches
                .push(format!("{path}: note {name:?}, readelf {kind}"));
        }
        let Some(name) = name else { continue };
        *t.gnu_notes.entry(name.to_owned()).or_default() += 1;
        if let Some(id) = detail.strip_prefix("Build ID: ") {
            first_id.get_or_insert(id.to_owned());
        }
        match elf.gnu_abi_tag(n) {
            Ok(Some(a)) => {
                t.abi_tags += 1;
                let os = a.os_name().unwrap_or("?");
                let want = format!("OS: {os}, ABI: {}.{}.{}", a.major, a.minor, a.patch);
                if !want.eq_ignore_ascii_case(detail) {
                    t.mismatches
                        .push(format!("{path}: {want}, readelf {detail}"));
                }
            }
            Ok(None) => {}
            Err(e) => t.mismatches.push(format!("{path}: ABI tag: {e:?}")),
        }
        if let Some(props) = elf.gnu_properties(n) {
            t.property_notes += 1;
            match props.collect::<Result<Vec<_>, _>>() {
                Ok(ours) => match detail.strip_prefix("Properties: ") {
                    Some(theirs) => {
                        compare_properties(t, path, elf.header().machine, &ours, theirs);
                    }
                    None => t.mismatches.push(format!("{path}: readelf {detail:?}")),
                },
                Err(e) => t.mismatches.push(format!("{path}: properties: {e:?}")),
            }
        }
    }
    match elf.build_id() {
        Ok(id) => {
            t.build_ids += u64::from(id.is_some());
            let ours = id.map(hex);
            if ours != first_id {
                t.mismatches
                    .push(format!("{path}: build id {ours:?}, readelf {first_id:?}"));
            }
        }
        Err(e) => t.mismatches.push(format!("{path}: build id: {e:?}")),
    }
}

fn compare(path: &str, bytes: &[u8], l: &Listing) -> Tally {
    let mut t = Tally {
        files: 1,
        ..Tally::default()
    };
    let elf = match Elf::parse(bytes) {
        Ok(e) => e,
        Err(e) => {
            t.mismatches.push(format!("{path}: {e:?}"));
            return t;
        }
    };
    match elf.program_headers() {
        Ok(phs) => {
            if phs.len() != l.segments.len() as u64 {
                t.mismatches.push(format!(
                    "{path}: {} segments, readelf {}",
                    phs.len(),
                    l.segments.len()
                ));
            }
            for (ph, theirs) in phs.iter().zip(&l.segments) {
                t.segments += 1;
                let want = SEGMENT_NAMES
                    .contains(&theirs.as_str())
                    .then_some(theirs.as_str());
                if ph.gnu_type_name() != want {
                    t.mismatches.push(format!(
                        "{path}: segment {:#x} is {:?}, readelf {theirs}",
                        ph.p_type,
                        ph.gnu_type_name()
                    ));
                }
                if let Some(n) = ph.gnu_type_name() {
                    *t.gnu_segments.entry(n.to_owned()).or_default() += 1;
                }
            }
        }
        Err(e) => t.mismatches.push(format!("{path}: {e:?}")),
    }
    compare_notes(&mut t, path, &elf, l);
    t
}

// ---------------------------------------------------------------- running readelf

fn split_share(dir: &str) -> Option<(String, String)> {
    let d = dir.replace('\\', "/");
    let rest = d
        .strip_prefix("//wsl$/")
        .or_else(|| d.strip_prefix("//wsl.localhost/"))?;
    let (distro, path) = rest.split_once('/').unwrap_or((rest, ""));
    Some((
        distro.to_owned(),
        format!("/{}", path.trim_end_matches('/')),
    ))
}

fn wsl(distro: &str, args: &[&str]) -> String {
    let out = Command::new("wsl")
        .args(["-d", distro, "--exec", "env", "LC_ALL=C.UTF-8"])
        .args(args)
        .output()
        .expect("run wsl");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Every ELF file under `root` that is not an archive member.
fn list(distro: &str, root: &str) -> Vec<String> {
    let script = "find \"$1\" -path '*/wsl/drivers' -prune -o -type f -readable -print0 2>/dev/null | xargs -0 -n500 readelf -h 2>/dev/null";
    let text = wsl(distro, &["sh", "-c", script, "sh", root]);
    let mut path = "";
    let mut out = BTreeSet::new();
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("File: ") {
            path = p;
        } else if line.trim().starts_with("Machine:")
            && !(path.ends_with(')') && (path.contains(".a(") || path.contains(".rlib(")))
        {
            out.insert(path.to_owned());
        }
    }
    out.into_iter().collect()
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

/// One `readelf` run over several files, split at its `File:` lines.
fn run_batch(distro: &str, batch: &[String]) -> Tally {
    let mut args = vec!["readelf", "-n", "-l", "-W"];
    args.extend(batch.iter().map(String::as_str));
    let text = wsl(distro, &args);
    let mut blocks: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    // A run over one file prints no `File:` line.
    let mut path = batch[0].as_str();
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("File: ") {
            path = p;
        } else {
            blocks.entry(path).or_default().push(line);
        }
    }
    let mut t = Tally::default();
    for path in batch {
        let unc = format!("\\\\wsl$\\{distro}{}", path.replace('/', "\\"));
        match (read_chunked(&unc), blocks.get(path.as_str())) {
            (Ok(bytes), Some(lines)) => t.merge(compare(path, &bytes, &parse(lines))),
            (Ok(_), None) => t.mismatches.push(format!("{path}: no readelf output")),
            (Err(e), _) => t.mismatches.push(format!("{path}: {e}")),
        }
    }
    t
}

#[test]
#[ignore = "needs ELFOBJKIT_REAL_DIR"]
fn gnu_names_and_notes_agree_with_readelf() {
    let dir = std::env::var("ELFOBJKIT_REAL_DIR").expect("ELFOBJKIT_REAL_DIR");
    let (distro, root) = split_share(&dir).expect("ELFOBJKIT_REAL_DIR must be a WSL share");
    let step: usize = std::env::var("ELFOBJKIT_GNU_STEP")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1)
        .max(1);
    let files: Vec<String> = list(&distro, &root).into_iter().step_by(step).collect();
    assert!(!files.is_empty(), "no ELF file under {dir}");
    let batches: Vec<&[String]> = files.chunks(40).collect();
    let next = AtomicUsize::new(0);
    let total = Mutex::new(Tally::default());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                while let Some(batch) = batches.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let t = run_batch(&distro, batch);
                    total.lock().unwrap().merge(t);
                }
            });
        }
    });
    let mut t = total.into_inner().unwrap();
    let mut by_label: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    let mut by_type: BTreeMap<(u16, u32), BTreeSet<&str>> = BTreeMap::new();
    for (label, machine, ty) in &t.labels {
        by_label.entry(label).or_default().insert(*ty);
        by_type.entry((*machine, *ty)).or_default().insert(label);
    }
    eprintln!("property labels: {by_label:x?}");
    for (k, v) in &by_label {
        if v.len() != 1 {
            t.mismatches.push(format!("label {k} stands for {v:x?}"));
        }
    }
    for (k, v) in &by_type {
        if v.len() != 1 {
            t.mismatches
                .push(format!("type {k:x?} is printed as {v:?}"));
        }
    }
    eprintln!(
        "files listed: {}; compared: {}; program headers: {}; GNU segments: {:?}; GNU notes: {:?}; build ids: {}; ABI tags: {}; property notes: {}; properties: {} ({} flag words); disagreements: {}",
        files.len(),
        t.files,
        t.segments,
        t.gnu_segments,
        t.gnu_notes,
        t.build_ids,
        t.abi_tags,
        t.property_notes,
        t.properties,
        t.flag_words,
        t.mismatches.len()
    );
    assert!(
        t.mismatches.is_empty(),
        "{} disagreements:\n{}",
        t.mismatches.len(),
        t.mismatches[..t.mismatches.len().min(60)].join("\n")
    );
}

#[test]
fn parsers_of_readelf_text_are_exact() {
    let l = parse(&[
        "Program Headers:",
        "  Type           Offset   VirtAddr",
        "  INTERP         0x0003ac",
        "      [Requesting program interpreter: /lib64/ld-linux-x86-64.so.2]",
        "  GNU_STACK      0x000000",
        "",
        "Displaying notes found in: .note.ABI-tag",
        "  GNU                  0x00000010\tNT_GNU_ABI_TAG (ABI version tag)\t    OS: Linux, ABI: 4.4.0",
    ]);
    assert_eq!(l.segments, ["INTERP", "GNU_STACK"]);
    assert_eq!(
        l.notes,
        [(
            "NT_GNU_ABI_TAG".to_owned(),
            "OS: Linux, ABI: 4.4.0".to_owned()
        )]
    );
    let p = property_labels(
        "x86 feature: IBT, SHSTK, no copy on protected, stack size: 0x10, x86 ISA used:",
    );
    assert_eq!(
        p,
        [
            ("x86 feature".to_owned(), vec!["IBT", "SHSTK"]),
            ("no copy on protected".to_owned(), vec![]),
            ("stack size".to_owned(), vec!["0x10"]),
            ("x86 ISA used".to_owned(), vec![]),
        ]
    );
}
