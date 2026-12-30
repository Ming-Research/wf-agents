//! The System view of a span of time: the parts of the works put together for the weeks the page asks for, with what the
//! driver keeps of the judgments and the merged checks.

use std::collections::BTreeMap;

use decide::{HaltId, RunId};
use driver::Driver;
use store::WorkNumber;
use work::Time;

use super::part::{Cause, Ended, Of, Part, Parts};
use super::{
    Added, Cancelled, CellSpent, CiWaited, FailedRound, LeftBehind, LevelSpent, Merged, ModelSpent, NightlyUnknown,
    Occupancy, Past, ProjectSpent, RanOn, RedMain, Rest, SentBack, ShortDay, Stop, Stopped, System, TestTimes,
    UnderWay, UnreadableMain, WaitReason, WaitedBy, WaitedFor, Week, WeekWaited, Whole, WorkSpent, rest_of_rounds,
};
use crate::outside::{self, OutsideMain};
use crate::works::{Against, Beside, Broken, Judged, Spent};

/// How long a day is, in milliseconds.
const DAY: u64 = 86_400_000;

/// The day a time falls in ([`ShortDay`]): counted in whole days from the start of the latest week given that begins at
/// it or before, or from 1970 where none is given.
fn day_of(weeks: &[u64], at: u64) -> u64 {
    // default: with no week at or before the time, days are counted from 1970 as the doc says.
    let from = weeks.iter().copied().filter(|start| *start <= at).max().unwrap_or(0);
    from + (at - from) / DAY * DAY
}

/// The days of the load, the latest first: each day of each week given, from when it begins up to now, and these days
/// besides. A day of a week is counted from the week's start, as [`day_of`] counts it.
fn days_of(weeks: &[u64], now: u64, besides: &[u64]) -> Vec<u64> {
    let mut days: std::collections::BTreeSet<u64> = besides.iter().copied().collect();
    let mut starts = weeks.to_vec();
    starts.sort_unstable();
    starts.dedup();
    let until = now.saturating_add(1);
    for (i, start) in starts.iter().enumerate() {
        // default: the latest week has no week after it, and its days run to now.
        let end = starts.get(i + 1).map_or(until, |next| (*next).min(until));
        let mut day = *start;
        while day < end {
            days.insert(day);
            day = day.saturating_add(DAY);
        }
    }
    days.into_iter().rev().collect()
}

impl System {
    /// How the system went over these weeks, the earliest first, until now; over all time where there are none:
    /// worked out from every work's records.
    pub fn of(driver: &Driver, now: Time, weeks: &[u64]) -> Result<System, Broken> {
        System::kept(driver, now, weeks, &mut Parts::default())
    }

    /// How the system went over these weeks ([`System::of`]), from what each work adds to it as these parts keep it,
    /// each brought up to the work as the driver holds it now.
    pub fn kept(driver: &Driver, now: Time, weeks: &[u64], parts: &mut Parts) -> Result<System, Broken> {
        System::kept_with(driver, now, weeks, parts, &[])
    }

    /// How the system went over these weeks ([`System::kept`]), with the days of the load worked out for each day of
    /// the weeks up to now and for these days besides: the days the samples were kept on, which the weeks may not hold.
    pub fn kept_with(
        driver: &Driver,
        now: Time,
        weeks: &[u64],
        parts: &mut Parts,
        sampled_days: &[u64],
    ) -> Result<System, Broken> {
        parts.bring_up(driver, now)?;
        let from = weeks.first().copied();
        let within = |at: u64| from.is_none_or(|from| at >= from);
        let mut system = System {
            now: now.0,
            from,
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: driver.tested().into_iter().map(TestTimes::of).collect(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: driver.red_main().iter().map(RedMain::of).collect(),
            nightly_unknown: driver.nightly_unknown().iter().map(NightlyUnknown::of).collect(),
            unreadable_main: driver.unreadable_main().iter().map(UnreadableMain::of).collect(),
            waited: WaitedFor::default(),
            outside_main: Vec::new(),
            load: crate::load::Load::default(),
            whole: Whole::default(),
        };
        let judged = driver.judged(None, now);
        let mut short_days: BTreeMap<(u64, Option<String>), ShortDay> = BTreeMap::new();
        let mut counted: BTreeMap<u64, Week> = (weeks.iter())
            .map(|&start| {
                (
                    start,
                    Week {
                        start,
                        ..Week::default()
                    },
                )
            })
            .collect();
        let mut by_project: BTreeMap<Option<String>, Spent> = BTreeMap::new();
        let mut by_cell: BTreeMap<(String, String), Spent> = BTreeMap::new();
        let mut by_model: BTreeMap<RanOn, Spent> = BTreeMap::new();
        let mut by_level: BTreeMap<String, Spent> = BTreeMap::new();
        // The span is read from its start, and its crowds from the earliest of its windows: its start, or a day the samples
        // were kept on before it. The parts that end before then read nothing of it, and are not visited.
        let since = from.map(|from| sampled_days.iter().copied().fold(from, u64::min));
        let visited = parts.reaching(since);
        let part_of = |number: &WorkNumber| parts.part(*number);
        for number in &visited {
            let part = part_of(number);
            let (number, work, item) = (*number, part.work, part.item);
            // What of the part the span can show, each list read from its first entry that can fall in it.
            let in_span = part.in_span(from);
            if within(part.added) {
                system.added.push(Added {
                    work,
                    item,
                    at: part.added,
                });
                if let Some(week) = week_of(&mut counted, part.added) {
                    week.added += 1;
                }
            }
            let mut beside = Beside::default();
            for &(at, kind, one) in in_span.beside.iter().filter(|(at, ..)| within(*at)) {
                beside = beside.with(kind, one);
                if let Some(week) = week_of(&mut counted, at) {
                    if kind == work::BesideKind::Ping {
                        week.pinged = week.pinged.with(one);
                    }
                    week.spent = week.spent.with(one.as_no_round());
                }
            }
            system.pinged = system.pinged.with(beside.pinged);
            system.spent = system.spent.with(beside.all().as_no_round());
            for (at, of, processes) in in_span.left_behind.iter().filter(|(at, ..)| within(*at)) {
                system.left_behind.push(LeftBehind {
                    work,
                    item,
                    of: of.clone(),
                    at: *at,
                    processes: *processes,
                });
            }
            for &(at, [stopped, not_started, refused]) in in_span.short_of_time.iter().filter(|(at, _)| within(*at)) {
                let day = day_of(weeks, at);
                let counted = (short_days.entry((day, part.project.clone()))).or_insert_with(|| ShortDay {
                    project: part.project.clone(),
                    day,
                    calls: 0,
                    stopped: 0,
                    not_started: 0,
                    refused: 0,
                });
                counted.calls += 1;
                counted.stopped += stopped;
                counted.not_started += not_started;
                counted.refused += refused;
            }
            let mut of_work = beside.all().as_no_round();
            // The calls and rounds the span can show, in the order the runs hold them.
            for &(at, of) in &in_span.runs {
                let run = &part.runs[at];
                let cell = &run.cell;
                if let Of::Call(k) = of {
                    let call = &run.calls[k];
                    let against = judged.calls.get(&(number, HaltId(call.call)));
                    let time = against.and_then(|against| against.time.as_ref()).map(Against::of);
                    let size = against.and_then(|against| against.size.as_ref()).map(Against::of);
                    match call.done {
                        // A call being withdrawn with its run or its work is not under way.
                        None if call.withdrawn => {}
                        None => system.under_way.push(UnderWay::Call {
                            work,
                            item,
                            cell: cell.clone(),
                            run: run.run,
                            call: call.call,
                            tool: call.tool.clone(),
                            made: call.made,
                            time,
                        }),
                        Some(done) if within(done) => {
                            let past = |against: Option<Against>| against.is_some_and(|a| a.past);
                            if past(time) || past(size) {
                                system.past.push(Past::Call {
                                    work,
                                    item,
                                    cell: cell.clone(),
                                    run: run.run,
                                    call: call.call,
                                    tool: call.tool.clone(),
                                    done,
                                    time,
                                    size,
                                });
                            }
                        }
                        Some(_) => {}
                    }
                }
                if let Of::Round(k) = of {
                    let round = &run.rounds[k];
                    let of_round = judged.rounds.get(&(number, RunId(run.run), round.number));
                    // default: a round with no judgment is unjudged.
                    let shown = of_round.map_or_else(Judged::default, Judged::of);
                    match round.ended {
                        None => system.under_way.push(UnderWay::Round {
                            work,
                            item,
                            cell: cell.clone(),
                            run: run.run,
                            round: round.number,
                            began: round.began,
                            time: shown.time,
                            rest: of_round.and_then(|judged| judged.rest).map(Rest::of),
                        }),
                        Some(ended) if within(ended) => {
                            let past = |against: Option<Against>| against.is_some_and(|a| a.past);
                            if past(shown.cost) || past(shown.time) {
                                system.past.push(Past::Round {
                                    work,
                                    item,
                                    cell: cell.clone(),
                                    run: run.run,
                                    round: round.number,
                                    ended,
                                    judged: shown,
                                });
                            }
                        }
                        Some(_) => {}
                    }
                    if let Some(unmet) = &round.sent_back
                        && within(round.began)
                    {
                        system.sent_back.push(SentBack {
                            work,
                            item,
                            cell: cell.clone(),
                            run: run.run,
                            round: round.number,
                            began: round.began,
                            spent: round.spent,
                            unmet: unmet.clone(),
                        });
                        if let Some(week) = week_of(&mut counted, round.began) {
                            week.sent_back += 1;
                        }
                    }
                    let (Some(ended), Some(spent)) = (round.ended, round.spent) else {
                        continue;
                    };
                    if !within(ended) {
                        continue;
                    }
                    system.spent = system.spent.with(spent);
                    of_work = of_work.with(spent);
                    if let Some(week) = week_of(&mut counted, ended) {
                        week.spent = week.spent.with(spent);
                    }
                    let of_cell = by_cell.entry((part.flow.clone(), cell.clone())).or_default();
                    *of_cell = of_cell.with(spent);
                    let model = by_model.entry(round.on.clone()).or_default();
                    *model = model.with(spent);
                    if let Some(level) = &round.level {
                        let of_level = by_level.entry(level.clone()).or_default();
                        *of_level = of_level.with(spent);
                    }
                    if let Some((why, failure)) = &round.failed {
                        system.failed.push(FailedRound {
                            work,
                            item,
                            cell: cell.clone(),
                            run: run.run,
                            round: round.number,
                            ended,
                            failure: *failure,
                            why: why.clone(),
                            spent,
                        });
                        if let Some(week) = week_of(&mut counted, ended) {
                            week.failed += 1;
                        }
                    }
                }
            }
            if of_work.rounds > 0 || beside.all().rounds > 0 {
                system.by_work.push(WorkSpent {
                    work,
                    item,
                    spent: of_work,
                });
                let project = by_project.entry(part.project.clone()).or_default();
                *project = project.with(of_work);
            }
            match &part.ending {
                Some(Ended::Merged {
                    at,
                    from,
                    reviewed,
                    spent,
                }) if within(*at) => {
                    system.merged.push(Merged {
                        work,
                        item,
                        at: *at,
                        from: *from,
                        reviewed: *reviewed,
                        spent: *spent,
                    });
                    if let Some(week) = week_of(&mut counted, *at) {
                        week.merged += 1;
                    }
                }
                Some(Ended::Cancelled { at, why }) if within(*at) => {
                    system.cancelled.push(Cancelled {
                        work,
                        item,
                        at: *at,
                        why: why.clone(),
                    });
                    if let Some(week) = week_of(&mut counted, *at) {
                        week.cancelled += 1;
                    }
                }
                _ => {}
            }
        }
        // Which commits of each project's main did not come in through the flow, and which merges it does not hold, from
        // what the watch of main last read: each cut to the span and counted in its week.
        for (project, line) in driver.main_lines() {
            let works: Vec<outside::Work> = (parts.kept.values())
                .map(|(_, _, part)| &**part)
                .filter(|part| part.project.as_deref() == Some(project.as_str()))
                .map(Part::for_outside)
                .collect();
            let mut reading = outside::read(line, &works);
            reading.commits.retain(|commit| within(commit.time));
            reading.unreachable.retain(|merge| within(merge.at));
            reading.not_by.retain(|commit| within(commit.time));
            for commit in &reading.commits {
                if let Some(week) = week_of(&mut counted, commit.time) {
                    week.outside_main += 1;
                }
            }
            for merge in &reading.unreachable {
                if let Some(week) = week_of(&mut counted, merge.at) {
                    week.unreachable += 1;
                }
            }
            system.outside_main.push(OutsideMain {
                project: project.clone(),
                cannot: reading.cannot,
                since: reading.since,
                untold: reading.untold,
                commits: reading.commits,
                unreachable: reading.unreachable,
                not_by: reading.not_by,
            });
        }
        system.weeks = counted.into_values().rev().collect();
        // What the works waited for, over the span and in each week: each week from when it begins to when the next does,
        // the latest to now.
        let held = || visited.iter().map(part_of);
        let slots = driver.slots_history();
        let crowds = Crowds::of(held(), since, now.0);
        system.waited = WaitedFor::of(held(), from, now.0, &crowds, slots);
        let starts: Vec<u64> = weeks.to_vec();
        for week in &mut system.weeks {
            let next = starts.iter().find(|start| **start > week.start).copied();
            // default: the last week runs to now.
            week.waited = WeekWaited::of(held(), (week.start, next.unwrap_or(now.0)), now.0, &crowds, slots);
        }
        system.load.days = (days_of(weeks, now.0, sampled_days).into_iter())
            .map(|day| crate::load::LoadDay {
                day,
                occupancy: Occupancy::of(&crowds, (day, day.saturating_add(DAY)), slots),
                recorded: None,
            })
            .collect();
        system.by_project = (by_project.into_iter())
            .map(|(project, spent)| ProjectSpent { project, spent })
            .collect();
        system.by_project.sort_by_key(|p| std::cmp::Reverse(p.spent.usd_micros));
        system.by_cell = (by_cell.into_iter())
            .map(|((flow, cell), spent)| CellSpent { flow, cell, spent })
            .collect();
        system.by_cell.sort_by_key(|c| std::cmp::Reverse(c.spent.usd_micros));
        system.by_model = (by_model.into_iter())
            .map(|(on, spent)| ModelSpent { on, spent })
            .collect();
        system.by_model.sort_by_key(|m| std::cmp::Reverse(m.spent.usd_micros));
        system.by_level = (service::ordered_levels(by_level.keys().cloned()).into_iter())
            .map(|level| LevelSpent {
                spent: by_level[&level],
                level,
            })
            .collect();
        system.by_work.sort_by_key(|w| std::cmp::Reverse(w.spent.usd_micros));
        system.merged.sort_by_key(|x| std::cmp::Reverse(x.at));
        system.cancelled.sort_by_key(|x| std::cmp::Reverse(x.at));
        system.added.sort_by_key(|x| std::cmp::Reverse(x.at));
        system.sent_back.sort_by_key(|x| std::cmp::Reverse(x.began));
        system.failed.sort_by_key(|x| std::cmp::Reverse(x.ended));
        system.past.sort_by_key(|x| std::cmp::Reverse(x.ended()));
        system.under_way.sort_by_key(UnderWay::began);
        system.left_behind.sort_by_key(|x| std::cmp::Reverse(x.at));
        // The latest day first, and on one day the projects in the order of their names.
        system.short_of_time = short_days.into_values().collect();
        system
            .short_of_time
            .sort_by(|a, b| b.day.cmp(&a.day).then_with(|| a.project.cmp(&b.project)));
        // The engine ends once the last round under way has: as the latest of their rests says.
        system.stopping = driver.stopping().map(|stop| Stop {
            since: stop.since.0,
            at_once: stop.at_once,
            rest: rest_of_rounds(&system.under_way),
        });
        system.cut();
        Ok(system)
    }
}

/// How many milliseconds of the stretch from `from` up to `until` fall in the window.
fn within_window(from: u64, until: u64, window: (u64, u64)) -> u64 {
    until.min(window.1).saturating_sub(from.max(window.0))
}

/// The median of the values, the mean of the two in the middle where there are two; none where there are none.
fn median_of(mut values: Vec<u64>) -> Option<u64> {
    values.sort_unstable();
    let n = values.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(values[n / 2]),
        _ => Some((values[n / 2 - 1] + values[n / 2]) / 2),
    }
}

/// What came of the stops of one cause in a window: those that ended in it, each in full, and how much of every stop's
/// time, those going on counted to `now`, lies in it.
#[derive(Default)]
struct Tally {
    total: u64,
    ended: Vec<u64>,
}

impl Tally {
    fn add(&mut self, from: u64, until: u64, open: bool, window: (u64, u64)) {
        self.total += within_window(from, until, window);
        if !open && until >= window.0 && until < window.1 {
            self.ended.push(until - from);
        }
    }

    fn stopped(self) -> Stopped {
        Stopped {
            stops: self.ended.len(),
            total_ms: self.total,
            longest_ms: self.ended.iter().max().copied(),
            median_ms: median_of(self.ended),
        }
    }
}

/// What every work stopped for, by cause, in the window: where a stop is still going on its end is `now`. The stops
/// that works which ended before a wait for a slot was told apart kept as anything else are told apart as `Cause`. Of
/// each part only the stops that can reach the window are read ([`Part::stops_from`]).
fn tallies<'p>(parts: impl Iterator<Item = &'p Part>, window: (u64, u64), now: u64) -> BTreeMap<Cause, Tally> {
    let mut by: BTreeMap<Cause, Tally> = BTreeMap::new();
    for stop in parts.flat_map(|part| part.stops_from(Some(window.0))) {
        let until = if stop.open { now.max(stop.until) } else { stop.until };
        by.entry(stop.cause)
            .or_default()
            .add(stop.from, until, stop.open, window);
    }
    by
}

/// How long the calls and rounds that waited for a run of the project's CI took in the window, as `tallies` counts a
/// stop: those that ended in it, and the time they took within it. Of each part only those that ended at or after the
/// window's start are read ([`Part::ci_from`]).
fn ci_tally<'p>(parts: impl Iterator<Item = &'p Part>, window: (u64, u64)) -> Tally {
    let mut tally = Tally::default();
    for &(from, until) in parts.flat_map(|part| part.ci_from(window.0)) {
        tally.add(from, until, false, window);
    }
    tally
}

/// How many slots of every project together there were in the window at most, and whether the engine kept them from
/// before it began.
fn slots_in(history: &[store::SlotsRecord], window: (u64, u64)) -> (Option<usize>, bool) {
    let steps = together(history);
    let mut most = None;
    for (i, &(at, slots)) in steps.iter().enumerate() {
        // default: the last record of the slots runs on with no end.
        let until = steps.get(i + 1).map_or(u64::MAX, |next| next.0);
        if at < window.1 && until > window.0 {
            most = most.max(Some(slots));
        }
    }
    (most, steps.first().is_some_and(|first| first.0 <= window.0))
}

/// The slots of every project together from each time the engine kept a change of them, in order, one for each time. A
/// record of no project, kept while every project shared one number, is that number, the slots of every project
/// together; from the first record of a project on, the latest of each project are added up. The records kept at one
/// time, as the engine keeps every project's as it starts, are read together.
fn together(history: &[store::SlotsRecord]) -> Vec<(u64, usize)> {
    let mut each: BTreeMap<&str, usize> = BTreeMap::new();
    let mut steps: Vec<(u64, usize)> = Vec::new();
    for record in history {
        let slots = match record.project.as_deref() {
            None => {
                each.clear();
                record.slots
            }
            Some(project) => {
                each.insert(project, record.slots);
                each.values().sum()
            }
        };
        match steps.last_mut() {
            Some(last) if last.0 == record.at.0 => last.1 = slots,
            _ => steps.push((record.at.0, slots)),
        }
    }
    steps
}

/// How many stretches there were at each time, from stretches each from a time to its end (none while under way, which is
/// `now`): the times at which one began, counted up, and one ended, counted down, in order, where one that ends at a time
/// counts before one that begins at it, so that nothing is counted twice at once. Sorted once, it gives the crowd of
/// each window in a pass.
struct Crowd {
    moves: Vec<(u64, i64)>,
}

impl Crowd {
    fn of(stretches: impl Iterator<Item = (u64, Option<u64>)>, now: u64) -> Crowd {
        let mut moves: Vec<(u64, i64)> = Vec::new();
        for (from, until) in stretches {
            // default: a stretch with no end is going on, which is until now.
            let until = until.unwrap_or(now);
            if until > from {
                moves.push((from, 1));
                moves.push((until, -1));
            }
        }
        moves.sort_unstable();
        Crowd { moves }
    }

    /// How many of them overlapped at a time in the window: the average by time, in thousandths of a stretch, and the
    /// most at once.
    fn within(&self, window: (u64, u64)) -> (u64, usize) {
        if window.1 <= window.0 {
            return (0, 0);
        }
        let begun = self.moves.partition_point(|(time, _)| *time <= window.0);
        let mut level: i64 = self.moves[..begun].iter().map(|(_, step)| step).sum();
        let (mut peak, mut area, mut at) = (level, 0_u128, window.0);
        for &(time, step) in self.moves[begun..].iter().take_while(|(time, _)| *time < window.1) {
            area += (level as u128) * u128::from(time - at);
            (level, at) = (level + step, time);
            peak = peak.max(level);
        }
        area += (level as u128) * u128::from(window.1 - at);
        let average = (area * 1000) / u128::from(window.1 - window.0);
        (average as u64, peak as usize)
    }
}

/// A reading of the stretches of a part that can reach a span from a time on ([`Part::taking_from`],
/// [`Part::running_from`]).
type StretchesFrom = fn(&Part, Option<u64>) -> &[(u64, Option<u64>)];

/// How many works held a slot, and how many ran, at each time: from the stretches of every work that kept them.
struct Crowds {
    taking: Crowd,
    running: Crowd,
}

impl Crowds {
    /// The crowds of these parts, read for windows from `since` on: of each part only the stretches that can reach
    /// `since` ([`Part::taking_from`]). A stretch that ended before it is counted neither up nor down in such a window,
    /// so leaving it out changes no window from `since` on. Every stretch where `since` is none.
    fn of<'p>(parts: impl Iterator<Item = &'p Part> + Clone, since: Option<u64>, now: u64) -> Crowds {
        let stretches = |pick: StretchesFrom| {
            Crowd::of(
                parts.clone().flat_map(move |part| pick(part, since).iter().copied()),
                now,
            )
        };
        Crowds {
            taking: stretches(Part::taking_from),
            running: stretches(Part::running_from),
        }
    }
}

impl Occupancy {
    /// How many works held a slot and how many ran in the window, against the slots there were.
    fn of(crowds: &Crowds, window: (u64, u64), history: &[store::SlotsRecord]) -> Occupancy {
        let (taking_avg, taking_peak) = crowds.taking.within(window);
        let (running_avg, running_peak) = crowds.running.within(window);
        let (slots, recorded) = slots_in(history, window);
        Occupancy {
            taking_avg,
            taking_peak,
            running_avg,
            running_peak,
            slots,
            recorded,
        }
    }
}

impl WaitedFor {
    /// What the works waited for from the span's first week, or from the earliest of what they did where it has none,
    /// up to now.
    fn of<'p>(
        parts: impl Iterator<Item = &'p Part> + Clone,
        from: Option<u64>,
        now: u64,
        crowds: &Crowds,
        history: &[store::SlotsRecord],
    ) -> WaitedFor {
        // Where no span is given, the window starts at the earliest thing done, read of every part only then.
        let begins = || {
            (parts.clone())
                .flat_map(|part| part.stops.iter().flatten().map(|stop| stop.from))
                .chain(
                    parts
                        .clone()
                        .flat_map(|part| part.running.iter().flatten().map(|(from, _)| *from)),
                )
                .min()
        };
        // default: with no span and nothing done, the window is empty at now.
        let window = (from.or_else(begins).unwrap_or(now), now);
        let mut by = tallies(parts.clone(), window, now);
        let ci_parts = ci_tally(parts.clone(), window).stopped();
        let queued: Vec<u64> = (parts.clone())
            .flat_map(|part| part.queued_from(window.0).iter())
            .filter(|(at, _)| *at >= window.0 && *at < window.1.saturating_add(1))
            .map(|(_, millis)| *millis)
            .collect();
        WaitedFor {
            by: WaitReason::ALL
                .iter()
                .map(|reason| WaitedBy {
                    reason: *reason,
                    // default: a cause with no stops tallies nothing.
                    stopped: by.remove(&Cause::Wait(*reason)).unwrap_or_default().stopped(),
                })
                .collect(),
            // default: a cause with no stops tallies nothing.
            unseparated: by.remove(&Cause::Unseparated).unwrap_or_default().stopped(),
            ci: CiWaited {
                waited: ci_parts,
                jobs: queued.len(),
                queued_longest_ms: queued.iter().max().copied(),
                queued_median_ms: median_of(queued),
            },
            occupancy: Occupancy::of(crowds, window, history),
            uncounted: parts
                .filter(|part| part.stops.is_none() || part.taking.is_none())
                .count(),
        }
    }
}

impl WeekWaited {
    /// What the works waited for in the week, from when it begins to when the next does, or to now.
    fn of<'p>(
        parts: impl Iterator<Item = &'p Part> + Clone,
        window: (u64, u64),
        now: u64,
        crowds: &Crowds,
        history: &[store::SlotsRecord],
    ) -> WeekWaited {
        let mut by = tallies(parts.clone(), window, now);
        let mut total_ms = [0; WaitReason::ALL.len()];
        for (i, reason) in WaitReason::ALL.iter().enumerate() {
            // default: a cause that no stop of the week has waited no milliseconds.
            total_ms[i] = by.remove(&Cause::Wait(*reason)).map_or(0, |tally| tally.total);
        }
        WeekWaited {
            total_ms,
            ci_ms: ci_tally(parts.clone(), window).total,
            occupancy: Occupancy::of(crowds, window, history),
        }
    }
}

/// The week a time falls in, where the span is cut into weeks: the latest that begins at it or before.
fn week_of(weeks: &mut BTreeMap<u64, Week>, at: u64) -> Option<&mut Week> {
    weeks.range_mut(..=at).next_back().map(|(_, week)| week)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fixtures::{OWNER, SLOT, TURN, part, stop};

    // The stops of each cause that ended in the span are counted once, each in full, however many weeks they cross; the
    // time of every stop in the span, one still going on counted to now, is added up; a work whose waits are not
    // known is counted in `uncounted`, never as one that did not wait. The stops: the owner 0..10 s, 30..60 s and
    // 5..25 s, a slot 10..12 s, the turn from 90 s to now (100 s, the part kept to 95 s), and 40..50 s the work kept
    // before a wait for a slot was told apart. Milliseconds, worked out by hand.
    #[test]
    fn the_stops_of_each_cause_are_counted_where_they_ended_and_their_time_where_it_lies() {
        let mut first = part(
            Some(vec![
                stop(0, 10_000, OWNER, false),
                stop(10_000, 12_000, SLOT, false),
                stop(30_000, 60_000, OWNER, false),
                stop(90_000, 95_000, TURN, true),
            ]),
            Some(vec![(0, Some(40_000))]),
            Some(vec![(0, Some(50_000))]),
        );
        first.ci = vec![(1_000, 5_000), (50_000, 51_000)];
        first.queued = vec![(3_000, 5_000), (60_000, 15_000)];
        let mut second = part(
            Some(vec![
                stop(5_000, 25_000, OWNER, false),
                stop(40_000, 50_000, Cause::Unseparated, false),
            ]),
            Some(vec![(20_000, Some(60_000))]),
            Some(vec![(0, None)]),
        );
        second.ci = vec![(2_000, 8_000), (45_000, 55_000)];
        second.queued = vec![(70_000, 9_000), (150_000, 99_000)];
        let unknown = part(None, None, None);
        let parts = [first, second, unknown];
        let history = [
            store::SlotsRecord {
                project: Some("wf".to_string()),
                slots: 4,
                at: Time(0),
            },
            store::SlotsRecord {
                project: Some("wf".to_string()),
                slots: 6,
                at: Time(70_000),
            },
        ];
        let stopped = |stops, total_ms, median_ms, longest_ms| Stopped {
            stops,
            total_ms,
            median_ms,
            longest_ms,
        };
        let none = stopped(0, 0, None, None);
        let crowds = Crowds::of(parts.iter(), Some(0), 100_000);
        let waited = WaitedFor::of(parts.iter(), Some(0), 100_000, &crowds, &history);
        assert_eq!(
            waited.by,
            [
                WaitedBy {
                    reason: WaitReason::Owner,
                    stopped: stopped(3, 60_000, Some(20_000), Some(30_000)),
                },
                WaitedBy {
                    reason: WaitReason::Items,
                    stopped: none,
                },
                WaitedBy {
                    reason: WaitReason::Slot,
                    stopped: stopped(1, 2_000, Some(2_000), Some(2_000)),
                },
                WaitedBy {
                    reason: WaitReason::Turn,
                    // Going on: its time counts to now, and it is no stop that ended.
                    stopped: stopped(0, 10_000, None, None),
                },
                WaitedBy {
                    reason: WaitReason::Paused,
                    stopped: none,
                },
                WaitedBy {
                    reason: WaitReason::UsageLimit,
                    stopped: none
                },
                WaitedBy {
                    reason: WaitReason::Offline,
                    stopped: none
                },
                WaitedBy {
                    reason: WaitReason::Unavailable,
                    stopped: none
                },
                WaitedBy {
                    reason: WaitReason::HostLimit,
                    stopped: none
                },
                WaitedBy {
                    reason: WaitReason::HostFault,
                    stopped: none
                },
                WaitedBy {
                    reason: WaitReason::NoRunner,
                    stopped: none
                },
            ]
        );
        assert_eq!(waited.unseparated, stopped(1, 10_000, Some(10_000), Some(10_000)));
        assert_eq!(waited.uncounted, 1, "the work whose waits are not known");
        // Four calls and rounds that waited for CI took 4, 1, 6 and 10 s; three jobs said how long they waited for a
        // runner, the one read after the span's end not counted.
        assert_eq!(
            waited.ci,
            CiWaited {
                waited: stopped(4, 21_000, Some(5_000), Some(10_000)),
                jobs: 3,
                queued_median_ms: Some(9_000),
                queued_longest_ms: Some(15_000),
            }
        );
        // The span with no first week begins where the earliest of what the works did does.
        assert_eq!(WaitedFor::of(parts.iter(), None, 100_000, &crowds, &history), waited);
        // Slots held: one from 0 to 20 s, two to 40 s, one to 60 s; ran: two to 50 s, then one, the round under way
        // counted to now.
        assert_eq!(
            waited.occupancy,
            Occupancy {
                taking_avg: 800,
                taking_peak: 2,
                running_avg: 1_500,
                running_peak: 2,
                slots: Some(6),
                recorded: true,
            }
        );
        // The week from 20 to 50 s has only the time of each stop that lies in it, and a stop is counted where it
        // ended: the owner's 30..60 s stop is none of this week's though most of it is.
        let week = (20_000, 50_000);
        assert_eq!(
            WeekWaited::of(parts.iter(), week, 100_000, &crowds, &history),
            WeekWaited {
                total_ms: [25_000, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                ci_ms: 5_000,
                occupancy: Occupancy {
                    taking_avg: 1_666,
                    taking_peak: 2,
                    running_avg: 2_000,
                    running_peak: 2,
                    slots: Some(4),
                    recorded: true,
                },
            }
        );
        // The crowds read from the week's start alone, the stretches that ended before it left out, give the week alike.
        let from_the_week = Crowds::of(parts.iter(), Some(week.0), 100_000);
        assert_eq!(
            WeekWaited::of(parts.iter(), week, 100_000, &from_the_week, &history),
            WeekWaited::of(parts.iter(), week, 100_000, &crowds, &history)
        );
        let ended = tallies(parts.iter(), week, 100_000);
        let count = |cause: Cause| ended.get(&cause).map_or(0, |tally| tally.ended.len());
        assert_eq!(
            [count(OWNER), count(SLOT), count(TURN), count(Cause::Unseparated)],
            [1, 0, 0, 0],
            "only the owner's stop that ended at 25 s ended in the week; the one that ended at its end is the next week's"
        );
    }

    // The slots are known only from when the engine first kept them, a stretch's end that touches the next stretch's
    // start counts the ends first so that nothing is counted twice, and no slots kept is none, not a number.
    #[test]
    fn the_slots_there_were_and_how_many_ran_at_once_are_read_from_what_was_kept_and_from_each_stretch() {
        let kept = |slots: usize, at: u64| store::SlotsRecord {
            project: Some("wf".to_string()),
            slots,
            at: Time(at),
        };
        assert_eq!(slots_in(&[], (0, 100)), (None, false));
        assert_eq!(
            slots_in(&[kept(4, 30)], (0, 100)),
            (Some(4), false),
            "kept from part of the window"
        );
        assert_eq!(slots_in(&[kept(4, 0)], (10, 100)), (Some(4), true));
        assert_eq!(
            slots_in(&[kept(4, 0), kept(6, 70)], (80, 100)),
            (Some(6), true),
            "the latest alone"
        );
        assert_eq!(
            slots_in(&[kept(4, 0), kept(6, 70)], (0, 60)),
            (Some(4), true),
            "none yet set to 6"
        );
        assert_eq!(
            slots_in(&[kept(4, 200)], (0, 100)),
            (None, false),
            "kept only after the window"
        );
        let touching = [(0, Some(10_000)), (10_000, Some(20_000))];
        assert_eq!(Crowd::of(touching.into_iter(), 20_000).within((0, 20_000)), (1_000, 1));
        assert_eq!(Crowd::of([].into_iter(), 20_000).within((0, 20_000)), (0, 0));
        assert_eq!(
            Crowd::of([(0, None)].into_iter(), 0).within((0, 0)),
            (0, 0),
            "a window with no length"
        );
        // Three stretches, the last going on to now (60): over 20..45 two held from the start of it to 30, one to 40, and
        // two to its end, for 20, 10 and 10 of its 25 more, the most at once two.
        let crowd = Crowd::of([(0, Some(30)), (10, Some(50)), (40, None)].into_iter(), 60);
        assert_eq!(crowd.within((20, 45)), (1_600, 2));
        assert_eq!(crowd.within((50, 60)), (1_000, 1), "the one going on alone, to now");
        assert_eq!(
            crowd.within((60, 90)),
            (0, 0),
            "nothing begins at the time the others end"
        );
    }

    // Reference: the migration that kept the project of each row of the slots (db/migrations/
    // 202612061200-keep-the-slots-of-each-project.sql): a row kept while every project shared one number names no
    // project, and is that number, of every project together. From the projects' rows on, the latest of each project are
    // added up, those kept at one time read together. Fails where the old row is read as one project's, is lost, or the
    // rows a start keeps at one time are read one by one.
    #[test]
    fn a_row_every_project_shared_is_the_slots_of_every_project_and_the_projects_rows_are_added_up() {
        let kept = |project: Option<&str>, slots: usize, at: u64| store::SlotsRecord {
            project: project.map(str::to_string),
            slots,
            at: Time(at),
        };
        let history = [
            kept(None, 4, 0),
            kept(Some("firn"), 3, 100),
            kept(Some("wf"), 2, 100),
            kept(Some("wf"), 5, 200),
        ];
        assert_eq!(
            slots_in(&history, (0, 50)),
            (Some(4), true),
            "the number every project shared"
        );
        assert_eq!(
            slots_in(&history, (100, 150)),
            (Some(5), true),
            "the projects' rows of one time read together: never 3 alone"
        );
        assert_eq!(slots_in(&history, (250, 300)), (Some(8), true));
        assert_eq!(slots_in(&history, (0, 300)), (Some(8), true));
        assert_eq!(together(&history), [(0, 4), (100, 5), (200, 8)]);
    }
}
