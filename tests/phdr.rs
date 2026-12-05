//! Stubs for the `phdr.*` rows (program headers) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "phdr.layout: not built (ROADMAP.md)"]
fn elf32_phdr_fields() {
    unimplemented!("phdr.layout");
}

#[test]
#[ignore = "phdr.layout: not built (ROADMAP.md)"]
fn elf64_phdr_fields_flags_second() {
    unimplemented!("phdr.layout");
}

#[test]
#[ignore = "phdr.types: not built (ROADMAP.md)"]
fn types_0_to_7_named() {
    unimplemented!("phdr.types");
}

#[test]
#[ignore = "phdr.types: not built (ROADMAP.md)"]
fn ranges_are_classified() {
    unimplemented!("phdr.types");
}

#[test]
#[ignore = "phdr.types: not built (ROADMAP.md)"]
fn gnu_eh_frame_named_for_x86_64_only() {
    unimplemented!("phdr.types");
}

#[test]
#[ignore = "phdr.segment-bytes: not built (ROADMAP.md)"]
fn segment_bytes_within_the_buffer() {
    unimplemented!("phdr.segment-bytes");
}

#[test]
#[ignore = "phdr.segment-bytes: not built (ROADMAP.md)"]
fn segment_past_the_buffer_is_refused_on_access() {
    unimplemented!("phdr.segment-bytes");
}

#[test]
#[ignore = "phdr.segment-bytes: not built (ROADMAP.md)"]
fn offset_plus_size_overflow_is_refused() {
    unimplemented!("phdr.segment-bytes");
}

#[test]
#[ignore = "phdr.rules: not built (ROADMAP.md)"]
fn filesz_above_memsz_is_reported() {
    unimplemented!("phdr.rules");
}

#[test]
#[ignore = "phdr.rules: not built (ROADMAP.md)"]
fn load_order_violation_is_reported() {
    unimplemented!("phdr.rules");
}

#[test]
#[ignore = "phdr.rules: not built (ROADMAP.md)"]
fn interp_and_phdr_rules_are_reported() {
    unimplemented!("phdr.rules");
}

#[test]
#[ignore = "phdr.rules: not built (ROADMAP.md)"]
fn align_rules_are_reported_and_zero_never_divides() {
    unimplemented!("phdr.rules");
}

#[test]
#[ignore = "phdr.interp: not built (ROADMAP.md)"]
fn interp_path_is_nul_bounded() {
    unimplemented!("phdr.interp");
}

#[test]
#[ignore = "phdr.interp: not built (ROADMAP.md)"]
fn interp_without_nul_is_refused() {
    unimplemented!("phdr.interp");
}
