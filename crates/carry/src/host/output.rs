//! What a check or a test said, as a reader wants it: each line without its control characters but tabs, so that neither
//! the escapes that colour it nor what moves a terminal's cursor reaches the reader, whole, as the records keep it; and
//! in a fence that makes it read as what was printed and not as words to its reader. It is said so of what a failed
//! test printed, of what the step that failed a job printed, and of what the project's check command printed on the
//! local host. How much of it a round is given is decided where it is given
//! (`flow::agents::ResultWords::given`), not here.

use flow::agents::fill;

/// What a check or a test printed, said with the words `[result] output` of the tool's file (`output_words`): without
/// its control characters but tabs, its end of whitespace left off, and in a fence.
pub(crate) fn said(output_words: &str, text: &str) -> String {
    fill(output_words, &[("said", &fenced(&plain(text)))])
}

/// A text a check or a test printed, as a reader wants it: each line without its control characters but tabs, and its
/// end of whitespace left off.
fn plain(text: &str) -> String {
    let lines: Vec<String> = text.trim_end().lines().map(without_controls).collect();
    lines.join("\n")
}

/// The text in a fenced block, so that it reads as what the CI printed and not as words to its reader.
pub(crate) fn fenced(text: &str) -> String {
    flow::system::fenced(text)
}

/// A text without its control characters, those of C0 and C1 and delete, but for tabs: an escape sequence that
/// begins with ESC [ or with the C1 introducer is taken out whole, up to the letter that ends it.
pub(crate) fn without_controls(text: &str) -> String {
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

    #[test]
    fn a_text_loses_its_colours_and_every_other_control_character_but_tabs() {
        let text = "\u{1b}[1m\u{1b}[91merror\u{1b}[0m:\ttest failed\u{7}\n";
        assert_eq!(plain(text), "error:\ttest failed");
    }

    // However long it is, a text is kept whole: its lines are the lines it had, less their control characters.
    #[test]
    fn a_long_text_is_kept_whole() {
        let text: String = (0..100_000)
            .map(|n| format!("\u{1b}[91mline {n:06}\u{1b}[0m\n"))
            .collect();
        let kept = plain(&text);
        assert_eq!(kept.lines().count(), 100_000);
        assert!(kept.starts_with("line 000000\n") && kept.ends_with("line 099999"));
        assert_eq!(kept.len(), 100_000 * "line 000000\n".len() - 1);
    }

    // What a check printed is said with the words of the tool's file: the escapes that colour it are gone, its end of
    // whitespace is left off, and a fence longer than any run of backquotes in it holds it, in place of `{said}`.
    #[test]
    fn what_was_printed_is_said_in_the_words_in_a_fence_without_its_controls() {
        let words = "  What it said:\n{said}";
        assert_eq!(
            said(words, "\u{1b}[91merror\u{1b}[0m: a ``` fence\n\n"),
            "  What it said:\n````\nerror: a ``` fence\n````"
        );
        assert_eq!(said("[{said}]", ""), "[```\n\n```]");
    }

    #[test]
    fn a_fence_is_longer_than_any_run_of_backquotes_in_the_text() {
        assert_eq!(fenced("a `b`"), "```\na `b`\n```");
        assert_eq!(fenced("```rust\nx\n```"), "````\n```rust\nx\n```\n````");
    }
}
