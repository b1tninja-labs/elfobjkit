//! The little JSON this command writes: strings, numbers, null and one level of array.

use std::fmt::Write as _;

/// Appends `s` to `out` as a JSON string, quotes included.
///
/// Escaped beyond what JSON requires: DEL, the C1 controls, U+2028 and U+2029. Some line splitters (Python's
/// `str.splitlines` among them) break a line at U+0085, U+2028 and U+2029, and a terminal acts on the others.
pub fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0'..='\x1f' | '\x7f'..='\u{9f}' | '\u{2028}' | '\u{2029}' => {
                // Writing to a String cannot fail; every character here is in the BMP.
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Appends `s` as a string, or `null`.
pub fn optional(out: &mut String, s: Option<&str>) {
    match s {
        Some(s) => string(out, s),
        None => out.push_str("null"),
    }
}

#[cfg(test)]
mod tests {
    fn escaped(s: &str) -> String {
        let mut out = String::new();
        super::string(&mut out, s);
        out
    }

    #[test]
    fn every_control_and_line_breaking_character_is_escaped() {
        assert_eq!(escaped("a\"b\\c"), r#""a\"b\\c""#);
        assert_eq!(escaped("\n\r\t\0\u{1f}"), r#""\n\r\t\u0000\u001f""#);
        assert_eq!(
            escaped("\u{7f}\u{85}\u{9f}\u{2028}\u{2029}"),
            r#""\u007f\u0085\u009f\u2028\u2029""#
        );
        // Everything else is written as it is.
        assert_eq!(escaped(" ~\u{a0}é\u{1f600}/$"), "\" ~\u{a0}é\u{1f600}/$\"");
    }
}
