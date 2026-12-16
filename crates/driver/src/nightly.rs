//! What the nightly workflows of the projects (`[ci.nightly]` of a project's declaration) say of the main branch, worked
//! out from the readings the engine kept of them, and stored nowhere else (principle `state-from-records`).
//!
//! A project declares the workflows that run on main, every night on GitHub's schedule or every period its declaration
//! gives where the engine starts them, and check what is not worth checking before every merge. The engine reads each
//! one's latest runs on main (crate `carry`, module `nightly`), starts those the declaration says it starts, and keeps a
//! reading each time it differs from the one before ([`store::NightlyRead`]). Of a workflow of a project's declaration now, and of no
//! other, what is read from them is:
//!
//! - Whether main is red on it: where the latest reading that judged anything, passed or failed, is that the latest run
//!   that judged anything failed. It stays red until a later reading says the workflow passed, whatever else is read
//!   meanwhile, and however main has moved: only the next run of the workflow can say that what failed is mended. Since
//!   when it has been red is the end of the first failed run of the streak of failed readings no passed reading broke.
//! - What the engine cannot say of it, where the latest reading is no verdict: that the workflow has not run as it usually
//!   does, that it ran once and its pace is not known, or that GitHub could not be read for it, with why.

use std::collections::{BTreeMap, BTreeSet};

use store::{NightlyFound, NightlyRead, NightlyRun, NightlyState};
use work::Time;

/// What a reading says of why where it was kept with none, which a reading of its state is not. The architect's look and
/// the look of main both say it for a reading that is not due, so that the same gap has the same words.
pub const NO_REASON: &str = "the engine kept no reason";

/// A nightly workflow whose latest run that judged anything failed on main.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// The workflow, by its file's name.
    pub workflow: String,
    /// The run that failed: its address, the commit of main it ran on, and when it ended.
    pub run: NightlyRun,
    /// Why it failed, as far as the engine read it.
    pub found: Option<NightlyFound>,
    /// Since when it has been red: the end of the first failed run of the streak of failed readings.
    pub since: Time,
    /// The first failed run in this occurrence, identified by the reading that established it.
    pub occurrence: String,
}

/// What the engine cannot say of a nightly workflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// It has not run on main as it usually does, and why; and when it last ran, where it did.
    NotRun { why: String, last: Option<Time> },
    /// It ran once and passed: with one run there is no gap to tell by whether it runs as it usually does.
    CadenceUnknown,
    /// GitHub could not be read for it, and why; and whether the cause passes by itself, which the engine waits out.
    Unreadable { why: String, held: bool },
}

/// A nightly workflow of a project the engine cannot say as it is, since when its latest reading says so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unknown {
    pub project: String,
    pub workflow: String,
    pub reason: Reason,
    pub since: Time,
}

impl Unknown {
    /// Whether whoever plans the work is to be told: what the engine cannot say of a workflow that has not run as it
    /// usually does, and what GitHub refused, which no wait mends. That a workflow ran once so far, and what the engine
    /// waits out, only the System view says: nobody can do anything about it, and it goes by itself.
    pub fn is_for_the_planner(&self) -> bool {
        match &self.reason {
            Reason::NotRun { .. } => true,
            Reason::CadenceUnknown => false,
            Reason::Unreadable { held, .. } => !held,
        }
    }
}

/// The readings the driver holds, in the order they were kept, of the workflows each project declares now.
#[derive(Clone, Debug, Default)]
pub struct Nightly {
    /// The workflows each project's declaration names now, by its name; a project that is not in it, or names none,
    /// has none that is read.
    declared: BTreeMap<String, BTreeSet<String>>,
    /// Every reading kept, in the order they were kept.
    reads: Vec<NightlyRead>,
    /// How many times a reading was added or a project declared its workflows: what a reader that keeps what it worked
    /// out of them knows them by ([`Nightly::changes`]).
    changes: u64,
}

type DeclaredReads<'a> = (&'a str, &'a str, Vec<(usize, &'a NightlyRead)>);

impl Nightly {
    /// What the store kept: the readings, in the order they were kept. No project declares anything until it is told
    /// ([`Nightly::declare`]).
    pub fn new(reads: Vec<NightlyRead>) -> Nightly {
        Nightly {
            declared: BTreeMap::new(),
            reads,
            changes: 0,
        }
    }

    /// How many times a reading was added or a project declared its workflows since these were made: what is read
    /// from them is the same while this is.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Takes the workflows the project declares now, in place of what it declared before.
    pub fn declare(&mut self, project: &str, workflows: &[String]) {
        self.changes += 1;
        if workflows.is_empty() {
            self.declared.remove(project);
        } else {
            self.declared
                .insert(project.to_string(), workflows.iter().cloned().collect());
        }
    }

    /// The latest reading of the workflow of the project that was kept.
    pub fn latest(&self, project: &str, workflow: &str) -> Option<&NightlyRead> {
        (self.reads.iter())
            .rev()
            .find(|read| read.project == project && read.workflow == workflow)
    }

    /// Each workflow the project declares now, in the order of their names, with the latest reading kept of it: none
    /// where none was kept. A project that declares none has none.
    pub fn of_project(&self, project: &str) -> Vec<(&str, Option<&NightlyRead>)> {
        let Some(workflows) = self.declared.get(project) else {
            return Vec::new();
        };
        (workflows.iter())
            .map(|workflow| (workflow.as_str(), self.latest(project, workflow)))
            .collect()
    }

    /// Adds a reading that was kept.
    pub fn add(&mut self, read: NightlyRead) {
        self.changes += 1;
        self.reads.push(read);
    }

    /// The readings of the workflows of the projects as they are declared now, each workflow's in the order they were
    /// kept, the workflows in the order of their projects' names and their own.
    fn declared_reads(&self) -> Vec<DeclaredReads<'_>> {
        let mut found = Vec::new();
        for (project, workflows) in &self.declared {
            for workflow in workflows {
                let reads = self
                    .reads
                    .iter()
                    .enumerate()
                    .filter(|(_, read)| &read.project == project && &read.workflow == workflow)
                    .collect();
                found.push((project.as_str(), workflow.as_str(), reads));
            }
        }
        found
    }

    /// Each nightly workflow of each project that is red on main now, by the project's name, in the order of the
    /// projects' names and the workflows'.
    pub fn failed(&self) -> Vec<(String, Failure)> {
        let mut failed = Vec::new();
        for (project, workflow, reads) in self.declared_reads() {
            // What the workflow came to is its latest reading that judged anything; the others say what could not be
            // told, and neither mend nor break the red.
            let Some(&(mut first, last)) = reads
                .iter()
                .rev()
                .find(|(_, read)| matches!(read.state, NightlyState::Passed | NightlyState::Failed))
            else {
                continue;
            };
            let (NightlyState::Failed, Some(run)) = (last.state, last.run.as_ref()) else {
                continue;
            };
            // The streak of failed readings that no passed reading broke, back from the latest.
            let mut began = run.at;
            let mut first_run = run.id;
            for &(position, read) in reads.iter().rev() {
                match (read.state, read.run.as_ref()) {
                    (NightlyState::Passed, _) => break,
                    (NightlyState::Failed, Some(run)) => {
                        began = began.min(run.at);
                        first = position;
                        first_run = run.id;
                    }
                    _ => {}
                }
            }
            failed.push((
                project.to_string(),
                Failure {
                    workflow: workflow.to_string(),
                    run: run.clone(),
                    found: last.found.clone(),
                    since: began,
                    occurrence: work::digest(&format!("{project:?} nightly {workflow:?} {first_run} {first}")),
                },
            ));
        }
        failed
    }

    /// Each nightly workflow of each project whose latest reading is no verdict, in the order of the projects' names and
    /// the workflows'.
    pub fn unknown(&self) -> Vec<Unknown> {
        let mut unknown = Vec::new();
        for (project, workflow, reads) in self.declared_reads() {
            let Some((_, read)) = reads.last() else {
                continue;
            };
            let reason = match read.state {
                // Turned off by hand, and not yet due, are said by the look of main, not as a reading the engine cannot say.
                NightlyState::Passed | NightlyState::Failed | NightlyState::Off | NightlyState::NotDue => continue,
                NightlyState::NotRun => Reason::NotRun {
                    // default: a reading of this state is kept with its reason; one kept with none says that, and is
                    // not taken for an empty reason.
                    why: read.why.clone().unwrap_or_else(|| NO_REASON.to_string()),
                    last: read.run.as_ref().map(|run| run.at),
                },
                NightlyState::CadenceUnknown => Reason::CadenceUnknown,
                NightlyState::Unreadable => Reason::Unreadable {
                    // default: a reading of this state is kept with its reason; one kept with none says that, and is
                    // not taken for an empty reason.
                    why: read.why.clone().unwrap_or_else(|| NO_REASON.to_string()),
                    held: read.held,
                },
            };
            unknown.push(Unknown {
                project: project.to_string(),
                workflow: workflow.to_string(),
                reason,
                since: read.read_at,
            });
        }
        unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(project: &str, workflow: &str, at: u64, state: NightlyState) -> NightlyRead {
        NightlyRead {
            project: project.to_string(),
            workflow: workflow.to_string(),
            read_at: Time(at),
            state,
            run: None,
            why: None,
            held: false,
            found: None,
        }
    }

    fn with_run(mut read: NightlyRead, id: u64, ended: u64) -> NightlyRead {
        read.run = Some(NightlyRun {
            id,
            url: format!("https://github.example/runs/{id}"),
            commit: format!("{id:040x}"),
            at: Time(ended),
        });
        read
    }

    fn declared(reads: Vec<NightlyRead>) -> Nightly {
        let mut nightly = Nightly::new(reads);
        nightly.declare("p", &["nightly.yml".to_string()]);
        nightly
    }

    // The latest run that judged anything having failed is red, since the end of that run; a project that is not told what
    // it declares has none read, whatever the store holds of it.
    #[test]
    fn a_failed_run_is_red_since_its_end_and_only_for_a_workflow_the_project_declares() {
        let reads = vec![with_run(read("p", "nightly.yml", 500, NightlyState::Failed), 7, 400)];
        let failed = declared(reads.clone()).failed();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].0, "p");
        assert_eq!(failed[0].1.since, Time(400));
        assert_eq!(failed[0].1.run.id, 7);
        assert!(
            Nightly::new(reads.clone()).failed().is_empty(),
            "nothing is declared yet"
        );
        let mut dropped = declared(reads);
        dropped.declare("p", &["other.yml".to_string()]);
        assert!(
            dropped.failed().is_empty(),
            "the declaration no longer names the workflow"
        );
        dropped.declare("p", &[]);
        assert!(dropped.failed().is_empty());
    }

    // Each workflow a project declares is given with its latest reading, whatever it says, and one never read with
    // none; a workflow the project no longer declares, and another project's, are not given. Fails where a workflow
    // never read is left out, which would pass for one that has nothing to say.
    #[test]
    fn each_workflow_a_project_declares_is_given_with_its_latest_reading_and_none_where_it_has_none() {
        let mut nightly = Nightly::new(vec![
            with_run(read("p", "nightly.yml", 500, NightlyState::Failed), 7, 400),
            with_run(read("p", "nightly.yml", 900, NightlyState::Passed), 8, 800),
            read("p", "gone.yml", 900, NightlyState::NotRun),
            read("q", "nightly.yml", 900, NightlyState::NotRun),
        ]);
        nightly.declare("p", &["nightly.yml".to_string(), "bench.yml".to_string()]);
        let of = nightly.of_project("p");
        let said: Vec<(&str, Option<NightlyState>)> = of.iter().map(|(w, r)| (*w, r.map(|r| r.state))).collect();
        assert_eq!(said, [("bench.yml", None), ("nightly.yml", Some(NightlyState::Passed))]);
        assert!(nightly.of_project("q").is_empty(), "q declares nothing");
    }

    // A later reading that passed ends the red; one that failed again with another run goes on with the first failure's
    // time; a failure after a pass is a red of its own.
    #[test]
    fn a_pass_ends_the_red_and_a_failure_after_a_failure_goes_on_with_its_since() {
        let failed = |at, id, ended| with_run(read("p", "nightly.yml", at, NightlyState::Failed), id, ended);
        let passed = |at, id, ended| with_run(read("p", "nightly.yml", at, NightlyState::Passed), id, ended);
        let nightly = declared(vec![failed(500, 7, 400), failed(1500, 8, 1400)]);
        assert_eq!(nightly.failed()[0].1.since, Time(400));
        assert_eq!(nightly.failed()[0].1.run.id, 8);
        let nightly = declared(vec![failed(500, 7, 400), failed(1500, 8, 1400), passed(2500, 9, 2400)]);
        assert!(nightly.failed().is_empty());
        let nightly = declared(vec![failed(500, 7, 400), passed(1500, 8, 1400), failed(2500, 9, 2400)]);
        assert_eq!(
            nightly.failed()[0].1.since,
            Time(2400),
            "the pass between made it a red of its own"
        );
    }

    // A reading that is no verdict, the workflow late, its pace not known or GitHub not read, neither ends the red nor hides
    // it: the red stands until a run says it passed, and the reading is said beside it.
    #[test]
    fn a_reading_that_is_no_verdict_neither_mends_nor_hides_the_red_and_is_said_beside_it() {
        for state in [
            NightlyState::NotRun,
            NightlyState::CadenceUnknown,
            NightlyState::Unreadable,
        ] {
            let mut says = read("p", "nightly.yml", 2000, state);
            says.why = Some("HTTP 404".to_string());
            let nightly = declared(vec![
                with_run(read("p", "nightly.yml", 500, NightlyState::Failed), 7, 400),
                says,
            ]);
            assert_eq!(nightly.failed().len(), 1, "{state:?} neither ends nor hides the red");
            assert_eq!(nightly.failed()[0].1.since, Time(400), "{state:?}");
            let unknown = nightly.unknown();
            assert_eq!(unknown.len(), 1, "{state:?} is said beside it");
            assert_eq!(unknown[0].since, Time(2000), "{state:?}");
            assert_eq!(
                unknown[0].is_for_the_planner(),
                state != NightlyState::CadenceUnknown,
                "{state:?}: a workflow late and a refusal no wait mends are for whoever plans, one that ran once is not"
            );
        }
    }

    // Each of the readings that are no verdict is read as it was kept, and only a workflow that has not run and a
    // refusal are for whoever plans the work: a workflow that ran once and a fault GitHub passes by itself are not.
    #[test]
    fn what_the_engine_cannot_say_is_read_with_why_and_only_some_of_it_is_for_the_planner() {
        let mut not_run = read("p", "nightly.yml", 100, NightlyState::NotRun);
        not_run.why = Some("it never ran on main".to_string());
        let unknown = declared(vec![not_run]).unknown();
        assert_eq!(
            unknown[0].reason,
            Reason::NotRun {
                why: "it never ran on main".to_string(),
                last: None
            }
        );
        assert!(unknown[0].is_for_the_planner());
        let once = declared(vec![with_run(
            read("p", "nightly.yml", 100, NightlyState::CadenceUnknown),
            1,
            90,
        )])
        .unknown();
        assert_eq!(once[0].reason, Reason::CadenceUnknown);
        assert!(!once[0].is_for_the_planner());
        let mut held = read("p", "nightly.yml", 100, NightlyState::Unreadable);
        held.why = Some("HTTP 503".to_string());
        held.held = true;
        let held = declared(vec![held]).unknown();
        assert!(!held[0].is_for_the_planner(), "GitHub's own fault goes by itself");
        // A pass is nothing to say.
        let passed = declared(vec![with_run(
            read("p", "nightly.yml", 100, NightlyState::Passed),
            1,
            90,
        )]);
        assert!(passed.unknown().is_empty() && passed.failed().is_empty());
    }

    // A reading of a state that is always kept with its reason, kept with none, says that none was kept; it is not read
    // as an empty reason that the owner would take for no cause.
    #[test]
    fn a_reading_kept_with_no_reason_where_it_has_one_says_so_and_not_an_empty_reason() {
        let unreadable = declared(vec![read("p", "nightly.yml", 100, NightlyState::Unreadable)]).unknown();
        assert_eq!(
            unreadable[0].reason,
            Reason::Unreadable {
                why: "the engine kept no reason".to_string(),
                held: false
            }
        );
        let not_run = declared(vec![read("p", "nightly.yml", 100, NightlyState::NotRun)]).unknown();
        assert_eq!(
            not_run[0].reason,
            Reason::NotRun {
                why: "the engine kept no reason".to_string(),
                last: None
            }
        );
    }

    // A workflow the owner turned off, or one not yet due for its first run, is said by the look of main, and is neither
    // unknown nor red: no reading of either is one the engine cannot say, nor a failure.
    #[test]
    fn a_workflow_turned_off_or_not_yet_due_is_neither_unknown_nor_red() {
        let off = declared(vec![read("p", "nightly.yml", 100, NightlyState::Off)]);
        assert!(off.unknown().is_empty());
        assert!(off.failed().is_empty());
        let due = declared(vec![read("p", "nightly.yml", 100, NightlyState::NotDue)]);
        assert!(due.unknown().is_empty());
        assert!(due.failed().is_empty());
    }

    // A red a run left stays red when the workflow is turned off by hand after it. Nothing runs the workflow again to
    // make it green, so the red stays. The decision is
    // a-switched-off-nightly-workflow-keeps-the-red-and-has-a-line-in-the-main-state.
    #[test]
    fn a_red_left_before_a_workflow_is_turned_off_stays_red() {
        let failed = with_run(read("p", "nightly.yml", 100, NightlyState::Failed), 7, 90);
        let off = read("p", "nightly.yml", 200, NightlyState::Off);
        let nightly = declared(vec![failed, off]);
        assert_eq!(nightly.failed().len(), 1);
        assert!(nightly.unknown().is_empty());
    }
}
