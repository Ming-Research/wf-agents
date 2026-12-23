//! A round's message as it was told, with the section of a version replaced by another version of the same block, for a
//! fork that is sent it again. A section is found and the new one is written in the words of the version of the flow the
//! round ran on, so that a change of the words since changes nothing but the version.

use std::collections::BTreeMap;

use crate::message::{Version, WholeWords, whole_in};

/// The words of one version of the flow that say how a version of a block stands in a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    /// What a heading says of a choice.
    choice: String,
    /// A version given whole: its heading and content.
    latest: String,
    by_line: String,
    by_owner: String,
    by_architect: String,
    by_session: String,
    by_unknown: String,
    /// The most bytes of a version's content a message gives whole.
    content_bytes: usize,
    /// The lines under a version's fence that say how much of it, or of what changed in it, was left out.
    cuts: [String; 2],
    /// Every text that begins a section of a version, its first line.
    headings: Vec<String>,
    /// The heading of the results of calls, under which a result's text stands as it is, so that no section is looked
    /// for there.
    results: String,
}

/// The mark every heading of a version begins with.
const HEADING: &str = "## `{block}`";

impl Words {
    /// The words as `given.toml` and `results.toml` of a version of the flow hold them; why not, where either cannot be
    /// read or lacks a word needed.
    pub fn read(given: &str, results: &str) -> Result<Words, String> {
        let table =
            |text: &str, file: &str| flow::strict::text::<BTreeMap<String, serde_json::Value>>(text).whole(file);
        let given = table(given, "given.toml")?;
        let results = table(results, "results.toml")?;
        let said = |map: &BTreeMap<String, serde_json::Value>, key: &str| {
            map.get(key)
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .ok_or_else(|| format!("the words hold no `{key}`"))
        };
        let latest = (given.get("latest"))
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str())
            .ok_or("the words hold no `latest.text`")?
            .to_string();
        let content_bytes = (given.get("bound"))
            .and_then(|v| v.get("content_bytes"))
            .and_then(|v| v.as_u64())
            // default: a number too large to be a size is refused below as no number at all.
            .and_then(|v| usize::try_from(v).ok())
            .ok_or("the words hold no `bound.content_bytes`")?;
        let cut = |key: &str| {
            (given.get("bound"))
                .and_then(|v| v.get(key))
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .ok_or_else(|| format!("the words hold no `bound.{key}`"))
        };
        let cuts = [cut("cut")?, cut("cut_change")?];
        let mut headings = Vec::new();
        for value in given.values() {
            headings_in(value, &mut headings);
        }
        Ok(Words {
            choice: said(&given, "choice")?,
            latest,
            by_line: said(&given, "by_line")?,
            by_owner: said(&given, "by_owner")?,
            by_architect: said(&given, "by_architect")?,
            by_session: said(&given, "by_session")?,
            by_unknown: said(&given, "by_unknown")?,
            content_bytes,
            cuts,
            headings,
            results: said(&results, "heading")?,
        })
    }

    /// A version whole, as [`whole_in`] writes it in these words.
    pub fn section(&self, block: &str, is_choice: bool, version: &Version) -> String {
        let words = WholeWords {
            latest: &self.latest,
            choice: &self.choice,
            by_line: &self.by_line,
            by_owner: &self.by_owner,
            by_architect: &self.by_architect,
            by_session: &self.by_session,
            by_unknown: &self.by_unknown,
        };
        whole_in(&words, block, is_choice, version)
            .trim_end_matches('\n')
            .to_string()
    }

    /// Whether a message gives this version of the block as the records keep it. It does not where the block is given
    /// in a form made for the round (the entries its lines name in the design tree, test results with each test cut,
    /// an item it names, what git compares), or where the content is longer than a message gives whole of the block
    /// (the message's bound, or the block's own `given_bytes` where less). `today` is the
    /// block as the work's flow declares it now, and `then` the file that declared it in the round's version, where
    /// that version has one by its name: either saying so is enough, and with neither nothing says how it is given.
    /// Nor does it where `shortened` says a message leaves part of this version out
    /// ([`crate::manager::shortened`]), as of an answered question of the engine's without its file differences.
    pub fn given_as_kept(
        &self,
        today: Option<&flow::Block>,
        then: Option<&str>,
        version: &Version,
        shortened: bool,
    ) -> bool {
        if shortened || (today.is_none() && then.is_none()) {
            return false;
        }
        let formed_today = today.is_some_and(|block| {
            block.names_tree_entries
                || block.holds_test_results
                || block.names_item
                || matches!(block.writers.outside.as_deref(), Some(flow::TREE | "head"))
        });
        // The message cuts at the least of its own bound and the block's.
        let own_today = today
            .and_then(|block| block.given_bytes)
            .map(std::num::NonZeroUsize::get);
        let most = [own_today, then.and_then(bound_of)]
            .into_iter()
            .flatten()
            .fold(self.content_bytes, usize::min);
        !formed_today && !then.is_some_and(formed) && version.content.trim_end_matches('\n').len() <= most
    }
}

/// What the file that declared a block says, where it can be read.
fn declared(file: &str) -> Option<BTreeMap<String, serde_json::Value>> {
    // default: a file that cannot be read is taken by each caller as saying what is safe.
    flow::strict::text(file).whole("a block's file").ok()
}

/// The most bytes of a version the file says a message gives, where it says.
fn bound_of(file: &str) -> Option<usize> {
    let said = declared(file)?;
    // default: a number too large to be a size bounds nothing below the message's own bound.
    usize::try_from(said.get("given_bytes")?.as_u64()?).ok()
}

/// Whether the file declares a block a message gives in a form made for the round: one that cannot be read may.
fn formed(file: &str) -> bool {
    let Some(said) = declared(file) else { return true };
    let marked = ["names_tree_entries", "holds_test_results", "names_item"];
    marked
        .iter()
        .any(|key| said.get(*key).and_then(|v| v.as_bool()) == Some(true))
        || matches!(said.get("from").and_then(|v| v.as_str()), Some(flow::TREE | "head"))
}

/// Whether the block is a choice, whose headings say its value: as the file of the round's version says, or where
/// there is none, as the flow declares it now.
pub fn is_choice(today: Option<&flow::Block>, then: Option<&str>) -> bool {
    match then.and_then(declared) {
        Some(said) => said.contains_key("values"),
        None => today.is_some_and(|block| block.values.is_some()),
    }
}

fn headings_in(value: &serde_json::Value, into: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => {
            // default: an empty text has no first line, and no heading.
            let first = text.lines().next().unwrap_or_default();
            if first.starts_with(HEADING) {
                into.push(first.to_string());
            }
        }
        serde_json::Value::Object(map) => map.values().for_each(|v| headings_in(v, into)),
        serde_json::Value::Array(list) => list.iter().for_each(|v| headings_in(v, into)),
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {}
    }
}

/// One section to replace: of the block, at the version its heading shows, the text that takes its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacement {
    pub block: String,
    pub shown: u64,
    pub text: String,
}

/// Why a message's section cannot be replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unreplaced {
    /// No section of the block shows the version.
    Missing { block: String, shown: u64 },
    /// More than one does.
    Several { block: String, shown: u64 },
    /// The same section is asked for more than once.
    Twice { block: String, shown: u64 },
}

impl std::fmt::Display for Unreplaced {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unreplaced::Missing { block, shown } => {
                write!(f, "The message has no section of `{block}`, version {shown}.")
            }
            Unreplaced::Twice { block, shown } => {
                write!(
                    f,
                    "The section of `{block}`, version {shown}, is asked for more than once."
                )
            }
            Unreplaced::Several { block, shown } => {
                write!(
                    f,
                    "The message has more than one section of `{block}`, version {shown}."
                )
            }
        }
    }
}

/// Where the section ends whose heading line starts at `from`: after that line, after the fence that follows it where
/// one does, and after the line under the fence that says how much of this version was left out. Blank lines stand
/// between them. What else follows the heading is not the version's, as the line saying later versions wait, and stays.
fn section_end(message: &str, from: usize, words: &Words, block: &str, shown: u64) -> usize {
    let mut lines = message[from..].split_inclusive('\n').scan(from, |at, line| {
        let start = *at;
        *at += line.len();
        let bare = line.trim_end_matches('\n');
        Some((start + bare.len(), bare))
    });
    // default: a heading found in the message has its line.
    let mut end = lines.next().map_or(message.len(), |(end, _)| end);
    let mut lines = lines.filter(|(_, line)| !line.is_empty()).peekable();
    let Some(&(_, opening)) = lines.peek() else {
        return end;
    };
    let ticks = opening.len() - opening.trim_start_matches('`').len();
    if ticks < 3 {
        return end;
    }
    lines.next();
    for (at, line) in lines.by_ref() {
        end = at;
        if line.len() >= ticks && line.bytes().all(|b| b == b'`') {
            break;
        }
    }
    match lines.next() {
        Some((at, line)) if words.cuts.iter().any(|cut| shows(cut, line, block, shown)) => at,
        _ => end,
    }
}

/// The message with each section replaced, the rest byte for byte. A section is a heading, outside every fence and
/// before the results, and the content of the version under it, as far as [`section_end`] says.
pub fn replace(message: &str, words: &Words, replacements: &[Replacement]) -> Result<String, Unreplaced> {
    // The byte offset of each heading line outside a fence, and of each such line that bounds a section.
    let mut headings: Vec<(usize, &str)> = Vec::new();
    let mut fence: Option<usize> = None;
    let mut at = 0;
    for line in message.split_inclusive('\n') {
        let bare = line.trim_end_matches('\n');
        let ticks = bare.len() - bare.trim_start_matches('`').len();
        match fence {
            Some(open) if ticks >= open && bare.len() == ticks => fence = None,
            Some(_) => {}
            None if ticks >= 3 => fence = Some(ticks),
            None if bare.starts_with("# ") || bare.starts_with("## ") => headings.push((at, bare)),
            None => {}
        }
        at += line.len();
    }
    let searched = headings
        .iter()
        .position(|(_, line)| *line == words.results)
        // default: a message with no results is searched whole.
        .unwrap_or(headings.len());
    let mut spans: Vec<(usize, usize, &str)> = Vec::new();
    for replacement in replacements {
        let Replacement { block, shown, text } = replacement;
        let mut found = (0..searched)
            .filter(|&i| (words.headings.iter()).any(|heading| shows(heading, headings[i].1, block, *shown)));
        let missing = || Unreplaced::Missing {
            block: block.clone(),
            shown: *shown,
        };
        let index = found.next().ok_or_else(missing)?;
        if found.next().is_some() {
            return Err(Unreplaced::Several {
                block: block.clone(),
                shown: *shown,
            });
        }
        let from = headings[index].0;
        let end = section_end(message, from, words, block, *shown);
        if spans.iter().any(|&(other, ..)| other == from) {
            return Err(Unreplaced::Twice {
                block: block.clone(),
                shown: *shown,
            });
        }
        spans.push((from, end, text));
    }
    spans.sort_unstable_by_key(|&(from, ..)| from);
    let mut out = String::new();
    let mut copied = 0;
    for (from, end, text) in spans {
        out.push_str(&message[copied..from]);
        out.push_str(text);
        copied = end;
    }
    out.push_str(&message[copied..]);
    Ok(out)
}

enum Token<'a> {
    Literal(&'a str),
    Number(String),
    Any,
}

/// Whether the line is this heading of the block at the version.
fn shows(heading: &str, line: &str, block: &str, shown: u64) -> bool {
    let heading = heading.replace("{block}", block);
    let mut tokens = Vec::new();
    let mut rest = heading.as_str();
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        tokens.push(Token::Literal(&rest[..open]));
        tokens.push(match &rest[open + 1..open + close] {
            "number" | "first_number" => Token::Number(shown.to_string()),
            _ => Token::Any,
        });
        rest = &rest[open + close + 1..];
    }
    tokens.push(Token::Literal(rest));
    matches(&tokens, line)
}

fn matches(tokens: &[Token<'_>], line: &str) -> bool {
    match tokens.split_first() {
        None => line.is_empty(),
        Some((Token::Literal(literal), rest)) => line.strip_prefix(literal).is_some_and(|line| matches(rest, line)),
        Some((Token::Number(number), rest)) => line
            .strip_prefix(number.as_str())
            .is_some_and(|line| !line.starts_with(|c: char| c.is_ascii_digit()) && matches(rest, line)),
        Some((Token::Any, rest)) => (0..=line.len())
            .filter(|&i| line.is_char_boundary(i))
            .any(|i| matches(rest, &line[i..])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::By;

    const GIVEN: &str = r###"
choice = ", with the value `{value}`"
held_new = "## `{block}`, version {number}{by}, earlier in this session"
by_line = ", written on the line `{line}`"
by_owner = ", by the owner"
by_architect = ", by the architect of `{project}`"
by_session = ", by `{name}`"
by_unknown = ", by nobody known"
[latest]
text = "## `{block}`, version {number}{choice}{by}\n\n{content}"
[bound]
content_bytes = 16
cut = "({left} of the {size} bytes of `{block}`, version {number}, are left out above.)"
cut_change = "({left} of the {size} bytes of what changed in `{block}` are left out above.)"
"###;
    const RESULTS: &str = "heading = \"## The results\"\n";

    fn words() -> Words {
        Words::read(GIVEN, RESULTS).expect("the words read")
    }

    fn version(number: u64, content: &str) -> Version {
        Version {
            number,
            content: content.to_string(),
            by: By::Line("engineer".to_string()),
            ..Version::default()
        }
    }

    fn one(block: &str, shown: u64, with: &Version) -> Vec<Replacement> {
        vec![Replacement {
            block: block.to_string(),
            shown,
            text: words().section(block, false, with),
        }]
    }

    // Fails where a held section, a heading alone, is not found or what stands around it changes.
    #[test]
    fn a_held_heading_is_replaced_by_the_version_whole_and_nothing_else_changes() {
        let message = "# Task\n\n## `plan`, version 1, written on the line `engineer`, earlier in this session\n\n## Your task\n\nDo it.\n";
        let said = replace(message, &words(), &one("plan", 1, &version(2, "new text"))).expect("replaced");
        assert_eq!(
            said,
            "# Task\n\n## `plan`, version 2, written on the line `engineer`\n\n```\nnew text\n```\n\n## Your task\n\nDo it.\n"
        );
    }

    // Fails where a heading inside a fence or in the results ends a section or is taken for one, or where version 1 is
    // taken for version 12.
    #[test]
    fn headings_in_a_fence_and_in_the_results_are_not_sections() {
        let message = "## `plan`, version 12\n\n````\n## `plan`, version 1\n```\n## Your task\n````\n\n## `plan`, version 1\n\n```\nold\n```\n\n## The results\n\n## `plan`, version 1\n";
        let said = replace(message, &words(), &one("plan", 1, &version(3, "three"))).expect("replaced");
        assert_eq!(
            said,
            message.replace(
                "## `plan`, version 1\n\n```\nold\n```",
                "## `plan`, version 3, written on the line `engineer`\n\n```\nthree\n```"
            )
        );
    }

    // Fails where a line after a section that is not the version's own, as the one saying later versions wait, is lost
    // with it, or where the line saying how much of the old version was left out stays under the new one.
    #[test]
    fn what_follows_a_versions_own_content_stays() {
        const MORE: &str = "One later version of `plan`, new to you, is not given here.";
        let new = "## `plan`, version 6, written on the line `engineer`\n\n```\nsix\n```";
        let cut = "(5 of the 40 bytes of `plan`, version 7, are left out above.)";
        let changed = "(5 of the 40 bytes of what changed in `plan` are left out above.)";
        for old in [
            "## `plan`, version 7\n\n```\nseven\n```".to_string(),
            format!("## `plan`, version 7\n\n```\nseven\n```\n\n{cut}"),
            format!("## `plan`, version 7\n\n```\n-a\n+b\n```\n\n{changed}"),
            "## `plan`, version 7, earlier in this session".to_string(),
        ] {
            let message = format!("{old}\n\n{MORE}\n\n## Your task\n");
            let said = replace(&message, &words(), &one("plan", 7, &version(6, "six"))).expect("replaced");
            assert_eq!(said, format!("{new}\n\n{MORE}\n\n## Your task\n"));
        }
    }

    // Fails where a section that is not there, or is there twice, is replaced all the same.
    #[test]
    fn a_missing_or_doubled_section_is_refused() {
        let message = "## `plan`, version 1\n\n## `plan`, version 1\n";
        assert_eq!(
            replace(message, &words(), &one("plan", 2, &version(3, "x"))),
            Err(Unreplaced::Missing {
                block: "plan".to_string(),
                shown: 2
            })
        );
        assert_eq!(
            replace(message, &words(), &one("plan", 1, &version(3, "x"))),
            Err(Unreplaced::Several {
                block: "plan".to_string(),
                shown: 1
            })
        );
    }

    // Fails where a section is found or written in words other than those given, as today's in place of the round's.
    #[test]
    fn a_section_is_found_and_written_in_the_words_given() {
        let other = GIVEN.replace("## `{block}`, version {number}", "## `{block}`, edition {number}");
        let words = Words::read(&other, RESULTS).expect("the words read");
        let message = "## `plan`, edition 1, earlier in this session\n";
        let replacements = [Replacement {
            block: "plan".to_string(),
            shown: 1,
            text: words.section("plan", false, &version(2, "x")),
        }];
        assert_eq!(
            replace(message, &words, &replacements).expect("replaced"),
            "## `plan`, edition 2, written on the line `engineer`\n\n```\nx\n```\n"
        );
    }
}
