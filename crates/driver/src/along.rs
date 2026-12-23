//! Where a round or a call the engine carries out stands as it goes, as what carries it out says: a tool or an act runs
//! as a CI run, at its link, or a tool waits for its turn on a machine. No record holds it: it is what the outside says
//! at a moment, kept only in memory while the round or the call is under way, and said again by what carries it out
//! once it is given again after a stop.

use decide::{HaltId, Records, RunId};
use store::WorkNumber;

use crate::history::{Line, Lines};
use crate::judged::Against;

/// The runner a CI run waits for and since when its jobs have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    /// The label of the runner.
    pub runner: String,
    /// The time, in milliseconds since 1970, at which GitHub created the oldest job of the run that has not started: the
    /// start of the wait that a job's own wait for a runner, which the history of a machine's waits is made of, is
    /// counted from. None where the host did not say, as where the run has no job listed yet or none has a creation
    /// time: the engine does not know from when it has waited, and does not take the time it first said so for it.
    pub since: Option<u64>,
}

/// The measurement that has the turn on a machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnHeld {
    pub work: WorkNumber,
    /// The request that asked for it, as `timed` keeps it: it tells a work's calls apart.
    pub asking: String,
    pub measure: String,
    /// When it took the turn, in milliseconds since 1970; none where the engine did not see it taken.
    pub began: Option<u64>,
    /// The `too_long` the project declares for the measurement, in milliseconds.
    pub too_long_ms: u64,
}

/// Where a round or a call stands as it goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Along {
    /// It runs as the CI run at this link; where the run, or the jobs of it, wait for a runner, the runner they wait
    /// for ([`Queued`]).
    Runs { at: String, queued_for: Option<Queued> },
    /// It waits for its turn on the machine of this runner's label, on which one measurement runs at a time, since this
    /// time, in milliseconds since 1970: behind the measurement that has the turn, where the engine's turns know one,
    /// and else behind a run on the machine they do not know, as one asked for before the engine started again.
    WaitsForMachine {
        machine: String,
        since: u64,
        behind: Option<TurnHeld>,
    },
    /// A call of `run_tests` waits until its work goes on: one kept before it was handed out, or a measurement between
    /// slices, with no slice running.
    WaitingForResume,
    /// An agent's round: what its calls to the model have come to so far.
    Going(Going),
}

/// A measure of a round under way, with the line the round is judged by where its history gives one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    pub value: f64,
    pub line: Option<Line>,
}

impl Figure {
    /// Whether the measure is past its line: none where there is no line. Judged as [`Against::past`] judges it.
    pub fn past(&self) -> bool {
        self.line.is_some_and(|line| {
            Against {
                value: self.value,
                line,
            }
            .past()
        })
    }
}

/// What the calls of an agent's round to the model have come to so far, each measure none before a call tells it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Going {
    /// The whole prompt of the latest call, in tokens.
    pub context: Option<u64>,
    /// What the calls cost, in millionths of a dollar, priced from the calls, against the line of rounds on its model;
    /// none where what some of them cost is not known, no report of their model pricing them.
    pub cost: Option<Figure>,
    /// The error the round's program reported and has not gone on from, as one it retries by itself.
    pub reported: Option<Reported>,
}

/// An error the program of a round under way reported.
#[derive(Clone, Debug, PartialEq)]
pub struct Reported {
    /// The last message of it, as the program gave it.
    pub message: String,
    /// When the program first reported an error since it last went on, in milliseconds since 1970.
    pub since: u64,
}

impl Going {
    /// What `calls` calls to the model came to: the latest's whole prompt, and what they cost, none where that is not
    /// known, against the line of the round's lines. None where no call was made.
    pub fn of(lines: &Lines, calls: u32, context: Option<u64>, usd_micros: Option<u64>) -> Going {
        if calls == 0 {
            return Going::default();
        }
        Going {
            context,
            cost: usd_micros.map(|usd| Figure {
                value: usd as f64,
                line: lines.cost,
            }),
            reported: None,
        }
    }
}

/// What a carrier says where it stands of: a round of a run, by its number in the run, or a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Under {
    Round { run: RunId, round: usize },
    Call(HaltId),
}

impl Under {
    /// Whether it is under way by the work's records: the round began and has not ended, or the call was made and has
    /// no result.
    pub fn under_way(&self, records: &Records) -> bool {
        match *self {
            Under::Round { run, round } => {
                let (began, ended) = records.rounds_of(run);
                began >= round && ended < round
            }
            Under::Call(call) => {
                records.halted.iter().any(|c| c.halt == call) && !records.done.iter().any(|d| d.halt == call)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Scope;

    fn line(value: f64) -> Line {
        Line {
            value,
            samples: 12,
            scope: Scope::Cell,
        }
    }

    fn lines(cost: f64) -> Lines {
        Lines {
            cost: Some(line(cost)),
            ..Lines::default()
        }
    }

    // Three calls, the last of a prompt of 12k: the context is that prompt, and what they cost is judged against its
    // line, past it only above it.
    #[test]
    fn calls_tell_the_last_prompt_and_what_they_cost_against_its_line() {
        let past = |line: f64| {
            let going = Going::of(&lines(line), 3, Some(12_000), Some(250_000));
            assert_eq!(going.context, Some(12_000));
            let cost = going.cost.expect("cost");
            assert_eq!((cost.value, cost.line.map(|l| l.value)), (250_000.0, Some(line)));
            cost.past()
        };
        assert!(!past(400_000.0), "within its line");
        assert!(!past(250_000.0), "at its line is not past it");
        assert!(past(200_000.0), "above its line");
    }

    #[test]
    fn no_call_tells_nothing() {
        assert_eq!(Going::of(&lines(400_000.0), 0, None, Some(0)), Going::default());
    }

    // What the calls cost is none where some of it is not known, no report of their model pricing them: never nothing.
    #[test]
    fn a_cost_not_known_is_none() {
        let going = Going::of(&lines(400_000.0), 3, Some(12_000), None);
        assert_eq!(going.cost, None);
        assert!(going.context.is_some(), "what is known is told");
    }

    // A line the history is too short to give is none, and its figure is never past.
    #[test]
    fn a_figure_with_no_line_is_not_past() {
        let going = Going::of(&Lines::default(), 3, Some(12_000), Some(250_000));
        let cost = going.cost.expect("a value");
        assert!(cost.line.is_none());
        assert!(!cost.past());
    }
}
