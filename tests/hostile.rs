//! Stubs for the `hostile.*` rows (hostile input) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "hostile.counts: not built (ROADMAP.md)"]
fn counts_beyond_the_buffer_are_refused() {
    unimplemented!("hostile.counts");
}

#[test]
#[ignore = "hostile.counts: not built (ROADMAP.md)"]
fn caps_are_named_and_lowerable() {
    unimplemented!("hostile.counts");
}

#[test]
#[ignore = "hostile.overflow: not built (ROADMAP.md)"]
fn offsets_that_wrap_are_refused() {
    unimplemented!("hostile.overflow");
}

#[test]
#[ignore = "hostile.overflow: not built (ROADMAP.md)"]
fn max_values_in_every_offset_field() {
    unimplemented!("hostile.overflow");
}

#[test]
#[ignore = "hostile.divzero: not built (ROADMAP.md)"]
fn zero_divisors_never_panic() {
    unimplemented!("hostile.divzero");
}

#[test]
#[ignore = "hostile.loops: not built (ROADMAP.md)"]
fn degenerate_notes_dynamic_and_hash_terminate() {
    unimplemented!("hostile.loops");
}

#[test]
#[ignore = "hostile.truncate: not built (ROADMAP.md)"]
fn truncation_and_bitflip_sweep_never_panics() {
    unimplemented!("hostile.truncate");
}

#[test]
#[ignore = "hostile.alloc: not built (ROADMAP.md)"]
fn crafted_counts_and_lengths_error_without_allocating() {
    unimplemented!("hostile.alloc");
}
