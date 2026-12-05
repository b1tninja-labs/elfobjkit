//! Stubs for the `ehdr.*` rows (the ELF header) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "ehdr.layout32: not built (ROADMAP.md)"]
fn elf32_fields_at_derived_offsets() {
    unimplemented!("ehdr.layout32");
}

#[test]
#[ignore = "ehdr.layout64: not built (ROADMAP.md)"]
fn elf64_fields_at_derived_offsets() {
    unimplemented!("ehdr.layout64");
}

#[test]
#[ignore = "ehdr.type: not built (ROADMAP.md)"]
fn type_named_for_0_to_4() {
    unimplemented!("ehdr.type");
}

#[test]
#[ignore = "ehdr.type: not built (ROADMAP.md)"]
fn os_and_proc_ranges_are_classified_not_refused() {
    unimplemented!("ehdr.type");
}

#[test]
#[ignore = "ehdr.machine: not built (ROADMAP.md)"]
fn machine_named_for_the_subset() {
    unimplemented!("ehdr.machine");
}

#[test]
#[ignore = "ehdr.machine: not built (ROADMAP.md)"]
fn unknown_machine_is_kept_raw() {
    unimplemented!("ehdr.machine");
}

#[test]
#[ignore = "ehdr.sizes: not built (ROADMAP.md)"]
fn larger_entry_sizes_are_tolerated() {
    unimplemented!("ehdr.sizes");
}

#[test]
#[ignore = "ehdr.sizes: not built (ROADMAP.md)"]
fn smaller_entry_size_is_refused_only_when_the_table_is_read() {
    unimplemented!("ehdr.sizes");
}

#[test]
#[ignore = "ehdr.sizes: not built (ROADMAP.md)"]
fn wrong_ehsize_is_a_violation() {
    unimplemented!("ehdr.sizes");
}

#[test]
#[ignore = "ehdr.shnum-escape: not built (ROADMAP.md)"]
fn zero_shnum_reads_count_from_shdr0() {
    unimplemented!("ehdr.shnum-escape");
}

#[test]
#[ignore = "ehdr.shnum-escape: not built (ROADMAP.md)"]
fn escape_count_beyond_the_buffer_is_refused() {
    unimplemented!("ehdr.shnum-escape");
}

#[test]
#[ignore = "ehdr.shnum-escape: not built (ROADMAP.md)"]
fn no_section_headers_when_shoff_is_zero() {
    unimplemented!("ehdr.shnum-escape");
}

#[test]
#[ignore = "ehdr.shstrndx-escape: not built (ROADMAP.md)"]
fn shstrndx_escape_reads_sh_link_of_shdr0() {
    unimplemented!("ehdr.shstrndx-escape");
}

#[test]
#[ignore = "ehdr.shstrndx-escape: not built (ROADMAP.md)"]
fn shstrndx_out_of_range_refused_on_name_lookup() {
    unimplemented!("ehdr.shstrndx-escape");
}

#[test]
#[ignore = "ehdr.shstrndx-escape: not built (ROADMAP.md)"]
fn shstrndx_zero_means_no_names() {
    unimplemented!("ehdr.shstrndx-escape");
}

#[test]
#[ignore = "ehdr.no-tables: not built (ROADMAP.md)"]
fn no_program_headers_is_valid() {
    unimplemented!("ehdr.no-tables");
}

#[test]
#[ignore = "ehdr.no-tables: not built (ROADMAP.md)"]
fn no_section_headers_is_valid() {
    unimplemented!("ehdr.no-tables");
}

#[test]
#[ignore = "ehdr.no-tables: not built (ROADMAP.md)"]
fn table_past_the_buffer_is_refused() {
    unimplemented!("ehdr.no-tables");
}
