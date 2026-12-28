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

## Develop

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test
    cargo doc --no-deps

Minimum supported Rust version: 1.85 (see `docs/msrv.md`). Contributing: `CONTRIBUTING.md`.

## Licence

Apache-2.0; see `LICENSE`.
