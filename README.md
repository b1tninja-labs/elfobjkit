# elfreader

Read-only, sans-I/O ELF reader: ident, headers, program and section headers, strings, symbols, notes, dynamic; hands out section bytes, never parses DWARF

Status: M2 (headers, tables, section and segment bytes, names, groups, compression headers). See `PLAN.md`, `ROADMAP.md` and `docs/sources.md`.

## Use

    cargo add elfreader    # after the first publish; the name is not yet reserved
    cargo run

## Develop

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test
    cargo doc --no-deps

Minimum supported Rust version: 1.85 (see `docs/msrv.md`). Contributing: `CONTRIBUTING.md`.
