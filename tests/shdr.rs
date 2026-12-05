//! Stubs for the `shdr.*` rows (section headers) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "shdr.layout: not built (ROADMAP.md)"]
fn elf32_shdr_fields() {
    unimplemented!("shdr.layout");
}

#[test]
#[ignore = "shdr.layout: not built (ROADMAP.md)"]
fn elf64_shdr_fields() {
    unimplemented!("shdr.layout");
}

#[test]
#[ignore = "shdr.index0: not built (ROADMAP.md)"]
fn index0_is_the_null_section() {
    unimplemented!("shdr.index0");
}

#[test]
#[ignore = "shdr.index0: not built (ROADMAP.md)"]
fn index0_with_nonzero_type_is_a_violation() {
    unimplemented!("shdr.index0");
}

#[test]
#[ignore = "shdr.types-flags: not built (ROADMAP.md)"]
fn types_named_and_12_13_left_raw() {
    unimplemented!("shdr.types-flags");
}

#[test]
#[ignore = "shdr.types-flags: not built (ROADMAP.md)"]
fn flags_keep_unnamed_bits() {
    unimplemented!("shdr.types-flags");
}

#[test]
#[ignore = "shdr.types-flags: not built (ROADMAP.md)"]
fn ranges_are_classified() {
    unimplemented!("shdr.types-flags");
}

#[test]
#[ignore = "shdr.data: not built (ROADMAP.md)"]
fn section_bytes_within_the_buffer() {
    unimplemented!("shdr.data");
}

#[test]
#[ignore = "shdr.data: not built (ROADMAP.md)"]
fn nobits_has_no_bytes_and_unchecked_offset() {
    unimplemented!("shdr.data");
}

#[test]
#[ignore = "shdr.data: not built (ROADMAP.md)"]
fn section_past_the_buffer_is_refused_on_access() {
    unimplemented!("shdr.data");
}

#[test]
#[ignore = "shdr.names: not built (ROADMAP.md)"]
fn names_come_from_shstrtab() {
    unimplemented!("shdr.names");
}

#[test]
#[ignore = "shdr.names: not built (ROADMAP.md)"]
fn zero_name_is_empty() {
    unimplemented!("shdr.names");
}

#[test]
#[ignore = "shdr.names: not built (ROADMAP.md)"]
fn duplicate_names_are_allowed() {
    unimplemented!("shdr.names");
}

#[test]
#[ignore = "shdr.links: not built (ROADMAP.md)"]
fn link_interpreted_per_type() {
    unimplemented!("shdr.links");
}

#[test]
#[ignore = "shdr.links: not built (ROADMAP.md)"]
fn link_out_of_range_is_a_violation_and_absent() {
    unimplemented!("shdr.links");
}

#[test]
#[ignore = "shdr.overlap: not built (ROADMAP.md)"]
fn overlap_is_reported_not_refused() {
    unimplemented!("shdr.overlap");
}

#[test]
#[ignore = "shdr.overlap: not built (ROADMAP.md)"]
fn gaps_are_allowed() {
    unimplemented!("shdr.overlap");
}

#[test]
#[ignore = "shdr.compressed: not built (ROADMAP.md)"]
fn compressed_section_header_parsed_raw_bytes_kept() {
    unimplemented!("shdr.compressed");
}

#[test]
#[ignore = "shdr.compressed: not built (ROADMAP.md)"]
fn short_compressed_section_is_refused() {
    unimplemented!("shdr.compressed");
}

#[test]
#[ignore = "shdr.compressed: not built (ROADMAP.md)"]
fn ch_size_is_never_used_to_allocate() {
    unimplemented!("shdr.compressed");
}

#[test]
#[ignore = "shdr.group: not built (ROADMAP.md)"]
fn group_flag_word_and_members() {
    unimplemented!("shdr.group");
}

#[test]
#[ignore = "shdr.group: not built (ROADMAP.md)"]
fn group_size_not_a_multiple_of_4_is_refused() {
    unimplemented!("shdr.group");
}
