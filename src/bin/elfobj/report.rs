//! One file's facts, as the loader would find them: through the program headers, never the section headers.

use crate::json;
use elfobjkit::dynamic::{DT_RPATH, DT_RUNPATH, DT_SONAME, DT_STRSZ, DT_STRTAB, Dynamic};
use elfobjkit::phdr::{PT_DYNAMIC, PT_INTERP};
use elfobjkit::{Class, Data, Elf};
use std::fmt::Write as _;

/// `DT_FLAGS_1` (`docs/sources.md` G17).
const DT_FLAGS_1: i64 = 0x6fff_fffb;
/// The most bytes of strings taken from one file (interpreter, soname, search paths and needed names together). A
/// dynamic table may name one long string 65,536 times, so the file size does not bound the output.
pub const MAX_STRING_BYTES: usize = 1 << 20;
/// The tags that answer one question: two of them are two answers, and the file is refused.
const SINGLE: [(i64, &str); 6] = [
    (DT_STRTAB, "DT_STRTAB"),
    (DT_STRSZ, "DT_STRSZ"),
    (DT_SONAME, "DT_SONAME"),
    (DT_RPATH, "DT_RPATH"),
    (DT_RUNPATH, "DT_RUNPATH"),
    (DT_FLAGS_1, "DT_FLAGS_1"),
];

/// The string budget of one file.
struct Budget(usize);

impl Budget {
    /// The bytes as text, if they are UTF-8 and fit in what is left.
    fn text<'a>(&mut self, what: &str, bytes: &'a [u8]) -> Result<&'a str, String> {
        self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| {
            format!("more than {MAX_STRING_BYTES} bytes of strings, at the {what}")
        })?;
        std::str::from_utf8(bytes).map_err(|_| format!("the {what} is not UTF-8"))
    }
}

/// The members after `path`, each with its leading comma; or why the file is refused.
pub fn facts(bytes: &[u8]) -> Result<String, String> {
    let fail = |e: elfobjkit::Error| e.to_string();
    let elf = Elf::parse(bytes).map_err(fail)?;
    let header = elf.header();
    let mut interp_ph = None;
    let mut dynamic_ph = None;
    for ph in elf.program_headers().map_err(fail)?.iter() {
        let (slot, name) = match ph.p_type {
            PT_INTERP => (&mut interp_ph, "PT_INTERP"),
            PT_DYNAMIC => (&mut dynamic_ph, "PT_DYNAMIC"),
            _ => continue,
        };
        if slot.replace(ph).is_some() {
            return Err(format!("more than one {name} segment"));
        }
    }

    let mut budget = Budget(MAX_STRING_BYTES);
    let interp = match interp_ph {
        // `Elf::interp` reads the first PT_INTERP segment, and there is only one.
        Some(_) => elf
            .interp()
            .map_err(fail)?
            .map(|b| budget.text("interpreter path", b))
            .transpose()?,
        None => None,
    };
    let dynamic: Option<Dynamic<'_>> = match dynamic_ph {
        Some(ph) => elf.dynamic_from_segment(&ph).map_err(fail)?,
        None => None,
    };

    let (mut soname, mut rpath, mut runpath, mut flags_1) = (None, None, None, None);
    let mut needed = Vec::new();
    if let Some(d) = &dynamic {
        for (tag, name) in SINGLE {
            if d.iter().filter(|e| e.tag == tag).nth(1).is_some() {
                return Err(format!("more than one {name} entry"));
            }
        }
        let mut named = |what: &str, found: Option<Result<&[u8], elfobjkit::Error>>| {
            found
                .map(|r| {
                    let bytes = r.map_err(|e| format!("{what}: {e}"))?;
                    budget.text(what, bytes).map(str::to_owned)
                })
                .transpose()
        };
        soname = named("soname", elf.soname(d))?;
        rpath = named("rpath", elf.rpath(d))?;
        runpath = named("runpath", elf.runpath(d))?;
        for item in elf.needed(d) {
            needed.extend(named("needed name", Some(item))?);
        }
        flags_1 = d.value_of(DT_FLAGS_1);
    }

    let class = match header.ident.class {
        Class::Elf32 => 32,
        Class::Elf64 => 64,
    };
    let endian = match header.ident.data {
        Data::Lsb => "little",
        Data::Msb => "big",
    };
    let mut out = String::new();
    // Writing to a String cannot fail.
    let _ = write!(
        out,
        ",\"class\":{class},\"endian\":\"{endian}\",\"machine\":{},\"osabi\":{},\"type\":{}",
        header.machine, header.ident.osabi, header.e_type
    );
    out.push_str(",\"interp\":");
    json::optional(&mut out, interp);
    out.push_str(",\"soname\":");
    json::optional(&mut out, soname.as_deref());
    out.push_str(",\"needed\":[");
    for (i, name) in needed.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json::string(&mut out, name);
    }
    out.push_str("],\"rpath\":");
    json::optional(&mut out, rpath.as_deref());
    out.push_str(",\"runpath\":");
    json::optional(&mut out, runpath.as_deref());
    match flags_1 {
        Some(v) => {
            let _ = write!(out, ",\"flags_1\":{v}");
        }
        None => out.push_str(",\"flags_1\":null"),
    }
    Ok(out)
}
