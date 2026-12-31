// The items and the works as the pages read them, as `crates/web/src/works.rs` gives them: the types here follow
// those, field for field. Every time is in milliseconds since the start of 1970. A place (`at`) is the place of an
// entry in the order of what happened to a work, which orders the steps; a version of a block is named by its number
// among the block's versions, the first being 1, and shown as `v` and the number.
//
// The routes:
// - `GET  /api/v1/backup`: how the copies of the database stand (`Copies`).
// - `GET  /api/v1/items[?since=…][&bar=…]`: the items with their works in brief, every one at the first read and then
//   only those that changed since the `cursor` the last read gave as `since` (`ItemsRead`). The item named as `bar`
//   gets its live time bar refreshed if it is due.
// - `POST /api/v1/items`: adds an item with its work (`NewItem`), and gives their numbers (`Added`).
// - `POST /api/v1/items/changes`: changes items, several at once for one reason, all or none (`ItemChanges`), and says
//   whether each changed its item (`ItemsChanged`).
//   Both say, where they left an item with more open children than the installation's warning, what they say of each.
// - `GET  /api/v1/items/{item}/talk[?before=…][&count=…]`: a page of the item's talk between the owner and the architect,
//   its latest messages numbered below `before`, at most `count` of them (`TalkPage`).
// - `POST /api/v1/items/{item}/talk`: says something in the item's talk (`NewTalkMessage`), and gives the number it was
//   given there (`TalkAdded`); what the owner says follows the item.
// - `GET  /api/v1/projects`: the projects the installation names, in order of their names (`Projects`).
// - `GET  /api/v1/works/{work}`: one work, as it is now, with the latest part of its history (`WorkPage`): its latest
//   50 runs and every other step from the oldest of them on, each run still open from before them, the versions its
//   steps name and those the page reads beside them, and what comes before the part.
// - `GET  /api/v1/works/{work}/did[?before=…|?since=…][&count=…]`: what the work did, its runs that did something,
//   newest first: the first page back to the oldest the owner has not read, at most a hundred, and three before them; or
//   the latest `count` (ten) before the place `before`, or at `since` and after (`DidPart`, read by the part `@did`).
// - `GET  /api/v1/works/{work}/steps[?before=…]`: a part of a work's history (`StepsPart`): its latest 50 runs and every
//   other step from the oldest of them on, at most 200 steps, with each run still open from before them, or the same
//   before a place; the versions its steps name; and what comes before the part, with what its rows read from before
//   it. The page reads the part before the parts it holds as the owner asks for it; the command line reads it too.
// - `GET  /api/v1/works/{work}/versions/{block}/{version}`: the content of a version of a block, by its number
//   (`VersionPage`).
// - `GET  /api/v1/works/{work}/blocks/{block}/versions[?before=…][&count=…]`: a page of a block's versions that hold
//   something, the latest numbered below `before`, ten or `count`, with how many come before them (`VersionsPart`).
// - `GET  /api/v1/works/{work}/runs/{run}`: one run in full, whatever its age: the run with its rounds in detail, the
//   new sessions it began and the versions it wrote (`RunPage`).
// - `GET  /api/v1/works/{work}/runs/{run}/rounds/{number}`: one round in full (`RoundPage`).
// - `GET  /api/v1/works/{work}/runs/{run}/rounds/{number}/told`: what the round was told and what came back of it, as
//   its carrier kept them (`ToldPage`); no try where it kept nothing.
// - `GET  /api/v1/works/{work}/runs/{run}/rounds/{number}/doing`: what the round's agent did from its start, every try
//   in order, as its carrier keeps it as it comes (`DoingPage`).
// - `GET  /api/v1/works/{work}/runs/{run}/rounds/{number}/doing/stream`: the same as it comes, as server-sent events
//   to the page that has the round open (`followDoing`): `done` for each thing (`Done`), from the round's start; then,
//   once the round has ended and all it did was sent, `end`, and the stream ends; or `failed` (`Refusal`), why what
//   was kept of the round could not be read, and the stream ends.
// - `GET  /api/v1/works/{work}/changes`: each file the work changed, as git in its project's repository says
//   (`ChangesPage`).
// - `GET  /api/v1/works/{work}/changes/diff?path=…`: the unified diff of one file the work changed (`DiffPage`).
// - `GET  /api/v1/works/{work}/record[?before=…][&count=…]`: a page of the record of the work's item, the latest entries
//   made before the time `before`, ten or `count`, and every other made at the time of the oldest of them
//   (`RecordPart`).
// - `GET  /api/v1/works/{work}/usage[?before=…][&count=…]`: what the work used, worked out by the engine from its
//   records, with a page of its sessions, the latest ten or `count` of those before the place `before` (`UsagePage`).
// - `GET  /api/v1/works/{work}/lines/{line}/sessions/{session}/system`: the system prompt the line's session of this
//   number, the line's first being none, began with (`SystemPage`).
// - `GET  /api/v1/works/{work}/halts/{halt}`: a halt with its result (`HaltPage`).
// - `POST /api/v1/works/{work}/acts`: what the owner does to a work (`Act`); answers with no content, words said with
//   the cell the engine gave them to (`Said`), a cancel that left an item with more open children than the warning
//   with what it says of each as `warnings`, or with why it was refused (`Refusal`) and a status of 4xx.
// - `GET  /api/v1/engine`: the engine as a whole, the slots of each project and the running scope (`Engine`).
// - `POST /api/v1/engine/acts`: what the owner does to the engine as a whole (`EngineAct`); answers as an act on a
//   work, but an open with what came of it (`Opened`).
// - `GET  /api/v1/changes`: a stream of server-sent events, one each time something happened (`Changed`), on which a
//   page reads again what it shows.

import { read } from './api';
import type { CardShown, Flow, GivenBlock, Read, SentPiece, Watch } from './api';

/// A person a recorded call was put to: only the owner, as the engine no longer puts a call to anyone else.
export type Person = 'owner';

/// Who paused a work: the owner, or the engine itself, as when a round failed or the work spent more than it may.
export type Pauser = 'owner' | 'engine';

/// Which state a work is in, as the engine works it out once (`State` of the engine): the page and the engine's command
/// line each say it in their own words.
export type StateOf =
  | 'owner'
  | 'running'
  | 'calling'
  | 'items'
  | 'waiting'
  | 'idle'
  | 'paused'
  | 'notStarted'
  | 'onHold'
  | 'outOfScope'
  | 'stuck'
  | 'broken'
  | 'merged'
  | 'completed'
  | 'cancelled';

/// The limit a run reached.
export type Limit = { of: 'returns'; sentBack: number } | { of: 'calls'; made: number };

/// What a halt is: a tool the engine runs, a question for a person (only in a work recorded before the engine stopped
/// making them, and read as recorded), a run at a limit that the owner lets go on, or the engine's wait until a time
/// before a round that failed in passing, or that the host only kept from running for now (then with what kept it), the
/// `failed`th in a row, is tried again.
export type Halt =
  | { kind: 'tool'; name: string; input: string }
  | { kind: 'question'; who: Person; question: string }
  | { kind: 'atLimit'; limit: Limit }
  | { kind: 'wait'; until: number; failed: number; obstacle: Obstacle | null; why: string | null };

/// What kept the host from carrying a call out for now: GitHub's limit on its requests, a fault of GitHub's own, no
/// machine of the project's CI taking the run asked for, or a fault of the network.
export type Obstacle = 'limit' | 'fault' | 'noRunner' | 'network';

/// A call the host could not carry out for now, held until the engine's wait is over: when it ends, how many times in a
/// row the call was held, and why.
export interface HeldCall {
  until: number;
  failed: number;
  obstacle: Obstacle;
}

/// The kind of cause of a round that failed, as what carried it out told it apart.
export type Failure =
  | 'passing'
  | 'held'
  | 'unreadable'
  | 'flagged'
  | 'guarded'
  | 'usageLimit'
  | 'cannotRun'
  | 'offline'
  | 'unavailable'
  | 'promptTooLong'
  | 'noModel'
  | 'ended'
  | 'other';

/// When the rounds a wait holds may begin again: once a check of the outside of the agents' rounds, which the engine
/// takes at a time (at a usage limit whose reset was said, at the reset), finds it well; now, the check at a time having
/// found it well; or every act once a look at the host, every half minute from a time, reaches it.
export type Until = { kind: 'checked'; at: number } | { kind: 'well'; at: number } | { kind: 'looked'; at: number };

/// What a check of the outside found: everything well, or what is down, as a failed round's kind of cause, and why.
export type Found = { kind: 'well' } | { kind: 'down'; failure: Failure; why: string };

/// The latest check of the outside of the agents' rounds in a wait: when, how many were taken in it, and what it found.
export interface Checked {
  at: number;
  taken: number;
  found: Found;
  /// The account the latest check was taken under.
  account?: string | null;
}

/// A wait every work shares: a round of an agent failed for a cause outside every work, and no agent's round of any
/// work begins while it holds; the engine checks the outside by itself meanwhile.
export interface Outage {
  /// The service whose rounds it holds: the agents', or the host's the engine's acts reach.
  service: 'agents' | 'host';
  /// The kind of cause the latest round that failed so met, and why.
  failure: Failure;
  why: string;
  /// That round.
  work: number;
  run: number;
  round: number;
  /// Since when what the rounds need is down: when the first round that failed so in the wait ended.
  since: number;
  /// The latest check of the outside in the wait, where one was taken.
  checked: Checked | null;
  until: Until;
  /// Whether it holds rounds now: once a check found the outside well, or a look reached the acts' host, it stands until
  /// a round that began after the latest that failed so comes back, and holds every other round while that one, which
  /// goes first, is under way.
  holds: boolean;
  /// The work whose round goes first, while it is under way and the wait holds the others for it.
  first?: number | null;
  /// Whether the owner has let the engine move to another account at a usage limit and some other account may yet be
  /// moved to in this wait.
  mayMove: boolean;
  /// Whether what holds the rounds is the usage limit of the account left, the account now in use not having been checked:
  /// the check is due at once, and every work goes on once it finds the account well.
  unchecked: boolean;
  /// The account the latest round that failed so ran under: whose usage limit it is, where the cause is one.
  account?: string | null;
  /// Whether it is an account's own wait, which holds the rounds of the items pinned to that account alone.
  own?: boolean;
  /// When the usage limit resets, as the round that met it or the latest check said, where either did.
  resets?: number | null;
  /// The windows of the account's usage that its service refuses calls in, where the engine has read them.
  windows?: string[];
}

/// Who can make a precondition hold: the owner, a source outside the work (such as the items it depends on, as they
/// merge), or a cell, by what its next run writes.
export type Maker = { kind: 'owner' } | { kind: 'outside'; source: string } | { kind: 'cell'; cell: string };

/// What a work waits for.
export interface UsageCeilingReason {
  window: string;
  percent: string;
}

export type Waited =
  /// The result of a halt a run rests at: from this person, or from the engine where there is none; made at this time,
  /// and, for a tool that runs as a CI run, the run's link, as the tool says as it goes, and the runner its run, or the
  /// jobs of it, wait for where they wait for one; or, for a measurement, the machine whose turn it waits for, on which
  /// one measurement runs at a time, since when, and the work whose measurement has the turn, none where it waits
  /// behind a run there the engine's turns do not hold. Absent from an engine that does not give them yet.
  | {
      kind: 'halt';
      halt: number;
      who: Person | null;
      what: Halt;
      made?: number;
      at?: string | null;
      queuedFor?: string | null;
      machine?: { machine: string; since: number; behind?: number | null } | null;
      /// Where the host could not carry the call out for now: the engine asks for it again once its wait is over.
      held?: HeldCall | null;
      /// The call, or its next measurement slice, waits for the work to resume.
      waitingForResume?: boolean;
    }
  /// A precondition of the cell does not hold: the named test, the words shown for it, and each who can make it hold,
  /// by writing a block that keeps it from holding.
  | { kind: 'precondition'; test: string; words: string; by: Maker[] }
  /// A cell after this one, `by`, has sent it back this many times in a row.
  | { kind: 'limit'; runs: number; by: string }
  | { kind: 'exchange'; sender: string; recipient: string; version: number; runs: number }
  /// The cell's last runs, this many in a row, each asked for calls and dealt with nothing.
  | { kind: 'calls'; runs: number }
  /// The cell's last returns, this many in a row, each asked for no call and left these blocks undealt with at the same
  /// version, nothing new having come to the cell.
  | { kind: 'left'; runs: number; blocks: string[] }
  /// A free slot of its project: as many rounds of agents of the project's works are under way as the project has slots,
  /// and the engine gives it the next that comes free in its order.
  | { kind: 'slot' }
  /// The wait every work shares: the cell's agent's round does not begin until it is over.
  | { kind: 'agents'; outage: Outage }
  | { kind: 'usageCeiling'; account: string; ceiling: UsageCeilingReason; since: number; until: number }
  | { kind: 'providerLimit'; account: string; since: number; until: number | null; windows?: string[] }
  /// The engine was asked to stop at this time, and no new agent round begins until it has started again.
  | { kind: 'stopping'; since: number }
  /// The owner's answer to the latest version of this question, which the cell waits for: one it asked with
  /// `waits`, or one it named.
  | { kind: 'answer'; question: string }
  /// A source outside the work, as main moving: only this cell can make a precondition hold, and what its latest run
  /// wrote, `why` in its own words, waits for that source before the cell runs again.
  | { kind: 'outside'; source: string; cell: string; why: string }
  /// The project's turn to check and merge, which this work has: it holds it, or is before the work in the queue for
  /// it. The cell waits for it since this time, from when the work first wanted it. The works of a project check and
  /// merge in lots: `lot` is the works that hold the turn together, in the order their commits are made, the holder
  /// among them, or the holder alone.
  | { kind: 'turn'; holder: number; lot: number[]; since: number }
  /// The items the work's item depends on that are still open, by their numbers: a precondition only they make hold,
  /// as they end.
  | { kind: 'items'; items: number[] }
  /// A new version of this block, which runs the work's last cell, nothing new running it: each who can write one.
  | { kind: 'new'; block: string; by: Maker[] }
  /// The work has not begun: the cell it stands at has never run and no block that runs it has a version. The first
  /// version of this block is owed by whoever made the item: each who can write one. It waits on no one the owner is.
  | { kind: 'first'; block: string; by: Maker[] }
  /// The cell gathers what runs it: the engine runs it at `until`, once the earliest version it gathered has waited as
  /// long as its file says, or at once when `versions` of the data it gathers are new; `gathered` are new now.
  | { kind: 'gathering'; until: number; gathered: number; versions: number; data: string[] };

/// What a work does now.
export type Now =
  | { kind: 'fault'; words: string }
  /// The engine could not work out what the work does now, and says why in the words of what it could not read; it goes
  /// on with the work, and the rest of the summary is as worked out.
  | { kind: 'broken'; words: string }
  /// It has ended: a cell that ends it, the merge, finished, at this time; none where its records hold no finish, as of
  /// a work that ended before the engine kept its versions and kept no run.
  | { kind: 'merged'; time: number | null }
  | { kind: 'completed'; time: number | null }
  /// It has ended: its item was cancelled, at this time; none where its records hold no cancel.
  | { kind: 'cancelled'; time: number | null }
  /// A round of this run of this cell is under way, since this time; where it is an engine cell's act that runs as a
  /// CI run, the run's link, and the runner its run, or the jobs of it, wait for where they wait for one. Both are absent
  /// from an engine that does not give them yet.
  | {
      kind: 'round';
      cell: string;
      run: number;
      round: number;
      since: number;
      at?: string | null;
      queuedFor?: string | null;
    }
  /// It is paused, and what it would do next is begin a round. `ran` says whether a round of it has begun.
  | { kind: 'paused'; at: string; by: Pauser; ran: boolean; why: string | null; actor?: Actor | null }
  /// Its item is on hold, by its own hold or by the holds of every item of its project that depends on it, and the
  /// hold keeps it from its next round at this cell: said before whatever else the work waits for, `on`, empty where it
  /// waits for nothing else. `hold` is the item's hold, as the item gives it.
  | { kind: 'onHold'; at: string; ran: boolean; hold: ItemHold; on: Waited[] }
  /// Its item is outside the running scope, and what it would do next is begin a round at this cell, once the owner
  /// starts the engine.
  | { kind: 'outOfScope'; at: string; ran: boolean }
  /// It waits at this cell, for each of these.
  | { kind: 'waits'; at: string; on: Waited[] }
  /// It is about to do something at this cell; a work is never left so between two things that happen to it.
  | { kind: 'next'; cell: string }
  /// It can go on by itself no further at this cell, and nothing pauses it: each key of the cell's `requires` that does
  /// not hold, none where it stands at its last cell for want of anything new to run it; and each cell that writes what
  /// it waits for, none of which runs, with why; and all that in a sentence, as the engine says it in the words beside the
  /// flows, which every view says. It goes on once the owner, or a source outside the work, writes what runs a cell.
  | { kind: 'stalled'; at: string; on: CellKey[]; by: Stalling[]; why: string };

/// A key of a cell's `when` or `requires`: the named test, or the block's key as the cell's file writes it
/// (`checked = yes`); and the words shown for it, the test's or the same key.
export interface CellKey {
  test: string;
  words: string;
}

/// A cell that writes what a stalled work waits for, and why it does not run: its `when` does not hold, by these keys;
/// nothing new runs it; or it stands at or after the cell the work stands at, whose `requires` hold it.
export interface Stalling {
  cell: string;
  why: { kind: 'skipped'; on: CellKey[] } | { kind: 'nothingNew' } | { kind: 'held' };
}

/// How a cell stands for a work: a round of its run, an agent's, is under way; the engine carries out something for
/// its run that takes its time, an engine cell's act or a tool's call; its run is at rest, or its act waits for the
/// project's turn; its run's last round failed, or what it returned the engine sends back, and the round is given again
/// once the work is let on; its condition is not met;
/// it never finished a run; it has a record and runs again when the walk reaches it; its record knows everything.
export type CellState =
  | 'running'
  | 'calling'
  | 'resting'
  | 'failed'
  | 'skipped'
  | 'notYet'
  | 'again'
  | 'done'
  | 'notRun';

export interface CellNow {
  cell: string;
  state: CellState;
  /// How many of its runs finished.
  finished: number;
  /// Its latest finished run.
  record: number | null;
  /// Its run that has neither finished nor been abandoned.
  open: number | null;
}

/// What rounds took.
export interface Spent {
  /// Millionths of a dollar.
  usdMicros: number;
  /// How many of the rounds, pings and forks it counts cost more than `usdMicros` says, by an amount not known: calls
  /// the program reported no cost of, of a model no earlier report prices. Left out by an engine before it.
  unpriced?: number;
  /// How many of them have some count of their tokens not known: where any does, each count of tokens here is at least
  /// what was taken. Left out where none does.
  uncounted?: number;
  /// Sent fresh, neither read from the cache nor written to it.
  inputTokens: number;
  /// Written to the cache.
  cacheWrittenTokens: number;
  /// Sent and not read from the cache, of rounds, pings and forks kept before the written ones were kept apart: not
  /// told fresh from written, and counted in neither of the two above.
  unsplitTokens: number;
  cachedTokens: number;
  outputTokens: number;
  /// How long the rounds were under way.
  workingMs: number;
  /// How many rounds ended.
  rounds: number;
}

/// One area of what is new to the owner in an item: a section of its card (`Summary.news`), or an unread message of its
/// conversation, a reply of a cell or a message of the architect (`Summary.unreadMessages`).
export type Region =
  /// A section of the item's card, by its block, that has a new version. `read` is the place of the entry that wrote
  /// the version of the block the engine counts as read, which the section is compared with; none where nothing is
  /// read or the block had nothing then.
  | { kind: 'section'; block: string; read: number | null }
  /// A cell's reply to the owner: a version of its words block, by the place of the entry that wrote it (`at`) and by its
  /// number among the block's versions (`version`).
  | { kind: 'reply'; block: string; at: number; version: number }
  /// A message the architect said in the item's talk, an answer or a question alike, by its number in the talk.
  | { kind: 'talk'; n: number }
  /// A part the page shows of every work that the card names and that is new: what the work did, by the word the card
  /// names the part by after its mark (`did`).
  | { kind: 'part'; part: string };

/// A message of an item's conversation, as an act names it.
export type MessageOf = { kind: 'reply'; block: string; at: number } | { kind: 'talk'; n: number };

/// A work in brief.
export interface Summary {
  number: number;
  item: number;
  flow: string;
  /// Its flow has no agent's cell: it does no work of its own, and delivers what its item is made of. Absent from made-up
  /// data, whose flows all have agents.
  delivers?: boolean;
  /// Its flow says its items stand at a root of their project's tree: its item is a project's root.
  /// Absent from made-up data and from an engine that does not give it yet, as not so.
  root?: boolean;
  added: number;
  /// Who paused it, where it is paused: only a note to a cell is answered; a round under way goes on.
  paused: Pauser | null;
  /// Who paused it, where a person did and the engine kept who it was; absent for an engine pause or older data.
  pausedBy?: Actor | null;
  /** Whether the work leads the next lot it waits for, after works put first by hand. */
  leads?: boolean;
  mq?:
    | { kind: 'queue'; before: number }
    | { kind: 'batch'; number: number; phase: 'gathering' | 'checking' | 'mending' | 'reviewing' | 'landing' | 'waiting'; works: number[] };
  now: Now;
  /// Which state the work is in, worked out once by the engine from `now`, `waits` and `cells`: the page and the
  /// engine's command line both read it and say it in their own words.
  state: StateOf;
  /// The engine could not read the records the rest of this summary is made from: its cells, what it spent, its time
  /// and how many of its questions may be answered ahead are not worked out and hold nothing; what it waits on the
  /// owner for is what its view says. Absent from every summary that was read, whose `now` may still be broken.
  unreadable?: boolean;
  /// In the order of the walk.
  cells: CellNow[];
  spent: Spent;
  /// What the keep-warm pings of its sessions took, each counted as a round. Absent from an engine that keeps none.
  pinged?: Spent;
  /// What the forks it pays for took, those it asked of other works' rounds with those of its own that no other work
  /// asked, each counted as a round. Absent from an engine that keeps none.
  forked?: Spent;
  /// When something last happened to it.
  last: number | null;
  /// When its first round began; none before it has one. Absent from an engine that does not give it yet.
  from?: number | null;
  /// Where its time went, from the time it first came to run, or its first round's begin where that was first, to the
  /// end of its last round or tool's call, cut into equal cells, one character each: `m` an agent's rounds, `t` an
  /// engine cell's rounds or the tools' calls; where neither ran, what the work waited for: `o` the owner, as the
  /// engine's one definition of what waits on the owner says, `p` a pause, as the records of the past hold one by
  /// itself or one of a batch, `h` its item's hold, `x` the running scope that did not reach its item,
  /// `w` the items its item depends on, `q` its project's turn to check and merge, `s` a slot, `l` the account's usage
  /// limit, `n` no network, `u` the agents' service not serving, `g` GitHub's limit on its requests, `f` a fault of
  /// GitHub's, `r` no machine to run the project's CI, `.` anything else. Empty with no round; absent from an engine
  /// that does not give it yet. Of a work whose flow never ends, only its latest days, as `barSpan` says.
  bar?: string;
  /// Where the bar begins and ends, where it lays out only the latest days of a work whose flow never ends, to the time
  /// the engine worked it out; absent where it lays out the work's whole time.
  barSpan?: { since: number; until: number };
  /// The lots the work was in over the cells of the bar, those whose time reaches it, from the earliest: each from the
  /// first cell to the last it covers. The lot the work is in now, which has no verdict yet, stands last. Absent from an
  /// engine that does not give it, and where the work was in none.
  barLots?: BarLot[];
  /// How many of its rounds were given back what the round before handed in, over its whole life; the engine always
  /// gives it, and made-up data may leave it out.
  sentBack?: number;
  /// Everything it waits on the owner for now, in the order it waits for them, as the engine defines it once: what the
  /// count, each item's mark, the cards and the notifications read, and nothing else. Absent from an engine that does
  /// not give it yet.
  waits?: Wait[];
  /// How many of its questions put to the owner stand unanswered and hold it at nothing now, so that the owner may answer
  /// them ahead, as one the merge will wait for: those the item window draws as not holding the work. One that holds it
  /// counts in `waits` alone. Absent from an engine that does not give it yet.
  ahead?: number;
  /// Whether the owner follows the item. Only a followed item has news. Absent from an engine that does not give it yet,
  /// as not followed.
  followed?: boolean;
  /// What is new in the item's card, as the engine's one definition of it says: each section with a new version. The item's
  /// window lights it while the item is open; nothing counts it. Empty where the item is not followed.
  /// Absent from an engine that does not give it yet, as none.
  news?: Region[];
  /// The messages of the item's conversation the owner has not read, as the engine's one definition of it says: each reply
  /// of a cell and each message of the architect in the item's talk. The page's blue counts are of these. Empty where the
  /// item is not followed. Absent from an engine that does not give it yet, as none.
  unreadMessages?: Region[];
  /// The latest place the work has, a message of the item's talk among its entries: the owner clears what is new in the
  /// card up to it (`{ kind: 'clear', upto: seen }`), and what is written after they looked stays new. Absent from an
  /// engine that does not give it yet.
  seen?: number;
  /// The number of the latest message of the item's talk, which is how many it holds; none, 0. The item's window reads
  /// the talk again when it changes, and only then. Absent from made-up data, as none.
  talked?: number;
  /// The place of the latest change of what the work did, where its card names the part `@did`: a run's doing, or the
  /// end of a run that did something. The item's window reads what the work did again when it changes, and only then.
  /// Absent where the card does not name the part, or nothing was done yet.
  didChanged?: number;
  /// The level its rounds run at, by the engine's rule that gives a round its level: its item's, or the default where
  /// its item has none; none where the rule refuses it, the item's level being none an item may be at. Absent from
  /// made-up data, as none.
  level?: string | null;
  /// The level the rounds of the cell it stands at run at, by the same rule: its level raised as far as the cell's line
  /// says, never above the highest one round may run at; none where it stands at no cell, as a work that ended, at an
  /// engine cell, whose acts run on no level, or where the rule refuses its level. Absent from made-up data, as none.
  cellLevel?: string | null;
  /// How many levels above its level the cell it stands at really runs: its line's `levels_above`, less what the highest
  /// level one round may run at took off it; none where it stands at no agent's cell. Absent from made-up data, as none.
  raise?: number | null;
  /// What held the cell it stands at below what its line asks, where the highest level one round may run at did: how
  /// many levels above its level the line asks, and the key of the setting. None where nothing did. Absent from made-up
  /// data, as none.
  held?: Held | null;
  /// The pull request the host of its repository checks it through: the latest the host found, as the work keeps it; of
  /// a work that merged before works kept theirs, the one the title of the commit its merge made names. None where it
  /// has none, as on a host with no pull requests. Absent from made-up data, as none.
  pull?: Pull | null;
  /// What it changed: the files touched and the lines added and removed between where its branch left main and its
  /// latest head the engine looked at, which the engine looks at again when the work has a new record. None where
  /// nothing of it is there to tell, as before its branch is made, and where git could not say. Absent from made-up
  /// data, as none.
  changed?: Diffstat | null;
  /// Why git could not say what the work changed, where the engine's last look at its repository failed; none where the
  /// look ended well, or none has ended. Absent from made-up data, as none.
  lookFailed?: string | null;
  /// Whether the engine's first look at the work's repository has not ended, so that `changed`, and a `pull` the look
  /// would name, are not known yet rather than none. Absent once it has ended, and from made-up data.
  lookPending?: boolean;
  /// Of a work whose flow never ends, as a project's architect's: what it spent over the last 24 hours, against what it
  /// usually spends in 24 hours, which the project's root card shows. Absent of any other work, which its budget holds.
  lately?: Lately | null;
}

/// What a work whose flow never ends spent over the last 24 hours: in millionths of a dollar, whether some of it is not
/// known, the line of what it spent over each of its own past days where enough of them give one, and whether it is past
/// that line, far above what it usually spends.
export interface Lately {
  usdMicros: number;
  unpriced: boolean;
  line: Line | null;
  past: boolean;
  /// How many of its own past days it was judged from, and how many a line needs; none where no policy judges it.
  days: number;
  least: number | null;
}

/// What held a cell below the level its line asks it to run at: how many levels above its item's the line asks, and the
/// key of the setting that holds a round to its highest level, none where the engine names none.
export interface Held {
  asks: number;
  by: string | null;
}

/// A pull request on the host of a work's repository: its number, and its address.
export interface Pull {
  number: number;
  url: string;
}

/// How much a work changed: how many files, and how many lines added and removed in them.
export interface Diffstat {
  files: number;
  added: number;
  removed: number;
}

/// Each file a work changed, as its summary counts them, in the order of their paths, with the commit where its branch
/// left main and the head they are between.
export interface ChangesPage {
  base: string;
  head: string;
  files: FileChange[];
}

/// A file a work changed: its path, and the lines added and removed, none of a binary file.
export interface FileChange {
  path: string;
  added: number;
  removed: number;
  binary: boolean;
}

/// The unified diff of one file a work changed, up to where it was cut, with its whole length in bytes where it was.
export interface DiffPage {
  path: string;
  diff: string;
  cut: number | null;
}

/// One thing a work waits on the owner for: its key within the work, which a notification's address and the card that
/// shows it carry; why, in a sentence, what it asks for a question; and what the owner does that ends it.
export interface Wait {
  key: string;
  why: string;
  ends: Ends;
  /// The project whose architect can end this wait as well as the owner.
  architect?: string;
}

/// What the owner does that ends a wait on them.
export type Ends =
  /// Answers this version of the work's question by one of its options, on its card in the item's window: the version
  /// by its number among the versions of its cell's questions, none where it has none.
  | { kind: 'answer'; question: string; version: number | null }
  /// Answers the question in this message of the item's talk, which stands at `place` among the work's entries: the
  /// conversation is read up to it.
  | { kind: 'itemAnswer'; message: number; starts?: boolean; place?: number }
  /// Lets the run at its limit go on, as the result of this call.
  | { kind: 'goOn'; halt: number }
  /// Lets the cell go on past its limit.
  | { kind: 'letGo'; cell: string }
  | { kind: 'releaseExchange'; sender: string; recipient: string; version: number }
  /// Writes the block with this value, which makes the precondition hold; none where its values do not make it plain.
  | { kind: 'write'; block: string; value: string | null }
  /// Lifts the pause, which may record delivery where `canDeliver` is true.
  | { kind: 'resume'; canDeliver?: boolean }
  /// Does what this says, which no control of the page does.
  | { kind: 'outside'; what: string };

/// What an item continues: a branch of its project's repository or a pull request on its host, whose head its work
/// starts from.
export type Continues = { kind: 'branch'; name: string } | { kind: 'pull'; number: number };

/// The account an item is pinned to: its name, and the agents' program it was added for, by which its work's rounds run.
export interface Pin {
  account: string;
  program: string;
}

export interface Item {
  number: number;
  title: string;
  /// The level it was given as it was added, which chooses what its agents' rounds run on; none for an item added
  /// before items had levels, whose rounds run at the default level.
  level: string | null;
  /// The project it belongs to, by the name the installation's settings give it; none for an item added before items
  /// had projects.
  project: string | null;
  added: number;
  dependsOn: number[];
  /// The item whose dependency on it is its main one, as the store keeps them: the one the console draws it whole
  /// under, a shadow of it standing under each other item that depends on it; none where no item depends on it.
  mainDependent: number | null;
  /// The tags it carries, which classify it; absent from an engine that does not give them yet.
  tags?: string[];
  /// What its work starts from, where it continues a branch or a pull request and not the head of main; absent from an
  /// engine that does not give it yet.
  continues?: Continues | null;
  /// The account every round of its work runs under; absent where it is pinned to none and its work runs under the
  /// account in use, and from an engine that does not give it yet.
  account?: Pin | null;
  /// Whether its work stops before the check that precedes the merge until the owner lets it merge; absent where it
  /// does not, and from an engine that does not give it yet.
  holdsBeforeMerge?: boolean;
  /// Why, by whom and when it was put first in its project's queue to check and merge, where it is; absent where it is
  /// not.
  queueFirst?: QueueFirst | null;
  /// The items it depends on, in its order of them, the first the first to be done: the order the console draws them
  /// under it in. Absent from an engine that does not give it yet, read as the order of their numbers.
  order?: number[];
  /// Why it is on hold, where it is: put on hold itself, where `from` is its own number, or held with every item of its
  /// project that depends on it, `from` naming the item put on hold. Absent where it is not on hold.
  hold?: ItemHold | null;
  /// The one work done for it, which was added with it.
  work: Summary;
}

/// Why an item was put first in its project's queue to check and merge, who put it there and when, as the change that
/// put it there says; who is none for a change that kept no maker.
export interface QueueFirst {
  reason: string | null;
  by?: Actor | null;
  time: number;
}

/// Why an item is on hold: the item that was put on hold, itself or one that depends on it, the reason given, and who
/// put the hold on and when, as the change that put it on says; who is none for a change kept before who made it was
/// kept.
export interface ItemHold {
  from: number;
  reason: string;
  by?: Actor | null;
  time: number;
}

/// Who did a thing to an item or a work that a person does, as the engine keeps it: the owner, on the owner's page; a
/// session, such as the assistant's, by the name it gave itself; or the architect of a project, which is the work of
/// the project's root item, with the run of that work and the call of its round that asked for the thing.
export type Actor =
  | 'Owner'
  | { Session: string }
  | { Line: { line: string; work: number; run: number; call: number | null } }
  | { Architect: { project: string; work: number; run: number; call: number } };

/// An item as it was added, and each change made to it since, in the order they were made.
export interface ItemHistory {
  first: {
    title: string;
    level: string | null;
    dependsOn: number[];
    tags?: string[];
    continues?: Continues | null;
    /// Who added it, where that was kept; absent from an engine that does not give it.
    by?: Actor | null;
  };
  changes: ItemChange[];
}

/// A page of the record of an item, its adding, the changes made to it and what a person did to its work: the item as
/// it was added; when
/// it was added, where the page reaches its adding, else null; the changes made to it and the steps a person did to its
/// work that the page holds, the latest entries made before the time asked for, as many as asked and every other made
/// at the time of the oldest of them; how many entries the record holds, its adding one of them; and what comes before
/// the page: the time the page before is read below, and how many entries it and those before hold.
export interface RecordPart {
  first: ItemHistory['first'];
  added: number | null;
  changes: { number: number; change: ItemChange }[];
  steps: Step[];
  entries: number;
  earlier: { before: number; entries: number } | null;
}

/// The page of an item's record asked for: the latest entries made before the time `before`, the latest where none is
/// given, `count` of them, `RECORD_PAGE` where none is given.
export interface RecordAsked {
  before?: number;
  count?: number;
}

/// How many entries of an item's record a page holds where none is asked for, as the engine gives it.
export const RECORD_PAGE = 10;

/// The most entries of an item's record one page holds, as the engine gives it.
export const RECORD_MOST = 100;

/// What a work used, as the engine works it out from its records (`crates/web/src/usage.rs`): over its whole life, what
/// it spent, its keep-warm pings and its forks apart, which count in what it spent as its rounds do; its rounds, those
/// of agents' cells, those sent back and its compactions; its first round's begin and its last round's end, and how
/// long its rounds and calls were under way; each model at the level and effort its rounds recorded, the costliest
/// first, the cost by cell and each tool's time. Over the recent span, where its time went. And a page of its sessions,
/// newest first, with how many it has and how many come before the page, below which the page before is asked.
export interface UsagePage {
  spent: Spent;
  pinged: Spent;
  forked: Spent;
  rounds: number;
  agentRounds: number;
  sentBack: number;
  compactions: number;
  start: number;
  end: number;
  underWay: number;
  models: { ran: RanOn | null; spent: Spent }[];
  cells: { cell: string; rounds: number; usdMicros: number }[];
  tools: { name: string; calls: number; ms: number }[];
  recent: UsedRecent;
  sessions: UsedSession[];
  sessionCount: number;
  earlier: number;
}

/// Where a work's time went over the recent span: from `start` to `end`, `since` where that is not the work's whole
/// time, as of a work whose flow never ends, its latest days to now; how long models, the tools and the engine's acts
/// ran in it, and how long nothing did; its stretches in order; and the context each round in it ended with, by
/// session, each round by its place among the span's `rounds`.
export interface UsedRecent {
  start: number;
  end: number;
  since: number | null;
  time: { model: number; tool: number; engine: number; notRunning: number };
  stretches: UsedStretch[];
  rounds: number;
  context: { line: string; number: number; points: UsedPoint[] }[];
}

/// A stretch of a work's time: a model at work, the tools or the engine's acts, or nothing running; the round it is,
/// for a model's or an engine act's, or the call, for a tool's.
export interface UsedStretch {
  kind: 'model' | 'tool' | 'gap';
  start: number;
  end: number;
  round: UsedRound | null;
  call: { halt: number; tool: string } | null;
}

/// A round, as the line of time and the chart say it: its cell, what it cost where it ended, and how many times its
/// session was compacted in it.
export interface UsedRound {
  cell: string;
  usdMicros: number | null;
  compactions: number;
}

/// The context a round ended with, by its place among the span's rounds, and whether its session was compacted in it.
export interface UsedPoint {
  at: number;
  context: number;
  compacted: boolean;
  round: UsedRound;
}

/// A session of a line: why it began (none for the line's first), what its rounds took together, the context its last
/// round that knew it ended with, and its compactions.
export interface UsedSession {
  line: string;
  number: number;
  why: SessionWhy | null;
  spent: Spent;
  context: number | null;
  compactions: number;
}

/// The page of a work's sessions its usage is asked with: the latest `count` of those before the place `before`, the
/// number of sessions before a page as it gives it, or of all where none is given; `USAGE_SESSIONS` where no count is
/// given.
export interface UsageAsked {
  before?: number;
  count?: number;
}

/// How many sessions a page of a work's usage holds where none is asked for, as the engine gives it.
export const USAGE_SESSIONS = 10;

/// The most sessions a page of a work's usage holds, as the engine gives it.
export const USAGE_MOST = 100;

/// A change made to an item, at this time, and why, as whoever made it said; none for a change kept before changes
/// said why.
export interface ItemChange {
  time: number;
  why: string | null;
  /// Who made it; none for a change kept before who made it was kept, and absent from an engine that does not give
  /// it.
  by?: Actor | null;
  what: ItemChanged;
}

/// What a change made to an item did.
export type ItemChanged =
  | { kind: 'title'; title: string }
  | { kind: 'level'; level: string }
  | { kind: 'dependsOn'; item: number }
  | { kind: 'noLongerDependsOn'; item: number }
  /// Its dependency on this item became that item's main one.
  | { kind: 'main'; item: number }
  | { kind: 'tagged'; tag: string }
  | { kind: 'untagged'; tag: string }
  | { kind: 'continues'; continues: Continues | null }
  /// Its work's rounds came to run under this account, or, with none, under the account in use.
  | { kind: 'account'; account: Pin | null }
  /// Its work came to stop, or came no more to stop, before the check that precedes the merge.
  | { kind: 'holdsBeforeMerge'; holds: boolean }
  /// Its work came to go first, or no more first, in its project's queue to check and merge.
  | { kind: 'queueFirst'; first: boolean }
  | { kind: 'repairsMain'; failure: string | null }
  /// It was put on hold for this reason, or, with none, its own hold was lifted.
  | { kind: 'hold'; reason: string | null }
  /// Of the items it depends on, this one was moved before `before`, first where `first` says, or else last.
  | { kind: 'order'; item: number; before: number | null; first: boolean };

export interface Items {
  items: Item[];
  /// A wait every work shares, where one stands; the interface always says, as none where none stands, and a page's own
  /// made-up items may leave it out.
  outage?: Outage | null;
}

/// What a read of the items gives. The engine gives where its items stood (`cursor`), to be handed back as `since` at
/// the next read, so that it gives only the items that changed since: `full` says whether `items` is the whole list
/// (the first read, or a `since` the engine does not know) or only what changed. `againAfterMs` is how long the page
/// waits before it reads the visible work's time bar again. A source
/// that says none of these, as the made-up items do, gives the whole list at each read.
export interface ItemsRead extends Items {
  cursor?: string;
  full?: boolean;
  againAfterMs?: number | null;
}

/// Why a cell runs: it has no record, or a block has another meaning than the one its record knows (`workedFrom`, the
/// version the cell last worked from, as a message to it names it), which a cell after it gave the block where `behind`.
export type Cause =
  | { kind: 'noRecord' }
  | { kind: 'changed'; block: string; workedFrom: number | null; behind: boolean }
  | { kind: 'results'; halts: number[] };

/// A block a cell reads, as the cell's record knows it and as it is now.
export interface Input {
  block: string;
  current: number | null;
  changed: boolean;
}

export interface CellDetail {
  cell: string;
  /// Why the cell would run were the walk to reach it; empty where it would not.
  needs: Cause[];
  inputs: Input[];
}

/// Who wrote a version, as a round is told it: by a person's write, by words to a cell or by an answer, the owner, the
/// architect (who writes for the owner), a session by its name, or no one, where the engine kept none; the outside, or
/// an act of the engine; or a cell, by a run of it, a question it asked included.
export type Writer =
  | { kind: 'owner' }
  | { kind: 'architect'; project: string }
  | { kind: 'session'; name: string }
  | { kind: 'unknown' }
  | { kind: 'outside' }
  | { kind: 'run'; run: number; cell: string };

/// Whether a person wrote it, the owner or another: the architect, a session, or one the engine kept no one for.
export const byAPerson = (by: Writer): boolean =>
  by.kind === 'owner' || by.kind === 'architect' || by.kind === 'session' || by.kind === 'unknown';

/// A version of a block: one write of it, at the place `at` among the steps, named by its `number` among the block's
/// versions.
export interface Version {
  at: number;
  number: number;
  time: number;
  by: Writer;
  /// The version at which the meaning it has last changed, by its number: itself, or an earlier one; none where the
  /// block has said nothing yet, as of a first version handed in as changing nothing.
  meaning: number | null;
  value: string | null;
  /// The cell it is said to, where it is said to one, as the owner's entry of the record of what is said is.
  saidTo: string | null;
  /// How long its content is, in characters; null where it cannot be read, and `unreadable` then says why.
  chars: number | null;
  unreadable?: string;
  /// Whether it holds nothing, as the engine recorded it and a test of content reads it. The page takes it from here
  /// and judges none from `chars` or from the content.
  empty: boolean;
  /// Whether it is a cell's reply to the owner, as the engine's one definition of a reply says. Absent from an engine
  /// that does not give it yet, as no reply.
  reply?: boolean;
  /// Whether the owner has read it. Absent from an engine that does not give it yet, as not read.
  read?: boolean;
  /// Whether it is the owner's words to a cell that the cell has been told, by a run that started from it or a later
  /// version, or that had it put into its round, as the engine says. Absent from an engine that does not give it yet,
  /// as not taken.
  taken?: boolean;
  /// Of a cell's reply, the number among the block's versions of the owner's words it answers: the latest of them the
  /// run that wrote it was told of, which the replies before it did not answer already. Absent of any other version, of a
  /// reply that answers none, and from an engine that does not give it yet.
  repliesTo?: number | null;
}

export interface Block {
  name: string;
  /// How many versions it has, those the page is not given among them. Absent from made-up data, which gives every
  /// version; the page reads the versions it is given.
  count?: number;
  /// How many of its versions hold something, those the page is not given among them. Absent from made-up data, which
  /// gives every version.
  held?: number;
  /// The cell whose runs wrote every version of it that holds something, where one cell alone did; none where the
  /// owner or the outside wrote one, or two cells did. Absent from made-up data, which gives every version to tell it.
  writer?: string | null;
  /// How many lines its latest version that holds something has, as its file's `most_lines` counts them: what a folded
  /// section of the card says of it. None where no version holds anything; absent from made-up data that says none.
  lines?: number | null;
  versions: Version[];
}

/// A page of a block's versions that hold something: the latest numbered below the number asked for, or the latest of
/// all, in the order they were written; and how many that hold something come before them.
export interface VersionsPart {
  versions: Version[];
  earlier: number;
}

/// A text an agent or the owner wrote, cut at the engine's bound for it, and whether it was cut: the whole is on the
/// Step tab.
export interface Cut {
  text: string;
  cut: boolean;
}

/// What a version that woke a run said: an entry of a record of entries, as the engine wrote it; the owner's words in an
/// item's talk, by the item and the message, with what they said where the talk holds the message; or, of a block that
/// is no record of entries, the words the page says of a write of it where its file gives them, none where it gives none.
export type DidSaid =
  | { kind: 'entry'; text: Cut }
  | { kind: 'talk'; item: number; message: number; text: Cut | null }
  | { kind: 'datum'; words: string | null };

/// A version that woke a run, by its block and number, and what it said.
export interface DidWoke {
  block: string;
  version: number;
  said: DidSaid;
}

/// An act of a batch, as the run asked for it: its name; what it names, as written; the item it reaches, none where it
/// names none, or is an add whose item's number was not kept or that was not made; its own words; and what it set beside
/// its item. An add's words for the item it makes are left out.
export interface DidAct {
  act: Cut;
  names: Cut;
  item: number | null;
  own: DidOwn | null;
  sets: DidSet[];
}

/// An act's own words, by the key that holds them: what its pause waits for (`until`), the words said on a pull request
/// as it is closed (`comment`), or what it says (`text`).
export interface DidOwn {
  key: string;
  text: Cut;
}

/// The first items an act names, with how many more it names, or the value it sets. An account setting with null text
/// clears the pin.
export interface DidSet {
  key: string;
  items: number[];
  more: number;
  text: Cut | null;
}

/// A batch of the tool `act` a run asked for, by its call: its reason, its first acts and how many more there were, the
/// engine's answer, none while the call has none, and whether it was made, as the engine kept it with the batch, none
/// while the call has no answer or where it was answered before the engine kept it.
export interface DidBatch {
  halt: number;
  why: Cut;
  acts: DidAct[];
  actsMore: number;
  answer: Cut | null;
  made: boolean | null;
}

/// A version a run wrote that holds something, by its block and number, with what the owner's page says of the write
/// where the block's file says it (`[page.written]`), and whether the write is big.
export interface DidWrite {
  block: string;
  version: number;
  words: string | null;
  big: boolean;
}

/// A run that did something: the place of its latest doing, by which a later read is asked; the run, its cell, when it
/// began and when it last did something; whether it is still open and whether it is new to the owner; what woke it,
/// its first versions and how many more; its latest batch of acts, and how many it asked for before it; and each
/// version it wrote that holds something.
export interface DidBlock {
  at: number;
  run: number;
  cell: string;
  began: number;
  time: number;
  open: boolean;
  new: boolean;
  woke: DidWoke[];
  wokeMore: number;
  batches: DidBatch[];
  batchesMore: number;
  wrote: DidWrite[];
}

/// A page of what a work did: its runs that did something, newest first; how many of all of them are new to the owner;
/// when the owner last read the item, where they have; and how many runs that did something come before the oldest
/// given.
export interface DidPart {
  blocks: DidBlock[];
  fresh: number;
  read: number | null;
  earlier: number;
}

/// Which page of what a work did is asked for: the latest `count` before the place `before`, or those at `since` and
/// after; with neither, the first page, which reaches back to the oldest run the owner has not read.
export type DidAsked = { before?: number; since?: number; count?: number };

/// Why what came back does not meet what the flow requires: the key its words have in `[faults]` of
/// `agents/return/sent_back.toml`, and what was recorded of it, each value under the name of its field.
export interface Unmet {
  key: string;
  values: { name: string; value: string }[];
}

/// What a round is given: the cell's task, the results of the calls the round before asked for, or why what the
/// round before handed in was sent back.
export type Given = { kind: 'task' } | { kind: 'results'; halts: number[] } | { kind: 'sentBack'; unmet: Unmet[] };

export type Ask = { kind: 'tool'; name: string; input: string } | { kind: 'question'; who: Person; question: string };

/// A block as a round hands it in, without its content.
export interface Handed {
  block: string;
  /// Whether the run says the change matters to the cells that read the block.
  matters: boolean;
  value: string | null;
  chars: number | null;
  unreadable?: string;
}

/// What came back at the end of a round: calls asked for, blocks handed in, or nothing, the round having failed for
/// this reason, of this kind of cause; `resets` says when the usage limit it reached resets, where its report said.
export type Back =
  | { kind: 'asked'; asks: Ask[] }
  | { kind: 'handedIn'; blocks: Handed[] }
  | { kind: 'failed'; why: string; failure: Failure; resets: number | null };

export interface Round {
  /// The first being one.
  number: number;
  began: number;
  /// None while it is under way.
  ended: number | null;
  given: Given;
  /// None while it is under way, and for a round that ended after its run was abandoned.
  back: Back | null;
  spent: Spent | null;
  /// The context it ended with, in tokens; none while it is under way and where it is not known.
  context: number | null;
  /// How often its session was compacted during it.
  compactions: number;
  /// The session of its line it runs in; none for a round of a cell on no line, as an engine's act is.
  session: RoundSession | null;
  /// Each try of it the records hold, in order; none for a try that began before tries were recorded.
  tries: RoundTry[];
  /// How it missed its session's prompt cache, where it did.
  missed: Missed | null;
  /// Who asked to end it while its agent was at work, and why; absent where no one asked.
  askedToEnd?: { actor: Actor | null; why: string; cameBackFirst: boolean };
  /// Whether what it took was worked out from its calls at the models' prices, no result saying it: an estimate.
  estimated: boolean;
  /// What it cost and how long it took, or has taken so far while it is under way, against the lines of their history.
  judged: Judged;
}

/// What a round cost and how long it took against the lines of their history, as they stood when it began: `cost` none
/// while it is under way, for a round of an act and where too few rounds tell the line; `time` none where too few do.
export interface Judged {
  cost: Against | null;
  time: Against | null;
}

/// A measure against the line of its history: millionths of a dollar for a cost, milliseconds for a time, bytes for a
/// size.
export interface Against {
  value: number;
  line: Line;
  /// Whether the measure is past its line.
  past: boolean;
}

/// The line of a measure's history, in the measure's units: how many values gave it, and what they were of.
export interface Line {
  value: number;
  samples: number;
  scope: Scope;
}

/// What gave a line: the rounds of the cell, every agent's round of the flow, the calls of the tool, the flow's other
/// works, the rounds of the line, the work's own past days.
export type Scope = 'cell' | 'flow' | 'tool' | 'line' | 'days';

/// How a round missed its session's prompt cache: it went on in its session within the cache's lifetime, and its first
/// call read less than half of what the session held from the cache. `differs` names what comes before the session's
/// messages and differs from the call before, the cause by design; none where nothing does, a fault of wf-agents,
/// unless `unknown`: the records do not say why it missed.
export interface Missed {
  read: number;
  held: number;
  differs: string[];
  unknown: boolean;
}

/// The session of its line a round runs in: which of the line's sessions, as the records count them, the line's first
/// being none.
export interface RoundSession {
  line: string;
  number: number;
}

/// A try of a round, as the records hold it: what it ran on, and each time something was filled into its session,
/// what was.
export interface RoundTry {
  attempt: number;
  ran: RanOn;
  filled: Fill[][];
}

/// One thing filled into a session, as the flow's files name it: a part of the message the session keeps, by its
/// `part`; a version of a datum of the cell's context, whole, or as what changed since an earlier one; the results of
/// calls; why what a round of the run returned was sent back.
export type Fill =
  | { kind: 'part'; part: string }
  | { kind: 'whole'; block: string; version: number }
  | { kind: 'change'; block: string; version: number; since: number }
  | { kind: 'results'; halts: number[] }
  | { kind: 'sentBack'; round: number };

/// A halt of a run: a call of a tool, a limit the run reached, or a wait of the engine's.
export interface HaltRow {
  halt: number;
  what: Halt;
  /// Who answered a question halt or let the run go on at its limit, where the engine kept the act.
  actor?: Actor | null;
  made: number;
  done: number | null;
  /// How long its result is, in characters; none while it has none, and none where the engine does not hold its
  /// result, as one of a tool whose results are not kept once the engine read the work from the store again.
  chars: number | null;
  /// Why the call's result cannot be read, where it cannot: it then has no count. Left out where it can.
  unreadable?: string;
  /// Where the call has its result and the engine does not hold it, the try of a round whose message gave the result;
  /// left out where the engine holds it, or no try was given it yet.
  sentIn?: TryOf | null;
  /// How long a call of a tool took, or has taken so far while it has no result, against the line of the calls of its
  /// tool as it stood when it was made.
  time: Against | null;
  /// How long the result of a call of a tool is, in bytes, against the line of the results of the calls of its tool as
  /// it stood when it was made; none while it has no result.
  size: Against | null;
}

/// A try of a round of a run, the round's first being one and the try's first in its round being one.
export interface TryOf {
  run: number;
  round: number;
  attempt: number;
}

export type RunEnd =
  /// It finished and wrote these blocks: each is the version of its block written at `at`.
  | { kind: 'finished'; at: number; time: number; writes: Handed[] }
  /// It was abandoned and wrote nothing; with why, where the engine says why it abandoned it, as of a run whose round the
  /// run guard stopped twice. Absent where it says nothing.
  | { kind: 'abandoned'; at: number; time: number; why?: string | null };

/// One run of a cell.
export interface Run {
  run: number;
  cell: string;
  at: number;
  time: number;
  because: Cause[];
  /// The version of each block it reads or may write that it started from.
  basis: { block: string; version: number | null }[];
  rounds: Round[];
  halts: HaltRow[];
  /// None while it is open.
  end: RunEnd | null;
  spent: Spent;
}

/// One thing that happened to a work. A run stands where it started.
/// Who of the people did a step, `actor`, is absent from an engine that does not give it, and none where a person did
/// it before who did it was kept, or the engine or the outside did it.
export type Step =
  | ({ kind: 'run' } & Run)
  | {
      kind: 'wrote';
      at: number;
      time: number;
      block: string;
      by: Writer;
      /// Whether the write changed the block's meaning.
      changed: boolean;
      value: string | null;
      chars: number | null;
      unreadable?: string;
      actor?: Actor | null;
      /// The reason the person gave for the text, where one was given.
      why?: string | null;
    }
  | {
      kind: 'releaseExchange';
      at: number;
      time: number;
      sender: string;
      recipient: string;
      version: number;
      actor?: Actor | null;
      why?: string | null;
    }
  | { kind: 'letGo'; at: number; time: number; cell: string; actor?: Actor | null; why?: string | null }
  /// The work was paused: by a person, or by the engine for this reason.
  | { kind: 'paused'; at: number; time: number; by: Pauser; why: string | null; actor?: Actor | null }
  /// The work was let on again, for this reason where whoever let it on gave one.
  | { kind: 'resumed'; at: number; time: number; actor?: Actor | null; why?: string | null }
  | { kind: 'ownerWaitWithdrawn'; at: number; time: number; pause: number; itemQuestion?: number; actor?: Actor | null }
  /// The work's item was cancelled, for this reason where whoever cancelled it gave one.
  | { kind: 'cancelled'; at: number; time: number; why: string | null; actor?: Actor | null }
  /// The work's item was ended as merged by a pull request outside the engine, for this reason where whoever ended it
  /// gave one. The pull request is shown once, as the work's own (`Summary.pull`).
  | { kind: 'mergedOutside'; at: number; time: number; why: string | null; actor?: Actor | null }
  /// The work's item, cancelled, was reopened, for this reason: the work runs again as its item stands in the running
  /// scope and by its holds.
  | { kind: 'reopened'; at: number; time: number; why: string; actor?: Actor | null }
  /// A new session of the line began, or begins with the line's next round.
  | { kind: 'session'; at: number; time: number; line: string; why: SessionWhy; actor?: Actor | null; reason?: string | null };

/// Why a line began a new session: its context reached the installation's number, its line not being compacted; its
/// rounds run with another agents' program, on another model or under another account than its session's ran on; the
/// system prompt or the form of return a new session would begin with is not what its session began with, the tokens
/// of context of the session left with it where one was told; the owner asked; the service's safety check flagged the
/// line's last round; the run guard stopped it; the agents' program had lost the one before; the agents' program
/// compacted it during a round.
export type SessionWhy =
  | { kind: 'limit'; context: number; limit: number }
  | { kind: 'program'; was: string }
  | { kind: 'model'; was: string }
  | { kind: 'changed'; context: number | null }
  | { kind: 'account' }
  | { kind: 'owner' }
  | { kind: 'architect' }
  | { kind: 'flagged' }
  | { kind: 'guarded' }
  | { kind: 'batch' }
  | { kind: 'tooLong' }
  | { kind: 'lost' }
  | { kind: 'compacted' };

/// The version of its flow a work runs on, as the outline kept of it has it; of a work on no version kept (`kept`
/// false), its cells are the ids its runs name, with no title or line, and it has no lines, groups or words.
export interface Outline {
  kept: boolean;
  /// In the order of the walk; then each cell a run names that the version has not, in the order they first ran.
  cells: OutlineCell[];
  /// Each line with its cells in the order of the walk.
  lines: { name: string; cells: string[] }[];
  groups: { name: string; blocks: string[] }[];
  /// What the item's card shows, in its order: a datum, or a part the page shows of every work, whose name begins with
  /// `@`, each by its name as the flow writes it; or a section (`cardEntries`). Of a work on no version kept, its data
  /// alone.
  card: CardShown[];
  /// What the owner's page says of each block whose file says it in the version (`[page]`), in place of the words it
  /// says of every block, by the block's name. Absent from made-up data that says none.
  page?: Record<string, BlockPage>;
}

/// What the owner's page says of a block in place of the words it says of every block, as the block's file writes it:
/// of a run's write of it, the words and whether the write is big; the line of the version it shows in a section of the
/// card, `{age}` how long ago it was written; and the button of its earlier versions, `{n}` how many. Each absent where
/// the file says nothing of it.
export interface BlockPage {
  written?: { words: string; big: boolean };
  version?: string;
  earlier?: string;
}

/// A cell of the version a work runs on.
export interface OutlineCell {
  id: string;
  /// What it is called; null of a cell the version does not have.
  title: string | null;
  line: string | null;
  /// An agent runs it.
  agent: boolean;
  given: GivenBlock[];
  watches: Watch[];
  reads: Read[];
  /// Its own words, where it has them: the datum, and what the engine writes of each version of it, by the text's name.
  words: { block: string; writes: [string, SentPiece[]][] } | null;
  /// Its own questions, where it has them: the datum of which what it asks the owner and the owner's answers are
  /// versions. Absent from an engine that does not give it yet, as none.
  questions?: string | null;
}

/// One work: as it is now, and step by step from its start.
export interface WorkPage {
  summary: Summary;
  /// The title of its item.
  title: string;
  /// The level of its item, as `Item` has it.
  level: string | null;
  /// The project of its item, as `Item` has it.
  project: string | null;
  /// The tags of its item, as `Item` has them; absent from an engine that does not give them yet.
  tags?: string[];
  /// How many entries its item's record holds: its adding, each change made to it and each thing a person did to the
  /// work, which is read a page at a time (`RecordPart`); null where the record could not be read.
  record: number | null;
  /// What its item depends on and what depends on it, each with whether it is the main dependency of the item
  /// depended on.
  dependencies: Dependencies;
  /// The version of its flow it runs on, as its outline has it: what its history, its card and its talk with the owner
  /// are drawn from, a work going on and one that ended alike.
  outline: Outline;
  /// The flow it runs on, for what the owner does with a work going on; null for a work that ended.
  flow: Flow | null;
  /// In the order of the walk; none for a work that ended.
  cells: CellDetail[];
  /// Every block that has a version, by name: of the latest part, the versions its steps name and those the page reads
  /// beside them (each block's latest, its latest that holds something, the one the owner read of a section new to them,
  /// and every version of a cell's words the card does not name).
  blocks: Block[];
  /// In the order it happened, of the latest part of its history, or of the parts the page joined
  /// (`works/history-parts.ts`); a write from outside the work is no step, but a version of its block.
  steps: Step[];
  /// Why the page could not read part of the history of an ended work.
  historyFailed?: string;
  /// What comes before the steps given, where anything does. Absent from made-up data that gives the whole history.
  earlier?: Earlier | null;
  /// Where the owner's words would go now, as the engine chooses it: to each line of the flow, then about each question
  /// that stands; absent from an engine that does not give it.
  speaking?: Speaking[];
  /// Each question put to the owner, as it stands, in the order of their names; absent from an engine that does not
  /// give them.
  questions?: Question[];
}

/// What comes before a part of a work's history: the place where it begins, of the oldest of its 50 runs, or of its
/// oldest step where it holds 200 steps first, never of a run still open the latest part holds from before them, before
/// which the part before it is read; how many runs started before it, the runs still open the latest part holds from
/// before it among them; and how many new sessions of a line began before it. With what the rows of the part read from
/// before it, as the whole history gives it: `began`, of each cell with a run in the part, when the cell's latest run
/// before its first run in the part began, by the cell's name, where it has one; and `halts`, the calls the results
/// that started the part's runs came from that runs before the part made, in the order of their names, with no time or
/// size against their lines.
export interface Earlier {
  before: number;
  runs: number;
  sessions: number;
  began: Record<string, number>;
  halts: HaltRow[];
}

/// A part of a work's history: its steps, in the order of their places, each run still open from before them first in
/// the latest part; of each block a step names, the versions they name, with what the block counts; and what comes
/// before it, where anything does.
export interface StepsPart {
  steps: Step[];
  blocks: Block[];
  earlier: Earlier | null;
}

/// How a verdict on a lot came out for the lot as a whole: its last commit passed; what failed fails on main as well, so
/// that every work of it waits for main; or the commit of the work `red` is the first of the lot that fails.
export type LotResult = { kind: 'passed' } | { kind: 'held' } | { kind: 'failed'; red: number };

/// A lot the work was in over the cells of its bar, from the first to the last of them; with no result where it has no
/// verdict yet.
export interface BarLot {
  from: number;
  to: number;
  works: number[];
  result?: LotResult | null;
  steps?: number | null;
}

/// The dependencies between an item and the others, both ways: `on` the items it depends on, `by` those that depend on
/// it, each in the order of their numbers.
export interface Dependencies {
  on: Dependency[];
  by: Dependency[];
}

/// A dependency between an item and another, by the other's number, and whether it is the main one of the item
/// depended on.
export interface Dependency {
  item: number;
  main: boolean;
}

/// The architect's remark on a question: the version it is on, by its number among the versions of the questions of the
/// cell the question belongs to, none where that version is another cell's; when it was written, and what it says.
export interface Remark {
  version: number | null;
  at: number;
  text: string;
  actor?: Actor | null;
}

/// A question put to the owner, as it stands: its latest version, with the keys a return writes it with, and the
/// owner's answer to that version, where there is one.
export interface Question {
  name: string;
  /// The cell it belongs to.
  cell: string;
  /// The version an answer names: the number of the latest among the versions of its cell's questions; none where it
  /// has none, as a question of a cell with no questions of its own.
  version: number | null;
  /// The engine itself asked it, and not the cell's agent.
  engine: boolean;
  /// The cell waits for the answer: the work goes past it to no later cell until it is answered; else it goes on by
  /// the option it recommends.
  waits: boolean;
  /// The latest version withdraws it, for this reason; none while it stands.
  withdrawn: string | null;
  /// What it asks, its options and the one it recommends, counted from one; of a question withdrawn, what it last asked,
  /// none where no version that asked is kept.
  ask: string | null;
  options: { does: string; follows: string }[];
  recommends: number | null;
  /// The latest answer to the version `ask` is of, with its option counted from one, its place, its time and actor where
  /// kept, and its reason.
  /// `wrote` is the place of the version the engine wrote with the answer, if the cell has questions of its own.
  answer: { option: number; at: number; time?: number; why: string | null; wrote: number | null; actor?: Actor | null } | null;
  /// The architect's remark on it, which no agent is given: on its latest version, or on an earlier one, where it was
  /// asked anew since. None while it has none; absent from an engine that does not give it.
  remark?: Remark | null;
  reservation?: Remark | null;
  /// What the architect's remark says its latest version awaits: `overseer`, another project's name or an item as
  /// `#n`; absent where it says nothing.
  awaits?: string;
  /// Why its cell does not run now, where its condition does not hold: a question of such a cell holds the work at no
  /// cell. None while the cell runs; absent from an engine that does not give it.
  skipped?: string | null;
}

/// What the owner's words are said to: a line of the work's flow, or a cell of it.
export type SpokenTo = { kind: 'line'; line: string } | { kind: 'cell'; cell: string };

/// What the owner's words said to a line, or to a cell, would reach now, as the engine chooses it: the cell, or why no
/// cell can take them, when they are not sent.
export interface Speaking {
  to: SpokenTo;
  cell: string | null;
  refused: string | null;
}

export interface VersionPage {
  block: string;
  number: number;
  content: string;
}

export interface HaltPage {
  halt: number;
  what: Halt;
  result: string | null;
}

/// One run in full, as the Step tab draws it: the run with its rounds in detail; each new session it began, in the order
/// they were recorded; and each block it wrote, with the versions of it the run wrote, in the order written.
export interface RunPage {
  run: Run;
  sessions: (Step & { kind: 'session' })[];
  blocks: { name: string; versions: Version[] }[];
}

/// One round in full: the results it was given, and the content of each block it handed in.
export interface RoundPage {
  run: number;
  number: number;
  results: HaltPage[];
  handed: { block: string; content: string }[];
}

/// What came back of a try of a round: nothing that was kept (it is under way, or was stopped, never got as far as its
/// program, or its program printed no result); what it returned, only as much as the page shows of what the agent's
/// program printed; that the program said it failed, and why; or why what was kept of it could not be read.
export type TryBack =
  | { kind: 'nothing' }
  | {
      kind: 'returned';
      /// The agent's closing words; none where they are the structured return itself.
      text: string | null;
      /// The structured return, as pretty-printed JSON.
      structured: string | null;
      /// What the program printed of how the try went, each by the key it printed it under, in the order it printed
      /// them, with its value: a number or a text.
      printed: [string, number | string][];
    }
  | { kind: 'failed'; why: string }
  | { kind: 'unreadable'; why: string };

/// One try of a round: the message it was told, as it was written up to where it was cut, and what came back.
export interface Try {
  message: string;
  /// The message's whole length in bytes, where it was cut before its end.
  cut: number | null;
  back: TryBack;
  /// What it ran on as it began; none where its carrier kept nothing of it, as of an act of the engine's own.
  ran: RanOn | null;
}

/// What a try of an agent's round ran on, as the work's records say it was when the try began: its level, and that
/// level's model and reasoning effort.
export interface RanOn {
  level: string;
  model: string;
  effort: string | null;
}

/// The projects the installation names, in order of their names.
export interface Projects {
  names: string[];
}

/// Changes of items asked together, for one reason: made in the order given, each judged against what those before it
/// make, all of them or none.
export interface ItemChanges {
  why: string;
  changes: ChangeAsked[];
}

/// A change of an item, as whoever plans the work asks for it.
export type ChangeAsked =
  | { kind: 'title'; item: number; title: string }
  | { kind: 'level'; item: number; level: string }
  | { kind: 'dependsOn'; item: number; on: number }
  | { kind: 'noLongerDependsOn'; item: number; on: number }
  /// The item's dependency on `on` becomes the main one of `on`, which then stands whole under the item.
  | { kind: 'main'; item: number; on: number }
  | { kind: 'tag'; item: number; tag: string }
  | { kind: 'untag'; item: number; tag: string }
  | { kind: 'continues'; item: number; continues: Continues | null }
  /// The item is pinned to this account, by its name, or, with none, to none.
  | { kind: 'account'; item: number; account: string | null }
  /// The item's work stops, or stops no more, before the check that precedes the merge.
  | { kind: 'holdsBeforeMerge'; item: number; holds: boolean }
  /// The item's work goes first, or no more first, in its project's queue to check and merge.
  | { kind: 'queueFirst'; item: number; first: boolean }
  /// The item is put on hold, for this reason: its work begins no round until the hold is lifted, nor does any item of
  /// its project that only items on hold wait for. A project's root is put on hold as any item.
  | { kind: 'hold'; item: number; why: string }
  /// The item's own hold is lifted. An item not put on hold itself is refused.
  | { kind: 'unhold'; item: number }
  | { kind: 'cancel'; item: number }
  | { kind: 'reopen'; item: number };

/// Whether each change asked together changed its item, in the order asked; and what they say of each item they left
/// with more open children than the warning, left out where there is none.
export interface ItemsChanged {
  changed: boolean[];
  warnings?: string[];
}

/// What a round was told and what came back of it, each try in order, as its carrier kept them; no try where it kept
/// nothing, as of a round of the engine's own acts or of a script. Tries past what is read of a round are left out,
/// and counted.
export interface ToldPage {
  tries: Try[];
  leftOut: number;
}

/// The system prompt a line's session began with, as it was kept with the session.
export interface SystemPage {
  line: string;
  session: number;
  text: string;
}

/// A thing an agent was seen doing: a tool it used, on what its input names; what it said; a compaction of its session.
export type Doing =
  | { kind: 'tool'; name: string; on: string | null }
  | { kind: 'said'; text: string }
  | { kind: 'compacting' };

/// A thing an agent did, with the try of its round it did it in, the first being one; the try is absent from made-up
/// data.
export type Done = Doing & { attempt?: number };

/// What the agent of a round did from its start: each thing in the order done, every try in order.
export interface DoingPage {
  doing: Done[];
}

/// What a page following a round is told as it comes: each thing the round's agent does; that the round has ended and
/// all it did was told; why what was kept of it could not be read; or that the browser lost the stream.
export interface Following {
  done: (done: Done) => void;
  end: () => void;
  failed: (why: string) => void;
  lost: () => void;
}

/// What the owner does to a work.
export type Act =
  /// Writes a block people write: what the item is about, an opinion for a cell, a choice (with its value).
  | { kind: 'write'; block: string; content: string; value: string | null }
  | { kind: 'letGo'; cell: string }
  | { kind: 'releaseExchange'; sender: string; recipient: string; version: number }
  /// Lets the run at its limit go on, as the engine's own result of this call, which takes no words.
  | { kind: 'goOn'; halt: number }
  /// Lets the work on from the engine's pause.
  | { kind: 'resume' }
  /// Cancels the work's item, saying why where a reason is given, such as the item it was joined into.
  | { kind: 'cancel'; why?: string | null }
  /// Answers a version of a question, by its number, taking an option counted from one, and nothing else.
  | { kind: 'answer'; question: string; version: number; option: number }
  /// Answers the indicated version of one question in the item's talk, with a one-based option.
  | { kind: 'answerItemQuestion'; message: number; version: number; option: number }
  /// Follows the work's item: what is written to it from now on is new to the owner.
  | { kind: 'follow'; why?: string | null }
  /// Stops following the work's item: nothing is new in it any more.
  | { kind: 'unfollow'; why?: string | null }
  /// Clears what is new in the sections of the work's item's card: all that was written up to this place is read.
  | { kind: 'clear'; upto: number }
  /// Marks a message of the work's item's conversation read or unread: a cell's reply by its block and the place of the
  /// entry that wrote it, or a message of the architect by its number in the item's talk.
  | { kind: 'mark'; of: MessageOf; read: boolean }
  /// Has the line begin a new session at its next round.
  /// Says words to a cell of the work's flow, or to a line of it: to the cell the engine chooses, which the work's page
  /// shows (`speaking`).
  | { kind: 'say'; to: SpokenTo; words: string };

/// What the act that says the owner's words answers with: the cell the engine gave them to.
export interface Said {
  reached: string;
}

/// The owner, the project architect or a line of this work.
export type TalkSide = string;

/// One bounded page of the item conversation. Work places order the
/// historical words and numbered messages. Only messages have a talk number.
export interface TalkPage {
  item: number;
  title: string;
  project: string | null;
  latest: number;
  answered: TalkAnswered;
  /** Work places order all sources. Old numbered pages have no cursor. */
  before?: number | null;
  seen?: number;
  total?: number;
  earlier?: number;
  /** The project architect receives for all cells of the root. */
  root?: boolean;
  /** Each role the owner may write to, in the order offered: the architect first, then the work's lines. */
  recipients?: Recipient[];
  messages: TalkMessage[];
}

/// A role the owner may write to on an item, and why it cannot take a message now, in the engine's words; null where it
/// can.
export interface Recipient {
  role: TalkSide;
  refused: string | null;
}

/// Coverage of owner requests, grouped by the role that answered them.
/// The old owner and architect fields apply only to the two-party talk.
export interface TalkAnswered {
  owner?: number;
  architect?: number;
  byRole?: Record<string, number>;
  ownerMessages?: Record<string, number>;
}

/// The page of a talk asked for: its latest messages numbered below `before`, the latest where none is given, at most
/// `count` of them, `TALK_PAGE` where none is given.
export interface TalkAsked {
  before?: number;
  count?: number;
}

/// How many messages of a talk a page holds where none is asked for, as the engine gives it: four exchanges of the
/// owner's and the architect's.
export const TALK_PAGE = 8;

/// The most messages of a talk one page holds, as the engine gives it.
export const TALK_MOST = 100;

/// A message, with the role and the person or run that wrote it.
/// Earlier words carry a block and version in place of a message number.
export interface TalkMessage {
  n: number;
  at: number;
  from: TalkSide;
  to?: TalkSide;
  place?: number;
  words?: { block: string; original: string; cell: string; version: number; carried: [string, number] | null };
  actor?: Actor | null;
  after: number;
  text: string;
  answered: boolean;
  question?: TalkQuestion;
}

/// A choice the architect put to the owner. Its answer is independent of the talk's message receipts.
export interface TalkQuestion {
  version: number;
  ask: string;
  options: { does: string; follows: string }[];
  recommends: number;
  why: string;
  answer: number | null;
  /// Who chose that option, and why where they said.
  answeredBy?: Actor | null;
  answeredWhy?: string | null;
  /// Why the architect withdrew it, where it did; it can then no longer be answered.
  withdrawn?: string;
}

/// What is said in an item's talk, as having read the talk up to the message of this number, none being 0, and what.
/// By whom is who makes the request: the page's is the owner's side.
export interface NewTalkMessage {
  to: string;
  after: number;
  text: string;
}

/// The number a message was given in its item's talk.
export interface TalkAdded {
  n: number;
}

export interface NewItem {
  title: string;
  /// The level it is given; with none, the level the installation adds an item at where it is given none.
  level?: string | null;
  /// The project it belongs to, one the installation names.
  project: string;
  dependsOn: number[];
  /// The tags it carries; none where none is given.
  tags?: string[];
  /// The branch or pull request its work starts from; none where it starts from the head of main.
  continues?: Continues | null;
  /// The flow its work runs on.
  flow: string;
  /// What is written for it as it is added, each a block people write.
  writes: { block: string; content: string; value: string | null }[];
  /// The items it stands under: each comes to depend on it as it is added. An item is added under at least one, or as
  /// a root.
  under?: number[];
  /// Whether it is added as a root of the tree, named with the owner: only an item whose flow has no cell of an
  /// agent's may be.
  root?: boolean;
}

/// The engine as a whole: the slots of each project, the running scope, and whether it keeps waiting sessions warm.
export interface Engine {
  /// Distinct items whose work an exit would interrupt, absent from an older engine.
  itemsInFlight?: number | null;
  /// The slots of each project, in the order of the projects' names.
  slots: ProjectSlots[];
  /// Which items are open in the running scope, which says which items run; absent from an engine that does not give it
  /// yet, read as nothing open.
  scope?: RunningScope;
  /// Whether the sessions of works that wait are kept warm: the engine's own state, which the owner switches.
  keepWarm: boolean;
  /// Whether the architects answer the questions put to the owner, as their rules say: the engine's own state, which the
  /// owner switches.
  architectAnswers: boolean;
  /// The stop the engine was asked for on the command line, while it stands: no new agent round begins, and the engine
  /// ends once what is under way has, or at once.
  stopping?: Stopping | null;
}

/// The slots of a project: how many of its started works may hold one at once, and how many hold one, more than there
/// are where its slots were made fewer while they held them.
export interface ProjectSlots {
  project: string;
  slots: number;
  taken: number;
}

/// What the owner chose for the works going on when the engine starts again after a stop: `Held` closes the running
/// scope, so that nothing runs until the owner starts the engine, and `GoOn` leaves it as it stood.
export type OnRestart = 'Held' | 'GoOn';

/// A stop of the engine that stands: since when it was asked for, whether at once, and what the owner chose for the works
/// going on when the engine starts again.
export interface Stopping {
  since: number;
  atOnce: boolean;
  works?: OnRestart;
}

/// The items open in the running scope, by their numbers, and whether they are the root of every project: everything
/// runs that is not on hold. None open, nothing runs.
export interface RunningScope {
  open: number[];
  whole: boolean;
}

/// What an open did, the answer to an open: the projects with items that came to run, the items of other projects those
/// wait for that do not run, and the item whose hold keeps the opened item from running, where it is on hold.
export interface Opened {
  projects: { project: string | null; running: number; waiting: number }[];
  awaited: { item: number; project: string | null; hold: number | null }[];
  held: number | null;
}

/// What the owner does to the engine as a whole: opens the root of every project in the running scope (Start), closes
/// every item in it (Stop), or sets whether waiting sessions are kept warm or whether the architects answer. A switch's
/// act says where the switch now stands, not which way it was moved.
export type EngineAct =
  | { kind: 'open' }
  | { kind: 'close' }
  | { kind: 'keepWarm'; on: boolean }
  | { kind: 'architectAnswers'; on: boolean };

/// The item and the work that were added, and what the add says of each item it left with more open children than the
/// warning, left out where there is none.
export interface Added {
  item: number;
  work: number;
  warnings?: string[];
}

/// Why something asked of the interface was refused, in words. `kept` is there where the engine stopped as it was
/// asked: whether what was asked was kept before it stopped, and so is not to be asked again.
export interface Refusal {
  error: string;
  kept?: boolean;
}

/// Something happened: these works grew, the items changed where `items`, the copies of the database may have changed
/// where `copies`, the accounts, their usage or their usage limits where `accounts`, and an observation was added or
/// changed where `observations`. What the calls of an agent's round under way have come to changed where `going`: no
/// record of a work holds it, so a notice of it alone names no work and sets no other flag, and only the reading of
/// `GET /api/v1/system/under-way` shows it. What the engine read of the nightly workflows of the projects changed where
/// `nightly`: no record of a work holds it either, and the System view and `wf-agents wait` show it. Each is left out
/// where it did not.
export interface Changed {
  works: number[];
  items: boolean;
  copies: boolean;
  accounts: boolean;
  observations: boolean;
  going?: boolean;
  nightly?: boolean;
  /// Which projects' mains are red or could not be read, or since when, changed.
  main?: boolean;
}

/// Sends something to the interface; gives why where it is refused.
export async function send<T>(path: string, body: unknown, keepalive = false): Promise<T | null> {
  const response = await fetch(path, {
    method: 'POST',
    // A request the page sends as it is left finishes after it (`keepalive`); no other asks for it.
    ...(keepalive ? { keepalive: true } : {}),
    // The page is the owner's: the engine keeps who did each thing a person does, and an act that names nobody is refused.
    headers: { 'content-type': 'application/json', accept: 'application/json', 'x-wf-actor': 'owner' },
    body: JSON.stringify(body),
  });
  if (!response.ok) {
    // default: the error is thrown below either way, with the reason where there is one, else the path and the status.
    const refusal = (await response.json().catch(() => null)) as Refusal | null;
    // default: the engine's reason where it gave one, else the path and the status; the error is thrown either way.
    throw new Error(refusal?.error ?? `${path} answered ${response.status}`);
  }
  return response.status === 204 ? null : ((await response.json()) as T);
}

/// One part of a step that failed, and why: `works` is the push of the works' branches, any other step a part of the
/// keeping of the database's copies.
export interface CopiesFailure {
  step: string;
  why: string;
}

/// How the copies of the database stand: the engine works it out from its records of them and the time on its clock.
export type CopiesState =
  | { kind: 'ok' }
  /// Kept on the machine alone, which shares the disk they are kept against losing.
  | { kind: 'localOnly' }
  /// This many copies kept were not yet uploaded off the machine.
  | { kind: 'pending'; n: number }
  /// The newest copy is older than a day and an hour; `since` is when it was taken, none where there is none.
  | { kind: 'stale'; since: number | null }
  /// A copy is dated more than a day ahead of now: the clock is wrong.
  | { kind: 'clock' }
  /// The last step that failed, and nothing done since mends it, with each part of it that did.
  | { kind: 'failed'; at: number; failures: CopiesFailure[] }
  /// The engine keeps no copies: it runs from a script, which keeps none.
  | { kind: 'notKept' };

export interface Copies {
  state: CopiesState;
  /// The time now by the engine's clock.
  now: number;
  lastTaken: number | null;
  lastUploaded: number | null;
  pending: number;
  lastFailure: { at: number; failures: CopiesFailure[] } | null;
}

export const loadCopies = () => read<Copies>('/api/v1/backup');
export const loadItems = (since?: string, bar?: number) => {
  const query = new URLSearchParams();
  if (since !== undefined) query.set('since', since);
  if (bar !== undefined) query.set('bar', String(bar));
  return read<ItemsRead>(`/api/v1/items${query.size === 0 ? '' : `?${query}`}`);
};
export const loadWork = (work: number) => read<WorkPage>(`/api/v1/works/${work}`);
export const loadSteps = (work: number, before: number) =>
  read<StepsPart>(`/api/v1/works/${work}/steps?before=${before}`);
export const loadVersions = (work: number, block: string, before?: number, count?: number) => {
  const query = [
    ...(before === undefined ? [] : [`before=${before}`]),
    ...(count === undefined ? [] : [`count=${count}`]),
  ].join('&');
  return read<VersionsPart>(
    `/api/v1/works/${work}/blocks/${encodeURIComponent(block)}/versions${query === '' ? '' : `?${query}`}`,
  );
};
export const loadDid = (work: number, asked: DidAsked = {}) => {
  const query = [
    ...(asked.before === undefined ? [] : [`before=${asked.before}`]),
    ...(asked.since === undefined ? [] : [`since=${asked.since}`]),
    ...(asked.count === undefined ? [] : [`count=${asked.count}`]),
  ].join('&');
  return read<DidPart>(`/api/v1/works/${work}/did${query === '' ? '' : `?${query}`}`);
};
export const loadVersion = (work: number, block: string, version: number) =>
  read<VersionPage>(`/api/v1/works/${work}/versions/${encodeURIComponent(block)}/${version}`);
export const loadRun = (work: number, run: number) => read<RunPage>(`/api/v1/works/${work}/runs/${run}`);
export const loadRound = (work: number, run: number, round: number) =>
  read<RoundPage>(`/api/v1/works/${work}/runs/${run}/rounds/${round}`);
export const loadTold = (work: number, run: number, round: number) =>
  read<ToldPage>(`/api/v1/works/${work}/runs/${run}/rounds/${round}/told`);
export const loadDoing = (work: number, run: number, round: number) =>
  read<DoingPage>(`/api/v1/works/${work}/runs/${run}/rounds/${round}/doing`);
/// Follows what the round's agent does, from the round's start, telling `following` each thing as it comes, and the
/// end; gives the way to stop following, which the page calls once it no longer has the round open. A stream the
/// browser lost is not opened again by itself, which would tell every thing again from the start: the page is told,
/// and follows the round anew where it still has it open.
export function followDoing(work: number, run: number, round: number, following: Following): () => void {
  const events = new EventSource(`/api/v1/works/${work}/runs/${run}/rounds/${round}/doing/stream`);
  events.addEventListener('done', (event) => following.done(JSON.parse(event.data) as Done));
  events.addEventListener('end', () => {
    events.close();
    following.end();
  });
  events.addEventListener('failed', (event) => {
    events.close();
    following.failed((JSON.parse(event.data) as Refusal).error);
  });
  events.onerror = () => {
    events.close();
    following.lost();
  };
  return () => events.close();
}
export const loadChanges = (work: number) => read<ChangesPage>(`/api/v1/works/${work}/changes`);
export const loadRecord = (work: number, asked: RecordAsked = {}) => {
  const query = [
    ...(asked.before === undefined ? [] : [`before=${asked.before}`]),
    ...(asked.count === undefined ? [] : [`count=${asked.count}`]),
  ].join('&');
  return read<RecordPart>(`/api/v1/works/${work}/record${query === '' ? '' : `?${query}`}`);
};
export const loadUsage = (work: number, asked: UsageAsked = {}) => {
  const query = [
    ...(asked.before === undefined ? [] : [`before=${asked.before}`]),
    ...(asked.count === undefined ? [] : [`count=${asked.count}`]),
  ].join('&');
  return read<UsagePage>(`/api/v1/works/${work}/usage${query === '' ? '' : `?${query}`}`);
};
export const loadDiff = (work: number, path: string) =>
  read<DiffPage>(`/api/v1/works/${work}/changes/diff?path=${encodeURIComponent(path)}`);
export const loadSystem = (work: number, line: string, session: number) =>
  read<SystemPage>(`/api/v1/works/${work}/lines/${encodeURIComponent(line)}/sessions/${session}/system`);
export const loadHalt = (work: number, halt: number) => read<HaltPage>(`/api/v1/works/${work}/halts/${halt}`);
export const loadProjects = () => read<Projects>('/api/v1/projects');
export const act = (work: number, what: Act, keepalive = false) =>
  send<Said>(`/api/v1/works/${work}/acts`, what, keepalive);
export const loadTalk = (item: number, asked: TalkAsked = {}) => {
  const query = [
    ...(asked.before === undefined ? [] : [`before=${asked.before}`]),
    ...(asked.count === undefined ? [] : [`count=${asked.count}`]),
  ].join('&');
  type Page = Omit<TalkPage, 'messages'> & {
    messages: (TalkMessage | (Omit<TalkMessage, 'n' | 'after'> & { words: NonNullable<TalkMessage['words']> }))[];
  };
  return read<Page>(`/api/v1/items/${item}/conversation${query === '' ? '' : `?${query}`}`).then((page): TalkPage => ({
    ...page,
    // An old cell dialogue has no talk number or numerical coverage.
    messages: page.messages.map((m) => 'n' in m ? m : { ...m, n: 0, after: 0 }),
  }));
};
export const sayInTalk = (item: number, said: NewTalkMessage) => send<TalkAdded>(`/api/v1/items/${item}/talk`, said);
export const addItem = (item: NewItem) => send<Added>('/api/v1/items', item);
export const changeItems = (changes: ItemChanges) => send<ItemsChanged>('/api/v1/items/changes', changes);
export const loadEngine = () => read<Engine>('/api/v1/engine');
export const actOnEngine = (what: EngineAct) => send<Opened>('/api/v1/engine/acts', what);
