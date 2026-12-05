//! Stubs for the `str.*` rows (string tables) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "str.table: not built (ROADMAP.md)"]
fn string_at_index_stops_at_nul() {
    unimplemented!("str.table");
}

#[test]
#[ignore = "str.table: not built (ROADMAP.md)"]
fn index_past_the_section_is_refused() {
    unimplemented!("str.table");
}

#[test]
#[ignore = "str.table: not built (ROADMAP.md)"]
fn unterminated_string_is_refused() {
    unimplemented!("str.table");
}

#[test]
#[ignore = "str.table: not built (ROADMAP.md)"]
fn empty_table_accepts_only_zero() {
    unimplemented!("str.table");
}

#[test]
#[ignore = "str.table: not built (ROADMAP.md)"]
fn suffix_indexes_work() {
    unimplemented!("str.table");
}

#[test]
#[ignore = "str.section-type: not built (ROADMAP.md)"]
fn non_strtab_is_refused() {
    unimplemented!("str.section-type");
}

#[test]
#[ignore = "str.section-type: not built (ROADMAP.md)"]
fn missing_leading_or_trailing_nul_is_a_violation() {
    unimplemented!("str.section-type");
}
