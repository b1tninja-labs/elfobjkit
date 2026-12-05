//! Stubs for the `ident.*` rows (the 16-byte identification) of `ROADMAP.md`. Each test is `#[ignore]`d until its row is built; fill them in, never delete
//! them. Images are hand-built from `docs/sources.md`; none is from a real file except in `real.rs`.

#[test]
#[ignore = "ident.magic: not built (ROADMAP.md)"]
fn wrong_magic_is_not_elf() {
    unimplemented!("ident.magic");
}

#[test]
#[ignore = "ident.magic: not built (ROADMAP.md)"]
fn buffer_shorter_than_ident_is_refused() {
    unimplemented!("ident.magic");
}

#[test]
#[ignore = "ident.class: not built (ROADMAP.md)"]
fn class_1_and_2_select_layouts() {
    unimplemented!("ident.class");
}

#[test]
#[ignore = "ident.class: not built (ROADMAP.md)"]
fn class_0_and_3_are_refused() {
    unimplemented!("ident.class");
}

#[test]
#[ignore = "ident.class: not built (ROADMAP.md)"]
fn class_comes_from_ident_not_machine() {
    unimplemented!("ident.class");
}

#[test]
#[ignore = "ident.data: not built (ROADMAP.md)"]
fn data_1_and_2_select_byte_order() {
    unimplemented!("ident.data");
}

#[test]
#[ignore = "ident.data: not built (ROADMAP.md)"]
fn data_0_and_3_are_refused() {
    unimplemented!("ident.data");
}

#[test]
#[ignore = "ident.data: not built (ROADMAP.md)"]
fn same_file_in_both_orders_reads_equal() {
    unimplemented!("ident.data");
}

#[test]
#[ignore = "ident.version-osabi: not built (ROADMAP.md)"]
fn osabi_and_abiversion_kept_raw() {
    unimplemented!("ident.version-osabi");
}

#[test]
#[ignore = "ident.version-osabi: not built (ROADMAP.md)"]
fn osabi_named_from_the_table() {
    unimplemented!("ident.version-osabi");
}

#[test]
#[ignore = "ident.version-osabi: not built (ROADMAP.md)"]
fn version_not_1_and_nonzero_pad_are_violations_not_errors() {
    unimplemented!("ident.version-osabi");
}
