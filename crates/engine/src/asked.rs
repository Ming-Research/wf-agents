//! The questions put to the owner and the owner's answers, as the loop records them (design document
//! `data-and-context`, 30 to 34), and the block the engine writes of how they stand.
//!
//! A cell that may ask has a datum of its own for its questions: the block of the engine's source of answers
//! ([`flow::ANSWER`]) among its outputs ([`questions_of`]). A run's questions become versions of them as the run
//! finishes, each under its name; what the engine itself asks with a round, as the round's end is taken, of the cell
//! the flow names for it (`engine_asks_in`), whichever cell's round it was asked with, or of that round's cell where
//! the flow names none; and the question each test of an answer names, as a run finishes having written a block the
//! test reads, of the cell the test names, in the words the test gives, which nothing withdraws (`of_tests`). Each
//! version is also a version of the cell's questions, in the words of their file, written as changing nothing, so that
//! an ask is new to no cell. A version of a question is answered with an option, and a reason where whoever answers
//! gives one, which the agents are given with the answer: the answer is kept, and is the next version of the same
//! questions, which changes their meaning where it answers the question as last asked with another option than the one
//! the work goes by, and so runs the cells that watch them; one that takes the option the work goes by for the first
//! time is kept as a version that changes nothing. An answer that adds nothing is refused and kept nowhere: one to a
//! version that is not the question's latest, and one that takes again the option the latest version is answered with.
//! The work goes by the option last taken on the question's latest version, else by the one it recommends; by none
//! while the cell waits for the answer, so that any answer to such a question runs the cell.
//!
//! The block of a flow whose source is [`ASKED`] says whether the latest version of every question that stands is
//! answered: [`ANSWERED`] where each has, or none stands, [`WAITING`] while one has not. The engine writes it
//! as a question is asked, asked anew or withdrawn and as one is answered, where it does not say so already, so that
//! a cell that requires it, as the merge's check does, waits while a question stands unanswered.

use std::collections::BTreeMap;

use decide::{Answered, BlockId, CellId, Outsider, Questioned, Records, RunId, Seq, Written};
use flow::Compiled;
use flow::agents::fill;
use work::{Question, Unreadable, Way, Work};

use crate::event::Refused;

/// The source of the block that says whether every question of the work that stands has the owner's answer. Such a
/// block is a choice of [`WAITING`] and [`ANSWERED`].
pub const ASKED: &str = "asked";
/// The value of an [`ASKED`] block while a question stands without the owner's answer to its latest version.
pub const WAITING: &str = "waiting";
/// The value of an [`ASKED`] block while every question that stands has the owner's answer to its latest version.
pub const ANSWERED: &str = "answered";
/// A text of a cell's questions that the engine fills, one for each kind of version and each part of one: an answer,
/// `text`; a question asked, `asked`, or asked anew, `asked_anew`, with `option`, `recommends`, and `waits` or `goes_on`;
/// a question withdrawn, `withdrawn`, with `why`. The block of a flow whose source is [`flow::ANSWER`]
/// gives each of them in its `writes`, which the compiler checks ([`flow::Has::cell_texts`]), and the engine looks
/// each up by this, so that a text it fills and a text the compiler asks for are the same list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Text,
    Why,
    Asked,
    AskedAnew,
    Option,
    Recommends,
    Waits,
    GoesOn,
    Withdrawn,
}

impl Entry {
    /// Every text, in the order the module names them.
    pub const ALL: [Entry; 9] = [
        Entry::Text,
        Entry::Why,
        Entry::Asked,
        Entry::AskedAnew,
        Entry::Option,
        Entry::Recommends,
        Entry::Waits,
        Entry::GoesOn,
        Entry::Withdrawn,
    ];

    /// The key of the text in the `writes` of the block.
    pub const fn key(self) -> &'static str {
        match self {
            Entry::Text => crate::TEXT,
            Entry::Why => "why",
            Entry::Asked => "asked",
            Entry::AskedAnew => "asked_anew",
            Entry::Option => "option",
            Entry::Recommends => "recommends",
            Entry::Waits => "waits",
            Entry::GoesOn => "goes_on",
            Entry::Withdrawn => "withdrawn",
        }
    }
}

/// The cell's own questions: the block among its outputs that the engine's source of answers writes, which the cell
/// watches; none where the flow has no such cell or it may not ask.
pub fn questions_of<'f>(flow: &'f Compiled, cell: &CellId) -> Option<&'f BlockId> {
    own(flow, cell, flow::ANSWER)
}

/// The number of the version of the cell's questions that the engine wrote with this entry of the records, a version of
/// a question or an answer to one: the version written at the place right after it, in the same act as the entry, by
/// which an agent and the owner know it (decision a-version-is-numbered-within-its-datum). None where none was written
/// with it, as of a cell with no questions of its own.
pub fn number_of(flow: &Compiled, records: &Records, cell: &CellId, at: Seq) -> Option<u64> {
    number_in(records, questions_of(flow, cell)?, at)
}

/// The number of the version of these questions of a cell that the engine wrote with this entry of the records, as
/// [`number_of`] says, the cell's questions being named.
pub fn number_in(records: &Records, questions: &BlockId, at: Seq) -> Option<u64> {
    records.number(questions, Seq(at.0 + 1))
}

/// Who wrote a version: a run, a person, or nobody. A round is told the run's line, and the work's page the run. Which
/// person it was, the owner, the architect or a session, is kept apart from the records ([`work::Work::acted_for`]),
/// where whoever tells who wrote the version reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Author {
    Run(RunId),
    Person,
    Nobody,
}

/// Who wrote the version of a block written from outside the work at the place `at`, where `source` is the source that
/// writes the block, as the version of the flow the work is on names it: the owner's words ([`flow::WORDS`]) by a
/// person; a version of a cell's questions ([`flow::ANSWER`]) by its own record, which the engine writes in the same act,
/// just before it: an ask by the asking run, an answer by a person, and the engine's own question by nobody; anything
/// else by nobody. The latest question and answer before the version are found by halving where the records are in
/// order ([`Records::asked_and_answered_before`]), so that who wrote one version reads no more of a long history than of
/// a short one. The one rule of who wrote a version from outside, which the agents' context, the driver's tally and the
/// pages read alike.
pub fn outside_author(source: Option<&str>, records: &Records, at: Seq) -> Author {
    match source {
        Some(flow::WORDS) => Author::Person,
        Some(flow::ANSWER) => {
            let (asked, answered) = records.asked_and_answered_before(at);
            match asked {
                Some(q) if answered.is_none_or(|a| a < q.at) => match q.engine {
                    true => Author::Nobody,
                    false => Author::Run(q.run),
                },
                _ if answered.is_some() => Author::Person,
                _ => Author::Nobody,
            }
        }
        _ => Author::Nobody,
    }
}

/// The block among the outputs of the cell of this id that this source of the engine's writes: a cell's own questions
/// or its own words.
pub(crate) fn own<'f>(flow: &'f Compiled, cell: &CellId, source: &str) -> Option<&'f BlockId> {
    let i = flow.flow.place(cell)?;
    (flow.flow.cells()[i].outputs.iter())
        .find(|b| flow.blocks.get(*b).and_then(|d| d.writers.outside.as_deref()) == Some(source))
}

/// Records each of these questions, asked, asked anew or withdrawn, as a version of it in the questions of this cell,
/// brought by the run's return, or asked by the engine (`engine`) with the run's round or as the run finished: each at
/// a place of its own, in the order given, and each also written, as changing nothing, as a version of that cell's
/// questions in the words of their file. Which cell it is asked in is the caller's: an agent's questions are its
/// cell's, one an agent withdraws stays the asking cell's, which is another cell of its line where that asked it, and the
/// engine asks where the flow says. A late completion question belongs only in the round's return.
pub(crate) fn record(flow: &Compiled, work: &mut Work, run: RunId, cell: &CellId, engine: bool, asked: &[Question]) {
    for question in asked {
        if engine
            && flow
                .completion_hold_question
                .as_ref()
                .is_some_and(|ask| ask.name == question.name())
            && matches!(question, Question::Asked { .. })
            && !completion_permission_is_current(flow, work, run, question)
        {
            continue;
        }
        let asking = (!engine && matches!(question, Question::Withdrawn { .. }))
            .then(|| work.records.latest_asked(question.name()).map(|q| q.cell.clone()))
            .flatten();
        // default: every other version is of the cell the caller names.
        version(flow, work, run, asking.as_ref().unwrap_or(cell), engine, question);
    }
}

/// A completion question belongs to the hold its verifier saw and to the route that verifier serves.
fn completion_permission_is_current(flow: &Compiled, work: &Work, run: RunId, question: &Question) -> bool {
    let Question::Asked { about: Some(about), .. } = question else {
        return false;
    };
    let hold = flow
        .blocks
        .iter()
        .find(|(_, declared)| declared.writers.outside.as_deref() == Some(flow::COMPLETION_HOLD))
        .and_then(|(block, _)| decide::latest_version(&work.records, block, None));
    hold.is_some_and(|at| *about == at.0.to_string())
        && work
            .records
            .started_of(run)
            .is_some_and(|started| decide::applies(&flow.flow, &work.records, &started.cell))
}

/// Retires an unanswered completion question that no longer governs the work. An answer already given remains
/// in the records and applies only to the hold and operation it authorized.
pub(crate) fn reconcile_completion(flow: &Compiled, work: &mut Work) -> Result<(), Unreadable> {
    let Some(question) = &flow.completion_hold_question else {
        return Ok(());
    };
    let Some(standing) = work.records.standing_of(&question.name) else {
        return Ok(());
    };
    let asked = standing.latest;
    if !asked.engine
        || asked.withdrawn
        || standing.answer.is_some()
        || work
            .question(asked)
            .is_some_and(|question| completion_permission_is_current(flow, work, asked.run, question))
    {
        return Ok(());
    }
    let (run, cell) = (asked.run, asked.cell.clone());
    let withdrawn = Question::Withdrawn {
        name: question.name.clone(),
        why: question.withdrawn.clone(),
    };
    let at = version(flow, work, run, &cell, true, &withdrawn);
    work.asked_at_finish.insert(at, withdrawn);
    tell(flow, work)
}

/// Records the question as a version of it in the questions of this cell, as [`record`] does: its place.
fn version(flow: &Compiled, work: &mut Work, run: RunId, cell: &CellId, engine: bool, question: &Question) -> Seq {
    // The version it replaces, or withdraws: its latest before this one, by its number, as the index kept of the
    // records finds it.
    let was = (work.records.latest_asked(question.name())).and_then(|q| number_of(flow, &work.records, &q.cell, q.at));
    let at = work.tick();
    work.records.push_questions(Questioned {
        name: question.name().to_string(),
        cell: cell.clone(),
        run,
        engine,
        waits: matches!(question, Question::Asked { waits: true, .. }),
        withdrawn: matches!(question, Question::Withdrawn { .. }),
        at,
    });
    if let Some(block) = questions_of(flow, cell) {
        let number = work.records.next_number(block);
        let content = entry(&flow.blocks[block].writes, question, number, was);
        write(work, block, content, false);
    }
    at
}

/// Asks the owner, as the run finishes having written these blocks, the question each test of an answer names that
/// reads one of them, in the words the test gives ([`Compiled::question_words`]): in the questions of the cell the test
/// names, under the question's name, not waited for, and recommending the option the test looks for, so that the
/// answer the test looks for runs no cell and any other runs that cell to change what it wrote. It is asked anew on
/// each version written, whether or not the version changes its meaning, since the test takes only a question asked
/// after the latest version of each block it reads. Nothing withdraws it: a later version is asked of anew. It is kept
/// as asked with the work ([`Work::asked_at_finish`]), so that it reads as it was asked whatever the flow says later.
pub(crate) fn of_tests(flow: &Compiled, work: &mut Work, run: RunId, written: &[BlockId]) {
    for (test, words) in &flow.question_words {
        let test = (flow.flow.tests().get(test)).expect("the compiler gives words only to a test the flow declares");
        let answer = (test.answer.as_ref())
            .expect("the compiler gives words only to a test of an answer, which names its question and its cell");
        if !test.reads.iter().any(|block| written.contains(block)) {
            continue;
        }
        let options = (words.options.iter())
            .map(|option| Way {
                does: option.does.clone(),
                follows: option.follows.clone(),
            })
            .collect();
        let question = Question::Asked {
            name: answer.question.clone(),
            waits: false,
            recommends: Some(answer.option),
            ask: words.ask.clone(),
            options,
            about: None,
            reasons: BTreeMap::new(),
        };
        let at = version(flow, work, run, &answer.cell, true, &question);
        work.asked_at_finish.insert(at, question);
    }
}

/// A version of a question as a version of the cell's questions, in the words of their `writes`: asked, `asked`, or
/// asked anew in place of the version `was`, `asked_anew`, each with `{question}` its name, `{version}` this version,
/// `{ask}` what it asks, `{options}` each option as `option` says it, `{recommends}` as `recommends` says it where it
/// recommends one, and `{waits}` as `waits` says it where its cell waits for the answer, else as `goes_on` does;
/// withdrawn, `withdrawn`, with `{was}` the version withdrawn and `{reason}` why, as `why` says it. Each version is told
/// by its number among the versions of the cell's questions.
fn entry(writes: &flow::Texts, question: &Question, version: u64, was: Option<u64>) -> String {
    let text = |entry: Entry| writes.must(entry.key());
    let version = version.to_string();
    // default: a question asked for the first time has no earlier version, and the empty text is what picks the `asked`
    // words rather than `asked anew`.
    let was = was.map_or_else(String::new, |was| was.to_string());
    match question {
        Question::Asked {
            name,
            waits,
            recommends,
            ask,
            options,
            ..
        } => {
            let options: String = (options.iter().enumerate())
                .map(|(i, way)| {
                    let option = (i + 1).to_string();
                    let places = [
                        ("option", option.as_str()),
                        ("does", way.does.as_str()),
                        ("follows", way.follows.as_str()),
                    ];
                    fill(text(Entry::Option), &places)
                })
                .collect();
            // default: a question that recommends no option leaves out the words that recommend one.
            let recommends = recommends.map_or_else(String::new, |r| {
                fill(text(Entry::Recommends), &[("option", r.to_string().as_str())])
            });
            let waits = text(if *waits { Entry::Waits } else { Entry::GoesOn });
            let asked = if was.is_empty() { Entry::Asked } else { Entry::AskedAnew };
            let places = [
                ("question", name.as_str()),
                ("version", version.as_str()),
                ("was", was.as_str()),
                ("ask", ask.as_str()),
                ("options", options.as_str()),
                ("recommends", recommends.as_str()),
                ("waits", waits),
            ];
            fill(text(asked), &places)
        }
        Question::Withdrawn { name, why } => {
            let reason = fill(text(Entry::Why), &[("why", why.as_str())]);
            let places = [
                ("question", name.as_str()),
                ("version", version.as_str()),
                ("was", was.as_str()),
                ("reason", reason.as_str()),
            ];
            fill(text(Entry::Withdrawn), &places)
        }
    }
}

/// Writes a version of the block with this content, as the engine's source of answers, changing the block's meaning
/// or not.
fn write(work: &mut Work, block: &BlockId, content: String, matters: bool) {
    let at = work.tick();
    let empty = decide::holds_nothing(None, &content);
    work.contents.insert((block.clone(), at), content.into());
    work.records.push_written(Written {
        block: block.clone(),
        by: Outsider::Outside,
        matters,
        value: None,
        empty,
        said_to: None,
        exchange: None,
        at,
    });
}

/// Takes the owner's answer to the version of the question of this number ([`number_of`]): kept, and written as the
/// next version of the questions of the cell whose question it is, in the words of their file, changing their meaning
/// where it answers the question as last asked with another option than the one the work goes by; or why it cannot be
/// one, as where it answers an earlier version or takes the option the latest is answered with already. The answer
/// keeps `why`, the reason whoever answers gave.
pub(crate) fn answer(
    flow: &Compiled,
    work: &mut Work,
    question: String,
    version: u64,
    option: u64,
    why: Option<String>,
) -> Result<(), Refused> {
    let r = &work.records;
    let Some(latest) = r.latest_asked(&question) else {
        return Err(Refused::NoSuchQuestion(question));
    };
    // The latest version of the question of that number: one the engine asks in the cell of the round it asks it with,
    // where the flow names no cell for it, has versions in the questions of more than one cell, each numbered among its
    // own cell's, and the owner answers its latest. The latest version of the question is read first, as an answer is
    // to it; the versions before it only where it is not of that number, as for an answer to be refused.
    let numbered = |q: &&Questioned| number_of(flow, r, &q.cell, q.at) == Some(version);
    let asked = match Some(latest).filter(numbered) {
        Some(latest) => Some(latest),
        None => r.asked_versions(&question).into_iter().rfind(numbered),
    };
    let Some(asked) = asked.filter(|q| !q.withdrawn) else {
        return Err(Refused::NoSuchVersion { question, version });
    };
    // The place of the version answered, which the records name it by.
    let place = asked.at;
    let way = match work.question(asked) {
        Some(Question::Asked { options, .. }) => (option as usize).checked_sub(1).and_then(|i| options.get(i)),
        _ => None,
    };
    let Some(way) = way.cloned() else {
        return Err(Refused::NotAnOption { question, option });
    };
    // An answer to a version that is not the latest answers no question that stands, and one that repeats the option
    // the latest version is answered with changes nothing: both are refused, and nothing is kept.
    let current = r.standing_of(&question);
    let Some(standing) = current.filter(|s| s.latest.at == place) else {
        let latest = (current.map(|s| s.latest))
            .filter(|q| !q.withdrawn)
            .and_then(|q| number_of(flow, r, &q.cell, q.at));
        return Err(Refused::NotTheLatest {
            question,
            version,
            latest,
        });
    };
    if standing.answer.is_some_and(|a| a.option == option) {
        return Err(Refused::AlreadyAnswered { question, option });
    }
    // The option the work goes by before this answer.
    let goes_by = match (standing.answer, work.question(standing.latest)) {
        (Some(answer), _) => Some(answer.option),
        (None, _) if standing.latest.waits => None,
        (None, Some(Question::Asked { recommends, .. })) => *recommends,
        (None, _) => None,
    };
    let cell = asked.cell.clone();
    let at = work.tick();
    work.records.push_answers(Answered {
        question: question.clone(),
        version: place,
        option,
        why: why.clone(),
        at,
    });
    if let Some(block) = questions_of(flow, &cell) {
        let answered = Said {
            question: &question,
            version,
            option,
            way: &way,
            why: why.as_deref(),
        };
        let content = answered.words(&flow.blocks[block].writes);
        write(work, block, content, goes_by != Some(option));
    }
    Ok(())
}

/// An answer, as the words that say it are filled.
struct Said<'a> {
    question: &'a str,
    /// The number of the version answered.
    version: u64,
    option: u64,
    way: &'a Way,
    /// The reason whoever answered gave.
    why: Option<&'a str>,
}

impl Said<'_> {
    /// The words of the block's `writes` for an answer, `text`, with `{question}` the question's name, `{version}` the
    /// version answered, by its number, `{option}` the option's number, and `{does}` and `{follows}` the option's;
    /// followed by `why` with `{why}` the reason, where whoever answered gave one that is not blank.
    fn words(&self, writes: &flow::Texts) -> String {
        let (version, option) = (self.version.to_string(), self.option.to_string());
        let places = [
            ("question", self.question),
            ("version", version.as_str()),
            ("option", option.as_str()),
            ("does", self.way.does.as_str()),
            ("follows", self.way.follows.as_str()),
        ];
        let mut words = fill(writes.must(Entry::Text.key()), &places);
        if let Some(why) = self.why.filter(|why| !why.trim().is_empty()) {
            words.push_str(&fill(writes.must(Entry::Why.key()), &[("why", why)]));
        }
        words
    }
}

/// Writes the work's block of [`ASKED`], where its flow has one and the block does not say already how the questions
/// stand: its value, and its words as the block's `writes` give them, `answered`, or `waiting` with `{questions}` the
/// names of those without an answer, in the order of their names, joined by `between`. Before it is first written the
/// block says what its default does, with no words.
pub(crate) fn tell(flow: &Compiled, work: &mut Work) -> Result<(), Unreadable> {
    let Some((block, declared)) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(ASKED))
    else {
        return Ok(());
    };
    // The questions that stand unanswered, as the index kept of the records keeps them.
    let waiting: Vec<&str> = work.records.unanswered();
    let writes = &declared.writes;
    let (value, content) = if waiting.is_empty() {
        (ANSWERED, writes.must(ANSWERED).to_string())
    } else {
        let between = writes.must(crate::BETWEEN);
        let text = writes.must(WAITING);
        (WAITING, fill(text, &[("questions", &waiting.join(between))]))
    };
    // The block's latest version, which only the engine writes, as the index kept of the records finds it.
    let latest = work.records.latest_write(block);
    let says = match latest {
        Some(w) => w.value.as_deref() == Some(value) && work.content(block, w.at)?.as_deref() == Some(content.as_str()),
        None => declared.default.as_deref() == Some(value),
    };
    if says {
        return Ok(());
    }
    let at = work.tick();
    work.contents.insert((block.clone(), at), content.into());
    work.records.push_written(Written {
        block: block.clone(),
        by: Outsider::Outside,
        matters: true,
        value: Some(value.to_string()),
        empty: false,
        said_to: None,
        exchange: None,
        at,
    });
    Ok(())
}
