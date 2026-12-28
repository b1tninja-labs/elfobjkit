//! Read-only, sans-I/O reader for ELF files: the header, program and section headers, string and symbol tables,
//! relocations, notes, the dynamic section, `SysV` and GNU hash tables, GNU symbol versions and build ids.
//!
//! The caller supplies the whole file as bytes. Nothing is copied out of it, nothing is decompressed or relocated, and
//! `DWARF` sections are handed out unread. Counts from the file are checked against the input and against
//! [`Limits`] before use. Symbol versions are found through the section headers, so a file without a section
//! table has none to read.
//!
//! ```rust
//! use elfobjkit::{Elf, Error};
//!
//! fn dump(bytes: &[u8]) -> Result<(), Error> {
//!     let elf = Elf::parse(bytes)?;
//!     for section in elf.section_entries()? {
//!         let name = section.name?.map(String::from_utf8_lossy);
//!         println!("{} {name:?}", section.index);
//!     }
//!     if let Some(table) = elf.symtab()? {
//!         for symbol in table.iter() {
//!             println!("{:?}", table.name(&symbol)?.map(String::from_utf8_lossy));
//!         }
//!     }
//!     Ok(())
//! }
//! ```
//!
//! Where each layout comes from is recorded in
//! [`docs/sources.md`](https://github.com/b1tninja-labs/elfobjkit/blob/main/docs/sources.md).

pub mod debug;
pub mod dynamic;
pub mod elf;
pub mod error;
pub mod gnu;
pub mod gnuhash;
pub mod header;
pub mod ident;
pub mod limits;
pub mod note;
pub mod phdr;
mod rd;
pub mod reloc;
pub mod shdr;
pub mod strtab;
pub mod symbol;
pub mod version;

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
        assert_eq!(super::name(), "elfobjkit");
    }
}
