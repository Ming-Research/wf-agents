// The works page's words for what the interface gives as data: what a work does now, what it waits for, why a run
// ran, what a call is, who wrote a version, and what was taken; and the pieces a line of words is made of. Each is
// worded here once, and every part of the page that shows one takes its words from here; the
// names of the marks are the table's (`marks.tsx`).

import type {
  Ends,
  HaltRow,
  Cause,
  GuardedLately,
  Failure,
  Halt,
  HeldCall,
  ItemChanged,
  Lately,
  Limit,
  Line,
  Maker,
  Now,
  Obstacle,
  Outage,
  Person,
  RanOn,
  Run,
  Scope,
  SessionWhy,
  Spent,
  Step,
  Summary,
  Waited,
  Writer,
} from '../works-api';
import type { OrderBy, Way } from './placing';
import { waitsOf } from './waiting';

/// What a list grouped by project says where the installation's projects could not be read: why, and that the list holds
/// only the projects of its rows. One text for every page that groups by project (the console, the works, the
/// observations).
export const projectsUnreadable = (why: string): string =>
  `The page could not read the installation's projects: ${why}. A project with no item yet is not listed.`;

/// A piece of a line of words: the page's own words, a name or a value as the files write it, drawn in monospace, or a
/// link out of the page, by its words.
export type Part = string | { name: string } | { link: string; href: string };

/// A line of pieces as one text, for the pointer's tip.
export const partsText = (parts: Part[]): string =>
  parts.map((p) => (typeof p === 'string' ? p : 'name' in p ? p.name : p.link)).join('');

const SECOND = 1000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

const two = (n: number) => String(n).padStart(2, '0');

/// A time as the page shows it, in the browser's time zone: its day and its minute, `11-09 14:02`.
export function clock(ms: number): string {
  const d = new Date(ms);
  return `${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

/// A time in full, for the pointer's tip: `2026-11-09 14:02:31`.
export function fullTime(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${clock(ms)}:${two(d.getSeconds())}`;
}

/// The day of a time, `11-09`, and its minute, `14:02`, apart: a check's time gives the day only where it is not the day
/// the wait began.
export function dayOf(ms: number): string {
  return clock(ms).slice(0, 5);
}

export function minuteOf(ms: number): string {
  return clock(ms).slice(6);
}

/// When what a view shows was read, where it is not read again by itself: its minute where it was read the day `now`
/// is in, else its day too: `as of 14:32`, `as of 11-09 14:32`.
export function asOf(ms: number, now: number): string {
  return `as of ${new Date(ms).toDateString() === new Date(now).toDateString() ? minuteOf(ms) : clock(ms)}`;
}

/// What a press of the System view's "All time" does while it is the span shown: it is read once as it is picked, and
/// again only as it is picked again.
export const READ_ALL_TIME_AGAIN = 'All time — read again';

/// How long something took, in its two largest units: `45s`, `4m 12s`, `2h 5m`, `3d 4h`.
export function duration(ms: number): string {
  const n = Math.max(0, Math.round(ms / SECOND)) * SECOND;
  if (n < MINUTE) return `${n / SECOND}s`;
  if (n < HOUR) return `${Math.floor(n / MINUTE)}m ${Math.floor((n % MINUTE) / SECOND)}s`;
  if (n < DAY) return `${Math.floor(n / HOUR)}h ${Math.floor((n % HOUR) / MINUTE)}m`;
  return `${Math.floor(n / DAY)}d ${Math.floor((n % DAY) / HOUR)}h`;
}

/// Millionths of a dollar in dollars and cents, and what is less than a cent as that.
export function dollars(usdMicros: number): string {
  if (usdMicros > 0 && usdMicros < 10_000) return '<$0.01';
  return `$${(usdMicros / 1_000_000).toFixed(2)}`;
}

/// A count of tokens, short: `812`, `14.4k`, `1.2M`.
export function tokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 1_000_000) return `${(n / 1000).toFixed(n < 10_000 ? 1 : 0)}k`;
  return `${(n / 1_000_000).toFixed(1)}M`;
}

/// What a line of a measure was worked out from, in words: `12 rounds of its cell give`.
export function lineWords(line: Line): string {
  const of: Record<Scope, string> = {
    cell: 'rounds of its cell',
    flow: "agents' rounds of its flow",
    tool: 'calls of its tool',
    works: 'other works of its flow',
    line: 'rounds of its line',
    days: 'past days of its own',
  };
  return `${line.samples} ${of[line.scope]} give`;
}

/// What a project's root card writes of its architect's spend over the last 24 hours: the amount, `$1.20`, and
/// `$1.20 and more` where some of it is not known, which the card has no room to say whole ([`latelyWords`] does).
export function latelyFigure(lately: Pick<Lately, 'usdMicros' | 'unpriced'>): string {
  return lately.unpriced ? `${dollars(lately.usdMicros)} and more` : dollars(lately.usdMicros);
}

/// What pointing at a project's architect's spend over the last 24 hours says on its root card: the amount, whether
/// some of it is not known, and whether it is far above what the architect usually spends in 24 hours, by the line of
/// its own past days; or why it is not judged: no policy judges it, too few past days have passed, or they give no
/// line, the architect having spent nothing on nearly all of them.
export function latelyWords(lately: Lately): string {
  const more = lately.unpriced ? ' and more not known' : '';
  const spent = `Spent over the last 24 hours: ${dollars(lately.usdMicros)}${more}.`;
  if (lately.line === null) {
    if (lately.least === null) return `${spent} No policy is loaded, so nothing judges it.`;
    if (lately.days < lately.least) {
      return `${spent} Not judged yet: ${lately.days} of the ${lately.least} past days of its own a line needs have passed.`;
    }
    return `${spent} Not judged: its ${lately.days} past days give no line, as it spent nothing on nearly all of them.`;
  }
  const how = lately.past ? 'Far above what it usually spends' : 'Within what it usually spends';
  return `${spent} ${how}: its line is ${dollars(lately.line.value)}, which ${lineWords(lately.line)}.`;
}

/// The name of a round, as the owner copies it: `W12 run 340 round 2`.
export function roundName(work: number, run: number, round: number): string {
  return `W${work} run ${run} round ${round}`;
}

/// What pointing at the mark of the runs of a project's architect abandoned for the run guard over the last 24 hours
/// says: how many, the engine's words of why such a run is abandoned, once, then each of the latest given, its time and
/// its cell, how many more there were, and what a click opens: the latest one's last round, by its name.
export function guardedWords(work: number, guarded: GuardedLately): string {
  const runs = guarded.runs.map((r) => `${clock(r.time)}, run ${r.run} of \`${r.cell}\``).join('; ');
  const more = guarded.count - guarded.runs.length;
  const rest = more > 0 ? `; and ${more} more` : '';
  const latest = guarded.runs[0];
  const opens = latest === undefined ? '' : ` A click opens ${roundName(work, latest.run, latest.round)}.`;
  const how = guarded.count === 1 ? '1 run' : `${guarded.count} runs`;
  return `${how} abandoned for the run guard over the last 24 hours. ${guarded.why} ${runs}${rest}.${opens}`;
}

/// A count in full, its thousands apart: `12,345`.
export function count(n: number): string {
  return n.toLocaleString('en');
}

/// Lines added and removed, as a diff counts them: `+210`, `−40`.
export const linesAdded = (n: number): string => `+${count(n)}`;
export const linesRemoved = (n: number): string => `−${count(n)}`;

/// What share of a whole a part is, in whole percent: `89%`; a dash where the whole is nothing.
export function share(part: number, whole: number): string {
  return whole > 0 ? `${Math.round((100 * part) / whole)}%` : '–';
}

/// A key of what was taken, or what the page works out from them, said plainly, with its value.
export type Key = [string, string];

/// The key the page shows a cost under: the records keep it in millionths of a dollar, and the page says it in dollars.
export const DOLLARS = 'usd_micros in dollars';

/// The key the tokens sent and not read from the cache are shown under where the records do not tell those sent fresh
/// from those written to the cache (the rounds, pings and forks kept before they were told apart).
export const UNSPLIT = 'input_or_cache_written_tokens';

/// Every token that was sent: sent fresh, written to the cache, not told which of the two, and read from the cache.
export function sentTokens(spent: Spent): number {
  return spent.inputTokens + spent.cacheWrittenTokens + spent.unsplitTokens + spent.cachedTokens;
}

/// The share of what was sent that was read from the cache, as the page works it out from the records' keys: the key
/// of its working, which names the kinds of token it adds up.
export function cachedShareKey(spent: Spent): string {
  const sent = ['input_tokens', 'cache_written_tokens', ...(spent.unsplitTokens > 0 ? [UNSPLIT] : []), 'cached_tokens'];
  return `cached_tokens / (${sent.join(' + ')})`;
}

/// What a round, or rounds together, took, by each key the records keep it under, with its value, and the share read
/// from the cache.
export function spentKeys(spent: Spent): Key[] {
  return [
    [DOLLARS, dollars(spent.usdMicros)],
    ...(spent.unpriced ? [['unpriced', count(spent.unpriced)] as Key] : []),
    ['input_tokens', count(spent.inputTokens)],
    ['cache_written_tokens', count(spent.cacheWrittenTokens)],
    ...(spent.unsplitTokens > 0 ? [[UNSPLIT, count(spent.unsplitTokens)] as Key] : []),
    ['cached_tokens', count(spent.cachedTokens)],
    ['output_tokens', count(spent.outputTokens)],
    [cachedShareKey(spent), share(spent.cachedTokens, sentTokens(spent))],
  ];
}

/// Keys with their values in a line, for the pointer's tip: `rounds 3, calls 2`.
export function keysLine(keys: Key[]): string {
  return keys.map(([key, value]) => `${key} ${value}`).join(', ');
}

/// Every token a round took: what it was given, fresh or written to the cache, what it read from the cache, and what it
/// gave back.
export function allTokens(spent: Spent): number {
  return sentTokens(spent) + spent.outputTokens;
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/// What was taken, in one line: `$0.42 · 14k tokens`, or `$0.42 and more not known · 14k tokens` where some of the
/// cost is not known; how long it took is said where it began.
export function spentWords(spent: Spent): string {
  return [costWords(spent), `${tokens(allTokens(spent))} tokens`].join(' · ');
}

/// What was spent, in dollars, `$0.42`, or `$0.42 and more not known` where some of the cost is not known.
export function costWords(spent: Pick<Spent, 'usdMicros' | 'unpriced'>): string {
  return spent.unpriced ? `${dollars(spent.usdMicros)} and more not known` : dollars(spent.usdMicros);
}

/// The tokens apart, for a panel: `12k in, 3k written to the cache, 8.1k from the cache, 2.1k out`; with, where the
/// records do not tell some of those sent and not read from the cache fresh from written, `4k in or written to the
/// cache, not told apart` after the written ones.
export function tokensWords(spent: Spent): string {
  return [
    `${tokens(spent.inputTokens)} in`,
    `${tokens(spent.cacheWrittenTokens)} written to the cache`,
    ...(spent.unsplitTokens > 0 ? [`${tokens(spent.unsplitTokens)} in or written to the cache, not told apart`] : []),
    `${tokens(spent.cachedTokens)} from the cache`,
    `${tokens(spent.outputTokens)} out`,
  ].join(', ');
}

/// Why a line began a new session, as a clause: `a new one, its context of 612k tokens having reached the limit of
/// 500k`.
export function sessionWords(why: SessionWhy): string {
  switch (why.kind) {
    case 'limit':
      return `a new one, its context of ${tokens(why.context)} tokens having reached the limit of ${tokens(why.limit)}`;
    case 'program':
      return `a new one, its rounds running with another agents' program than ${why.was}`;
    case 'model':
      return `a new one, its rounds running on another model than ${why.was}`;
    case 'changed': {
      const changed = 'a new one, the rules or the form of return its agents are given having changed since it began';
      return why.context === null
        ? changed
        : `${changed}, the session it left holding ${tokens(why.context)} tokens of context`;
    }
    case 'account':
      return 'a new one, its rounds running under another account';
    case 'owner':
      return 'a new one, as the owner asked';
    case 'flagged':
      return "a new one, the service's safety check having flagged its last round";
    case 'guarded':
      return 'a new one, the run guard having stopped its last round';
    case 'tooLong':
      return "a new one, its last round's prompt having been too long for the model";
    case 'lost':
      return "begun again, the agents' program having lost it";
    case 'compacted':
      return 'it holds only a summary of what it read';
  }
}

export function personWords(person: Person): string {
  return `the ${person}`;
}

/// Who can make a precondition hold, as the engine says it from what the flow declares of each block.
export function makerWords(maker: Maker): string {
  switch (maker.kind) {
    case 'owner':
      return 'the owner';
    case 'outside':
      return `the outside (${maker.source})`;
    case 'cell':
      return `cell ${maker.cell}`;
  }
}

/// A limit a run reached.
export function limitWords(limit: Limit): string {
  return limit.of === 'returns' ? `${plural(limit.sentBack, 'return')} sent back` : `${plural(limit.made, 'call')} made`;
}

/// What kept the host from carrying a call out for now, as a clause.
export const obstacleWords = (obstacle: Obstacle): string =>
  ({
    limit: "GitHub's limit on its requests",
    fault: 'GitHub failed',
    noRunner: 'no machine took the run',
    network: 'the network failed',
  })[obstacle];

/// What a halt is, in a line.
export function haltWords(halt: Halt): string {
  switch (halt.kind) {
    case 'tool':
      return `the tool ${halt.name}`;
    case 'question':
      return `a question to ${personWords(halt.who)}`;
    case 'atLimit':
      return `the owner letting the run go on at its limit (${limitWords(halt.limit)})`;
    case 'wait':
      return halt.obstacle
        ? `the engine's wait until ${clock(halt.until)}, before the round the host kept from running is tried again: ${obstacleWords(halt.obstacle)} (${halt.failed} in a row)`
        : `the engine's wait until ${clock(halt.until)}, before a round that failed in passing is tried again (${halt.failed} in a row)`;
  }
}

/// The kind of cause of a round that failed, as a clause.
export function failureWords(failure: Failure): string {
  switch (failure) {
    case 'passing':
      return 'in passing';
    case 'held':
      return 'the host only kept it from running for now';
    case 'unreadable':
      return 'what came back could not be read';
    case 'flagged':
      return "the service's safety check flagged it";
    case 'guarded':
      return "the run guard stopped it, its context growing past what its cell's history explains";
    case 'usageLimit':
      return "the account's usage limit was reached";
    case 'cannotRun':
      return "the agents' command line cannot run";
    case 'offline':
      return 'the network cannot be reached';
    case 'unavailable':
      return "the agents' service is down, overloaded or not answering";
    case 'promptTooLong':
      return 'the prompt is too long for the model';
    case 'noModel':
      return "the service has no model of the name the round's level gives";
    case 'other':
      return 'a cause no kind tells apart';
  }
}

/// What is down in a wait every work shares: as the latest check of the outside found it while the wait holds, or else
/// as the round that met it did.
export function outageDown(outage: Outage): { failure: Failure; why: string } {
  const found = outage.checked?.found;
  return outage.holds && found?.kind === 'down' ? found : { failure: outage.failure, why: outage.why };
}

/// A text with its first letter a capital, to begin a sentence.
const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);

/// What a wait every work shares holds and until when, a sentence for each kind of cause; a usage limit ends as well
/// where the engine may move to another account.
export function heldWords(service: Outage['service'], failure: Failure, mayMove = false): string {
  if (service === 'host') return "No act of the engine's begins until it is reached again.";
  switch (failure) {
    case 'cannotRun':
      return "No agent's round begins until it runs again.";
    case 'usageLimit':
      return mayMove
        ? "No agent's round begins until the limit resets or the engine moves to another account."
        : "No agent's round begins until the limit resets.";
    case 'offline':
      return "No agent's round begins until the service is reached again.";
    case 'unavailable':
      return "No agent's round begins until the service answers again.";
    default:
      return "No agent's round begins until the cause is gone.";
  }
}

/// A wait every work shares, in sentences: what is down and since when; where the latest check of the outside found it
/// down, what it found, in the engine's words (never the error of the round that met it); and what it holds until it
/// runs again. None where it holds no work: nothing is then for the owner to know or do. A name or a value in backticks
/// in what was found is marked so (`Coded` draws it).
export function outageWords(outage: Outage): string | null {
  if (!outage.holds) return null;
  if (outage.first != null) {
    const what = outage.service === 'host' ? 'act' : 'round';
    return `${capital(failureWords(outage.failure))} since ${clock(outage.since)}. It is well again: ${workName(outage.first)}'s ${what} goes first, and the rest begin once it comes back.`;
  }
  if (outage.unchecked) {
    return `${capital(failureWords(outage.failure))} since ${clock(outage.since)}, under the account before the one now in use. The engine checks the account now in use at once, and one round goes first once it is well.`;
  }
  const found = outage.checked?.found;
  const down = outageDown(outage);
  // The check's time, without its day where that is the day the wait began.
  const at = (ms: number) => (dayOf(ms) === dayOf(outage.since) ? minuteOf(ms) : clock(ms));
  const why = outage.checked && found?.kind === 'down' ? ` At ${at(outage.checked.at)} the check found: ${sentence(found.why)}` : '';
  return `${capital(failureWords(down.failure))} since ${clock(outage.since)}.${why} ${heldWords(outage.service, down.failure, outage.mayMove)}`;
}

/// The engine's wait before a tool's call, which the host could not carry out for now, is asked for again, said as the
/// wait before a round that failed in passing is, with why.
export function heldCallWords(tool: string, held: HeldCall): string {
  return `the engine's wait until ${clock(held.until)}, before the tool ${tool} is asked for again: ${obstacleWords(held.obstacle)} (${held.failed} in a row)`;
}

/// What a work waits for, in words; a question's own words are shown beside them, in full.
export function waitedWords(waited: Waited): string {
  switch (waited.kind) {
    case 'halt': {
      const what = waited.what;
      if (what.kind === 'question') return `${personWords(what.who)}'s answer to a question`;
      if (what.kind === 'atLimit') return `the owner to let the run go on: it reached its limit, ${limitWords(what.limit)}`;
      if (what.kind === 'wait') return haltWords(what);
      if (waited.held) return heldCallWords(what.name, waited.held);
      return `the result of the tool ${what.name}${waited.who ? ` from ${personWords(waited.who)}` : ''}`;
    }
    case 'precondition':
      return `${waited.words}, which ${waited.by.map(makerWords).join(' or ')} can make hold`;
    case 'limit':
      return `the owner to let the cell go on: ${waited.by} sent it back ${
        waited.runs === 1 ? 'once' : `${waited.runs} times in a row`
      }`;
    case 'calls':
      return `the owner to let the cell go on: ${
        waited.runs === 1
          ? 'its last run asked for calls and dealt with nothing'
          : `its last ${waited.runs} runs in a row each asked for calls and dealt with nothing`
      }`;
    case 'slot':
      return 'a free slot, which the engine gives in its order';
    case 'agents': {
      const outage = waited.outage;
      if (outage.first != null) {
        const what = outage.service === 'host' ? 'act' : 'round';
        return `${workName(outage.first)}'s ${what} to come back: it is well again, and that ${what} goes first`;
      }
      return `the agents' rounds to begin again, as ${failureWords(outageDown(outage).failure)}`;
    }
    case 'stopping':
      return `the engine to start again, as it was asked to stop at ${clock(waited.since)}`;
    case 'answer':
      return `the owner's answer to the question ${waited.question}`;
    case 'outside':
      return `${waited.source} to move, before ${waited.cell} runs again: ${waited.why}`;
    case 'turn':
      return `the project's turn to check and merge, which ${workName(waited.holder)} has`;
    case 'items':
      return itemsWords(waited.items);
    case 'new':
      return `a new version of ${waited.block}, which ${waited.by.map(makerWords).join(' or ')} can write`;
  }
}

/// A work's number as the engine writes it in words, everywhere: `W5`.
export const workName = (number: number): string => `W${number}`;

/// An item's number as the engine writes it in words, everywhere: `#5`.
export const itemName = (number: number): string => `#${number}`;

/// Items by their numbers, as a line names them: `#5`, `#5 and #7`, `#5, #6 and #7`.
export function itemsWords(items: number[]): string {
  const named = items.map(itemName);
  return named.length < 2 ? named.join('') : `${named.slice(0, -1).join(', ')} and ${named[named.length - 1]}`;
}

/// The words of a work's state, the one catalogue every view names one from: the item's state line in the console, a
/// row of the Works list, the System view's tiles and a stretch of a work's bar. A work
/// that waits for anyone but the owner is waiting for them, by name (`waitingFor`).
export const STATE = {
  owner: 'Waiting for you',
  stuck: 'Stuck',
  /// The engine could not work the state out; the engine goes on with the work.
  broken: 'Broken',
  paused: 'Paused',
  /// The work is paused and no round of it has begun: it is what a work is as it is added, and until it is let on.
  notStarted: 'Not started',
  running: 'Running',
  merged: 'Merged',
  cancelled: 'Cancelled',
  /// Waiting for the items the work's item depends on to merge.
  items: 'Waiting for the items it depends on',
  /// Waiting for the project's turn to check and merge, which another work of the project has.
  turn: 'Waiting for its turn to check and merge',
  /// Waiting, where nothing the engine gives names who gives it.
  waiting: 'Waiting',
  /// The work stands at its last cell and nothing new runs it: it has nothing to do until something new comes, and
  /// waits for no one.
  idle: 'Idle',
} as const;

/// When a round that is to be given again is given: once the work is let on, or, while its pause holds it, once that
/// pause is lifted.
export const givenAgain = (now: Now): string =>
  now.kind === 'paused' ? 'to be given once the pause is lifted' : 'to be given again';

/// What pointing at a work's card says where the engine has its run's last round to be given again and a pause holds
/// it back, after the state's own words; none otherwise. The card does not tell whether the round failed or what it
/// returned was sent back, and says what is true of both.
function heldRoundWords(s: Pick<Summary, 'now' | 'cells'>): string | null {
  const held = s.now.kind === 'paused';
  const again = s.cells.some((c) => c.open !== null && c.state === 'failed');
  return held && again ? `its last round is ${givenAgain(s.now)}` : null;
}

/// What pointing at the card of an item says of how its work stands: the engine's state, in its words with the cell it
/// names, as every view says it (`stateWords`), and, where a pause holds a round that is to be given again, that.
export function stateSaid(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>, time = Date.now()): string {
  return [stateWords(s, time), heldRoundWords(s)].filter((x) => x !== null && x !== '').join(' · ');
}

/// What the history of a work on no version kept says over it: why its cells have no titles or lines (decision
/// `a-works-past-is-drawn-from-its-outline`).
export const NOT_KEPT = 'The flow this work ran on was not kept: its cells are named by the ids its records name.';

/// A work that waits for whoever else gives what it waits for, by name.
export const waitingFor = (who: string): string => `Waiting for ${who}`;

/// What the owner does that ends a wait, for each kind of end, in words: `action` is what a browser's notification of the
/// wait says to do, and `label` and `title` are what the button of a card says, and what it does on pointing at it, for
/// the kinds that have a button.
export const ENDS_WORDS = {
  answer: { action: 'pick an answer' },
  goOn: {
    action: 'let it go on past its limit',
    label: 'Let it go on',
    title: 'Give the run its next round past its limit',
  },
  letGo: {
    action: 'let it go on past its limit',
    label: 'Let it go on',
    title: 'Run the cell again past its limit',
  },
  write: { action: (block: string): string => `write ${block}` },
  resume: {
    action: "lift the engine's pause",
    label: 'Resume',
    title: "Lift the engine's pause and let the work go on",
  },
  outside: { action: "mend the agents' command line" },
} as const satisfies Record<
  Ends['kind'],
  { action: string | ((block: string) => string); label?: string; title?: string }
>;

/// What a browser's notification says besides the action of a wait: the title of the installation's wait, which no work
/// owns; the title of a followed item that merged; and a title that puts the action after the item's number.
export const NOTIFY = {
  installation: 'Let the paused works go on',
  merged: (number: number): string => `${itemName(number)} merged`,
  titled: (number: number, action: string): string => `${itemName(number)}: ${action}`,
} as const;

/// What the card of a block the owner may write says on its button, which writes the value picked, and on pointing at
/// it, before a value is picked and once one is.
export const WRITE_WORDS = {
  label: 'Confirm',
  none: 'Pick a value to write',
  writes: (block: string, value: string): string => `Write ${block} = ${value}`,
} as const;

/// What the soft light on a section of the Step says, on pointing at it: that the owner was brought to it by a link, in
/// words that leave out what the engine counts by.
export const CHOSEN_SECTION = 'Where the link you followed points';

/// What a pointer to a question does, said on pointing at it: the pointer stands in a text, and the question's card
/// elsewhere in the item's window.
export const SHOW_QUESTION = 'Show the question this points to';

/// The mark on the option the owner took in a question answered, said on pointing at it.
export const TAKEN = 'The option you took';

/// What the switch that pauses a work is: the owner's own pause of it, which the engine's pause is not.
export const OWN_PAUSE = {
  label: 'Your own pause of the work',
  on: { name: 'Start', title: 'Lift your pause and let the work go on' },
  paused: { name: 'Pause', title: 'Nothing of the work goes on by itself; what you write to it is still answered' },
} as const;

/// What a count of the things that wait for the owner counts, after the number.
export const waitCounted = (n: number): string => `${n === 1 ? 'thing waits' : 'things wait'} for you`;

/// How many things wait for the owner, the one count, said one way wherever it is said.
export const waitCount = (n: number): string => `${n} ${waitCounted(n)}`;

/// How many questions the owner may answer ahead, which hold no work yet, said one way wherever it is said.
export const aheadCount = (n: number): string =>
  `${n} ${n === 1 ? 'question' : 'questions'} you may answer ahead`;

/// How many messages of the conversations the owner has not read, the architect's and the cells' replies, said one way
/// wherever it is said.
export const unreadCount = (n: number): string => `${n} ${n === 1 ? 'message' : 'messages'} you have not read`;

/// The word beside the title of a section of an item's card that is new to the owner while the item is open.
export const NEW_WORD = 'New';

/// The word beside the writer of a message of an item's conversation that the owner has not read: the architect's, or a
/// cell's reply.
export const UNREAD_WORD = 'Unread';

/// What pointing at the mark of a cell's reply, or of a message of the architect in the item's talk, says: whether the
/// owner read it and what a click does, or why a click does nothing. A message of an item the owner does not follow is
/// unread to none, and the engine marks none of them.
export const REPLY_READ = {
  unread: 'Not read: a click on the message marks it read',
  read: 'Read: a click on the message marks it not read',
  notFollowed: 'Follow the item to mark its messages read or not read',
} as const;

/// The names of the sections of an item's window that are no datum of its card: the talk between the owner and the
/// architect, and under it what the owner says to the work's cells and their answers, each named for the one the owner
/// speaks with there.
export const WINDOW_SECTIONS = {
  talk: 'Architect',
  agents: 'Agents',
  /// What the work did, where the card names the part `@did`.
  did: 'What it did',
  /// The item's record of changes, each with who made it and why.
  changes: 'Changes',
} as const;

/// What the parts of every work say in the item's window, where its card names them: how long ago a thing was done, the
/// reason given for it, that a run is under way and what opens it on the Step tab; how many runs, changes or messages
/// are a press away, and why earlier messages could not be read; and what the window says of a part the card names that
/// the page does not know.
export const PART_WORDS = {
  ago: (age: string): string => `${age} ago`,
  why: 'Why',
  underWay: 'Under way',
  open: 'Show this run as the Step tab does',
  earlier: (n: number): string => `Show ${n} earlier`,
  earlierUnreadable: (why: string): string => `The page could not read the earlier messages: ${why}`,
  unknownPart: (name: string): string => `The card names ${name}, a part this page does not know`,
} as const;

/// What the part `@did` says in the item's window: how many of the work's runs that did something are new, what marks a
/// new one, where what the owner read ends and when they read it; what woke a run, what it left out, its batches it does
/// not show, and the mark of a text cut at its bound; a run's write the block's file gives no words for, and an add
/// whose item's number was not kept; and while the part is read, where it could not be, and with nothing done yet.
export const DID_WORDS = {
  fresh: (n: number): string => `${n} new`,
  newTitle: 'New since you last read this item',
  readUpTo: (age: string): string => `Read up to here, ${age} ago`,
  youSaid: 'You said in',
  versionOf: 'A new version of',
  more: (n: number): string => `and ${n} more`,
  earlierBatches: (n: number): string => (n === 1 ? 'and 1 earlier batch' : `and ${n} earlier batches`),
  cut: '…',
  cutTitle: 'Cut here: the Step tab shows the whole',
  wrote: 'Wrote',
  notKept: 'its number was not kept',
  /// Another project, as an act told its architect something.
  architectOf: (project: string): string => `${project}'s architect`,
  /// The overseer, as an act told it something.
  overseer: 'the overseer',
  /// What stands before what a pause waits for, after the item.
  until: 'until',
  /// What pointing at the title beside an act's item says: the item's title as the page holds it today, which may have
  /// changed since the act, or the title an add gave its item.
  titleToday: "The item's title today, which may have changed since",
  titleGiven: 'The title the add gave the item',
  /// What an act set beside its item, by the key it set it by; a key the page does not know is said by its name.
  sets: new Map([
    ['under', 'under'],
    ['depends_on', 'depending on'],
    ['no_longer_depends_on', 'no longer depending on'],
    ['waits_for', 'waiting for'],
    ['title', 'titled'],
  ]) as ReadonlyMap<string, string>,
  showSection: (title: string): string => `Show it in ${title}`,
  nothing: 'Nothing done yet',
  reading: 'Reading what it did',
  unreadable: (why: string): string => `The page could not read what it did: ${why}`,
} as const;

/// What each act the engine takes is called where what a work did shows it (`ACTS`, crates/service/src/act_tool.rs,
/// which `console/acts.json` lists for the tests), as the record of changes words what acts did to an item; an act the
/// page does not know is shown by its name.
export const ACT_WORDS: ReadonlyMap<string, string> = new Map([
  ['add', 'Added'],
  ['change', 'Changed'],
  ['pause', 'Paused'],
  ['resume', 'Let on'],
  ['cancel', 'Cancelled'],
  ['reopen', 'Reopened'],
  ['follow', 'Followed'],
  ['remark', 'Remarked on'],
  ['answer_split', 'Answered how to split'],
  ['talk', 'Said in'],
  ['tell', 'Told'],
  ['observe', 'Reported'],
  ['observations', 'Dealt with the observations'],
  ['close_pull', 'Closed pull request'],
]);

/// The name an act `tell` names the overseer by in place of a project's (`work::OVERSEER` in the engine), which
/// `console/overseer.json` holds for the tests.
export const OVERSEER = 'overseer';

/// The acts drawn as the big things a work did, their verbs semibold: those that change which items are to be done.
export const ACT_BIG: ReadonlySet<string> = new Set(['add', 'cancel', 'pause']);

/// The acts whose names are words, the title of the item an add makes or of the observation an act reports, set in
/// the page's font; what any other act names is an item, a number or a name, set in the monospace.
export const ACT_PROSE: ReadonlySet<string> = new Set(['add', 'observe']);

/// What the window says of a datum's earlier versions on the item's card: who wrote the version shown and when, the
/// button that shows the earlier ones, each with what changed from the one before it, and while they are read or where
/// they could not be.
export const VERSION_WORDS = {
  version: (n: number): string => `v${n}`,
  by: 'by',
  earlier: (n: number): string => (n === 1 ? 'Show 1 earlier version' : `Show ${n} earlier versions`),
  hide: 'Hide the earlier versions',
  reading: 'Reading the earlier versions',
  unreadable: (why: string): string => `The page could not read the earlier versions: ${why}`,
  /// What the head of a section folded at first says of its datum: how many lines its latest version holds, and when it
  /// was written, or rewritten where it has earlier versions; `age` as `age` of the console gives it.
  lines: (n: number): string => (n === 1 ? '1 line' : `${n} lines`),
  written: (age: string): string => `written ${age} ago`,
  rewritten: (age: string): string => `rewritten ${age} ago`,
} as const;

/// The words of the history chart's row of the runs before those it draws: what the row says, how many runs they are;
/// what a press does, read on pointing at it, the part before being as many runs as a part holds or fewer; while the
/// part is read; why it could not be; and why the row reads nothing, where the source reads no parts.
export const EARLIER_RUNS_WORDS = {
  row: (n: number): string => (n === 1 ? '1 earlier run' : `${n} earlier runs`),
  press: (n: number): string => (n === 1 ? 'Reads the run before these' : `Reads the ${n} runs before these`),
  reading: 'Reading the earlier runs',
  unreadable: (why: string): string => `The page could not read the earlier runs: ${why}`,
  none: 'This page reads no earlier runs',
} as const;

/// Fills the places of words a block's file gives the owner's page (`[page]`): `{age}` how long ago its version was
/// written, `{n}` how many earlier versions it has. A place the words do not hold is not filled; the compiler refuses a
/// place their key does not fill.
export const pageWords = (words: string, places: { age?: string; n?: number }): string =>
  words
    // default: a place not given is left as written, which only words with no such place are filled without.
    .replaceAll('{age}', places.age ?? '{age}')
    .replaceAll('{n}', places.n === undefined ? '{n}' : String(places.n));

/// Who did a thing to an item, in the record of its changes: the owner, a session by the name it gave itself, or the
/// architect, whose run that did it the name opens; and what is said where who did it was not kept.
export const ACTOR_WORDS = {
  owner: 'You',
  session: 'Session',
  projectArchitect: 'Architect',
  run: (work: string, run: number): string => `Open the run ${run} of ${work} that made it`,
  unknown: 'Who did it was not kept',
} as const;

/// A piece of a line of the item's record of changes: words, a name or a value in the monospace, or an item by its
/// number, which the window draws as a link to it.
export type ChangePiece = string | { name: string } | { item: number };

/// What each change of an item in its record says, in pieces: what the change did, as the engine keeps it.
export function changedPieces(what: ItemChanged): ChangePiece[] {
  switch (what.kind) {
    case 'title':
      return ['Titled it ', { name: what.title }];
    case 'level':
      return ['Put it at level ', { name: what.level }];
    case 'dependsOn':
      return ['Made it depend on ', { item: what.item }];
    case 'noLongerDependsOn':
      return ['Made it no longer depend on ', { item: what.item }];
    case 'main':
      return ['Drew ', { item: what.item }, ' under it'];
    case 'tagged':
      return ['Tagged it ', { name: what.tag }];
    case 'untagged':
      return ['Took the tag ', { name: what.tag }, ' off it'];
    case 'continues':
      return what.continues === null
        ? ['Made it continue nothing']
        : what.continues.kind === 'branch'
          ? ['Made it continue the branch ', { name: what.continues.name }]
          : ['Made it continue pull request ', { name: String(what.continues.number) }];
  }
}

/// What a step of the item's work that a person did says in the item's record of changes; none of a step that is no
/// change of the item, as a run, or that the engine or the outside did.
export function steppedPieces(step: Step): ChangePiece[] | null {
  switch (step.kind) {
    case 'paused':
      return step.by === 'owner' ? ['Paused it'] : null;
    case 'resumed':
      return ['Let it on'];
    case 'cancelled':
      return ['Cancelled it'];
    case 'mergedOutside':
      return ['Ended it as merged outside the engine'];
    case 'reopened':
      return ['Reopened it'];
    case 'wrote':
      return step.by.kind === 'owner' ? ['Wrote ', { name: step.block }] : null;
    case 'letGo':
      return ['Let ', { name: step.cell }, ' go on past its limit'];
    default:
      return null;
  }
}

/// What the record of an item's changes says of the item's first entry: that it was added.
export const ADDED_PIECES: ChangePiece[] = ['Added it'];

/// What the button under a question's card does, said on pointing at it: fold the card down to what it asks, or show it
/// whole.
export const FOLD_WORDS = { fold: 'Fold it', show: 'Show it all' } as const;

/// What the time track in an item's line says on pointing at it where it lays out only the latest days of a work that
/// never ends: how many days, and how long ago they begin and end.
export const BAR_WORDS = {
  span: (days: number, since: string, until: string): string =>
    `The latest ${days} days, from ${since} ago to ${until} ago: a work that never ends shows no more`,
} as const;

/// Whether the page runs on a Mac, whose keyboard has the Command key that others lack.
const MAC = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.userAgent);

/// The box the owner writes a message in, in either of those sections: what it says while empty, its button, and the
/// keys that press the button from the box, by the signs a Mac's keys carry, with what they do.
export const MESSAGE_BOX = {
  empty: 'Write a message',
  send: 'Send',
  key: MAC ? '⌘↩' : 'Ctrl ↩',
  keyDoes: 'send the message typed in a box of the item window',
} as const;

/// What the window says where the owner's words to a line or to a cell reach no cell: why, in the engine's words where
/// it gives them, and else that it does not say.
export const SPEAKING_WORDS = {
  noOne: (why: string): string => `No cell takes the words: ${why}`,
  unsaid: 'the engine does not say which cell the words would reach',
  noReason: 'the engine does not say why',
} as const;

/// What the bar says of a tab that runs a page older than the one the engine serves, which reading it again did not
/// bring (client/src/served.ts).
export const SERVED_WORDS = {
  old: 'Old page',
  why: 'The engine serves a newer page than this tab runs, and this tab could not bring it by itself: read the page again, bypassing the cache.',
} as const;

/// What the item's talk with the architect says: while it is read, where it could not be, what its box is for, and on
/// pointing at the mark of the owner's own message, whether the architect has answered it.
export const TALK_WORDS = {
  reading: 'Reading the talk',
  unreadable: (why: string): string => `The page could not read the talk: ${why}`,
  box: 'What to say to the architect',
  answered: 'The architect has answered it',
  waiting: 'The architect has not answered it yet',
} as const;

/// What the Usage tab says of its reads, and of the span it draws the time and the context of a work that never ends over.
export const USAGE_WORDS = {
  reading: 'Reading what the work used',
  unreadable: (why: string): string => `The page could not read what the work used: ${why}`,
  unsourced: 'this source gives no usage',
  span: (days: number, since: string, until: string): string =>
    `The latest ${days} days, from ${since} to ${until}: a work that never ends shows no more here, ` +
    'and its totals above cover its whole life',
  context: 'Context after each round',
  contextOf: (days: number): string => `Context after each round of the latest ${days} days`,
} as const;

/// What the item's window says of its record of changes while a page of it is read, and where one could not be.
export const RECORD_WORDS = {
  reading: 'Reading the record',
  unreadable: (why: string): string => `The page could not read the record: ${why}`,
  unsourced: 'this source gives no record',
} as const;

/// What the architect's remark on a question says, where the question was asked anew since it was written.
export const REMARK_WORDS = { before: 'on what was asked before' } as const;

/// Who gives what a work waits for that is not the owner's: the engine for a call it makes, a slot and the wait every
/// work shares, the sources outside the work, or else the cells, for a precondition only they make hold, any one of
/// them as it writes a block the precondition reads, so that they are said with "or", as the wait's own words say them;
/// the source a work waits on, and the work that holds the project's turn. None for what waits on the owner, which the
/// engine's list says, and for a new version of what runs the last cell, which a work waits for only where it is idle
/// and waits for no one.
function whoGives(w: Waited): string | null {
  switch (w.kind) {
    case 'halt':
      return w.who === null ? 'the engine' : null;
    case 'precondition': {
      const sources = w.by.flatMap((m) => (m.kind === 'outside' ? [m.source] : []));
      const cells = w.by.flatMap((m) => (m.kind === 'cell' ? [m.cell] : []));
      const who = sources.length > 0 ? sources : cells;
      return who.length > 0 ? who.join(' or ') : null;
    }
    case 'slot':
    case 'agents':
    case 'stopping':
      return 'the engine';
    case 'items':
      return 'the items it depends on';
    case 'outside':
      return w.source;
    case 'turn':
      return workName(w.holder);
    case 'limit':
    case 'calls':
    case 'answer':
    case 'new':
      return null;
  }
}

/// The tone a work's state takes: red for a work that waits for the owner and for one stuck, a stop either way; the
/// yellow of a call for one that waits for the calls of tools the engine carries out.
export type Tone = 'running' | 'calling' | 'owner' | 'failed' | 'quiet' | 'done';

/// A call of a tool a work waits for the result of, which the engine carries out: the tool, by its name, none for the
/// act of an engine cell, which no tool makes; the link of the CI run it runs as, where the engine gives one; the
/// runner its run, or the jobs of it, wait for, none where they wait for none; the machine whose turn it waits for,
/// since when, and the work it waits behind, none where it waits for none; and when it was made, none where the engine
/// does not say.
export interface CallWaited {
  tool: string | null;
  ci: string | null;
  queued: string | null;
  machine: { name: string; since: number; behind: number | null } | null;
  made: number | null;
}

/// The calls of tools a work waits at its cell for the results of, which the engine carries out, in the order it waits
/// for them; none where it waits for none. Its cell is then the one the engine marks as carrying out a call
/// (`calling`). The act of an engine cell under way is one such call: the engine carries it out for the run, and marks
/// its cell so.
export function callsWaited(s: Pick<Summary, 'now' | 'cells'>): CallWaited[] {
  const now = s.now;
  if (now.kind === 'round') {
    const act = s.cells.some((c) => c.cell === now.cell && c.state === 'calling');
    // default: `at` and `queuedFor` are optional on the wire: none when absent.
    return act ? [{ tool: null, ci: now.at ?? null, queued: now.queuedFor ?? null, machine: null, made: now.since }] : [];
  }
  if (now.kind !== 'waits') return [];
  return now.on.flatMap((w) =>
    engineToolCall(w)
      ? [
          {
            tool: w.what.name,
            // default: `at` is optional on the wire: none when absent.
            ci: w.at ?? null,
            // default: `queuedFor` is optional on the wire: none when absent.
            queued: w.queuedFor ?? null,
            machine: w.machine
              // default: `behind` is optional on the wire: none when absent.
              ? { name: w.machine.machine, since: w.machine.since, behind: w.machine.behind ?? null }
              : null,
            made: w.made ? w.made : null,
          },
        ]
      : [],
  );
}

/// Whether every call of a tool a work waits for the result of only waits its turn, none of them carried out now: its
/// run waits for a runner, or its measurement for the turn of its machine, or the host could not take it for now and
/// the engine asks again later.
export function callQueued(s: Pick<Summary, 'now'>): boolean {
  const now = s.now;
  // default: `queuedFor` is optional on the wire: none when absent, which asks whether it is set.
  if (now.kind === 'round') return (now.queuedFor ?? null) !== null;
  if (now.kind !== 'waits') return false;
  const calls = now.on.filter(engineToolCall);
  const waitsTurn = (w: (typeof calls)[number]) =>
    // default: `queuedFor`, `machine` and `held` are optional on the wire: none when absent, which asks whether they
    // are set.
    (w.queuedFor ?? null) !== null || (w.machine ?? null) !== null || (w.held ?? null) !== null;
  return calls.length > 0 && calls.every(waitsTurn);
}

/// Whether a work waits its turn, nothing carried out for it now and nothing it waits for the owner's or other items':
/// it waits for whoever gives it what it waits for, or every call it waits for waits its turn ([`callQueued`]). The
/// console colours such a work yellow, and the cell it stands at in its strip.
export function waitsItsTurn(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>): boolean {
  const { which } = stateOf(s);
  return which === 'waiting' || (which === 'calling' && callQueued(s));
}

/// Whether a wait is for the result of a tool's call the engine carries out.
const engineToolCall = (w: Waited): w is Extract<Waited, { kind: 'halt' }> & { what: { kind: 'tool' } } =>
  w.kind === 'halt' && w.who === null && w.what.kind === 'tool';

/// What a work that waits for calls of tools waits for, the word of its state, in pieces: each tool by its name, and
/// where it runs: in CI, a link to its run, where the engine gives the run's link, else by the engine. `Waiting for
/// run_tests in CI`. An act, which no tool makes, is said by where it runs alone: `Waiting for CI`. Where its run, or
/// the jobs of it, wait for a runner, it says which: `Waiting for run_tests in CI (queued for 14900k)`. Where it waits
/// for its turn on a machine, it says which, how long it has waited, at `time`, and behind which work: `Waiting for
/// run_tests by the engine (waiting 12m 5s for its turn on 14900k, behind W33)`; behind a run there the engine's turns
/// do not hold, it names no work.
export function callWaitParts(calls: CallWaited[], time = Date.now()): Part[] {
  return [
    'Waiting for ',
    ...calls.flatMap((c, i): Part[] => [
      ...(i === 0 ? [] : [' and ']),
      ...(c.tool === null
        ? [c.ci !== null ? { link: 'CI', href: c.ci } : 'the engine']
        : [{ name: c.tool }, ...(c.ci !== null ? [' in ', { link: 'CI', href: c.ci }] : [' by the engine'])]),
      ...(c.queued === null ? [] : [` (queued for ${c.queued})`]),
      ...(c.machine === null
        ? []
        : [
            ` (waiting ${duration(time - c.machine.since)} for its turn on ${c.machine.name}${
              c.machine.behind === null ? '' : `, behind ${workName(c.machine.behind)}`
            })`,
          ]),
    ]),
  ];
}

/// How long a work has waited for the calls of tools it waits for, from the earliest made, at `time`; none where it
/// waits for none, or the engine does not say when they were made.
export function callsTook(calls: CallWaited[], time: number): string | null {
  const made = calls.flatMap((c) => (c.made === null ? [] : [c.made]));
  return made.length === 0 ? null : duration(time - Math.min(...made));
}

/// The word of a work's state in pieces, as a line that can hold a link draws it: the calls of tools it waits for
/// with where they run (`callWaitParts`), at `time`, else the word alone.
export function stateParts(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>, time = Date.now()): Part[] {
  const state = stateOf(s, time);
  return state.tone === 'calling' ? callWaitParts(callsWaited(s), time) : [state.word];
}

/// What a work's state line says: the tone of its dot, the word of its state from the catalogue, and the cell it
/// stands at where the engine's state names one.
export interface WorkState {
  tone: Tone;
  word: string;
  /// Which state it is: a key of the catalogue (`STATE`), or `calling` for a work that waits for calls of tools, whose
  /// word is made of them. Whoever tells states apart reads this, never the word.
  which: StateKey;
  cell: string | null;
}

/// Which state a work is in, as the catalogue names it.
export type StateKey = keyof typeof STATE | 'calling';

/// The state of a work, which the engine works out once and gives as `state` (`State::of` of the engine): the page
/// takes the tone and the word of the catalogue for the key, and the cell from what the work does now. Of the engine's
/// states, a wait on the owner is waiting for you; a fault and a stalled work are stuck; a state the engine could not
/// work out is broken; a pause of the work, by itself or in a batch, is a pause, or not started where no round of
/// the work has begun; an agent's round under way is running; the calls of tools the engine carries out for a
/// cell, and the act of an engine cell under way, which the engine carries out as it does a call and marks its cell so,
/// are waited for, each by its tool and where it runs, in the yellow of a call, and are neither running nor done; a
/// work at its last cell that nothing new runs is idle; anything else waits for whoever gives it.
export function stateOf(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>, time = Date.now()): WorkState {
  const now = s.now;
  const cell =
    now.kind === 'waits' || now.kind === 'stalled' || now.kind === 'paused'
      ? now.at
      : now.kind === 'round' || now.kind === 'next'
        ? now.cell
        : null;
  const which = s.state;
  switch (which) {
    case 'owner':
      return { tone: 'owner', word: STATE.owner, which, cell };
    case 'running':
      return { tone: 'running', word: STATE.running, which, cell };
    case 'calling':
      return { tone: 'calling', word: partsText(callWaitParts(callsWaited(s), time)), which, cell };
    case 'items':
      return { tone: 'quiet', word: STATE.items, which, cell };
    case 'waiting': {
      // default: a wait no one gives names no one, and the state then says only that it waits.
      const who = [...new Set((now.kind === 'waits' ? now.on : []).flatMap((w) => whoGives(w) ?? []))];
      return { tone: 'quiet', word: who.length > 0 ? waitingFor(who.join(' and ')) : STATE.waiting, which, cell };
    }
    case 'idle':
      return { tone: 'quiet', word: STATE.idle, which, cell };
    case 'paused':
      return { tone: 'quiet', word: STATE.paused, which, cell };
    case 'notStarted':
      return { tone: 'quiet', word: STATE.notStarted, which, cell };
    case 'stuck':
      return { tone: 'failed', word: STATE.stuck, which, cell };
    case 'broken':
      return { tone: 'failed', word: STATE.broken, which, cell };
    case 'merged':
      return { tone: 'done', word: STATE.merged, which, cell };
    case 'cancelled':
      return { tone: 'quiet', word: STATE.cancelled, which, cell };
  }
}

/// The states the list of works tells apart, in the order of its column of states and of the buttons that filter it:
/// waiting for the owner, stuck (a state that cannot be worked out with it), running, waiting for another (the calls
/// of tools among it), idle, paused, not started, merged and cancelled. Each is a key of the catalogue, which names it.
export const LISTED_STATES = [
  'owner',
  'stuck',
  'running',
  'waiting',
  'idle',
  'paused',
  'notStarted',
  'merged',
  'cancelled',
] as const;

export type ListedState = (typeof LISTED_STATES)[number];

/// Which of the states the list tells apart a work is in, by its state's tone and key (`stateOf`).
export function listedState(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>): ListedState {
  const { tone, which } = stateOf(s);
  if (tone === 'owner') return 'owner';
  if (tone === 'failed') return 'stuck';
  if (tone === 'running') return 'running';
  if (tone === 'done') return 'merged';
  if (which === 'cancelled' || which === 'notStarted' || which === 'paused' || which === 'idle') return which;
  return 'waiting';
}

/// The tone of the dot each state the list tells apart is drawn with on its button, the tone its works' state lines
/// take; the calls of tools, among those waiting for another, take a tone of their own.
export const LISTED_TONES: Record<ListedState, Tone> = {
  owner: 'owner',
  stuck: 'failed',
  running: 'running',
  waiting: 'quiet',
  idle: 'quiet',
  paused: 'quiet',
  notStarted: 'quiet',
  merged: 'done',
  cancelled: 'quiet',
};

/// How many works, in words: `1 work`, `7 works`.
export const worksCounted = (n: number): string => `${n} ${n === 1 ? 'work' : 'works'}`;

/// The words of the list of works' filter by state: the name of its buttons together; what a button says on pointing
/// at it, the state, how many works are in it and what a press does; how many works it hides, after the count of the
/// works; what the head of a project's group says on pointing at its count and at its cost, where the filter hides some
/// of its works; and what the group says where it hides them all.
export const HIDDEN_WORDS = {
  label: 'The states whose works the list shows or hides',
  button: (state: ListedState, n: number, hidden: boolean): string => {
    const them = n === 1 ? 'it' : 'them';
    return `${STATE[state]}: ${worksCounted(n)}${hidden ? `, hidden. Press to show ${them}` : `. Press to hide ${them}`}`;
  },
  count: (n: number): string => `${n} hidden by state`,
  groupCount: (shown: number, hidden: number): string => `${worksCounted(shown)} shown, ${hidden} hidden by state`,
  groupCost: 'What all its works cost, those hidden too',
  all: (n: number): string => (n === 1 ? 'Its one work is hidden by state' : `Its ${n} works are all hidden by state`),
} as const;

/// The cell a work is stopped at, for the owner or by the engine, whose mark is drawn as `stopped` wherever the work's
/// cells are drawn (state-marks.ts); none while it is not so stopped. Where the engine names no cell, the cell with a
/// run open.
export function stoppedAt(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>): string | null {
  const { tone } = stateOf(s);
  if (tone !== 'owner' && tone !== 'failed') return null;
  const now = s.now;
  if (now.kind === 'round' || now.kind === 'next') return now.cell;
  if (now.kind === 'waits' || now.kind === 'stalled' || now.kind === 'paused') {
    return now.at;
  }
  // default: where no cell is open the work stops at no cell.
  return s.cells.find((c) => c.open !== null)?.cell ?? null;
}

/// The first line of a text, for a line of a list.
// default: `split` gives at least one part; the empty text is for the indexing type only.
export const firstLine = (text: string): string => text.trim().split('\n')[0] ?? '';

/// A text as a sentence: as it is where it ends as a sentence does, in English or in Chinese, else with a full stop; so
/// that reasons said one after another each read as one. The engine's own rule (`flow::agents::sentence`).
export function sentence(text: string): string {
  const t = text.trim();
  return t === '' || /[.?!。？！]$/.test(t) ? t : `${t}.`;
}

/// A reason as a line of words says it, where no name can be set in the monospace: its names and values without the
/// backticks that mark them (a card draws them in the monospace, by `Coded` in `parts.tsx`).
export const plain = (text: string): string => text.replace(/`([^`\n]+)`/g, '$1');

/// What the head of a column of the Works list that orders it says on pointing at it: the order a press gives it, by
/// the way it would run.
export const ORDER_WORDS: Record<OrderBy, Record<Way, string>> = {
  item: { descending: 'Order by item, the newest first', ascending: 'Order by item, the oldest first' },
  title: { ascending: 'Order by title, from A to Z', descending: 'Order by title, from Z to A' },
  state: {
    ascending: 'Order by state: waiting for you, stuck, running, waiting, idle, paused, not started, merged, cancelled',
    descending:
      'Order by state: cancelled, merged, not started, paused, idle, waiting, running, stuck, waiting for you',
  },
  level: {
    descending: 'Order by level, the highest first, those with none last',
    ascending: 'Order by level, the lowest first, those with none last',
  },
  cellLevel: {
    descending: "Order by the cell's level, the highest first, those with none last",
    ascending: "Order by the cell's level, the lowest first, those with none last",
  },
  cost: { descending: 'Order by cost, the dearest first', ascending: 'Order by cost, the cheapest first' },
  time: {
    descending: 'Order by the time its rounds took, the longest first',
    ascending: 'Order by the time its rounds took, the shortest first',
  },
  last: {
    descending: 'Order by when something last happened, the latest first',
    ascending: 'Order by when something last happened, the earliest first',
  },
};

/// The name of the group of what belongs to no project, in a list grouped by project, and what it holds, on pointing at
/// it.
export const NO_PROJECT = {
  shown: 'no project',
  title: 'what was added before items had projects',
} as const;

/// What a column of levels holds where the engine gives no level, and why, on pointing at it.
export const NO_LEVEL = {
  shown: '–',
  level: 'The engine cannot say the level its rounds run at',
  cellLevel: 'It stands at no cell an agent runs at, or the engine cannot say its level',
} as const;

/// What a figure of a work holds where the engine could not read the records it is made from (`Summary.unreadable`), and why,
/// on pointing at it.
export const UNREADABLE_FIGURE = {
  shown: '–',
  title: 'The engine could not read the records this is made from; the state says why',
} as const;

/// A work's state in a line: its state's word; how long it has waited, at `time`, for the calls of tools it waits for;
/// and the cell where the state names one; as the Works list's column of states says it, `Paused · R0`, `Merged`,
/// `Waiting for run_tests in CI · 4m 12s · I1`.
export function stateWords(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>, time = Date.now()): string {
  const { tone, word, cell } = stateOf(s, time);
  const took = tone === 'calling' ? callsTook(callsWaited(s), time) : null;
  return [word, took, cell].filter((x) => x !== null && x !== '').join(' · ');
}

/// What a work does now, in its view's line: its state's words, and why: for what waits on the owner, the engine's
/// reasons, each a sentence; for a fault, a state that cannot be worked out or a stall, what is wrong, a stall as the
/// engine says it; for what waits on another, what it waits for, but the calls of tools, which its state's words say;
/// and for an idle work nothing, as it waits for no one.
export function nowWords(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>, time = Date.now()): string {
  const now = s.now;
  const waits = waitsOf(s);
  const asked = waits.map((w) => sentence(firstLine(w.why))).join(' ');
  const why =
    // A state that cannot be worked out is said whatever else the work waits for.
    now.kind === 'broken'
      ? [asked, now.words].filter((x) => x !== '').join(' ')
      : waits.length > 0
        ? asked
        : now.kind === 'fault'
          ? now.words
          : now.kind === 'stalled'
            ? now.why
            : now.kind === 'waits' && s.state !== 'idle'
              ? now.on.filter((w) => !engineToolCall(w)).map(waitedWords).join('; ')
              : null;
  return [stateWords(s, time), why === null ? null : plain(why)].filter((x) => x !== null && x !== '').join(' · ');
}

/// The tone of what a work does now, as its state takes it (`stateOf`).
export const nowTone = (s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>): Tone => stateOf(s).tone;

/// Why a cell ran or would run, after the block's name where the cause has one. A change a cell after it made is said
/// to be one; the run is a way round only when every one of its causes is (`wayRound`).
export function causeRest(cause: Cause, wayRound = false): string {
  if (cause.kind === 'noRecord') return 'it had not run before';
  if (cause.kind === 'results') return `the results of the ${plural(cause.halts.length, 'call')} it asked for came back`;
  const how =
    cause.workedFrom === null ? 'new to it' : `changed since the v${cause.workedFrom} it last worked from`;
  const behind = cause.behind ? `, written by a cell after it${wayRound ? ': a way round' : ''}` : '';
  return `${how}${behind}`;
}

export function causeWords(cause: Cause, wayRound = false): string {
  const rest = causeRest(cause, wayRound);
  return cause.kind === 'changed' ? `${cause.block} ${rest}` : rest;
}

/// A run is a way round when each of its reasons is a block whose meaning a cell after it last changed.
export function isWayRound(run: Pick<Run, 'because'>): boolean {
  return run.because.length > 0 && run.because.every((c) => c.kind === 'changed' && c.behind);
}

/// Who wrote a version.
export function writerWords(writer: Writer): string {
  switch (writer.kind) {
    case 'owner':
      return 'the owner';
    case 'outside':
      return 'the outside';
    case 'run':
      return writer.cell;
  }
}

/// Whether a run is open: neither finished nor abandoned.
export const isOpen = (run: Pick<Run, 'end'>): boolean => run.end === null;

/// How long a run took from its start: to its end, or until now while it is open.
export function runTook(run: Pick<Run, 'time' | 'end'>, now: number): number {
  // default: a run that has not ended has run until now.
  return (run.end?.time ?? now) - run.time;
}

/// What a run's latest round ran on, as the records of its latest try say; none of a run no agent's round of which
/// kept it, as an engine cell's.
export function ranLast(run: Pick<Run, 'rounds'>): RanOn | null {
  for (const round of [...run.rounds].reverse()) {
    const ran = round.tries[round.tries.length - 1]?.ran;
    if (ran) return ran;
  }
  return null;
}

/// What a call's row says where the engine does not hold its result, as one of a tool whose results are not kept: that
/// the result is in the message of the round given it, which `message` opens; or, where no round was given it yet,
/// that.
export const RESULT_NOT_KEPT = {
  sent: 'its result is not kept: it is in the message of the round given it',
  message: 'the message that gave its result',
  none: 'its result is not kept, and no round was given it yet',
} as const;

/// What the Step tab says while it reads the run it shows, and where the read failed.
export const RUN_WORDS = {
  reading: 'Reading the run',
  unreadable: (why: string): string => `The page could not read the run: ${why}`,
} as const;

/// A call's state in words: when it was made and, once it has one, when its result came; a call with no result of a
/// run that was abandoned was withdrawn with it.
export function callState(row: HaltRow, abandoned = false): string {
  const made = `made ${clock(row.made)}`;
  if (row.done !== null) return `${made}, done in ${duration(row.done - row.made)}`;
  return abandoned ? `${made}, withdrawn with its run` : `${made}, no result yet`;
}

/// What a cancel does, said before the owner makes one.
export const CANCEL_DOES = 'Nothing of it goes on until its item is reopened, and then it goes on from where it stopped';

/// What the owner is asked for as they cancel a work, which is kept with the cancel.
export const CANCEL_WHY = 'Why it is cancelled, in a sentence, such as the item it was joined into';

/// The reason a cancel was given, as a work's state line and the System view's list of cancels say it: on pointing at
/// it, what it is; and where whoever cancelled gave none, that.
export const CANCELLED_WHY = { title: 'Why its item was cancelled', none: 'no reason given' } as const;

/// Whether a work has ended: merged, or its item cancelled.
export function hasEnded(summary: Pick<Summary, 'now'>): boolean {
  return summary.now.kind === 'merged' || summary.now.kind === 'cancelled';
}

