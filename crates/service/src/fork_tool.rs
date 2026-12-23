//! The tool `fork`: a cell asks a fork of a round of the session of a work a question, and is given what the fork
//! wrote in the block it named. The request is read here and the result is worded here, from the texts of
//! `agents/tools/fork.toml`; the fork itself is asked as the command line asks it ([`crate::Handle::fork`]).

use std::collections::BTreeMap;

use flow::agents::{Tool, fill};
use serde::Deserialize;

use decide::run::Failure;
use store::WorkNumber;

use crate::{
    ForkAttempt, ForkDiagnostic, ForkEnd, ForkFailed, ForkFile, ForkIo, ForkPreparation, ForkPreview, ForkProblem,
    Forked, PreviewCache, RehearsalRefusal, ResendProblem,
};
use driver::history::LastRefusal;

/// The fields a call of the tool holds. It asks a fork a question, asks what a fork would find, or has the engine send
/// a round's message to a fork again ([`Request::asked`]).
#[derive(Clone, Debug, Deserialize)]
pub struct Request {
    pub work: u64,
    #[serde(default)]
    run: Option<u64>,
    #[serde(default)]
    round: Option<usize>,
    /// The block of the answer, which a fork asked a question needs and no other request does.
    #[serde(default)]
    into: Option<String>,
    #[serde(default)]
    question: Option<String>,
    #[serde(default)]
    read_tree: Option<bool>,
    /// Asks what a fork of the round would find, without asking it.
    #[serde(default)]
    preview: bool,
    #[serde(default)]
    resend: Option<Resend>,
    /// The keys the request holds that the tool's shape has none of.
    #[serde(flatten)]
    other: BTreeMap<String, serde_json::Value>,
}

/// The round whose message is sent to a fork again, and the blocks of it that are given at another version.
#[derive(Clone, Debug, Deserialize)]
pub struct Resend {
    pub run: u64,
    pub round: usize,
    #[serde(default)]
    pub replace: Vec<Replace>,
    #[serde(flatten)]
    pub(crate) other: BTreeMap<String, serde_json::Value>,
}

/// The section of `block` that its heading shows at `version`, given whole at version `with`.
#[derive(Clone, Debug, Deserialize)]
pub struct Replace {
    pub block: String,
    pub version: u64,
    pub with: u64,
    #[serde(flatten)]
    pub(crate) other: BTreeMap<String, serde_json::Value>,
}

/// A question asked of a fork of a round's session.
#[derive(Clone, Debug)]
pub struct Question {
    pub run: u64,
    pub round: Option<usize>,
    pub into: String,
    pub question: String,
    pub read_tree: bool,
}

/// What a request asks.
#[derive(Clone, Debug)]
pub enum Asked {
    /// A fork of the session of the run's round is asked the question and writes its answer in `into`; the round is the
    /// run's last that ended where none is named.
    Question(Question),
    /// What a fork of the run's round would find, which asks no fork.
    Preview {
        run: u64,
        round: Option<usize>,
        read_tree: bool,
    },
    Resend(Resend),
}

impl Request {
    /// What the request holds that the tool's shape does not allow, each key named, where it holds any: a misspelt key
    /// would otherwise be left out unseen, as `round` left out asks the run's last round.
    pub fn unknown(&self) -> Option<String> {
        let resend = self.resend.iter();
        let inside = resend
            .clone()
            .flat_map(|resend| resend.other.keys().map(|key| format!("resend.{key}")));
        let replaced = resend
            .flat_map(|resend| &resend.replace)
            .flat_map(|replace| replace.other.keys().map(|key| format!("resend.replace.{key}")));
        let names: Vec<String> = (self.other.keys().cloned())
            .chain(inside)
            .chain(replaced)
            .map(|key| format!("`{key}`"))
            .collect();
        if names.is_empty() {
            return None;
        }
        let noun = if names.len() == 1 { "field" } else { "fields" };
        Some(format!("unknown {noun} {}", names.join(", ")))
    }

    /// Which of the three the request asks, or why it is none: `resend` stands with `work` alone, and the others name
    /// their run. A question without its block or its words is refused as the fork is prepared.
    pub fn asked(self) -> Result<Asked, String> {
        if let Some(resend) = self.resend {
            let beside = [
                ("run", self.run.is_some()),
                ("round", self.round.is_some()),
                ("into", self.into.is_some()),
                ("question", self.question.is_some()),
                ("read_tree", self.read_tree.is_some()),
                ("preview", self.preview),
            ];
            let beside: Vec<String> = beside
                .iter()
                .filter(|(_, held)| *held)
                .map(|(name, _)| format!("`{name}`"))
                .collect();
            if !beside.is_empty() {
                return Err(format!("`resend` takes `work` alone: leave out {}", beside.join(", ")));
            }
            return Ok(Asked::Resend(resend));
        }
        let run = self.run.ok_or_else(|| "missing field `run`".to_string())?;
        // default: a request that does not ask to read the tree does not.
        let read_tree = self.read_tree.unwrap_or(false);
        if self.preview {
            return Ok(Asked::Preview {
                run,
                round: self.round,
                read_tree,
            });
        }
        Ok(Asked::Question(Question {
            run,
            round: self.round,
            // default: a request that names no block is refused as the fork is prepared.
            into: self.into.unwrap_or_default(),
            // default: the same, for one that asks nothing.
            question: self.question.unwrap_or_default(),
            read_tree,
        }))
    }
}

/// A text of the tool's file, its places filled.
pub fn said(tool: &Tool, name: &str, places: &[(&str, &str)]) -> String {
    // default: the texts a tool's file must hold are required by `TOOL_TEXTS`, so a missing one is a file the engine
    // refused as it read it.
    fill(tool.texts.get(name).map(String::as_str).unwrap_or_default(), places)
}

/// The result of a call that asked a fork, in the tool's words: what the fork wrote in the block asked, what it cost,
/// what was measured of how it began (a compaction before its first call, a first request that held under half of what
/// its round ended with) and what its first request read from the cache, or why no answer was given.
pub fn result(tool: &Tool, into: &str, asked: &Result<Result<Forked, ForkFailed>, String>) -> String {
    let forked = match asked {
        Ok(Ok(forked)) => forked,
        Ok(Err(failed)) => return failure(tool, into, failed),
        // default: the task's error text is the engine's own, not a fact verified of the fork, so the reply says only
        // that the task failed and the cause is unknown; the engine's log holds the text.
        Err(_) => return said(tool, "task_failed", &[]),
    };
    let (cost, start, cache) = took_words(tool, forked);
    let result = match block(forked.answer.as_deref(), into) {
        Block::Text(text) => said(
            tool,
            "answered",
            &[
                ("into", into),
                ("text", &text),
                ("cost", &cost),
                ("start", &start),
                ("cache", &cache),
            ],
        ),
        block => {
            let reason = match block {
                Block::NoReturn => describe(tool, into, &forked.diagnostic, None),
                block => describe(
                    tool,
                    into,
                    &forked.diagnostic,
                    Some(said(tool, block.message(), &[("into", into)])),
                ),
            };
            let name = match forked.answer {
                Some(_) => "unanswered_return",
                None => "unanswered",
            };
            said(
                tool,
                name,
                &[
                    ("into", into),
                    // default: only `unanswered_return` has a place for the return, and it is said where there is one.
                    ("return", forked.answer.as_deref().unwrap_or_default()),
                    ("reason", &reason),
                    ("cost", &cost),
                    ("start", &start),
                    ("cache", &cache),
                ],
            )
        }
    };
    with_reading(tool, forked.diagnostic.reading.as_ref(), result)
}

/// The result of a call that had a round's message sent to a fork again: what the fork returned, whole, with no block of
/// it looked for and none of the message sent, or why it gave nothing.
pub fn resent(tool: &Tool, asked: &Result<Result<Forked, ForkFailed>, String>) -> String {
    let forked = match asked {
        Ok(Ok(forked)) => forked,
        Ok(Err(failed)) => return failure(tool, "", failed),
        // default: as in `result`, the task's error text is the engine's own.
        Err(_) => return said(tool, "task_failed", &[]),
    };
    let (cost, start, cache) = took_words(tool, forked);
    let (name, held) = match &forked.answer {
        Some(answer) => ("resent", answer.clone()),
        None => ("unanswered", describe(tool, "", &forked.diagnostic, None)),
    };
    said(
        tool,
        name,
        &[
            ("return", &held),
            ("reason", &held),
            ("cost", &cost),
            ("start", &start),
            ("cache", &cache),
        ],
    )
}

/// The result of a call that asked what a fork of a round would find.
pub fn previewed(tool: &Tool, preview: &ForkPreview) -> String {
    let held = match preview.held {
        Some(held) => said(tool, "preview_held", &[("held", &held.to_string())]),
        None => said(tool, "preview_held_unknown", &[]),
    };
    let cache = match &preview.cache {
        PreviewCache::Alive => said(tool, "preview_cache_alive", &[]),
        PreviewCache::Expired(minutes) => said(tool, "preview_cache_expired", &[("minutes", &minutes.to_string())]),
        PreviewCache::Removed(account) => said(tool, "preview_cache_removed", &[("account", account)]),
        PreviewCache::AtLimit(account) => said(tool, "preview_cache_limit", &[("account", account)]),
        PreviewCache::Pinned(account) => said(tool, "preview_cache_pinned", &[("account", account)]),
        PreviewCache::Unknown => said(tool, "preview_cache_unknown", &[]),
    };
    let dollars = |micros: u64| format!("{:.4}", micros as f64 / 1e6);
    let cost = match preview.estimate {
        Some((low, high)) if low == high => said(tool, "preview_cost", &[("cost", &dollars(high))]),
        Some((low, high)) => said(
            tool,
            "preview_cost_range",
            &[("low", &dollars(low)), ("high", &dollars(high))],
        ),
        None => said(tool, "preview_cost_unknown", &[]),
    };
    let blocks: Vec<String> = preview.blocks.iter().map(|block| format!("`{block}`")).collect();
    let (run, round) = preview.round;
    said(
        tool,
        "preview",
        &[
            ("run", &run.0.to_string()),
            ("round", &round.to_string()),
            ("held", &held),
            ("cache", &cache),
            ("cost", &cost),
            ("blocks", &blocks.join(", ")),
        ],
    )
}

/// What a fork that ran to its end cost, and what was measured of how it began, each in the tool's words.
fn took_words(tool: &Tool, forked: &Forked) -> (String, String, String) {
    let more = if forked.took.unpriced {
        said(tool, "unpriced", &[])
    } else {
        String::new()
    };
    let cost = format!("{:.4}{more}", forked.took.usd_micros as f64 / 1e6);
    let (start, cache) = cache_words(
        tool,
        work::fork_tree::Cache {
            read: forked.read,
            first_context: forked.first_context,
            compacted: forked.compacted_first,
            held: forked.held,
            expired: forked.expired,
        },
    );
    (cost, start, cache)
}

fn cache_words(tool: &Tool, facts: work::fork_tree::Cache) -> (String, String) {
    // What was measured of how the fork began, each said where it holds and with no cause beside it: the program
    // compacted the session before the fork's first call, and the first request held under half of what the round ended
    // with.
    let mut start = String::new();
    if facts.compacted {
        start.push_str(&said(tool, "compacted", &[]));
        start.push(' ');
    }
    if let (Some(first), Some(held)) = (facts.first_context, facts.held)
        && driver::cache::began_short(first, held)
    {
        start.push_str(&said(
            tool,
            "shorter",
            &[("first", &first.to_string()), ("held", &held.to_string())],
        ));
        start.push(' ');
    }
    let cache = match (facts.read, facts.first_context, facts.held) {
        (Some(read), Some(_), Some(held)) if held > 0 => {
            let share = (read.min(held) * 100 / held).to_string();
            match facts.expired {
                Some(minutes) if driver::cache::missed(read, held) => {
                    said(tool, "expired", &[("share", &share), ("minutes", &minutes.to_string())])
                }
                _ => said(tool, "read", &[("share", &share)]),
            }
        }
        _ => said(tool, "unknown_cache", &[]),
    };
    (start, cache)
}

/// The tool uses only the facts in the diagnostic. The internal failure text is for the command line.
pub fn failure(tool: &Tool, into: &str, failed: &ForkFailed) -> String {
    let reply = describe(tool, into, &failed.diagnostic, None);
    let result = if let Some(took) = failed.took {
        let more = if took.unpriced {
            said(tool, "unpriced", &[])
        } else {
            String::new()
        };
        let cost = format!("{:.4}{more}", took.usd_micros as f64 / 1e6);
        said(tool, "failed_cost", &[("reason", &reply), ("cost", &cost)])
    } else {
        reply
    };
    with_reading(tool, failed.diagnostic.reading.as_ref(), result)
}

fn with_reading(tool: &Tool, reading: Option<&work::fork_tree::Reading>, result: String) -> String {
    let Some(reading) = reading else {
        return result;
    };
    let starts = reading
        .starts
        .iter()
        .map(|start| {
            let confirmed = start.replies.iter().filter(|reply| reply.acknowledged).count();
            said(
                tool,
                "tree_start",
                &[
                    ("start", &start.number.to_string()),
                    ("acknowledged", &confirmed.to_string()),
                    ("replies", &start.replies.len().to_string()),
                ],
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let summary = said(
        tool,
        "tree_history",
        &[
            ("work", &WorkNumber(reading.target).to_string()),
            ("caller", &WorkNumber(reading.caller).to_string()),
            ("call", &reading.call.0.to_string()),
            ("starts", &starts),
        ],
    );
    format!("{summary}\n\n{result}")
}

pub(crate) fn recovered(
    tool: &Tool,
    into: &str,
    answer: &str,
    took: work::Took,
    reading: &work::fork_tree::Reading,
) -> String {
    let Block::Text(text) = block(Some(answer), into) else {
        return said(tool, "tree_read_unavailable", &[]);
    };
    let extra = if took.unpriced {
        said(tool, "unpriced", &[])
    } else {
        String::new()
    };
    let cost = format!("{:.4}{extra}", took.usd_micros as f64 / 1e6);
    let cache = reading
        .starts
        .iter()
        .find(|start| start.ended == work::fork_tree::End::Answered)
        .map(|start| start.cache)
        // default: A record without an answered start gives no cache facts.
        .unwrap_or_default();
    let (start, cache) = cache_words(tool, cache);
    let answer = said(
        tool,
        "answered",
        &[
            ("into", into),
            ("text", &text),
            ("cost", &cost),
            ("start", &start),
            ("cache", &cache),
        ],
    );
    with_reading(tool, Some(reading), answer)
}

fn describe(tool: &Tool, into: &str, diagnostic: &ForkDiagnostic, returned: Option<String>) -> String {
    let last = attempt(tool, into, &diagnostic.attempt, returned);
    match &diagnostic.earlier {
        Some(earlier) => said(
            tool,
            "retried",
            &[("first", &attempt(tool, into, earlier, None)), ("second", &last)],
        ),
        None => last,
    }
}

fn attempt(tool: &Tool, into: &str, attempt: &ForkAttempt, returned: Option<String>) -> String {
    let progress = match attempt {
        ForkAttempt::Started(progress) => progress,
        ForkAttempt::NotStarted(problem) => {
            let reason = preparation(tool, into, problem);
            return said(tool, "not_started", &[("reason", &reason)]);
        }
    };
    let end = match progress.end {
        // default: an end that returned, with no block read from the return to tell, is told as a missing return, as
        // nothing of the return is known to say more.
        ForkEnd::Returned => returned.unwrap_or_else(|| said(tool, "missing_return", &[])),
        ForkEnd::PlainText => said(tool, "plain_text", &[]),
        ForkEnd::MissingReturn => said(tool, "missing_return", &[]),
        ForkEnd::UnreadableReturn => said(tool, "unreadable_return", &[]),
        ForkEnd::ProgramError => said(tool, "program_error", &[]),
        ForkEnd::Incomplete { ended, expected } => said(
            tool,
            "incomplete",
            &[("ended", &ended.to_string()), ("expected", &expected.to_string())],
        ),
        ForkEnd::Stopped => said(tool, "stopped", &[]),
        ForkEnd::StoppedAsItBegan => said(tool, "stopped_as_it_began", &[]),
        ForkEnd::ProcessIo => said(tool, "process_io", &[]),
        ForkEnd::Isolated(stop) => trial_stopped(tool, stop),
        ForkEnd::OutputIo(io) => {
            let (file, kind) = io_words(tool, io);
            let action = match io.file {
                ForkFile::Calls => "action_read",
                _ => "action_keep",
            };
            said(
                tool,
                "output_io",
                &[("action", &said(tool, action, &[])), ("file", &file), ("kind", &kind)],
            )
        }
    };
    let name = match progress.problem {
        Some(ForkProblem::SessionUnavailable) => Some("session_unavailable"),
        Some(ForkProblem::AuthenticationRejected | ForkProblem::OpeningReported(Failure::CannotRun)) => {
            Some("authentication_rejected")
        }
        Some(ForkProblem::Reported(kind) | ForkProblem::OpeningReported(kind)) => match kind {
            Failure::UsageLimit => Some("usage_limit"),
            Failure::Unavailable => Some("service_unavailable"),
            Failure::PromptTooLong => Some("prompt_too_long"),
            Failure::Unreadable if progress.end != ForkEnd::UnreadableReturn => Some("unreadable_return"),
            Failure::Offline => Some("offline"),
            Failure::NoModel => Some("no_model"),
            Failure::Flagged => Some("flagged"),
            _ => None,
        },
        None => None,
    };
    let why = name.or_else(|| {
        matches!(
            progress.end,
            ForkEnd::ProgramError | ForkEnd::Incomplete { .. } | ForkEnd::Stopped | ForkEnd::ProcessIo
        )
        .then_some("unknown_cause")
    });
    let activity = match progress.question_calls {
        Some(true) => "question_call",
        Some(false) => "no_question_call",
        None => "unknown_question_call",
    };
    let activity = said(tool, activity, &[]);
    let progress_text = if matches!(progress.problem, Some(ForkProblem::OpeningReported(_))) {
        "progress_with_opening_cause"
    } else {
        "progress_with_cause"
    };
    match why {
        Some(why) => said(
            tool,
            progress_text,
            &[
                ("stage", &end),
                ("cause", &said(tool, why, &[])),
                ("activity", &activity),
            ],
        ),
        None => said(tool, "progress", &[("stage", &end), ("activity", &activity)]),
    }
}

fn trial_stopped(tool: &Tool, stop: work::fork_tree::Stop) -> String {
    use work::fork_tree::{Reason, Stage};
    let stage = match stop.stage {
        Stage::Opening => "tree_stage_opening",
        Stage::Question => "tree_stage_question",
        Stage::Read => "tree_stage_read",
        Stage::Reply => "tree_stage_reply",
        Stage::Final => "tree_stage_final",
        Stage::Evidence => "tree_stage_evidence",
    };
    let reason = match stop.reason {
        Reason::Version => "tree_stop_version",
        Reason::Tools => "tree_stop_tools",
        Reason::ToolCalled => "tree_stop_tool_called",
        Reason::Connectors => "tree_stop_connectors",
        Reason::Protocol => "tree_stop_protocol",
        Reason::Receipt => "tree_stop_receipt",
        Reason::InvalidRequest => "tree_stop_invalid_request",
        Reason::InvalidAnswer => "tree_stop_invalid_answer",
        Reason::Limit => "tree_stop_limit",
        Reason::Repeated => "tree_stop_repeated",
        Reason::Input => "tree_stop_input",
        Reason::Stopped => "tree_stop_stopped",
        Reason::ProgramEnded => "tree_stop_program",
        Reason::Evidence => "tree_stop_evidence",
    };
    said(
        tool,
        "tree_stopped",
        &[("stage", &said(tool, stage, &[])), ("reason", &said(tool, reason, &[]))],
    )
}

fn preparation(tool: &Tool, into: &str, problem: &ForkPreparation) -> String {
    let name = match problem {
        ForkPreparation::Unknown => "unknown_cause",
        ForkPreparation::EmptyQuestion => "empty_question",
        ForkPreparation::MissingDestination => "missing_destination",
        ForkPreparation::InvalidDestination { blocks } => {
            let blocks: Vec<String> = blocks.iter().map(|block| format!("`{block}`")).collect();
            return said(
                tool,
                "invalid_destination",
                &[("into", into), ("blocks", &blocks.join(", "))],
            );
        }
        ForkPreparation::Flagged => "round_flagged",
        ForkPreparation::SessionLost => "session_lost",
        ForkPreparation::PinnedAccountRemoved => "pinned_account_removed",
        ForkPreparation::OtherProgramSession => "other_program_session",
        ForkPreparation::NoMessage => "no_message",
        ForkPreparation::RoundUnavailable => "round_unavailable",
        ForkPreparation::RoundUnderWay => "round_under_way",
        ForkPreparation::SessionUnavailable => "session_unavailable",
        ForkPreparation::RoundSessionUnreadable => "round_session_unreadable",
        ForkPreparation::RoundPermissionsUnavailable => "round_permissions_unavailable",
        ForkPreparation::TreeProjectUnavailable => "tree_project_unavailable",
        ForkPreparation::TreeProjectMismatch => "tree_project_mismatch",
        ForkPreparation::TreeVersionUnavailable => "tree_version_unavailable",
        ForkPreparation::TreeReadUnavailable => "tree_read_unavailable",
        ForkPreparation::Resend(problem) => return unsent(tool, problem),
        ForkPreparation::RehearsalRefused(refusal) => match refusal {
            RehearsalRefusal::Session => "rehearsal_session",
            RehearsalRefusal::Setup => "rehearsal_setup",
            RehearsalRefusal::Exchange => "rehearsal_exchange",
            RehearsalRefusal::Ended => "rehearsal_ended",
            RehearsalRefusal::Attached => "rehearsal_attached",
            RehearsalRefusal::AfterCut => "rehearsal_after_cut",
            RehearsalRefusal::Tools => "rehearsal_tools",
            RehearsalRefusal::History => "rehearsal_history",
        },
        ForkPreparation::SessionIdUnavailable => "session_id_unavailable",
        ForkPreparation::EarlierRoundUnsupported {
            program,
            run,
            round,
            last,
            last_refused,
        } => {
            let state = match last_refused {
                Some(LastRefusal::UnderWay) => said(tool, "last_round_under_way", &[]),
                Some(LastRefusal::Flagged) => said(tool, "last_round_flagged", &[]),
                None => String::new(),
            };
            return said(
                tool,
                "earlier_round_unsupported",
                &[
                    ("program", program),
                    ("run", &run.0.to_string()),
                    ("round", &round.to_string()),
                    ("last_run", &last.0.0.to_string()),
                    ("last_round", &last.1.to_string()),
                    ("state", &state),
                ],
            );
        }
        ForkPreparation::SessionBusy => "session_busy",
        ForkPreparation::WorktreeUnavailable => "worktree_unavailable",
        ForkPreparation::CredentialUnavailable => "credential_unavailable",
        ForkPreparation::EngineStopping => "engine_stopping",
        ForkPreparation::EngineEnded => "engine_ended",
        ForkPreparation::BeginningNotRecorded => "beginning_not_recorded",
        ForkPreparation::GivenUp => "given_up",
        ForkPreparation::SpawnFailed => "spawn_failed",
        ForkPreparation::OwnFilesUnwritable(_) => "own_files_unwritable",
    };
    let (file, kind) = match problem {
        ForkPreparation::OwnFilesUnwritable(io) => io_words(tool, *io),
        // default: the other refusal templates have no file or kind of failure to name.
        _ => Default::default(),
    };
    said(tool, name, &[("into", into), ("file", &file), ("kind", &kind)])
}

/// Why a round's message could not be sent to a fork again, in the tool's words.
fn unsent(tool: &Tool, problem: &ResendProblem) -> String {
    let (name, block, shown) = match problem {
        ResendProblem::VersionUnread { block, version } => ("version_unread", block.as_str(), *version),
        ResendProblem::FlowUnread => ("flow_unread", "", 0),
        ResendProblem::NoEarlierRound => ("no_earlier_round", "", 0),
        ResendProblem::Project => ("resend_project", "", 0),
        ResendProblem::Flagged => ("resend_flagged", "", 0),
        ResendProblem::NoMessage => ("message_missing", "", 0),
        ResendProblem::WordsNotKept => ("words_not_kept", "", 0),
        ResendProblem::Version { block, version } => ("no_version", block.as_str(), *version),
        ResendProblem::NotAsKept { block } => ("not_as_kept", block.as_str(), 0),
        ResendProblem::SectionMissing { block, shown } => ("section_missing", block.as_str(), *shown),
        ResendProblem::SectionSeveral { block, shown } => ("section_several", block.as_str(), *shown),
        ResendProblem::SectionTwice { block, shown } => ("section_twice", block.as_str(), *shown),
    };
    said(tool, name, &[("block", block), ("version", &shown.to_string())])
}

/// The file of a fork the engine could not write or read, and the kind of failure the system gave, in the tool's words.
/// No path is in them: the failure's whole text is in the engine's log and the command line's.
fn io_words(tool: &Tool, io: ForkIo) -> (String, String) {
    let file = match io.file {
        ForkFile::Directory => "file_directory",
        ForkFile::Question => "file_question",
        ForkFile::StartFiles => "file_start_files",
        ForkFile::Stream => "file_stream",
        ForkFile::Calls => "file_calls",
        ForkFile::Answer => "file_answer",
    };
    (said(tool, file, &[]), io.kind.to_string())
}

/// What the fork wrote in the requested text block, for the command line as well as the tool.
pub fn written(answer: Option<&str>, into: &str) -> Option<String> {
    match block(answer, into) {
        Block::Text(text) => Some(text),
        _ => None,
    }
}

enum Block {
    Text(String),
    NoReturn,
    Unreadable,
    Tools,
    Mixed,
    NoOutcome,
    Missing,
    Blank,
    WrongType,
}

impl Block {
    fn message(&self) -> &'static str {
        match self {
            Self::Text(_) | Self::NoReturn => unreachable!("these results have their own text"),
            Self::Unreadable => "unreadable_return",
            Self::Tools => "tools_return",
            Self::Mixed => "mixed_return",
            Self::NoOutcome => "no_outcome",
            Self::Missing => "omitted_block",
            Self::Blank => "blank_block",
            Self::WrongType => "wrong_block_type",
        }
    }
}

fn block(answer: Option<&str>, into: &str) -> Block {
    use serde_json::Value;
    let Some(answer) = answer else { return Block::NoReturn };
    // default: an answer that is no JSON is told as unreadable, which the reply says.
    let Ok(answer) = serde_json::from_str::<Value>(answer) else {
        return Block::Unreadable;
    };
    let outcome = answer.get("outcome").filter(|outcome| outcome.is_object());
    let tools = answer.get("tools").is_some_and(Value::is_object);
    let outcome = match (outcome, tools) {
        (Some(outcome), false) => outcome,
        (Some(_), true) => return Block::Mixed,
        (None, true) => return Block::Tools,
        (None, false) => return Block::NoOutcome,
    };
    match outcome.get("outputs").and_then(|outputs| outputs.get(into)) {
        None | Some(Value::Null) => Block::Missing,
        Some(Value::String(text)) if text.trim().is_empty() => Block::Blank,
        Some(Value::String(text)) => Block::Text(text.clone()),
        Some(_) => Block::WrongType,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool() -> Tool {
        toml::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/fork.toml"
        )))
        .expect("the file of fork reads")
    }

    fn returned() -> ForkDiagnostic {
        ForkDiagnostic::started(crate::ForkProgress {
            end: ForkEnd::Returned,
            question_calls: None,
            problem: None,
        })
    }

    const MIXED_RETURN: &str = r#"{"outcome":{"outputs":{"found":"Rejected text."}},"tools":{"query":[]}}"#;

    // `resend` stands with `work` alone, and a question keeps its fields. Fails where a request that asks both is taken
    // as one of them, or a question lacks a field and is asked all the same.
    #[test]
    fn a_request_is_a_question_or_a_resend_and_not_both() {
        let asked = |request: &str| serde_json::from_str::<Request>(request).expect("read").asked();
        let resend =
            asked(r#"{"work":1,"resend":{"run":5,"round":1,"replace":[{"block":"plan","version":2,"with":1}]}}"#);
        let Ok(Asked::Resend(resend)) = resend else {
            panic!("a resend: {resend:?}");
        };
        assert_eq!((resend.run, resend.round, resend.replace.len()), (5, 1, 1));
        let misspelt = serde_json::from_str::<Request>(
            r#"{"work":1,"resend":{"run":5,"round":1,"replaces":[],"replace":[{"block":"plan","version":2,"with":1,"wth":3}]}}"#,
        );
        assert_eq!(
            misspelt.expect("read").unknown().as_deref(),
            Some("unknown fields `resend.replaces`, `resend.replace.wth`")
        );
        let both = asked(r#"{"work":1,"run":5,"into":"found","resend":{"run":5,"round":1}}"#);
        assert_eq!(
            both.err().as_deref(),
            Some("`resend` takes `work` alone: leave out `run`, `into`")
        );
        let previewed = asked(r#"{"work":1,"resend":{"run":5,"round":1},"preview":true}"#);
        assert_eq!(
            previewed.err().as_deref(),
            Some("`resend` takes `work` alone: leave out `preview`")
        );
        assert_eq!(
            asked(r#"{"work":1,"into":"found"}"#).err().as_deref(),
            Some("missing field `run`")
        );
        let preview = asked(r#"{"work":1,"run":5,"preview":true}"#);
        assert!(
            matches!(
                preview,
                Ok(Asked::Preview {
                    run: 5,
                    round: None,
                    read_tree: false
                })
            ),
            "{preview:?}"
        );
    }

    // A resent message's return is given whole, a request for tools among it, with what the fork cost; no block is
    // looked for. Fails where a return without an outcome is told as giving nothing.
    #[test]
    fn a_resent_message_gives_the_whole_return() {
        let answer = r#"{"tools":{"query":[{"sql":"SELECT 1"}]}}"#;
        let forked = Forked {
            answer: Some(answer.to_string()),
            ..text_without_return(ForkEnd::Returned, None, true)
        };
        let reply = resent(&tool(), &Ok(Ok(forked)));
        assert!(reply.starts_with(&format!("{answer}\n\nThe fork cost $")), "{reply}");
    }

    #[test]
    fn a_fork_refused_before_start_says_which_part_of_the_request_is_unavailable() {
        let tool = tool();
        for (problem, reason) in [
            (
                ForkPreparation::InvalidDestination {
                    blocks: vec!["notes".to_string(), "why".to_string()],
                },
                "The session's return form does not allow `found` as a text block. It allows `notes`, `why`.",
            ),
            (
                ForkPreparation::SessionUnavailable,
                "The requested session or its starting point is unavailable.",
            ),
            (
                ForkPreparation::EarlierRoundUnsupported {
                    program: "codex".to_string(),
                    run: decide::RunId(7),
                    round: 1,
                    last: (decide::RunId(7), 2),
                    last_refused: None,
                },
                "The engine recorded a later attempt for the same session after run 7 round 1. \
                 The agents' program codex can fork only at the session's end, which is round 2 of run 7.",
            ),
            (
                ForkPreparation::WorktreeUnavailable,
                "The work's checkout is unavailable.",
            ),
            (ForkPreparation::Unknown, "The specific cause is unknown."),
            (
                ForkPreparation::Resend(ResendProblem::NoEarlierRound),
                "The round is the first its session held, so no fork can begin before it.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::Project),
                "A message is sent again only where both works belong to the same recorded project.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::Flagged),
                "The service's safety check flagged the round's message.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::NoMessage),
                "The round's message is missing or was not kept whole.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::WordsNotKept),
                "The words of the round's flow version were not kept.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::Version {
                    block: "plan".to_string(),
                    version: 9,
                }),
                "`plan` has no version 9 to give.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::VersionUnread {
                    block: "plan".to_string(),
                    version: 3,
                }),
                "Version 3 of `plan` cannot be read, so nothing was sent.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::FlowUnread),
                "The round's flow version cannot be read, so nothing was sent.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::NotAsKept {
                    block: "plan".to_string(),
                }),
                "A message gives `plan` in a form made for the round or cut, so `replace` cannot give another version \
                 of it.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::SectionMissing {
                    block: "plan".to_string(),
                    shown: 2,
                }),
                "No heading of the message shows `plan` at version 2.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::SectionSeveral {
                    block: "plan".to_string(),
                    shown: 2,
                }),
                "More than one heading of the message shows `plan` at version 2.",
            ),
            (
                ForkPreparation::Resend(ResendProblem::SectionTwice {
                    block: "plan".to_string(),
                    shown: 2,
                }),
                "`replace` names `plan` at version 2 more than once.",
            ),
            (ForkPreparation::EngineStopping, "The engine is stopping."),
            (ForkPreparation::EngineEnded, "The engine has ended."),
            (
                ForkPreparation::Flagged,
                "The service's safety check flagged the round, and a fork of it would send the refused message again. \
                 Ask an earlier round.",
            ),
            (
                ForkPreparation::EarlierRoundUnsupported {
                    program: "codex".to_string(),
                    run: decide::RunId(7),
                    round: 1,
                    last: (decide::RunId(8), 1),
                    last_refused: Some(driver::history::LastRefusal::Flagged),
                },
                "The engine recorded a later attempt for the same session after run 7 round 1. \
                 The agents' program codex can fork only at the session's end, which is round 1 of run 8. The service's \
                 safety check flagged that round, so no round of the session can be forked now.",
            ),
            (
                ForkPreparation::RehearsalRefused(RehearsalRefusal::Session),
                "The engine's rehearsal could not read or cut the recorded session.",
            ),
            (
                ForkPreparation::RehearsalRefused(RehearsalRefusal::Setup),
                "The engine could not run its rehearsal.",
            ),
            (
                ForkPreparation::RehearsalRefused(RehearsalRefusal::Exchange),
                "In the engine's rehearsal the program's reports or receipts did not pass the checks of the exchange.",
            ),
            (
                ForkPreparation::RehearsalRefused(RehearsalRefusal::Ended),
                "The program ended before it answered each message of the engine's rehearsal.",
            ),
            (
                ForkPreparation::RehearsalRefused(RehearsalRefusal::Attached),
                "In the engine's rehearsal the program sent a file it must not read.",
            ),
            (
                ForkPreparation::RehearsalRefused(RehearsalRefusal::AfterCut),
                "In the engine's rehearsal the program sent a message after the one the fork begins at.",
            ),
            (
                ForkPreparation::RehearsalRefused(RehearsalRefusal::Tools),
                "In the engine's rehearsal the program offered the model a tool besides the return, or sent a request the engine could not read.",
            ),
            (
                ForkPreparation::RehearsalRefused(RehearsalRefusal::History),
                "In the engine's rehearsal the program did not send the session's history.",
            ),
            (
                ForkPreparation::BeginningNotRecorded,
                "The engine could not record the fork's beginning.",
            ),
        ] {
            let failed = ForkFailed::before_start("/private/fork-test: internal detail", problem);
            let reply = result(&tool, "found", &Ok(Err(failed)));
            assert_eq!(reply, format!("The fork's program did not start. {reason}"));
        }
    }

    #[test]
    fn a_preview_says_each_fact_it_does_not_know() {
        let preview = ForkPreview {
            round: (decide::RunId(7), 1),
            held: None,
            cache: PreviewCache::Unknown,
            estimate: None,
            blocks: vec!["found".to_string()],
        };
        assert_eq!(
            previewed(&tool(), &preview),
            "Round 1 of run 7 can be forked. What its session held is not known. Whether the cache still holds it is not \
             known. What a fork may cost is not known. `into` may name `found`. A fork does not hold the results of what \
             the round asked the engine for."
        );
    }

    #[test]
    fn a_fork_refusal_fills_the_existing_fields_in_custom_templates() {
        let mut tool = tool();
        tool.texts.insert(
            "own_files_unwritable".to_string(),
            "Could not write the {file} for {into}: {kind}.".to_string(),
        );
        tool.texts.insert(
            "session_unavailable".to_string(),
            "The session for {into} is unavailable. File [{file}], kind [{kind}].".to_string(),
        );
        let problems = [
            ForkPreparation::OwnFilesUnwritable(ForkIo {
                file: ForkFile::Question,
                kind: std::io::ErrorKind::PermissionDenied,
            }),
            ForkPreparation::SessionUnavailable,
        ];
        let replies = problems.map(|problem| {
            let failed = ForkFailed::before_start("internal detail", problem);
            result(&tool, "found", &Ok(Err(failed)))
        });
        assert_eq!(
            replies,
            [
                "The fork's program did not start. Could not write the file of the question for found: permission denied.",
                "The fork's program did not start. The session for found is unavailable. File [], kind [].",
            ]
        );
    }

    // A file the engine could not keep or read after the program ran is named, with the system's words for the failure
    // and no path or program text; one the engine could not write before the program started says the same of the
    // file. Fails where the tool says only that the output could not be read or kept, or the cause is unknown.
    #[test]
    fn a_fork_says_which_of_its_files_the_engine_could_not_keep_or_read_and_the_kind_of_failure() {
        use std::io::ErrorKind;
        let tool = tool();
        let silent = "Whether the question reached the model is unknown.";
        for (file, kind, reason) in [
            (
                ForkFile::Stream,
                ErrorKind::PermissionDenied,
                "could not keep its record of the program's stream: permission denied.",
            ),
            (
                ForkFile::Calls,
                ErrorKind::IsADirectory,
                "could not read its record of the program's calls: is a directory.",
            ),
            (
                ForkFile::Answer,
                ErrorKind::StorageFull,
                "could not keep its copy of the fork's answer: no storage space.",
            ),
        ] {
            let failed = interrupted(ForkEnd::OutputIo(ForkIo { file, kind }), None);
            let reply = result(&tool, "found", &Ok(Err(failed)));
            assert_eq!(
                reply,
                format!("The program started, but the engine {reason} {silent}\n\nThe fork cost $0.0810."),
                "{file:?}"
            );
            assert!(PRIVATE_DETAILS.iter().all(|detail| !reply.contains(detail)), "{reply}");
        }
        for (file, name) in [
            (ForkFile::Directory, "directory for the fork's files"),
            (ForkFile::Question, "file of the question"),
            (ForkFile::StartFiles, "files the program is started with"),
            (ForkFile::Stream, "record of the program's stream"),
        ] {
            let io = ForkIo {
                file,
                kind: ErrorKind::NotADirectory,
            };
            let refused = ForkFailed::before_start("/private/path: details", ForkPreparation::OwnFilesUnwritable(io));
            assert_eq!(
                result(&tool, "found", &Ok(Err(refused))),
                format!("The fork's program did not start. The engine could not write its {name}: not a directory.")
            );
        }
    }

    #[test]
    fn a_fork_says_authentication_was_rejected_and_limits_process_errors_to_the_known_stage() {
        let tool = tool();
        for (end, problem, reason) in [
            (
                ForkEnd::ProgramError,
                Some(ForkProblem::AuthenticationRejected),
                "The program reported an error and gave no structured return. The model service rejected authentication.",
            ),
            (
                ForkEnd::Incomplete { ended: 1, expected: 2 },
                Some(ForkProblem::OpeningReported(Failure::CannotRun)),
                concat!(
                    "The program started but ended only 1 of 2 messages. It gave no result for the question. ",
                    "The opening message failed. The model service rejected authentication."
                ),
            ),
            (
                ForkEnd::ProcessIo,
                None,
                "The program started, but the engine could not finish the run. The specific cause is unknown.",
            ),
        ] {
            let failed = ForkFailed {
                why: "sensitive program error".to_string(),
                diagnostic: Box::new(ForkDiagnostic::started(crate::ForkProgress {
                    end,
                    problem,
                    question_calls: None,
                })),
                took: None,
                left: 0,
                on: None,
            };
            let reply = result(&tool, "found", &Ok(Err(failed)));
            assert_eq!(
                reply,
                format!("{reason} Whether the question reached the model is unknown.")
            );
        }
    }

    // Whatever the carrier kept of a failure besides the diagnostic (the program's own text, an error's words, an attempted
    // return, the line that stopped the program) is for the command line: the caller's reply holds none of it.
    const PRIVATE_DETAILS: [&str; 4] = [
        "unrelated-comment",
        "/private/fork-test/credential",
        "rejected-attempt",
        "raw-stop-line",
    ];

    fn spent() -> work::Took {
        work::Took {
            usd_micros: 81_000,
            ..work::Took::NOTHING
        }
    }

    fn progress(end: ForkEnd, problem: Option<ForkProblem>, question_calls: Option<bool>) -> crate::ForkProgress {
        crate::ForkProgress {
            end,
            problem,
            question_calls,
        }
    }

    /// A fork whose program ended with its own text and no structured return.
    fn text_without_return(end: ForkEnd, problem: Option<ForkProblem>, question_calls: bool) -> Forked {
        Forked {
            into: "found".to_string(),
            answer: None,
            text: PRIVATE_DETAILS.join(" "),
            diagnostic: ForkDiagnostic::started(progress(end, problem, Some(question_calls))),
            took: spent(),
            read: None,
            first_context: None,
            compacted_first: false,
            held: None,
            expired: None,
            round: (decide::RunId(1), 1),
            kept: String::new(),
            account: String::new(),
            instead: None,
            usage: Vec::new(),
            account_addition: None,
            left: 0,
            on: None,
        }
    }

    /// A fork that failed after its program started, the failure's words the private details.
    fn interrupted(end: ForkEnd, problem: Option<ForkProblem>) -> ForkFailed {
        ForkFailed {
            why: PRIVATE_DETAILS.join(" "),
            diagnostic: Box::new(ForkDiagnostic::started(progress(end, problem, None))),
            took: Some(spent()),
            left: 0,
            on: None,
        }
    }

    // A fork that ended without a structured return is told by what the diagnostic knows of it: the stage, a recognized
    // cause or that it is unknown, and whether the question had a model call; each kind of end the carrier gives is worded
    // so. Fails where a fact is not said, an unknown cause is left unsaid, a reported call is said of a program that
    // reported none, or any of the private details is in the reply.
    #[test]
    fn a_fork_without_a_return_is_told_by_its_stage_cause_and_model_call_and_by_none_of_the_programs_words() {
        let tool = tool();
        let reached_unknown = "Whether the question reached the model is unknown.";
        for (asked, said) in [
            (
                Ok(text_without_return(
                    ForkEnd::ProgramError,
                    Some(ForkProblem::Reported(Failure::Unavailable)),
                    true,
                )),
                [
                    "The program reported an error",
                    "The model service was unavailable.",
                    "The program reported a model call for the question.",
                ],
            ),
            (
                Ok(text_without_return(ForkEnd::ProgramError, None, true)),
                [
                    "The program reported an error",
                    "The specific cause is unknown.",
                    "The program reported a model call for the question.",
                ],
            ),
            (
                Ok(text_without_return(ForkEnd::PlainText, None, false)),
                [
                    "The program ended with plain text and no structured return.",
                    "The program reported no model call for the question.",
                    reached_unknown,
                ],
            ),
            (
                Err(interrupted(ForkEnd::Incomplete { ended: 1, expected: 2 }, None)),
                [
                    "ended only 1 of 2 messages",
                    "The specific cause is unknown.",
                    reached_unknown,
                ],
            ),
            (
                Err(interrupted(
                    ForkEnd::Stopped,
                    Some(ForkProblem::Reported(Failure::PromptTooLong)),
                )),
                [
                    "The program started and was stopped.",
                    "The prompt exceeded the model's limit.",
                    reached_unknown,
                ],
            ),
        ] {
            let reply = result(&tool, "found", &Ok(asked));
            for fact in said {
                assert!(reply.contains(fact), "missing {fact:?} in {reply}");
            }
            for detail in PRIVATE_DETAILS {
                assert!(!reply.contains(detail), "{reply}");
            }
        }
    }

    // A fork that ran twice, its first start met by the usage limit and its second refused before its program ran, is
    // told as two attempts in order, and what it cost once. Fails where an attempt is left out or told after the other,
    // where the cost is said twice, or where any of the private details is in the reply.
    #[test]
    fn a_fork_that_ran_twice_is_told_as_its_two_attempts_in_order_with_its_one_cost() {
        let mut failed = ForkFailed::before_start(PRIVATE_DETAILS.join(" "), ForkPreparation::CredentialUnavailable);
        failed.diagnostic.earlier = Some(ForkAttempt::Started(progress(
            ForkEnd::ProgramError,
            Some(ForkProblem::Reported(Failure::UsageLimit)),
            Some(true),
        )));
        failed.took = Some(spent());
        let reply = result(&tool(), "found", &Ok(Err(failed)));
        assert!(
            reply.starts_with("First attempt: The program reported an error"),
            "{reply}"
        );
        assert!(reply.contains("The account reached its usage limit."), "{reply}");
        assert!(
            reply.contains(
                "\nSecond attempt: The fork's program did not start. The account's credential could not be supplied."
            ),
            "{reply}"
        );
        assert_eq!(reply.matches("The fork cost $0.0810.").count(), 1, "{reply}");
        for detail in PRIVATE_DETAILS {
            assert!(!reply.contains(detail), "{reply}");
        }
    }

    // A trial stopped as the program listed another tool and one stopped as the model called one say each its own
    // cause. Fails where the two are told in one text.
    #[test]
    fn a_listed_tool_and_a_called_tool_are_told_apart() {
        use work::fork_tree::{Reason, Stage, Stop};
        let tool = tool();
        let told = |reason| {
            let stop = Stop {
                stage: Stage::Question,
                reason,
            };
            result(&tool, "found", &Ok(Err(interrupted(ForkEnd::Isolated(stop), None))))
        };
        let (listed, called) = (told(Reason::Tools), told(Reason::ToolCalled));
        assert!(
            listed.contains("did not report StructuredOutput as its only tool"),
            "{listed}"
        );
        assert!(
            called.contains("The model called a tool other than StructuredOutput."),
            "{called}"
        );
        assert!(!called.contains("did not report"), "{called}");
    }

    // Only the requested nonblank text from an outcome alone is an answer. A mixed return is refused even when it
    // includes that text, so the command line and the tool judge the same return the same way.
    #[test]
    fn what_a_fork_wrote_is_read_from_the_block_it_was_asked_to_write_in_and_nothing_else_is_an_answer() {
        let outcome = |outputs: &str| format!(r#"{{"outcome": {{"dealt_with": [], "outputs": {outputs}}}}}"#);
        assert_eq!(
            written(Some(&outcome(r#"{"found": "Two words."}"#)), "found").as_deref(),
            Some("Two words.")
        );
        assert_eq!(written(Some(&outcome(r#"{"found": "  "}"#)), "found"), None);
        assert_eq!(written(Some(&outcome(r#"{"found": 3}"#)), "found"), None);
        assert_eq!(written(Some(&outcome(r#"{"found": ["Two."]}"#)), "found"), None);
        assert_eq!(written(Some(&outcome(r#"{"plan_owner": "Not it."}"#)), "found"), None);
        assert_eq!(written(Some(r#"{"tools": {"query": []}}"#), "found"), None);
        assert_eq!(written(Some(MIXED_RETURN), "found"), None);
        assert_eq!(written(Some("not json"), "found"), None);
        assert_eq!(written(None, "found"), None);
    }

    // A result says the block, what the fork cost and the share of the session read from the cache, in the file's words,
    // and says plainly where the block holds nothing. Fails where a low share is said to be more than a low share.
    #[test]
    fn a_result_gives_the_answer_the_cost_and_the_cache_and_says_where_the_block_holds_nothing() {
        let forked = |answer: &str, read: u64| Forked {
            into: "found".to_string(),
            answer: Some(answer.to_string()),
            text: String::new(),
            diagnostic: ForkDiagnostic::started(progress(ForkEnd::Returned, None, Some(true))),
            took: work::Took {
                usd_micros: 1_234_500,
                ..work::Took::NOTHING
            },
            read: Some(read),
            first_context: Some(1_000),
            compacted_first: false,
            held: Some(1_000),
            expired: None,
            round: (decide::RunId(3), 2),
            kept: String::new(),
            account: String::new(),
            instead: None,
            usage: Vec::new(),
            account_addition: None,
            left: 0,
            on: None,
        };
        let tool = tool();
        let answered = result(
            &tool,
            "found",
            &Ok(Ok(forked(
                r#"{"outcome": {"outputs": {"found": "Reads two ways."}}}"#,
                900,
            ))),
        );
        assert!(answered.starts_with("found:\nReads two ways."), "{answered}");
        assert!(answered.contains("The fork cost $1.2345."), "{answered}");
        assert!(answered.contains("read 90% of the session"), "{answered}");
        let cases = [
            (
                r#"{"outcome":{"outputs":{}}}"#,
                "The fork returned an outcome that omitted `found`.",
            ),
            (
                r#"{"outcome":{"outputs":{"found":null}}}"#,
                "The fork returned an outcome that omitted `found`.",
            ),
            (
                r#"{"outcome":{"outputs":{"found":" \t"}}}"#,
                "The fork returned blank text in `found`.",
            ),
            (
                r#"{"outcome":{"outputs":{"found":false}}}"#,
                "The fork returned a value other than text in `found`.",
            ),
            (
                r#"{"tools":{"query":[]}}"#,
                "The fork asked for tools without returning an outcome.",
            ),
            // Codex removes null fields from the tools object and can leave it empty.
            (
                r#"{"outcome":{"outputs":{"found":"Rejected text. Empty tools."}},"tools":{}}"#,
                "The fork returned both an outcome and a tool request.",
            ),
            (MIXED_RETURN, "The fork returned both an outcome and a tool request."),
            (r#"{"outcome":null}"#, "The fork returned no outcome."),
            ("{}", "The fork returned no outcome."),
            ("bad JSON", "The program's structured return could not be read."),
        ];
        // A low share, with no expired cache, claims no cause.
        for (answer, expected) in cases {
            let empty = result(&tool, "found", &Ok(Ok(forked(answer, 300))));
            assert!(empty.starts_with(expected), "{empty}");
            assert!(
                empty.contains("The program reported a model call for the question."),
                "{empty}"
            );
            assert!(empty.contains("The fork cost $1.2345."), "{empty}");
            // The return is given after the reason, as what the fork returned and not as the answer.
            let (told, returned) = empty
                .split_once("The fork's return, which is not an answer in `found`:\n")
                .unwrap_or_else(|| panic!("no return is given: {empty}"));
            assert_eq!(returned, answer);
            assert!(
                !told.contains("Rejected text.") && !empty.starts_with("found:"),
                "{empty}"
            );
            assert!(empty.contains("read 30% of the session"), "{empty}");
            assert!(!empty.contains("only") && !empty.contains("did not begin"), "{empty}");
        }
        let failed = result(&tool, "found", &Err("The fork's task failed: gone".to_string()));
        assert_eq!(
            failed,
            "The fork's task failed. Whether the program started and the specific cause are unknown."
        );
    }

    // A result says what was measured of how the fork began, each where it holds and neither as the cause of the other
    // or of the cache's share: that the program compacted the session before the fork's first call, and that the first
    // request held under half of what the round ended with. A low share says how long the cache had expired where it
    // had, and claims no cause where it had not. Fails where a cache that expired is told as a fork that began
    // otherwise (the 4 results of work 710, 792, 845 and 907 that were told so), where a fork that held under half of
    // its round (work 376 run 86, which compacted the session itself) is not told, or where either is told that holds
    // no such thing.
    #[test]
    fn a_result_says_what_was_measured_of_the_forks_start_and_the_cache_share_with_no_cause() {
        let forked = |read: u64, first: u64, compacted_first: bool, expired: Option<u64>| Forked {
            into: "found".to_string(),
            answer: Some(r#"{"outcome": {"outputs": {"found": "Two."}}}"#.to_string()),
            text: String::new(),
            diagnostic: returned(),
            took: work::Took::NOTHING,
            read: Some(read),
            first_context: Some(first),
            compacted_first,
            held: Some(1_000),
            expired,
            round: (decide::RunId(3), 2),
            kept: String::new(),
            account: String::new(),
            instead: None,
            usage: Vec::new(),
            account_addition: None,
            left: 0,
            on: None,
        };
        let tool = tool();
        let said = |forked: Forked| result(&tool, "found", &Ok(Ok(forked)));
        let compacted = "compacted the session before the fork's first call";

        // A first prompt that held what the round held, its cache expired 240 minutes before: the share, and how long.
        let expired = said(forked(0, 1_010, false, Some(240)));
        assert!(
            expired.contains(
                "read only 0% of the session from the cache: the session's cache had expired 240 minutes before."
            ),
            "{expired}"
        );
        assert!(
            !expired.contains(compacted) && !expired.contains("under half:"),
            "{expired}"
        );
        // The same share with no expiry: the share alone.
        let alone = said(forked(0, 1_010, false, None));
        assert!(alone.ends_with("read 0% of the session from the cache."), "{alone}");
        assert!(
            !alone.contains("expired") && !alone.contains(compacted) && !alone.contains("under half"),
            "{alone}"
        );
        // A share that is not low says nothing of an expiry.
        let high = said(forked(900, 1_010, false, Some(5)));
        assert!(high.ends_with("read 90% of the session from the cache."), "{high}");
        // A first prompt under half of what the round ended with, the program not compacting before it.
        let short = said(forked(400, 450, false, None));
        assert!(
            short.contains("held 450 of the 1000 tokens the round ended with, under half"),
            "{short}"
        );
        assert!(!short.contains(compacted), "{short}");
        let not_half = said(forked(700, 700, false, None));
        assert!(!not_half.contains("under half"), "{not_half}");
        // The program compacting before the first call with the first prompt as long as before: only that.
        let summary = said(forked(1_000, 1_010, true, None));
        assert!(summary.contains(compacted), "{summary}");
        assert!(!summary.contains("under half"), "{summary}");
        // Both, the compaction first.
        let both = said(forked(30, 40, true, None));
        let (a, b) = (both.find(compacted), both.find("held 40 of the 1000 tokens"));
        assert!(a.is_some() && b.is_some() && a < b, "{both}");
        // What its first request held is not told: the cache is said not to be known.
        let unknown = said(Forked {
            first_context: None,
            ..forked(900, 0, false, None)
        });
        assert!(unknown.contains("is not known"), "{unknown}");
    }
}
