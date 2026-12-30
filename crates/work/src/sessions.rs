//! The sessions of a work's lines, as its records say them.
//!
//! A line's rounds run in one session of the agents' program, its first, until something makes the line begin a new
//! one, or something makes its session hold only a summary: each is an entry of the work, [`Session`], with why. A
//! session the program lost is begun again under the same id, and a compacted one goes on under it; every other new
//! session has an id of its own, so that a round finds its session by counting the line's new sessions recorded before
//! the round began ([`start`], [`of_round`]), and needs nothing stored but the records: a new session recorded while a
//! round of the line is under way is the line's next round's, whatever the round has recorded of itself since.
//! What each try of a round ran on is recorded as the try begins ([`RanOn`]), so that what a session was begun on is
//! the records' too ([`began_on`]).

use std::collections::BTreeMap;

use decide::{HaltId, RunId, Seq};
use serde::{Deserialize, Serialize};

use crate::{Spent, Work};

/// A line's session reopened, as it is recorded: a new session the line's rounds that begin after it run in, or the
/// session compacted, which they go on in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub line: String,
    pub why: Why,
}

/// A try of an agent's round began, on this.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ran {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    /// The round's number in its run, the first being one.
    pub round: usize,
    /// The try's number in its round, the first being one, as its carrier numbers what it keeps of it: a try kept
    /// before tries were recorded has no record, so the records are not counted to find a try's.
    pub attempt: usize,
    pub on: RanOn,
}

/// The program of a try of an agent's round said the session it ran in, by the program's own id: a program that names
/// the sessions it begins says so, and the line's next round goes on in the session under that id ([`said_id`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaidSession {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub run: RunId,
    /// The round's number in its run, the first being one.
    pub round: usize,
    /// The try's number in its round, the first being one, as [`Ran`] numbers it.
    pub attempt: usize,
    /// The session's id, as the program said it.
    pub id: String,
}

/// A program the engine ran for the work ended by itself and left processes running in its process group, which its
/// carrier stopped before it gave the program's end: which program, and how many it stopped. No one read what they
/// would have printed, and what they took is counted nowhere else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftBehind {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub of: Left,
    /// How many processes were stopped: one or more.
    pub processes: usize,
}

/// What a program that left processes running was run for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Left {
    /// A try of an agent's round: the round's number in its run and the try's in its round, the first of each being
    /// one, as [`Ran`] numbers them.
    Try { run: RunId, round: usize, attempt: usize },
    /// The project's check, run by a round of an engine's act, its number in its run, the first being one.
    Act { run: RunId, round: usize },
    /// The project's check, run for a call of a tool.
    Call { call: HaltId },
    /// A keep-warm ping of the session of this number of the line, its sessions counted from none.
    Ping { line: String, session: u32 },
    /// A fork of the session of the round of this number of the run, the first being one, as [`crate::Forked`] names
    /// the round it was asked of.
    Fork { run: RunId, round: usize },
}

/// What a try of an agent's round ran on, as its carrier chose it as the try began: the agents' program, the level, the
/// model of that level, the reasoning effort, the directory of the program's settings and sessions it ran with, and the
/// account it made its calls under.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RanOn {
    /// The agents' program, by the name the engine's binary registers it under; a try recorded before tries recorded
    /// their program ran on the one that ran every try then, which its store records it as.
    pub program: String,
    pub level: String,
    pub model: String,
    /// None where the cell sets none, and the program ran at its own.
    pub effort: Option<String>,
    /// The directory of the program's settings and sessions the try ran with, as every try records it: the engine's,
    /// or, for an account of a login directory, that directory; none in a try recorded before tries recorded it, or
    /// one that ran with the program's own default directory.
    #[serde(default)]
    pub directory: Option<String>,
    /// The name of the account the round was handed out with; none in a try that ran before the program ran under no
    /// credential but the owner's accounts.
    pub account: Option<String>,
}

/// Why a line's session was reopened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// The previous batch closed.
    Batch,
    /// The context of the line's session, as its latest round or keep-warm ping that told one ended, reached the
    /// installation's number for the level its rounds run at, in tokens, and the line's file says that its session is
    /// begun anew there (`anew_at_limit`). This records the actual limit used then, including for older flows.
    Limit { context: u64, limit: u64 },
    /// The line's rounds run with another agents' program than the one its session was begun with, which keeps
    /// nothing of it: the program it was begun with, by its name.
    Program { was: String },
    /// The line's rounds run on another model than the one its session was begun on, whose prompt cache holds
    /// nothing of it.
    Model { was: String },
    /// What a new session of the line would begin with now, its system prompt or its form of return, is not what its
    /// session began with, or cannot be made: a flow installed since, main taken in or the work's own commits changed
    /// what it is made of, and a session keeps what it began with. It holds the tokens of context of the session left,
    /// as its latest round or ping that told one ended; none where none told one.
    Changed { context: Option<u64> },
    /// The line's rounds run under another account than its session's. No session is begun for another account any
    /// longer, a line going on in its session under the account in use: the records kept before hold sessions begun for
    /// it, which are read and shown as they were.
    Account { was: Option<String> },
    /// The owner asked for one. No session is begun at the owner's asking any longer, the act having been taken off
    /// the work's page: the records kept before hold sessions begun so, which are read and shown as they were.
    Owner,
    /// The project's architect requested a new session for the line's next round.
    Architect,
    /// The service's safety check flagged the line's last round: the message refused stays in the session that holds
    /// it, so the round is given again, once the work is let on, in a session that does not.
    Flagged,
    /// The run guard stopped the line's last round, its context past what its cell's history explained: it is tried
    /// again in a session that does not give it the same context. Only a round from before the guard was removed was
    /// stopped so.
    Guarded,
    /// The line's last round failed for a prompt too long for the model: a session that holds it would be too long
    /// for every round after it, so the round is given again, once the work is let on, in a session that does not.
    TooLong,
    /// The agents' program had no session under the line's id: the round that found it begins one under that id.
    Lost,
    /// The agents' program compacted the line's session during a round: the session goes on under its id, holding a
    /// summary where it held what the line had read.
    Compacted,
}

impl Why {
    /// Whether the session begins under an id of its own: every new session but one begun again under the id of the
    /// one the program lost, and a session compacted, which the program goes on in under its id.
    pub fn own_id(&self) -> bool {
        !matches!(self, Why::Lost | Why::Compacted)
    }
}

/// Where the round of this number of the run began; none where the records hold no such round. Read through the index
/// kept of the records, which keeps the places each run's rounds began at.
pub fn began_at(work: &Work, run: RunId, number: usize) -> Option<Seq> {
    work.records.round_place(run, number)
}

/// Where the round of this number of the run takes its session from: the line's sessions recorded before this place
/// are the ones it counts. A round runs in the session its line is in as the round begins, which is what the carrier
/// decides it from, the work as it was kept as the round was handed out; so this is where the round began, whatever is
/// recorded after it, such as a new session the line begins as the carrier takes main in, before the round's first try.
/// Where the records hold no such round, it is the next place.
pub fn start(work: &Work, run: RunId, number: usize) -> Seq {
    // default: documented as the next place where the records hold no such round, which a round not yet begun needs.
    began_at(work, run, number).unwrap_or_else(|| work.tick())
}

/// Where the first try of the round of this number of the run began, which is when its first call to the model was
/// made: what the prompt cache is asked about, and not [`start`], where the round's session is decided, which comes
/// before it by as long as the carrier takes to take main in. Where the round has no try recorded, it is [`start`].
pub fn first_try_at(work: &Work, run: RunId, number: usize) -> Seq {
    (work.ran.iter())
        .find(|t| t.run == run && t.round == number)
        // default: documented as the round's start where it has no try recorded.
        .map_or_else(|| start(work, run, number), |t| t.at)
}

/// The line's sessions, in the order they were recorded.
pub fn of_line<'a>(work: &'a Work, line: &'a str) -> impl Iterator<Item = &'a Session> {
    work.sessions.iter().filter(move |s| s.line == line)
}

/// Which of the line's sessions a round that began at this place runs in, counted from none: how many of the line's
/// sessions with an id of their own were recorded before it.
pub fn number_at(work: &Work, line: &str, at: Seq) -> u32 {
    let own = of_line(work, line).filter(|s| s.why.own_id() && s.at < at).count();
    // default: the u32 clamp only meets a count of sessions beyond four billion, which cannot happen.
    u32::try_from(own).unwrap_or(u32::MAX)
}

/// Whether the round took tokens: it reached the model.
fn spent(s: &Spent) -> bool {
    s.took.uncached_tokens + s.took.cached_tokens + s.took.output_tokens > 0
}

/// Whether the round of this number of the run put its message into its session: it reached the model, or its last
/// try's program said, as its stream began, that it had taken the message in, which it writes into the session before
/// it calls the service (decision `the-engine-checks-the-outside-itself`). What a round failed of says nothing of this: a crash
/// may come before the program read its input or after. A round that says neither is taken to have put nothing
/// there: a message given again where the session holds it costs tokens, while one referred to where the session
/// lacks it leaves the agent without it.
pub fn wrote_into(work: &Work, run: RunId, number: usize) -> bool {
    if work.spent.get(&(run, number)).is_some_and(spent) {
        return true;
    }
    crate::measured::of_round(&work.measured, run, number).is_some_and(|m| m.received)
}

/// Whether this particular filling reached the session. Measures belong to the try that reported them, while the
/// round's token spend belongs only to its last try.
pub fn filling_reached(work: &Work, fill: &crate::Filled, ended: Seq) -> bool {
    let same_round = |run, round| run == fill.run && round == fill.round;
    let after_fill = work.ran.partition_point(|r| r.at <= fill.at);
    let before_end = work.ran.partition_point(|r| r.at < ended);
    let next_try = (after_fill..before_end)
        .filter_map(|i| work.ran.get(i))
        .find(|r| same_round(r.run, r.round));
    // default: without another try, this try's measures can be recorded until the round ends.
    let try_end = next_try.map_or(ended, |r| r.at);
    let first_measure = work.measured.partition_point(|m| m.at <= fill.at);
    let after_measures = work.measured.partition_point(|m| m.at < try_end);
    if (first_measure..after_measures)
        .filter_map(|i| work.measured.get(i))
        .any(|m| {
            same_round(m.run, m.round)
                && m.attempt == fill.attempt
                && (m.measures.received || m.measures.model_calls > 0)
        })
    {
        return true;
    }
    next_try.is_none() && work.spent.get(&(fill.run, fill.round)).is_some_and(spent)
}

/// Of the round of this number of the run, on the line whose rounds `on_line` tells: which of the line's sessions it
/// runs in, and whether it begins that session, which it does where no round of the line that took its session before
/// it, from the same session, put its message into it ([`wrote_into`]).
pub fn of_round(
    work: &Work,
    line: &str,
    on_line: impl Fn(RunId, usize) -> bool,
    run: RunId,
    number: usize,
) -> (u32, bool) {
    // Where each round began, read once, as [`start`] reads it for one.
    let mut counted: BTreeMap<RunId, usize> = BTreeMap::new();
    let mut began: BTreeMap<(RunId, usize), Seq> = BTreeMap::new();
    for round in &work.records.rounds {
        let n = counted.entry(round.run).or_default();
        *n += 1;
        began.insert((round.run, *n), round.at);
    }
    // default: counters start at zero, and a round not yet begun is placed at the next place as `start` documents.
    let began_at = |r: RunId, n: usize| began.get(&(r, n)).copied().unwrap_or_else(|| work.tick());
    let at = began_at(run, number);
    let session = number_at(work, line, at);
    let went_on = (work.spent.keys().chain(work.back.keys()))
        .filter(|(r, n)| on_line(*r, *n) && wrote_into(work, *r, *n))
        .map(|(r, n)| began_at(*r, *n))
        .any(|b| b < at && number_at(work, line, b) == session);
    (session, !went_on)
}

/// The id the program of the line's session of this number said it by, as the latest try of a round of the line in that
/// session that said one recorded it; none where none said one. `on_line` says whether a round is of the line.
pub fn said_id<'a>(
    work: &'a Work,
    line: &str,
    on_line: impl Fn(RunId, usize) -> bool,
    session: u32,
) -> Option<&'a str> {
    (work.said_sessions.iter().rev())
        .find(|said| {
            on_line(said.run, said.round) && number_at(work, line, start(work, said.run, said.round)) == session
        })
        .map(|said| said.id.as_str())
}

/// What the line's session of this number was begun on: what the first try of its first round recorded ran on; none
/// where none of its rounds recorded it.
pub fn began_on<'a>(
    work: &'a Work,
    line: &str,
    on_line: impl Fn(RunId, usize) -> bool,
    session: u32,
) -> Option<&'a RanOn> {
    let mut rounds: Vec<(RunId, usize)> = Vec::new();
    for round in &work.records.rounds {
        let number = rounds.iter().filter(|(run, _)| *run == round.run).count() + 1;
        rounds.push((round.run, number));
    }
    (rounds.into_iter())
        .filter(|&(run, number)| on_line(run, number) && number_at(work, line, start(work, run, number)) == session)
        .find_map(|(run, number)| work.ran.iter().find(|r| r.run == run && r.round == number))
        .map(|r| &r.on)
}

#[cfg(test)]
mod tests {
    use decide::{Returned, Round};

    use super::*;
    use crate::Took;

    /// A work whose one run has rounds begun at these places, each ended after it with these tokens, and these
    /// sessions recorded.
    fn work(rounds: &[(u64, u64)], sessions: &[(u64, Why)]) -> Work {
        let mut work = Work::default();
        for (n, (at, tokens)) in (1..).zip(rounds) {
            work.records.push_rounds(Round {
                at: Seq(*at),
                run: RunId(1),
            });
            work.records.push_returned(Returned {
                at: Seq(at + 1),
                run: RunId(1),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
            let spent = Spent {
                took: Took {
                    uncached_tokens: *tokens,
                    ..Took::NOTHING
                },
                ..Spent::NOTHING
            };
            work.spent.insert((RunId(1), n), spent);
        }
        for (at, why) in sessions {
            work.sessions.push(Session {
                at: Seq(*at),
                line: "engineer".to_string(),
                why: why.clone(),
            });
        }
        work
    }

    /// A try of the round of this number of the run, begun at this place.
    fn ran(at: u64, run: RunId, round: usize) -> Ran {
        Ran {
            at: Seq(at),
            run,
            round,
            attempt: 1,
            on: RanOn {
                program: "claude".to_string(),
                level: "1".to_string(),
                model: "a".to_string(),
                effort: None,
                directory: None,
                account: None,
            },
        }
    }

    fn of(work: &Work, number: usize) -> (u32, bool) {
        of_round(work, "engineer", |_, _| true, RunId(1), number)
    }

    #[test]
    fn a_line_goes_on_in_its_session_once_a_round_of_it_spent_tokens() {
        let w = work(&[(1, 0), (3, 10), (5, 10)], &[]);
        assert_eq!(of(&w, 1), (0, true));
        assert_eq!(of(&w, 2), (0, true), "the round before reached no model");
        assert_eq!(of(&w, 3), (0, false));
    }

    #[test]
    fn a_new_session_with_an_id_of_its_own_is_begun_by_the_next_round() {
        let limit = Why::Limit { context: 9, limit: 5 };
        let w = work(&[(1, 10), (4, 10), (6, 10)], &[(3, limit)]);
        assert_eq!(of(&w, 1), (0, true));
        assert_eq!(of(&w, 2), (1, true));
        assert_eq!(of(&w, 3), (1, false));
    }

    #[test]
    fn a_session_recorded_after_a_round_began_is_not_the_rounds_even_when_its_first_try_follows() {
        // Round 2 begins at 3 in session 0, as its carrier decides it from the work as it was kept then; a new session
        // is recorded at 5, as the carrier takes main in, and the round's first try is recorded at 6, after it.
        let mut w = work(&[(1, 10), (3, 10), (8, 10)], &[(5, Why::Changed { context: Some(7) })]);
        w.records.change_in_place(|r| r.returned[1].at = Seq(7));
        w.ran.push(ran(6, RunId(1), 2));
        assert_eq!(of(&w, 2), (0, false), "the round goes on in the session it began in");
        assert_eq!(
            of(&w, 3),
            (1, true),
            "the round that begins after the new session begins it"
        );
        let mut kept = work(&[(1, 10), (3, 10)], &[]);
        kept.records.change_in_place(|r| r.returned.truncate(1));
        assert_eq!(
            of(&kept, 2),
            of(&w, 2),
            "what the carrier decided from the work as kept as the round began is what the records say"
        );
    }

    #[test]
    fn a_session_the_program_lost_is_begun_again_under_its_id() {
        let w = work(&[(1, 10), (3, 10), (6, 10)], &[(4, Why::Lost)]);
        assert_eq!(
            of(&w, 2),
            (0, false),
            "the round that found it lost was given as going on"
        );
        assert_eq!(
            of(&w, 3),
            (0, false),
            "the next goes on in the session that round began"
        );
    }

    // A round of which nothing is known is marked as such and not as one that took tokens: it says nothing of whether its
    // message reached its session.
    #[test]
    fn a_round_of_which_nothing_is_known_did_not_write_into_its_session() {
        let mut w = Work::default();
        w.spent.insert((RunId(1), 1), Spent::not_known());
        assert!(!wrote_into(&w, RunId(1), 1));
    }

    #[test]
    fn a_round_goes_on_in_a_session_another_run_found_lost_and_began_again_under_its_id() {
        // Run 1 moves to session 1 at its round 2; while it waits, run 2 of the line finds session 1 lost as its first
        // try begins, and begins it again under its id in its second try.
        let (one, two) = (RunId(1), RunId(2));
        let mut w = Work::default();
        for (at, run) in [(1, one), (5, one), (9, two), (15, one)] {
            w.records.push_rounds(Round { at: Seq(at), run });
        }
        for (at, run) in [(3, one), (7, one), (13, two)] {
            w.records.push_returned(Returned {
                at: Seq(at),
                run,
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
        }
        let tokens = Spent {
            took: Took {
                uncached_tokens: 10,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        };
        for key in [(one, 1), (one, 2), (two, 1)] {
            w.spent.insert(key, tokens);
        }
        w.ran
            .extend([ran(2, one, 1), ran(6, one, 2), ran(10, two, 1), ran(12, two, 1)]);
        let session = |at, why| Session {
            at: Seq(at),
            line: "engineer".to_string(),
            why,
        };
        w.sessions.extend([session(4, Why::Owner), session(11, Why::Lost)]);
        assert_eq!(
            of_round(&w, "engineer", |_, _| true, one, 3),
            (1, false),
            "it goes on in that session"
        );
    }

    #[test]
    fn a_session_was_begun_on_what_the_first_try_of_its_first_round_ran_on() {
        let limit = Why::Limit { context: 9, limit: 5 };
        let mut w = work(&[(1, 10), (4, 10), (7, 10)], &[(3, limit)]);
        let on = |model: &str| RanOn {
            program: "claude".to_string(),
            level: "1".to_string(),
            model: model.to_string(),
            effort: None,
            directory: None,
            account: None,
        };
        // Each try is put at the place of its round, the fixture leaving no place between a round and its end.
        for (at, round, attempt, model) in [(1, 1, 1, "a"), (4, 2, 1, "b"), (4, 2, 2, "c"), (7, 3, 1, "d")] {
            w.ran.push(Ran {
                at: Seq(at),
                run: RunId(1),
                round,
                attempt,
                on: on(model),
            });
        }
        let began = |session| began_on(&w, "engineer", |_, _| true, session).map(|on| on.model.as_str());
        assert_eq!(began(0), Some("a"));
        assert_eq!(began(1), Some("b"), "the first try of the session's first round");
        assert_eq!(began(2), None, "a session none of whose rounds began");
    }

    #[test]
    fn a_round_of_a_run_whose_earlier_rounds_were_on_another_line_begins_the_session_of_its_line() {
        // The run's cell moved lines between its second and third rounds: the first two spent tokens, but on another
        // line, so they put nothing into this line's session.
        let w = work(&[(1, 10), (3, 10), (5, 10)], &[]);
        let on_line = |_: RunId, number: usize| number >= 3;
        assert_eq!(of_round(&w, "engineer", on_line, RunId(1), 3), (0, true));
        assert_eq!(
            of_round(&w, "engineer", |_, _| true, RunId(1), 3),
            (0, false),
            "were they all of the line, the third would go on in the session"
        );
    }

    #[test]
    fn a_session_compacted_goes_on_under_its_id() {
        let w = work(&[(1, 10), (3, 10), (6, 10), (8, 10)], &[(5, Why::Compacted)]);
        assert_eq!(of(&w, 3), (0, false));
    }
}
