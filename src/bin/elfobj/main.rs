//! `elfobj`: the dynamic-linking facts of ELF files as JSON lines, read-only.
//!
//! The library is sans-I/O; this binary does the I/O. It reads each file whole, up to [`MAX_FILE`] bytes, writes one
//! line per file to standard output and runs nothing. The input is taken to be hostile.

mod json;
mod report;

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

/// The largest file read.
const MAX_FILE: u64 = 512 << 20;

const USAGE: &str = "usage: elfobj dynamic --json [--] FILE...
       elfobj --help | --version

Writes one JSON object a line per FILE. Exit 0: every file was read; 1: one was refused (its line has `path` and
`error`) or the output could not be written; 2: usage error.";

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let text = match args.first().and_then(|a| a.to_str()) {
        Some("--help" | "-h") => Some(USAGE.to_owned()),
        Some("--version" | "-V") => Some(format!("elfobj {}", env!("CARGO_PKG_VERSION"))),
        _ => None,
    };
    if let Some(text) = text {
        return match writeln!(io::stdout(), "{text}") {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(1),
        };
    }
    match files(&args) {
        Ok(files) => dynamic(&files),
        Err(why) => {
            // Nothing is left to do if standard error is closed too.
            let _ = writeln!(io::stderr(), "elfobj: {why}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// The files of `dynamic --json [--] FILE...`, or what is wrong with the command line.
fn files(args: &[OsString]) -> Result<Vec<&OsStr>, String> {
    let Some((command, rest)) = args.split_first() else {
        return Err("no command".to_owned());
    };
    if command != "dynamic" {
        return Err(format!("unknown command {command:?}"));
    }
    let (mut files, mut json, mut options) = (Vec::new(), false, true);
    for arg in rest {
        if options && arg == "--" {
            options = false;
        } else if options && arg == "--json" {
            json = true;
        } else if options && arg.as_encoded_bytes().starts_with(b"-") {
            return Err(format!("unknown option {arg:?}"));
        } else {
            files.push(arg.as_os_str());
        }
    }
    if !json {
        return Err("--json is required".to_owned());
    }
    if files.is_empty() {
        return Err("no file".to_owned());
    }
    Ok(files)
}

/// Writes one line per file, in order.
fn dynamic(files: &[&OsStr]) -> ExitCode {
    let mut out = io::stdout().lock();
    let mut refused = false;
    for &file in files {
        let (line, ok) = line(file);
        refused |= !ok;
        if let Err(e) = writeln!(out, "{line}").and_then(|()| out.flush()) {
            let _ = writeln!(io::stderr(), "elfobj: cannot write the output: {e}");
            return ExitCode::from(1);
        }
    }
    ExitCode::from(u8::from(refused))
}

/// The line for one file, and whether the file was read.
fn line(file: &OsStr) -> (String, bool) {
    let result = match file.to_str() {
        Some(_) => read(Path::new(file)).and_then(|bytes| report::facts(&bytes)),
        // The line could not name the file, so its facts would be attached to the wrong name.
        None => Err("the path is not valid Unicode".to_owned()),
    };
    let mut line = String::from("{\"format\":1,\"path\":");
    json::string(&mut line, &file.to_string_lossy());
    let ok = result.is_ok();
    match result {
        Ok(facts) => line.push_str(&facts),
        Err(why) => {
            line.push_str(",\"error\":");
            json::string(&mut line, &why);
        }
    }
    line.push('}');
    (line, ok)
}

/// The bytes of a regular file of at most [`MAX_FILE`] bytes.
fn read(path: &Path) -> Result<Vec<u8>, String> {
    let fail = |e: io::Error| e.to_string();
    // Asked before opening: opening a pipe would wait for a writer.
    let meta = std::fs::metadata(path).map_err(fail)?;
    if !meta.is_file() {
        return Err("not a regular file".to_owned());
    }
    if meta.len() > MAX_FILE {
        return Err(too_large(MAX_FILE));
    }
    read_capped(File::open(path).map_err(fail)?, MAX_FILE)
}

/// Everything `source` gives, refused past `cap` bytes: a file can grow after its size was asked.
fn read_capped(source: impl Read, cap: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    source
        .take(cap.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > cap {
        return Err(too_large(cap));
    }
    Ok(bytes)
}

fn too_large(cap: u64) -> String {
    format!("larger than {cap} bytes")
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_source_longer_than_the_cap_is_refused_and_not_read_to_its_end() {
        assert_eq!(super::read_capped(&[7u8; 8][..], 8), Ok(vec![7; 8]));
        assert_eq!(
            super::read_capped(&[7u8; 9][..], 8),
            Err("larger than 8 bytes".to_owned())
        );
        // One byte past the cap is taken, to tell "at the cap" from "over it", and nothing more.
        let mut source = &[7u8; 20][..];
        assert!(super::read_capped(&mut source, 8).is_err());
        assert_eq!(source.len(), 11);
    }
}
