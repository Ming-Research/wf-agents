//! What the load of a machine the projects' CI runs on says, worked out from what the engine's own waits say of it and
//! from the jobs and stretches it kept, by the history of the machine itself (principle `judged-by-own-history`), and
//! kept nowhere beside them (principle `state-from-records`): a machine is the runner label the projects declare, one
//! name for one machine however many projects share it.
//!
//! - A run that waits for a runner of the machine, longer than the machine's worst waits of earlier hours
//!   ([`queue_worst_waits`], [`queue_past`]).
//! - A stretch in which measurements held the machine, or waited for the turn on it, longer than the machine's earlier
//!   stretches, which are worked out from the turns each measurement asked for ([`Loads::hold_history`]). A measurement
//!   takes a machine alone, so a run of another workflow that a measurement has kept waiting is in the machine's gate,
//!   which GitHub does not list as queued: only the stretch tells it.
//!
//! The engine sees the turns it gives measurements and the runs it waits for, and nothing else of a machine; what it
//! does not see is not said to be idle. A run's wait is counted as the history's values are: from when GitHub created
//! the oldest job of the run that has not started, so that both are one job's wait for a runner. Nothing is judged where
//! the history has fewer values than [`crate::history::HISTORY_SAMPLES`], or has them from fewer separate hours
//! ([`Judgment::TooYoung`]): the jobs of one hour met one state of the machine, so the count of values says little of
//! how many separate occasions drew the line.

use std::collections::{BTreeMap, BTreeSet};

use flow::agents::{ObservedWords, fill};
use store::{MachineHold, RunnerLayer, TurnTaken, WorkNumber};
use work::Time;
use work::timed::Reading;

use crate::history::{HISTORY_SAMPLES, line};

/// How seldom a machine is judged, in milliseconds: the waits report at every poll, and what is judged needs no more
/// than a look in half a minute.
pub const JUDGED_EVERY: u64 = 30_000;

/// A list of a repository's runners that GitHub did not give: which list it is, of which repository or organisation,
/// and GitHub's own words for why.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnreadableLayer {
    pub layer: RunnerLayer,
    pub why: String,
}

/// How many of a machine's runners the engine listed were online and how many of those were busy, as GitHub's list said
/// it, of the runners that carry the machine's label, and the lists that could not be read: where there are any, the
/// counts are of the lists read, so each is at least that many.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunnersSeen {
    /// The repository, by its full name, whose project listed them: one machine is listed by every project that shares
    /// it, and what each said stands apart from what another said.
    pub source: String,
    pub online: usize,
    pub busy: usize,
    pub unreadable: Vec<UnreadableLayer>,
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
    /// A measurement of the work, which holds the turn on a machine only the engine dispatches to, saw runners of the
    /// machine busy with a job that is none of the measurement's run, those of these names: a job began on the machine
    /// beside it, which the engine's own dispatches cannot account for.
    Beside { runners: Vec<String>, listed: RunnersSeen },
    /// A measurement of the work asked for the turn on the machine, and what came of it, which the engine keeps
    /// ([`MachineHold`]): said once, when its wait or its hold ended however it ended.
    Held(MachineHold),
    /// A measurement of the work took its turn on the machine, which the engine keeps as it is taken ([`TurnTaken`]) so
    /// that a stop does not lose it: said once, as the turn is taken. What the machine's load is judged by is the turns
    /// that ended, so this changes none of it.
    Taken(TurnTaken),
}

/// A stretch of measurements holding a machine that is under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stretch {
    began: Time,
    /// Whether it began with a measurement run the engine's turns did not know, so that when it began is not known.
    unseen: bool,
}

/// What the engine keeps in memory of the machines: when each was last judged, what its runners last said to each project, whose
/// measurement holds each, the stretch of holding under way, and the turns measurements asked for before. What the
/// outside says at a moment, lost in a stop, and no record decides anything of it but the turns kept ([`MachineHold`]),
/// which the history of the stretches is worked out from.
#[derive(Debug, Default)]
pub struct Loads {
    /// What each project's listing of the runners of each machine last said, by the machine and the project's repository.
    runners: BTreeMap<(String, String), (Time, RunnersSeen)>,
    holders: BTreeMap<(String, WorkNumber), (Time, String)>,
    /// The runs of a work that wait in a machine's gate behind a measurement.
    behind: BTreeSet<(String, WorkNumber)>,
    stretches: BTreeMap<String, Stretch>,
    /// The machines where a measurement found a run the engine's turns do not know, until their stretch ends.
    foreign: BTreeSet<String>,
    /// What a measurement saw beside it, with the machine and the runner listing it judged.
    beside: Vec<(String, Time, Vec<String>, RunnersSeen)>,
    judged: BTreeMap<String, Time>,
    holds: Vec<MachineHold>,
}

impl Loads {
    /// The turns the store kept.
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
                self.runners
                    .insert((machine.to_string(), runners.source.clone()), (now, runners));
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
            Seen::Beside { runners, listed } => {
                self.runners
                    .insert((machine.to_string(), listed.source.clone()), (now, listed.clone()));
                self.beside.push((machine.to_string(), now, runners, listed));
            }
            Seen::Held(hold) => self.holds.push(hold),
            Seen::Taken(_) => {}
        }
    }

    /// The machines, busy runners and runner listings of the reports not yet judged.
    pub fn take_beside(&mut self) -> Vec<(String, Time, Vec<String>, RunnersSeen)> {
        std::mem::take(&mut self.beside)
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

    /// Takes the stretch under way as it stands at this time: where a measurement holds a machine or waits for its turn
    /// (`waiting` names the machines where one waits), a stretch is under way, begun now where none was; one in which a
    /// measurement found a run the engine's turns do not know ([`Seen::Foreign`]) began at a time not known. A stretch
    /// under way that nothing holds or waits for has ended, and is no more: its history is the turns its measurements
    /// kept ([`Loads::hold_history`]).
    pub fn stretches(&mut self, now: Time, waiting: &BTreeSet<String>) {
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
        for machine in over {
            self.foreign.remove(&machine);
            self.stretches.remove(&machine);
        }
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

    /// The lengths, in milliseconds, of the stretches of the machine's earlier turns, each with when it began, which a
    /// stretch under way is judged by: a stretch is the turns whose times from asked to ended touch or overlap, from the
    /// first asked to the last ended, and one with a turn the engine did not see all of ([`MachineHold::unseen`]) is
    /// left out.
    pub fn hold_history(&self, machine: &str) -> Vec<(Time, f64)> {
        let mut turns: Vec<&MachineHold> = self.holds.iter().filter(|hold| hold.machine == machine).collect();
        turns.sort_by_key(|hold| (hold.asked, hold.ended));
        let mut lengths = Vec::new();
        // The stretch being built: when it began, when it ends so far, and whether any turn of it is unseen.
        let mut stretch: Option<(u64, u64, bool)> = None;
        for hold in turns {
            stretch = match stretch {
                Some((began, ended, unseen)) if hold.asked.0 <= ended => {
                    Some((began, ended.max(hold.ended.0), unseen || hold.unseen))
                }
                done => {
                    if let Some((began, ended, false)) = done {
                        lengths.push((Time(began), ended.saturating_sub(began) as f64));
                    }
                    Some((hold.asked.0, hold.ended.0, hold.unseen))
                }
            };
        }
        if let Some((began, ended, false)) = stretch {
            lengths.push((Time(began), ended.saturating_sub(began) as f64));
        }
        lengths
    }

    /// How long measurements held the machine in each hour, in milliseconds, by the number of the hour: each turn that
    /// began, from when it began to when it ended, cut at the hours it spans. A turn that never began holds nothing.
    pub fn held_by_hour(&self, machine: &str) -> BTreeMap<u64, u64> {
        let mut by_hour: BTreeMap<u64, u64> = BTreeMap::new();
        for hold in self.holds.iter().filter(|hold| hold.machine == machine) {
            let Some(began) = hold.began else {
                continue;
            };
            for hour in began.0 / HOUR..=hold.ended.0 / HOUR {
                let held = (hold.ended.0.min((hour + 1) * HOUR)).saturating_sub(began.0.max(hour * HOUR));
                if held > 0 {
                    *by_hour.entry(hour).or_default() += held;
                }
            }
        }
        by_hour
    }

    /// What its runners last said, and when: the counts of the latest listing, of whichever project made it, and the
    /// lists not read in the latest listing of each project, each once.
    pub fn runners_of(&self, machine: &str) -> Option<(Time, RunnersSeen)> {
        let (at, latest) = (self.runners.iter())
            .filter(|((on, _), _)| on == machine)
            .map(|(_, listed)| listed)
            .max_by_key(|(at, _)| *at)?;
        Some((
            *at,
            RunnersSeen {
                unreadable: self.unreadable_of(machine),
                ..latest.clone()
            },
        ))
    }

    /// The lists of the machine's runners that the latest listing of each project could not read, each once, in order.
    pub fn unreadable_of(&self, machine: &str) -> Vec<UnreadableLayer> {
        let unreadable: BTreeSet<&UnreadableLayer> = (self.runners.iter())
            .filter(|((on, _), _)| on == machine)
            .flat_map(|(_, (_, seen))| seen.unreadable.iter())
            .collect();
        let mut once: Vec<UnreadableLayer> = Vec::new();
        for unreadable in unreadable {
            if !once.iter().any(|kept| kept.layer == unreadable.layer) {
                once.push(unreadable.clone());
            }
        }
        once
    }

    /// The machines whose runners the latest listing of a project could not read in full.
    pub fn unreadable_machines(&self) -> Vec<String> {
        let machines: BTreeSet<&str> = (self.runners.iter())
            .filter(|(_, (_, seen))| !seen.unreadable.is_empty())
            .map(|((machine, _), _)| machine.as_str())
            .collect();
        machines.into_iter().map(str::to_string).collect()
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

/// The worst wait for a runner that the machine's jobs had in each hour, in milliseconds: one value for each hour in
/// which GitHub created a job that ran on the machine, the largest wait of those jobs, with the start of the hour. This is
/// the history a run waiting for a runner of the machine is judged by: a run's wait is one case of the worst the machine
/// gave in the hour it began, and a history of every job's wait is dominated by the dispatch latency of the great
/// majority of jobs, whose line stands at the median (`research/queue-wait-per-hour-measured.md`). A job with no creation
/// time cannot be placed in an hour and is not in it.
pub fn queue_worst_waits<'a>(readings: impl Iterator<Item = &'a Reading>, machine: &str) -> Vec<(Time, f64)> {
    let mut worst: BTreeMap<u64, u64> = BTreeMap::new();
    let jobs = readings
        .flat_map(|reading| reading.jobs.iter())
        .filter(|job| job.machine.as_deref() == Some(machine))
        .filter_map(|job| Some((job.created_at? / HOUR, job.queued_millis?)));
    for (hour, queued) in jobs {
        let longest = worst.entry(hour).or_insert(queued);
        *longest = (*longest).max(queued);
    }
    (worst.into_iter())
        .map(|(hour, queued)| (Time(hour * HOUR), queued as f64))
        .collect()
}

/// How many separate hours the history must have its values from, as the values it must have: the jobs that began in
/// one hour met one state of the machine, so they are one occasion and not many. A history of stretches ([`Loads::hold_history`])
/// has many values in an hour; a queue's ([`queue_worst_waits`]) has one for each hour, so that it holds the rule by its
/// make.
const HISTORY_HOURS: usize = HISTORY_SAMPLES;

/// An hour, in milliseconds, the length of one occasion of a history.
pub(crate) const HOUR: u64 = 3_600_000;

/// What a history says of a value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Judgment {
    /// The history is too short to give a line that can be trusted: it has fewer than [`HISTORY_SAMPLES`] values, or
    /// they were met in fewer than [`HISTORY_HOURS`] separate hours, so that the count of values says little of how many
    /// occasions drew the line.
    /// The value is neither past a line nor within one: it cannot be judged yet.
    TooYoung,
    /// The value is not past the line of the history.
    Within,
    /// The value is past the line of the history, in milliseconds.
    Past(f64),
}

/// The line of the history, each of whose values comes with the time it was met: none where the history is too young to
/// give one ([`Judgment::TooYoung`]).
pub fn line_of(history: &[(Time, f64)]) -> Option<f64> {
    let hours: BTreeSet<u64> = history.iter().map(|(at, _)| at.0 / HOUR).collect();
    if history.len() < HISTORY_SAMPLES || hours.len() < HISTORY_HOURS {
        return None;
    }
    let values: Vec<f64> = history.iter().map(|(_, value)| *value).collect();
    line(&values)
}

/// What the history, each of whose values comes with the time it was met, says of the value, in milliseconds.
pub fn over_line(value: u64, history: &[(Time, f64)]) -> Judgment {
    match line_of(history) {
        None => Judgment::TooYoung,
        Some(line) if value as f64 > line => Judgment::Past(line),
        Some(_) => Judgment::Within,
    }
}

/// The least that a wait is past a line of the history by, in milliseconds: GitHub stamps the creation and the start of a
/// job in whole seconds, and the engine reads a run's wait on its own clock, so that a wait differs from a value of the
/// history by up to a stamp without being longer.
const RESOLUTION: u64 = 1_000;

/// What the history of a machine's worst waits ([`queue_worst_waits`]) says of a run's wait, in milliseconds: as
/// [`over_line`], where a wait is past the line only if it is more than [`RESOLUTION`] past it.
pub fn queue_past(wait: u64, history: &[(Time, f64)]) -> Judgment {
    match over_line(wait, history) {
        Judgment::Past(line) if wait as f64 <= line + RESOLUTION as f64 => Judgment::Within,
        judged => judged,
    }
}

/// The longest a wait for a runner of a machine may be before it is past the line of the machine's worst waits of earlier
/// hours ([`queue_past`]), in milliseconds: the line and the resolution; none where the history is too young. A wait
/// longer than it is past, and no other is.
pub fn queue_threshold(history: &[(Time, f64)]) -> Option<u64> {
    line_of(history).map(|line| (line + RESOLUTION as f64) as u64)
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

/// The lists of runners that could not be read, as words: each with its repository or organisation, the permission
/// GitHub's table asks of an App to list it, and GitHub's words for why it was not given.
pub fn unreadable_said(words: &ObservedWords, unreadable: &[UnreadableLayer]) -> String {
    let said: Vec<String> = (unreadable.iter())
        .map(|unreadable| {
            let text = match unreadable.layer.kind {
                store::LayerKind::Repository => &words.load_layer_repository,
                store::LayerKind::Organisation => &words.load_layer_organisation,
            };
            fill(
                text,
                &[
                    ("name", unreadable.layer.name.as_str()),
                    ("why", unreadable.why.as_str()),
                ],
            )
        })
        .collect();
    said.join("; ")
}

/// What the engine last heard of the machine's runners, as words: how many of those online were busy and how long ago it
/// listed them, with the lists it could not read and why, where there are any, so that each count is said to be at
/// least that; or that it listed none, so that an unlisted set is never taken for runners that are idle.
pub fn runners_said(words: &ObservedWords, now: Time, seen: Option<(Time, RunnersSeen)>) -> String {
    let Some((at, runners)) = seen else {
        return words.load_runners_unlisted.clone();
    };
    let ago = span(now.0.saturating_sub(at.0));
    let counts = [
        ("busy", runners.busy.to_string()),
        ("online", runners.online.to_string()),
        ("ago", ago.clone()),
    ];
    let counts: Vec<(&str, &str)> = counts.iter().map(|(key, value)| (*key, value.as_str())).collect();
    if runners.unreadable.is_empty() {
        return fill(&words.load_runners, &counts);
    }
    let why = unreadable_said(words, &runners.unreadable);
    let slots: Vec<(&str, &str)> = counts.iter().copied().chain([("why", why.as_str())]).collect();
    match runners.online {
        0 => fill(&words.load_runners_uncounted, &slots),
        _ => fill(&words.load_runners_unreadable, &slots),
    }
}

/// What the engine says to the architect of a machine whose runners it could not all read, as the title and the text of
/// an observation, in the words of the flow: the lists it could not read, each with GitHub's words for why.
pub fn say_runners(words: &ObservedWords, machine: &str, unreadable: &[UnreadableLayer]) -> (String, String) {
    let why = unreadable_said(words, unreadable);
    let slots = [("machine", machine), ("why", why.as_str())];
    (fill(&words.runners_title, &slots), fill(&words.runners_text, &slots))
}

/// Runs that waited for a runner of a machine longer than the machine's worst waits of earlier hours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queue {
    pub machine: String,
    /// Each work whose run waits for a runner of the machine, with how long, in milliseconds, the longest first.
    pub waiting: Vec<(WorkNumber, u64)>,
    /// The line of the machine's worst waits of earlier hours that the longest wait is past, in milliseconds, whole.
    pub line: u64,
    /// What the machine's latest hour held, said as the words of the flow say it ([`crate::requests::cause`]).
    pub cause: String,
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
        ("cause", queue.cause.as_str()),
    ];
    Some((fill(&words.queue_title, &slots), fill(&words.queue_text, &slots)))
}

/// A job that began on a machine only the engine dispatches to, beside a measurement that held it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beside {
    pub machine: String,
    /// Whose measurement saw it, with the measurement and since when it has held the turn.
    pub holding: Vec<(WorkNumber, Time, String)>,
    /// The runners of the machine that were busy with a job that is none of the measurement's run, by their names.
    pub runners: Vec<String>,
}

/// What the engine says to the architect of a job that began beside a measurement, as the title and the text of an
/// observation, in the words of the flow.
pub fn say_beside(words: &ObservedWords, now: Time, listed: (Time, RunnersSeen), beside: &Beside) -> (String, String) {
    let holding = match beside.holding.is_empty() {
        true => "none".to_string(),
        false => (beside.holding.iter())
            .map(|(work, since, name)| {
                format!(
                    "the measurement {name} of {work}, for {}",
                    span(now.0.saturating_sub(since.0))
                )
            })
            .collect::<Vec<_>>()
            .join("; "),
    };
    let runners = beside.runners.join(", ");
    let listed = runners_said(words, now, Some(listed));
    let slots = [
        ("machine", beside.machine.as_str()),
        ("holding", holding.as_str()),
        ("busy", runners.as_str()),
        ("runners", listed.as_str()),
    ];
    (fill(&words.beside_title, &slots), fill(&words.beside_text, &slots))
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

    /// A job of the machine that waited `queued` milliseconds and that GitHub created at `created`.
    fn job(machine: Option<&str>, queued: Option<u64>, created: Option<u64>) -> Job {
        Job {
            name: "test".to_string(),
            millis: Some(1_000),
            queued_millis: queued,
            passed: Some(true),
            named_check: false,
            machine: machine.map(str::to_string),
            runner: None,
            created_at: created,
            failed_step: None,
            cut_off: false,
            stopped_step: None,
        }
    }

    fn reading(jobs: Vec<Job>) -> Reading {
        Reading {
            asking: "call/1".to_string(),
            source: Source::Fast,
            commit: "c".to_string(),
            workflow: "fast.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            run: None,
            picked: None,
            jobs,
            tests: Vec::new(),
            measured_slice: None,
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
            load_runners_unreadable: "at least {busy} of at least {online} busy {ago} ago; not read: {why}".to_string(),
            load_runners_uncounted: "none counted {ago} ago; not read: {why}".to_string(),
            load_layer_repository: "repository {name} ({why})".to_string(),
            load_layer_organisation: "organisation {name} ({why})".to_string(),
            runners_title: "Runners of {machine}".to_string(),
            runners_text: "Not read: {why}.".to_string(),
            ..ObservedWords::default()
        }
    }

    /// What a project's listing of the runners said.
    fn counted(source: &str, online: usize, busy: usize, unreadable: Vec<UnreadableLayer>) -> RunnersSeen {
        RunnersSeen {
            source: source.to_string(),
            online,
            busy,
            unreadable,
        }
    }

    /// A list of runners that GitHub did not give, of the repository or of the organisation.
    fn not_read(kind: store::LayerKind, name: &str, why: &str) -> UnreadableLayer {
        UnreadableLayer {
            layer: RunnerLayer {
                kind,
                name: name.to_string(),
            },
            why: why.to_string(),
        }
    }

    fn some(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    // The history of a machine's queue is its jobs' worst wait in each hour, with the start of the hour: a job of another
    // machine, of none known, one no runner took and one with no creation time has no place in it, and of the jobs
    // created in one hour only the longest wait is a value. Fails where a value is given for each job, where another
    // machine's job is counted or where a job with no creation time is put in an hour.
    #[test]
    fn the_history_of_a_machine_holds_the_worst_wait_of_each_hour_of_the_jobs_that_ran_on_it() {
        let readings = [reading(vec![
            job(Some("14900k"), Some(4_000), Some(10_000)),
            job(Some("github"), Some(9_000), Some(11_000)),
            job(None, Some(7_000), Some(12_000)),
            job(Some("14900k"), None, Some(13_000)),
            job(Some("14900k"), Some(2_000), Some(14_000)),
            job(Some("14900k"), Some(3_000), None),
            job(Some("14900k"), Some(1_000), Some(HOUR + 5_000)),
            job(Some("14900k"), Some(6_000), Some(2 * HOUR - 1)),
            job(Some("14900k"), Some(5_000), Some(2 * HOUR)),
        ])];
        assert_eq!(
            queue_worst_waits(readings.iter(), "14900k"),
            [(Time(0), 4_000.0), (Time(HOUR), 6_000.0), (Time(2 * HOUR), 5_000.0)]
        );
        assert_eq!(queue_worst_waits(readings.iter(), "github"), [(Time(0), 9_000.0)]);
        assert!(queue_worst_waits(readings.iter(), "other").is_empty());
    }

    // The waits of a measurement's jobs for a runner are the machine's waits like any run's: a job of a reading of source
    // `measure` is in the machine's history, and an hour's worst is of the jobs of every reading together. Fails where a
    // measurement's job is left out or where the readings are taken one by one.
    #[test]
    fn the_history_of_a_machine_holds_the_waits_of_the_jobs_of_a_measurement_too() {
        let mut measured = reading(vec![job(Some("14900k"), Some(5_000), Some(20_000))]);
        measured.source = Source::Measure;
        measured.measure = "compare".to_string();
        let fast = reading(vec![
            job(Some("14900k"), Some(4_000), Some(10_000)),
            job(Some("14900k"), Some(2_000), Some(HOUR)),
        ]);
        let readings = [fast, measured];
        assert_eq!(
            queue_worst_waits(readings.iter(), "14900k"),
            [(Time(0), 5_000.0), (Time(HOUR), 2_000.0)]
        );
    }

    // A run's wait is past the line of the machine's worst waits only where it is more than a stamp of GitHub's (1 s) past
    // it: the history's values are whole seconds. Nineteen hours of 2 s worst waits draw the line 2 s; 3 s is at the stamp
    // above it and not past, 3.001 s is. A wait past the line by more than a stamp is judged as `over_line` judges it, and
    // a history too young is not judged. Fails where a wait within a stamp of the line is past it, or where the line is
    // moved by the stamp.
    #[test]
    fn a_wait_is_past_the_line_of_the_worst_waits_only_by_more_than_a_stamp_of_githubs_clock() {
        let hours = history(HISTORY_SAMPLES, 2_000.0, HOUR);
        assert_eq!(queue_past(2_000, &hours), Judgment::Within);
        assert_eq!(
            queue_past(3_000, &hours),
            Judgment::Within,
            "a stamp past the line is not past it"
        );
        assert_eq!(queue_past(3_001, &hours), Judgment::Past(2_000.0));
        assert_eq!(queue_past(60_000, &hours), Judgment::Past(2_000.0));
        assert_eq!(
            queue_past(60_000, &history(HISTORY_SAMPLES - 1, 2_000.0, HOUR)),
            Judgment::TooYoung
        );
    }

    /// `n` values of `wait` milliseconds, the `k`th met `step` milliseconds after the one before it.
    fn history(n: usize, wait: f64, step: u64) -> Vec<(Time, f64)> {
        (0..n).map(|k| (Time(k as u64 * step), wait)).collect()
    }

    // A value is judged only where the history has at least 19 values met in at least 19 separate hours, and is past the
    // line only where it is above it: a history of nineteen values of one second gives a line of one second. Fails where
    // the values met within a few hours draw a line, where 18 hours do, or where a value at the line is past it.
    #[test]
    fn a_wait_is_past_the_line_of_a_history_that_is_long_enough_and_met_over_enough_hours_and_not_otherwise() {
        let hour = 3_600_000;
        assert_eq!(
            over_line(60_000, &history(HISTORY_SAMPLES - 1, 1_000.0, hour)),
            Judgment::TooYoung,
            "too few values draw no line"
        );
        assert_eq!(
            over_line(60_000, &history(220, 1_000.0, 60_000)),
            Judgment::TooYoung,
            "220 values met in under 4 hours draw no line"
        );
        assert_eq!(
            over_line(60_000, &history(18 * 12, 1_000.0, 300_000)),
            Judgment::TooYoung,
            "values met in 18 hours draw no line"
        );
        let enough = history(HISTORY_SAMPLES, 1_000.0, hour);
        assert_eq!(over_line(60_000, &enough), Judgment::Past(1_000.0));
        assert_eq!(
            over_line(1_000, &enough),
            Judgment::Within,
            "at the line is not past it"
        );
        assert_eq!(over_line(500, &enough), Judgment::Within);
        assert_eq!(
            over_line(60_000, &history(19 * 12, 1_000.0, 300_000)),
            Judgment::Past(1_000.0),
            "values met in 19 hours, many in each, draw a line"
        );
    }

    // A stretch under way begins where a measurement holds the turn or waits for it, and ends where none does; one that
    // began with a measurement run the engine's turns did not know has a beginning that is not known.
    #[test]
    fn a_stretch_under_way_begins_where_a_measurement_holds_or_waits_and_ends_where_none_does() {
        let mut loads = Loads::new(Vec::new());
        let none = BTreeSet::new();
        loads.seen(
            Time(1_000),
            "m",
            WorkNumber(1),
            Seen::Holds(Some("rust-build".to_string())),
        );
        loads.stretches(Time(1_000), &none);
        assert_eq!(loads.stretch_of("m"), Some(Time(1_000)));
        // Another measurement waits as the first lets go: the stretch goes on.
        loads.seen(Time(5_000), "m", WorkNumber(1), Seen::Holds(None));
        loads.stretches(Time(5_000), &some(&["m"]));
        assert_eq!(loads.stretch_of("m"), Some(Time(1_000)), "back to back is one stretch");
        loads.seen(
            Time(5_100),
            "m",
            WorkNumber(2),
            Seen::Holds(Some("rust-build".to_string())),
        );
        loads.seen(Time(9_000), "m", WorkNumber(2), Seen::Holds(None));
        loads.stretches(Time(9_000), &none);
        assert_eq!(loads.stretch_of("m"), None);
        assert!(
            loads.hold_history("m").is_empty(),
            "a stretch is no history until its turns are kept"
        );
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
        loads.stretches(Time(30_000), &none);
        // The next stretch begins as any, with nothing carried over from the one before.
        loads.seen(
            Time(40_000),
            "m",
            WorkNumber(4),
            Seen::Holds(Some("rust-build".to_string())),
        );
        loads.stretches(Time(40_000), &none);
        assert_eq!(loads.stretch_of("m"), Some(Time(40_000)));
    }

    /// A turn on the machine `m` asked for at `asked` and ended at `ended`.
    fn turn(work: u64, asked: u64, ended: u64, unseen: bool) -> MachineHold {
        MachineHold {
            work: WorkNumber(work),
            asking: format!("call/{work}"),
            measure: "rust-build".to_string(),
            again: 0,
            slice: None,
            visit: 0,
            machine: "m".to_string(),
            asked: Time(asked),
            began: Some(Time(asked + 1)),
            ended: Time(ended),
            cores: Some(1),
            how: store::HoldEnd::Finished,
            unseen,
            disturbed: false,
            runner_checks_complete: None,
        }
    }

    // The stretches a machine had are worked out from the turns kept: turns that overlap or touch are one stretch, from
    // the first asked to the last ended; a stretch with a turn the engine did not see all of is left out; another
    // machine's turns are no part of it; and a turn the engine is told of is part of the history from then on.
    #[test]
    fn the_history_of_a_machine_is_the_stretches_its_turns_make_and_leaves_out_one_with_an_unseen_turn() {
        let other = MachineHold {
            machine: "other".to_string(),
            ..turn(9, 0, 100_000, false)
        };
        let mut loads = Loads::new(vec![
            // One stretch of three turns: the second asked while the first held, the third as the second ended.
            turn(1, 1_000, 5_000, false),
            turn(2, 2_000, 8_000, false),
            turn(3, 8_000, 9_000, false),
            // Apart from it, one turn alone.
            turn(4, 20_000, 23_000, false),
            // A stretch with an unseen turn is no part of the history.
            turn(5, 30_000, 31_000, false),
            turn(6, 30_500, 40_000, true),
            other,
        ]);
        assert_eq!(
            loads.hold_history("m"),
            [(Time(1_000), 8_000.0), (Time(20_000), 3_000.0)]
        );
        assert_eq!(loads.hold_history("other"), [(Time(0), 100_000.0)]);
        assert!(loads.hold_history("none").is_empty());
        loads.seen(
            Time(60_000),
            "m",
            WorkNumber(7),
            Seen::Held(turn(7, 50_000, 54_000, false)),
        );
        assert_eq!(
            loads.hold_history("m"),
            [(Time(1_000), 8_000.0), (Time(20_000), 3_000.0), (Time(50_000), 4_000.0)]
        );
    }

    // A turn that was told to stop or failed while it waited is a stretch like another, which the history has no gap
    // for: its time from asked to ended is the machine's, and it has no time the turn was taken.
    #[test]
    fn a_turn_that_never_took_the_turn_is_in_the_history_from_when_it_asked() {
        let mut waited = turn(1, 1_000, 4_000, false);
        waited.began = None;
        waited.how = store::HoldEnd::Stopped;
        let loads = Loads::new(vec![waited]);
        assert_eq!(loads.hold_history("m"), [(Time(1_000), 3_000.0)]);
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
            cause: String::new(),
        };
        let (title, text) = say_queue(&words(), Time(1_000_000), None, &queue).expect("a run waits");
        assert_eq!(title, "Queue on 14900k");
        assert_eq!(
            text,
            "2 runs (W12, W15) wait; W12 14 min past 5 min. runners not listed"
        );
        let seen = Some((Time(940_000), counted("acme/widgets", 8, 8, Vec::new())));
        let (_, text) = say_queue(&words(), Time(1_000_000), seen.clone(), &queue).expect("a run waits");
        // No run waits: nothing is said, and no run of no work is named.
        let none = Queue {
            waiting: Vec::new(),
            ..queue
        };
        assert_eq!(say_queue(&words(), Time(1_000_000), seen, &none), None);
        assert!(text.ends_with("8 of 8 busy 60 s ago"), "{text}");
    }

    // What the engine last heard of the runners is said with the lists that could not be read: a count of the lists read is
    // said as at least that many, with each list not read, whose it is and GitHub's words, and a listing that counted
    // none says so and not that none are busy. Fails where a count of part of the lists is said as the machine's, or
    // where a list not read is left out.
    #[test]
    fn the_words_of_the_runners_say_a_count_of_part_of_the_lists_as_at_least_and_the_lists_not_read() {
        use store::LayerKind::{Organisation, Repository};
        let at = |seen: RunnersSeen| Some((Time(940_000), seen));
        let now = Time(1_000_000);
        let partial = counted(
            "acme/widgets",
            3,
            1,
            vec![
                not_read(Repository, "acme/widgets", "HTTP 403"),
                not_read(Organisation, "acme", "HTTP 404"),
            ],
        );
        assert_eq!(
            runners_said(&words(), now, at(partial)),
            "at least 1 of at least 3 busy 60 s ago; not read: repository acme/widgets (HTTP 403); organisation acme (HTTP 404)"
        );
        let none = counted(
            "acme/widgets",
            0,
            0,
            vec![not_read(Repository, "acme/widgets", "HTTP 403")],
        );
        assert_eq!(
            runners_said(&words(), now, at(none)),
            "none counted 60 s ago; not read: repository acme/widgets (HTTP 403)"
        );
        // Every list read says the count as it was said.
        assert_eq!(
            runners_said(&words(), now, at(counted("acme/widgets", 4, 2, Vec::new()))),
            "2 of 4 busy 60 s ago"
        );
        let (title, text) = say_runners(&words(), "14900k", &[not_read(Organisation, "acme", "HTTP 404")]);
        assert_eq!(
            (title.as_str(), text.as_str()),
            ("Runners of 14900k", "Not read: organisation acme (HTTP 404).")
        );
    }

    // Two projects that share a machine each list its runners: what one said stands beside what the other said, and the
    // lists not read are those of the latest listing of each project, so that a project that reads a list well clears it
    // and one that does not leaves it. Fails where the later listing replaces the earlier one of another project, where a
    // list read well later is still said not read, or where the same list of two projects is said twice.
    #[test]
    fn the_listings_of_two_projects_of_one_machine_stand_beside_each_other() {
        use store::LayerKind::{Organisation, Repository};
        let mut loads = Loads::default();
        let work = WorkNumber(1);
        let widgets = vec![
            not_read(Repository, "acme/widgets", "HTTP 403"),
            not_read(Organisation, "acme", "HTTP 404"),
        ];
        loads.seen(
            Time(1),
            "14900k",
            work,
            Seen::Runners(counted("acme/widgets", 1, 0, widgets.clone())),
        );
        let other = vec![
            not_read(Repository, "acme/other", "HTTP 403"),
            not_read(Organisation, "acme", "HTTP 404"),
        ];
        loads.seen(
            Time(2),
            "14900k",
            work,
            Seen::Runners(counted("acme/other", 3, 1, other)),
        );
        let (at, seen) = loads.runners_of("14900k").expect("listed");
        assert_eq!(
            (at, seen.source.as_str(), seen.online, seen.busy),
            (Time(2), "acme/other", 3, 1)
        );
        let names: Vec<(store::LayerKind, &str)> = (seen.unreadable.iter())
            .map(|unreadable| (unreadable.layer.kind, unreadable.layer.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                (Repository, "acme/other"),
                (Repository, "acme/widgets"),
                (Organisation, "acme")
            ],
            "each list of each project once, the organisation's one list of both"
        );
        assert_eq!(loads.unreadable_machines(), ["14900k"]);
        // The other project reads its lists well: only what the first project could not read stands.
        loads.seen(
            Time(3),
            "14900k",
            work,
            Seen::Runners(counted("acme/other", 3, 1, Vec::new())),
        );
        assert_eq!(loads.unreadable_of("14900k"), {
            let mut left = widgets.clone();
            left.sort();
            left
        });
        loads.seen(
            Time(4),
            "14900k",
            work,
            Seen::Runners(counted("acme/widgets", 1, 0, Vec::new())),
        );
        assert_eq!(loads.unreadable_of("14900k"), []);
        assert!(loads.unreadable_machines().is_empty());
        assert_eq!(loads.runners_of("elsewhere"), None);
    }

    // The threshold a call of `run_tests` is given for a machine is where a wait is past the line of the machine's worst
    // waits: the line and a stamp of GitHub's clock. Nineteen hours of 2 s draw the line 2 s, so the threshold is 3 s: a
    // wait is past it exactly where `queue_past` says it is, and a history of eighteen hours has none. Fails where the
    // host would judge a wait by another line than the observation.
    #[test]
    fn the_threshold_a_call_is_given_is_where_a_wait_is_past_the_line_of_the_machines_worst_waits() {
        let hours = history(HISTORY_SAMPLES, 2_000.0, HOUR);
        assert_eq!(queue_threshold(&hours), Some(3_000));
        for wait in [2_999, 3_000, 3_001, 60_000] {
            assert_eq!(
                wait > 3_000,
                matches!(queue_past(wait, &hours), Judgment::Past(_)),
                "a wait of {wait} ms"
            );
        }
        assert_eq!(queue_threshold(&history(HISTORY_SAMPLES - 1, 2_000.0, HOUR)), None);
    }

    // What measurements held of a machine is cut at the hours a turn spans: a turn that began 10 min before an hour ended and
    // ended 20 min into the next holds 10 min in the first and 20 in the second; a turn that never began holds nothing, and
    // another machine's turn is not counted. Fails where a turn is counted whole in the hour it began, or where one that
    // never began is counted.
    #[test]
    fn what_measurements_held_of_a_machine_is_cut_at_the_hours_a_turn_spans() {
        let turn = |machine: &str, began: Option<u64>, ended: u64| MachineHold {
            work: WorkNumber(1),
            asking: "call/1".to_string(),
            measure: "m".to_string(),
            again: 0,
            slice: None,
            visit: 0,
            machine: machine.to_string(),
            asked: Time(0),
            began: began.map(Time),
            ended: Time(ended),
            cores: None,
            how: store::HoldEnd::Finished,
            unseen: false,
            disturbed: false,
            runner_checks_complete: None,
        };
        let mut loads = Loads::default();
        for hold in [
            turn("m", Some(HOUR - 600_000), HOUR + 1_200_000),
            turn("m", None, 5 * HOUR),
            turn("other", Some(0), 3 * HOUR),
        ] {
            loads.seen(hold.ended, "m", WorkNumber(1), Seen::Held(hold));
        }
        assert_eq!(loads.held_by_hour("m"), BTreeMap::from([(0, 600_000), (1, 1_200_000)]));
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
