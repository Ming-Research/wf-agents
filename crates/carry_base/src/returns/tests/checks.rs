//! The checks of a return, as properties over returns drawn at random from all the form allows, with faults put in now
//! and then: a return the form and its cell allow is never sent back, and its run finishes with what it said, a choice
//! with its line of why as its content, its calls made, its questions kept as versions of their own and the work held
//! at the cell for the owner's answer to one it waits for; and one with faults in it is sent back at once, naming each
//! of them once and nothing else (principle `report-all-at-once`). Each return is read as the agents' rounds read it
//! and handed to the engine's loop, which checks it against the records, so that what the reading finds and what the
//! run's check finds are seen together, as an agent is told them.

use decide::{Outsider, Pauser, RunId, Write, Written};
use engine::{Effect, Event, handle};
use work::{Given, Spent, Time, Work};

use super::*;

/// How many returns are drawn of each kind.
const DRAWS: usize = 400;

/// A small random number generator, the same draws in every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// A return drawn, with what must come of it.
struct Drawn {
    r: Value,
    /// What the checks must find wrong with it, in any order: none where the form and its cell allow it.
    faults: Vec<Unmet>,
    /// Of a return with nothing wrong: what it dealt with, and each block it writes, in the order of the cell's
    /// outputs, with its content, its value and whether it is written with its meaning unchanged.
    dealt_with: Vec<BlockId>,
    writes: Vec<(BlockId, String, Option<String>, bool)>,
    /// How many calls it asks for.
    asks: usize,
    /// The names of the questions it asks, and whether one of them waits for the owner's answer.
    questions: Vec<&'static str>,
    waits: bool,
}

/// What `write` watches that runs its round: what people asked for, and its words where the owner spoke.
fn ran(spoken: bool) -> Vec<(&'static str, &'static str)> {
    let mut ran = vec![("request", "request")];
    if spoken {
        ran.push(("write_words", "write_words"));
    }
    ran
}

/// A return drawn from all the form allows; where `clean`, one the form and the cell allow.
fn draw(rng: &mut Rng, spoken: bool, clean: bool) -> Drawn {
    let mut faults: Vec<Unmet> = Vec::new();
    let mut r = Map::new();
    let (with_calls, with_outcome) = if clean {
        let calls = rng.chance(15);
        (calls, !calls)
    } else {
        match rng.below(20) {
            0 | 1 => (true, false),
            2 => (true, true),
            _ => (false, true),
        }
    };
    let mut asks = 0;
    if with_calls {
        let mut calls = Map::new();
        let n = if clean { 1 + rng.below(2) } else { rng.below(3) } as usize;
        if n > 0 || rng.chance(50) {
            calls.insert("query".into(), json!(vec![json!({"sql": "select 1"}); n]));
        }
        asks += n;
        if !clean && rng.chance(20) {
            calls.insert("browse".into(), json!([{"url": "x"}]));
            faults.push(Unmet::NotATool {
                name: "browse".to_string(),
            });
            asks += 1;
        }
        r.insert("tools".into(), Value::Object(calls));
    }
    let mut dealt_with: Vec<BlockId> = Vec::new();
    let mut writes = Vec::new();
    let mut handed: Vec<&str> = Vec::new();
    // Whether the return writes a block in a shape it takes, with a meaning of its own: the plan over its version before
    // unless it is named as unchanged, and the choice and the cell's own words, which have none before.
    let mut new_meaning = false;
    let mut waits = false;
    let mut misshapen = false;
    let mut asked: Vec<&'static str> = Vec::new();
    // Whether the return only answers the owner: it deals with the cell's words alone, writes nothing else of the cell's
    // and asks nothing, so that it owes nothing the cell must write (design document `data-and-context`, 35).
    let mut answers_alone = false;
    if with_outcome {
        let mut outcome = Map::new();
        let mut names: Vec<&str> = Vec::new();
        for (name, block) in ran(spoken) {
            if rng.chance(75) {
                names.push(name);
                dealt_with.push(block.into());
            }
        }
        let mut questions = Vec::new();
        if rng.chance(20) {
            waits = rng.chance(50);
            questions.push(
                json!({"name": "which", "waits": waits, "recommends": 1, "ask": "Which name?",
                "options": [{"does": "the first name", "follows": "a warmer greeting"}]}),
            );
        }
        if !questions.is_empty() {
            asked.push("which");
        }
        if !clean {
            let option = json!([{"does": "blue", "follows": "a calm page"}]);
            if rng.chance(5) {
                // A question is withdrawn only where one of the cell's of its name stands.
                questions.push(json!({"name": "old", "withdrawn": "The request settles it."}));
                faults.push(Unmet::NoSuchQuestion {
                    name: "old".to_string(),
                });
            }
            if rng.chance(5) {
                let twice = json!({"name": "twice", "waits": false, "recommends": 1, "ask": "Which colour?",
                    "options": option});
                questions.extend([twice.clone(), twice]);
                faults.push(Unmet::QuestionTwice {
                    name: "twice".to_string(),
                });
            }
            if rng.chance(5) {
                questions.push(
                    json!({"name": "none", "waits": false, "recommends": 0, "ask": "Which colour?",
                    "options": option}),
                );
                faults.push(Unmet::NotAnOption {
                    name: "none".to_string(),
                });
            }
        }
        if clean && dealt_with.is_empty() && !waits {
            names.push("request");
            dealt_with.push("request".into());
        }
        if !clean && rng.chance(10) {
            names.push("on_nothing");
            faults.push(Unmet::NotWatched {
                name: "on_nothing".to_string(),
            });
        }
        // A name the cell is given that did not run its round, and a name given twice, change nothing: neither is
        // sent back, and what the run finishes with names each block that ran the round once.
        if !spoken && rng.chance(10) {
            names.push("write_words");
        }
        let first = ran(spoken).into_iter().find(|(name, _)| names.contains(name));
        if let Some((name, _)) = first
            && rng.chance(8)
        {
            names.push(name);
        }
        outcome.insert("dealt_with".into(), json!(names));
        let mut outputs = Map::new();
        let mut unchanged: Vec<&str> = Vec::new();
        // The plan, a block that is no choice.
        match rng.below(100) {
            0..55 => {
                outputs.insert("plan".into(), json!("Greet by name."));
                handed.push("plan");
                let same = rng.chance(30);
                if same {
                    unchanged.push("plan");
                }
                new_meaning |= !same;
                writes.push(("plan".into(), "Greet by name.".to_string(), None, same));
            }
            55..65 if !clean => {
                outputs.insert("plan".into(), json!({"value": "yes", "why": "It is."}));
                handed.push("plan");
                new_meaning = true;
                faults.push(Unmet::NotAChoice { block: "plan".into() });
            }
            65..70 if !clean => {
                outputs.insert("plan".into(), json!(3));
                faults.push(Unmet::NotAChoice { block: "plan".into() });
            }
            _ => {}
        }
        // The choice, which the cell hands in every time.
        let n = rng.below(100);
        if n < 60 || (clean && !waits) {
            let value = if rng.chance(50) { "yes" } else { "no" };
            outputs.insert("ok".into(), json!({"value": value, "why": "It says how."}));
            handed.push("ok");
            new_meaning = true;
            writes.push(("ok".into(), "It says how.".to_string(), Some(value.to_string()), false));
            if !clean && rng.chance(15) {
                // A block is unchanged in meaning only over a version before it, and the choice has none yet.
                unchanged.push("ok");
                faults.push(Unmet::UnchangedFirst { block: "ok".into() });
            }
        } else if !clean {
            match n {
                60..70 => {
                    outputs.insert("ok".into(), json!("yes"));
                    handed.push("ok");
                    new_meaning = true;
                    faults.push(Unmet::NoValue { block: "ok".into() });
                }
                70..80 => {
                    outputs.insert("ok".into(), json!({"value": "maybe", "why": "Unsure."}));
                    handed.push("ok");
                    new_meaning = true;
                    faults.push(Unmet::NotAValue {
                        block: "ok".into(),
                        value: "maybe".to_string(),
                    });
                }
                80..85 => {
                    // Written in a shape it does not take, it is said to be wrong once, for its shape.
                    outputs.insert("ok".into(), json!({"value": "yes"}));
                    misshapen = true;
                    faults.push(Unmet::NoValue { block: "ok".into() });
                }
                _ => {}
            }
        }
        if !clean && rng.chance(5) {
            outputs.insert("nowhere".into(), json!("x"));
            faults.push(Unmet::NotAnOutput {
                block: "nowhere".into(),
            });
        }
        if !clean && rng.chance(8) {
            unchanged.push("ghost");
            faults.push(Unmet::UnchangedNotWritten { block: "ghost".into() });
        }
        // A block the cell writes, named as written with its meaning unchanged and not written, changes nothing.
        if !outputs.contains_key("plan") && rng.chance(8) {
            unchanged.push("plan");
        }
        // A cell's answer to the owner is a block it writes, its own words, which its run makes its answer in the words
        // of their file as it finishes. A return that deals with the owner's words answers them there; the words that
        // did not run the round are not dealt with.
        let speaks = dealt_with.contains(&BlockId::from("write_words"));
        if (speaks && (clean || rng.chance(80))) || rng.chance(20) {
            outputs.insert("write_words".into(), json!("By first name."));
            new_meaning = true;
            writes.push((
                "write_words".into(),
                "An agent:\n\nBy first name.".to_string(),
                None,
                false,
            ));
        } else if speaks {
            faults.push(Unmet::NotAnswered {
                name: "write_words".to_string(),
            });
        }
        answers_alone = dealt_with == [BlockId::from("write_words")] && handed.is_empty() && questions.is_empty();
        // The work's questions are a block it writes, which the engine keeps as questions of their own.
        if !questions.is_empty() {
            outputs.insert("write_questions".into(), Value::Array(questions));
        }
        outcome.insert("outputs".into(), Value::Object(outputs));
        if !unchanged.is_empty() {
            outcome.insert("meaning_unchanged".into(), json!(unchanged));
        }
        if rng.chance(20) {
            outcome.insert("observations".into(), json!(["The greeting has no test."]));
        }
        r.insert("outcome".into(), Value::Object(outcome));
    }
    // A return is of one kind, never both, whatever each holds.
    if with_calls && with_outcome {
        faults.push(Unmet::AsksAndWorks);
    }
    // What the run's check finds beside, from the records: a return that deals with nothing is sent back only where it
    // writes a version that gives its block a meaning; one that writes nothing new is taken.
    if asks == 0 && dealt_with.is_empty() && !waits && new_meaning {
        faults.push(Unmet::DealtWithNothing);
    }
    if asks == 0 && !waits && !handed.contains(&"ok") && !misshapen && !answers_alone {
        faults.push(Unmet::NotHandedIn { block: "ok".into() });
    }
    Drawn {
        r: Value::Object(r),
        faults,
        dealt_with,
        writes,
        asks,
        questions: asked,
        waits,
    }
}

/// A work of the small flow whose cell `write` is entered, run by what people asked for and, where `spoken`, by the
/// owner's words: they are written while the work is paused, so that both run its first run. Gives the work and the
/// run.
fn entered(flow: &Compiled, spoken: bool) -> (Work, RunId) {
    let mut work = Work::default();
    let written = |block: &str| Event::Wrote {
        block: block.into(),
        by: Outsider::Person,
        content: "Greet the user.".to_string(),
        matters: true,
        value: None,
    };
    let mut effects = Vec::new();
    for event in [
        Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
        written("request"),
    ] {
        effects.extend(handle(flow, &mut work, Time(0).into(), event).expect("the loop takes it"));
    }
    // The plan has a version before the run, which a return may leave unchanged in meaning; the choice has none.
    let at = work.tick();
    work.records.push_written(Written {
        block: "plan".into(),
        by: Outsider::Outside,
        matters: true,
        value: None,
        said_to: None,
        empty: false,
        at,
    });
    if spoken {
        // The owner's words, as the engine writes them as the owner speaks to the cell: a version of its words.
        let at = work.tick();
        work.records.push_written(Written {
            block: "write_words".into(),
            by: Outsider::Outside,
            matters: true,
            value: None,
            said_to: None,
            empty: false,
            at,
        });
    }
    effects.extend(handle(flow, &mut work, Time(0).into(), Event::Resumed).expect("the loop takes it"));
    let run = (effects.iter())
        .find_map(|e| match e {
            Effect::Round { run, number: 1, .. } => Some(*run),
            _ => None,
        })
        .expect("the cell is entered");
    (work, run)
}

/// What comes of a return drawn: it is read against the cell, by the words beside the flows, and the loop takes it.
fn returned(flow: &Compiled, words: &flow::agents::Agents, work: &mut Work, run: RunId, drawn: &Drawn) -> Vec<Effect> {
    let reading =
        came(&drawn.r, flow, cell(flow), words).unwrap_or_else(|why| panic!("{} is not read: {why}", drawn.r));
    let came = reading.came;
    let event = Event::Returned {
        run,
        came,
        spent: Spent::NOTHING,
    };
    handle(flow, work, Time(0).into(), event).expect("the loop takes it")
}

/// Each thing, in words, in an order of their own.
fn sorted(unmet: &[Unmet]) -> Vec<String> {
    let mut words: Vec<String> = unmet.iter().map(|u| format!("{u:?}")).collect();
    words.sort();
    words
}

#[test]
fn a_return_the_form_and_its_cell_allow_is_never_sent_back_and_its_run_finishes_with_what_it_said() {
    let flow = flow();
    let words = beside();
    // The work as it is entered, made once without the owner's words and once with them: each draw begins from a copy.
    let begun = [entered(&flow, false), entered(&flow, true)];
    let mut rng = Rng(0x5EED_0001);
    for i in 0..DRAWS {
        let spoken = rng.chance(50);
        let drawn = draw(&mut rng, spoken, true);
        let (mut work, run) = begun[usize::from(spoken)].clone();
        let effects = returned(&flow, &words, &mut work, run, &drawn);
        let sent_back = effects
            .iter()
            .any(|e| matches!(e, Effect::Round { run: r, given: Given::SentBack(_), .. } if *r == run));
        assert!(!sent_back, "draw {i}: {} is sent back: {effects:?}", drawn.r);
        let finished = (work.records.finished.iter())
            .find(|f| f.run == run)
            .unwrap_or_else(|| panic!("draw {i}: the run of {} has not finished", drawn.r));
        assert_eq!(
            finished.dealt_with.as_ref(),
            Some(&drawn.dealt_with),
            "draw {i}: {}",
            drawn.r
        );
        let writes: Vec<Write> = (drawn.writes.iter())
            .map(|(block, _, value, unchanged)| Write {
                block: block.clone(),
                meaning_unchanged: *unchanged,
                empty: false,
                value: value.clone(),
            })
            .collect();
        assert_eq!(finished.writes, writes, "draw {i}: {}", drawn.r);
        for (block, content, ..) in &drawn.writes {
            assert_eq!(
                work.contents.get(&(block.clone(), finished.at)).map(|c| &**c),
                Some(content.as_str()),
                "draw {i}: {}",
                drawn.r
            );
        }
        let calls = effects
            .iter()
            .filter(|e| matches!(e, Effect::Halt { run: r, .. } if *r == run))
            .count();
        assert_eq!(calls, drawn.asks, "draw {i}: {}", drawn.r);
        // Its questions are versions of their own, of its cell, and no call: the work waits at the cell for the
        // owner's answer to one it waits for.
        let asked: Vec<&str> = (work.records.questions.iter())
            .filter(|q| q.run == run && q.cell.as_str() == "write" && !q.engine)
            .map(|q| q.name.as_str())
            .collect();
        assert_eq!(asked, drawn.questions, "draw {i}: {}", drawn.r);
        let decision = decide::decide(&flow.flow, &work.records);
        let held = matches!(&decision, decide::Decision::Wait { at, on }
            if at.as_str() == "write" && on.contains(&decide::Waited::Answer { question: "which".to_string() }));
        assert_eq!(held, drawn.waits, "draw {i}: {decision:?}");
    }
}

#[test]
fn a_return_with_faults_is_sent_back_at_once_naming_each_of_them_and_nothing_else() {
    let flow = flow();
    let words = beside();
    // The work as it is entered, made once without the owner's words and once with them: each draw begins from a copy.
    let begun = [entered(&flow, false), entered(&flow, true)];
    let mut rng = Rng(0x5EED_0002);
    let mut sent_back = 0;
    for i in 0..DRAWS {
        let spoken = rng.chance(50);
        let drawn = draw(&mut rng, spoken, false);
        let (mut work, run) = begun[usize::from(spoken)].clone();
        let effects = returned(&flow, &words, &mut work, run, &drawn);
        let unmet = effects.iter().find_map(|e| match e {
            Effect::Round {
                run: r,
                given: Given::SentBack(unmet),
                ..
            } if *r == run => Some(unmet.clone()),
            _ => None,
        });
        match unmet {
            Some(unmet) => {
                sent_back += 1;
                assert_eq!(sorted(&unmet), sorted(&drawn.faults), "draw {i}: {}", drawn.r);
                assert!(!work.records.finished.iter().any(|f| f.run == run), "draw {i}");
            }
            None => {
                assert!(
                    drawn.faults.is_empty(),
                    "draw {i}: {} is not sent back: {:?}",
                    drawn.r,
                    drawn.faults
                );
                assert!(work.records.finished.iter().any(|f| f.run == run), "draw {i}");
            }
        }
    }
    // Most of the returns drawn so have something wrong with them.
    assert!(sent_back > DRAWS / 2, "{sent_back} of {DRAWS} sent back");
}
