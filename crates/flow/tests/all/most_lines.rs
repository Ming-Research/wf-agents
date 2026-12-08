//! Where the words of the architect's flow repeat a block's bound of lines (`most_lines`), they say the number the
//! block's file sets: the block's own `what`, the words of the block and the cell that name the same bound, and the
//! architect's rules. A bound changed in its file then fails here until each copy says it too.

use std::path::{Path, PathBuf};

/// The directory that holds the repository's flows.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

/// The file of the repository's flows, under their directory, as it is written.
fn read(file: &str) -> String {
    std::fs::read_to_string(root().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// The file, read as TOML.
fn table(file: &str) -> toml::Table {
    read(file).parse().unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// The text of the key of the file, each run of white space one space, as a reader takes it across the lines it is
/// written on.
fn text(file: &str, key: &str) -> String {
    let table = table(file);
    let text = (table.get(key).and_then(toml::Value::as_str)).unwrap_or_else(|| panic!("{file} has no text `{key}`"));
    one_line(text)
}

/// The text, each run of white space one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The bound of lines the block's file sets.
fn most_lines(file: &str) -> u64 {
    let table = table(file);
    let most = (table.get("most_lines").and_then(toml::Value::as_integer))
        .unwrap_or_else(|| panic!("{file} sets no `most_lines`"));
    u64::try_from(most).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// The number under a hundred in English words, as the agents' words write one.
fn in_words(n: u64) -> String {
    let units: Vec<&str> = ("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen \
        fifteen sixteen seventeen eighteen nineteen")
        .split_whitespace()
        .collect();
    let tens: Vec<&str> = "- - twenty thirty forty fifty sixty seventy eighty ninety"
        .split(' ')
        .collect();
    let i = usize::try_from(n).expect("a bound of lines is small");
    match i {
        0..20 => units[i].to_string(),
        20..100 if i % 10 == 0 => tens[i / 10].to_string(),
        20..100 => format!("{}-{}", tens[i / 10], units[i % 10]),
        _ => panic!("{n} is past what the words write in words"),
    }
}

// The bound of the policy's draft (50 lines) is said by the draft's `what`, the policy's `what` and P1's task, and the
// bound of the notes (20 lines) by the notes' `what` and the architect's rules. Fails where a bound's file and any of
// the words that repeat it say two numbers, as where `most_lines` of the draft changes and P1's task still asks for the
// old number of lines.
#[test]
fn every_copy_of_a_bound_of_lines_says_the_number_its_block_sets() {
    let (draft, notes) = (
        most_lines("architect/blocks/policy_draft.toml"),
        most_lines("architect/blocks/notes.toml"),
    );
    let copies = [
        (
            "architect/blocks/policy_draft.toml, `what`",
            text("architect/blocks/policy_draft.toml", "what"),
            format!("in at most {draft} lines"),
        ),
        (
            "architect/blocks/policy.toml, `what`",
            text("architect/blocks/policy.toml", "what"),
            format!("in at most {} lines", in_words(draft)),
        ),
        (
            "architect/cells/P1.toml, `task`",
            text("architect/cells/P1.toml", "task"),
            format!("in at most {} lines", in_words(draft)),
        ),
        (
            "architect/blocks/notes.toml, `what`",
            text("architect/blocks/notes.toml", "what"),
            format!("in at most {notes} lines"),
        ),
        (
            "agents/rules/architect.md",
            one_line(&read("agents/rules/architect.md")),
            format!("and there are at most {}.", in_words(notes)),
        ),
    ];
    let wrong: Vec<String> = (copies.iter())
        .filter(|(_, text, bound)| !text.contains(bound.as_str()))
        .map(|(at, _, bound)| format!("{at} does not say \"{bound}\""))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
