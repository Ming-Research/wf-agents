//! A TOML text read as lines, to leave tables out of it: the repository's own declaration, which a test gives a project
//! it makes, without a table that project cannot have.

/// `text` without the tables whose header line is one of `headers`, each with the lines that follow it up to the next
/// header, and with its end of line at the end. A header is told by its whole line, so that `[ci.nightly]` leaves out
/// that table and not `[ci.nightly.more]`; a table that is not there leaves the text as it was.
pub fn without_tables(text: &str, headers: &[&str]) -> String {
    let mut kept = Vec::new();
    let mut dropping = false;
    for line in text.lines() {
        if line.starts_with('[') {
            dropping = headers.contains(&line.trim_end());
        }
        if !dropping {
            kept.push(line);
        }
    }
    kept.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "a = 1\n\n[one]\nb = 2\n\n[two]\nc = 3\n\n[two.more]\nd = 4\n";

    #[test]
    fn a_table_is_left_out_with_its_lines_and_those_of_the_others_stay() {
        assert!(without_tables(TEXT, &["[two]"]) == "a = 1\n\n[one]\nb = 2\n\n[two.more]\nd = 4\n");
        assert!(without_tables(TEXT, &["[one]", "[two.more]"]) == "a = 1\n\n[two]\nc = 3\n\n");
    }

    #[test]
    fn a_table_that_is_not_there_leaves_the_text_as_it_was() {
        assert!(without_tables(TEXT, &["[three]"]) == TEXT);
    }
}
