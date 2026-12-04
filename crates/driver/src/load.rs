//! What the load of a machine the projects' CI runs on says, worked out from what the engine's own waits say of it and
//! from the jobs and stretches it kept, by the history of the machine itself (principle `judged-by-own-history`), and
//! kept nowhere beside them (principle `state-from-records`): a machine is the runner label the projects declare, one
//! name for one machine however many projects share it.
//!
//! - A run that waits for a runner of the machine, longer than the jobs of the machine's earlier runs waited
//!   ([`queue_waits`], [`over_line`]).
//! - A stretch in which measurements held the machine, or waited for the turn on it, longer than the machine's earlier
//!   stretches ([`Loads::stretches`]). A measurement takes a machine alone, so a run of another workflow that a
//!   measurement has kept waiting is in the machine's gate, which GitHub does not list as queued: only the stretch tells
//!   it.
//!
//! The engine sees the turns it gives measurements and the runs it waits for, and nothing else of a machine; what it
//! does not see is not said to be idle. Nothing is judged where the history has fewer values than
//! [`crate::history::HISTORY_SAMPLES`].

use std::collections::{BTreeMap, BTreeSet};

use flow::agents::{ObservedWords, fill};
use store::{MachineHold, WorkNumber};
use work::Time;
use work::timed::Reading;

use crate::history::{HISTORY_SAMPLES, line};

/// How seldom a machine is judged, in milliseconds: the waits report at every poll, and what is judged needs no more
/// than a look in half a minute.
pub const JUDGED_EVERY: u64 = 30_000;

/// How many of a machine's runners the engine listed were online and how many of those were busy, as GitHub's list said
/// it, of the runners that carry the machine's label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunnersSeen {
    pub online: usize,
    pub busy: usize,
}

/// What a wait says of a machine, at the moment it says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// It is still waiting for a run on the machine, which judging the machine's load is asked again for.
    Beat,
    /// The engine listed the machine's runners now.
    Runners(RunnersSeen),
    /// A measurement of the work holds the turn on the machine, the measurement of this name; or, with none, no longer
    /// does.
    Holds(Option<String>),
    /// A run of the work waits in the machine's gate behind a measurement that holds the turn, which GitHub does not list
    /// as queued; or, with `false`, no longer does.
    Behind(bool),
    /// A measurement of the work, which holds the turn, found a run of a measurement on the machine that the engine's
    /// turns do not know, as one asked for before the engine started again or started by a person: the stretch it is in
    /// did not begin with the engine's own turns.
    Foreign,
}

/// A stretch of measurements holding a machine that is under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stretch {
    began: Time,
    /// Whether it began with a measurement run the engine's turns did not know, so that when it began is not known.
    unseen: bool,
}

/// What the engine keeps in memory of the machines: when each was last judged, what its runners last said, whose
/// measurement holds each, the stretch of holding under way, and the stretches it saw before. What the outside says at
/// a moment, lost in a stop, and no record decides anything of it but the stretches kept ([`MachineHold`]).
#[derive(Debug, Default)]
pub struct Loads {
    runners: BTreeMap<String, (Time, RunnersSeen)>,
    holders: BTreeMap<(String, WorkNumber), (Time, String)>,
    /// The runs of a work that wait in a machine's gate behind a measurement.
    behind: BTreeSet<(String, WorkNumber)>,
    stretches: BTreeMap<String, Stretch>,
    /// The machines where a measurement found a run the engine's turns do not know, until their stretch ends.
    foreign: BTreeSet<String>,
    judged: BTreeMap<String, Time>,
    holds: Vec<MachineHold>,
}

impl Loads {
    /// The stretches the store kept.
    pub fn new(holds: Vec<MachineHold>) -> Loads {
        Loads {
            holds,
            ..Loads::default()
        }
    }

    /// Takes what a wait of the work says of the machine at this time.
    pub fn seen(&mut self, now: Time, machine: &str, work: WorkNumber, seen: Seen) {
        match seen {
            Seen::Beat => {}
            Seen::Runners(runners) => {
                self.runners.insert(machine.to_string(), (now, runners));
            }
            Seen::Holds(Some(name)) => {
                self.holders.insert((machine.to_string(), work), (now, name));
            }
            Seen::Holds(None) => {
                self.holders.remove(&(machine.to_string(), work));
            }
            Seen::Behind(true) => {
                self.behind.insert((machine.to_string(), work));
            }
            Seen::Behind(false) => {
                self.behind.remove(&(machine.to_string(), work));
            }
            Seen::Foreign => {
                self.foreign.insert(machine.to_string());
            }
        }
    }

    /// The machines where a measurement holds the turn.
    fn holding(&self) -> BTreeSet<&str> {
        self.holders.keys().map(|(machine, _)| machine.as_str()).collect()
    }

    /// The machines where a measurement holds the turn.
    pub fn holders_machines(&self) -> Vec<String> {
        self.holding().into_iter().map(str::to_string).collect()
    }

    /// Who holds the turn on the machine, each with since when and the measurement, the earliest first.
    pub fn holders_of(&self, machine: &str) -> Vec<(WorkNumber, Time, &str)> {
        let mut holders: Vec<(WorkNumber, Time, &str)> = (self.holders.iter())
            .filter(|((on, _), _)| on == machine)
            .map(|((_, work), (since, name))| (*work, *since, name.as_str()))
            .collect();
        holders.sort_by_key(|(work, since, _)| (*since, *work));
        holders
    }

    /// Takes the stretches as they stand at this time: where a measurement holds a machine or waits for its turn
    /// (`waiting` names the machines where one waits), a stretch is under way, begun now where none was; one in which a
    /// measurement found a run the engine's turns do not know ([`Seen::Foreign`]) began at a time not known. A stretch
    /// under way that nothing holds or waits for has ended: gives each that ended and began where the engine saw it
    /// begin, which are kept ([`MachineHold`]) and are the history of the next.
    pub fn stretches(&mut self, now: Time, waiting: &BTreeSet<String>) -> Vec<MachineHold> {
        let present: BTreeSet<String> = (self.holding().into_iter().map(str::to_string))
            .chain(waiting.iter().cloned())
            .collect();
        for machine in &present {
            let stretch = self.stretches.entry(machine.clone()).or_insert(Stretch {
                began: now,
                unseen: false,
            });
            stretch.unseen |= self.foreign.contains(machine);
        }
        let over: Vec<String> = (self.stretches.keys())
            .filter(|machine| !present.contains(*machine))
            .cloned()
            .collect();
        let mut ended = Vec::new();
        for machine in over {
            self.foreign.remove(&machine);
            if let Some(stretch) = self.stretches.remove(&machine)
                && !stretch.unseen
            {
                ended.push(MachineHold {
                    machine,
                    began: stretch.began,
                    ended: now,
                });
            }
        }
        self.holds.extend(ended.iter().cloned());
        ended
    }

    /// The works whose runs wait in the machine's gate behind a measurement.
    pub fn behind_of(&self, machine: &str) -> Vec<WorkNumber> {
        (self.behind.iter())
            .filter(|(on, _)| on == machine)
            .map(|(_, work)| *work)
            .collect()
    }

    /// The stretch under way on the machine and since when, where the engine saw it begin.
    pub fn stretch_of(&self, machine: &str) -> Option<Time> {
        self.stretches
            .get(machine)
            .filter(|stretch| !stretch.unseen)
            .map(|stretch| stretch.began)
    }

    /// The lengths, in milliseconds, of the stretches the engine saw on the machine, which a stretch under way is
    /// judged by.
    pub fn hold_history(&self, machine: &str) -> Vec<f64> {
        (self.holds.iter())
            .filter(|hold| hold.machine == machine)
            .map(|hold| hold.ended.0.saturating_sub(hold.began.0) as f64)
            .collect()
    }

    /// What its runners last said, and when.
    pub fn runners_of(&self, machine: &str) -> Option<(Time, RunnersSeen)> {
        self.runners.get(machine).copied()
    }

    /// Whether the machine is to be judged at this time: it was not judged in the last [`JUDGED_EVERY`] milliseconds.
    /// Said once for each time it is judged.
    pub fn due(&mut self, now: Time, machine: &str) -> bool {
        if let Some(last) = self.judged.get(machine)
            && now.0.saturating_sub(last.0) < JUDGED_EVERY
        {
            return false;
        }
        self.judged.insert(machine.to_string(), now);
        true
    }
}

/// How long each job of the readings that ran on the machine waited for a runner, in milliseconds: the history a run
/// waiting for a runner of the machine is judged by.
pub fn queue_waits<'a>(readings: impl Iterator<Item = &'a Reading>, machine: &str) -> Vec<f64> {
    readings
        .flat_map(|reading| reading.jobs.iter())
        .filter(|job| job.machine.as_deref() == Some(machine))
        .filter_map(|job| job.queued_millis)
        .map(|millis| millis as f64)
        .collect()
}

/// The line of the history, in milliseconds, where the value is past it; none where it is not, and where the history is
/// too short to give a line.
pub fn over_line(value: u64, history: &[f64]) -> Option<f64> {
    if history.len() < HISTORY_SAMPLES {
        return None;
    }
    line(history).filter(|line| value as f64 > *line)
}

/// A time of milliseconds as the words of an observation say it: seconds under two minutes, and minutes after.
pub fn span(millis: u64) -> String {
    match millis / 1000 {
        seconds if seconds < 120 => format!("{seconds} s"),
        seconds => format!("{} min", seconds / 60),
    }
}

/// The works as a list of words: `W3, W7`.
fn works_of(works: impl IntoIterator<Item = WorkNumber>) -> String {
    let named: Vec<String> = works.into_iter().map(|work| work.to_string()).collect();
    match named.is_empty() {
        true => "none".to_string(),
        false => named.join(", "),
    }
}

/// What the engine last heard of the machine's runners, as words: how many of those online were busy and how long ago it
/// listed them, or that it listed none, so that an unlisted set is never taken for runners that are idle.
pub fn runners_said(words: &ObservedWords, now: Time, seen: Option<(Time, RunnersSeen)>) -> String {
    match seen {
        Some((at, runners)) => fill(
            &words.load_runners,
            &[
                ("busy", runners.busy.to_string().as_str()),
                ("online", runners.online.to_string().as_str()),
                ("ago", span(now.0.saturating_sub(at.0)).as_str()),
            ],
        ),
        None => words.load_runners_unlisted.clone(),
    }
}

/// Runs that waited for a runner of a machine longer than the machine's jobs usually do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queue {
    pub machine: String,
    /// Each work whose run waits for a runner of the machine, with how long, in milliseconds, the longest first.
    pub waiting: Vec<(WorkNumber, u64)>,
    /// The line of the machine's history that the longest wait is past, in milliseconds, whole.
    pub line: u64,
}

/// What the engine says to the architect of runs that wait too long for a runner, as the title and the text of an
/// observation, in the words of the flow; nothing where no run waits.
pub fn say_queue(
    words: &ObservedWords,
    now: Time,
    runners: Option<(Time, RunnersSeen)>,
    queue: &Queue,
) -> Option<(String, String)> {
    let (work, longest) = queue.waiting.first().copied()?;
    let runs = queue.waiting.len().to_string();
    let works = works_of(queue.waiting.iter().map(|(work, _)| *work));
    let (oldest_work, oldest, line) = (work.to_string(), span(longest), span(queue.line));
    let runners = runners_said(words, now, runners);
    let slots = [
        ("machine", queue.machine.as_str()),
        ("runs", runs.as_str()),
        ("works", works.as_str()),
        ("oldest_work", oldest_work.as_str()),
        ("oldest", oldest.as_str()),
        ("line", line.as_str()),
        ("runners", runners.as_str()),
    ];
    Some((fill(&words.queue_title, &slots), fill(&words.queue_text, &slots)))
}

/// A machine that measurements have held for longer than its earlier stretches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    pub machine: String,
    pub began: Time,
    /// Whose measurement holds the turn, each with the measurement and since when.
    pub holding: Vec<(WorkNumber, Time, String)>,
    /// Whose measurement waits for the turn, in the order they came.
    pub waiting: Vec<WorkNumber>,
    /// Whose runs wait in the machine's gate behind the measurement that holds the turn.
    pub behind: Vec<WorkNumber>,
    /// The line of the machine's earlier stretches that this one is past, in milliseconds, whole.
    pub line: u64,
}

/// What the engine says to the architect of a machine measurements have held too long, in the words of the flow.
pub fn say_hold(
    words: &ObservedWords,
    now: Time,
    runners: Option<(Time, RunnersSeen)>,
    hold: &Hold,
) -> (String, String) {
    let held = span(now.0.saturating_sub(hold.began.0));
    let line = span(hold.line);
    let holding = match hold.holding.is_empty() {
        true => "none".to_string(),
        false => (hold.holding.iter())
            .map(|(work, since, name)| {
                format!(
                    "the measurement {name} of {work}, for {}",
                    span(now.0.saturating_sub(since.0))
                )
            })
            .collect::<Vec<_>>()
            .join("; "),
    };
    let waiting = works_of(hold.waiting.iter().copied());
    let behind = works_of(hold.behind.iter().copied());
    let runners = runners_said(words, now, runners);
    let slots = [
        ("machine", hold.machine.as_str()),
        ("held", held.as_str()),
        ("line", line.as_str()),
        ("holding", holding.as_str()),
        ("waiting", waiting.as_str()),
        ("behind", behind.as_str()),
        ("runners", runners.as_str()),
    ];
    (fill(&words.hold_title, &slots), fill(&words.hold_text, &slots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use work::timed::{Job, Source};

    fn job(machine: Option<&str>, queued: Option<u64>) -> Job {
        Job {
            name: "test".to_string(),
            millis: Some(1_000),
            queued_millis: queued,
            passed: Some(true),
            named_check: false,
            machine: machine.map(str::to_string),
            runner: None,
            created_at: None,
        }
    }

    fn reading(jobs: Vec<Job>) -> Reading {
        Reading {
            asking: "call/1".to_string(),
            source: Source::Fast,
            commit: "c".to_string(),
            workflow: "fast.yml".to_string(),
            again: 0,
            base: None,
            steps: Vec::new(),
            jobs,
            tests: Vec::new(),
        }
    }

    fn words() -> ObservedWords {
        ObservedWords {
            queue_title: "Queue on {machine}".to_string(),
            queue_text: "{runs} runs ({works}) wait; {oldest_work} {oldest} past {line}. {runners}".to_string(),
            hold_title: "Hold on {machine}".to_string(),
            hold_text: "held {held} past {line}; holding {holding}; waiting {waiting}; behind {behind}. {runners}"
                .to_string(),
            load_runners: "{busy} of {online} busy {ago} ago".to_string(),
            load_runners_unlisted: "runners not listed".to_string(),
            ..ObservedWords::default()
        }
    }

    fn some(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    // The waits of one machine's jobs are the history of that machine alone: a job of another machine, of none known, and
    // one no runner took has no place in it.
    #[test]
    fn the_history_of_a_machine_holds_only_the_waits_of_the_jobs_that_ran_on_it() {
        let readings = [reading(vec![
            job(Some("14900k"), Some(4_000)),
            job(Some("github"), Some(9_000)),
            job(None, Some(7_000)),
            job(Some("14900k"), None),
            job(Some("14900k"), Some(2_000)),
        ])];
        assert_eq!(queue_waits(readings.iter(), "14900k"), [4_000.0, 2_000.0]);
        assert_eq!(queue_waits(readings.iter(), "github"), [9_000.0]);
        assert!(queue_waits(readings.iter(), "other").is_empty());
    }

    // A value is past the line only where the history is long enough to draw one, and it is past it only where it is above:
    // a history of nineteen values of one second gives a line of one second.
    #[test]
    fn a_wait_is_past_the_line_of_a_history_that_is_long_enough_and_not_otherwise() {
        let short = vec![1_000.0; HISTORY_SAMPLES - 1];
        assert_eq!(over_line(60_000, &short), None, "too few values draw no line");
        let enough = vec![1_000.0; HISTORY_SAMPLES];
        assert_eq!(over_line(60_000, &enough), Some(1_000.0));
        assert_eq!(over_line(1_000, &enough), None, "at the line is not past it");
        assert_eq!(over_line(500, &enough), None);
    }

    // A stretch begins where a measurement holds the turn or waits for it, and ends where none does; a stretch the engine
    // saw is kept with when it began and ended, and one that began with a run the engine's turns did not know is not.
    #[test]
    fn a_stretch_is_kept_only_where_the_engine_saw_it_begin_and_end() {
        let mut loads = Loads::new(Vec::new());
        let none = BTreeSet::new();
        loads.seen(
            Time(1_000),
            "m",
            WorkNumber(1),
            Seen::Holds(Some("rust-build".to_string())),
        );
        assert!(loads.stretches(Time(1_000), &none).is_empty());
        assert_eq!(loads.stretch_of("m"), Some(Time(1_000)));
        // Another measurement waits as the first lets go: the stretch goes on.
        loads.seen(Time(5_000), "m", WorkNumber(1), Seen::Holds(None));
        assert!(loads.stretches(Time(5_000), &some(&["m"])).is_empty());
        assert_eq!(loads.stretch_of("m"), Some(Time(1_000)), "back to back is one stretch");
        loads.seen(
            Time(5_100),
            "m",
            WorkNumber(2),
            Seen::Holds(Some("rust-build".to_string())),
        );
        loads.seen(Time(9_000), "m", WorkNumber(2), Seen::Holds(None));
        let ended = loads.stretches(Time(9_000), &none);
        assert_eq!(
            ended,
            [MachineHold {
                machine: "m".to_string(),
                began: Time(1_000),
                ended: Time(9_000)
            }]
        );
        assert_eq!(loads.hold_history("m"), [8_000.0]);
        assert_eq!(loads.stretch_of("m"), None);
        // A stretch whose holder waits for a measurement run the turns did not know began at a time not known.
        loads.seen(
            Time(20_000),
            "m",
            WorkNumber(3),
            Seen::Holds(Some("rust-build".to_string())),
        );
        loads.seen(Time(20_000), "m", WorkNumber(3), Seen::Foreign);
        loads.stretches(Time(20_000), &none);
        assert_eq!(loads.stretch_of("m"), None, "its beginning is not known");
        loads.seen(Time(30_000), "m", WorkNumber(3), Seen::Holds(None));
        assert!(loads.stretches(Time(30_000), &none).is_empty());
        // The next stretch begins as any, with nothing carried over from the one before.
        loads.seen(
            Time(40_000),
            "m",
            WorkNumber(4),
            Seen::Holds(Some("rust-build".to_string())),
        );
        loads.stretches(Time(40_000), &none);
        assert_eq!(loads.stretch_of("m"), Some(Time(40_000)));
        assert_eq!(loads.hold_history("m"), [8_000.0], "it is no history");
    }

    // A machine is judged once in half a minute, however often what waits for it says so.
    #[test]
    fn a_machine_is_judged_once_in_half_a_minute() {
        let mut loads = Loads::default();
        assert!(loads.due(Time(100_000), "m"));
        assert!(!loads.due(Time(100_000 + JUDGED_EVERY - 1), "m"));
        assert!(loads.due(Time(100_000 + JUDGED_EVERY), "m"));
        assert!(loads.due(Time(100_000), "other"), "each machine has its own turn");
    }

    // The works whose runs wait in a machine's gate behind a measurement are kept for each machine, and a work whose run
    // says it no longer does is not told. Fails where one machine's are given for another's, or one that was taken back is
    // kept.
    #[test]
    fn the_works_whose_runs_wait_behind_a_measurement_are_kept_for_each_machine_until_they_say_they_do_not() {
        let mut loads = Loads::default();
        loads.seen(Time(1), "m", WorkNumber(2), Seen::Behind(true));
        loads.seen(Time(2), "m", WorkNumber(1), Seen::Behind(true));
        loads.seen(Time(2), "other", WorkNumber(3), Seen::Behind(true));
        assert_eq!(loads.behind_of("m"), [WorkNumber(1), WorkNumber(2)]);
        loads.seen(Time(3), "m", WorkNumber(1), Seen::Behind(false));
        assert_eq!(loads.behind_of("m"), [WorkNumber(2)]);
        assert_eq!(loads.behind_of("other"), [WorkNumber(3)]);
    }

    // An observation says the machine, who waits and for how long against which line, and what the runners last said; a
    // list of runners the engine never read is said not read, never as no runner busy.
    #[test]
    fn the_words_of_a_queue_say_who_waits_and_never_an_unlisted_set_as_idle() {
        let queue = Queue {
            machine: "14900k".to_string(),
            waiting: vec![(WorkNumber(12), 14 * 60_000), (WorkNumber(15), 5_000)],
            line: 300_000,
        };
        let (title, text) = say_queue(&words(), Time(1_000_000), None, &queue).expect("a run waits");
        assert_eq!(title, "Queue on 14900k");
        assert_eq!(
            text,
            "2 runs (W12, W15) wait; W12 14 min past 5 min. runners not listed"
        );
        let seen = Some((Time(940_000), RunnersSeen { online: 8, busy: 8 }));
        let (_, text) = say_queue(&words(), Time(1_000_000), seen, &queue).expect("a run waits");
        // No run waits: nothing is said, and no run of no work is named.
        let none = Queue {
            waiting: Vec::new(),
            ..queue
        };
        assert_eq!(say_queue(&words(), Time(1_000_000), seen, &none), None);
        assert!(text.ends_with("8 of 8 busy 60 s ago"), "{text}");
    }

    // A hold says since when it has gone on, who holds the turn with which measurement, and who waits for it.
    #[test]
    fn the_words_of_a_hold_say_who_holds_the_turn_and_who_waits() {
        let hold = Hold {
            machine: "14900k".to_string(),
            began: Time(0),
            holding: vec![(WorkNumber(3), Time(600_000), "rust-build".to_string())],
            waiting: vec![WorkNumber(5), WorkNumber(6)],
            behind: vec![WorkNumber(8)],
            line: 1_200_000,
        };
        let (title, text) = say_hold(&words(), Time(2_400_000), None, &hold);
        assert_eq!(title, "Hold on 14900k");
        assert_eq!(
            text,
            "held 40 min past 20 min; holding the measurement rust-build of W3, for 30 min; waiting W5, W6; behind W8. runners not listed"
        );
    }
}
