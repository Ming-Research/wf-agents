//! What is kept of each round of an agent in the data directory, where it is and how it is read back for the page.
//!
//! Each try of a round keeps the message it was told and what its program printed, in `rounds/<work>` in the data
//! directory: `<run>-<round>.message.md` and `.stream.jsonl` for its first try, `.message.2.md` and `.stream.2.jsonl`
//! for the next, and so on. A try told what an earlier try of its round was told keeps its message as a second name of
//! that try's file, read as any is; a message file is therefore never written over, which would change the other try's
//! too. The result is the stream's last line but for the lines of the program's own that may follow it, once it printed
//! one, each line read by the program the try ran with, as the try kept what it ran on ([`program::Program::ending`],
//! [`program::Program::shown`]); a try that ran with a program this build does not register is said to be unreadable
//! for that ([`program_of_try`]). A try kept before the command line was run with a stream kept its result alone, in
//! `.result.json` (`.result.2.json` for the next try, and so on), which is read for it. Other files there are not read
//! here. What a try ran on is in the work's records, not here; a try kept before tries were recorded kept it here, in
//! `.ran.json` (`.ran.2.json` for the next try, and so on), which is read for it.
//! Read back, a try is what it was told, and of what it printed only what the page shows: the agent's closing words
//! where they are not the structured return itself, the structured return, how many turns it took, how long, by
//! which models and how many tokens it wrote to the prompt cache; or, where the program said the try failed, why. The
//! rest, ids of sessions and of credentials among it, is never read out of the file. A result that is empty is no
//! result: the program printed none. What a round's agent did is read from the stream of each of its tries as it
//! comes, from a mark on, so that whoever follows a round reads each line once ([`doing`]).
//!
//! What is read is bounded, so that a round kept large neither holds the page up nor fills it: a file's length is
//! looked at before it is read, a message is read up to [`BOUNDS`]' `message` and said to be cut, a result longer than
//! its bound is not read and said to be so, and once a round's tries come to its bound, the later ones are counted and
//! left out.

use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use std::sync::Arc;

use decide::RunId;
use flow::agents::{ProgramWords, fill};
use program::{Done, Ending, Program, Registry, Shown};
use serde::Deserialize;
use service::{Back, Doing, Doings, Mark, Returned, Told, Try};
use store::WorkNumber;
use work::RanOn;

use crate::agents::ROUNDS;

/// How much is read of what a round kept, in bytes.
pub(crate) struct Bounds {
    /// Of one message; a longer one is cut.
    pub message: u64,
    /// Of one result; a longer one is not read.
    pub result: u64,
    /// Of the tries of one round in all; the tries after those that come to it are left out.
    pub round: u64,
}

pub(crate) const BOUNDS: Bounds = Bounds {
    message: 1 << 20,
    result: 8 << 20,
    round: 4 << 20,
};

/// Where what the round of this number of the run of the work was told and returned are kept, without the extension.
pub(crate) fn base(data: &Path, work: WorkNumber, run: RunId, number: usize) -> PathBuf {
    let dir = data.join(ROUNDS).join(work.0.to_string());
    dir.join(format!("{}-{number}", run.0))
}

/// Where the try of this number of a round, the first being one, keeps the command line's stream.
pub(crate) fn stream_at(base: &Path, n: usize) -> PathBuf {
    match n {
        1 => base.with_extension("stream.jsonl"),
        n => base.with_extension(format!("stream.{n}.jsonl")),
    }
}

/// Where the try of this number of a round, the first being one, keeps what it is told, and where a try kept before
/// the stream was kept its result.
pub(crate) fn at(base: &Path, n: usize) -> (PathBuf, PathBuf) {
    match n {
        1 => (base.with_extension("message.md"), base.with_extension("result.json")),
        n => (
            base.with_extension(format!("message.{n}.md")),
            base.with_extension(format!("result.{n}.json")),
        ),
    }
}

/// Where the try of this number of a round, the first being one, keeps what it runs on and what its message fills into
/// its session, written whole before its message is and its program begun: a process of the engine that ended before
/// it recorded them has them told from here as the round is given again (decision `a-try-keeps-what-it-was-given`).
pub(crate) fn entered_at(base: &Path, n: usize) -> PathBuf {
    match n {
        1 => base.with_extension("entered.json"),
        n => base.with_extension(format!("entered.{n}.json")),
    }
}

/// Where the try of this number of a round, the first being one, kept what it ran on, before tries were recorded.
fn ran_at(base: &Path, n: usize) -> PathBuf {
    match n {
        1 => base.with_extension("ran.json"),
        n => base.with_extension(format!("ran.{n}.json")),
    }
}

/// What a try ran on, as a try kept before tries were recorded kept it, with no account: on the program that ran every
/// try then.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RanOnFile {
    level: String,
    model: String,
    effort: Option<String>,
}

/// Of what a try entered ([`entered_at`]), only the program it ran on: none in a file kept before tries kept their
/// program.
#[derive(Deserialize)]
struct EnteredOn {
    on: ProgramOn,
}

#[derive(Deserialize)]
struct ProgramOn {
    program: Option<String>,
}

/// Why no program of those registered reads what a try printed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NoProgram {
    /// What the try entered names a program this build of the engine does not register: its name.
    Unregistered(String),
    /// What the try entered cannot be read, at this path, for this reason.
    Unreadable(PathBuf, String),
}

impl NoProgram {
    /// Why what the try printed cannot be read, in the words beside the flows where its program is not registered;
    /// the file it entered named as `named` names it where that cannot be read.
    pub(crate) fn said(&self, words: &ProgramWords, named: impl Fn(&Path) -> String) -> String {
        match self {
            NoProgram::Unregistered(program) => fill(&words.unregistered, &[("program", program.as_str())]),
            NoProgram::Unreadable(at, why) => format!("{}: {why}", named(at)),
        }
    }
}

/// The program the try of this number of a round ran with, of those registered, as what it entered names it
/// ([`entered_at`]); the one that ran every try kept before tries kept their program, where it kept no such file or
/// one that names none. Where it names a program this build does not register, or its file cannot be read, no program
/// is taken for it, since none other reads what it printed.
pub(crate) fn program_of_try(base: &Path, n: usize, programs: &Registry) -> Result<Arc<dyn Program>, NoProgram> {
    let at = entered_at(base, n);
    let named = match std::fs::read(&at) {
        Ok(bytes) => match serde_json::from_slice::<EnteredOn>(&bytes) {
            Ok(entered) => entered.on.program,
            Err(e) => return Err(NoProgram::Unreadable(at, e.to_string())),
        },
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(NoProgram::Unreadable(at, e.to_string())),
    };
    match named {
        None => Ok(programs.earlier().clone()),
        Some(name) => (programs.get(&name).cloned()).ok_or(NoProgram::Unregistered(name)),
    }
}

/// The longest file of what a try ran on that is read, in bytes: one longer was never written.
const RAN_BOUND: u64 = 4096;

/// What the try whose file this is ran on; none where it kept no such file, as a try kept after tries were recorded
/// kept none of this kind. A file that cannot be read, is longer than any that was written, or is not what a try ran
/// on is why: the try's program is then not known, which is not a try that kept nothing of it.
fn ran(path: &Path, earlier: &str) -> Result<Option<RanOn>, String> {
    let Some(long) = length(path).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    if long > RAN_BOUND {
        return Err(format!(
            "it is {long} bytes long, and no file of what a try ran on is longer than {RAN_BOUND}"
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let file = serde_json::from_slice::<RanOnFile>(&bytes).map_err(|e| format!("it is not what a try ran on: {e}"))?;
    Ok(Some(RanOn {
        program: earlier.to_string(),
        level: file.level,
        model: file.model,
        effort: file.effort,
        directory: None,
        account: None,
    }))
}

/// What the round of this number of the run of the work, kept in the data directory, was told and what came back of
/// it, each try in order, read by the program it ran with of those registered; no try where it kept nothing. A file
/// that cannot be read is named from the data directory.
pub(crate) fn told(
    data: &Path,
    work: WorkNumber,
    run: RunId,
    number: usize,
    words: &ProgramWords,
    programs: &Registry,
) -> Result<Told, String> {
    told_within(data, &base(data, work, run, number), &BOUNDS, words, programs)
}

fn told_within(
    data: &Path,
    base: &Path,
    bounds: &Bounds,
    words: &ProgramWords,
    programs: &Registry,
) -> Result<Told, String> {
    // default: the strip of the data directory only shortens the name of a file in a message, and a file that cannot be
    // read is returned as an error naming it.
    let named = |path: &Path| path.strip_prefix(data).unwrap_or(path).display().to_string();
    let mut told = Told::default();
    let mut read_so_far = 0;
    for n in 1.. {
        let (message, result) = at(base, n);
        let Some(whole) = length(&message).map_err(|e| format!("{}: {e}", named(&message)))? else {
            break;
        };
        if read_so_far >= bounds.round {
            told.left_out += 1;
            continue;
        }
        let shown = read_up_to(&message, bounds.message).map_err(|e| format!("{}: {e}", named(&message)))?;
        let message = text_of(&shown, whole > bounds.message);
        // What the try printed is read by the program it ran with; where none of those registered is, why.
        let program = || program_of_try(base, n, programs).map_err(|no| Back::Unreadable(no.said(words, named)));
        let stream = stream_at(base, n);
        let streamed = length(&stream).map_err(|e| format!("{}: {e}", named(&stream)))?;
        let back = match streamed {
            Some(long) => match program() {
                Ok(program) => result_of_stream(program.as_ref(), &stream, long, bounds.result, words)
                    .map_err(|e| format!("{}: {e}", named(&stream)))?,
                Err(unreadable) => unreadable,
            },
            None => match length(&result).map_err(|e| format!("{}: {e}", named(&result)))? {
                None | Some(0) => Back::Nothing,
                Some(long) if long > bounds.result => Back::Unreadable(fill(
                    &words.too_long,
                    &[("long", &long.to_string()), ("most", &bounds.result.to_string())],
                )),
                Some(_) => {
                    let printed = std::fs::read(&result).map_err(|e| format!("{}: {e}", named(&result)))?;
                    match program() {
                        Ok(program) => back(program.as_ref(), &printed, words),
                        Err(unreadable) => unreadable,
                    }
                }
            },
        };
        read_so_far += message.len() as u64 + size(&back);
        let on = ran_at(base, n);
        let ran = ran(&on, programs.earlier().name()).map_err(|e| format!("{}: {e}", named(&on)))?;
        told.tries.push(Try {
            message,
            cut: (whole > bounds.message).then_some(whole),
            back,
            ran,
        });
    }
    Ok(told)
}

/// What came back, read from a stream of the program this long: its result, the last line of it but for the program's
/// own lines that may follow the result. No more than `bound` bytes are read, from its end. A stream that holds
/// nothing, or whose last line but for those is no result, as one under way or stopped, gave nothing back yet; one
/// whose last line is no JSON is unreadable, which is not one that gave nothing yet.
fn result_of_stream(
    program: &dyn Program,
    path: &Path,
    long: u64,
    bound: u64,
    words: &ProgramWords,
) -> std::io::Result<Back> {
    // A try's stream is made empty as the try begins, and one whose program printed nothing yet is one that gave
    // nothing back yet.
    if long == 0 {
        return Ok(Back::Nothing);
    }
    let mut file = std::fs::File::open(path)?;
    // One byte more than the bound, so that the newline before a line of the bound's length is read.
    let from = long.saturating_sub(bound + 1);
    file.seek(SeekFrom::Start(from))?;
    let mut end = Vec::new();
    file.take(bound + 1).read_to_end(&mut end)?;
    let mut lines = end.trim_ascii_end().rsplit(|b| *b == b'\n').peekable();
    while let Some(line) = lines.next() {
        // The first line read may have begun before what was read: none is whole that has none before it.
        if lines.peek().is_none() && from > 0 {
            return Ok(Back::Unreadable(fill(
                &words.lines_too_long,
                &[("most", &bound.to_string())],
            )));
        }
        match program.ending(line) {
            Ending::Result => return Ok(back(program, line, words)),
            Ending::After => continue,
            Ending::Other => return Ok(Back::Nothing),
            Ending::Unreadable => {
                let why = "its last line is no JSON, so that whether it is the result is not known";
                return Ok(Back::Unreadable(fill(&words.not_a_result, &[("why", why)])));
            }
        }
    }
    Ok(Back::Nothing)
}

/// The file's length; none where there is no such file.
fn length(path: &Path) -> std::io::Result<Option<u64>> {
    match std::fs::metadata(path) {
        Ok(meta) => Ok(Some(meta.len())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// The file's first bytes, up to this many.
fn read_up_to(path: &Path, most: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.take(most).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The bytes as text; where they were cut, without the part of a character the cut left at their end.
fn text_of(bytes: &[u8], cut: bool) -> String {
    let end = match std::str::from_utf8(bytes) {
        Err(e) if cut && e.error_len().is_none() => e.valid_up_to(),
        _ => bytes.len(),
    };
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// How much of a round's bound what came back takes: what was read of it.
fn size(back: &Back) -> u64 {
    // default: a text that is not there takes no room, which is zero bytes, and is counted so.
    let len = |text: &Option<String>| text.as_ref().map_or(0, |t| t.len() as u64);
    match back {
        Back::Nothing | Back::Unreadable(_) => 0,
        Back::Returned(r) => len(&r.text) + len(&r.structured),
        Back::Failed(why) => why.len() as u64,
    }
}

/// What came back, read from what the program printed: what it returned, or that it failed and why; or why it could
/// not be read.
fn back(program: &dyn Program, printed: &[u8], words: &ProgramWords) -> Back {
    match program.shown(printed) {
        Err(why) => Back::Unreadable(fill(&words.not_a_result, &[("why", &why)])),
        // default: a program that failed and gave no reason is said with the words for no reason given, not shown as a
        // pass.
        Ok(Shown::Failed(why)) => Back::Failed(why.unwrap_or_else(|| words.no_reason.clone())),
        Ok(Shown::Returned {
            text,
            structured,
            printed,
        }) => {
            let structured = match structured.map(|value| serde_json::to_string_pretty(&value)).transpose() {
                Ok(structured) => structured,
                Err(e) => return Back::Unreadable(e.to_string()),
            };
            Back::Returned(Returned {
                text,
                structured,
                printed,
            })
        }
    }
}

/// What the agent of the round of this number of the run of the work did from the mark on, as the stream of each of
/// its tries, in order, says as it comes: each thing with the try it was done in, the first being one, in the order
/// done; and the mark a later read goes on from. A line is taken once it is whole, one the program is still writing
/// being left for a later read; once a later try has begun, the try before it has ended, and the read goes on into the
/// later one. Nothing is given where no try of the round was kept, or its stream says nothing yet. A file that cannot
/// be read is named from the data directory; a stream that no program of those registered reads is said to be so, in
/// the words beside the flows.
pub(crate) fn doing(
    data: &Path,
    work: WorkNumber,
    run: RunId,
    number: usize,
    from: Mark,
    words: &ProgramWords,
    programs: &Registry,
) -> Result<Doings, String> {
    let base = base(data, work, run, number);
    // default: the strip of the data directory only shortens the name of a file in a message.
    let named = |path: &Path| path.strip_prefix(data).unwrap_or(path).display().to_string();
    let kept = |path: &Path| length(path).map_err(|e| format!("{}: {e}", named(path)));
    let mut doings = Doings {
        done: Vec::new(),
        next: from,
    };
    // A try is there once its message was kept.
    while kept(&at(&base, doings.next.attempt).0)?.is_some() {
        let Mark { attempt, at: read } = doings.next;
        // Asked before its stream is read, so that a try that had ended is read to its end.
        let later = kept(&at(&base, attempt + 1).0)?.is_some();
        let stream = stream_at(&base, attempt);
        if kept(&stream)?.is_some() {
            let program = program_of_try(&base, attempt, programs).map_err(|no| no.said(words, named))?;
            let (things, upto) =
                done_from(program.as_ref(), &stream, read, later).map_err(|e| format!("{}: {e}", named(&stream)))?;
            doings.done.extend(things.into_iter().map(|thing| (attempt, thing)));
            doings.next.at = upto;
        }
        if !later {
            break;
        }
        doings.next = Mark {
            attempt: attempt + 1,
            at: 0,
        };
    }
    Ok(doings)
}

/// What the lines of the stream from the byte `from` on say the agent did, and how far they were read: to the end of
/// the last whole line, or, where `ended`, as its try has, to the end of the file.
fn done_from(program: &dyn Program, path: &Path, from: u64, ended: bool) -> std::io::Result<(Vec<Doing>, u64)> {
    let mut file = std::io::BufReader::new(std::fs::File::open(path)?);
    file.seek(SeekFrom::Start(from))?;
    let (mut done, mut upto, mut line) = (Vec::new(), from, Vec::new());
    loop {
        line.clear();
        let read = std::io::BufRead::read_until(&mut file, b'\n', &mut line)?;
        if read == 0 || (line.last() != Some(&b'\n') && !ended) {
            break;
        }
        done.extend(things_done(program, &line));
        upto += read as u64;
    }
    Ok((done, upto))
}

/// What a line of the program's stream says the agent did, as the program reads it ([`program::Program::done`]), each
/// said on one line.
fn things_done(program: &dyn Program, line: &[u8]) -> Vec<Doing> {
    (program.done(line).into_iter())
        .map(|done| match done {
            Done::Tool { name, on } => Doing::Tool {
                name,
                on: on.as_deref().map(one_line),
            },
            Done::Said(text) => Doing::Said(one_line(&text)),
            Done::Compacting => Doing::Compacting,
        })
        .collect()
}

/// The longest a thing done is said, in characters: the start of a longer one is said.
const DOING_CHARS: usize = 160;

/// A text on one line, its start only where it is long.
fn one_line(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match one.char_indices().nth(DOING_CHARS) {
        Some((at, _)) => format!("{}…", &one[..at]),
        None => one,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The programs the engine's binary registers: Claude's command line, which ran every try these tests keep.
    fn programs() -> Registry {
        Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program")
    }

    /// A result the command line printed, with what is not for the page beside what is: its closing words are its
    /// structured return.
    const RESULT: &str = include_str!("../tests/fixtures/result.json");

    /// A stream the command line printed, with what named the machine and the account replaced: a tool used, then
    /// the return, the result, and a `task_summary` after it.
    const STREAM: &str = include_str!("../tests/fixtures/stream.jsonl");

    /// A data directory, and where the round kept in it is.
    fn kept() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let base = base(dir.path(), WorkNumber(3), RunId(7), 2);
        std::fs::create_dir_all(base.parent().unwrap()).unwrap();
        (dir, base)
    }

    fn keep(base: &Path, n: usize, message: &str, result: Option<&str>) {
        let (message_at, result_at) = at(base, n);
        std::fs::write(message_at, message).unwrap();
        if let Some(result) = result {
            std::fs::write(result_at, result).unwrap();
        }
    }

    /// The words beside the flows of this repository, which what could not be read is told in.
    fn program() -> ProgramWords {
        crate::acts::cost().program
    }

    fn told_at(dir: &tempfile::TempDir) -> Told {
        told(dir.path(), WorkNumber(3), RunId(7), 2, &program(), &programs()).unwrap()
    }

    /// What a program printed under these keys, as a try gives it.
    fn printed(keys: &[(&str, serde_json::Value)]) -> Vec<(String, serde_json::Value)> {
        keys.iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect()
    }

    /// What came back of [`RESULT`]: its structured return pretty-printed, its closing words, which are the same,
    /// left out, and none of the ids beside them.
    fn greeted() -> Back {
        let structured = serde_json::json!({ "hands_in": [{ "block": "greeting", "content": "hello" }], "asks": [] });
        Back::Returned(Returned {
            text: None,
            structured: Some(serde_json::to_string_pretty(&structured).unwrap()),
            printed: printed(&[
                ("num_turns", 2.into()),
                ("duration_ms", 1781.into()),
                ("modelUsage", "claude-haiku-5-5".into()),
                ("cache_creation_input_tokens", 4839.into()),
            ]),
        })
    }

    fn tried(message: &str, back: Back) -> Try {
        Try {
            message: message.to_string(),
            cut: None,
            back,
            ran: None,
        }
    }

    #[test]
    fn a_round_tried_once_gives_its_message_and_what_came_back() {
        let (dir, base) = kept();
        keep(&base, 1, "# Task\n\nGreet the user.\n", Some(RESULT));
        assert!(base.starts_with(dir.path().join("rounds").join("3")));
        assert_eq!(
            told_at(&dir),
            Told {
                tries: vec![tried("# Task\n\nGreet the user.\n", greeted())],
                left_out: 0,
            }
        );
    }

    #[test]
    fn a_try_kept_as_a_stream_gives_what_its_result_says_though_system_lines_follow_it() {
        let (dir, base) = kept();
        // The command line's `task_summary` follows the result.
        assert!(STREAM.lines().last().is_some_and(|line| line.contains("task_summary")));
        std::fs::write(at(&base, 1).0, "Greet the user.").unwrap();
        std::fs::write(stream_at(&base, 1), STREAM).unwrap();
        // A stream under way, or stopped: before its result, a `task_summary` after a tool's use is its last line.
        std::fs::write(at(&base, 2).0, "Again.").unwrap();
        let under_way: String = STREAM.lines().take(18).map(|line| format!("{line}\n")).collect();
        assert!(
            under_way
                .lines()
                .last()
                .is_some_and(|line| line.contains("task_summary"))
        );
        std::fs::write(stream_at(&base, 2), under_way).unwrap();
        // A try kept before the stream was kept is read from its result.
        keep(&base, 3, "Once more.", Some(RESULT));
        let structured = serde_json::json!({ "hands_in": [{ "block": "greeting", "content": "BANANA" }], "asks": [] });
        let streamed = Back::Returned(Returned {
            text: None,
            structured: Some(serde_json::to_string_pretty(&structured).unwrap()),
            printed: printed(&[
                ("num_turns", 3.into()),
                ("duration_ms", 2658.into()),
                ("modelUsage", "claude-haiku-5-5".into()),
                ("cache_creation_input_tokens", 9090.into()),
            ]),
        });
        assert_eq!(
            told_at(&dir).tries,
            [
                tried("Greet the user.", streamed),
                tried("Again.", Back::Nothing),
                tried("Once more.", greeted())
            ]
        );
    }

    // A stream whose last line is no JSON is unreadable, saying so, and is not one that gave nothing back yet: a stream
    // under way ends in a line of the program's, which is JSON, and one that ended in text of another kind has an end
    // that cannot be told.
    #[test]
    fn a_stream_whose_last_line_is_no_json_is_unreadable_and_not_one_that_gave_nothing_yet() {
        let (dir, base) = kept();
        std::fs::write(at(&base, 1).0, "Greet the user.").unwrap();
        let broken: String = STREAM
            .lines()
            .take(18)
            .map(|line| format!("{line}\n"))
            .collect::<String>()
            + "Segmentation fault\n";
        std::fs::write(stream_at(&base, 1), broken).unwrap();
        let tries = told_at(&dir).tries;
        let Back::Unreadable(said) = &tries[0].back else {
            panic!("the stream is unreadable: {:?}", tries[0].back);
        };
        assert!(said.contains("its last line is no JSON"), "{said}");
    }

    /// A line of the stream in which the agent did these.
    fn assistant(content: serde_json::Value) -> String {
        serde_json::json!({ "type": "assistant", "message": { "content": content } }).to_string()
    }

    /// What the round kept in the directory did from the mark on.
    fn doing_from(dir: &tempfile::TempDir, from: Mark) -> Doings {
        doing(dir.path(), WorkNumber(3), RunId(7), 2, from, &program(), &programs()).unwrap()
    }

    fn mark(attempt: usize, at: usize) -> Mark {
        Mark { attempt, at: at as u64 }
    }

    #[test]
    fn what_an_agent_did_is_read_from_every_try_s_stream_in_order_from_a_mark_on() {
        let (dir, base) = kept();
        let nothing = |next| Doings { done: Vec::new(), next };
        assert_eq!(
            doing_from(&dir, Mark::default()),
            nothing(mark(1, 0)),
            "no try was kept"
        );
        std::fs::write(at(&base, 1).0, "Greet the user.").unwrap();
        assert_eq!(
            doing_from(&dir, Mark::default()),
            nothing(mark(1, 0)),
            "its stream has not begun"
        );
        // The first try's stream: a tool used, with what its input names, then the return, whose tool names nothing.
        std::fs::write(stream_at(&base, 1), STREAM).unwrap();
        let bash = Doing::Tool {
            name: "Bash".to_string(),
            on: Some("echo hi".to_string()),
        };
        let returned = Doing::Tool {
            name: "StructuredOutput".to_string(),
            on: None,
        };
        let first = doing_from(&dir, Mark::default());
        assert_eq!(first.done, [(1, bash.clone()), (1, returned.clone())]);
        assert_eq!(first.next, mark(1, STREAM.len()));
        assert_eq!(
            doing_from(&dir, first.next),
            nothing(first.next),
            "read again, nothing more"
        );
        // A second try under way: what it said, long words cut, a compaction, a tool; and a line still being written,
        // which is left for a later read. A line that is not one of these says nothing.
        std::fs::write(at(&base, 2).0, "Again.").unwrap();
        let said = format!("Reading   the\nplan {}", "a".repeat(200));
        let lines = [
            assistant(serde_json::json!([{ "type": "text", "text": said }, { "type": "thinking", "thinking": "" }])),
            r#"{"type":"user","message":{"content":[]}}"#.to_string(),
            r#"{"type":"system","subtype":"compact_boundary"}"#.to_string(),
            assistant(serde_json::json!([{ "type": "tool_use", "name": "Read", "input": { "file_path": "/w/a.rs" } }])),
        ];
        let whole = format!("{}\n", lines.join("\n"));
        let edit =
            assistant(serde_json::json!([{ "type": "tool_use", "name": "Edit", "input": { "file_path": "/w/b.rs" } }]));
        let (begun, rest) = edit.split_at(20);
        std::fs::write(stream_at(&base, 2), format!("{whole}{begun}")).unwrap();
        let cut = format!("Reading the plan {}…", "a".repeat(160 - "Reading the plan ".len()));
        let read = Doing::Tool {
            name: "Read".to_string(),
            on: Some("/w/a.rs".to_string()),
        };
        let second = doing_from(&dir, first.next);
        assert_eq!(
            second.done,
            [(2, Doing::Said(cut.clone())), (2, Doing::Compacting), (2, read.clone())]
        );
        assert_eq!(second.next, mark(2, whole.len()), "the line being written is not taken");
        // Once written whole, it is read from where the read before stopped.
        std::fs::write(stream_at(&base, 2), format!("{whole}{begun}{rest}\n")).unwrap();
        let edited = Doing::Tool {
            name: "Edit".to_string(),
            on: Some("/w/b.rs".to_string()),
        };
        let third = doing_from(&dir, second.next);
        assert_eq!(third.done, [(2, edited.clone())]);
        // From the start, every try in order.
        let all: Vec<(usize, Doing)> = doing_from(&dir, Mark::default()).done;
        assert_eq!(
            all,
            [
                (1, bash),
                (1, returned),
                (2, Doing::Said(cut)),
                (2, Doing::Compacting),
                (2, read),
                (2, edited)
            ]
        );
    }

    #[test]
    fn every_thing_an_agent_did_is_given_however_many_and_however_long_a_tool_s_result_between() {
        let (dir, base) = kept();
        std::fs::write(at(&base, 1).0, "Count.").unwrap();
        let echo = |n: usize| {
            let input = serde_json::json!({ "command": format!("echo {n}") });
            assistant(serde_json::json!([{ "type": "tool_use", "name": "Bash", "input": input }]))
        };
        let used = |from: usize, to: usize| (from..to).map(echo).collect::<Vec<_>>().join("\n");
        let long = format!(
            r#"{{"type":"user","message":{{"content":"{}"}}}}"#,
            "x".repeat(300 << 10)
        );
        let stream = format!("{}\n{long}\n{}\n", used(0, 12), used(12, 15));
        std::fs::write(stream_at(&base, 1), stream).unwrap();
        let seen: Vec<Option<String>> = (doing_from(&dir, Mark::default()).done.into_iter())
            .map(|(_, d)| match d {
                Doing::Tool { on, .. } => on,
                _ => None,
            })
            .collect();
        let echoed: Vec<Option<String>> = (0..15).map(|n| Some(format!("echo {n}"))).collect();
        assert_eq!(seen, echoed);
    }

    #[test]
    fn no_more_of_a_stream_is_read_than_the_bound_of_a_result() {
        let (dir, base) = kept();
        let bounds = Bounds {
            message: 100,
            result: 40,
            round: 1000,
        };
        std::fs::write(at(&base, 1).0, "First.").unwrap();
        let long = format!(
            "{}\n{{\"type\":\"result\",\"result\":\"{}\"}}\n",
            "x".repeat(100),
            "y".repeat(40)
        );
        std::fs::write(stream_at(&base, 1), long).unwrap();
        std::fs::write(at(&base, 2).0, "Second.").unwrap();
        let short = format!("{}\n{{\"type\":\"result\",\"result\":\"ok\"}}\n", "x".repeat(100));
        std::fs::write(stream_at(&base, 2), short).unwrap();
        let told = told_within(dir.path(), &base, &bounds, &program(), &programs()).unwrap();
        let unreadable = fill(&program().lines_too_long, &[("most", "40")]);
        let ok = Back::Returned(Returned {
            text: Some("ok".to_string()),
            ..Returned::default()
        });
        assert_eq!(
            told.tries,
            [tried("First.", Back::Unreadable(unreadable)), tried("Second.", ok)]
        );
    }

    #[test]
    fn a_round_tried_again_gives_each_try_in_order() {
        let (dir, base) = kept();
        keep(&base, 1, "first", Some(""));
        keep(&base, 2, "second", Some(r#"{"result":"Done.","num_turns":1}"#));
        keep(&base, 3, "third", Some(RESULT));
        let second = Back::Returned(Returned {
            text: Some("Done.".to_string()),
            printed: printed(&[("num_turns", 1.into())]),
            ..Returned::default()
        });
        assert_eq!(
            told_at(&dir).tries,
            [
                tried("first", Back::Nothing),
                tried("second", second),
                tried("third", greeted())
            ]
        );
    }

    #[test]
    fn a_try_kept_before_tries_were_recorded_gives_what_its_file_says_it_ran_on() {
        let (dir, base) = kept();
        keep(&base, 1, "first", Some(""));
        keep(&base, 2, "second", Some(""));
        keep(&base, 3, "third", Some(""));
        std::fs::write(
            ran_at(&base, 1),
            r#"{"level":"2","model":"claude-sonnet-5-5","effort":null}"#,
        )
        .unwrap();
        let ran: Vec<Option<RanOn>> = told_at(&dir).tries.into_iter().map(|t| t.ran).collect();
        let first = RanOn {
            program: "claude".to_string(),
            level: "2".to_string(),
            model: "claude-sonnet-5-5".to_string(),
            effort: None,
            directory: None,
            account: None,
        };
        // The second and the third, recorded, kept none.
        assert_eq!(ran, [Some(first), None, None]);
    }

    // A file of what a try ran on that cannot be read as one is why, naming the file: the try's program is not known,
    // which no try that kept none says, so the round's story is not told with it left out. A torn file and a file past
    // the longest ever written are each such.
    #[test]
    fn a_file_of_what_a_try_ran_on_that_is_torn_or_too_long_is_why_it_cannot_be_read_and_not_none() {
        for (kept_as, said) in [
            (r#"{"level": "3", "mo"#.to_string(), "not what a try ran on"),
            ("x".repeat(RAN_BOUND as usize + 1), "longer than"),
        ] {
            let (dir, base) = kept();
            keep(&base, 1, "first", Some(""));
            std::fs::write(ran_at(&base, 1), kept_as).unwrap();
            let why = told(dir.path(), WorkNumber(3), RunId(7), 2, &program(), &programs())
                .expect_err("the file cannot be read as what a try ran on");
            assert!(why.contains("ran.json"), "{why}");
            assert!(why.contains(said), "{why}");
        }
    }

    #[test]
    fn closing_words_other_than_the_structured_return_are_kept() {
        let (dir, base) = kept();
        let printed = r#"{"result":"I greeted the user.","structured_output":{"asks":[]}}"#;
        keep(&base, 1, "Greet the user.", Some(printed));
        let back = Back::Returned(Returned {
            text: Some("I greeted the user.".to_string()),
            structured: Some("{\n  \"asks\": []\n}".to_string()),
            ..Returned::default()
        });
        assert_eq!(told_at(&dir).tries, [tried("Greet the user.", back)]);
    }

    #[test]
    fn a_try_the_program_said_failed_gives_why_and_not_closing_words() {
        let (dir, base) = kept();
        let failed = r#"{"type":"result","subtype":"success","is_error":true,"result":"API Error: 529 Overloaded"}"#;
        keep(&base, 1, "first", Some(failed));
        keep(
            &base,
            2,
            "second",
            Some(r#"{"subtype":"error_max_turns","is_error":true,"num_turns":9}"#),
        );
        assert_eq!(
            told_at(&dir).tries,
            [
                tried("first", Back::Failed("API Error: 529 Overloaded".to_string())),
                tried("second", Back::Failed("error_max_turns".to_string())),
            ]
        );
    }

    #[test]
    fn a_round_under_way_gives_its_message_and_nothing_back() {
        let (dir, base) = kept();
        keep(&base, 1, "Greet the user.", None);
        assert_eq!(told_at(&dir).tries, [tried("Greet the user.", Back::Nothing)]);
    }

    #[test]
    fn a_round_never_run_gives_nothing() {
        let (dir, _base) = kept();
        assert_eq!(told_at(&dir), Told::default());
    }

    #[test]
    fn a_result_that_cannot_be_read_gives_the_message_and_says_so() {
        let (dir, base) = kept();
        keep(&base, 1, "Greet the user.", Some("{\"result\": "));
        let tries = told_at(&dir).tries;
        assert_eq!(tries[0].message, "Greet the user.");
        match &tries[0].back {
            Back::Unreadable(why) => assert!(why.starts_with("It is not a result: "), "{why}"),
            other => panic!("{other:?}"),
        }
    }

    /// What a try that ran with a program this build does not register entered, as a try keeps it.
    const ENTERED_OTHER: &str = concat!(
        r#"{"on":{"program":"other","level":"1","model":"m","effort":null,"directory":null,"account":null},"#,
        r#""fills":[]}"#
    );

    // A try that ran with an agents' program this build does not register is said to be unreadable for that, its
    // program named, both where what came back is read and where what its agent did is; a try whose file of what it
    // entered is torn is said to be unreadable, the file named. Fails where such a try is read by the program that ran
    // the tries kept before tries kept their program, Claude's command line, which takes this stream for one under way,
    // nothing back and nothing done. Milliseconds, in a temporary directory; no other test holds such a try.
    #[test]
    fn a_try_no_registered_program_reads_is_said_to_be_unreadable_and_why() {
        let (dir, base) = kept();
        std::fs::write(at(&base, 1).0, "Greet the user.").unwrap();
        std::fs::write(entered_at(&base, 1), ENTERED_OTHER).unwrap();
        std::fs::write(stream_at(&base, 1), "{\"session\":\"other-1\"}\n{\"return\":{}}\n").unwrap();
        let why = fill(&program().unregistered, &[("program", "other")]);
        assert!(why.contains("other"), "the program is named: {why}");
        assert_eq!(
            told_at(&dir).tries,
            [tried("Greet the user.", Back::Unreadable(why.clone()))]
        );
        let done = doing(
            dir.path(),
            WorkNumber(3),
            RunId(7),
            2,
            Mark::default(),
            &program(),
            &programs(),
        );
        assert_eq!(done, Err(why));
        // A second try, whose file of what it entered is torn, beside a stream Claude's command line printed.
        std::fs::write(at(&base, 2).0, "Again.").unwrap();
        std::fs::write(entered_at(&base, 2), r#"{"on":{"prog"#).unwrap();
        std::fs::write(stream_at(&base, 2), STREAM).unwrap();
        match &told_at(&dir).tries[1].back {
            Back::Unreadable(why) => assert!(why.starts_with("rounds/3/7-2.entered.2.json: "), "{why}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_is_named_from_the_data_directory() {
        let (dir, base) = kept();
        // A directory where the message is: it is there, and cannot be read as a file.
        std::fs::create_dir(at(&base, 1).0).unwrap();
        let why = told(dir.path(), WorkNumber(3), RunId(7), 2, &program(), &programs()).unwrap_err();
        assert!(why.starts_with("rounds/3/7-2.message.md: "), "{why}");
        assert!(!why.contains(&dir.path().display().to_string()), "{why}");
    }

    #[test]
    fn what_is_read_of_a_round_is_bounded_and_each_cut_said() {
        let (dir, base) = kept();
        let bounds = Bounds {
            message: 9,
            result: 16,
            round: 20,
        };
        // Cut inside the two bytes of an é, which is left out whole.
        keep(&base, 1, "Greet thé user.", Some(r#"{"result":"Done, and more."}"#));
        keep(&base, 2, "Again.", Some(r#"{"result":"ok"}"#));
        keep(&base, 3, "And more.", Some(r#"{"result":"ok"}"#));
        keep(&base, 4, "Once more.", None);
        let told = told_within(dir.path(), &base, &bounds, &program(), &programs()).unwrap();
        let ok = || {
            Back::Returned(Returned {
                text: Some("ok".to_string()),
                ..Returned::default()
            })
        };
        let unreadable = fill(&program().too_long, &[("long", "28"), ("most", "16")]);
        assert_eq!(
            told.tries,
            [
                Try {
                    message: "Greet th".to_string(),
                    cut: Some(16),
                    back: Back::Unreadable(unreadable),
                    ran: None,
                },
                tried("Again.", ok()),
                tried("And more.", ok()),
            ]
        );
        // The first three come to 27 bytes, past the round's 20: the fourth is left out.
        assert_eq!(told.left_out, 1);
    }

    // Every try is begun with its stream made empty, and its program prints into it as it goes: a try under way, before
    // its program printed a line, gave nothing back yet and did nothing yet, which is no stream unreadable for having no
    // JSON. Fails where an empty stream is read as one whose last line is no JSON.
    #[test]
    fn a_stream_its_program_has_printed_nothing_into_gives_nothing_back_yet_and_nothing_done() {
        let (dir, base) = kept();
        std::fs::write(at(&base, 1).0, "Greet the user.").unwrap();
        std::fs::write(stream_at(&base, 1), "").unwrap();
        assert_eq!(told_at(&dir).tries, [tried("Greet the user.", Back::Nothing)]);
        let nothing = Doings {
            done: Vec::new(),
            next: mark(1, 0),
        };
        assert_eq!(doing_from(&dir, Mark::default()), nothing);
    }

    // A file of a round that cannot be read is said by its path from the data directory, wherever it is read: the
    // stream and the result and the file of what a try ran on, by what the round was told, and the stream and the file
    // of what a try entered, by what its agent did. A directory stands where the file is: it is there, and cannot be
    // read as a file. Fails where a file's path is said whole, which names the machine's directories on the page.
    #[test]
    fn each_file_of_a_round_that_cannot_be_read_is_named_from_the_data_directory() {
        let from_the_data = |why: &str, file: &str| {
            assert!(why.starts_with(&format!("rounds/3/7-2.{file}: ")), "{why}");
            assert!(!why.contains(&std::env::temp_dir().display().to_string()), "{why}");
        };
        // A directory that holds a file, so that its length is not nothing on any file system.
        let directory = |path: PathBuf| {
            std::fs::create_dir(&path).unwrap();
            std::fs::write(path.join("in"), "x").unwrap();
        };
        let stuck = |put: &dyn Fn(&Path)| {
            let (dir, base) = kept();
            std::fs::write(at(&base, 1).0, "Greet the user.").unwrap();
            put(&base);
            (dir, base)
        };
        let (dir, _) = stuck(&|base| directory(stream_at(base, 1)));
        let why = told(dir.path(), WorkNumber(3), RunId(7), 2, &program(), &programs()).unwrap_err();
        from_the_data(&why, "stream.jsonl");
        let (dir, _) = stuck(&|base| directory(at(base, 1).1));
        let why = told(dir.path(), WorkNumber(3), RunId(7), 2, &program(), &programs()).unwrap_err();
        from_the_data(&why, "result.json");
        let (dir, _) = stuck(&|base| directory(ran_at(base, 1)));
        let why = told(dir.path(), WorkNumber(3), RunId(7), 2, &program(), &programs()).unwrap_err();
        from_the_data(&why, "ran.json");
        let (dir, _) = stuck(&|base| directory(stream_at(base, 1)));
        let why = doing(
            dir.path(),
            WorkNumber(3),
            RunId(7),
            2,
            Mark::default(),
            &program(),
            &programs(),
        )
        .unwrap_err();
        from_the_data(&why, "stream.jsonl");
        let (dir, _) = stuck(&|base| {
            std::fs::write(stream_at(base, 1), STREAM).unwrap();
            std::fs::write(entered_at(base, 1), r#"{"on":{"prog"#).unwrap();
        });
        let why = doing(
            dir.path(),
            WorkNumber(3),
            RunId(7),
            2,
            Mark::default(),
            &program(),
            &programs(),
        )
        .unwrap_err();
        from_the_data(&why, "entered.json");
    }

    // What a try printed is read by the program its file of what it entered names, of those registered, and by the one
    // that ran every try kept before tries kept their program where it names none: the same line, the end of a turn of
    // Codex's, is a result to the first and says nothing to Claude's, which is the program of such a try. Fails where
    // the program named is not the one that reads.
    #[test]
    fn what_a_try_printed_is_read_by_the_registered_program_its_file_names() {
        let both = Registry::new(vec![Arc::new(claude::Claude), Arc::new(codex::Codex)], "claude").expect("two");
        let turn = "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":5}}\n";
        let (dir, base) = kept();
        std::fs::write(at(&base, 1).0, "First.").unwrap();
        std::fs::write(stream_at(&base, 1), turn).unwrap();
        std::fs::write(at(&base, 2).0, "Second.").unwrap();
        std::fs::write(stream_at(&base, 2), turn).unwrap();
        std::fs::write(entered_at(&base, 2), ENTERED_OTHER.replace("other", "codex")).unwrap();
        let tries = told(dir.path(), WorkNumber(3), RunId(7), 2, &program(), &both)
            .unwrap()
            .tries;
        let ended = Back::Returned(Returned {
            text: None,
            structured: None,
            printed: printed(&[("input_tokens", 5.into())]),
        });
        assert_eq!(tries, [tried("First.", Back::Nothing), tried("Second.", ended)]);
    }

    // A try that has ended is read to the end of its stream, though its last line has no newline: once a later try has
    // begun, nothing more will be written to it. While no later try has begun, that line is still being written and is
    // left for a later read (test `what_an_agent_did_is_read_from_every_try_s_stream_in_order_from_a_mark_on`). Fails
    // where an ended try's last line is left out, for it is never read then.
    #[test]
    fn the_last_line_of_a_try_that_ended_is_read_though_no_newline_ends_it() {
        let (dir, base) = kept();
        let echo = assistant(serde_json::json!([{ "type": "tool_use", "name": "Bash", "input": { "command": "ls" } }]));
        std::fs::write(at(&base, 1).0, "First.").unwrap();
        std::fs::write(stream_at(&base, 1), format!("{echo}\n{echo}")).unwrap();
        assert_eq!(
            doing_from(&dir, Mark::default()).done.len(),
            1,
            "the second try has not begun: the line is being written"
        );
        std::fs::write(at(&base, 2).0, "Second.").unwrap();
        let done = doing_from(&dir, Mark::default());
        assert_eq!(done.done.len(), 2, "{done:?}");
        assert_eq!(done.next, mark(2, 0));
    }

    // The tries of a round are read until they come to the round's bound: each after that is left out and counted, and a
    // try that takes the round to the bound itself is the last read. Fails where the bound is one byte too far, which
    // reads a try more than it says, or where only the first try left out is counted.
    #[test]
    fn the_tries_after_those_that_come_to_the_bound_of_a_round_are_each_counted_as_left_out() {
        let (dir, base) = kept();
        let bounds = Bounds {
            message: 100,
            result: 100,
            round: 12,
        };
        for n in 1..=4 {
            keep(&base, n, "123456", None);
        }
        let told = told_within(dir.path(), &base, &bounds, &program(), &programs()).unwrap();
        assert_eq!(told.tries.len(), 2);
        assert_eq!(told.left_out, 2);
    }
}
