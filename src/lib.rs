//! Read-only, sans-I/O ELF reader: ident, headers, program and section headers, strings, symbols, notes, dynamic; hands out section bytes, never parses DWARF
//!
//! M1 reads the identification and the ELF header of both classes and both byte orders and locates the program and
//! section header tables; see `ROADMAP.md` for what is built and `docs/sources.md` for where each layout comes from.

pub mod error;
pub mod header;
pub mod ident;
pub mod limits;

pub use error::{Error, Violation};
pub use header::{Header, Table, TypeClass};
pub use ident::{Class, Data, Ident};
pub use limits::Limits;

/// The name of this crate, as Cargo knows it.
#[must_use]
pub const fn name() -> &'static str {
    env!("CARGO_PKG_NAME")
}

#[cfg(test)]
mod tests {
    #[test]
    fn name_is_the_package_name() {
        assert_eq!(super::name(), "elfreader");
    }
}
