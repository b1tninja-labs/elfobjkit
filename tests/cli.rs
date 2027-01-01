//! The `cli.*` rows of `ROADMAP.md`: the built `elfobj` command run on crafted files. Images are hand-built from
//! `docs/sources.md` E2 and E25 (`tests/common/mod.rs`); none is from a real file.

#[allow(dead_code)]
mod common;

use common::{DATA, Ph, Sh, Spec, all_specs};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const INTERP: u32 = 3;
const DYNAMIC: u32 = 2;
const LOAD: u32 = 1;

const NEEDED: i64 = 1;
const STRTAB: i64 = 5;
const STRSZ: i64 = 10;
const SONAME: i64 = 14;
const RPATH: i64 = 15;
const RUNPATH: i64 = 29;
const FLAGS_1: i64 = 0x6fff_fffb;

/// Where the parts of [`Image`] go. The whole file is loaded at `VADDR`.
const STR_AT: usize = 0x1000;
const VADDR: u64 = 0x10000;

/// A fresh directory for one test.
fn dir(test: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-{test}"));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn run_in<S: AsRef<OsStr>>(d: &PathBuf, args: &[S]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_elfobj"))
        .current_dir(d)
        .args(args)
        .output()
        .unwrap()
}

/// Runs `elfobj dynamic --json` on `files` in `d`: the exit code and the lines.
fn dynamic(d: &PathBuf, files: &[&str]) -> (i32, Vec<String>) {
    let mut args = vec!["dynamic", "--json"];
    args.extend_from_slice(files);
    let out = run_in(d, &args);
    let text = String::from_utf8(out.stdout).expect("output is UTF-8");
    assert!(text.is_empty() || text.ends_with('\n'), "{text}");
    assert!(out.stderr.is_empty(), "{:?}", String::from_utf8(out.stderr));
    (
        out.status.code().unwrap(),
        text.split_terminator('\n').map(str::to_owned).collect(),
    )
}

/// The one line for `image`, and the exit code.
fn one(test: &str, image: &[u8]) -> (i32, String) {
    let d = dir(test);
    fs::write(d.join("f"), image).unwrap();
    let (code, mut lines) = dynamic(&d, &["f"]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    (code, lines.remove(0))
}

/// An executable or shared object as a loader sees it: `PT_LOAD`, `PT_INTERP` and `PT_DYNAMIC`, no section headers.
struct Image {
    spec: Spec,
    interp: Option<Vec<u8>>,
    /// The dynamic string table; byte 0 is the empty string.
    strings: Vec<u8>,
    entries: Vec<(i64, u64)>,
    /// Added after the entries: `DT_STRTAB`, `DT_STRSZ` and `DT_NULL`.
    finish: bool,
    extra: Vec<Ph>,
}

impl Image {
    fn new(spec: Spec) -> Self {
        Self {
            spec,
            interp: None,
            strings: vec![0],
            entries: Vec::new(),
            finish: true,
            extra: Vec::new(),
        }
    }

    /// Adds `s` to the string table and an entry of `tag` naming it.
    fn name(mut self, tag: i64, s: &[u8]) -> Self {
        self.entries.push((tag, self.strings.len() as u64));
        self.strings.extend_from_slice(s);
        self.strings.push(0);
        self
    }

    fn entry(mut self, tag: i64, value: u64) -> Self {
        self.entries.push((tag, value));
        self
    }

    fn build(&self) -> Vec<u8> {
        let mut entries = self.entries.clone();
        if self.finish {
            entries.push((STRTAB, VADDR + STR_AT as u64));
            entries.push((STRSZ, self.strings.len() as u64));
            entries.push((0, 0));
        }
        let esz = if self.spec.is32() { 8 } else { 16 };
        let dyn_at = (STR_AT + self.strings.len()).next_multiple_of(16);
        let interp_at = dyn_at + entries.len() * esz;
        let interp_len = self.interp.as_ref().map_or(0, Vec::len);
        let total = interp_at + interp_len;
        let seg = |p_type, offset: usize, len: usize| Ph {
            p_type,
            offset: offset as u64,
            vaddr: VADDR + offset as u64,
            filesz: len as u64,
            memsz: len as u64,
            ..Ph::default()
        };
        let mut phs = vec![seg(LOAD, 0, total)];
        if self.interp.is_some() {
            phs.push(seg(INTERP, interp_at, interp_len));
        }
        phs.push(seg(DYNAMIC, dyn_at, entries.len() * esz));
        phs.extend(self.extra.iter().copied());
        let mut v = self.spec.build(&phs, &[], total);
        v[STR_AT..STR_AT + self.strings.len()].copy_from_slice(&self.strings);
        for (i, &(tag, value)) in entries.iter().enumerate() {
            let at = dyn_at + i * esz;
            let tag = u64::from_ne_bytes(tag.to_ne_bytes());
            self.spec.put(&mut v, at, tag, esz / 2);
            self.spec.put(&mut v, at + esz / 2, value, esz / 2);
        }
        if let Some(interp) = &self.interp {
            v[interp_at..].copy_from_slice(interp);
        }
        v
    }
}

fn full(spec: Spec) -> Image {
    let mut image = Image::new(spec)
        .name(NEEDED, b"libz.so.1")
        .name(SONAME, b"libexample.so.2")
        .name(RPATH, b"/opt/r:$ORIGIN")
        .name(NEEDED, b"libc.so.6")
        .name(RUNPATH, b"$ORIGIN/../lib")
        .entry(FLAGS_1, 0x0800_0801);
    image.interp = Some(b"/lib64/ld-linux-x86-64.so.2\0".to_vec());
    image
}

fn refusal(error: &str) -> String {
    format!(r#"{{"format":1,"path":"f","error":"{error}"}}"#)
}

#[track_caller]
fn refused(test: &str, image: &[u8], error: &str) {
    assert_eq!(one(test, image), (1, refusal(error)));
}

// ---------------------------------------------------------------- cli.dynamic

#[test]
fn every_field_in_contract_order() {
    let (code, line) = one("full", &full(Spec::elf64()).build());
    assert_eq!(
        line,
        concat!(
            r#"{"format":1,"path":"f","class":64,"endian":"little","machine":62,"osabi":0,"type":3,"#,
            r#""interp":"/lib64/ld-linux-x86-64.so.2","soname":"libexample.so.2","#,
            r#""needed":["libz.so.1","libc.so.6"],"rpath":"/opt/r:$ORIGIN","runpath":"$ORIGIN/../lib","#,
            r#""flags_1":134219777}"#
        )
    );
    assert_eq!(code, 0);
}

#[test]
fn both_classes_and_byte_orders() {
    for (i, mut spec) in all_specs().into_iter().enumerate() {
        let (class, machine) = if spec.is32() { (32, 3) } else { (64, 62) };
        let endian = if spec.data == 1 { "little" } else { "big" };
        spec.osabi = 9;
        spec.etype = 2;
        let (code, line) = one(&format!("classes-{i}"), &full(spec).build());
        assert_eq!(code, 0, "{line}");
        assert!(
            line.starts_with(&format!(
                r#"{{"format":1,"path":"f","class":{class},"endian":"{endian}","machine":{machine},"osabi":9,"type":2,"#
            )),
            "{line}"
        );
        assert!(line.ends_with(r#""needed":["libz.so.1","libc.so.6"],"rpath":"/opt/r:$ORIGIN","runpath":"$ORIGIN/../lib","flags_1":134219777}"#), "{line}");
    }
}

#[test]
fn a_file_without_tables_has_nulls_and_an_empty_array() {
    let want = concat!(
        r#"{"format":1,"path":"f","class":64,"endian":"little","machine":62,"osabi":0,"type":3,"#,
        r#""interp":null,"soname":null,"needed":[],"rpath":null,"runpath":null,"flags_1":null}"#
    );
    assert_eq!(one("bare", &Spec::elf64().bytes()), (0, want.to_owned()));
    // A dynamic segment with no name in it needs no string table.
    let mut image = Image::new(Spec::elf64()).entry(0, 0);
    image.finish = false;
    assert_eq!(one("no-names", &image.build()), (0, want.to_owned()));
}

#[test]
fn the_program_headers_are_read_and_the_section_headers_are_not() {
    // A SHT_DYNAMIC section that names a library, and no PT_DYNAMIC segment: a loader sees no dynamic array.
    let spec = Spec::elf64();
    let dynsec = Sh {
        sh_type: 6,
        offset: DATA as u64,
        size: 32,
        ..Sh::default()
    };
    let mut v = spec.build(&[], &[Sh::default(), dynsec], DATA + 32);
    spec.put(&mut v, DATA, 1, 8);
    let (code, line) = one("section-only", &v);
    assert_eq!(code, 0);
    assert!(line.contains(r#""needed":[],"#), "{line}");
}

#[test]
fn strings_are_escaped_and_a_file_cannot_add_a_line() {
    let image = Image::new(Spec::elf64())
        .name(NEEDED, b"a\"b\\c\n{\"format\":1}\r\x01\x7f")
        .name(NEEDED, "\u{85}\u{2028}\u{2029}é".as_bytes())
        .name(NEEDED, b"");
    let (code, line) = one("escape", &image.build());
    assert_eq!(code, 0);
    assert!(
        line.contains(
            r#""needed":["a\"b\\c\n{\"format\":1}\r\u0001\u007f","\u0085\u2028\u2029é",""],"#
        ),
        "{line}"
    );
}

#[test]
fn a_string_that_is_not_utf8_refuses_the_file_and_names_the_field() {
    for (tag, what) in [
        (NEEDED, "needed name"),
        (SONAME, "soname"),
        (RPATH, "rpath"),
        (RUNPATH, "runpath"),
    ] {
        let image = Image::new(Spec::elf64()).name(tag, b"lib\xff.so");
        refused(
            &format!("utf8-{tag}"),
            &image.build(),
            &format!("the {what} is not UTF-8"),
        );
    }
    let mut image = Image::new(Spec::elf64());
    image.interp = Some(b"/lib/\xc0\xaf\0".to_vec());
    refused(
        "utf8-interp",
        &image.build(),
        "the interpreter path is not UTF-8",
    );
}

#[test]
fn every_file_gets_its_line_in_order_and_one_refusal_makes_exit_1() {
    let d = dir("many");
    fs::write(d.join("good"), full(Spec::elf64()).build()).unwrap();
    fs::write(d.join("text"), b"#!/bin/sh\n").unwrap();
    fs::create_dir(d.join("folder")).unwrap();
    let (code, lines) = dynamic(&d, &["text", "good", "missing", "folder", "good"]);
    assert_eq!(code, 1);
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(
        lines[0],
        r#"{"format":1,"path":"text","error":"not an ELF file (bad magic)"}"#
    );
    assert!(lines[1].starts_with(r#"{"format":1,"path":"good","class":64,"#));
    assert!(
        lines[2].starts_with(r#"{"format":1,"path":"missing","error":""#),
        "{}",
        lines[2]
    );
    assert_eq!(
        lines[3],
        r#"{"format":1,"path":"folder","error":"not a regular file"}"#
    );
    assert_eq!(lines[1], lines[4]);
    assert_eq!(dynamic(&d, &["good", "good"]).0, 0);
}

#[test]
fn the_path_is_echoed_as_given_and_escaped() {
    let d = dir("path");
    let (code, lines) = dynamic(&d, &["./no\"such\n\u{2028}file"]);
    assert_eq!((code, lines.len()), (1, 1));
    assert!(
        lines[0].starts_with(r#"{"format":1,"path":"./no\"such\n\u2028file","error":""#),
        "{}",
        lines[0]
    );
}

#[test]
fn a_path_that_is_not_unicode_is_refused() {
    #[cfg(windows)]
    let name: OsString = std::os::windows::ffi::OsStringExt::from_wide(&[u16::from(b'f'), 0xd800]);
    #[cfg(unix)]
    let name: OsString = std::os::unix::ffi::OsStringExt::from_vec(vec![b'f', 0xff]);
    let d = dir("unicode");
    let out = run_in(&d, &["dynamic".into(), "--json".into(), name]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "{\"format\":1,\"path\":\"f\u{fffd}\",\"error\":\"the path is not valid Unicode\"}\n"
    );
}

#[test]
fn two_answers_to_one_question_are_refused() {
    for (i, (tag, name)) in [
        (SONAME, "DT_SONAME"),
        (RPATH, "DT_RPATH"),
        (RUNPATH, "DT_RUNPATH"),
        (FLAGS_1, "DT_FLAGS_1"),
        (STRTAB, "DT_STRTAB"),
        (STRSZ, "DT_STRSZ"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut image = Image::new(Spec::elf64()).entry(tag, 0).entry(tag, 0);
        if tag == STRTAB || tag == STRSZ {
            image.finish = false;
        }
        refused(
            &format!("dup-{i}"),
            &image.build(),
            &format!("more than one {name} entry"),
        );
    }
    for (p_type, name) in [(DYNAMIC, "PT_DYNAMIC"), (INTERP, "PT_INTERP")] {
        let mut image = full(Spec::elf64());
        image.extra.push(Ph {
            p_type,
            ..Ph::default()
        });
        refused(
            name,
            &image.build(),
            &format!("more than one {name} segment"),
        );
    }
}

#[test]
fn names_that_cannot_be_read_refuse_the_file() {
    let mut image = Image::new(Spec::elf64()).entry(NEEDED, 1).entry(0, 0);
    image.finish = false;
    refused(
        "no-strtab",
        &image.build(),
        "needed name: the dynamic table has no DT_STRTAB",
    );
    let image = Image::new(Spec::elf64()).entry(SONAME, 99);
    refused(
        "past-strsz",
        &image.build(),
        "soname: string index 99 is not inside the 1-byte table",
    );
    let mut image = Image::new(Spec::elf64())
        .entry(NEEDED, 1)
        .entry(STRTAB, 4)
        .entry(STRSZ, 8)
        .entry(0, 0);
    image.finish = false;
    refused(
        "unmapped",
        &image.build(),
        "needed name: dynamic string table at virtual address 0x4 length 8 is in no load segment",
    );
    let mut image = Image::new(Spec::elf64());
    image.interp = Some(b"/lib/ld".to_vec());
    refused(
        "interp-nul",
        &image.build(),
        "interpreter path has no terminating NUL",
    );
    let v = full(Spec::elf64()).build();
    let (code, line) = one("truncated", &v[..v.len() - 1]);
    assert_eq!(code, 1);
    assert!(line.contains(r#""error":"segment at offset "#), "{line}");
}

// ---------------------------------------------------------------- cli.bounds

#[test]
fn one_long_name_repeated_does_not_make_a_long_line() {
    // 16 names of 65,536 bytes are the whole budget of 1 MiB; the 17th is over it.
    let mut image = Image::new(Spec::elf64()).name(NEEDED, &vec![b'a'; 65_536]);
    for _ in 1..16 {
        image = image.entry(NEEDED, 1);
    }
    let (code, line) = one("budget-full", &image.build());
    assert_eq!(code, 0);
    assert!(line.len() > 1 << 20 && line.len() < (1 << 20) + 1024);
    let image = image.name(NEEDED, b"b");
    refused(
        "budget-over",
        &image.build(),
        "more than 1048576 bytes of strings, at the needed name",
    );
}

#[test]
fn a_dynamic_array_above_the_cap_is_refused() {
    let mut image = Image::new(Spec::elf64());
    for _ in 0..65_537 {
        image = image.entry(NEEDED, 0);
    }
    let (code, line) = one("entries", &image.build());
    assert_eq!(code, 1);
    assert!(
        line.ends_with(r#"dynamic entries is above the cap 65536"}"#),
        "{line}"
    );
}

#[test]
fn a_file_above_the_size_cap_is_refused() {
    let d = dir("huge");
    let f = fs::File::create(d.join("f")).unwrap();
    // An ELF header, so that only the size can refuse it.
    std::io::Write::write_all(&mut &f, &Spec::elf64().bytes()).unwrap();
    f.set_len((512 << 20) + 1).unwrap();
    drop(f);
    let got = dynamic(&d, &["f"]);
    fs::remove_file(d.join("f")).unwrap();
    assert_eq!(got, (1, vec![refusal("larger than 536870912 bytes")]));
}

#[test]
fn damaged_files_never_stop_the_command() {
    let good = full(Spec::elf32().msb()).build();
    let head = 0x100;
    let mut cases: Vec<Vec<u8>> = (0..head).map(|n| good[..n].to_vec()).collect();
    for at in (0..head).chain(STR_AT..good.len()) {
        for value in [0x00, 0x7f, 0xff] {
            let mut v = good.clone();
            v[at] = value;
            cases.push(v);
        }
    }
    let d = dir("damaged");
    let names: Vec<String> = (0..cases.len()).map(|i| i.to_string()).collect();
    for (name, case) in names.iter().zip(&cases) {
        fs::write(d.join(name), case).unwrap();
    }
    for chunk in names.chunks(500) {
        let files: Vec<&str> = chunk.iter().map(String::as_str).collect();
        let (code, lines) = dynamic(&d, &files);
        assert!(code == 0 || code == 1, "exit {code}");
        assert_eq!(lines.len(), files.len());
        for (line, file) in lines.iter().zip(&files) {
            assert!(
                line.starts_with(&format!(r#"{{"format":1,"path":"{file}","#))
                    && line.ends_with('}'),
                "{line}"
            );
        }
    }
}

#[test]
fn a_closed_output_is_exit_1_and_not_a_panic() {
    let d = dir("pipe");
    fs::write(
        d.join("f"),
        Image::new(Spec::elf64())
            .name(NEEDED, &vec![b'a'; 60_000])
            .build(),
    )
    .unwrap();
    // Far more output than a pipe holds, so the command is still writing when the reader goes away.
    let mut child = Command::new(env!("CARGO_BIN_EXE_elfobj"))
        .current_dir(&d)
        .args(["dynamic", "--json"])
        .args(["f"; 100])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.starts_with("elfobj: cannot write the output"), "{err}");
}

// ---------------------------------------------------------------- cli.usage

#[test]
fn usage_errors_are_exit_2_with_nothing_on_stdout() {
    let d = dir("usage");
    for args in [
        &[][..],
        &["info", "--json", "f"],
        &["dynamic", "f"],
        &["dynamic", "--json"],
        &["dynamic", "--json", "--"],
        &["dynamic", "--json", "-x", "f"],
        &["dynamic", "--json", "-"],
        &["--json", "dynamic", "f"],
        &["dynamic", "--", "--json", "f"],
    ] {
        let out = run_in(&d, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert!(
            String::from_utf8(out.stderr)
                .unwrap()
                .contains("usage: elfobj dynamic --json"),
            "{args:?}"
        );
    }
}

#[test]
fn a_double_dash_ends_the_options() {
    let d = dir("dashes");
    fs::write(d.join("-x"), Spec::elf64().bytes()).unwrap();
    let out = run_in(&d, &["dynamic", "--json", "--", "-x"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        out.stdout
            .starts_with(br#"{"format":1,"path":"-x","class":64,"#)
    );
}

#[test]
fn help_and_version() {
    let d = dir("help");
    let out = run_in(&d, &["--help"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.starts_with(b"usage: elfobj dynamic --json"));
    let out = run_in(&d, &["--version"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("elfobj {}\n", env!("CARGO_PKG_VERSION"))
    );
}
