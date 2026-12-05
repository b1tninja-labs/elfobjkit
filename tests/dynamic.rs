//! Stubs for the `dyn.*` and `hash.*` rows (the dynamic section and the hash table) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "dyn.layout: not built (ROADMAP.md)"]
fn elf32_and_elf64_dyn_entries() {
    unimplemented!("dyn.layout");
}

#[test]
#[ignore = "dyn.layout: not built (ROADMAP.md)"]
fn walk_ends_at_dt_null() {
    unimplemented!("dyn.layout");
}

#[test]
#[ignore = "dyn.layout: not built (ROADMAP.md)"]
fn missing_dt_null_is_reported_not_refused() {
    unimplemented!("dyn.layout");
}

#[test]
#[ignore = "dyn.tags: not built (ROADMAP.md)"]
fn tags_named_from_the_table() {
    unimplemented!("dyn.tags");
}

#[test]
#[ignore = "dyn.tags: not built (ROADMAP.md)"]
fn even_odd_rule_picks_the_value_kind() {
    unimplemented!("dyn.tags");
}

#[test]
#[ignore = "dyn.tags: not built (ROADMAP.md)"]
fn tag_32_conflict_is_recorded() {
    unimplemented!("dyn.tags");
}

#[test]
#[ignore = "dyn.strings: not built (ROADMAP.md)"]
fn needed_names_resolve_through_strtab() {
    unimplemented!("dyn.strings");
}

#[test]
#[ignore = "dyn.strings: not built (ROADMAP.md)"]
fn address_not_in_any_load_segment_is_refused() {
    unimplemented!("dyn.strings");
}

#[test]
#[ignore = "dyn.strings: not built (ROADMAP.md)"]
fn offset_past_strsz_is_refused() {
    unimplemented!("dyn.strings");
}

#[test]
#[ignore = "dyn.flags: not built (ROADMAP.md)"]
fn flags_keep_unnamed_bits() {
    unimplemented!("dyn.flags");
}

#[test]
#[ignore = "dyn.flags: not built (ROADMAP.md)"]
fn address_size_pairs_returned_unresolved() {
    unimplemented!("dyn.flags");
}

#[test]
#[ignore = "hash.sysv: not built (ROADMAP.md)"]
fn sysv_hash_function_known_values() {
    unimplemented!("hash.sysv");
}

#[test]
#[ignore = "hash.sysv: not built (ROADMAP.md)"]
fn lookup_follows_the_chain() {
    unimplemented!("hash.sysv");
}

#[test]
#[ignore = "hash.sysv: not built (ROADMAP.md)"]
fn zero_nbucket_never_divides() {
    unimplemented!("hash.sysv");
}

#[test]
#[ignore = "hash.sysv: not built (ROADMAP.md)"]
fn chain_loop_is_bounded_by_nchain() {
    unimplemented!("hash.sysv");
}
