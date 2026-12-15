//! The white space of the sources the guards read, each rule written once: Rust's as rustc reads it, in two rules that
//! differ (the white space between two tokens, and the blanks a line continuation in a string passes over), and the
//! page's code's as ECMAScript reads it, in two (white space and line terminators).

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

/// Whether `c` is white space in the page's code, as ECMAScript reads it ("White Space"): a tab, a vertical tab, a form
/// feed, the zero width no-break space (U+FEFF) and each character of the category Space_Separator, which is a space,
/// U+00A0, U+1680, U+2000 to U+200A, U+202F, U+205F and U+3000. The next line (U+0085) is none of them, and a line
/// terminator is a rule of its own, `ecmascript_line_terminator`.
pub(crate) fn ecmascript_white_space(c: char) -> bool {
    // The four ECMAScript names, then the characters of the category Space_Separator.
    matches!(c, '\t' | '\u{b}' | '\u{c}' | '\u{feff}')
        || matches!(
            c,
            ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
        )
}

/// Whether `c` is a line terminator in the page's code, as ECMAScript reads it ("Line Terminators"): a line feed, a
/// carriage return, U+2028 and U+2029.
pub(crate) fn ecmascript_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Whether `c` separates two tokens of the page's code: a white space or a line terminator of ECMAScript.
pub(crate) fn separates_tokens_in_ecmascript(c: char) -> bool {
    ecmascript_white_space(c) || ecmascript_line_terminator(c)
}
