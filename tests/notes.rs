//! Stubs for the `note.*` rows (note sections and segments) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "note.entry: not built (ROADMAP.md)"]
fn note_fields_name_and_desc() {
    unimplemented!("note.entry");
}

#[test]
#[ignore = "note.entry: not built (ROADMAP.md)"]
fn note_without_name_is_valid() {
    unimplemented!("note.entry");
}

#[test]
#[ignore = "note.entry: not built (ROADMAP.md)"]
fn descriptor_is_raw_bytes() {
    unimplemented!("note.entry");
}

#[test]
#[ignore = "note.padding: not built (ROADMAP.md)"]
fn padding_unit_4_reads_the_next_note() {
    unimplemented!("note.padding");
}

#[test]
#[ignore = "note.padding: not built (ROADMAP.md)"]
fn padding_unit_8_reads_the_next_note() {
    unimplemented!("note.padding");
}

#[test]
#[ignore = "note.walk: not built (ROADMAP.md)"]
fn walk_ends_at_the_section_end() {
    unimplemented!("note.walk");
}

#[test]
#[ignore = "note.walk: not built (ROADMAP.md)"]
fn overlong_name_or_desc_stops_the_walk() {
    unimplemented!("note.walk");
}

#[test]
#[ignore = "note.walk: not built (ROADMAP.md)"]
fn walk_always_makes_progress() {
    unimplemented!("note.walk");
}
