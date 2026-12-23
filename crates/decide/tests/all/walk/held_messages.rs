//! Messages to the line of a cell that waits for an answer, over every history of up to three steps: messages that arrive between runs
//! and while one is under way, put in to its round or not, new input of the other kind, runs that deal with all, part or
//! nothing of what ran them, and the work's pause. The orders these come in are too many to write out one by one, and
//! the random histories (`differential`) send no message.
//!
//! The reference is the rule itself, kept by the test as a few counts, not by the walk: a held cell is entered only for
//! something no run of it was told. For the line's queue that is a message within what one round is given, later than
//! any a run was told (decisions a-question-says-whether-its-cell-waits and a-return-says-what-it-dealt-with). So a
//! message a run was told and left undealt, and one waiting behind it, never enter the cell again, and the walk cannot
//! run it for ever.

use std::num::NonZeroU32;

use super::*;

/// What the history has given the research and what its runs were told and dealt with: the messages and the versions of
/// the brief, each counted from one.
#[derive(Clone, Copy)]
struct Model {
    sent: u32,
    told: u32,
    dealt: u32,
    brief: u32,
    brief_told: u32,
    brief_dealt: u32,
    paused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Deals {
    Nothing,
    Messages,
    All,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Message,
    Brief,
    Pause,
    /// A run of the research, a message arriving while it is under way: put in to its round where `Some(true)`.
    Run(Deals, Option<bool>),
}

const STEPS: [Step; 9] = [
    Step::Message,
    Step::Brief,
    Step::Pause,
    Step::Run(Deals::Nothing, None),
    Step::Run(Deals::Messages, None),
    Step::Run(Deals::All, None),
    Step::Run(Deals::Nothing, Some(true)),
    Step::Run(Deals::Nothing, Some(false)),
    Step::Run(Deals::All, Some(false)),
];

/// How many of the queue's messages one round is given.
#[derive(Clone, Copy)]
struct Given(u32);

/// Checks the walk against the model, and says whether it runs the research.
fn check(w: &World, m: Model, given: Given, history: &[Step]) -> bool {
    let end = (m.dealt + given.0).min(m.sent);
    let due = !m.paused && (end > m.told || m.brief > m.brief_told);
    match w.decide() {
        Decision::Run { cell, because, .. } => {
            assert_eq!(cell.as_str(), "research", "{history:?}");
            assert!(due, "entered for nothing new, up to {}: {history:?}", given.0);
            let named = |block: &str| {
                (because.iter()).any(|c| matches!(c, Cause::Changed { block: b, .. } if b.as_str() == block))
            };
            // The run is also told what the cell left undealt.
            assert_eq!(named("messages"), end > m.dealt, "the queue, {history:?}");
            assert_eq!(named("brief"), m.brief > m.brief_dealt, "the brief, {history:?}");
            true
        }
        Decision::Wait { on, .. } => {
            assert!(!due, "not entered for what is new, up to {}: {history:?}", given.0);
            let answer = Waited::Answer {
                question: "which".to_string(),
            };
            // A paused work may say it waits for the pause alone.
            assert!(m.paused || on.contains(&answer), "{on:?} {history:?}");
            false
        }
        other => {
            assert!(m.paused, "neither runs nor waits: {other:?} {history:?}");
            false
        }
    }
}

fn explore(w: &World, m: Model, given: Given, history: &mut Vec<Step>, left: u32, entered: &mut u32) {
    let runs = check(w, m, given, history);
    *entered += u32::from(runs);
    if left == 0 {
        return;
    }
    for step in STEPS {
        let (mut w, mut m) = (w.clone(), m);
        match step {
            Step::Message => {
                w.architect_says("messages");
                m.sent += 1;
            }
            Step::Brief => {
                w.person_writes("brief");
                m.brief += 1;
            }
            Step::Pause => {
                if m.paused {
                    w.resume();
                } else {
                    w.pause();
                }
                m.paused = !m.paused;
            }
            Step::Run(deals, during) => {
                if !runs {
                    continue;
                }
                let end = (m.dealt + given.0).min(m.sent);
                // A message is put in only to a round that was given the whole queue.
                if during == Some(true) && end < m.sent {
                    continue;
                }
                let told_messages = end > m.dealt;
                w.start("research");
                let brief = m.brief;
                let mut told = end;
                if let Some(put_in) = during {
                    let at = w.architect_says("messages");
                    m.sent += 1;
                    if put_in {
                        w.put_in("research", "messages", at);
                        told = m.sent;
                    }
                }
                m.told = m.told.max(told);
                m.brief_told = brief;
                let ran = w.ran_by("research");
                let dealt: Vec<&str> = (ran.iter().map(String::as_str))
                    .filter(|block| match deals {
                        Deals::Nothing => false,
                        Deals::Messages => *block == "messages",
                        Deals::All => true,
                    })
                    .collect();
                if dealt.contains(&"messages") {
                    m.dealt = told;
                }
                if dealt.contains(&"brief") {
                    m.brief_dealt = brief;
                }
                assert_eq!(
                    dealt.contains(&"messages"),
                    deals != Deals::Nothing && (told_messages || during == Some(true)),
                    "what ran the round, {history:?}"
                );
                w.finish_dealing("research", &dealt, &[]);
            }
        }
        history.push(step);
        explore(&w, m, given, history, left - 1, entered);
        history.pop();
    }
}

#[test]
fn over_every_short_history_a_held_cell_is_entered_only_for_what_no_run_of_it_was_told() {
    for given in [Given(1), Given(20)] {
        let mut research = cell("research", &["brief", "research answered", "messages"], &["plan"]);
        research.told_at_most = [("messages".into(), NonZeroU32::new(given.0).expect("at least one"))].into();
        // The exchange's limit is another rule's, and is not reached here.
        research.limit = 100;
        let mut w = World::with_gate(vec![research, cell("implement", &["plan"], &["code"])]);
        w.answering("research answered");
        w.written_outside("messages", "conversation");
        w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
        w.person_writes("brief");
        w.run("research", &[("plan", Matters)]);
        w.questions("research", "which", true);
        let m = Model {
            sent: 0,
            told: 0,
            dealt: 0,
            brief: 1,
            brief_told: 1,
            brief_dealt: 1,
            paused: false,
        };
        let mut entered = 0;
        explore(&w, m, given, &mut Vec::new(), 3, &mut entered);
        assert!(entered > 40, "the histories enter the held cell: {entered}");
    }
}
