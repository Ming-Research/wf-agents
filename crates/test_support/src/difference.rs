//! What a failed comparison says: where the two values first differ and what is around that place, within a bound,
//! never the two values whole.

use std::fmt::{self, Debug, Display};

/// The most bytes the message of a failed comparison holds.
const MESSAGE_LIMIT: usize = 1_500;

/// The most bytes of the message the test itself wrote that the failed comparison says.
const CUSTOM_LIMIT: usize = 500;

/// The most bytes of a value that [`short`] says.
const SHORT_LIMIT: usize = 1_500;

/// How many lines before and after the one that differs are said, on each side.
const CONTEXT_LINES: usize = 3;

/// How many of the lines that enclose the one that differs are said.
const ENCLOSING_LINES: usize = 8;

/// The widths a line is cut to, the first that keeps the message within its bound being taken.
const WIDTHS: [usize; 5] = [200, 100, 50, 25, 12];

/// What a note of how much was cut takes at most.
const NOTE: usize = 32;

/// `text`, or its start with a note of how many bytes were left out where it is longer than `limit` bytes.
pub fn cut(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_string();
    }
    let mut end = limit.saturating_sub(NOTE);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{} [{} more bytes cut]", &text[..end], text.len() - end)
}

/// A value printed as the standard library's `{:#?}` prints it, cut as [`cut`] cuts, to put into the message of a
/// failure that is not a comparison.
pub struct Short<'a, T: ?Sized>(&'a T);

/// The value, printed with `{}`, as much of it as a message may hold.
pub fn short<T: Debug + ?Sized>(value: &T) -> Short<'_, T> {
    Short(value)
}

impl<T: Debug + ?Sized> Display for Short<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&cut(&format!("{:#?}", self.0), SHORT_LIMIT))
    }
}

/// The failure of `assert_eq!`.
#[doc(hidden)]
#[track_caller]
pub fn failed_eq<T: Debug + ?Sized, U: Debug + ?Sized>(left: &T, right: &U, message: Option<fmt::Arguments<'_>>) -> ! {
    let header = header("left == right", message);
    let body = first_difference(
        &format!("{left:#?}"),
        &format!("{right:#?}"),
        MESSAGE_LIMIT.saturating_sub(header.len() + 1),
    );
    panic!("{header}\n{body}")
}

/// The failure of `assert_ne!`.
#[doc(hidden)]
#[track_caller]
pub fn failed_ne<T: Debug + ?Sized, U: Debug + ?Sized>(left: &T, right: &U, message: Option<fmt::Arguments<'_>>) -> ! {
    let header = header("left != right", message);
    let budget = MESSAGE_LIMIT.saturating_sub(header.len() + 1);
    let (left, right) = (format!("{left:#?}"), format!("{right:#?}"));
    let body = if left == right {
        cut(&format!("both: {left}"), budget)
    } else {
        let each = budget / 2;
        format!(
            "{}\n{}",
            cut(&format!("left: {left}"), each),
            cut(&format!("right: {right}"), each)
        )
    };
    panic!("{header}\n{body}")
}

/// The first line of a failure: what failed, and what the test said about it, cut.
fn header(what: &str, message: Option<fmt::Arguments<'_>>) -> String {
    let mut text = format!("assertion `{what}` failed");
    if let Some(message) = message {
        text.push_str(": ");
        text.push_str(&cut(&message.to_string(), CUSTOM_LIMIT));
    }
    text
}

/// The number of bytes the two texts share at their start, a whole number of characters.
fn common_prefix(left: &str, right: &str) -> usize {
    let mut at = left.bytes().zip(right.bytes()).take_while(|(l, r)| l == r).count();
    while !(left.is_char_boundary(at) && right.is_char_boundary(at)) {
        at -= 1;
    }
    at
}

/// How many lines a text has.
fn lines_of(text: &str) -> usize {
    text.matches('\n').count() + 1
}

/// A number and what it numbers, in the plural unless it is one.
fn count(number: usize, unit: &str) -> String {
    if number == 1 {
        format!("1 {unit}")
    } else {
        format!("{number} {unit}s")
    }
}

/// The lines of one side around the line that differs, from line `first` on.
fn around<'a>(lines: &[&'a str], first: usize, line: usize) -> Vec<&'a str> {
    let end = (line + CONTEXT_LINES + 1).min(lines.len());
    if first < end {
        lines[first..end].to_vec()
    } else {
        Vec::new()
    }
}

/// How far a line is indented.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The part of a line that is said: all of it where it is within `width` characters, else `width` characters of it
/// around the character at `column`, with dots where it goes on.
fn fit(line: &str, column: usize, width: usize) -> String {
    let chars = line.chars().count();
    if chars <= width {
        return line.to_string();
    }
    let start = column.saturating_sub(width / 3).min(chars - width);
    let shown: String = line.chars().skip(start).take(width).collect();
    let before = if start > 0 { "..." } else { "" };
    let after = if start + width < chars { "..." } else { "" };
    format!("{before}{shown}{after}")
}

/// What is said about the place where two printed values first differ.
struct Place<'a> {
    /// The line of it, counted from zero, and the column in that line.
    line: usize,
    column: usize,
    /// Where one side ends and the other goes on, else empty.
    ends: &'static str,
    /// How much each side is.
    sizes: String,
    /// The lines that enclose the line that differs, the outermost first.
    enclosing: Vec<&'a str>,
    /// The columns of indentation that every line said has, and that are left out of them.
    strip: usize,
    /// The lines of each side around the one that differs, and the number of the first.
    left: (usize, Vec<&'a str>),
    right: (usize, Vec<&'a str>),
}

impl Place<'_> {
    /// The text of it, each line cut to `width` characters.
    fn render(&self, width: usize) -> String {
        let mut text = format!(
            "first difference at line {}, column {}{}\n{}",
            self.line + 1,
            self.column + 1,
            self.ends,
            self.sizes
        );
        if self.strip > 0 {
            text.push_str(&format!(
                "\nthe lines are shown without their first {} columns",
                self.strip
            ));
        }
        // Lines of white space shorter than the columns left out say nothing.
        // default: a line shorter than the columns left out shows as empty, which is what is left of it.
        let shown = |line: &str| line.get(self.strip..).unwrap_or("").to_string();
        if !self.enclosing.is_empty() {
            text.push_str("\ninside:");
            for line in &self.enclosing {
                text.push_str("\n  ");
                text.push_str(&fit(&shown(line), 0, width));
            }
        }
        for (side, (first, lines)) in [("left", &self.left), ("right", &self.right)] {
            text.push('\n');
            text.push_str(side);
            text.push(':');
            if lines.is_empty() {
                text.push_str(" ends before this line");
            }
            for (i, line) in lines.iter().enumerate() {
                let number = first + i;
                let (mark, column) = if number == self.line {
                    ('>', self.column)
                } else {
                    (' ', 0)
                };
                let column = column.saturating_sub(self.strip);
                text.push_str(&format!(
                    "\n{mark}{:>7} | {}",
                    number + 1,
                    fit(&shown(line), column, width)
                ));
            }
        }
        text
    }
}

/// Where the two printed values first differ and what is around it, in at most `budget` bytes.
fn first_difference(left: &str, right: &str, budget: usize) -> String {
    let sizes = format!(
        "left is {}, {}; right is {}, {}",
        count(lines_of(left), "line"),
        count(left.len(), "byte"),
        count(lines_of(right), "line"),
        count(right.len(), "byte")
    );
    if left == right {
        let same = format!(
            "the two print the same but are not equal ({}, {})",
            count(lines_of(left), "line"),
            count(left.len(), "byte")
        );
        return cut(&same, budget);
    }
    let at = common_prefix(left, right);
    let before = &left[..at];
    let line = before.matches('\n').count();
    // default: a text with no newline before the difference starts it at its first column.
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let column = before[start..].chars().count();
    let ends = if at == left.len() {
        "; left ends here and right goes on"
    } else if at == right.len() {
        "; right ends here and left goes on"
    } else {
        ""
    };
    let left_lines: Vec<&str> = left.split('\n').collect();
    let right_lines: Vec<&str> = right.split('\n').collect();
    let first = line.saturating_sub(CONTEXT_LINES);
    let mut enclosing = Vec::new();
    // The lines above are the same on both sides; the line that differs is as deep as the deeper of its two, so that a
    // collection that has one more item on one side is said by its field, not only by the one that has fewer.
    let mut wanted = [left_lines.get(line), right_lines.get(line)]
        .into_iter()
        .flatten()
        .map(|l| indent(l))
        .max()
        // default: neither side has the line that differs only when one text ends first, and a depth of 0 then asks for
        // no enclosing lines.
        .unwrap_or(0);
    for above in left_lines[..line.min(left_lines.len())].iter().rev() {
        if enclosing.len() == ENCLOSING_LINES || wanted == 0 {
            break;
        }
        if !above.trim().is_empty() && indent(above) < wanted {
            wanted = indent(above);
            enclosing.push(*above);
        }
    }
    enclosing.reverse();
    let (left_around, right_around) = (around(&left_lines, first, line), around(&right_lines, first, line));
    let strip = enclosing
        .iter()
        .chain(&left_around)
        .chain(&right_around)
        .filter(|l| !l.trim().is_empty())
        .map(|l| indent(l))
        .min()
        // default: no line left to show gives no columns to strip, which is 0.
        .unwrap_or(0);
    let place = Place {
        line,
        column,
        ends,
        sizes,
        enclosing,
        strip,
        left: (first, left_around),
        right: (first, right_around),
    };
    for width in WIDTHS {
        let text = place.render(width);
        if text.len() <= budget {
            return text;
        }
    }
    cut(&place.render(WIDTHS[WIDTHS.len() - 1]), budget)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A nested value printed as `{:#?}` prints one: five lines to a row.
    fn rows(count: usize, changed: Option<usize>) -> String {
        let mut text = String::from("State {\n    rows: [\n");
        for row in 0..count {
            let name = if changed == Some(row) {
                "changed".to_string()
            } else {
                format!("r{row}")
            };
            text.push_str(&format!(
                "        Row {{\n            id: {row},\n            name: \"{name}\",\n        }},\n"
            ));
        }
        text.push_str("    ],\n}");
        text
    }

    #[test]
    fn the_first_difference_is_said_with_its_line_its_column_and_what_encloses_it() {
        let said = first_difference(&rows(10, None), &rows(10, Some(4)), MESSAGE_LIMIT);
        // `State {` is line 1 and each row takes four lines from line 3: the name of row 4 is on line 3 + 16 + 2.
        assert!(said.contains("first difference at line 21, column 20"), "{said}");
        assert!(
            said.contains("inside:\n  State {\n      rows: [\n          Row {"),
            "{said}"
        );
        assert!(said.contains(">     21 |             name: \"r4\","), "{said}");
        assert!(said.contains(">     21 |             name: \"changed\","), "{said}");
        assert!(said.contains("left is 44 lines"), "{said}");
    }

    #[test]
    fn a_difference_in_one_huge_line_is_said_around_its_column() {
        let one = format!("\"{}A{}\"", "x".repeat(500_000), "y".repeat(500_000));
        let other = format!("\"{}B{}\"", "x".repeat(500_000), "y".repeat(500_000));
        let said = first_difference(&one, &other, MESSAGE_LIMIT);
        assert!(said.len() <= MESSAGE_LIMIT, "{} bytes", said.len());
        assert!(said.contains("first difference at line 1, column 500002"), "{said}");
        assert!(
            said.contains(&format!("{}A{}", "x".repeat(10), "y".repeat(10))),
            "{said}"
        );
        assert!(
            said.contains(&format!("{}B{}", "x".repeat(10), "y".repeat(10))),
            "{said}"
        );
    }

    #[test]
    fn a_value_that_is_the_start_of_the_other_is_said_to_end_there() {
        let said = first_difference("a\nb", "a\nb\nc\nd", MESSAGE_LIMIT);
        assert!(
            said.contains("first difference at line 2, column 2; left ends here and right goes on"),
            "{said}"
        );
        assert!(
            said.contains("left is 2 lines, 3 bytes; right is 4 lines, 7 bytes"),
            "{said}"
        );
        let said = first_difference("a\nb\nc\nd", "a\nb", MESSAGE_LIMIT);
        assert!(said.contains("; right ends here and left goes on"), "{said}");
    }

    #[test]
    fn columns_that_every_line_said_is_indented_by_are_left_out_and_said() {
        let deep = |name: &str| {
            let pad = " ".repeat(300);
            format!("{pad}Node {{\n{pad}    tag: \"{name}\",\n{pad}}}")
        };
        let said = first_difference(&deep("a"), &deep("b"), MESSAGE_LIMIT);
        assert!(
            said.contains("the lines are shown without their first 300 columns"),
            "{said}"
        );
        assert!(said.contains(">      2 |     tag: \"a\","), "{said}");
        assert!(said.contains("first difference at line 2, column 311"), "{said}");
        let said = first_difference(&rows(3, None), &rows(3, Some(1)), MESSAGE_LIMIT);
        assert!(!said.contains("without their first"), "{said}");
    }

    #[test]
    fn two_values_that_print_the_same_are_said_to() {
        let said = first_difference("same\nlines", "same\nlines", MESSAGE_LIMIT);
        assert!(
            said.starts_with("the two print the same but are not equal (2 lines, 10 bytes)"),
            "{said}"
        );
    }

    #[test]
    fn a_difference_inside_a_character_is_said_at_the_start_of_the_character() {
        let said = first_difference("a\u{e9}b", "a\u{e8}b", MESSAGE_LIMIT);
        assert!(said.contains("first difference at line 1, column 2"), "{said}");
        assert!(said.contains("a\u{e9}b") && said.contains("a\u{e8}b"), "{said}");
    }

    #[test]
    fn text_within_its_limit_is_kept_and_longer_text_says_how_much_was_cut() {
        assert!(cut("short", 10) == "short");
        let long = "x".repeat(1_000);
        let said = cut(&long, 100);
        assert!(said.len() <= 100, "{} bytes", said.len());
        assert!(said.ends_with(" more bytes cut]"), "{said}");
        assert!(said.starts_with(&"x".repeat(60)), "{said}");
    }

    #[test]
    fn a_short_value_is_printed_whole_and_a_long_one_is_cut() {
        assert!(short(&vec![1, 2]).to_string() == "[\n    1,\n    2,\n]");
        let long = vec![7_u8; 10_000];
        let said = short(&long).to_string();
        assert!(said.len() <= SHORT_LIMIT, "{} bytes", said.len());
        assert!(said.contains("more bytes cut]"), "{said}");
    }
}
