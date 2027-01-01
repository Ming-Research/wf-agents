//! The texts the project's agents are sent, as a work's change touches them: the files under the paths the declaration
//! gives a ceiling (`[protected.ceilings]`). `docs/texts-agents-are-sent.md` says what the ceilings are for.
//!
//! What counts of a file is what agents are sent of it: the whole of it, and of a TOML file only its values that hold a
//! space, which are words, never its comments, its keys or its names. A change that leaves everything else of the file
//! as it was, and each ceiling it is under kept, waits for the review of the work alone; one that takes a source over
//! its ceiling, and one that changes a ceiling, wait for the owner's own yes; any other waits as every protected file
//! does. The ceilings are the declaration's on main, so that a work is never judged by its own.

use std::collections::BTreeMap;
use std::path::Path;

use flow::agents::{AskProtected, Asks, DECLARATION, Protected, fill};

use crate::file_changes::{File, Waits};
use crate::git;

/// The ceilings of a declaration, with the question the engine asks of a change that goes over one.
#[derive(Clone, Debug, Default)]
pub struct Texts {
    ceilings: BTreeMap<String, u64>,
    asks: Option<Ask>,
}

#[derive(Clone, Debug)]
struct Ask {
    question: AskProtected,
    over: String,
    moved: String,
}

/// A file as agents are sent it: its words, and what else it says.
#[derive(Debug, PartialEq)]
struct Sent {
    words: Vec<String>,
    rest: Option<toml::Value>,
}

impl Sent {
    fn of(path: &str, content: &[u8]) -> Sent {
        let text = String::from_utf8_lossy(content).into_owned();
        if !path.ends_with(".toml") {
            return Sent {
                words: vec![text],
                rest: None,
            };
        }
        match text.parse::<toml::Table>() {
            Ok(table) => {
                let (mut words, mut rest) = (Vec::new(), toml::Value::Table(table));
                take_words(&mut rest, &mut words);
                Sent {
                    words,
                    rest: Some(rest),
                }
            }
            // default: a file that is no TOML is words that no reader takes, so that any change of it is more than of words.
            Err(_) => Sent {
                words: vec![text.clone()],
                rest: Some(toml::Value::String(text)),
            },
        }
    }

    fn characters(&self) -> u64 {
        self.words.iter().map(|words| words.chars().count() as u64).sum()
    }
}

/// Takes the values that hold a space out of the value, each leaving an empty one in its place.
fn take_words(value: &mut toml::Value, words: &mut Vec<String>) {
    match value {
        toml::Value::String(text) if text.contains(char::is_whitespace) => words.push(std::mem::take(text)),
        toml::Value::Array(values) => values.iter_mut().for_each(|value| take_words(value, words)),
        toml::Value::Table(table) => table.iter_mut().for_each(|(_, value)| take_words(value, words)),
        _ => {}
    }
}

impl Texts {
    /// The ceilings of the declaration, with the words of the question; none where the files beside the flows, as an
    /// earlier program carried them, have no such question.
    pub fn of(protected: &Protected, asks: &Asks) -> Texts {
        let Some(words) = &asks.texts else {
            return Texts::default();
        };
        Texts {
            ceilings: protected.ceilings.clone(),
            asks: Some(Ask {
                question: AskProtected {
                    name: words.name.clone(),
                    ask: words.ask.clone(),
                    ..asks.protected.clone()
                },
                over: words.over.clone(),
                moved: words.moved.clone(),
            }),
        }
    }

    /// The question asked of a change that waits for the owner's own yes.
    pub(crate) fn question(&self) -> Option<&AskProtected> {
        self.asks.as_ref().map(|asks| &asks.question)
    }

    fn sources<'t>(&'t self, path: &'t str) -> impl Iterator<Item = (&'t str, u64)> {
        (self.ceilings.iter())
            .filter(move |(source, _)| flow::agents::under(source, path))
            .map(|(source, ceiling)| (source.as_str(), *ceiling))
    }

    /// By how many characters the change makes what agents are sent of the file longer, where it changes that.
    pub(crate) async fn grown(&self, dir: &Path, file: &File) -> Result<Option<i64>, String> {
        if self.sources(&file.path).next().is_none() {
            return Ok(None);
        }
        let (before, after) = sent_of(dir, file).await?;
        Ok((before.words != after.words).then(|| after.characters() as i64 - before.characters() as i64))
    }

    /// Says of each file what its change waits for ([`File::waits`]), the change being between `base` and `head`, to
    /// merge into `main`. Git is started only for a file under a ceiling, or the declaration.
    pub(crate) async fn weigh(
        &self,
        dir: &Path,
        (main, base, head): (&str, &str, &str),
        files: &mut [File],
    ) -> Result<(), String> {
        let Some(asks) = &self.asks else {
            return Ok(());
        };
        let mut totals: BTreeMap<String, u64> = BTreeMap::new();
        for file in files {
            if file.path == DECLARATION && moves_a_ceiling(dir, file).await? {
                file.waits = Waits::Owner(asks.moved.clone());
                continue;
            }
            if self.sources(&file.path).next().is_none() {
                continue;
            }
            let (before, after) = sent_of(dir, file).await?;
            let mut over = Vec::new();
            for (source, ceiling) in self.sources(&file.path) {
                if before.words == after.words {
                    break;
                }
                let total = match totals.get(source) {
                    Some(total) => *total,
                    None => {
                        let mut total = size(dir, head, source).await?;
                        if main != base {
                            // What main has gained since the work left it merges beside the work's change.
                            total =
                                (total + size(dir, main, source).await?).saturating_sub(size(dir, base, source).await?);
                        }
                        totals.insert(source.to_string(), total);
                        total
                    }
                };
                if total > ceiling {
                    let (total, ceiling) = (total.to_string(), ceiling.to_string());
                    over.push(fill(
                        &asks.over,
                        &[("source", source), ("total", &total), ("ceiling", &ceiling)],
                    ));
                }
            }
            if !over.is_empty() {
                file.waits = Waits::Owner(over.join("\n"));
            } else if before.rest == after.rest && file.regular() {
                file.waits = Waits::Review;
            }
        }
        Ok(())
    }
}

/// The file as agents are sent it before its change and after; a file that is not there says nothing.
async fn sent_of(dir: &Path, file: &File) -> Result<(Sent, Sent), String> {
    let (before, after) = contents_of(dir, file).await?;
    Ok((Sent::of(&file.path, &before), Sent::of(&file.path, &after)))
}

async fn contents_of(dir: &Path, file: &File) -> Result<(Vec<u8>, Vec<u8>), String> {
    let ids: Vec<&str> = [file.told.from.as_str(), file.told.to.as_str()]
        .into_iter()
        .filter(|id| id.bytes().any(|byte| byte != b'0'))
        .collect();
    let mut found = blobs(dir, &ids).await?.into_iter();
    let mut next = |id: &str| match id.bytes().all(|byte| byte == b'0') {
        true => Ok(Vec::new()),
        false => found
            .next()
            .ok_or_else(|| format!("git gave no content of {}", file.path)),
    };
    Ok((next(&file.told.from)?, next(&file.told.to)?))
}

/// The content of each of these blobs, in their order.
async fn blobs(dir: &Path, ids: &[&str]) -> Result<Vec<Vec<u8>>, String> {
    (git::original_objects(dir, ids).await?.into_iter().zip(ids))
        .map(|(found, id)| match found {
            Some(found) if found.kind == "blob" => Ok(found.content),
            _ => Err(format!("git has no blob {id}")),
        })
        .collect()
}

/// Whether the change of the declaration changes a ceiling.
async fn moves_a_ceiling(dir: &Path, file: &File) -> Result<bool, String> {
    let (before, after) = contents_of(dir, file).await?;
    let ceilings = |content: &[u8]| -> Option<toml::Value> {
        // default: a declaration that is no TOML has no ceilings, which differs from one that has some.
        let table = String::from_utf8_lossy(content).parse::<toml::Table>().ok()?;
        table.get("protected")?.get("ceilings").cloned()
    };
    Ok(ceilings(&before) != ceilings(&after))
}

/// How many characters agents are sent of what a commit holds under the path.
async fn size(dir: &Path, commit: &str, source: &str) -> Result<u64, String> {
    let listed = git::bytes(
        dir,
        &["ls-tree", "-r", "-z", "--full-tree", "--end-of-options", commit, source],
    )
    .await?;
    let listed = String::from_utf8_lossy(&listed);
    let mut files = Vec::new();
    for entry in listed.split('\0').filter(|entry| !entry.is_empty()) {
        let (fields, path) = (entry.split_once('\t')).ok_or_else(|| format!("git ls-tree gave {entry:?}"))?;
        if let [_, "blob", id] = fields.split(' ').collect::<Vec<_>>()[..] {
            files.push((id, path));
        }
    }
    let ids: Vec<&str> = files.iter().map(|(id, _)| *id).collect();
    let contents = blobs(dir, &ids).await?;
    Ok((files.iter().zip(contents))
        .map(|((_, path), content)| Sent::of(path, &content).characters())
        .sum())
}

/// What `wf-agents texts` says: of each path the declaration at the head of `branch` gives a ceiling, how many
/// characters agents are sent of it, the ceiling, and by how many it grew since main as it stood `since` ago, with the
/// commits that changed it, at most [`COMMITS`] of a path.
pub async fn report(repo: &Path, branch: &str, since: &str) -> Result<Vec<String>, String> {
    let declared = git::blobs(repo, branch, &[DECLARATION]).await?.pop().flatten();
    let declared = declared.ok_or_else(|| format!("{branch} holds no {DECLARATION}"))?;
    let table = (String::from_utf8_lossy(&declared).parse::<toml::Table>())
        .map_err(|e| format!("{DECLARATION} on {branch}: {e}"))?;
    let ceilings = (table.get("protected"))
        .and_then(|protected| protected.get("ceilings"))
        .and_then(toml::Value::as_table);
    let Some(ceilings) = ceilings else {
        return Ok(vec![format!("{DECLARATION} on {branch} gives no path a ceiling.")]);
    };
    let read = |args: Vec<String>| async move {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        git::git(crate::programs::Git::Read, repo, &args).await
    };
    let first_parent = |rest: &[&str]| -> Vec<String> {
        (["log", "--first-parent"].iter().chain(rest))
            .map(|arg| arg.to_string())
            .collect()
    };
    let before = read(first_parent(&[
        "-1",
        "--format=%H",
        &format!("--until={since}"),
        branch,
    ]))
    .await?;
    let mut lines = Vec::new();
    for (source, ceiling) in ceilings {
        let now = size(repo, branch, source).await?;
        if before.is_empty() {
            lines.push(format!("{source}: {now} of {ceiling} characters"));
            continue;
        }
        let grown = now as i64 - size(repo, &before, source).await? as i64;
        lines.push(format!(
            "{source}: {now} of {ceiling} characters, {grown:+} since {since}"
        ));
        let range = format!("{before}..{branch}");
        let commits = read(first_parent(&["--format=  %h %s", &range, "--", source])).await?;
        let commits: Vec<&str> = commits.lines().collect();
        lines.extend(commits.iter().take(COMMITS).map(|line| line.to_string()));
        if commits.len() > COMMITS {
            let more = commits.len() - COMMITS;
            lines.push(format!("  and {more} more: git log --first-parent {range} -- {source}"));
        }
    }
    Ok(lines)
}

/// The most commits [`report`] names of a path.
const COMMITS: usize = 10;
