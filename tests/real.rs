//! Stubs for the `measure.*` rows (real files, gated on `ELFREADER_REAL_DIR`) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "measure.wsl: not built (ROADMAP.md)"]
fn every_elf_file_in_the_directory_reads() {
    unimplemented!("measure.wsl");
}

#[test]
#[ignore = "measure.wsl: not built (ROADMAP.md)"]
fn entry_sizes_match_the_derived_structure_sizes() {
    unimplemented!("measure.wsl");
}

#[test]
#[ignore = "measure.notes: not built (ROADMAP.md)"]
fn note_padding_reading_consumes_real_sections_exactly() {
    unimplemented!("measure.notes");
}

#[test]
#[ignore = "measure.refusals: not built (ROADMAP.md)"]
fn refusals_in_the_real_run_are_justified() {
    unimplemented!("measure.refusals");
}

#[test]
#[ignore = "measure.mutation: not built (ROADMAP.md)"]
fn mutation_record_exists_for_every_closed_row() {
    unimplemented!("measure.mutation");
}
