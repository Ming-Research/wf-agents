// The system and the settings as the pages read them, as `crates/web/src/system.rs` and `crates/web/src/settings.rs`
// give them: the types here follow those, field for field. Every time is in milliseconds since the start of 1970.
//
// The routes:
// - `GET /api/v1/system/charts?from=&before=`: events in a half-open interval, at most seven days per read.
// - `GET  /api/v1/system?weeks=`: how the system went over the weeks given, each by when it begins, the earliest first,
//   until now (`System`). The page cuts the weeks at Monday's midnight in the browser's time zone.
// - `GET  /api/v1/system/under-way`: what the calls of each agent's round under way have come to so far (`Going`),
//   read each time the stream of changes says `going`.
// - `GET  /api/v1/system/works-spent?days=`: what the works that ended a round in the last days spent in all their lives,
//   as the budget counts it (`WorksSpent`); none where no such work spent anything.
// - `GET  /api/v1/settings`: the installation's settings as their file writes them, and each project's checkout and why
//   the engine holds it, where it does (`SettingsPage`).
// - `POST /api/v1/settings`: the owner's change of a few keys (`SettingsChange`), answered with what changed (`Saved`).
// - `GET  /api/v1/settings/accounts`: the accounts of every agents' program, as the engine holds them, and what each
//   program an account may be added for says of its accounts (`AccountsPage`).
// - `POST /api/v1/settings/accounts`: the owner adds, for the program they name (with a token, or with a login directory
//   signed in), takes or removes one, marks one open to moves (the engine may take it at a usage limit) or closed to
//   them (`AccountAsked`), answered with what came of it (`AccountDone`). A token is sent once, as an account is
//   added, and no answer holds one.
// - `POST /api/v1/settings/accounts/look`: the owner opens the accounts, and the engine looks under each whose usage it
//   last heard of long enough ago, answering at once with their names (`Looking`); the stream of changes says the
//   accounts changed as each look ends.
//
// The pages reach them through a context, which a test sets to its own source, and which the page's address with
// `?fixtures` sets to the fixtures (fixtures.ts), with `&projects=N` naming N projects.

import { createContext, useContext } from 'react';

import type { ChartReader } from './series';
import { read } from '../api';
import { projectsAsked, usesFixtures } from '../mock-data';
import type { Against, Failure, Judged, Line, Refusal, Spent, Unmet, UsageCeilingReason } from '../works-api';

export interface Week {
  /// When it begins, as the page gave it.
  start: number;
  /// What its rounds and its keep-warm pings took: `rounds` counts the rounds alone.
  spent: Spent;
  /// What the keep-warm pings that ended in it took, each counted as a round. Absent from an engine that keeps none.
  pinged?: Spent;
  merged: number;
  cancelled: number;
  added: number;
  sentBack: number;
  failed: number;
  /// The commits of main committed in it that did not come in through the flow, of the projects the engine can say it of.
  outsideMain: number;
  /// The merges recorded in it that main does not hold, of the projects the engine can say it of.
  unreachable: number;
  /// What the works waited for in it. Absent from an engine that does not say.
  waited?: WeekWaited;
}

/// Why a work stopped for a time, as the engine keeps what a work's time went to: for the owner, for the items its item
/// depends on, for a slot, for the turn to check and merge, or for a pause.
export type WaitReason =
  | 'owner' | 'items' | 'slot' | 'turn' | 'paused'
  | 'usageLimit' | 'offline' | 'unavailable' | 'hostLimit' | 'hostFault' | 'noRunner';

/// How often and how long works stopped for one cause: the stops that ended in the stretch, and the time they took
/// within it, a stop still going on counted up to now but not as one; the median and the longest of the stops that
/// ended, none where none ended.
export interface Stopped {
  stops: number;
  totalMs: number;
  medianMs: number | null;
  longestMs: number | null;
}

export interface WaitedBy extends Stopped {
  reason: WaitReason;
}

/// How long the works waited for the project's CI: the calls and rounds that waited for a run and ended, and how long the
/// jobs of those runs that said it waited for a runner.
export interface CiWaited extends Stopped {
  jobs: number;
  queuedMedianMs: number | null;
  queuedLongestMs: number | null;
}

/// How many works held a slot and how many ran, over a stretch: the average, in thousandths of a work, weighted by time,
/// and the most at once; against the most slots there were, none where the engine kept none in the stretch, and whether
/// it kept them from before the stretch began.
export interface Occupancy {
  takingAvg: number;
  takingPeak: number;
  runningAvg: number;
  runningPeak: number;
  slots: number | null;
  recorded: boolean;
}

/// What the samples of the engine's load say of one day, summed: how many minutes were sampled and how long they cover,
/// the requests the pages made and how they went, the processor the engine's own process used, and how long its loop
/// was busy.
export interface Recorded {
  minutes: number;
  spanMs: number;
  requests: number;
  failures: number;
  aborted: number;
  totalMs: number;
  cpuMs: number;
  /// The processor of the busiest sampled minute, in thousandths of a core.
  busiestCpuMilli: number;
  loopBusyMs: number;
  /// The longest the loop took one thing in a minute, the greatest of the day's.
  loopLongestMs: number;
}

/// One day of the engine's load: the slots and works worked out of the works' records, and what the samples say, none
/// where none was kept on the day.
export interface LoadDay {
  day: number;
  occupancy: Occupancy;
  recorded: Recorded | null;
}

/// What the pages asked of one route over the span.
export interface RouteLoad {
  method: string;
  route: string;
  requests: number;
  failures: number;
  aborted: number;
  totalMs: number;
  maxMs: number;
}

/// How the engine's own load went over the span, the latest day first; and why the samples could not be read, where they
/// could not.
export interface Load {
  days: LoadDay[];
  routes: RouteLoad[];
  unreadable: string | null;
}

/// How long the works stopped for each cause, in the order of `WAIT_REASONS` and then `OUTSIDE_WAIT_REASONS`.
export interface WeekWaited {
  totalMs: number[];
  ciMs: number;
  occupancy: Occupancy;
}

/// What the works waited for over the span.
export interface Waited {
  by: WaitedBy[];
  /// Waits whose causes the records cannot establish, including older unseparated waits.
  unseparated: Stopped;
  ci: CiWaited;
  occupancy: Occupancy;
  /// How many of the works the span reaches the waits and the slots are not known of.
  uncounted: number;
}

/// What the works of one project's items spent: the project by the name the installation's settings give it, none for
/// the items added before items had projects.
export interface ProjectSpent {
  project: string | null;
  /// What their rounds, keep-warm pings and forks that ended in the span took: `rounds` counts the rounds alone.
  spent: Spent;
}

export interface CellSpent {
  flow: string;
  cell: string;
  spent: Spent;
}

/// What a round ran on: an agent's round's model, the engine's own act, which runs on none, or an agent's round kept
/// before the tries of a round were recorded, whose model is not known.
export type RanOn = { kind: 'model'; model: string } | { kind: 'act' } | { kind: 'notRecorded' };

export interface ModelSpent {
  on: RanOn;
  spent: Spent;
}

/// What the rounds that ran at one level took.
export interface LevelSpent {
  level: string;
  spent: Spent;
}

export interface WorkSpent {
  work: number;
  item: number;
  /// What its rounds and keep-warm pings that ended in the span took: `rounds` counts the rounds alone.
  spent: Spent;
}

export interface Merged {
  work: number;
  item: number;
  at: number;
  /// When its first round began.
  from: number | null;
  /// What all its rounds and keep-warm pings took: `rounds` counts the rounds alone.
  spent: Spent;
}

export interface Cancelled {
  work: number;
  item: number;
  at: number;
  why: string | null;
}

export interface Added {
  work: number;
  item: number;
  at: number;
}

/// A round given back what the round before it handed in: what it took, none while it is under way, and why what came
/// back was sent back, as the round was told it and the work's page gives it.
export interface SentBack {
  work: number;
  item: number;
  cell: string;
  run: number;
  round: number;
  began: number;
  spent: Spent | null;
  unmet: Unmet[];
}

export interface FailedRound {
  work: number;
  item: number;
  cell: string;
  run: number;
  round: number;
  ended: number;
  failure: Failure;
  why: string;
  spent: Spent;
}

/// How the system went over a span, the latest first in every list, the costliest first in every list by cost.
export interface System {
  now: number;
  /// When the span begins: its first week.
  from: number | null;
  /// What the span's rounds and keep-warm pings took: `rounds` counts the rounds alone.
  spent: Spent;
  /// What the keep-warm pings that ended in the span took, each counted as a round. Absent from an engine that keeps
  /// none.
  pinged?: Spent;
  weeks: Week[];
  /// By the project of the item whose work it was: the projects together spent what the span did.
  byProject: ProjectSpent[];
  byCell: CellSpent[];
  byModel: ModelSpent[];
  /// By the level an agent's round ran at, the levels in the order the engine keeps them in: the engine's own acts and
  /// rounds with no level recorded are in none.
  byLevel: LevelSpent[];
  byWork: WorkSpent[];
  merged: Merged[];
  cancelled: Cancelled[];
  added: Added[];
  sentBack: SentBack[];
  failed: FailedRound[];
  /// What ended in the span past the line of its history, the latest first.
  past: Past[];
  /// The tries of the span whose program left processes running in its group as it ended, which were stopped, the
  /// latest first: the view draws none of them, and counts them in `whole`.
  leftBehind: LeftBehind[];
  /// The rounds and the calls of tools under way now, the oldest first, each with how long it has taken so far against
  /// its line.
  underWay: UnderWay[];
  /// The latest merged checks of each project, across all dates. The chart uses the longest recorded job per check.
  tests?: TestTimes[];
  /// The stop the engine was asked for, while it stands, with how much longer it is expected to run. Absent from an
  /// engine that keeps none.
  stopping?: Stop | null;
  /// Each project whose main is red on a test, as the checks the engine ran on main's head say: the projects in the order
  /// of their names, none where none is. Absent from an engine that does not say.
  redMain?: RedMain[];
  /// Each nightly workflow of a project the engine cannot say as it is: one that has not run on main as it usually does,
  /// one that ran once, and one GitHub could not be read for, with why, in the order of the projects' names and the
  /// workflows'. A nightly workflow that failed is in `redMain`. Absent from an engine that does not say.
  nightlyUnknown?: NightlyUnknown[];
  /// Each project whose main's head the engine could not read at its latest look: the projects in the order of their
  /// names, none where none is. Absent from an engine that does not say.
  unreadableMain?: UnreadableMain[];
  /// For each project whose main the engine reads, in the order of the projects' names: the commits of the span that did
  /// not come in through the flow and the merges of the span that its main does not hold, or why the engine cannot say.
  /// Absent from an engine that does not say.
  outsideMain?: OutsideMain[];
  /// What the works waited for over the span, how long CI took them, and how many slots they held. Absent from an engine
  /// that does not say.
  waited?: Waited;
  /// How the engine's own load went over the span, day by day and route by route. Absent from an engine that does not
  /// say.
  load?: Load;
  /// What the view shows of the long lists above as wholes, worked out by the engine from them before it cut each to
  /// its first `LISTED` rows.
  whole: Whole;
}

/// A try whose program left processes running in its group as it ended: of which work and item, when, and how many.
export interface LeftBehind {
  work: number;
  item: number;
  at: number;
  processes: number;
}

/// How many rows of each long list of the span the engine gives: the first, in the list's order, which is all the view
/// draws of one.
export const LISTED = 50;

/// What the view shows of the span's long lists as wholes: how many rows each has, and what is worked out from all.
export interface Whole {
  counts: Counts;
  /// What a work merged in the span took on average; none where none merged.
  mergedAverage: MergedAverage | null;
  /// What the rounds sent back took together; a round still under way adds nothing.
  sentBackSpent: Spent;
  /// What the rounds that failed took together.
  failedSpent: Spent;
  /// The rounds sent back, by item: the items most sent back first, and of as many the one sent back latest first; the
  /// first `LISTED`, `counts.sentBackItems` counting them all.
  sentBackByItem: ItemSentBack[];
}

/// How many rows each long list of the span has.
export interface Counts {
  merged: number;
  cancelled: number;
  added: number;
  sentBack: number;
  failed: number;
  byWork: number;
  past: number;
  leftBehind: number;
  /// The items whose rounds were sent back.
  sentBackItems: number;
}

/// What a work merged in the span took on average: from its first round to its merge, of the works whose first round
/// is known (none where none is), and its cost over its whole life; each rounded to the nearest whole.
export interface MergedAverage {
  tookMs: number | null;
  usdMicros: number;
}

/// A name with how many of an item's rounds sent back it holds of: a reason by its key and the block or name it is
/// about, or a cell.
export interface Counted {
  name: string;
  rounds: number;
}

/// What one item's rounds sent back in the span come to: how many there were; each reason they were told, by its key
/// in `[faults]` of `agents/return/sent_back.toml` and what it is about, with how many of them were told it; each cell
/// they ran, with how many ran it; what they took, the rounds still under way counted in `underWay` and not in
/// `spent`; when the latest began; and the work of the latest, which the item's row opens.
export interface ItemSentBack {
  item: number;
  work: number;
  rounds: number;
  reasons: Counted[];
  cells: Counted[];
  spent: Spent;
  underWay: number;
  latest: number;
}

/// Why the engine cannot say which commits of a project's main came in through the flow: its commits could not be read,
/// since when the looks have failed (the first of the run that did) and why the latest did; or the project's host has no
/// pull requests to say how a commit came in.
export type Cannot = { kind: 'unreadable'; since: number; why: string } | { kind: 'without' };

/// A commit of a project's main that did not come in through the flow: by the pull requests the host says it came in
/// by, none where it came in by none.
export interface OutsideCommit {
  sha: string;
  time: number;
  author: string;
  subject: string;
  pulls: number[];
}

/// A commit main holds, by any parent, that is not by the installation's identity, which every commit of the works is
/// by: who wrote it and who committed it, each as git writes them, `Name <email>`.
export interface NotByCommit {
  sha: string;
  /// When it came into main: when the commit of main's first-parent line that brought it in was committed.
  time: number;
  author: string;
  committer: string;
  subject: string;
}

/// A work the engine merged and kept no pull request for, so that the commit it put on main cannot be told.
export interface Untold {
  work: number;
  item: number;
  at: number;
}

/// A work recorded as merged, by the engine or ended as merged outside it, whose pull request is the pull request of no
/// commit of main, with what whoever ended the item said of it, where they said it.
export interface UnreachableMerge {
  work: number;
  item: number;
  at: number;
  pull: number;
  by: 'engine' | 'outside';
  why?: string;
}

/// What the engine says of one project's main over the span: the lists are empty where it cannot say.
export interface OutsideMain {
  project: string;
  cannot?: Cannot;
  /// When commits are counted from; absent where there is no such time.
  since?: number;
  untold: Untold[];
  commits: OutsideCommit[];
  unreachable: UnreachableMerge[];
  /// The commits main holds that are not by the installation's identity; absent from an engine that does not say.
  notBy?: NotByCommit[];
}

/// The main branch of a project is red: the tests, checks and workflows that fail on its head, since when the earliest
/// of those failures began, and the works of the project that wait for main to pass, by number.
export interface RedMain {
  project: string;
  since: number;
  tests: RedTest[];
  /// The checks the project's fast workflow runs by name that fail on its head. Left out where none does.
  checks?: RedCheck[];
  /// The full workflows that fail on its head. Left out where none does.
  workflows?: RedWorkflow[];
  waiting: number[];
  /// The nightly workflows of the project that failed on main, which no work waits for. Left out where none did.
  nightly?: NightlyRed[];
}

/// A nightly workflow of a project that failed on main: the run its latest result that judged anything is, and why it
/// failed as far as the engine read it.
export interface NightlyRed {
  workflow: string;
  /// Where a person sees the run.
  url: string;
  /// The commit of main the run ran on.
  commit: string;
  /// When the run ended.
  ended: number;
  jobs: NightlyJob[];
  /// Why the jobs of the run could not be read, where they could not: `jobs` then says nothing of which failed.
  jobsUnreadable?: string;
  failed: NightlyTest[];
  /// The units the run did not build, so that none of their tests ran.
  unbuilt: NightlyUnbuilt[];
  /// How many failed tests more the run had than `failed` names.
  more?: number;
  /// Why the run's results could not be read, where they could not: the tests that failed are then not known.
  testsUnreadable?: string;
}

/// A job of a failed nightly run that failed, and the end of what the step that failed it printed, where it has no
/// failed test of its own to say why.
export interface NightlyJob {
  name: string;
  url?: string;
  tail?: string;
}

export interface NightlyTest {
  unit: string;
  name: string;
}

export interface NightlyUnbuilt {
  unit: string;
  why: string;
}

/// Why the engine cannot say a nightly workflow as it is.
export type NightlyReason =
  /// It has not run on main as it usually does, and why; when it last ran, where it did.
  | { kind: 'notRun'; why: string; last?: number }
  /// It ran once and passed: with one run there is no gap to tell by whether it runs as it usually does.
  | { kind: 'cadenceUnknown' }
  /// GitHub could not be read for it, and why; whether the cause passes by itself, which the engine waits out.
  | { kind: 'unreadable'; why: string; held: boolean };

/// A nightly workflow of a project the engine cannot say as it is, since when.
export interface NightlyUnknown {
  project: string;
  workflow: string;
  since: number;
  reason: NightlyReason;
}

/// The head of a project's main branch could not be read: since when the looks at it have failed (the time of the first
/// of the run of looks that did), and why the latest did.
export interface UnreadableMain {
  project: string;
  since: number;
  why: string;
}

/// A test that is red on the head of main: its unit and name, and the head it was red on.
export interface RedTest {
  unit: string;
  name: string;
  head: string;
  /// Where it passed there and is red only as it took longer than the project's limit for one test: what it took, and
  /// the limit, absent where the engine read none, both in milliseconds. Absent where it failed.
  overLimit?: { millis: number; limit?: number };
}

/// A check the project's fast workflow runs by name that fails on the head of main: its name and the head it failed on.
export interface RedCheck {
  name: string;
  head: string;
}

/// A full workflow that fails on the head of main: its name and the head it failed on.
export interface RedWorkflow {
  name: string;
  head: string;
}

/// What the merged checks of a project say of the time of its tests and jobs; each work named is the one whose merge
/// the thing was measured at.
export interface TestTimes {
  project: string | null;
  /// How many merged checks the project has.
  checks: number;
  /// What each machine's merged checks say: how many there are, and where the latest stands against the ones before it:
  /// too few before it to judge, none of its tests in every one of them, or what the tests it shares with them took.
  machines: {
    machine: string;
    checks: number;
    standing:
      | { kind: 'tooFew' }
      | { kind: 'unshared' }
      | { kind: 'judged'; work: number; sum: number; median: number; line: number; tests: number; slower: boolean };
  }[];
  /// The latest merges, the earliest first.
  merges: {
    work: number;
    jobs: { name: string; millis: number }[];
    testsMillis: number;
    added: number;
    addedMillis: number;
  }[];
}

/// A stop of the engine that stands: since when it was asked for, whether at once, and how much longer the engine is
/// expected to run, which is the longest rest of the rounds under way.
export interface Stop {
  since: number;
  atOnce: boolean;
  rest: Rest;
}

/// How much longer something under way is expected to take, by its history: about this many milliseconds more, or
/// longer than anything of its history took.
export type Rest = { kind: 'expected'; ms: number } | { kind: 'longer' };

/// What ended past the line of its history: a round whose cost or time went past its line, and a call of a tool whose
/// time or whose result's size did.
export type Past =
  | { kind: 'round'; work: number; item: number; cell: string; run: number; round: number; ended: number; judged: Judged }
  | {
      kind: 'call';
      work: number;
      item: number;
      cell: string;
      run: number;
      call: number;
      tool: string;
      done: number;
      time: Against | null;
      size: Against | null;
    };

/// What is under way, with how long it has taken so far against its line, where enough of its kind tell one, and an
/// agent's round with the other lines it is judged by as it runs.
export type UnderWay =
  | {
      kind: 'round';
      work: number;
      item: number;
      cell: string;
      run: number;
      round: number;
      began: number;
      time: Against | null;
      /// How much longer it is expected to take. Absent from an engine that says none.
      rest?: Rest | null;
    }
  | {
      kind: 'call';
      work: number;
      item: number;
      cell: string;
      run: number;
      call: number;
      tool: string;
      made: number;
      time: Against | null;
    };

/// A measure of a round under way, with the line the run guard or the history of its model judges it by where the
/// history gives one; `past` as the engine judges it.
export interface Figure {
  value: number;
  line: Line | null;
  past: boolean;
}

/// What the calls of an agent's round under way have come to so far, each none before a call tells it: the whole prompt
/// of the latest call in tokens, the tokens the context has grown by over the round, for each call after the first
/// (from the second call) and for each thousand characters of the message the round was given, and what the calls cost in millionths of a dollar, priced from the calls.
export interface Going {
  work: number;
  run: number;
  round: number;
  context: number | null;
  added: Figure | null;
  perCall: Figure | null;
  perThousandChars: Figure | null;
  cost: Figure | null;
}

/// What kind of value the page may change a key to: a name on one line, a whole number, one of the levels, a number of
/// dollars a million tokens, a number of dollars (each none below nothing), one of the projects, a list of names on one
/// line each, or one of the efforts a round may run at.
export type Change =
  | { kind: 'name' }
  | { kind: 'count' }
  | { kind: 'level' }
  | { kind: 'price' }
  | { kind: 'dollars' }
  | { kind: 'project' }
  | { kind: 'names' }
  | { kind: 'effort' };

/// What the engine takes for a key the file leaves out: a value as TOML writes it; none, where leaving it out is a state of
/// its own, such as no budget or the top level; or, where the engine refuses a file that leaves it out, nothing is given.
export type Fallback = { kind: 'value'; value: string } | { kind: 'unset' };

export interface SettingsKey {
  /// The key within its table.
  key: string;
  /// Its value as the file writes it; none where the file leaves it out.
  written: string | null;
  /// The value the engine runs with, where it is not the one written; none where it is.
  running: string | null;
  change: Change | null;
  /// What the engine takes where the file leaves it out. Absent where the engine refuses a file without it, or the page
  /// does not change it.
  default?: Fallback;
  /// The least a count may be, as the engine's reading of the file takes it. Absent where the engine names none.
  least?: number;
  /// The key whose value this key's may not pass, by its path. Absent where the engine names none.
  atMost?: string;
}

export interface SettingsTable {
  /// Its name as its header writes it; empty for the keys before the first header.
  name: string;
  leftOut: boolean;
  keys: SettingsKey[];
}

export interface SettingsPage {
  file: string;
  /// The file's text as it was read, by a digest of it: a change is made against it.
  base: string;
  /// Why the file as it is now does not read as settings; none where it does.
  unreadable: string | null;
  /// The file's tables, but the projects', which are each project's own.
  tables: SettingsTable[];
  levels: string[];
  /// The lines of the flows whose rounds run above their item's level, each by its name as the flow's file writes it.
  raisedLines: RaisedLine[];
  /// The agents' programs the engine knows, with what the page says of the keys of each one's table.
  programs: ProgramFacts[];
  /// The reasoning efforts a round may run at, the least first.
  efforts: string[];
  /// What each agents' program asked since the engine started said of the models it runs.
  models: ProgramModels[];
  /// How the directory the file is in keeps it in git; none where it does not.
  git: { committed: boolean } | null;
  /// The projects, in the order of their first tables among the file's: those the file names, then those the engine
  /// runs that it leaves out.
  projects: ProjectSettings[];
}

/// A line of a flow whose rounds run above their item's level.
export interface RaisedLine {
  line: string;
  /// How many levels above its item's its rounds run at, as the line's file writes it (`levels_above`). Holding it
  /// down to the highest level rounds may run at is the page's, from the settings it shows.
  above: number;
}

/// The models an agents' program said it runs, as it was last asked.
export interface ProgramModels {
  program: string;
  /// The models of its latest answer, in its own order, each with the efforts of the page's a round of it may run at.
  models: { name: string; efforts: string[] }[];
  /// When it gave them, in milliseconds since 1970; none where it has not answered.
  saidAt: number | null;
  /// Why the latest asking gave no list, where it gave none: `models` are then those of the answer before it.
  failed: string | null;
}

/// An agents' program the engine knows, with what the page needs of the keys of its table.
export interface ProgramFacts {
  name: string;
  /// Whether the program reports no cost of its rounds, so that the file gives the prices of each of its levels'
  /// models: a level of one is changed to a model together with its prices, where the file gives none of it.
  priced: boolean;
  /// The least and the most tokens the program takes as the context at which it compacts a session.
  compactRange: [number, number];
  /// Whether the program has accounts that are a login, besides those that are a token.
  logins: boolean;
  /// How many minutes the program's service keeps a session in its prompt cache: a session is kept warm for fewer. None
  /// for a program that keeps none.
  cacheMinutes: number | null;
}

/// A project's settings: its tables of the installation's file, `[projects.<name>]` and those under it, and what the
/// engine says of its checkout and of its declaration.
export interface ProjectSettings {
  name: string;
  tables: SettingsTable[];
  /// Whether the checkout the file gives is a git checkout that has the main branch it gives. Absent where the file gives
  /// no checkout or no main branch of the project.
  checkout?: Checkout;
  /// Why the engine holds the project, whose works pause, in its words. Absent where it does not.
  held?: string;
}

/// What git says of a project's checkout: whether the directory is a git checkout with the main branch, and, where it
/// is not, why, in git's words.
export interface Checkout {
  found: boolean;
  why?: string;
}

/// What the works that ended a round in the last days spent in all their lives, as the budget counts it, in millionths
/// of a dollar: how many they are, the median, the ninth decile and the largest, and how many of them have calls whose
/// price is not known, so that they spent more.
export interface WorksSpent {
  works: number;
  medianUsdMicros: number;
  ninthDecileUsdMicros: number;
  mostUsdMicros: number;
  unpricedWorks: number;
}

/// What the owner chooses for the running scope as the engine restarts: it stays as it stands, or nothing is open until
/// the owner starts the engine.
export type OnRestart = 'GoOn' | 'Held';

export interface SettingsChange {
  base: string;
  /// A key's new value, or null to leave it out of the file again, where the engine takes what it takes for a key left out.
  set: { key: string; value: string | number | string[] | null }[];
}

export interface Saved {
  said: string;
  committed: boolean;
  /// The projects the engine would hold as it starts on what was written, each with why. Absent where it would hold none.
  held?: string[];
  /// Why the engine could not put what was written in force; the file is written all the same. Absent where the engine
  /// runs with what the file gives.
  notInForce?: string;
}

export interface Account {
  name: string;
  /// The agents' program the owner added it for, by its name.
  program: string;
  /// When it was added.
  added: number;
  /// Whether its credential is a login directory, which the program renews the sign-in of itself, and not a token.
  login: boolean;
  /// Whether the account is open to moves: the engine may take it at a usage limit. An account added is open.
  openToMoves: boolean;
  /// Until when its token lasts; none where a token has no end, and for an account of a login directory.
  lasts: number | null;
  /// Whether the account is at its usage limit now, by what the service last said of it and the limit the engine's rounds
  /// met, and until when, where a reset still to come was said; none where it is not.
  limited: { resets: number | null; ceiling?: UsageCeilingReason } | null;
  ceilings?: { window: string; percent: number; readingValidUntil?: number }[];
  /// What the agents' service last said of its usage.
  usage: AccountUsage;
}

/// What the agents' service last said of an account's usage: each window it named, and when the engine took that reading,
/// none where no window was named; whether a look under it is under way, and when the latest look under it ended, none
/// where none has since the engine started; why the latest look under it failed, where it did, and whether that was the
/// program that could not run under the account (what a new sign-in of a login mends, which a network that is down is
/// not); and why the program's own read of its usage in the latest look could not be made or read, where the look made
/// it and it failed.
export interface AccountUsage {
  windows: UsageWindow[];
  readAt: number | null;
  looking: boolean;
  lookedAt: number | null;
  failed: string | null;
  notRead: string | null;
  cannotRun: boolean;
}

/// A window of an account's usage, by the name the service gives it: how much of it is used, from 0 to 1, and when it
/// resets, where the service says; whether the service lets the account's calls through in it without a warning, and
/// whether it refuses them (one neither allowed nor refused lets them through with a warning); and whether it is the
/// window an unused quota is lost at, the account's week.
export interface UsageWindow {
  name: string;
  /// When the engine took this window's reading: each window keeps what it was last said as.
  readAt?: number | null;
  utilization: number | null;
  resets: number | null;
  allowed: boolean;
  refused: boolean;
  lapses: boolean;
}

/// A change of the account the agents run under: at this time the account `to` was taken, which the agents ran under in
/// place of the account `from`, by the owner or by the engine at a usage limit; of one the engine took, `leftResets` is
/// when the usage limit of the account it left resets, where it was said and was still to come.
export interface AccountMove {
  at: number;
  from: string | null;
  to: string;
  by: 'owner' | 'engine';
  leftResets: number | null;
  leftCeiling?: UsageCeilingReason;
}

export interface AccountsPage {
  /// The time now, by the engine's clock.
  now: number;
  /// The accounts added and not removed, of every program, in the order they were added.
  accounts: Account[];
  /// The account the agents run under; none where none is in use, and no agent's round runs.
  inUse: string | null;
  /// Whether the owner has let the engine move to another account at the usage limit of the one in use.
  movingOn: boolean;
  /// Every account taken in the last seven days, by the owner or by the engine, newest first.
  moves: AccountMove[];
  /// The agents' programs an account may be added for, in the order of their names.
  programs: AccountProgram[];
  /// Why no account can be added now, as where what keeps the tokens is missing; none where one can.
  closed: string | null;
}

/// What an agents' program says of the accounts added for it.
export interface AccountProgram {
  name: string;
  /// How the owner gets a token to add, as the program says it, each command in it between backticks.
  adding: string;
  /// The command that signs the program in in the login directory of an account, with `{name}` where the account's
  /// name goes; none where the program has no accounts of that kind.
  login: string | null;
  /// Whether the program says the usage of an account added with a token, and of one added with a login directory; the
  /// page does not say "not seen" of an account whose program never does.
  usageByToken: boolean;
  usageByLogin: boolean;
}

/// The accounts the engine looks under as the owner opens them.
export interface Looking {
  looking: string[];
}

/// What the owner does to an account, or lets the engine do at a usage limit.
export type AccountAsked =
  | { kind: 'add'; program: string; name: string; token: string }
  | { kind: 'addLogin'; program: string; name: string }
  | { kind: 'take'; name: string }
  | { kind: 'remove'; name: string }
  | { kind: 'setOpenToMoves'; name: string; open: boolean }
  | { kind: 'setUsageCeiling'; name: string; window: string; percent: number | null }
  | { kind: 'setMovingOn'; on: boolean };

/// What came of it: of an account added, whether its token is at its usage limit and when that resets; of one removed,
/// why its token could not be let go of, where it could not.
export interface AccountDone {
  atLimit: boolean;
  resets: number | null;
  notLetGo: string | null;
}

async function post(path: string, body: unknown): Promise<Response> {
  const response = await fetch(path, {
    method: 'POST',
    headers: { 'content-type': 'application/json', accept: 'application/json' },
    body: JSON.stringify(body),
  });
  if (!response.ok) {
    // default: the error is thrown below either way, with the reason where there is one, else the path and the status.
    const refusal = (await response.json().catch(() => null)) as Refusal | null;
    // default: the engine's reason where it gave one, else the path and the status; the error is thrown either way.
    throw new Error(refusal?.error ?? `${path} answered ${response.status}`);
  }
  return response;
}

async function send<T>(path: string, body: unknown): Promise<T> {
  return (await (await post(path, body)).json()) as T;
}

/// A request the engine answers with no body (204), as it does a restart.
async function sendOnly(path: string, body: unknown): Promise<void> {
  await post(path, body);
}

/// What the system's and the settings' views read and send.
export interface SystemSource {
  /// A source of weekly totals alone cannot give the individual instants on the timeline.
  loadChartPage?: ChartReader;
  /// How the system went over these weeks, each by when it begins, the earliest first.
  loadSystem(weeks: number[]): Promise<System>;
  /// What the calls of each agent's round under way have come to so far.
  loadUnderWay(): Promise<Going[]>;
  /// What the works that ended a round in the last days spent in all their lives; none where none spent anything.
  loadWorksSpent(days: number): Promise<WorksSpent | null>;
  loadSettings(): Promise<SettingsPage>;
  saveSettings(change: SettingsChange): Promise<Saved>;
  /// Has the engine ask an agents' program which models it runs.
  askModels(program: string): Promise<ProgramModels>;
  /// The engine stops after current rounds and queued merges finish, for the system to start it again, with the owner's choice for
  /// the works going on kept with the stop.
  restart(works: OnRestart): Promise<void>;
  loadAccounts(): Promise<AccountsPage>;
  account(asked: AccountAsked): Promise<AccountDone>;
  /// The owner opens the accounts: the engine looks under those not heard of lately.
  look(): Promise<Looking>;
}

/// The interface.
export const INTERFACE: SystemSource = {
  loadChartPage: (from, before) => {
    const query = new URLSearchParams();
    if (from !== undefined) query.set('from', String(from));
    if (before !== undefined) query.set('before', String(before));
    return read(`/api/v1/system/charts${query.size ? '?' + query : ''}`);
  },
  loadSystem: (weeks) => read<System>(`/api/v1/system?weeks=${weeks.join(',')}`),
  loadUnderWay: () => read<Going[]>('/api/v1/system/under-way'),
  loadWorksSpent: (days) => read<WorksSpent | null>(`/api/v1/system/works-spent?days=${days}`),
  loadSettings: () => read<SettingsPage>('/api/v1/settings'),
  saveSettings: (change) => send<Saved>('/api/v1/settings', change),
  askModels: (program) => send<ProgramModels>('/api/v1/settings/models', { program }),
  restart: (works) => sendOnly('/api/v1/settings/restart', { works }),
  loadAccounts: () => read<AccountsPage>('/api/v1/settings/accounts'),
  account: (asked) => send<AccountDone>('/api/v1/settings/accounts', asked),
  look: () => send<Looking>('/api/v1/settings/accounts/look', {}),
};

/// The fixtures, loaded only when asked for, naming as many projects as the page's address asks for. What the owner
/// changes is only logged.
export const FIXTURES: SystemSource = {
  loadSystem: async (weeks) =>
    (await import('./fixtures')).fixtureSystem(weeks, projectsAsked(window.location.search)),
  loadUnderWay: async () => (await import('./fixtures')).fixtureUnderWay(),
  loadWorksSpent: async () => (await import('./fixtures')).fixtureWorksSpent(),
  loadSettings: async () => (await import('./fixtures')).fixtureSettings(),
  saveSettings: async (change) => {
    console.info('settings', change);
    return { said: change.set.map((s) => `${s.key} = ${JSON.stringify(s.value)}`).join('; '), committed: false };
  },
  askModels: async (program) => (await import('./fixtures')).fixtureModels(program),
  restart: async (works) => {
    console.info('settings/restart', works);
  },
  loadAccounts: async () => (await import('./fixtures')).fixtureAccounts(),
  account: async (asked) => {
    // The token is logged nowhere.
    console.info('settings/accounts', asked.kind);
    return { atLimit: false, resets: null, notLetGo: null };
  },
  look: async () => ({ looking: [] }),
};

export const SystemSourceContext = createContext<SystemSource>(
  typeof window === 'undefined' || !usesFixtures(window.location.search) ? INTERFACE : FIXTURES,
);

export function useSystemSource(): SystemSource {
  return useContext(SystemSourceContext);
}
