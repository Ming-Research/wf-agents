//! The historical source and supervised exchange of an isolated design-tree fork.

use std::sync::OnceLock;

use program::{ForkExchange, ForkIsolation};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;
use work::fork_tree::{End, Part, Reading, Reason, Refusal, Reply, Stage, Start, Stop as TrialStop};

use super::*;
use crate::tree::historical::{Historical, Refused};

const REPLIES: usize = 24;
// Above the design files one return asks for together, so that each is given whole.
const REPLY_BYTES: usize = 256 * 1024;
const JOURNAL_BYTES: u64 = 256 * 1024;
const ANSWER_LIMIT: TrialStop = TrialStop {
    stage: Stage::Final,
    reason: Reason::Limit,
};
const EVIDENCE_LOST: TrialStop = TrialStop {
    stage: Stage::Evidence,
    reason: Reason::Evidence,
};

pub(super) struct Source {
    pub ran: work::Ran,
    pub message: String,
    pub expired: Option<u64>,
    tree: Historical,
    repository: PathBuf,
    number: OnceLock<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    path: String,
    from: Option<usize>,
}

struct Journal {
    reading: Reading,
    path: PathBuf,
}

impl Journal {
    fn start(&mut self) -> &mut Start {
        self.reading.starts.last_mut().expect("the journal has one start")
    }

    async fn save(&self) -> Result<(), String> {
        let pending = self.path.with_extension("next");
        let bytes = serde_json::to_vec(&self.reading).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > JOURNAL_BYTES {
            return Err("The reading journal exceeds its bound.".into());
        }
        write_kept(&pending, &bytes).await.map_err(|e| e.why)?;
        tokio::fs::rename(&pending, &self.path).await.map_err(|e| e.to_string())
    }
}

fn unavailable(reason: impl Into<String>) -> ForkFailed {
    ForkFailed::before_start(reason, ForkPreparation::TreeReadUnavailable)
}

fn tree_version(reason: impl Into<String>) -> ForkFailed {
    ForkFailed::before_start(reason, ForkPreparation::TreeVersionUnavailable)
}

impl Inner {
    pub(super) async fn tree_trial_source(
        &self,
        fork: &Fork,
        trial: &service::ForkTreeTrial,
        origin: &driver::history::ForkOrigin,
        last: &work::Ran,
        of: &Of,
    ) -> Result<Source, ForkFailed> {
        if !of.beside.allowed.may.contains(&flow::agents::Ability::Files)
            || fork.item.project.as_deref() != Some(trial.project.as_str())
        {
            return Err(unavailable("The target project does not permit design-tree reads."));
        }
        if origin.lost {
            return Err(unavailable("The program lost the original session."));
        }
        let using = self.using(&last.on.program).map_err(unavailable)?;
        if !using.program.forks_at_earlier_round() {
            return Err(unavailable(
                "The program cannot isolate a fork at the recorded message.",
            ));
        }
        let base = kept::base(&self.data, fork.work, fork.run, fork.round);
        for candidate in trial.tries.iter().rev() {
            if candidate.ran.on.program != last.on.program {
                return Err(unavailable(
                    "The round's attempts were not made by the session's program.",
                ));
            }
            let path = kept::stream_at(&base, candidate.ran.attempt);
            let stream = tokio::fs::read(path)
                .await
                .map_err(|_| unavailable("An original attempt's stream is unavailable."))?;
            if stream.is_empty() {
                return Err(unavailable(
                    "An empty stream cannot establish whether an attempt wrote a message.",
                ));
            }
            let Some(message) = using.program.last_isolated_message(&stream).map_err(unavailable)? else {
                continue;
            };
            let version = candidate
                .tree
                .as_deref()
                .ok_or_else(|| tree_version("The message's attempt has no design tree version."))?;
            let repository = of.project().repo.clone();
            let tree = Historical::open(&repository, version, &trial.entry_directories)
                .await
                .map_err(tree_version)?;
            if let Some(previous) = &trial.previous
                && (previous.attempt != candidate.ran.attempt
                    || previous.message != message
                    || previous.commit != tree.commit
                    || previous.tree != tree.tree
                    || previous.program != candidate.ran.on.program
                    || previous.model != candidate.ran.on.model
                    || previous.effort != candidate.ran.on.effort)
            {
                return Err(tree_version(
                    "The previous trial's original source no longer matches the recorded round.",
                ));
            }
            return Ok(Source {
                ran: candidate.ran.clone(),
                message,
                expired: None,
                tree,
                repository,
                number: OnceLock::new(),
            });
        }
        Err(unavailable("The round's streams name no original message."))
    }

    pub(super) async fn run_tree_trial(
        &self,
        fork: &Fork,
        made: &SessionLine,
        source: &Source,
        (credential, under): (&Credential, Option<&str>),
        prices: &mut Option<driver::prices::ForkPrices>,
    ) -> Result<Forking, Unforked> {
        let withdrawn = || ForkFailed::before_start("The isolated trial was given up.", ForkPreparation::GivenUp);
        if *fork.cut.borrow() {
            return Err(withdrawn().into());
        }
        let trial = fork.tree_trial.as_ref().expect("the isolated request is attached");
        let using = self.using(&made.on.program)?;
        let of = crate::projects::of(&self.projects.get(), &fork.item)?;
        let tool = of
            .beside
            .tools
            .get("fork")
            .ok_or_else(|| unavailable("The trial's tool definition is unavailable."))?;
        let instructions = tool
            .texts
            .get("tree_read_words")
            .ok_or_else(|| unavailable("The trial's read instructions are unavailable."))?;
        let directory = tool
            .texts
            .get("tree_directory")
            .ok_or_else(|| unavailable("The trial's directory instructions are unavailable."))?;
        let form = isolated_form(&made.form, &tool.texts["tree_read_form"]).map_err(unavailable)?;
        let form_text = form.to_string();
        let opening = &of.beside.cost.fork.first;
        // What the installed program sends is seen before it is run for the fork: without it no start is made.
        let version = self
            .rehearse(
                &using,
                rehearsal::Planned {
                    made,
                    source,
                    form: &form_text,
                    opening,
                    credential,
                    of: &of,
                    cut: &fork.cut,
                },
            )
            .await
            .map_err(|refused| {
                if *fork.cut.borrow() {
                    return withdrawn();
                }
                ForkFailed::before_start(refused.why, ForkPreparation::RehearsalRefused(refused.refusal))
            })?;
        let base = kept::base(&self.data, fork.work, fork.run, fork.round);
        let n = *source.number.get_or_init(|| {
            (1..)
                .find(|n| !base.with_extension(format!("fork.{n}.message.md")).exists())
                .expect("a free fork number")
        });
        let first = prices.is_none();
        let start_number = if first { 1 } else { 2 };
        let at = |file| trial_file(&base, n, start_number, file);
        let stream_path = at("stream.jsonl");
        let answer_path = at("answer.json");
        let profile = tempfile::Builder::new()
            .prefix("fork-tree-")
            .tempdir_in(&self.temp)
            .map_err(|_| unavailable("A private working directory could not be created."))?;
        let start = self
            .isolated_start(&using, made, source, &form_text, opening, profile.path())
            .ok_or_else(|| unavailable("The program does not support isolated design-tree reading."))?;
        let question = format!(
            "{}\n\n{}\n{}\n\n{}",
            fork.question,
            instructions,
            flow::agents::fill(directory, &[("path", source.tree.root.as_str())]),
            flow::agents::fill(&of.beside.cost.fork.into, &[("block", fork.into.as_str())]),
        );
        let mut journal = Journal {
            reading: Reading {
                caller: trial.caller.0,
                call: trial.call,
                target: fork.work.0,
                project: trial.project.clone(),
                run: fork.run,
                round: fork.round,
                attempt: source.ran.attempt,
                message: source.message.clone(),
                program: made.on.program.clone(),
                model: made.on.model.clone(),
                effort: made.on.effort.clone(),
                commit: source.tree.commit.clone(),
                tree: source.tree.tree.clone(),
                fork: n,
                into: fork.into.clone(),
                form_digest: digest(&form_text),
                starts: vec![Start {
                    number: start_number,
                    version: Some(version),
                    opening: digest(opening),
                    question: digest(&question),
                    replies: Vec::new(),
                    ended: End::Interrupted,
                    answer_digest: None,
                    stop: None,
                    cache: work::fork_tree::Cache {
                        held: fork.origin.as_ref().and_then(|origin| origin.held),
                        expired: source.expired,
                        ..Default::default()
                    },
                }],
            },
            path: at("json"),
        };
        if first {
            write_kept(&trial_form(&base, n), form_text.as_bytes())
                .await
                .map_err(KeptFailed::before_start(ForkFile::StartFiles))?;
            write_kept(
                &base.with_extension(format!("fork.{n}.message.md")),
                question.as_bytes(),
            )
            .await
            .map_err(KeptFailed::before_start(ForkFile::Question))?;
        }
        journal.save().await.map_err(unavailable)?;
        let on = ran_as(&made.on, under);
        keep_ran_as(&base, n, &on).await;
        write_kept(&stream_path, b"")
            .await
            .map_err(KeptFailed::before_start(ForkFile::Stream))?;
        let prices = match prices {
            Some(prices) => prices,
            None => prices.insert(fork.teller.begins_reading(&journal.reading).await?),
        };
        write_files_kept(&start.files)
            .await
            .map_err(KeptFailed::before_start(ForkFile::StartFiles))?;
        if *fork.cut.borrow() {
            return Err(withdrawn().into());
        }
        let mut command = self.started(
            Purpose::Round(&using.command),
            &using,
            &start,
            profile.path(),
            &of,
            credential,
            profile.path(),
            &[],
        );
        command.envs(using.program.isolated_environment());
        let mut stream = cli::Stream::of(&using.program);
        let mut kept_lines = Lines::of(&stream_path).map_err(KeptFailed::before_start(ForkFile::Stream))?;
        let (frames, input) = mpsc::channel(1);
        // The lines sent are at most those kept, which are bounded: the program is not stopped for printing many at once.
        let (output, mut lines) = mpsc::unbounded_channel();
        let (stop, enough) = oneshot::channel();
        let mut stop = Some(stop);
        let mut cut = Stop::told_by(fork.cut.clone());
        let mut capped = false;
        let mut stream_lost = false;
        let (stop_exchange, exchange_stopped) = oneshot::channel();
        let mut usage = Vec::new();
        let exchange = async {
            let result = converse(
                using.program.as_ref(),
                source,
                (&form, tool, opening, start.stdin, &question),
                (&frames, &mut lines),
                &mut journal,
            )
            .await;
            drop(frames);
            if result.is_err() {
                // default: A child that already ended has no supervisor waiting for the signal.
                let _ = stop_exchange.send(());
            }
            result
        };
        let run = async {
            let mut line = |bytes: &[u8]| {
                stream.line_with_usage(bytes, |said| self.observe_usage(&mut usage, said));
                if (kept_lines.bytes.len().saturating_add(bytes.len()) as u64) < kept::BOUNDS.result {
                    if kept_lines.push_kept(bytes).is_err() {
                        stream_lost = true;
                    }
                } else {
                    capped = true;
                }
                if (capped || stream_lost || output.send(bytes.to_vec()).is_err())
                    && let Some(stop) = stop.take()
                {
                    // default: A supervisor that has ended needs no stop signal.
                    let _ = stop.send(());
                }
            };
            let (stop, receiver) = oneshot::channel();
            let relay = async {
                async fn signalled(receiver: oneshot::Receiver<()>) {
                    if receiver.await.is_err() {
                        std::future::pending::<()>().await;
                    }
                }
                tokio::select! { () = signalled(enough) => {}, () = signalled(exchange_stopped) => {} }
                // default: A supervisor that has ended needs no stop signal.
                let _ = stop.send(());
            };
            let ran = {
                let child = process::exchanging(command, input, &mut cut, receiver, &mut line);
                tokio::pin!(relay, child);
                tokio::select! { ran = &mut child => ran, () = &mut relay => child.await }
            };
            drop(line);
            drop(output);
            ran
        };
        let (ran, result) = tokio::join!(run, exchange);
        stream.learned = self.fork_prices(using.program.as_ref(), prices, &stream);
        // default: A stream that cannot establish the cost is counted as unknown.
        let took = stream.fork_took().unwrap_or_else(Took::not_known);
        let question_calls = stream.message_calls(2);
        let reported = stream.stopped().map(|(kind, _)| *kind).or_else(|| {
            stream
                .read(&of.beside.cost.program)
                .err()
                .and_then(|no| failure::classified(&no.report, &no.said, no.spent.as_ref(), using.program.as_ref()).0)
        });
        let first = FirstCall {
            read: stream.own.first.map(|(read, _)| read),
            whole: stream.own.first.map(|(_, whole)| whole),
            compacted: stream.own.compacted_first,
        };
        keep_cache(journal.start(), &stream);
        let verified = replay(
            using.program.as_ref(),
            &kept_lines.bytes,
            journal.start(),
            &fork.into,
            &form,
        );
        let finished = match (ran, result, verified) {
            _ if stream_lost => Err(EVIDENCE_LOST),
            _ if capped => Err(TrialStop {
                stage: Stage::Evidence,
                reason: Reason::Limit,
            }),
            (Ok(Ran::Ended { status, left, .. }), Ok(answer), Ok(Some(verified)))
                if status.success() && verified == answer =>
            {
                if kept_lines.file.sync_data().is_err() || write_kept(&answer_path, answer.as_bytes()).await.is_err() {
                    Err(EVIDENCE_LOST)
                } else {
                    journal.start().answer_digest = Some(digest(&answer));
                    journal.start().ended = End::Answered;
                    journal.save().await.map(|()| (answer, left)).map_err(|_| EVIDENCE_LOST)
                }
            }
            (Ok(Ran::Stopped), _, _) if *fork.cut.borrow() => Err(TrialStop {
                stage: Stage::Final,
                reason: Reason::Stopped,
            }),
            (_, Err(stop), _) => Err(stop),
            (_, _, Err(stop)) => Err(stop),
            _ => Err(TrialStop {
                stage: Stage::Final,
                reason: Reason::ProgramEnded,
            }),
        };
        let end = match &finished {
            Ok(_) => ForkEnd::Returned,
            Err(stop) => {
                let start = journal.start();
                start.answer_digest = None;
                start.ended = match stop.reason {
                    Reason::Evidence => End::Indeterminate,
                    Reason::Stopped | Reason::ProgramEnded | Reason::Input => End::Interrupted,
                    _ => End::Refused,
                };
                start.stop = Some(*stop);
                if let Err(why) = journal.save().await {
                    engine_log::say!(
                        "{}: the isolated fork's stopped exchange could not be saved: {why}",
                        fork.work
                    );
                }
                ForkEnd::Isolated(*stop)
            }
        };
        let mut diagnostic = ForkDiagnostic::started(ForkProgress {
            end,
            question_calls,
            problem: reported.map(fork_problem),
        });
        diagnostic.reading = Some(journal.reading);
        match finished {
            Ok((answer, left)) => Ok(Forking {
                answer: Some(answer),
                text: String::new(),
                diagnostic,
                took,
                first,
                kept: answer_path,
                usage,
                left,
            }),
            Err(_) => Err(Unforked {
                limited: reported == Some(Failure::UsageLimit),
                failed: ForkFailed {
                    why: "The isolated fork ended before it supplied a verified answer.".into(),
                    diagnostic: Box::new(diagnostic),
                    took: Some(took),
                    left: 0,
                    on: Some(Box::new(on)),
                }
                .into(),
            }),
        }
    }

    /// The start of an isolated fork run in `dir`, which the fork and its rehearsal are made of alike.
    pub(super) fn isolated_start(
        &self,
        using: &Using,
        made: &SessionLine,
        source: &Source,
        form: &str,
        opening: &str,
        dir: &Path,
    ) -> Option<program::Start> {
        let through = |name| dir.join(name);
        let (compacted, waiting, given, calls) = (
            through("compacted"),
            through("waiting"),
            through("given"),
            through("calls"),
        );
        let hook_words = Words { waiting, given };
        let hooks = cli::hooks(&compacted, &hook_words, &calls, "");
        let permissions = Permissions::of(true, &[], dir, dir, &[]);
        let round = RoundStart {
            model: &made.on.model,
            effort: made.on.effort.as_deref(),
            system: &made.system,
            form,
            permissions: &permissions,
            guard: &made.guard,
            hooks: &hooks,
            dir,
            compact_at: using.program.deferred_compaction(),
            session: made.id.as_deref(),
            begin: Begin::Resume,
            message: "",
        };
        using.program.isolated_fork(&round, &source.message, opening)
    }

    pub(super) async fn recover_tree_trial(&self, left: &ForkLeft) -> Option<service::ForkRecovery> {
        let mut recovered = left.reading.as_deref()?.clone();
        let base = kept::base(&self.data, left.work, left.run, left.round);
        let [first] = recovered.starts.as_slice() else {
            recovered.starts = vec![Start {
                number: 1,
                version: None,
                opening: String::new(),
                question: String::new(),
                replies: Vec::new(),
                ended: End::Indeterminate,
                answer_digest: None,
                stop: None,
                cache: Default::default(),
            }];
            return Some(service::ForkRecovery {
                took: Took::not_known(),
                reading: Some(recovered),
                on: kept_ran_as(&base, left.n).await,
            });
        };
        let first = first.clone();
        let form = kept_form(&base, &recovered).await;
        recovered.starts.clear();
        let mut took = None;
        for number in 1..=2 {
            let path = trial_file(&base, left.n, number, "json");
            let stream_path = trial_file(&base, left.n, number, "stream.jsonl");
            let text = kept_bytes(&path, JOURNAL_BYTES).await;
            if number > 1
                && text.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                && !stream_path.exists()
            {
                break;
            }
            let verified = match text {
                Ok(text) => match serde_json::from_slice::<Reading>(&text) {
                    Ok(part) if same_trial(&recovered, &part) => match part.starts.as_slice() {
                        [start]
                            if start.number == number
                                && start.opening == first.opening
                                && start.question == first.question =>
                        {
                            Some(start.clone())
                        }
                        _ => None,
                    },
                    // default: An unverifiable journal can establish no state for this start.
                    _ => None,
                },
                // default: The beginning still identifies the call if its journal is missing.
                Err(_) => None,
            };
            let may_replay = verified.as_ref().is_some_and(can_replay_answer);
            // default: A missing journal can identify the start but cannot prove any reply or answer.
            let mut start = verified.unwrap_or_else(|| Start {
                number,
                replies: Vec::new(),
                ended: End::Indeterminate,
                answer_digest: None,
                ..first.clone()
            });
            let spent = match (
                self.using(&recovered.program),
                kept_bytes(&stream_path, kept::BOUNDS.result).await,
            ) {
                (Ok(using), Ok(printed)) => {
                    let mut stream = cli::Stream::of(&using.program);
                    for line in printed.split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) {
                        stream.line(line);
                    }
                    stream.learned = self.fork_prices(using.program.as_ref(), &left.prices, &stream);
                    keep_cache(&mut start, &stream);
                    if may_replay {
                        let answer = form.as_ref().map_err(|_| EVIDENCE_LOST).and_then(|form| {
                            replay(using.program.as_ref(), &printed, &mut start, &recovered.into, form)
                        });
                        recover_answer(&mut start, answer);
                    }
                    // default: An unreadable cost is kept as unknown.
                    stream.fork_took().unwrap_or_else(Took::not_known)
                }
                // default: Without the program and stream, neither the cost nor delivery can be verified.
                _ => {
                    if may_replay {
                        start.ended = End::Indeterminate;
                    }
                    Took::not_known()
                }
            };
            if start.ended == End::Indeterminate {
                start.stop.get_or_insert(EVIDENCE_LOST);
            }
            add_spend(&mut took, spent);
            recovered.starts.push(start);
        }
        Some(service::ForkRecovery {
            // default: No verifiable start means its cost is unknown.
            took: took.unwrap_or_else(Took::not_known),
            reading: Some(recovered),
            on: kept_ran_as(&base, left.n).await,
        })
    }

    pub(super) async fn saved_trial_answer(&self, reading: &Reading) -> Result<String, ForkFailed> {
        let fail = || unavailable("The isolated fork's saved answer could not be verified.");
        let mut answered = reading.starts.iter().filter(|start| start.ended == End::Answered);
        let mut start = answered.next().cloned().ok_or_else(fail)?;
        if answered.next().is_some() || !matches!(start.number, 1 | 2) {
            return Err(fail());
        }
        let wanted = start.answer_digest.clone().ok_or_else(fail)?;
        let base = kept::base(&self.data, WorkNumber(reading.target), reading.run, reading.round);
        let number = start.number;
        let at = |file| trial_file(&base, reading.fork, number, file);
        let (journal_path, stream_path, answer_path) = (at("json"), at("stream.jsonl"), at("answer.json"));
        let (journal, stream, stored) = tokio::join!(
            kept_bytes(&journal_path, JOURNAL_BYTES),
            kept_bytes(&stream_path, kept::BOUNDS.result),
            kept_bytes(&answer_path, kept::BOUNDS.message),
        );
        let recorded: Reading = serde_json::from_slice(&journal.map_err(|_| fail())?).map_err(|_| fail())?;
        let [recorded_start] = recorded.starts.as_slice() else {
            return Err(fail());
        };
        if !same_trial(&recorded, reading)
            || recorded_start.number != start.number
            || recorded_start.opening != start.opening
            || recorded_start.question != start.question
            || !can_replay_answer(recorded_start)
            || !can_replay_answer(&start)
        {
            return Err(fail());
        }
        let using = self.using(&reading.program).map_err(unavailable)?;
        let form = kept_form(&base, reading).await?;
        let verified = replay(
            using.program.as_ref(),
            &stream.map_err(|_| fail())?,
            &mut start,
            &reading.into,
            &form,
        )
        .map_err(|_| fail())?
        .ok_or_else(fail)?;
        if digest(&verified) != wanted {
            return Err(fail());
        }
        match stored {
            Ok(stored) if stored == verified.as_bytes() => Ok(verified),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(verified),
            _ => Err(fail()),
        }
    }
}

fn add_spend(took: &mut Option<Took>, start: Took) {
    // default: The first start supplies the whole spend so far.
    *took = Some(took.map_or(start, |prior| plus(prior, start)));
}

fn keep_cache(start: &mut Start, stream: &cli::Stream) {
    start.cache.read = stream.own.first.map(|(read, _)| read);
    start.cache.first_context = stream.own.first.map(|(_, whole)| whole);
    start.cache.compacted = stream.own.compacted_first;
}

async fn kept_bytes(path: &Path, bound: u64) -> std::io::Result<Vec<u8>> {
    use tokio::io::AsyncReadExt;
    let mut bytes = Vec::new();
    tokio::fs::File::open(path)
        .await?
        .take(bound + 1)
        .read_to_end(&mut bytes)
        .await?;
    if bytes.len() as u64 > bound {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "the record exceeds its bound",
        ));
    }
    Ok(bytes)
}

fn same_trial(left: &Reading, right: &Reading) -> bool {
    left.caller == right.caller
        && left.call == right.call
        && left.target == right.target
        && left.project == right.project
        && left.run == right.run
        && left.round == right.round
        && left.attempt == right.attempt
        && left.message == right.message
        && left.program == right.program
        && left.model == right.model
        && left.effort == right.effort
        && left.commit == right.commit
        && left.tree == right.tree
        && left.fork == right.fork
        && left.into == right.into
        && left.form_digest == right.form_digest
}

/// A start with a recorded stop has already been judged. An interrupted start with no stop can have lost its end.
fn can_replay_answer(start: &Start) -> bool {
    start.stop.is_none() && matches!(start.ended, End::Interrupted | End::Answered)
}

fn recover_answer(start: &mut Start, answer: Result<Option<String>, TrialStop>) {
    match answer {
        Ok(Some(answer))
            if start
                .answer_digest
                .as_ref()
                .is_none_or(|saved| *saved == digest(&answer)) =>
        {
            start.answer_digest = Some(digest(&answer));
            start.ended = End::Answered;
        }
        Ok(None) if start.ended != End::Answered => {}
        Err(stop) if stop == ANSWER_LIMIT => {
            start.ended = End::Refused;
            start.answer_digest = None;
            start.stop = Some(stop);
        }
        // default: Inconsistent evidence cannot establish a finished answer.
        _ => start.ended = End::Indeterminate,
    }
}

/// Replays the kept CLI receipts as a common check on both a live answer and an answer found at restart.
fn replay(
    program: &dyn Program,
    printed: &[u8],
    start: &mut Start,
    into: &str,
    form: &Value,
) -> Result<Option<String>, TrialStop> {
    let mut ready = false;
    let version = start.version.clone();
    let (mut turn, mut receipt, mut called) = (0usize, false, false);
    let mut final_answer = None;
    let expected_turns = 2 + start.replies.len();
    for line in printed.split_inclusive(|byte| *byte == b'\n') {
        if !line.ends_with(b"\n") {
            break;
        }
        let Some(event) = program.fork_exchange(line) else {
            continue;
        };
        if final_answer.is_some() {
            return Err(EVIDENCE_LOST);
        }
        match event {
            ForkExchange::Ready(said) if version.as_ref().is_none_or(|wanted| *wanted == said) => ready = true,
            ForkExchange::Receipt(text) if turn < expected_turns && !receipt => {
                let expected = match turn {
                    0 => &start.opening,
                    1 => &start.question,
                    n => &start.replies[n - 2].digest,
                };
                if digest(&text) != *expected {
                    return Err(EVIDENCE_LOST);
                }
                receipt = true;
                if turn >= 2 {
                    start.replies[turn - 2].acknowledged = true;
                }
            }
            ForkExchange::ModelCall if receipt => {
                called = true;
                if turn >= 2 {
                    start.replies[turn - 2].model_called = true;
                }
            }
            ForkExchange::ModelCall => {}
            ForkExchange::Return(answer) if ready && receipt && called => {
                if turn == expected_turns - 1 {
                    if let Some(answer) = answer
                        && checked_answer(&answer, into, form)?
                    {
                        final_answer = Some(answer);
                    }
                } else if turn > 0
                    && answer.as_deref().is_none_or(|text| {
                        digest(text) != start.replies[turn - 1].request || read_request(text, form).is_err()
                    })
                {
                    return Err(EVIDENCE_LOST);
                }
                receipt = false;
                called = false;
                turn += 1;
            }
            _ => return Err(EVIDENCE_LOST),
        }
    }
    Ok(final_answer)
}

pub(super) fn trial_file(base: &Path, fork: usize, start: usize, file: &str) -> PathBuf {
    base.with_extension(format!("fork.{fork}.tree.{start}.{file}"))
}

fn trial_form(base: &Path, fork: usize) -> PathBuf {
    base.with_extension(format!("fork.{fork}.tree.form.json"))
}

async fn kept_form(base: &Path, reading: &Reading) -> Result<Value, ForkFailed> {
    let fail = || unavailable("The saved return form could not be verified.");
    let bytes = kept_bytes(&trial_form(base, reading.fork), kept::BOUNDS.message)
        .await
        .map_err(|_| fail())?;
    let text = std::str::from_utf8(&bytes).map_err(|_| fail())?;
    if digest(text) != reading.form_digest {
        return Err(fail());
    }
    serde_json::from_str(text).map_err(|_| fail())
}

fn isolated_form(original: &str, reads: &str) -> Result<Value, &'static str> {
    let mut form: Value = serde_json::from_str(original).map_err(|_| "The session's return form is unreadable.")?;
    let properties = form
        .get_mut("properties")
        .and_then(Value::as_object_mut)
        .ok_or("The session's return form has no properties.")?;
    if !properties.contains_key("outcome") {
        return Err("The session's return form has no outcome.");
    }
    let reads = serde_json::from_str(reads).map_err(|_| "The isolated read form is unreadable.")?;
    properties.insert("tools".into(), reads);
    Ok(form)
}

pub(super) async fn frame(sender: &mpsc::Sender<process::Frame>, bytes: Vec<u8>) -> Result<(), String> {
    let (written, acknowledgement) = oneshot::channel();
    sender
        .send(process::Frame { bytes, written })
        .await
        .map_err(|_| "The program stopped reading.")?;
    acknowledgement
        .await
        .map_err(|_| "The input write was interrupted.")?
        .map_err(|e| e.to_string())
}

async fn converse(
    program: &dyn Program,
    source: &Source,
    (form, tool, opening, start, question): (&Value, &flow::agents::Tool, &str, Vec<u8>, &str),
    (frames, lines): (&mpsc::Sender<process::Frame>, &mut mpsc::UnboundedReceiver<Vec<u8>>),
    journal: &mut Journal,
) -> Result<String, TrialStop> {
    let mut wanted = opening.to_owned();
    let mut progress = BTreeSet::new();
    let mut ready = false;
    let evidence = TrialStop {
        stage: Stage::Evidence,
        reason: Reason::Evidence,
    };
    let send = |stage, bytes| async move {
        frame(frames, bytes).await.map_err(|_| TrialStop {
            stage,
            reason: Reason::Input,
        })
    };
    let encode = |text: &str, stage| {
        program.fork_message(text).ok_or(TrialStop {
            stage,
            reason: Reason::Protocol,
        })
    };
    send(Stage::Opening, start).await?;
    for turn in 0..=REPLIES + 1 {
        let stage = match turn {
            0 => Stage::Opening,
            1 => Stage::Question,
            _ => Stage::Reply,
        };
        let stop = |reason| TrialStop { stage, reason };
        let mut receipt = false;
        let mut called = false;
        let end = async {
            while let Some(line) = lines.recv().await {
                match program.fork_exchange(&line) {
                    // The program reports how it starts with every message; each report is checked as it is read.
                    Some(ForkExchange::Ready(said)) => {
                        if journal.start().version.as_ref().is_some_and(|wanted| *wanted != said) {
                            return Err(stop(Reason::Version));
                        }
                        ready = true;
                    }
                    Some(ForkExchange::Unsafe(why)) => {
                        return Err(stop(match why {
                            ForkIsolation::Version => Reason::Version,
                            ForkIsolation::Tools => Reason::Tools,
                            ForkIsolation::ToolCalled => Reason::ToolCalled,
                            ForkIsolation::Connectors => Reason::Connectors,
                            ForkIsolation::Protocol => Reason::Protocol,
                        }));
                    }
                    Some(ForkExchange::Receipt(text)) if !receipt => {
                        if text != wanted {
                            return Err(stop(Reason::Receipt));
                        }
                        receipt = true;
                        if let Some(reply) = journal.start().replies.last_mut() {
                            reply.acknowledged = true;
                            journal.save().await.map_err(|_| evidence)?;
                        }
                    }
                    Some(ForkExchange::ModelCall) if receipt && !called => {
                        called = true;
                        if let Some(reply) = journal.start().replies.last_mut() {
                            reply.model_called = true;
                            journal.save().await.map_err(|_| evidence)?;
                        }
                    }
                    Some(ForkExchange::ModelCall) | None => {}
                    Some(ForkExchange::Return(answer)) if ready && receipt && called => return Ok(answer),
                    _ => return Err(stop(Reason::Protocol)),
                }
            }
            Err(stop(Reason::ProgramEnded))
        }
        .await?;
        if turn == 0 {
            wanted = question.to_owned();
            send(Stage::Question, encode(&wanted, Stage::Question)?).await?;
            continue;
        }
        let answer = end.ok_or(stop(Reason::ProgramEnded))?;
        if checked_answer(&answer, &journal.reading.into, form)? {
            return Ok(answer);
        }
        if turn > REPLIES {
            return Err(TrialStop {
                stage: Stage::Read,
                reason: Reason::Limit,
            });
        }
        let requests = read_request(&answer, form).map_err(|reason| {
            let stage = if reason == Reason::InvalidAnswer {
                Stage::Final
            } else {
                Stage::Read
            };
            TrialStop { stage, reason }
        })?;
        let (reply, parts) = reply(source, tool, &requests).await;
        if reply.len() > REPLY_BYTES {
            return Err(TrialStop {
                stage: Stage::Reply,
                reason: Reason::Limit,
            });
        }
        let advanced = parts.iter().fold(false, |advanced, part| {
            advanced | (part.refusal.is_none() && progress.insert((part.path.clone(), part.last)))
        });
        let repeated = journal
            .start()
            .replies
            .iter()
            .rev()
            .take(2)
            .filter(|last| last.parts == parts)
            .count();
        if !advanced && repeated == 2 {
            return Err(TrialStop {
                stage: Stage::Read,
                reason: Reason::Repeated,
            });
        }
        wanted = reply;
        journal.start().replies.push(Reply {
            parts,
            request: digest(&answer),
            digest: digest(&wanted),
            written: false,
            acknowledged: false,
            model_called: false,
        });
        if journal.save().await.is_err() {
            journal.start().replies.pop();
            return Err(evidence);
        }
        send(Stage::Reply, encode(&wanted, Stage::Reply)?).await?;
        journal.start().replies.last_mut().expect("the pending reply").written = true;
        journal.save().await.map_err(|_| evidence)?;
    }
    Err(TrialStop {
        stage: Stage::Read,
        reason: Reason::Limit,
    })
}

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn checked_answer(answer: &str, into: &str, form: &Value) -> Result<bool, TrialStop> {
    if answer.len() as u64 > kept::BOUNDS.message {
        return Err(ANSWER_LIMIT);
    }
    Ok(serde_json::from_str::<Value>(answer).is_ok_and(|value| {
        value.get("tools").is_none()
            && flow::form::accepts(form, &value)
            && value
                .get("outcome")
                .and_then(|outcome| outcome.get("outputs"))
                .and_then(|outputs| outputs.get(into))
                .and_then(Value::as_str)
                .is_some_and(|text| !text.trim().is_empty())
    }))
}

fn read_request(answer: &str, form: &Value) -> Result<Vec<Request>, Reason> {
    let value: Value = serde_json::from_str(answer).map_err(|_| Reason::InvalidRequest)?;
    if value.get("outcome").is_some() {
        return Err(Reason::InvalidAnswer);
    }
    let bound = form["properties"]["tools"]["properties"]["read"]["maxItems"].as_u64();
    if let Some((requests, bound)) = value["tools"]["read"].as_array().zip(bound)
        && requests.len() as u64 > bound
    {
        return Err(Reason::Limit);
    }
    if !flow::form::accepts(form, &value) {
        return Err(Reason::InvalidRequest);
    }
    let requested: Vec<Request> =
        serde_json::from_value(value["tools"]["read"].clone()).map_err(|_| Reason::InvalidRequest)?;
    if requested.iter().any(|r| r.path.len() > 512) {
        return Err(Reason::Limit);
    }
    if requested.is_empty() || requested.iter().any(|r| r.from == Some(0)) {
        return Err(Reason::InvalidRequest);
    }
    Ok(requested)
}

async fn reply(source: &Source, tool: &flow::agents::Tool, requests: &[Request]) -> (String, Vec<Part>) {
    let names: Vec<_> = requests.iter().map(|request| request.path.as_str()).collect();
    let texts = source.tree.read(&source.repository, &names).await;
    render_batch(tool, requests, texts)
}

fn render_batch(
    tool: &flow::agents::Tool,
    requests: &[Request],
    texts: Vec<Result<String, Refused>>,
) -> (String, Vec<Part>) {
    let mut parts = Vec::new();
    let mut reply = String::new();
    // The room the notices of the requests from each one on may take, which a file before them does not fill.
    let mut rooms = vec![0; requests.len() + 1];
    for (at, request) in requests.iter().enumerate().rev() {
        rooms[at] = rooms[at + 1] + notice_room(tool, request);
    }
    // Whether a file's lines have been given in this reply.
    let mut given = false;
    for (at, (request, text)) in requests.iter().zip(texts).enumerate() {
        // default: An omitted starting line requests the first line.
        let from = request.from.unwrap_or(1);
        let mut part = Part {
            path: None,
            from,
            last: None,
            next: None,
            refusal: None,
        };
        match text {
            Ok(text) => {
                part.path = Some(request.path.clone());
                let mut lines = text.split_inclusive('\n').skip(from - 1).peekable();
                if lines.peek().is_none() && (from != 1 || !text.is_empty()) {
                    part.refusal = Some(Refusal::Range);
                } else {
                    // Reserve room for the largest line numbers before choosing the complete lines to deliver.
                    let last = Some(usize::MAX);
                    let wrapper = file_reply(tool, &request.path, from, last, last, "")
                        .len()
                        .max(file_reply(tool, &request.path, from, last, None, "").len())
                        .max(file_reply(tool, &request.path, from, None, None, "").len());
                    let room = REPLY_BYTES.saturating_sub(reply.len() + rooms[at + 1]);
                    let limit = room.saturating_sub(wrapper);
                    let lines: Vec<&str> = lines.collect();
                    let whole: usize = lines.iter().map(|line| line.len()).sum();
                    // A file that a reply of its own holds is never cut: it is asked for again.
                    if whole > limit && (given || wrapper + whole <= REPLY_BYTES) {
                        part.next = Some(from);
                        part.refusal = Some(Refusal::Batch);
                    } else {
                        let mut body = String::new();
                        for (number, line) in (from..).zip(lines) {
                            if body.len() + line.len() > limit {
                                if body.is_empty() && line.len() > REPLY_BYTES.saturating_sub(wrapper) {
                                    part.refusal = Some(Refusal::Size);
                                } else {
                                    part.next = Some(number);
                                    if body.is_empty() {
                                        part.refusal = Some(Refusal::Batch);
                                    }
                                }
                                break;
                            }
                            body.push_str(line);
                            part.last = Some(number);
                        }
                        if part.refusal.is_none() {
                            given = true;
                            reply.push_str(&file_reply(tool, &request.path, from, part.last, part.next, &body));
                        }
                    }
                }
            }
            Err(refused) => {
                part.refusal = Some(match refused {
                    Refused::Path => Refusal::Path,
                    Refused::Size => Refusal::Size,
                    Refused::Object => Refusal::Object,
                    Refused::Encoding => Refusal::Encoding,
                })
            }
        }
        if let Some(refused) = part.refusal {
            reply.push_str(&notice(tool, refused, &request.path, from));
        }
        parts.push(part);
    }
    (reply, parts)
}

/// What a reply says in place of a file it does not give.
fn notice(tool: &flow::agents::Tool, refused: Refusal, path: &str, from: usize) -> String {
    let mut reason = match refused {
        Refusal::Path => tool.texts["tree_path_refused"].clone(),
        Refusal::Size => tool.texts["tree_size_refused"].clone(),
        Refusal::Object => tool.texts["tree_object_refused"].clone(),
        Refusal::Encoding => tool.texts["tree_encoding_refused"].clone(),
        Refusal::Range => tool.texts["tree_range_refused"].clone(),
        Refusal::Batch => flow::agents::fill(
            &tool.texts["tree_batch_refused"],
            &[("path", path), ("line", &from.to_string())],
        ),
    };
    reason.push('\n');
    reason
}

/// The bytes the longest notice of the request may take.
fn notice_room(tool: &flow::agents::Tool, request: &Request) -> usize {
    [
        Refusal::Path,
        Refusal::Size,
        Refusal::Object,
        Refusal::Encoding,
        Refusal::Range,
        Refusal::Batch,
    ]
    .into_iter()
    // default: An omitted starting line requests the first line.
    .map(|refused| notice(tool, refused, &request.path, request.from.unwrap_or(1)).len())
    .max()
    // default: The list of notices is not empty.
    .unwrap_or_default()
}

fn file_reply(
    tool: &flow::agents::Tool,
    path: &str,
    from: usize,
    last: Option<usize>,
    next: Option<usize>,
    body: &str,
) -> String {
    let range = match last {
        Some(last) => flow::agents::fill(
            &tool.texts["tree_range"],
            &[("from", &from.to_string()), ("last", &last.to_string())],
        ),
        None => tool.texts["tree_empty"].clone(),
    };
    let tail = match next {
        Some(next) => flow::agents::fill(&tool.texts["tree_cut"], &[("line", &next.to_string())]),
        None => tool.texts["tree_complete"].clone(),
    };
    flow::agents::fill(
        &tool.texts["tree_file"],
        &[("path", path), ("range", &range), ("body", body), ("tail", &tail)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn form() -> Value {
        let agents = repo_flows::beside();
        let original = r#"{"type":"object","minProperties":1,"maxProperties":1,"additionalProperties":false,"properties":{"outcome":{"type":"object","additionalProperties":false,"properties":{"outputs":{"type":"object","additionalProperties":false,"properties":{"found":{"type":"string"}}}}}}}"#;
        isolated_form(original, &agents.tools["fork"].texts["tree_read_form"]).unwrap()
    }

    #[test]
    fn a_read_turn_accepts_only_bounded_positive_ranges_and_a_separate_answer() {
        let form = form();
        assert!(
            read_request(
                r#"{"tools":{"read":[{"path":"design/"},{"path":"design/a.md","from":2}]}}"#,
                &form
            )
            .is_ok()
        );
        for refused in [
            r#"{"tools":{"read":[{"path":"design/a.md","from":0}]}}"#,
            r#"{"tools":{"read":[{"path":"design/a.md","from":-1}]}}"#,
            r#"{"tools":{"read":[{"path":"design/a.md","until":5}]}}"#,
            r#"{"tools":{"read":[],"query":[]}}"#,
            r#"{"tools":{"read":[{"path":"design/"}]},"outcome":{"outputs":{"found":"An answer"}}}"#,
        ] {
            assert!(read_request(refused, &form).is_err(), "{refused}");
            assert_eq!(checked_answer(refused, "found", &form), Ok(false), "{refused}");
        }
        let many = json!({"tools":{"read":vec![json!({"path":"design/"}); 9]}});
        assert_eq!(read_request(&many.to_string(), &form).unwrap_err(), Reason::Limit);
    }

    // Seven files of the sizes a trial of the design tree asks for at once, some 135 KiB in all, are each given whole.
    // Fails where the reply is shared out among them, which cuts each of them short.
    #[test]
    fn files_that_one_reply_holds_are_each_given_whole() {
        let agents = repo_flows::beside();
        let tool = &agents.tools["fork"];
        let sizes = [10, 6, 12, 38, 36, 21, 12];
        let requests: Vec<_> = (0..sizes.len())
            .map(|n| Request {
                path: format!("design/{n}.md"),
                from: None,
            })
            .collect();
        let line = format!("{}\n", "x".repeat(511));
        let texts: Vec<_> = sizes.iter().map(|kib| Ok(line.repeat(kib * 2))).collect();
        let (reply, parts) = render_batch(tool, &requests, texts);
        for (part, kib) in parts.iter().zip(sizes) {
            assert_eq!((part.last, part.next, part.refusal), (Some(kib * 2), None, None));
        }
        assert_eq!(reply.matches(line.as_str()).count(), sizes.iter().sum::<usize>() * 2);
    }

    // A first file that fills a reply to its last bytes, or is longer than a reply, leaves room for what is said of each
    // request after it: the reply keeps within its bound, past which the trial would be stopped. Fails where no room is
    // set aside for the later requests.
    #[test]
    fn a_full_reply_keeps_room_for_what_it_says_of_the_later_requests() {
        let agents = repo_flows::beside();
        let tool = &agents.tools["fork"];
        let requests: Vec<_> = (0..8)
            .map(|n| Request {
                path: format!(
                    "design/{}/{}/{}-{n}.md",
                    "a".repeat(166),
                    "b".repeat(166),
                    "c".repeat(165)
                ),
                from: None,
            })
            .collect();
        assert!(requests.iter().all(|request| request.path.len() == 511));
        let later = "y\n".repeat(4096);
        for first in ["x\n".repeat((REPLY_BYTES - 1000) / 2), "x\n".repeat(REPLY_BYTES)] {
            let texts = std::iter::once(Ok(first))
                .chain((1..8).map(|_| Ok(later.clone())))
                .collect();
            let (reply, parts) = render_batch(tool, &requests, texts);
            assert!(reply.len() <= REPLY_BYTES, "{}", reply.len());
            assert_eq!(parts.len(), requests.len());
            for (part, request) in parts.iter().zip(&requests) {
                assert!(reply.contains(&request.path), "{:?}", part.refusal);
            }
        }
    }

    // A file that does not fit after those before it, and that a reply of its own holds, is put off whole and given
    // whole when asked for again; only a file longer than a reply is cut. Fails where a file that fits a reply is cut.
    #[test]
    fn a_file_that_does_not_fit_after_others_is_put_off_whole() {
        let agents = repo_flows::beside();
        let tool = &agents.tools["fork"];
        let requests: Vec<_> = ["design/a.md", "design/b.md"]
            .map(|path| Request {
                path: path.into(),
                from: None,
            })
            .into();
        let text = "x\n".repeat(REPLY_BYTES * 3 / 8);
        let (reply, parts) = render_batch(tool, &requests, vec![Ok(text.clone()), Ok(text.clone())]);
        assert_eq!((parts[0].next, parts[0].refusal), (None, None));
        assert_eq!(
            (parts[1].last, parts[1].next, parts[1].refusal),
            (None, Some(1), Some(Refusal::Batch))
        );
        assert!(
            reply.contains("design/b.md · batch limit") && reply.contains("from line 1"),
            "{reply:.200}"
        );
        let (reply, parts) = render_batch(tool, &requests[1..], vec![Ok(text.clone())]);
        assert!(reply.contains(&text));
        assert_eq!((parts[0].next, parts[0].refusal), (None, None));

        // A line no reply holds is refused for its size.
        let longer = format!("first\n{}\n", "x".repeat(REPLY_BYTES));
        let request = Request {
            path: "design/a.md".into(),
            from: Some(2),
        };
        let (_, parts) = render_batch(tool, &[request], vec![Ok(longer)]);
        assert_eq!((parts[0].next, parts[0].refusal), (None, Some(Refusal::Size)));
    }

    // A listing longer than one reply is read on from the line the reply names, to every name once; a line past the
    // end is refused.
    #[test]
    fn a_long_listing_is_read_on_from_the_line_it_names() {
        let agents = repo_flows::beside();
        let tool = &agents.tools["fork"];
        let listing: Vec<_> = (0..10_000)
            .map(|n| format!("design/decisions/entry-{n:05}.md"))
            .collect();
        let mut request = Request {
            path: "design/decisions/".into(),
            from: None,
        };
        let mut given = String::new();
        let mut pages = 0;
        loop {
            let requests = std::slice::from_ref(&request);
            let (reply, parts) = render_batch(tool, requests, vec![Ok(listing.join("\n"))]);
            given.push_str(&reply);
            pages += 1;
            assert!(parts[0].refusal.is_none() && pages < 10);
            let Some(next) = parts[0].next else { break };
            request.from = Some(next);
        }
        // A request alone takes the whole reply, so the listing of some 330 KiB takes two.
        assert_eq!(pages, 2);
        let named: Vec<_> = given
            .lines()
            .filter(|line| line.starts_with("design/decisions/entry-"))
            .collect();
        assert_eq!(named, listing);
        request.from = Some(10_001);
        let (_, parts) = render_batch(tool, std::slice::from_ref(&request), vec![Ok(listing.join("\n"))]);
        assert_eq!(parts[0].refusal, Some(Refusal::Range));
    }

    #[test]
    fn a_line_deferred_by_the_batch_can_be_read_by_itself() {
        let agents = repo_flows::beside();
        let tool = &agents.tools["fork"];
        let path = format!("design/{}/{}/{}.md", "a".repeat(167), "b".repeat(166), "c".repeat(166));
        assert_eq!(path.len(), 511);
        let mut requests = vec![Request {
            path: path.clone(),
            from: Some(2),
        }];
        requests.extend((1..8).map(|n| Request {
            path: format!("design/{n}.md"),
            from: None,
        }));
        // The line fits a reply of its own, but not beside what is said of the seven requests after it.
        let line = format!("{}\n", "x".repeat(REPLY_BYTES - 1000));
        let text = format!("first\n{line}");
        let texts = std::iter::once(Ok(text.clone()))
            .chain((1..8).map(|_| Ok("short\n".into())))
            .collect();
        let (reply, parts) = render_batch(tool, &requests, texts);
        assert!(reply.len() <= REPLY_BYTES);
        assert_eq!((parts[0].last, parts[0].next), (None, Some(2)));
        assert!(reply.contains(&path) && reply.contains("line 2") && reply.contains("smaller batch"));
        assert!(
            parts[1..]
                .iter()
                .all(|part| part.last == Some(1) && part.refusal.is_none())
        );

        let (reply, parts) = render_batch(tool, &requests[..1], vec![Ok(text)]);
        assert!(reply.contains(&line));
        assert_eq!((parts[0].last, parts[0].next, parts[0].refusal), (Some(2), None, None));

        // A line no reply holds is refused for its size.
        let longer = format!("first\n{}\n", "x".repeat(REPLY_BYTES));
        let (_, parts) = render_batch(tool, &requests[..1], vec![Ok(longer)]);
        assert_eq!((parts[0].next, parts[0].refusal), (None, Some(Refusal::Size)));
    }

    #[tokio::test]
    async fn the_largest_read_journal_fits_its_recovery_bound() {
        let dir = tempfile::tempdir().unwrap();
        let long = format!("design/{}.md", "x".repeat(501));
        assert_eq!(long.len(), 511);
        let reply = Reply {
            parts: vec![
                Part {
                    path: Some(long),
                    from: 5,
                    last: Some(45),
                    next: Some(46),
                    refusal: None
                };
                8
            ],
            request: digest("request"),
            digest: digest("reply"),
            written: true,
            acknowledged: true,
            model_called: true,
        };
        let mut reading: Reading = serde_json::from_value(json!({
            "caller":1,"call":2,"target":3,"project":"project","run":2,"round":1,"attempt":1,
            "message":"m-1","program":"claude","model":"sonnet","commit":"commit","tree":"tree",
            "fork":1,"into":"found","form_digest":"form","starts":[]
        }))
        .unwrap();
        reading.starts.push(Start {
            number: 1,
            version: None,
            opening: digest("opening"),
            question: digest("question"),
            replies: vec![reply; REPLIES],
            ended: End::Interrupted,
            answer_digest: None,
            stop: None,
            cache: Default::default(),
        });
        let journal = Journal {
            path: dir.path().join("reading.json"),
            reading,
        };
        journal.save().await.unwrap();
        let bytes = kept_bytes(&journal.path, JOURNAL_BYTES).await.unwrap();
        // Every reply's eight parts are kept, each with its long path.
        assert!(bytes.len() > REPLIES * 8 * 511);
        assert_eq!(serde_json::from_slice::<Reading>(&bytes).unwrap(), journal.reading);
    }

    #[test]
    fn replay_requires_the_acknowledged_body_and_continuation_before_the_final_answer() {
        let body = "design/policy.md · lines 1–1\nOriginal 正文\ncut · next 2";
        let form = form();
        let read = json!({"tools":{"read":[{"path":"design/policy.md"}]}});
        let mut kept = Start {
            number: 1,
            version: None,
            opening: digest("opening"),
            question: digest("question"),
            replies: vec![Reply {
                parts: Vec::new(),
                request: digest(&read.to_string()),
                digest: digest(body),
                written: false,
                acknowledged: false,
                model_called: false,
            }],
            ended: End::Interrupted,
            answer_digest: None,
            stop: None,
            cache: Default::default(),
        };
        let init = json!({"type":"system","subtype":"init","tools":["StructuredOutput"],"mcp_servers":[],"claude_code_version":"2.1.334"});
        // The program reports how it started before it gives back each message.
        let receipt = |text: &str| {
            let back = json!({"type":"user", "message":{"role":"user","content":[{"type":"text","text":text}]}});
            format!("{init}\n{back}")
        };
        let called = json!({"type":"stream_event","event":{"type":"message_start"}});
        let answer = json!({"outcome":{"outputs":{"found":"The answer"}}});
        let result = |value| json!({"type":"result","is_error":false,"structured_output":value});
        let transcript = |body: &str, finish: bool| {
            let mut events = vec![
                receipt("opening"),
                called.to_string(),
                result(Value::Null).to_string(),
                receipt("question"),
                called.to_string(),
                result(read.clone()).to_string(),
                receipt(body),
            ];
            if finish {
                events.extend([called.to_string(), result(answer.clone()).to_string()]);
            }
            events.into_iter().map(|event| format!("{event}\n")).collect::<String>()
        };
        let run = |body: &str, finish, kept: &mut Start| {
            replay(
                &claude::Claude,
                transcript(body, finish).as_bytes(),
                kept,
                "found",
                &form,
            )
        };
        let mut partial = kept.clone();
        assert_eq!(run(body, false, &mut partial), Ok(None));
        assert!(partial.replies[0].acknowledged);
        assert!(!partial.replies[0].model_called);
        for wrong in [body.replace("Original", "Changed"), body.replace("cut · next 2", "")] {
            assert!(run(&wrong, true, &mut kept.clone()).is_err());
        }
        let wrong = transcript(body, true).replacen("design/policy.md", "design/other.md", 1);
        assert!(replay(&claude::Claude, wrong.as_bytes(), &mut kept.clone(), "found", &form).is_err());
        let extra = transcript(body, true).replace(r#""found":"The answer""#, r#""found":"The answer","unknown":true"#);
        assert_eq!(
            replay(&claude::Claude, extra.as_bytes(), &mut kept.clone(), "found", &form),
            Ok(None)
        );
        let oversize = "x".repeat(kept::BOUNDS.message as usize);
        let oversize_stream = transcript(body, true).replace("The answer", &oversize);
        let mut rejected = kept.clone();
        let answer_in_stream = replay(
            &claude::Claude,
            oversize_stream.as_bytes(),
            &mut rejected,
            "found",
            &form,
        );
        assert_eq!(
            checked_answer(
                &json!({"outcome":{"outputs":{"found":oversize}}}).to_string(),
                "found",
                &form
            ),
            Err(ANSWER_LIMIT)
        );
        assert_eq!(answer_in_stream, Err(ANSWER_LIMIT));
        recover_answer(&mut rejected, answer_in_stream);
        assert_eq!(
            (rejected.ended, rejected.stop, rejected.answer_digest),
            (End::Refused, Some(ANSWER_LIMIT), None)
        );
        // A saved exchange is held to the version the start's rehearsal reported.
        let mut other = kept.clone();
        other.version = Some("2.1.335".into());
        let replayed = run(body, true, &mut other);
        assert!(replayed.is_err(), "{replayed:?}");
        recover_answer(&mut other, replayed);
        assert_eq!((other.ended, other.answer_digest), (End::Indeterminate, None));
        kept.version = Some("2.1.334".into());
        assert_eq!(run(body, true, &mut kept), Ok(Some(answer.to_string())));
        assert!(
            !kept.replies[0].written,
            "the receipt does not establish a writer report"
        );
        assert!(kept.replies[0].acknowledged && kept.replies[0].model_called);
    }
}
