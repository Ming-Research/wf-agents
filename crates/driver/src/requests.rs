//! What the fast checks of a project take of a machine, worked out from the works' records whenever they are asked for
//! and kept nowhere (principle `state-from-records`), by the history of the project itself (principle
//! `judged-by-own-history`): a fast request is the jobs of one run of the fast workflow.
//!
//! - A request's run time, how long its jobs ran with each counted from when it was created, so that a wait for a runner
//!   is not in it, and how long it waited for a runner before ([`Request`]). A request is judged by the line of the
//!   project's earlier requests that named the same checks ([`judge_request`]).
//! - The seconds the project's fast jobs took of a machine in an hour, with how many requests that was and how long
//!   they ran, judged by the project's earlier hours on that machine ([`states`]).
//! - Which tests the requests asked for, and how long the requests that asked for each ran against those that did not
//!   ([`by_name`]): a project's results may give no time of a test, but every request names the tests it asks for.
//! - What the project's earlier requests that named the same checks usually take, which a call of `run_tests` is given
//!   so that the result says where the request stands ([`FastUsual`]). A check of every test takes far longer than a
//!   named one, so requests are compared only with those that ran the same checks.
//! - What a machine held in its latest hour, by project and by source, each against its own earlier hours, which an
//!   observation of a queue says as its cause ([`cause`]).
//!
//! Nothing is judged where the history has fewer values than [`crate::history::HISTORY_SAMPLES`], or has them from
//! fewer separate hours ([`crate::load::over_line`]).

use std::collections::{BTreeMap, BTreeSet};

use decide::HaltId;
use flow::agents::{ObservedWords, fill};
use store::WorkNumber;
use work::timed::{Reading, Source, asked_checks, asked_tests, each_run_once};
use work::{Ask, Halt, Time, Work};

use crate::history::median;
use crate::load::{HOUR, Judgment, line_of, over_line, span};
use crate::timed::LISTED;

/// How many of a project's newest fast requests its history is drawn from, so that what a judgment costs does not grow
/// with the requests kept for good, as [`crate::timed::STEP_HISTORY`] bounds the commits a step is judged over.
pub const REQUEST_HISTORY: usize = 5_000;

/// One run of the fast workflow, as the times of its jobs say it. A job that gave no start, wait or time is not in its
/// times. A run with a cut-off job has no known run time: what its jobs held of the machine still counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub work: WorkNumber,
    /// What asked for it, as the host names it (`call/<call>`).
    pub asking: String,
    /// The machine its jobs ran on, as the first job with one names it; none where no job names one.
    pub machine: Option<String>,
    /// When its first job was created, in milliseconds since 1970.
    pub created: u64,
    /// The longest a job of it waited for a runner, in milliseconds.
    pub queued: u64,
    /// How long its jobs ran, in milliseconds: the time during which some job of it ran, each job counted from when it was
    /// created, so a job's wait for a runner is not in it. Where a job waits for another job that had waited for a runner,
    /// and a job it does not wait for overlaps the waiting job's run, whether that run is placed with the wait or without
    /// it, the run time can be more or less than it would be without that wait (`docs/fast-checks.md`). None where a job
    /// of the run was cut off: how long the run would have run is not known.
    pub ran: Option<u64>,
    /// The time its jobs took together, in milliseconds: what it took of the machine.
    pub took: u64,
    /// Each job with its time in milliseconds, the longest first.
    pub jobs: Vec<(String, u64)>,
    /// The tests it asked for, each once, in the order of their names; those its results name where no call asked for
    /// it.
    pub names: Vec<String>,
    /// The checks the call that asked for it named; none where no call asked for it.
    pub checks: BTreeSet<String>,
    /// Whether its results give any test a time.
    pub timed: bool,
}

/// What a call of `run_tests` that asked for a fast run named.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AskedFor {
    pub tests: Vec<String>,
    pub checks: BTreeSet<String>,
}

impl Request {
    /// The request a reading of the fast workflow is, with what the call that asked for it named, where one did; none
    /// where no job of it gave a start, a wait and a time.
    pub fn of(work: WorkNumber, reading: &Reading, asked: Option<AskedFor>) -> Option<Request> {
        let timed: Vec<(&str, u64, u64, u64)> = (reading.jobs.iter())
            .filter_map(|job| Some((job.name.as_str(), job.created_at?, job.queued_millis?, job.millis?)))
            .collect();
        let created = timed.iter().map(|(_, created, _, _)| *created).min()?;
        let ran = (!reading.jobs.iter().any(|job| job.cut_off)).then(|| {
            covered(
                (timed.iter())
                    .map(|(_, created, _, millis)| (*created, created + millis))
                    .collect(),
            )
        });
        let queued = timed.iter().map(|(_, _, queued, _)| *queued).max()?;
        let took: u64 = timed.iter().map(|(_, _, _, millis)| *millis).sum();
        let mut jobs: Vec<(String, u64)> = (timed.iter())
            .map(|(name, _, _, millis)| (name.to_string(), *millis))
            .collect();
        jobs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let names: BTreeSet<&str> = match &asked {
            None => reading.tests.iter().map(|test| test.test.name).collect(),
            Some(asked) => asked.tests.iter().map(String::as_str).collect(),
        };
        Some(Request {
            work,
            asking: reading.asking.clone(),
            machine: reading.jobs.iter().find_map(|job| job.machine.clone()),
            created,
            queued,
            ran,
            took,
            jobs,
            names: names.into_iter().map(str::to_string).collect(),
            // default: a request no call asked for named no check.
            checks: asked.map(|asked| asked.checks).unwrap_or_default(),
            timed: reading.tests.iter().any(|test| test.millis.is_some()),
        })
    }
}

/// The length of the time that some of these intervals cover, each given as its start and its end, in milliseconds: a
/// time two intervals share is counted once. Sorted by start, each interval adds only the part past the end of those
/// before it, which those before it cover from its start.
pub fn covered(mut intervals: Vec<(u64, u64)>) -> u64 {
    intervals.sort_unstable();
    let mut total = 0;
    let mut reached = 0;
    for (start, end) in intervals {
        total += end.saturating_sub(start.max(reached));
        reached = reached.max(end);
    }
    total
}

/// What the call that asked for a fast reading named, as the work's records keep the call; none for a reading no call
/// of `run_tests` asked for, as a run of the check before a merge.
pub fn asked_of(work: &Work, asking: &str) -> Option<AskedFor> {
    // default: an asking that is not `call/` and a number is no call's, so no call named anything for the request.
    let call = (asking.strip_prefix("call/")).and_then(|call| call.parse::<u64>().ok())?;
    match work.halts.get(&HaltId(call)) {
        Some(Halt::Asked(Ask::Tool { input, .. })) => Some(AskedFor {
            tests: asked_tests(input),
            checks: asked_checks(input),
        }),
        _ => None,
    }
}

/// Whether the reading is of a fast request: a run of the fast workflow that a call of `run_tests` asked for, or that
/// the check before a merge asked for to run again what failed. The run of the checks a project runs first, which every
/// round of the check asks for beside the full workflows ([`Source::First`]), is none: it is a part of the check, and the
/// history of the fast requests, and each request judged against it, leave it out alike.
pub fn is_request(reading: &Reading) -> bool {
    reading.source == Source::Fast
}

/// The fast requests of these works, each run once, the oldest first; the newest [`REQUEST_HISTORY`] of them.
pub fn requests_of<'a>(works: impl Iterator<Item = (WorkNumber, &'a Work)>) -> Vec<Request> {
    let mut all: Vec<Request> = Vec::new();
    for (number, work) in works {
        let readings = each_run_once(work.timed.iter().map(|timed| &timed.reading));
        for reading in readings.filter(|reading| is_request(reading)) {
            all.extend(Request::of(number, reading, asked_of(work, &reading.asking)));
        }
    }
    in_order(&mut all);
    all
}

/// Puts the requests in order, the oldest first, and keeps the newest [`REQUEST_HISTORY`] of them.
pub(crate) fn in_order(all: &mut Vec<Request>) {
    all.sort_by(|a, b| (a.created, a.work, &a.asking).cmp(&(b.created, b.work, &b.asking)));
    if all.len() > REQUEST_HISTORY {
        all.drain(..all.len() - REQUEST_HISTORY);
    }
}

/// What a project's fast requests usually take, as a call of `run_tests` is given it: the line of the run times of the
/// requests, their median, and for each test asked for how many requests asked for it and the median run time of those.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FastUsual {
    /// The line the run times of the requests draw, in milliseconds; none where the history is too young.
    pub line: Option<f64>,
    /// The median run time, in milliseconds; none where there is no request.
    pub median: Option<f64>,
    pub names: BTreeMap<String, (usize, f64)>,
}

/// What the requests that named each set of checks usually take, by that set.
pub fn usual_by_checks(requests: &[Request]) -> BTreeMap<BTreeSet<String>, FastUsual> {
    let mut sets: BTreeMap<&BTreeSet<String>, Vec<&Request>> = BTreeMap::new();
    for request in requests {
        sets.entry(&request.checks).or_default().push(request);
    }
    (sets.into_iter())
        .map(|(checks, requests)| (checks.clone(), usual(requests.into_iter())))
        .collect()
}

/// What the requests usually take.
pub fn usual<'a>(requests: impl Iterator<Item = &'a Request> + Clone) -> FastUsual {
    let history: Vec<(Time, f64)> = (requests.clone())
        .filter_map(|request| Some((Time(request.created), request.ran? as f64)))
        .collect();
    let ran: Vec<f64> = history.iter().map(|(_, ran)| *ran).collect();
    let mut named: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for request in requests {
        let Some(ran) = request.ran else { continue };
        for name in &request.names {
            named.entry(name.as_str()).or_default().push(ran as f64);
        }
    }
    FastUsual {
        line: line_of(&history),
        median: median(&ran),
        names: (named.into_iter())
            .filter_map(|(name, ran)| Some((name.to_string(), (ran.len(), median(&ran)?))))
            .collect(),
    }
}

/// The line the earlier requests' run times draw that the request is past, in milliseconds; none where it is not past
/// it or the history is too young.
pub fn judge_request(request: &Request, earlier: &[&Request]) -> Option<f64> {
    let history: Vec<(Time, f64)> = (earlier.iter())
        .filter_map(|earlier| Some((Time(earlier.created), earlier.ran? as f64)))
        .collect();
    match over_line(request.ran?, &history) {
        Judgment::Past(line) => Some(line),
        Judgment::Within | Judgment::TooYoung => None,
    }
}

/// What the project's fast requests took of a machine in one hour.
#[derive(Clone, Debug, PartialEq)]
pub struct Hour {
    /// When the hour began.
    pub began: Time,
    /// How many requests began in it.
    pub requests: usize,
    /// The time their jobs took together, in milliseconds.
    pub took: u64,
    /// The median of the run times that are known, in milliseconds; none where no request of the hour has one.
    pub median: Option<f64>,
}

/// The hours the requests began in, the oldest first; an hour in which none began is not one.
pub fn hours(requests: &[&Request]) -> Vec<Hour> {
    let mut by_hour: BTreeMap<u64, Vec<&Request>> = BTreeMap::new();
    for request in requests {
        by_hour.entry(request.created / HOUR).or_default().push(request);
    }
    (by_hour.into_iter())
        .map(|(hour, in_hour)| {
            let ran: Vec<f64> = (in_hour.iter())
                .filter_map(|request| Some(request.ran? as f64))
                .collect();
            Hour {
                began: Time(hour * HOUR),
                requests: in_hour.len(),
                took: in_hour.iter().map(|request| request.took).sum(),
                median: median(&ran),
            }
        })
        .collect()
}

/// What a history says of a value: not judged, within its line, or past it, in the units of the history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Young,
    Within,
    Past(f64),
}

fn state_of(value: u64, history: &[(Time, f64)]) -> State {
    match over_line(value, history) {
        Judgment::TooYoung => State::Young,
        Judgment::Within => State::Within,
        Judgment::Past(line) => State::Past(line),
    }
}

/// The values of the hours before the hour of this number, each with when the hour began.
fn earlier_series(hours: &[Hour], index: u64, value: fn(&Hour) -> Option<f64>) -> Vec<(Time, f64)> {
    (hours.iter())
        .filter(|hour| hour.began.0 / HOUR < index)
        .filter_map(|hour| Some((hour.began, value(hour)?)))
        .collect()
}

/// What an hour of a project's fast requests on a machine says against the project's earlier hours there.
#[derive(Clone, Debug, PartialEq)]
pub struct HourStates {
    pub hour: Hour,
    /// The time the jobs took against the hours before, in milliseconds.
    pub took: State,
    /// How many requests began against the hours before.
    pub requests: State,
    /// Their median run time against the hours before, in milliseconds; not judged ([`State::Young`]) where the hour has
    /// none.
    pub median: State,
}

impl HourStates {
    /// Whether the jobs took more of the machine than the line of the earlier hours.
    pub fn past(&self) -> bool {
        matches!(self.took, State::Past(_))
    }
}

/// What the hour of this number says against the hours before it; none where the project began no request in it.
pub fn states(hours: &[Hour], index: u64) -> Option<HourStates> {
    let hour = hours.iter().find(|hour| hour.began.0 / HOUR == index)?;
    Some(HourStates {
        took: state_of(hour.took, &earlier_series(hours, index, |hour| Some(hour.took as f64))),
        requests: state_of(
            hour.requests as u64,
            &earlier_series(hours, index, |hour| Some(hour.requests as f64)),
        ),
        // default: an hour with no known median has nothing to judge by it, as one with too little history has not.
        median: hour.median.map_or(State::Young, |median| {
            state_of(median as u64, &earlier_series(hours, index, |hour| hour.median))
        }),
        hour: hour.clone(),
    })
}

/// What the arrival of a request says of it against the project's requests that came before it.
#[derive(Debug)]
pub struct Arrival<'a> {
    /// The line of the run times of the earlier requests that named the same checks that the request ran past; none where it did not, or the history is
    /// too young.
    pub line: Option<f64>,
    /// The median of those requests' run times; none where there is no earlier request.
    pub median: Option<f64>,
    /// What the request's hour says of the project's jobs on its machine, where they took more of it than the line of
    /// the earlier hours draws; none otherwise.
    pub hour: Option<HourStates>,
    /// The project's requests on the machine that began in the request's hour and named the same checks.
    pub in_hour: Vec<&'a Request>,
}

/// What the arrival of the request says of it, `all` being the project's requests that have come, the request among
/// them: its run time against that of the earlier requests that named the same checks, and its hour on `machine`
/// against the earlier hours there. An hour
/// is judged as it stands, so it can only be low, and a request that is long in an hour that is not is judged on its own.
pub fn judge_arrival<'a>(all: &'a [Request], request: &Request, machine: &str) -> Arrival<'a> {
    let before = |other: &&Request| {
        (other.created, other.work, &other.asking) < (request.created, request.work, &request.asking)
    };
    let same = |other: &&Request| other.checks == request.checks;
    let earlier: Vec<&Request> = all.iter().filter(before).filter(same).collect();
    let ran: Vec<f64> = (earlier.iter()).filter_map(|other| Some(other.ran? as f64)).collect();
    let here: Vec<&Request> = all
        .iter()
        .filter(|other| other.machine.as_deref() == Some(machine))
        .collect();
    let index = request.created / HOUR;
    Arrival {
        line: judge_request(request, &earlier),
        median: median(&ran),
        hour: states(&hours(&here), index).filter(HourStates::past),
        in_hour: (here.iter())
            .copied()
            .filter(|other| other.created / HOUR == index)
            .filter(same)
            .collect(),
    }
}

/// A test the requests asked for, and what asking for it came to.
#[derive(Clone, Debug, PartialEq)]
pub struct NameFact {
    pub name: String,
    /// How many of the requests asked for it.
    pub requests: usize,
    pub works: BTreeSet<WorkNumber>,
    /// The median run time of the requests that asked for it, in milliseconds.
    pub with: f64,
    /// The median run time of the requests that did not; none where every request asked for it.
    pub without: Option<f64>,
}

/// Each test the requests asked for, those that most lengthen a request first: by how much the median run time of the
/// requests that asked for it is past that of the others (past that of all of them where none did not).
pub fn by_name(requests: &[&Request]) -> Vec<NameFact> {
    let all: Vec<f64> = (requests.iter())
        .filter_map(|request| Some(request.ran? as f64))
        .collect();
    let overall = median(&all);
    let names: BTreeSet<&str> = (requests.iter())
        .flat_map(|request| request.names.iter().map(String::as_str))
        .collect();
    let mut facts: Vec<NameFact> = (names.into_iter())
        .filter_map(|name| {
            let (mut with, mut without) = (Vec::new(), Vec::new());
            let mut works = BTreeSet::new();
            for request in requests {
                let Some(ran) = request.ran.map(|ran| ran as f64) else {
                    continue;
                };
                match request.names.iter().any(|asked| asked == name) {
                    true => {
                        with.push(ran);
                        works.insert(request.work);
                    }
                    false => without.push(ran),
                }
            }
            Some(NameFact {
                name: name.to_string(),
                requests: with.len(),
                works,
                with: median(&with)?,
                without: median(&without),
            })
        })
        .collect();
    // default: where every request asked for a test the others it is told from are none, and it stands past nothing.
    let past = |fact: &NameFact| fact.with - fact.without.or(overall).unwrap_or(0.0);
    facts.sort_by(|a, b| past(b).total_cmp(&past(a)).then_with(|| a.name.cmp(&b.name)));
    facts
}

/// What an observation of slow fast requests says: of the project, on the machine, the request that ran past its line,
/// the hour that took more of the machine than its line, the tests asked for in them, and whether the project's results
/// give a time of any test.
pub struct Slow<'a> {
    pub project: &'a str,
    pub machine: &'a str,
    pub now: Time,
    /// The request, the line its run time is past and the median of the earlier requests, in milliseconds.
    pub request: Option<(&'a Request, f64, f64)>,
    pub hour: Option<&'a HourStates>,
    pub names: &'a [NameFact],
    /// Whether no test of the project's requests has a time.
    pub untimed: bool,
}

/// The works as a list of words, the first [`LISTED`] of them, then how many more.
fn works_said(words: &ObservedWords, works: &BTreeSet<WorkNumber>) -> String {
    let shown: Vec<String> = works.iter().take(LISTED).map(|work| work.to_string()).collect();
    match works.len().saturating_sub(LISTED) {
        0 => shown.join(", "),
        left => fill(
            &words.requests_works_more,
            &[("shown", &shown.join(", ")), ("left", &left.to_string())],
        ),
    }
}

/// A number of milliseconds as a span, whole.
fn spanned(millis: f64) -> String {
    span(millis as u64)
}

/// The median run time of an hour, said as not known where no request of the hour has a run time.
fn median_said(words: &ObservedWords, median: Option<f64>) -> String {
    // default: a median not known is said so, in the words for a number not known.
    median.map_or_else(|| words.unknown_number.clone(), spanned)
}

/// The title and the text of the observation of slow fast requests, in the words of the flow. What is listed is
/// bounded by [`LISTED`], and what is left out is counted, with where to read all of it.
pub fn say(words: &ObservedWords, slow: &Slow<'_>) -> (String, String) {
    let title = fill(
        &words.requests_title,
        &[("project", slow.project), ("machine", slow.machine)],
    );
    let mut parts: Vec<String> = Vec::new();
    // A request is judged past its line only where its run time is known.
    if let Some((request, line, usual)) = slow.request
        && let Some(ran) = request.ran
    {
        let jobs: Vec<String> = (request.jobs.iter())
            .take(LISTED)
            .map(|(name, millis)| {
                fill(
                    &words.requests_job,
                    &[("name", name.as_str()), ("took", span(*millis).as_str())],
                )
            })
            .collect();
        parts.push(fill(
            &words.requests_request,
            &[
                ("asking", request.asking.as_str()),
                ("work", request.work.to_string().as_str()),
                ("ran", span(ran).as_str()),
                ("queued", span(request.queued).as_str()),
                ("line", spanned(line).as_str()),
                ("median", spanned(usual).as_str()),
                ("jobs", jobs.join("\n").as_str()),
            ],
        ));
    }
    if let Some(states) = slow.hour {
        let past = |state: State| matches!(state, State::Past(_));
        let line = |state: State| match state {
            State::Past(line) => line,
            State::Within | State::Young => 0.0,
        };
        let kind = match (past(states.requests), states.median) {
            (true, State::Past(_)) => &words.requests_kind_both,
            (true, State::Within | State::Young) => &words.requests_kind_more,
            (false, State::Past(_)) => &words.requests_kind_heavier,
            (false, State::Within) => &words.requests_kind_neither,
            // A median not judged, for no run time or too short a history, is not said to be within its line. A flow
            // kept from before the sentence has none, and says only that nothing is known of what the hour was.
            (false, State::Young) if words.requests_kind_unjudged.is_empty() => &words.unknown_number,
            (false, State::Young) => &words.requests_kind_unjudged,
        };
        let requests = states.hour.requests.to_string();
        let median = median_said(words, states.hour.median);
        let (requests_line, median_line) = (format!("{:.0}", line(states.requests)), spanned(line(states.median)));
        let kind = fill(
            kind,
            &[
                ("requests", requests.as_str()),
                ("requests_line", requests_line.as_str()),
                ("median", median.as_str()),
                ("median_line", median_line.as_str()),
            ],
        );
        parts.push(fill(
            &words.requests_hour,
            &[
                ("ago", span(slow.now.0.saturating_sub(states.hour.began.0)).as_str()),
                ("took", span(states.hour.took).as_str()),
                ("line", spanned(line(states.took)).as_str()),
                ("kind", kind.as_str()),
            ],
        ));
    }
    if !slow.names.is_empty() {
        let lines: Vec<String> = (slow.names.iter())
            .take(LISTED)
            .map(|fact| {
                let versus = match fact.without {
                    Some(without) => fill(&words.requests_versus, &[("without", spanned(without).as_str())]),
                    None => words.requests_alone.clone(),
                };
                fill(
                    &words.requests_name,
                    &[
                        ("name", fact.name.as_str()),
                        ("requests", fact.requests.to_string().as_str()),
                        ("works", works_said(words, &fact.works).as_str()),
                        ("with", spanned(fact.with).as_str()),
                        ("versus", versus.as_str()),
                    ],
                )
            })
            .collect();
        parts.push(format!("{}\n{}", words.requests_names_title, lines.join("\n")));
        let left = slow.names.len().saturating_sub(LISTED);
        if left > 0 {
            parts.push(fill(&words.requests_more, &[("left", left.to_string().as_str())]));
        }
    }
    if slow.untimed {
        parts.push(words.requests_untimed.clone());
    }
    (title, parts.join("\n\n"))
}

/// What the observation of a queue says of the machine's latest hour: the fast jobs of each project that began there, and
/// the full workflows' jobs and the measurements' turns, each against the machine's earlier hours of its own kind.
/// `fast` is each project's requests on the machine, `full` and `held` the milliseconds the jobs of the full workflows
/// took and measurements held the machine, in each hour, by the number of the hour. Where nothing of the hour is in the
/// records, it says that and no more: what is not seen is not said to be idle.
pub fn cause(
    words: &ObservedWords,
    now: Time,
    fast: &[(String, Vec<&Request>)],
    full: &BTreeMap<u64, u64>,
    held: &BTreeMap<u64, u64>,
) -> String {
    let index = now.0 / HOUR;
    let state_said = |state: State, show: &dyn Fn(f64) -> String| match state {
        State::Past(line) => fill(&words.queue_state_past, &[("line", show(line).as_str())]),
        State::Within => words.queue_state_within.clone(),
        State::Young => words.queue_state_young.clone(),
    };
    let mut figures: Vec<String> = Vec::new();
    for (project, requests) in fast {
        let by_hour = hours(requests);
        let Some(states) = states(&by_hour, index) else {
            continue;
        };
        figures.push(fill(
            &words.queue_cause_fast,
            &[
                ("project", project.as_str()),
                ("took", span(states.hour.took).as_str()),
                ("requests", states.hour.requests.to_string().as_str()),
                ("median", median_said(words, states.hour.median).as_str()),
                ("took_state", state_said(states.took, &spanned).as_str()),
                (
                    "requests_state",
                    state_said(states.requests, &|line| format!("{line:.0}")).as_str(),
                ),
                (
                    "median_state",
                    // A median not known is not judged for that, and not for a history too short.
                    (states.hour.median)
                        // default: said as not known, in the words for a number not known.
                        .map_or_else(|| words.unknown_number.clone(), |_| state_said(states.median, &spanned))
                        .as_str(),
                ),
            ],
        ));
    }
    for (what, by_hour) in [(&words.queue_what_full, full), (&words.queue_what_held, held)] {
        let Some(took) = by_hour.get(&index) else {
            continue;
        };
        let earlier: Vec<(Time, f64)> = (by_hour.iter())
            .filter(|(hour, _)| **hour < index)
            .map(|(hour, took)| (Time(hour * HOUR), *took as f64))
            .collect();
        figures.push(fill(
            &words.queue_cause_other,
            &[
                ("what", what.as_str()),
                ("took", span(*took).as_str()),
                ("took_state", state_said(state_of(*took, &earlier), &spanned).as_str()),
            ],
        ));
    }
    match figures.is_empty() {
        true => words.queue_cause_empty.clone(),
        false => fill(&words.queue_cause, &[("figures", figures.join("; ").as_str())]),
    }
}
