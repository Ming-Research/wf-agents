//! What a test said, as a reader wants it: each line without its control characters but tabs, so that neither the
//! escapes that colour it nor what moves a terminal's cursor reaches the reader, in at most a number of bytes, the
//! beginning and the end kept and how many bytes were left out said; and in a fence that makes it read as what the test
//! printed and not as words to its reader. A job's log loses its control characters the same way (`log`).

/// A text an agent's test wrote, as a reader wants it: each line without its control characters but tabs, in at most
/// `budget` bytes, its beginning and its end, with `left` between them where bytes were left out (`{bytes}` how many).
pub(crate) fn plain(text: &str, budget: usize, left: &str) -> String {
    let lines: Vec<String> = text.trim_end().lines().map(without_controls).collect();
    flow::system::within(&lines.join("\n"), budget, left)
}

/// The text in a fenced block, so that it reads as what the CI printed and not as words to its reader.
pub(crate) fn fenced(text: &str) -> String {
    flow::system::fenced(text)
}

/// A text without its control characters, those of C0 and C1 and delete, but for tabs: an escape sequence that
/// begins with ESC [ or with the C1 introducer is taken out whole, up to the letter that ends it.
pub(super) fn without_controls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let sequence = match c {
            '\t' => {
                out.push(c);
                continue;
            }
            '\u{1b}' if chars.peek() == Some(&'[') => {
                chars.next();
                true
            }
            '\u{9b}' => true,
            c if c.is_control() => false,
            c => {
                out.push(c);
                continue;
            }
        };
        if sequence {
            for x in chars.by_ref() {
                if ('@'..='~').contains(&x) {
                    break;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: &str = "[{bytes} bytes left out]";

    #[test]
    fn a_text_loses_its_colours_and_every_other_control_character_but_tabs() {
        let text = "\u{1b}[1m\u{1b}[91merror\u{1b}[0m:\ttest failed\u{7}\n";
        assert_eq!(plain(text, 1 << 20, LEFT), "error:\ttest failed");
    }

    // What fits in the bytes given is its first lines and its end, the bytes left out said; the colours are gone from
    // what is kept, and the bytes they took are not counted in what is left out.
    #[test]
    fn a_text_is_given_within_the_bytes_given_its_first_lines_and_its_end() {
        let text: String = (0..100).map(|n| format!("\u{1b}[91mline {n:03}\u{1b}[0m\n")).collect();
        let given = plain(&text, 300, LEFT);
        assert!(given.len() <= 300, "{}", given.len());
        assert!(
            given.starts_with("line 000\n") && given.ends_with("line 099"),
            "{given}"
        );
        assert!(
            !given.contains('\u{1b}') && given.contains(" bytes left out]\n"),
            "{given}"
        );
        let plain_len = 100 * "line 000\n".len() - 1;
        let left: usize = (given.split_once("\n[").unwrap().1)
            .split_once(" bytes")
            .unwrap()
            .0
            .parse()
            .unwrap();
        let (head, tail) = (given.split_once("\n[").unwrap().0, given.rsplit_once("]\n").unwrap().1);
        assert_eq!(head.len() + left + tail.len(), plain_len, "{given}");
    }

    #[test]
    fn a_fence_is_longer_than_any_run_of_backquotes_in_the_text() {
        assert_eq!(fenced("a `b`"), "```\na `b`\n```");
        assert_eq!(fenced("```rust\nx\n```"), "````\n```rust\nx\n```\n````");
    }
}
