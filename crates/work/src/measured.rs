//! What a work's agents' calls to the model came to, as its records keep it: each try of a round, and each keep-warm
//! ping of a line's session. A later round is judged by what the rounds before it came to (principle
//! `judged-by-own-history`), and a round that missed its session's prompt cache is told by them.

use std::collections::BTreeMap;

use decide::{RunId, Seq};
use serde::{Deserialize, Serialize};

use crate::{Spent, Took, Work};

/// What the calls of a try of an agent's round came to, as its carrier read them from the agents' program while the
/// try ran, at a place of its own in the order of what happened to the work. The try is one [`Ran`](crate::Ran)
/// records; a round's measures are its last try's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measured {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    /// The round's number in its run, the first being one.
    pub round: usize,
    /// The try's number in its round, the first being one.
    pub attempt: usize,
    pub measures: Measures,
}

/// What the calls of a try came to: the tokens of its prompts by how the prompt cache took them, and what it thought,
/// as the agents' program said them; and what the calls of the session's own agent came to, of which only they count, a
/// subagent's context not being the session's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Measures {
    /// The tokens of its prompts sent fresh, neither read from the cache nor written to it.
    pub input_tokens: u64,
    /// The tokens of its prompts read from the cache.
    pub cache_read_tokens: u64,
    /// The tokens of its prompts written to the cache.
    pub cache_written_tokens: u64,
    /// The tokens its model thought in, of those that came back, where the program said.
    pub thinking_tokens: Option<u64>,
    /// How many turns it took, as the program counts them, where it said; else its own agent's calls.
    pub turns: u64,
    /// How many calls to the model the session's own agent made.
    pub model_calls: u32,
    /// What its first call read from the prompt cache, in tokens: a session gone on in within the cache's lifetime
    /// reads there what it held, and shows in this alone whether the cache held it. None where it made no call, or the
    /// first did not tell its prompt.
    pub first_read: Option<u64>,
    /// The whole prompt of its first call, in tokens, read from the cache or not; none where it made no call, or the
    /// first did not tell its prompt.
    pub first_context: Option<u64>,
    /// The tokens its context grew by from its first call to its last, each rise from one call's prompt to the next
    /// counted, so that a compaction takes none back.
    pub added: u64,
    /// Whether the program compacted the session before its first call, which then went on in a summary and read from
    /// the cache what no compaction changes alone, whatever the message it was given made the prompt. False for a try
    /// kept before this was kept, and for a program whose stream does not say it compacted.
    pub compacted_first: bool,
    /// The characters of the message it was given; in records from before the run guard was removed, with those of the
    /// return before it in the session.
    pub given: u64,
    /// What came before the session's messages in its prompt, which the cache reads only where it is what the call
    /// before had: each part by its name, with its value, or the digest of a long one (`model`, `account`, `system`,
    /// `schema`, and what the program's first line said it gave the model: `program`, its version, `program_tools`
    /// and `program_agents`, in the order it gave them). A part the try did not say is missing, as the account where
    /// it ran under none. Rows kept earlier also hold `effort`, which caused no miss in the measured changes of it,
    /// and `tools`, a digest of the arguments the engine gave the program, which is not what the program gave the
    /// model; they are no longer written, and the readers of a miss do not compare them.
    pub before: BTreeMap<String, String>,
    /// Whether its program said, as its stream began, that it had taken the message in: it is then in the session,
    /// whatever came of the try.
    pub received: bool,
    /// Whether the run guard found its context past the guard's lines, stopped or let run: such a try is no part of the
    /// history later rounds are judged by. Only records from before the guard was removed say so.
    pub crossed: bool,
    /// Whether what its round took was worked out from its calls at the models' prices, its program having printed no
    /// result to say it: an estimate.
    pub priced: bool,
}

/// What a call made beside the rounds, a ping or a fork, was started on, by which what it took is told apart; a round's
/// is in its `ran` entries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RanAs {
    /// The agents' program, by the name the engine's binary registers it under.
    pub program: String,
    pub model: String,
    /// The account, by the name the owner gave it; none where none was in use.
    pub account: Option<String>,
}

/// A keep-warm ping of a line's session, which only keeps the session's prompt cache from letting it go while the line
/// waits, at a place of its own in the order of what happened to the work; its time is the time of that place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pinged {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub line: String,
    /// Which of the line's sessions it was sent, counted from none as [`crate::sessions::number_at`] counts them.
    pub session: u32,
    /// What it took, as the agents' program said; nothing where it said nothing.
    pub spent: Spent,
    /// Why it failed, where it did: the session's cache was not read, and a ping is tried again a while after.
    pub failed: Option<String>,
    /// What it was started on; none where it was kept before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<RanAs>,
}

/// A fork of a round's session asked a question, at a place of its own in the order of what happened to the work: the
/// run and the round whose session it was forked from, and what it took (the cost and the tokens sent and not read from
/// the cache, those of them written to it, those read from it, and those that came back), whether it answered or not.
/// It keeps no context size and no compactions, which a round's [`Spent`] has beside [`Took`]. Its time is the time of
/// that place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forked {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    /// Which round of the run, the first being one.
    pub round: usize,
    pub took: Took,
    /// The work that asked for the fork and paid for it, none where this work pays: a fork asked from the command line,
    /// or by the work itself. What a fork another work paid for took is not part of what this work spent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payer: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<Box<crate::fork_tree::Reading>>,
    /// What its last start was on; none where that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<RanAs>,
}

/// What a fork this work asked of a round of another work took, at its place in the order of what happened to this
/// work: kept by the work that pays, so that its spend and its budget are decided from its own records. The fork itself
/// is kept by the work whose round was forked, as a [`Forked`] that names this work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkPaid {
    /// The place of the entry in the order of what happened to this work.
    pub at: Seq,
    /// The work whose round was forked, and the run and the round of it.
    pub of: u64,
    pub run: RunId,
    pub round: usize,
    pub took: Took,
    /// What the fork was started on, as [`Forked::on`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<RanAs>,
}

/// A fork of a round's session that began, at a place of its own in the order of what happened to the work, before its
/// program was started: the run and the round whose session it is forked from, and its number among the forks of that
/// round, by which the files it keeps beside the round's are named. The work holds a fork's spend once a [`Forked`]
/// follows it; one that never is followed is a fork the engine ended before it recorded it ([`unended_forks`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkBegan {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    /// Which round of the run, the first being one.
    pub round: usize,
    /// Which fork of the round it is: the first number its files were free at, the first being one. A fork the engine
    /// asked again under another account has the files of each of its starts at this number and those after it.
    pub n: usize,
    /// The work that asked for the fork and pays for it, as [`Forked::payer`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payer: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<Box<crate::fork_tree::Reading>>,
}

/// The forks of the work that began and were not recorded as ended, in the order they began: each [`ForkBegan`] that no
/// [`Forked`] follows for the same run and round. An isolated end names its beginning by fork number. An ordinary end
/// closes the earliest open ordinary beginning of its round. Older forks that began before starts were kept end none.
pub fn unended_forks(work: &Work) -> Vec<&ForkBegan> {
    let mut open: Vec<&ForkBegan> = Vec::new();
    let mut ends: Vec<_> = (work.forked.iter())
        .map(|f| (f.at, f.run, f.round, f.reading.as_ref().map(|reading| reading.fork)))
        .collect();
    ends.sort();
    let mut began: Vec<&ForkBegan> = work.fork_began.iter().collect();
    began.sort_by_key(|b| b.at);
    // Each place in turn: a fork began, or one ended the earliest still open of its round.
    let (mut b, mut e) = (0, 0);
    while b < began.len() || e < ends.len() {
        let next_began = began.get(b).map(|x| x.at);
        let next_end = ends.get(e).map(|x| x.0);
        if next_began.is_some() && (next_end.is_none() || next_began < next_end) {
            open.push(began[b]);
            b += 1;
        } else {
            let (_, run, round, trial) = ends[e];
            if let Some(i) = open.iter().position(|o| {
                o.run == run && o.round == round && o.reading.as_ref().map(|reading| reading.fork) == trial
            }) {
                open.remove(i);
            }
            e += 1;
        }
    }
    open
}

/// What a kind of call beside the rounds took.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BesideKind {
    /// A keep-warm ping of a line's session.
    Ping,
    /// A fork of a round's session asked a question.
    Fork,
}

/// What a call made beside the rounds took, at its place in the order of what happened to the work: a keep-warm ping's
/// or a fork's. Whatever adds up what a work spent reads these, so that every kind of spend beside the rounds counts
/// wherever the spend is added up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpentBeside {
    pub at: Seq,
    pub kind: BesideKind,
    /// What it took: a fork's has what a [`Took`] holds alone.
    pub spent: Spent,
}

/// The measures of the round of this number of the run: its last try's; none where no try of it said them.
pub fn of_round(measured: &[Measured], run: RunId, round: usize) -> Option<&Measures> {
    (measured.iter().rev())
        .find(|m| m.run == run && m.round == round)
        .map(|m| &m.measures)
}
