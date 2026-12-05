//! String tables (E17): a string is the bytes from an index to the first NUL, inside the table.

use crate::error::Error;

/// The string at `index` of the string table `table`, without its NUL (E17). Index 0 is the empty string even in an empty
/// table; an index at or past the table size, or a string with no NUL before the table's end, is an error.
///
/// # Errors
///
/// [`Error::BadStringIndex`] or [`Error::Unterminated`].
pub fn string_at(table: &[u8], index: u64) -> Result<&[u8], Error> {
    if index == 0 {
        return Ok(&[]);
    }
    let size = table.len() as u64;
    let start = usize::try_from(index)
        .ok()
        .filter(|&s| s < table.len())
        .ok_or(Error::BadStringIndex { index, size })?;
    let tail = &table[start..];
    let end = tail
        .iter()
        .position(|&b| b == 0)
        .ok_or(Error::Unterminated { what: "string" })?;
    Ok(&tail[..end])
}
