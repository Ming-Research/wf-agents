//! The white space of Rust source as rustc reads it, in two rules that differ: the white space between two tokens, and
//! the blanks a line continuation in a string passes over. The guards read both from here, so each rule is written
//! once.

/// Whether `c` separates two tokens of Rust source: the characters of `Pattern_White_Space`, which the Rust reference's
/// "Whitespace" names: a tab, a line feed, a vertical tab, a form feed, a carriage return, a space, the next line, the
/// two bidi marks and the two line separators.
pub(crate) fn separates_tokens(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r' | ' ' | '\u{85}' | '\u{200E}' | '\u{200F}' | '\u{2028}' | '\u{2029}'
    )
}

/// Whether a line continuation in a string passes over `b`, a byte after the break. rustc passes over only a space, a
/// tab, a line feed and a carriage return, so any other white space after the break stays in the string.
pub(crate) fn continuation_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}
