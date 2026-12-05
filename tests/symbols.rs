//! Stubs for the `sym.*` rows (symbol tables) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "sym.layout: not built (ROADMAP.md)"]
fn elf32_sym_fields() {
    unimplemented!("sym.layout");
}

#[test]
#[ignore = "sym.layout: not built (ROADMAP.md)"]
fn elf64_sym_fields_info_before_value() {
    unimplemented!("sym.layout");
}

#[test]
#[ignore = "sym.count: not built (ROADMAP.md)"]
fn count_is_size_over_entry_size() {
    unimplemented!("sym.count");
}

#[test]
#[ignore = "sym.count: not built (ROADMAP.md)"]
fn entsize_zero_or_wrong_is_a_violation() {
    unimplemented!("sym.count");
}

#[test]
#[ignore = "sym.count: not built (ROADMAP.md)"]
fn partial_tail_entry_is_reported() {
    unimplemented!("sym.count");
}

#[test]
#[ignore = "sym.info: not built (ROADMAP.md)"]
fn info_splits_bind_and_type() {
    unimplemented!("sym.info");
}

#[test]
#[ignore = "sym.info: not built (ROADMAP.md)"]
fn other_uses_low_two_bits() {
    unimplemented!("sym.info");
}

#[test]
#[ignore = "sym.info: not built (ROADMAP.md)"]
fn ranges_are_classified() {
    unimplemented!("sym.info");
}

#[test]
#[ignore = "sym.info: not built (ROADMAP.md)"]
fn gnu_ifunc_value_stays_raw() {
    unimplemented!("sym.info");
}

#[test]
#[ignore = "sym.shndx: not built (ROADMAP.md)"]
fn special_indexes_are_named() {
    unimplemented!("sym.shndx");
}

#[test]
#[ignore = "sym.shndx: not built (ROADMAP.md)"]
fn xindex_reads_the_shndx_section() {
    unimplemented!("sym.shndx");
}

#[test]
#[ignore = "sym.shndx: not built (ROADMAP.md)"]
fn missing_shndx_section_for_escape_is_refused_on_access() {
    unimplemented!("sym.shndx");
}

#[test]
#[ignore = "sym.names: not built (ROADMAP.md)"]
fn names_through_sh_link() {
    unimplemented!("sym.names");
}

#[test]
#[ignore = "sym.names: not built (ROADMAP.md)"]
fn first_entry_must_be_null_is_reported() {
    unimplemented!("sym.names");
}

#[test]
#[ignore = "sym.names: not built (ROADMAP.md)"]
fn local_after_first_global_is_reported() {
    unimplemented!("sym.names");
}

#[test]
#[ignore = "sym.tables: not built (ROADMAP.md)"]
fn symtab_and_dynsym_found_by_type() {
    unimplemented!("sym.tables");
}

#[test]
#[ignore = "sym.tables: not built (ROADMAP.md)"]
fn second_symtab_is_kept_not_refused() {
    unimplemented!("sym.tables");
}
