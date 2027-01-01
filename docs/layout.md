# Crate layout

A single crate: `Cargo.toml`, `src/lib.rs`, `src/bin/elfobj/`, `tests/`.

- Library code lives under `src/`; keep `lib.rs` to module declarations and re-exports.
- The `elfobj` command is `src/bin/elfobj/` (`main.rs` arguments and reading, `report.rs` one file's facts, `json.rs`
  escaping). It is the only code that does I/O; it uses the library's public API and adds no dependency. Its tests
  (`tests/cli.rs`) run the built binary on crafted files.
- Integration tests live in `tests/` and use only the public API. Unit tests sit beside the code in
  `#[cfg(test)]` modules.
- Lints are configured in the manifest (`[lints]`), not with `#![...]` attributes scattered in files.
