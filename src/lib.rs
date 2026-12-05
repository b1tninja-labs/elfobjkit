//! Read-only, sans-I/O ELF reader: ident, headers, program and section headers, strings, symbols, notes, dynamic; hands out section bytes, never parses DWARF
//!
//! M1 reads the identification and the ELF header of both classes and both byte orders and locates the program and
//! section header tables; M2 reads both tables, segment and section bytes, section names, groups and compression headers; see `ROADMAP.md` for what is built and `docs/sources.md` for where each layout comes from.

pub mod elf;
pub mod error;
pub mod header;
pub mod ident;
pub mod limits;
pub mod phdr;
mod rd;
pub mod shdr;

pub use elf::{Compression, Elf, Group};
pub use error::{Error, Violation};
pub use header::{Header, Table, TypeClass};
pub use ident::{Class, Data, Ident};
pub use limits::Limits;
pub use phdr::{ProgramHeader, ProgramHeaders, SegmentTypeClass};
pub use shdr::{SectionHeader, SectionHeaders, SectionTypeClass};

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
