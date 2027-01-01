# elfobjkit

Read-only, sans-I/O ELF reader: ident, headers, program and section headers, strings, symbols, notes, dynamic; hands out section bytes, never parses DWARF

Status: strings, symbols, relocations, notes, dynamic, section bytes, SysV and GNU hash, GNU symbol versions and build ids. See `PLAN.md`, `ROADMAP.md` and `docs/sources.md`.

## Use

    cargo add elfobjkit

```rust,no_run
use elfobjkit::{Elf, Error};

fn dump(bytes: &[u8]) -> Result<(), Error> {
    let elf = Elf::parse(bytes)?;
    for section in elf.section_entries()? {
        let name = section.name?.map(String::from_utf8_lossy);
        println!("{} {name:?}", section.index);
    }
    if let Some(table) = elf.symtab()? {
        for symbol in table.iter() {
            println!("{:?}", table.name(&symbol)?.map(String::from_utf8_lossy));
        }
    }
    Ok(())
}
```

Symbol versions are found through the section headers, so a file without a section table has none to read.

## The `elfobj` command

    cargo install elfobjkit        # or: cargo install --path .

    elfobj dynamic --json [--] FILE...

The dynamic-linking facts of each file, one JSON object to a line on standard output, UTF-8, in the order given.
Nothing is run and nothing is written but that output. A file that was read (shown here wrapped; it is one line):

```json
{"format":1,"path":"/root/usr/bin/x","class":64,"endian":"little","machine":62,"osabi":0,"type":3,
 "interp":"/lib64/ld-linux-x86-64.so.2","soname":null,"needed":["libc.so.6"],"rpath":null,"runpath":null,
 "flags_1":134217728}
```

A file that was refused:

```json
{"format":1,"path":"/root/etc/hosts","error":"not an ELF file (bad magic)"}
```

| Member | Value |
|---|---|
| `format` | 1 |
| `path` | the argument as given |
| `class` | 32 or 64 |
| `endian` | `"little"` or `"big"` |
| `machine`, `osabi`, `type` | numbers: `e_machine`, `EI_OSABI` and `e_type` as the file has them |
| `interp` | string or null: the `PT_INTERP` path. An empty segment (some separate debug files) is `""` |
| `soname`, `rpath`, `runpath` | string or null: `DT_SONAME`, `DT_RPATH`, `DT_RUNPATH`, unsplit, `$ORIGIN` not expanded |
| `needed` | array of the `DT_NEEDED` names in file order, repeats kept |
| `flags_1` | number or null: `DT_FLAGS_1` |

Exit 0 when every file was read, 1 when one was refused (or the output could not be written), 2 for a usage error, which
writes nothing to standard output.

The facts are the ones a loader sees: they come from the `PT_INTERP` and `PT_DYNAMIC` segments and the names are found
through the `PT_LOAD` segments. Section headers are not read. An object file, or any file with no such segment, has
nulls and an empty `needed`.

The input is taken to be hostile. A file is refused when:

- it is not a regular file, is larger than 512 MiB, or its header or program header table cannot be read;
- a segment or a name lies outside the file, is not terminated or is longer than 65,536 bytes, or a named entry has no
  string table that a `PT_LOAD` segment holds;
- there are more than 65,536 dynamic entries, or its strings together exceed 1 MiB;
- it has two `PT_INTERP` or `PT_DYNAMIC` segments, or two of `DT_STRTAB`, `DT_STRSZ`, `DT_SONAME`, `DT_RPATH`,
  `DT_RUNPATH` or `DT_FLAGS_1`;
- a string is not UTF-8. Names are bytes in ELF; this command does not guess an encoding or substitute characters;
- the path argument is not valid Unicode (`path` then has U+FFFD for what could not be shown).

In strings, quotes, backslashes, all control characters (DEL and C1 included), U+2028 and U+2029 are escaped, so a
line never holds a line break of any kind.

## Develop

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test
    cargo doc --no-deps

Minimum supported Rust version: 1.85 (see `docs/msrv.md`). Contributing: `CONTRIBUTING.md`.

## Licence

Apache-2.0; see `LICENSE`.
