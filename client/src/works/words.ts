// The page's words for what the interface gives as data: the works page's words (what a work does now, what it waits
// for, why a run ran, what a call is, who wrote a version, and what was taken), the console's and the System view's
// too, the sentences of a read that failed again (the works, work, observations and settings pages) and of a flow file
// that could not be read (the flow page's two sites), and the pieces a line of words is made of. Each is worded here
// once, and every part of the page that shows one takes its words from here. It also holds the words of the pages and
// parts that say them from the page's frame and from the console, the flow chart and the works page: what each view says
// beside what it draws, and what the pointer says on it. What writes a flow's definition as its files write it, the
// names of the marks and the flow view's own words are in `../words.ts`.

import { byAPerson } from '../works-api';
import type {
  Actor,
  Ends,
  HaltRow,
  Cause,
  Failure,
  Halt,
  HeldCall,
  ItemChanged,
  Lately,
  Limit,
  Line,
  LotResult,
  Maker,
  Now,
  Obstacle,
  Outage,
  Person,
  RanOn,
  Run,
  RunningScope,
  Scope,
  SessionWhy,
  Spent,
  Step,
  Summary,
  Waited,
  Writer,
} from '../works-api';
import type { BarKind } from '../console/track';
import type { ItemStanding } from '../console/items';
import type { OrderBy, Way } from './placing';
import type { Period } from '../route';
import { waitsOf } from './waiting';

/// What a list grouped by project says where the installation's projects could not be read: why, and that the list holds
/// only the projects of its rows. One text for every page that groups by project (the console, the works, the
/// observations).
export const projectsUnreadable = (why: string): string =>
  `The page could not read the installation's projects: ${why}. A project with no item yet is not listed.`;

/// The span the System view counts over: its name in the links, and its title on pointing at it.
export const SPAN_WORDS: Record<Period, { name: string; title: string }> = {
  week: { name: 'This week', title: "From this week's Monday" },
  '4w': { name: '4 weeks', title: 'From the Monday three weeks before this one' },
  all: { name: 'All time', title: 'Everything the engine recorded' },
};

/// The subject of each read of the System view that can fail, as its line says it. The week under way is read apart
/// from the span only while All time is shown, for the Now part.
const READ_SAYS = {
  works: 'The works could not be read',
  engine: 'The engine could not be read',
  span: 'The span could not be read',
  week: 'The week under way could not be read',
  going: 'What the rounds under way have come to could not be read',
} as const;

/// The line of the System view that says which of its reads failed, each with why, in the order the view draws them,
/// and that what is shown is from before.
export function systemReadFailedWords(failed: { read: keyof typeof READ_SAYS; why: string }[]): string {
  return `${failed.map((f) => `${READ_SAYS[f.read]}: ${f.why}.`).join(' ')} What is shown is from before.`;
}

/// The Copies row of the System view, when the copies could not be read, with why.
export const copiesFailedWords = (why: string): string => `could not be read: ${why}`;

/// The list of each page that could not be read again, by the name the page gives it.
const AGAIN_SUBJECTS = {
  observations: 'The observations',
  settings: 'The settings',
  work: 'The work',
  works: 'The works',
} as const;

/// A page's list that could not be read again, with why, and that what is shown is from before.
export function readAgainWords(what: keyof typeof AGAIN_SUBJECTS, why: string): string {
  return `${AGAIN_SUBJECTS[what]} could not be read again: ${why}. What is shown is from before.`;
}

/// The Observations list, its filters and its page controls.
export const OBSERVATION_WORDS = {
  name: 'Observations',
  number: (n: number) => `O${n}`,
  list: 'observations',
  reading: 'Reading the observations',
  failed: (why: string) => `The page could not read the observations: ${why}`,
  count: (kept: number, matching: number) => kept === matching ? `${kept} observations` : `${matching} of ${kept} observations`,
  groupCount: (count: number, partial: boolean) => `${count} ${count === 1 ? 'observation' : 'observations'}${partial ? ' on this page' : ''}`,
  groupOpen: (count: number) => `${count} open`,
  groupOpenTitle: (count: number, partial: boolean) => `${count} not handled yet${partial ? ' on this page' : ''}`,
  none: 'No observation yet',
  noMatch: 'No observations match the filters',
  noneHere: 'No observations on this page',
  noneOf: (project: string | null) => `No observation of project ${project} yet`,
  status: 'Observation status',
  statusFilter: 'Filter by status',
  statuses: (count: number) => count === 0 ? 'Status' : `Status (${count})`,
  statusSelected: 'Selected',
  statusUnselected: 'Not selected',
  open: 'Open',
  openWhy: 'No item took it in yet, or only one whose work was cancelled',
  handled: 'Handled',
  handledWhy: 'An item whose work is not cancelled took it in',
  chooseFilter: (name: string, selected: boolean) => selected ? `Remove ${name} from the filter` : `Filter by ${name}`,
  filterByTag: 'Filter by tag',
  tags: (count: number) => count === 0 ? 'Tags' : `Tags (${count})`,
  readingTags: 'Reading observation tags',
  noTags: 'No observation tags',
  noTagsHere: 'No observation tags on this page',
  allTags: 'All tags',
  allTagsTitle: 'Browse all observation tags by name',
  selectedTags: 'Selected tags',
  selectedTagsTitle: 'Show the tags in the filter',
  noSelectedTags: 'No tags selected',
  previousTags: 'Previous tags',
  previousTagsTitle: 'Show the preceding page of tags',
  nextTags: 'Next tags',
  nextTagsTitle: 'Show the following page of tags',
  tagsFailed: (why: string, hadTags: boolean) => hadTags
    ? `Observation tags could not be read again: ${why}. What is shown is from before.`
    : `The page could not read observation tags: ${why}`,
  clear: 'Clear filters',
  newer: 'Newer',
  newerTitle: 'Read the newer page of observations',
  older: 'Older',
  olderTitle: 'Read the older page of observations',
  addedBy: 'added by',
  engine: 'engine',
  engineWork: 'The work it was added for',
  reportedBy: 'reported by',
  takenInBy: 'taken in by',
  cancelled: 'Its work was cancelled',
  kept: 'kept',
  cell: 'cell',
} as const;

/// What an agent is sent that could not be read, with why: the flow is shown without it.
export const agentSentUnreadable = (why: string): string =>
  `What an agent is sent could not be read, and the flow is shown without it: ${why}`;

/// A tool's file that could not be read, with why.
export const toolFileUnreadable = (why: string): string => `The tool's file could not be read: ${why}`;

/// A piece of a line of words: the page's own words, a name or a value as the files write it, drawn in monospace, a
/// link out of the page, by its words, or an item, by its number, as a link to it in the console.
export type Part = string | { name: string } | { link: string; href: string } | { item: number };

/// A line of pieces as one text, for the pointer's tip.
export const partsText = (parts: Part[]): string =>
  parts.map((p) => (typeof p === 'string' ? p : 'name' in p ? p.name : 'item' in p ? itemName(p.item) : p.link)).join('');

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

/// Millionths of a dollar works spent: in dollars and cents below `wholeFrom` millionths, in whole dollars from it, and `$0` for
/// none. Where it is not given, what a level's rounds took is whole from a hundred dollars.
export function spentDollars(usdMicros: number, wholeFrom = 100_000_000): string {
  if (usdMicros === 0) return '$0';
  if (usdMicros < wholeFrom) return dollars(usdMicros);
  return `$${Math.round(usdMicros / 1_000_000).toLocaleString('en')}`;
}

/// A count of tokens, short: `812`, `14.4k`, `1.2M`.
export function tokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 1_000_000) return `${(n / 1000).toFixed(n < 10_000 ? 1 : 0)}k`;
  return `${(n / 1_000_000).toFixed(1)}M`;
}

/// A count of tokens, or words that hold one, as the page says it of what was taken: `at least 14k` where some of the
/// counts it adds up are not all known.
export function atLeast(spent: Pick<Spent, 'uncounted'>, said: string): string {
  return spent.uncounted ? `at least ${said}` : said;
}

/// What the page says where a share or a figure cannot be worked out from what is known.
export const NOT_KNOWN = 'not known';

/// What a line of a measure was worked out from, in words: `12 rounds of its cell give`.
export function lineWords(line: Line): string {
  const of: Record<Scope, string> = {
    cell: 'rounds of its cell',
    flow: "agents' rounds of its flow",
    tool: 'calls of its tool',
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
    ...(spent.uncounted ? [['uncounted', count(spent.uncounted)] as Key] : []),
    ['input_tokens', atLeast(spent, count(spent.inputTokens))],
    ['cache_written_tokens', atLeast(spent, count(spent.cacheWrittenTokens))],
    ...(spent.unsplitTokens > 0 ? [[UNSPLIT, atLeast(spent, count(spent.unsplitTokens))] as Key] : []),
    ['cached_tokens', atLeast(spent, count(spent.cachedTokens))],
    ['output_tokens', atLeast(spent, count(spent.outputTokens))],
    [cachedShareKey(spent), spent.uncounted ? NOT_KNOWN : share(spent.cachedTokens, sentTokens(spent))],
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

/// Every token a round took, short, as the page says it: `14k`, or `at least 14k`.
export function totalTokens(spent: Spent): string {
  return atLeast(spent, tokens(allTokens(spent)));
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/// What was taken, in one line: `$0.42 · 14k tokens`, or `$0.42 and more not known · 14k tokens` where some of the
/// cost is not known; how long it took is said where it began.
export function spentWords(spent: Spent): string {
  return [costWords(spent), `${totalTokens(spent)} tokens`].join(' · ');
}

/// What was spent, in dollars, `$0.42`, or `$0.42 and more not known` where some of the cost is not known.
export function costWords(spent: Pick<Spent, 'usdMicros' | 'unpriced'>): string {
  return spent.unpriced ? `${dollars(spent.usdMicros)} and more not known` : dollars(spent.usdMicros);
}

/// The tokens apart, for a panel: `12k in, 3k written to the cache, 8.1k from the cache, 2.1k out`; with, where the
/// records do not tell some of those sent and not read from the cache fresh from written, `4k in or written to the
/// cache, not told apart` after the written ones.
export function tokensWords(spent: Spent): string {
  const said = (n: number) => atLeast(spent, tokens(n));
  return [
    `${said(spent.inputTokens)} in`,
    `${said(spent.cacheWrittenTokens)} written to the cache`,
    ...(spent.unsplitTokens > 0 ? [`${said(spent.unsplitTokens)} in or written to the cache, not told apart`] : []),
    `${said(spent.cachedTokens)} from the cache`,
    `${said(spent.outputTokens)} out`,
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
    case 'architect':
      return 'a new one, as the project architect asked';
    case 'flagged':
      return "a new one, the service's safety check having flagged its last round";
    case 'guarded':
      return 'a new one, the run guard having stopped its last round';
    case 'batch':
      return 'a new one for the next batch';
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
      return `the run waiting to go on past its limit (${limitWords(halt.limit)})`;
    case 'wait':
      return halt.obstacle
        ? `the engine's wait until ${clock(halt.until)}, before the round the host kept from running is tried again: ${obstacleWords(halt.obstacle)} (${halt.failed} in a row)${halt.why ? `: ${halt.why}` : ''}`
        : `the engine's wait until ${clock(halt.until)}, before a round that failed in passing is tried again (${halt.failed} in a row)`;
  }
}

/// What happened at a halt, including who released a run that reached its limit.
export function haltRowWords(row: HaltRow): string {
  if (row.what.kind === 'atLimit' && row.done !== null) {
    return `the run let on by ${actorSaid(row.actor)} past its limit (${limitWords(row.what.limit)})`;
  }
  return haltWords(row.what);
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
      return 'the run guard stopped it';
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
    case 'ended':
      return 'the owner or the overseer ended it';
    case 'other':
      return 'a cause no kind tells apart';
  }
}

/// A list of window names as a parenthesis after a name, none where the engine has read none.
const windowsWords = (windows: string[] | undefined): string => (windows === undefined || windows.length === 0 ? '' : ` (${windows.join(', ')})`);

/// The cause of a wait every work shares as a clause: the kind of cause and the account it was found under. For a usage
/// limit that account is whose limit it is, with the windows the service refuses calls in where the engine has read
/// them. The cause is the outage itself for what its round met, or what `outageDown` gives.
export function outageCauseWords(outage: Outage, cause: { failure: Failure; account?: string | null }): string {
  const { failure, account } = cause;
  if (account == null) return failureWords(failure);
  if (failure === 'usageLimit') {
    // The windows kept are of the account of what is down.
    const windows = account === outageDown(outage).account ? outage.windows : undefined;
    return `the usage limit of account ${account}${windowsWords(windows)} was reached`;
  }
  return failure === 'cannotRun' ? `${failureWords(failure)} (met under account ${account})` : failureWords(failure);
}

/// What is down in a wait every work shares: as the latest check of the outside found it while the wait holds, or else
/// as the round that met it did.
export function outageDown(outage: Outage): { failure: Failure; why: string; account?: string | null } {
  const found = outage.checked?.found;
  return outage.holds && found?.kind === 'down'
    ? { failure: found.failure, why: found.why, account: outage.checked?.account }
    : { failure: outage.failure, why: outage.why, account: outage.account };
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
    return `${capital(outageCauseWords(outage, outage))} since ${clock(outage.since)}. It is well again: ${workName(outage.first)}'s ${what} goes first, and the rest begin once it comes back.`;
  }
  if (outage.unchecked) {
    return `${capital(outageCauseWords(outage, outage))} since ${clock(outage.since)}, under the account before the one now in use. The engine checks the account now in use at once, and every work goes on once it is well.`;
  }
  const found = outage.checked?.found;
  const down = outageDown(outage);
  // The check's time, without its day where that is the day the wait began.
  const at = (ms: number) => (dayOf(ms) === dayOf(outage.since) ? minuteOf(ms) : clock(ms));
  const why = outage.checked && found?.kind === 'down' ? ` At ${at(outage.checked.at)} the check found: ${sentence(found.why)}` : '';
  const resets = down.failure === 'usageLimit' && outage.resets != null ? ` It resets at ${clock(outage.resets)}.` : '';
  return `${capital(outageCauseWords(outage, down))} since ${clock(outage.since)}.${resets}${why} ${heldWords(outage.service, down.failure, outage.mayMove)}`;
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
    case 'exchange':
      return `the owner or overseer to let ${waited.recipient} take input ${waited.version} from ${waited.sender} after ${waited.runs} deliveries`;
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
    case 'left': {
      const blocks = waited.blocks.join(', ');
      return `the owner to let the cell go on: its last ${waited.runs} returns in a row each asked for no call and left ${blocks} undealt with at the same version`;
    }
    case 'slot':
      return 'a free slot, which the engine gives in its order';
    case 'agents': {
      const outage = waited.outage;
      if (outage.first != null) {
        const what = outage.service === 'host' ? 'act' : 'round';
        return `${workName(outage.first)}'s ${what} to come back: it is well again, and that ${what} goes first`;
      }
      const down = outageDown(outage);
      const { failure } = down;
      const resets = failure === 'usageLimit' && outage.resets != null ? `, resetting at ${clock(outage.resets)}` : '';
      // Another cause outside every work holds the rounds of every work, an account's own wait included.
      const own = outage.own === true && failure === 'usageLimit' ? '; only the works pinned to it wait' : '';
      return `the agents' rounds to begin again, as ${outageCauseWords(outage, down)}${resets}${own}`;
    }
    case 'usageCeiling':
      return `${waited.account}'s ${waited.ceiling.percent}% ${usageWindowName(waited.ceiling.window)} ceiling to reset at ${clock(waited.until)}`;
    case 'providerLimit':
      return waited.until === null
        ? `${waited.account}'s provider to lift its usage limit${windowsWords(waited.windows)}`
        : `${waited.account}'s provider limit${windowsWords(waited.windows)} to reset at ${clock(waited.until)}`;
    case 'stopping':
      return `the engine to start again, as it was asked to stop at ${clock(waited.since)}`;
    case 'answer':
      return `the owner's answer to the question ${waited.question}`;
    case 'outside':
      return `${waited.source} to move, before ${waited.cell} runs again: ${waited.why}`;
    case 'turn':
      return waited.lot.length > 1
        ? `the project's turn to check and merge, which ${worksNamed(waited.lot)} have together`
        : `the project's turn to check and merge, which ${workName(waited.holder)} has`;
    case 'items':
      return itemsWords(waited.items);
    case 'new':
      return `a new version of ${waited.block}, which ${waited.by.map(makerWords).join(' or ')} can write`;
    case 'first':
      return `the first version of ${waited.block}, which ${waited.by.map(makerWords).join(' or ')} can write`;
    case 'gathering':
      return `the engine to run it at ${clock(waited.until)}, or once ${waited.versions} versions of ${waited.data.join(', ')} are new (${waited.gathered} now)`;
  }
}

/// A work's number as the engine writes it in words, everywhere: `W5`.
export const workName = (number: number): string => `W${number}`;

/// An item's number as the engine writes it in words, everywhere: `#5`.
export const itemName = (number: number): string => `#${number}`;

/// The works that hold the turn together, by their numbers, in the order their commits are made: `W5, W9, W7`.
function worksNamed(works: number[]): string {
  return works.map((work) => workName(work)).join(', ');
}

/// What the page says of a lot a work was checked and merged in.
export const LOT_WORDS = {
  /// The words of a lot on the bar, said on pointing at a block that lies in it.
  onBar: (lot: { works: number[]; result?: LotResult | null; steps?: number | null }): string => {
    const works = `In the lot ${worksNamed(lot.works)}`;
    // default: a lot the engine gave no result of has no verdict yet, as the lot a work is in now has none.
    const result = lot.result ?? null;
    if (result === null) return `${works}: no verdict yet`;
    switch (result.kind) {
      case 'passed':
        return `${works}: passed`;
      case 'held':
        return `${works}: waits for main`;
      case 'failed': {
        // default: the engine gives the steps of every verdict; made-up data that gives none judged none before the last.
        const judged = lot.steps ?? 0;
        // `steps` counts commits judged, not rounds of the search: a host may judge them all at the same time.
        const found = `found by judging ${judged} earlier commit${judged === 1 ? '' : 's'}`;
        return `${works}: ${workName(result.red)} red, sent back, the others checked again; ${found}`;
      }
    }
  },
} as const;

/// Items by their numbers, as a line names them: `#5`, `#5 and #7`, `#5, #6 and #7`.
export function itemsWords(items: number[]): string {
  const named = items.map(itemName);
  return named.length < 2 ? named.join('') : `${named.slice(0, -1).join(', ')} and ${named[named.length - 1]}`;
}

/// The words of a work's state, the one catalogue every view names one from: the item's state line in the console, a
/// row of the Works list, the System view's tiles and a stretch of a work's bar. A work
/// that waits for anyone but the owner is waiting for them, by name (`waitingFor`).
export const STATE = {
  owner: 'Waiting for the owner',
  stuck: 'Stuck',
  /// The engine could not work the state out; the engine goes on with the work.
  broken: 'Broken',
  paused: 'Paused',
  /// The engine paused the work before any round of it began.
  notStarted: 'Not started',
  /// The work's item is on hold, by its own hold or by the holds of every item of its project that depends on it;
  /// where the hold is another item's, its words name it (`onHoldWith`).
  onHold: 'On hold',
  /// The work's item is outside the running scope: not open, and no running item of its project depends on it.
  outOfScope: 'Out of scope',
  running: 'Running',
  merged: 'Merged',
  completed: 'Completed without changes',
  cancelled: 'Cancelled',
  /// Waiting for the items the work's item depends on to end.
  items: 'Waiting for the items it depends on',
  /// Waiting for the project's turn to check and merge, which another work of the project has.
  turn: 'Waiting for its turn to check and merge',
  /// Waiting, where nothing the engine gives names who gives it.
  waiting: 'Waiting',
  /// The work stands at its last cell and nothing new runs it: it has nothing to do until something new comes, and
  /// waits for no one.
  idle: 'Idle',
} as const;

/// The state of a work whose item is on hold with another, the item the hold was put on, in pieces, its number a link
/// to it: `On hold with #357`.
export const onHoldWith = (item: number): Part[] => [`${STATE.onHold} with `, { item }];

/// The item whose hold a work's item is on hold with, where the work is on hold by another item's hold; none where it
/// is not on hold, or is on hold by its own.
export const holdWith = (s: Pick<Summary, 'item' | 'now'>): number | null =>
  s.now.kind === 'onHold' && s.now.hold.from !== s.item ? s.now.hold.from : null;

/// When a round that is to be given again is given: as the work goes on; while its pause holds it, once that pause is
/// lifted; while its item's hold holds it, once the hold is lifted; while it is out of the running scope, once its item
/// is in the scope.
export const givenAgain = (now: Now): string =>
  now.kind === 'paused'
    ? 'to be given once the pause is lifted'
    : now.kind === 'onHold'
      ? 'to be given once the hold is lifted'
      : now.kind === 'outOfScope'
        ? 'to be given once its item is in the running scope'
        : 'to be given again';

/// What pointing at a work's card says where the engine has its run's last round to be given again and a pause holds
/// it back, after the state's own words; none otherwise. The card does not tell whether the round failed or what it
/// returned was sent back, and says what is true of both.
function heldRoundWords(s: Pick<Summary, 'now' | 'cells'>): string | null {
  const held = s.now.kind === 'paused' || s.now.kind === 'onHold' || s.now.kind === 'outOfScope';
  const again = s.cells.some((c) => c.open !== null && c.state === 'failed');
  return held && again ? `its last round is ${givenAgain(s.now)}` : null;
}

/// What pointing at the card of an item says of how its work stands: the engine's state, in its words with the cell it
/// names, as every view says it (`stateWords`), and, where a pause holds a round that is to be given again, that.
export function stateSaid(s: Pick<Summary, 'item' | 'state' | 'now' | 'cells' | 'waits' | 'pausedBy'>, time = Date.now()): string {
  return [stateWords(s, time), heldRoundWords(s)].filter((x) => x !== null && x !== '').join(' · ');
}

/// What a work's state line says of a work that leads the merge queue of its project.
export const LEADS = 'Leads the next lot once in the merge queue, holding no work back';

/// The mark itself, short enough not to widen the column of states: [`LEADS`] is its title.
export const LEADS_MARK = 'Leads once queued';

/// What the history of a work on no version kept says over it: why its cells have no titles or lines (decision
/// `a-works-past-is-drawn-from-its-outline`).
export const NOT_KEPT = 'The flow this work ran on was not kept: its cells are named by the ids its records name.';

/// A work that waits for whoever else gives what it waits for, by name.
export const waitingFor = (who: string): string => `Waiting for ${who}`;

/// What the owner does that ends a wait, for each kind of end, in words: `action` is what a browser's notification of the
/// wait says to do, and `label` and `title` are what the button of a card says, and what it does on pointing at it, for
/// the kinds that have a button.
const PICK_ANSWER = { action: 'pick an answer' } as const;
export const ENDS_WORDS = {
  answer: PICK_ANSWER,
  itemAnswer: PICK_ANSWER,
  goOn: {
    action: 'let it go on past its limit',
    label: 'Let it go on',
    title: 'Give the run its next round past its limit',
  },
  releaseExchange: {
    action: 'let the exchange continue',
    label: 'Continue exchange',
    title: 'Allow more deliveries from this sender to this line',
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
    title: 'Lift the pause',
    delivery: 'If its dependencies are complete, resuming can mark this item as delivered.',
  },
  outside: { action: "mend the agents' command line" },
} as const satisfies Record<
  Ends['kind'],
  { action: string | ((block: string) => string); label?: string; title?: string; delivery?: string }
>;

/// What a browser's notification says besides the action of a wait: the title of a followed item that merged; and a
/// title that puts the action after the item's number.
export const NOTIFY = {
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

/// The mark on the option taken in an answered question, and the label beside the answerer's reason.
export const optionTakenBy = (actor: Actor | null | undefined): string => `Option taken by ${actorSaid(actor)}`;
export const ANSWERED_WORD = 'answered';

/// What the bar's switch of the architects' answers says: its name, which stays the same in either state so that
/// nothing in the bar moves when it is turned, and what each state does on pointing at it.
export const ARCHITECT_ANSWERS_WORDS = {
  name: 'Architects answer',
  onTitle:
    "Each project's architect answers ordinary questions and can choose any option. It also answers about a hold before a merge that it set itself. Other holds before a merge, credentials and whether to follow the policy stay with the owner. The architect also lets on works the engine paused or stopped at a limit. Only the owner or overseer can release a limit on messages between agents. The architect gives a reason for what it decides.",
  offTitle:
    "Each project's architect can still answer how to split the work and leave remarks. Other questions and works held by the engine wait for the owner.",
} as const;

/// The button that closes the framed box where an act asks why before it is sent, the same for every such act, and what
/// it does on pointing at it: it acts on nothing and keeps the reason typed (decision
/// an-items-acts-ask-in-a-framed-box-under-them).
export const ASK_CANCEL = {
  label: 'Cancel',
  title: 'Close this without changing anything; what you typed is kept',
} as const;

/// What the item window says of an item's hold: the two acts, each asking why (decision
/// a-hold-is-kept-on-its-item-and-inherited-when-all-dependents-are-on-hold), in the words of every act that asks why;
/// what Hold says on pointing at it where the item is on hold with another, whose hold its own outlasts; what pointing
/// at the line of a hold's reason says, the item it was put on named where it is another; what pointing at the mark of
/// an item put on hold itself says; and what refuses a hold where the page has no way to change an item.
export const HOLD_WORDS = {
  hold: {
    trigger: 'Hold',
    title: 'Put the item on hold: its work begins no round, nor does the work of any item of its project only held items depend on',
    question: 'Put this item on hold?',
    does: 'The items of its project only held items depend on are put on hold with it. A round under way ends as it would; a check or merge under way goes on to its end',
    reason: 'Why it is put on hold',
    why: 'Why it is put on hold, in a sentence',
    confirm: 'Put on hold',
    needReason: 'Write a reason to put the item on hold',
    pending: 'Waiting for the engine to put the item on hold',
  },
  unhold: {
    trigger: 'Unhold',
    title: "Take the item off hold: its work goes on where it stands, in its project's order, as slots come free",
    question: 'Take this item off hold?',
    does: 'The items it depends on are let go on with it, unless another hold keeps them',
    reason: 'Why it is taken off hold',
    why: 'Why it is taken off hold, in a sentence',
    confirm: 'Take off hold',
    needReason: 'Write a reason to take the item off hold',
    pending: 'Waiting for the engine to take the item off hold',
  },
  holdWithTitle: (item: number): string =>
    `Put a hold of its own on the item, so that it stays on hold when ${itemName(item)} is taken off hold`,
  reasonTitle: 'Why the item was put on hold',
  reasonWithTitle: (item: number): string => `Why ${itemName(item)} was put on hold`,
  mark: 'On hold',
  cannot: 'This page cannot change items.',
} as const;

/// The words that lead the line of the reason an item was put first in its project's queue to check and merge, and
/// what pointing at that line says.
export const QUEUE_WORDS = {
  lead: 'First in the merge queue: ',
  reasonTitle: 'Why the item was put first in the merge queue',
} as const;

/// What a count of the things that wait for the owner counts, after the number.
export const waitCounted = (n: number): string => `${n === 1 ? 'thing waits' : 'things wait'} for the owner`;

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

/// The names of the sections of an item's window that are no datum of its card: the item's conversation, the part of
/// what the work did, and the item's record of changes.
export const WINDOW_SECTIONS = {
  talk: 'Conversation',
  /// What the work did, where the card names the part `@did`.
  did: 'What it did',
  /// The item's record of changes, each with who made it and why.
  changes: 'Changes',
} as const;

/// What the parts of every work say in the item's window, where its card names them: how long ago a thing was done, the
/// reason given for it, that a run is under way and what opens it on the Step tab; how many runs, changes or messages
/// are a press away; and what the window says of a part the card names that the page does not know.
export const PART_WORDS = {
  ago: (age: string): string => `${age} ago`,
  why: 'Why',
  underWay: 'Under way',
  open: 'Show this run as the Step tab does',
  earlier: (n: number): string => `Show ${n} earlier`,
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
  youSaid: 'The owner said in',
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
  unpinned: 'cleared the account pin',
  mergeHoldSet: 'set a merge hold',
  mergeHoldCleared: 'cleared the merge hold',
  /// What an act set beside its item, by the key it set it by; a key the page does not know is said by its name.
  sets: new Map([
    ['under', 'under'],
    ['depends_on', 'depending on'],
    ['no_longer_depends_on', 'no longer depending on'],
    ['waits_for', 'waiting for'],
    ['parent', 'among the items under'],
    ['before', 'before'],
    ['title', 'titled'],
    ['account', 'pinned to account'],
    ['line', 'on line'],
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
  ['new_session', 'Requested a new session for'],
  ['hold', 'Put on hold'],
  ['unhold', 'Took off hold'],
  ['order', 'Moved'],
  ['order_layer', 'Put in order what depends on'],
  ['resume', 'Let on'],
  ['go_on', 'Let go on past the limit of'],
  ['cancel', 'Cancelled'],
  ['reopen', 'Reopened'],
  ['follow', 'Followed'],
  ['remark', 'Remarked on'],
  ['answer', 'Answered'],
  ['talk', 'Said in'],
  ['ask_item', 'Asked in'],
  ['withdraw_question', 'Withdrew a question in'],
  ['publish_notice', 'Published a project notice'],
  ['withdraw_notice', 'Withdrew the project notice'],
  ['tell', 'Told'],
  ['observe', 'Reported'],
  ['observations', 'Dealt with the observations'],
  ['close_pull', 'Closed pull request'],
]);

/// What each act the engine no longer takes was called, which the rounds of the past that made it still show it by
/// (principle the-past-as-it-ran): the act that answered how a work is split, before an answer was one act for every
/// question; and the pause of an item and the withdrawal of a wait marked on the owner, before an item's hold took
/// their place.
export const RETIRED_ACT_WORDS: ReadonlyMap<string, string> = new Map([
  ['answer_split', 'Answered how to split'],
  ['pause', 'Paused'],
  ['withdraw_owner_wait', 'Withdrew the owner wait for'],
]);

/// The verb a past act is told by: the engine's act's, or a retired act's; none of a name the page does not know.
export const actVerb = (name: string): string | undefined => {
  if (ACT_WORDS.has(name)) return ACT_WORDS.get(name);
  return RETIRED_ACT_WORDS.get(name);
};

/// The name an act `tell` names the overseer by in place of a project's (`work::OVERSEER` in the engine), which
/// `console/overseer.json` holds for the tests.
export const OVERSEER = 'overseer';

/// The acts drawn as the big things a work did, their verbs semibold: those that change which items are to be done.
export const ACT_BIG: ReadonlySet<string> = new Set(['add', 'cancel', 'hold']);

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

/// The title of the link from a change of an item to the architect's run that made it; who made it is said by
/// `actorSaid`.
export const ACTOR_WORDS = {
  run: (work: string, run: number): string => `Open the run ${run} of ${work} that made it`,
  session: 'the session ',
} as const;

/// Who did a thing, as a sentence names them: the owner, the session by its name, the architect of a project by the
/// project's name, or someone who was not kept if the record has no actor. The command line uses the same words,
/// and `start` capitals the first letter for a sentence that begins with them.
export function actorSaid(actor: Actor | { Architect: { project: string } } | null | undefined, start = false): string {
  const words =
    actor === undefined || actor === null
      ? 'someone who was not kept'
      : actor === 'Owner'
        ? 'the owner'
        : 'Session' in actor
          ? `${ACTOR_WORDS.session}${actor.Session}`
          : 'Line' in actor
            ? actor.Line.line
            : `the architect of ${actor.Architect.project}`;
  return start ? `${words.charAt(0).toUpperCase()}${words.slice(1)}` : words;
}

export const projectArchitect = (project: string | null | undefined): string =>
  actorSaid(project == null ? null : { Architect: { project } });

export const waitMakers = (architect: string | null | undefined): string =>
  architect == null ? actorSaid('Owner') : `${actorSaid('Owner')} or ${projectArchitect(architect)}`;

export const waitMakersLine = (architect: string | null | undefined): string => `Waiting for ${waitMakers(architect)}.`;

/// A person's pause, said with who paused it as the record keeps it, or as someone who was not kept where it kept none.
/// Only a pause by a person is said so: the engine's pause is what waits on the owner, and names no one.
export const pausedWords = (actor: Actor | null | undefined): string => `${STATE.paused} by ${actorSaid(actor)}`;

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
    case 'account':
      return what.account === null
        ? ['Made it run under the account in use']
        : ['Pinned it to the account ', { name: what.account.account }, ' of ', { name: what.account.program }];
    case 'holdsBeforeMerge':
      return what.holds
        ? ['Made it stop before the check that precedes the merge']
        : ['Made it no longer stop before the check that precedes the merge'];
    case 'queueFirst':
      return what.first ? ['Put it first in the merge queue'] : ['Took it off the front of the merge queue'];
    case 'repairsMain':
      return what.failure === null ? ['Unlinked it from the failure on main'] : ['Linked it to a failure on main'];
    case 'hold':
      return what.reason === null ? ['Took it off hold'] : ['Put it on hold: ', what.reason];
    case 'order':
      return what.before !== null
        ? ['Moved ', { item: what.item }, ' before ', { item: what.before }]
        : ['Moved ', { item: what.item }, what.first ? ' first' : ' last'];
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
    case 'ownerWaitWithdrawn':
      return [step.itemQuestion === undefined ? 'Withdrew the owner wait' : 'Moved the owner wait to a talk question'];
    case 'cancelled':
      return ['Cancelled it'];
    case 'mergedOutside':
      return ['Ended it as merged outside the engine'];
    case 'reopened':
      return ['Reopened it'];
    case 'wrote':
      return byAPerson(step.by) ? ['Wrote ', { name: step.block }] : null;
    case 'session':
      return step.why.kind === 'architect' ? ['Requested a new session for ', { name: step.line }] : null;
    case 'releaseExchange':
      return ['Let ', { name: step.recipient }, ` take input ${step.version} from `, { name: step.sender }, ' past the exchange limit'];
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

/// The box the owner writes a message in: what it says while empty, its button, what the button says while a send is
/// on its way, and the keys that press the button from the box, by the signs a Mac's keys carry, with what they do.
export const MESSAGE_BOX = {
  empty: 'Write a message',
  send: 'Send',
  waiting: 'Waiting for the engine to confirm the previous send',
  key: MAC ? '⌘↩' : 'Ctrl ↩',
  keyDoes: 'send the message typed in a box of the item window',
} as const;

export const DRAFT_WORDS = { storageFailed: 'The browser could not save the draft change.' } as const;

/// What the bar says of a tab that runs a page older than the one the engine serves, which reading it again did not
/// bring (client/src/served.ts).
export const SERVED_WORDS = {
  old: 'Old page',
  why: 'The engine serves a newer page than this tab runs, and this tab could not bring it by itself: read the page again, bypassing the cache.',
} as const;

/// Reading, addressing and sending an item message. A receipt concerns the recipient's answer.
export const TALK_WORDS = {
  reading: 'Reading the talk',
  unreadable: (why: string): string => `The page could not read the talk: ${why}`,
  questionMissing: 'The talk did not return this question.',
  withdrawn: 'Withdrawn by the architect',
  cellWithdrawn: 'Withdrawn',
  latest: 'Show latest messages',
  recommendation: 'Reason for the recommendation',
  box: 'Item message',
  recipient: 'Recipient',
  writeTo: (role: string) => `Write the message to ${role}`,
  cannot: (role: string, why: string) => `${role} cannot take a message now: ${why}`,
  choose: 'Choose a recipient',
  gone: (role: string, why?: string | null) =>
    // default: where the engine gave no reason, the line is still not among the item's recipients.
    `${role} cannot receive this message. ${why || 'This line is unavailable.'} Choose a recipient before sending.`,
  refused: (role: string, why: string) => `The message to ${role} was refused. ${why} Choose a recipient before sending again.`,
  noReceipt: 'The engine gave no message number.',
  recover: (role: string) => `Open saved draft for ${role}`,
  reply: (role: string) => `Reply to ${role}`,
  answered: 'The recipient has answered this message',
  waiting: 'The recipient still owes an answer',
} as const;

/// What Quote and Discuss say on pointing at them, of the item draft their passage goes into and the recipient they
/// leave or select, and the mark that takes a quote off the draft.
export const QUOTE_WORDS = {
  intoTalk: 'Quote this passage in the item draft and keep its recipient',
  discuss: 'Quote this question in the item draft and select its line if available',
  remove: 'Remove the quote',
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
  underWay: 'under way',
  notRunningBetween: (keys: string): string => `Not running: ${keys}`,
  models: 'Models',
  toolsAndEngine: "Tools and the engine's steps",
  notRunning: 'Not running',
  legend: "What the bar's colours mean",
  lineFirst: "the line's first",
  noContext: 'No round recorded its context',
  contextChart: 'The context after each round',
  noRound: 'No round has begun',
  agentRounds: "rounds of agents' cells",
  firstToLast: "first round's begin to last round's end",
  pings: 'keep-warm pings',
  whereTime: 'Where the time went',
  notRecorded: 'not recorded',
  whereCost: 'Where the cost went',
  shareOfCost: 'share of the cost',
  sessions: 'Sessions',
  tools: 'Tools',
} as const;

/// What the item's window says of its record of changes while a page of it is read, and where one could not be.
export const RECORD_WORDS = {
  reading: 'Reading the record',
  unreadable: (why: string): string => `The page could not read the record: ${why}`,
  unsourced: 'this source gives no record',
} as const;

/// What the architect's remark on a question says, where the question was asked anew since it was written.
export const REMARK_WORDS = {
  before: 'on what was asked before',
  awaits: (what: string): string =>
    `The architect waits for ${what === 'overseer' ? 'the overseer' : what.startsWith('#') ? what : `the architect of ${what}`}.`,
} as const;

/// Who gives what a work waits for that is not the owner's: the engine for a call it makes, a slot, the wait every
/// work shares and a cell that gathers, the sources outside the work, or else the cells, for a precondition only they
/// make hold, any one of them as it writes a block the precondition reads, so that they are said with "or", as the
/// wait's own words say them; the source a work waits on, and the work that holds the project's turn. None for what
/// waits on the owner, which the engine's list says, and for a new version of what runs the last cell, which a work
/// waits for only where it is idle and waits for no one.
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
    case 'usageCeiling':
    case 'providerLimit':
    case 'stopping':
    case 'gathering':
      return 'the engine';
    case 'items':
      return 'the items it depends on';
    case 'outside':
      return w.source;
    case 'turn':
      return w.lot.length > 1 ? worksNamed(w.lot) : workName(w.holder);
    case 'exchange':
    case 'limit':
    case 'calls':
    case 'left':
    case 'answer':
    case 'new':
    case 'first':
      return null;
  }
}

/// The tone a work's state takes: red for a work that waits for the owner and for one stuck, a stop either way; the
/// yellow of a call for one that waits for the calls of tools the engine carries out.
export type Tone = 'running' | 'calling' | 'owner' | 'failed' | 'onHold' | 'quiet' | 'done';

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
export const engineToolCall = (w: Waited): w is Extract<Waited, { kind: 'halt' }> & { what: { kind: 'tool' } } =>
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

/// Whether a person's pause holds a work whose state says something else than Paused: a round still under way,
/// whatever it waits for, or that it has not started. Its own state word names who paused it, as `pausedWords` says; a
/// work that has ended is held by no pause.
export function pausedUnder(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits' | 'paused'>): boolean {
  const ended = s.now.kind === 'merged' || s.now.kind === 'completed' || s.now.kind === 'cancelled';
  return s.paused === 'owner' && !ended && stateOf(s).which !== 'paused';
}

/// The word of a work's state in pieces, as a line that can hold a link draws it: the calls of tools it waits for
/// with where they run (`callWaitParts`), at `time`; where its item is on hold with another, that, the item a link
/// (`onHoldWith`); else the word alone; and, where a person's pause holds the work beside it, who paused it
/// (`pausedUnder`).
export function stateParts(
  s: Pick<Summary, 'item' | 'state' | 'now' | 'cells' | 'waits' | 'paused' | 'pausedBy'>,
  time = Date.now(),
): Part[] {
  const state = stateOf(s, time);
  const held = holdWith(s);
  const parts =
    state.tone === 'calling'
      ? callWaitParts(callsWaited(s), time)
      : state.which === 'onHold' && held !== null
        ? onHoldWith(held)
        : [state.word];
  return pausedUnder(s) ? [...parts, ' · ', pausedWords(s.pausedBy)] : parts;
}

/// The word of a work's state in a line of words: its state's word (`stateOf`), and where its item is on hold with
/// another, that, naming the item the hold was put on (`onHoldWith`).
function stateWord(s: Pick<Summary, 'item' | 'now'>, state: WorkState): string {
  const held = state.which === 'onHold' ? holdWith(s) : null;
  return held === null ? state.word : partsText(onHoldWith(held));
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
/// states, a wait on the owner is waiting for the owner; a fault and a stalled work are stuck; a state the engine could not
/// work out is broken; the engine's pause of the work is a pause, or not started where no round of the work has begun;
/// an item's hold is on hold, and the running scope that does not reach the item out of scope; an agent's round under
/// way is running; the calls of tools the engine carries out for a cell, and the act of an engine cell under way, which
/// the engine carries out as it does a call and marks its cell so, are waited for, each by its tool and where it runs,
/// in the yellow of a call, and are neither running nor done; a work at its last cell that nothing new runs is idle;
/// anything else waits for whoever gives it.
export function stateOf(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits' | 'pausedBy'>, time = Date.now()): WorkState {
  const now = s.now;
  const cell =
    now.kind === 'waits' ||
    now.kind === 'stalled' ||
    now.kind === 'paused' ||
    now.kind === 'onHold' ||
    now.kind === 'outOfScope'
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
      return {
        tone: 'quiet',
        // default: a pause the work's page names no maker of is said by the maker its state names, and where that names
        // none either, as someone who was not kept.
        word: s.now.kind === 'paused' && s.now.by === 'owner' ? pausedWords(s.pausedBy ?? s.now.actor) : STATE.paused,
        which,
        cell,
      };
    case 'notStarted':
      return { tone: 'quiet', word: STATE.notStarted, which, cell };
    case 'onHold':
      return { tone: 'onHold', word: STATE.onHold, which, cell };
    case 'outOfScope':
      return { tone: 'quiet', word: STATE.outOfScope, which, cell };
    case 'stuck':
      return { tone: 'failed', word: STATE.stuck, which, cell };
    case 'broken':
      return { tone: 'failed', word: STATE.broken, which, cell };
    case 'merged':
      return { tone: 'done', word: STATE.merged, which, cell };
    case 'completed':
      return { tone: 'done', word: STATE.completed, which, cell };
    case 'cancelled':
      return { tone: 'quiet', word: STATE.cancelled, which, cell };
  }
}

/// The states the list of works tells apart, in the order of its column of states and of the buttons that filter it:
/// waiting for the owner, stuck (a state that cannot be worked out with it), running, waiting for another (the calls
/// of tools among it), idle, paused, on hold, out of scope, not started, merged and cancelled. Each is a key of the
/// catalogue, which names it.
export const LISTED_STATES = [
  'owner',
  'stuck',
  'running',
  'waiting',
  'idle',
  'paused',
  'onHold',
  'outOfScope',
  'notStarted',
  'merged',
  'completed',
  'cancelled',
] as const;

export type ListedState = (typeof LISTED_STATES)[number];

/// Which of the states the list tells apart a work is in, by its state's tone and key (`stateOf`).
export function listedState(s: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>): ListedState {
  const { tone, which } = stateOf(s);
  if (tone === 'owner') return 'owner';
  if (tone === 'failed') return 'stuck';
  if (tone === 'running') return 'running';
  if (tone === 'done') return which === 'completed' ? 'completed' : 'merged';
  if (
    which === 'cancelled' ||
    which === 'notStarted' ||
    which === 'paused' ||
    which === 'onHold' ||
    which === 'outOfScope' ||
    which === 'idle'
  ) {
    return which;
  }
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
  onHold: 'onHold',
  outOfScope: 'quiet',
  notStarted: 'quiet',
  merged: 'done',
  completed: 'done',
  cancelled: 'quiet',
};

/// How many works, in words: `1 work`, `7 works`.
export const worksCounted = (n: number): string => `${n} ${n === 1 ? 'work' : 'works'}`;

/// The words of the list of works' filter by state: the name of its buttons together; what a button says on pointing
/// at it, the state, how many works are in it, whether they are shown and what a press does; how many works it hides,
/// after the count of the works; what a project's group says when some or all of its works are hidden.
export const HIDDEN_WORDS = {
  trigger: 'Filter by state',
  label: 'The states whose works the list shows or hides',
  shown: 'Shown',
  hidden: 'Hidden',
  button: (state: ListedState, n: number, hidden: boolean): string => {
    const them = n === 1 ? 'it' : 'them';
    return `${STATE[state]}: ${worksCounted(n)}, ${hidden ? `hidden. Press to show ${them}` : `shown. Press to hide ${them}`}`;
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
  if (
    now.kind === 'waits' ||
    now.kind === 'stalled' ||
    now.kind === 'paused' ||
    now.kind === 'onHold' ||
    now.kind === 'outOfScope'
  ) {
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
    ascending: 'Order by state: waiting for the owner, stuck, running, waiting, idle, paused, not started, merged, cancelled',
    descending:
      'Order by state: cancelled, merged, not started, paused, idle, waiting, running, stuck, waiting for the owner',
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
export function stateWords(s: Pick<Summary, 'item' | 'state' | 'now' | 'cells' | 'waits' | 'pausedBy'>, time = Date.now()): string {
  const state = stateOf(s, time);
  const { tone, cell } = state;
  const took = tone === 'calling' ? callsTook(callsWaited(s), time) : null;
  return [stateWord(s, state), took, cell].filter((x) => x !== null && x !== '').join(' · ');
}

/// Of a work of the batch, or of the batch's own work `n`, which says the works it holds.
export function mqWords(mq: NonNullable<Summary['mq']>, n: number): string {
  if (mq.kind === 'queue') return `waits in mq, ${mq.before} before it`;
  const phase = {
    gathering: 'being assembled',
    checking: 'being checked',
    mending: 'being mended',
    reviewing: 'under review',
    landing: 'landing',
    waiting: 'waiting',
  }[mq.phase];
  const works = !mq.works.includes(n) ? mq.works.map((n) => `W${n}`).join(', ') : '';
  return [`in batch ${mq.number}, ${phase}`, works].filter(Boolean).join(' · ');
}

/// What a work does now, in its view's line: its state's words, and why: for what waits on the owner, the engine's
/// reasons, each a sentence; for a fault, a state that cannot be worked out or a stall, what is wrong, a stall as the
/// engine says it; for what waits on another, what it waits for, but the calls of tools, which its state's words say;
/// and for an idle work nothing, as it waits for no one.
export function nowWords(s: Pick<Summary, 'item' | 'state' | 'now' | 'cells' | 'waits' | 'pausedBy'>, time = Date.now()): string {
  const now = s.now;
  const waits = waitsOf(s);
  const asked = waits.map((w) => `${sentence(firstLine(w.why))} ${waitMakersLine(w.architect)}`.trim()).join(' ');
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
              : now.kind === 'onHold' && now.on.length > 0
                ? now.on.filter((w) => !engineToolCall(w)).map(waitedWords).join('; ')
                : null;
  const state = s.state === 'owner' && waits.length > 0
    ? [STATE.waiting, stateOf(s, time).cell].filter(Boolean).join(' · ')
    : stateWords(s, time);
  return [state, why === null ? null : plain(why)].filter((x) => x !== null && x !== '').join(' · ');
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

/// The mark of who wrote a version: the people's sign for any person, the outside's for the outside, none for a cell.
export function writerSign(writer: Writer): 'people' | 'outside' | null {
  if (byAPerson(writer)) return 'people';
  return writer.kind === 'outside' ? 'outside' : null;
}

/// Who wrote a version.
export function writerWords(writer: Writer): string {
  switch (writer.kind) {
    case 'owner':
      return actorSaid('Owner');
    case 'architect':
      return projectArchitect(writer.project);
    case 'session':
      return actorSaid({ Session: writer.name });
    case 'unknown':
      return actorSaid(null);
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

/// The item window's act that cancels the work and its item, asking why (decision the-items-cancel-says-cancel-item).
export const CANCEL_WORK = {
  trigger: 'Cancel item',
  title: 'Cancel the work and its item',
  question: 'Cancel this work?',
  reason: 'Why it is cancelled',
  confirm: 'Cancel the work',
  needReason: 'Write a reason to cancel the work',
  pending: 'Waiting for the engine to cancel the work',
} as const;

/// The reason a cancel was given, as a work's state line and the System view's list of cancels say it: on pointing at
/// it, what it is; and where whoever cancelled gave none, that.
export const CANCELLED_WHY = { title: 'Why its item was cancelled', none: 'no reason given' } as const;

/// What pointing at the reason an item was ended as merged outside the engine says it is, on the item window's line of
/// the reason of its work's state.
export const MERGED_OUTSIDE_WHY = 'Why its item was ended as merged outside the engine';

/// What the item window's line of the reason of a work's state says after the reason: who gave it, after a dash, and,
/// after a comma, when.
export const REASON_WORDS = {
  by: ' — ',
  at: ', ',
} as const;

/// Whether a work has ended: merged, or its item cancelled.
export function hasEnded(summary: Pick<Summary, 'now'>): boolean {
  return summary.now.kind === 'merged' || summary.now.kind === 'completed' || summary.now.kind === 'cancelled';
}


// The System view's words. The view, its parts and the modules that say its figures take every word they show from here.
// A module keeps the choice of which word goes and the figures; a sentence with a value in it is worded here, the value
// given as a plain number or text.

/// The word for no figure: a count, a time or a cost that is nothing.
export const NONE_WORD = 'none';

/// The view's own words: its name, the reads it says it is waiting for, its parts' labels and their common heads.
export const SYSTEM_WORDS = {
  name: 'System',
  spanLabel: 'The span the numbers count over',
  readingSystem: 'Reading the system',
  readingSpan: 'Reading the span',
  partNow: 'Now',
  partProduced: 'Produced',
  partWaited: 'Waited',
  partSpent: 'Spent',
  partGoneWrong: 'Gone wrong',
  partLoad: 'Load',
  weekByWeek: 'Week by week',
} as const;

/// The words two or more parts of the System view share, each worded once: a part that shows one takes it from here.
export const SYSTEM_SHARED_WORDS = {
  longest: 'longest',
  notKept: 'not kept',
  slotsHeld: 'Slots held',
  worksRunning: 'Works running',
  theEarliest: 'the earliest',
} as const;

/// A list's note of how many more it leaves out, and which they are.
export const moreWords = (count: number, which: string): string => `and ${count} more, ${which}`;

/// A list's note of how many more it leaves out, when the rows it leaves are not told apart.
export const andMoreWords = (count: number): string => `and ${count} more`;

/// The words of the Now part.
export const NOW_WORDS = {
  engine: 'Engine',
  notGiven: 'not given',
  slots: 'Slots',
  slotsTitle: "Slots held by the started works of each project, of how many it has: projects.<name>.slots",
  noProjectSlots: 'no project has slots',
  slotsOf: (project: string): string => `Slots of ${project}`,
  slotsOfTitle: (project: string): string =>
    `Slots held by the started works of ${project}, of how many it has: projects.${project}.slots`,
  slotsHeld: (held: number, slots: number, free: number): string => `${held} held of ${slots}, ${free} free`,
  shared: 'The wait every work shares',
  mainOf: (project: string): string => `Main of ${project}`,
  nightlyOf: (workflow: string, project: string): string => `Nightly ${workflow} of ${project}`,
  theRun: 'the run',
  copies: 'Copies of the database',
  reading: 'reading',
  roundsUnder: 'Rounds under way',
  noRoundUnder: 'No round is under way',
  heads: { work: 'Work', item: 'Item', project: 'Project', cell: 'Cell', since: 'Since', toGo: 'To go' },
  listHeads: { work: 'Work', item: 'Item', now: 'Now', last: 'Last' },
  nothingYet: 'nothing yet',
  notKnown: 'not known',
  restTitle:
    'How much longer the round is expected to take: the median of what the rounds of its cell that took longer had left at this point',
  longerThanAny: 'longer than any before',
  aboutWords: (ms: number): string => `about ${duration(ms)}`,
  stopping: (since: number, atOnce: boolean, ends: string): string =>
    atOnce
      ? `Stopping at once since ${clock(since)}`
      : `Stopping since ${clock(since)}. Queued works can still merge. Current rounds${ends}`,
  endsExpected: (ms: number): string => ` expected to finish in about ${duration(ms)}`,
  endsLonger: ' include one that has taken longer than any round of its cell before',
  engineSaid: (scope: RunningScope): string =>
    scope.whole
      ? 'Running: every project is open, and each item not on hold runs as slots come free'
      : scope.open.length > 0
        ? `Running (part): only ${scope.open.map((n) => `#${n}`).join(', ')} and what they depend on are open`
        : 'Stopped: no item is open, and no work begins a round',
  calls: ['Context', 'Cost'],
  contextTitle: "The whole prompt of the round's latest call, in tokens",
  noneYet: 'none yet',
  noneYetTitle: "Told once the round has made a call; an engine's own act makes none",
  says: {
    cost: "What the round's calls cost so far, priced from the calls at their model's prices.",
  },
  noLine: (says: string): string => `${says} No line yet: too few rounds to give one.`,
  lineSaid: (says: string, line: string, which: string, past: boolean): string =>
    `${says} Its line is ${line}, which ${which}; it is ${past ? 'past' : 'within'} it.`,
  ofValue: (value: string): string => ` of ${value}`,
};

const NEVER = 'never';

/// The words of the copies of the database, and of the facts beside them.
export const COPIES_WORDS = {
  localOnly:
    'Copies of the database stay on this machine, on the disk they guard against losing, and so do the commits of works not merged yet: no place off it is set',
  noneTaken: 'No copy of the database has been taken',
  clock: "A copy of the database is dated in the future: the engine's clock is wrong",
  ago: (time: number | null, now: number): string => (time === null ? NEVER : `${duration(now - time)} ago`),
  taken: (ago: string): string => `The newest copy of the database was taken ${ago}`,
  takenAndKept: (ago: string): string => `The newest copy of the database was taken ${ago}, and is kept off this machine`,
  pending: (n: number): string => `${n} ${n === 1 ? 'copy' : 'copies'} of the database not yet kept off this machine`,
  failed: (step: string, why: string): string => `Keeping the database's copies failed at ${step}: ${why}`,
  worksFailed: (why: string): string => `The branches of works could not be pushed to the backup repository: ${why}`,
  at: (time: number | null): string => (time === null ? NEVER : clock(time)),
  factTaken: (time: number | null): string => ` · newest taken ${COPIES_WORDS.at(time)}`,
  factKept: (time: number | null): string => ` · newest kept off this machine ${COPIES_WORDS.at(time)}`,
  factPending: (n: number): string => ` · ${n} not yet kept off it`,
  factLastFailed: (time: number, failures: { step: string; why: string }[]): string =>
    ` · last failed ${clock(time)}, ${failures.map(({ step, why }) => `at ${step}: ${why}`).join('; ')}`,
};

/// The words of the Produced part: its tiles, the cost's notes and the heads of its lists.
export const PRODUCED_WORDS = {
  merged: 'Works merged',
  cancelled: 'Works cancelled',
  added: 'Items added',
  toMerge: 'To merge, on average',
  toMergeTitle: "From a merged work's first round to its merge",
  mergeCost: "A merge's cost, on average",
  mergeCostTitle:
    'What the span spent in all, the rounds that ended in it and the keep-warm pings, for each work merged in it: what the works that did not merge and the rounds sent back or failed cost is in it. Beside it, what the merged works cost themselves on average, from their first round to the merge, some of which may be before the span.',
  notSaid: (n: number): string => `${n} not said`,
  mergedOwn: (usd: string): string => `the merged works' own: ${usd}`,
  mergedHeads: ['Item', 'Work', 'Merged', 'Took', 'Last review to main', 'Under way', 'Cost'],
  cancelledHeads: ['Item', 'Work', 'Cancelled', 'Why'],
  addedHeads: ['Item', 'Work', 'Added'],
  outsideHeads: ['Project', 'Commit', 'Committed', 'Author', 'Subject', 'Pull request'],
  unreachableHeads: ['Project', 'Item', 'Work', 'Recorded', 'How', 'Pull request'],
  notByHeads: ['Project', 'Commit', 'On main', 'Author', 'Committer', 'Subject'],
};

/// The name each cause of a wait has in a tile and as a head of the week table, and what it counts, said on pointing at it.
export const WAIT_WORDS: Record<import('../system/api').WaitReason, { name: string; title: string }> = {
  owner: { name: 'For the owner', title: 'A work stopped for a person to answer, decide or mend a fault' },
  items: { name: 'For items', title: 'A work stopped for the items its item depends on to end' },
  slot: {
    name: 'For a slot',
    title: 'The engine would have begun a round of an agent, and no slot of its project was free',
  },
  turn: {
    name: 'For its turn',
    title: 'A work stopped for the turn of its project to check and merge, which another work of the project held',
  },
  paused: { name: 'Paused', title: 'A pause held the work, by itself or together with others, or a stop of the engine' },
  usageLimit: { name: 'Usage limit', title: 'The account that would run the next round had reached its usage limit' },
  offline: { name: 'Offline', title: 'A network connection failed and held a round or tool call' },
  unavailable: { name: 'Service unavailable', title: 'The model service did not answer the next round' },
  hostLimit: { name: 'GitHub limit', title: 'GitHub limited the requests the engine could make' },
  hostFault: { name: 'GitHub fault', title: 'A fault at GitHub held a round or tool call' },
  noRunner: { name: 'No CI runner', title: 'No runner took the CI run the work asked for' },
};

/// The words the Waited part says besides: its tiles that are not a cause, its table's heads, and what it says where it
/// does not know.
export const WAITED_WORDS = {
  stops: 'stops',
  total: 'in all',
  median: 'median',
  ci: 'For CI',
  ciTitle: "A call or a round of the work waited for a run of the project's CI to end",
  queued: 'Job in the queue',
  queuedTitle: 'How long a job of those runs waited for a runner before it started',
  takingTitle:
    'How many works held a slot, on average over the span and at most at once, of the most slots there were. A work holds its slot from its first round until it ends, or until it is put on hold, closed or waits for an item; before the engine kept the slots works hold, a round of an agent under way held one',
  runningTitle: 'How many works had a round or a tool running, on average over the span and at most at once',
  week: 'Week of',
  keptInPart: 'kept in part',
  notKeptTitle: 'The engine kept the number of slots only from the time it began to',
  unseparated: 'of waiting has an unknown cause in the records.',
  uncounted: 'works are not counted: their flow was not kept.',
  whenWaitsBegin: "A work's time starts at its first release or first round, whichever came first.",
};

/// The words of the Waited part's count of stops, calls and jobs.
export const WAITED_COUNTED: Record<'stop' | 'call' | 'job', string> = { stop: 'stop', call: 'call', job: 'job' };

/// A count of stops, calls or jobs, in the singular for one.
export function waitedCountWords(n: number, kind: 'stop' | 'call' | 'job'): string {
  const word = WAITED_COUNTED[kind];
  return `${n} ${n === 1 ? word : `${word}s`}`;
}

/// The tile's hint of a cause: what it counts, the longest stop that ended where there was one, and how a stop still going
/// on counts.
export function waitTitleWords(title: string, longestMs: number | null): string {
  const longest = longestMs === null ? '' : `The longest stop that ended: ${duration(longestMs)}. `;
  return `${title}. ${longest}Counted where a stop ended; a stop still going on counts its time so far.`;
}

/// The hint of the queue's tile for a span the engine kept it in: the jobs run before it kept it say none.
export const queuedTitleWords = (): string => `${WAITED_WORDS.queuedTitle}. Jobs run before the engine kept it say none.`;

/// The tile's note of the queue: the longest job's wait and how many jobs there were.
export const queuedMoreWords = (longestMs: number, jobs: number): string =>
  `${SYSTEM_SHARED_WORDS.longest} ${duration(longestMs)} · ${waitedCountWords(jobs, 'job')}`;

/// How many slots there were, as the engine kept them over a stretch: said `not kept` where it kept none in it, and `kept
/// in part` beside the number where it kept them only from some time within it, so that the number is not read as the
/// slots of the whole stretch.
export function slotsWords(slots: number | null, recorded: boolean): string {
  if (slots === null) return SYSTEM_SHARED_WORDS.notKept;
  return recorded ? `${slots}` : `${slots} (${WAITED_WORDS.keptInPart})`;
}

/// A count of works at most at once.
export const atMostWords = (peak: number): string => `${peak} at most`;

/// The tile's note of the slots taken: at most at once, of how many there were.
export const takingMoreWords = (peak: number, slots: number | null, recorded: boolean): string =>
  `${atMostWords(peak)}, of ${slotsWords(slots, recorded)}`;

/// A count of works on average, which the engine counts in thousandths, to one place after the point.
export const worksAverage = (thousandths: number): string => (thousandths / 1000).toFixed(1);

/// How many works held a slot, or ran: on average, and at most at once; and, for a slot, of how many there were.
export function crowdWords(average: number, peak: number, slots?: number | null, recorded = true): string {
  const of = slots === undefined ? '' : `, of ${slotsWords(slots, recorded)}`;
  return `${worksAverage(average)} avg, ${peak} at most${of}`;
}

/// What the occupancy of a stretch counts, said on pointing at it, and that the engine kept the slots only from some time
/// where it did not keep them over the whole stretch.
export function takingTitleWords(recorded: boolean): string {
  return `${WAITED_WORDS.takingTitle}${recorded ? '' : `. ${WAITED_WORDS.notKeptTitle}`}`;
}

/// A tile's more of the stops that ended: their median and their longest.
export const endedStopsWords = (medianMs: number, longestMs: number): string =>
  `${WAITED_WORDS.median} ${duration(medianMs)}, ${SYSTEM_SHARED_WORDS.longest} ${duration(longestMs)}`;

/// The words of the Spent part: its tiles, the week and the lists by project, cell, model and work.
export const SPENT_WORDS = {
  cost: 'Cost',
  rounds: 'Rounds',
  underWay: 'Under way',
  underWayTitle: 'How long the rounds were under way',
  tokens: 'Tokens',
  cache: 'Read from the cache',
  cacheTitle: 'The share of the tokens sent that the prompt cache gave',
  keepWarm: 'Keep-warm pings',
  pingsTitle: (n: number): string => `${n} pings, which keep the sessions of lines that wait in the prompt cache`,
  keepWarmTitle: (n: number): string => `${n} keep-warm pings`,
  weekHeads: ['Week of', 'Cost', 'Rounds', 'Pings', 'Merged', 'Cancelled', 'Added', 'Sent back', 'Failed', 'Outside flow', 'Not on main'],
  byProject: 'By project',
  projectHeads: ['Project', 'Rounds', 'Under way', 'Cost', 'Share'],
  byCell: 'By cell',
  noRoundEnded: 'No round ended in the span',
  cellHeads: ['Cell', 'Flow', 'Rounds', 'Under way', 'Cost', 'Share'],
  byModel: 'By model',
  modelHeads: ['Model', 'Rounds', 'Tokens', 'Cost', 'Share'],
  costliest: 'The costliest works',
  costliestHeads: ['Work', 'Item', 'Rounds', 'Under way', 'Cost', 'Share'],
};

/// The words a round's model is shown as, where the engine kept no model of it or it was an engine's own act.
export const RAN_ON_WORDS = {
  act: "none: the engine's own acts",
  notRecorded: "not recorded: agents' rounds kept before their tries were",
};

/// The words of the Gone wrong part: its tiles, the rounds sent back by item, and the rounds that failed.
export const GONE_WRONG_WORDS = {
  sentBack: 'Rounds sent back',
  sentBackTitle:
    'Rounds given back what the round before handed in, which did not meet what the flow requires; pressed, they are listed by item',
  failed: 'Rounds failed',
  sentBackByItem: 'Rounds sent back, by item',
  leastSentBack: 'the items sent back least',
  sentBackHeads: ['Item', 'Work', 'Sent back', 'Reasons', 'Cells', 'Cost', 'Latest'],
  countTitle: "How many of the item's rounds were given back what the round before handed in",
  reasonsTitle: (counted: string): string =>
    `${counted}: each reason by its key in [faults] of agents/return/sent_back.toml and the block or name it is about, with how many of these rounds were told it; the work's Step gives what was recorded of each`,
  cellsTitle: (counted: string): string => `${counted}: each cell with how many of these rounds ran it`,
  tookTitle: (underWay: number): string =>
    underWay === 0 ? 'What these rounds took' : `What these rounds took, but ${underWay} still under way, counted once it ends`,
  latestFailed: 'The latest rounds that failed',
  noRoundFailed: 'No round failed in the span',
  failedHeads: ['Ended', 'Work', 'Item', 'Cell', 'Cause', 'Why'],
};

/// Some of the things red on main of a project, as its words name them: the first few by name, how many more there are,
/// how many in all, and the heads of main they were red on.
export interface RedNamed {
  named: string[];
  more: number;
  count: number;
  heads: string[];
}

/// The words of the red main of a project: the tests, checks and workflows that fail on its head; the tests that passed
/// there and took longer than the project's limit for one test (`limitMs`, absent where the engine read none), each named
/// with what it took; and the works that wait for it.
export function redMainSaidWords(said: {
  failed: RedNamed;
  slow: RedNamed;
  limitMs?: number;
  since: number;
  waiting: number;
}): string {
  const named = (part: RedNamed): string => `${part.named.join(', ')}${part.more > 0 ? ` and ${part.more} more` : ''}`;
  const parts: string[] = [];
  if (said.failed.count > 0 || said.slow.count === 0) {
    parts.push(`${named(said.failed)} ${said.failed.count === 1 ? 'fails' : 'fail'} on its head ${said.failed.heads.join(', ')}`);
  }
  if (said.slow.count > 0) {
    const limit = said.limitMs === undefined ? "the project's limit" : `the limit of ${said.limitMs} ms`;
    parts.push(`${named(said.slow)} took longer than ${limit} for one test on its head ${said.slow.heads.join(', ')}`);
  }
  const waiting =
    said.waiting === 0 ? 'no work waits for it' : `${said.waiting} ${said.waiting === 1 ? 'work waits' : 'works wait'} for it to pass`;
  return `${parts.join(', and ')}, since ${clock(said.since)}; ${waiting}`;
}

/// How a test red on main only for its time is named: with what it took on the head.
export const redSlowTestWords = (name: string, millis: number): string => `${name} (${millis} ms)`;

/// The words of a nightly workflow that failed on main, and of what could not be read of it.
export const NIGHTLY_WORDS = {
  failedOn: (commit: string, ended: number): string => `failed on commit ${commit}, in the run that ended ${clock(ended)}`,
  jobsUnreadable: (why: string): string => `its jobs could not be read: ${why}`,
  failedJobs: (said: string): string => `failed jobs: ${said}`,
  testsUnreadable: (why: string): string => `the results of its tests could not be read: ${why}`,
  failedTests: (said: string): string => `failed tests: ${said}`,
  unbuilt: (said: string): string => `units not built: ${said}`,
  redSince: (since: number): string => `red since ${clock(since)}`,
  counted: (shown: string, more: number): string => (more > 0 ? `${shown} and ${more} more` : shown),
  notRun: (since: number, why: string, last: number | undefined): string =>
    `has not run on main as it usually does, since ${clock(since)}: ${why}${last === undefined ? '' : `; its latest run began ${clock(last)}`}`,
  cadenceUnknown: (since: number): string => `has run once, so how often it runs is not known, since ${clock(since)}`,
  held: (since: number, why: string): string => `could not be read, since ${clock(since)}; the engine reads it again: ${why}`,
  refused: (since: number, why: string): string =>
    `was refused by GitHub, since ${clock(since)}, which waiting does not mend: ${why}`,
};

/// The words of a project's main whose head could not be read, since when and why.
export const headUnreadableWords = (since: number, why: string): string =>
  `the head has not been read since ${clock(since)}: ${why}`;

/// The words of the Load part: its tiles, its tables and what it says where it does not know.
export const LOAD_WORDS = {
  requests: 'Requests',
  requestsTitle:
    "The requests the pages made of the engine in the sampled minutes, answered, failed (answered with a fault of the engine's) and given up before any answer",
  failed: 'failed',
  failedHead: 'Failed',
  longestHead: 'Longest',
  longestTitle:
    'How long the slowest answered request of the route took, from the engine taking it to giving the answer',
  givenUp: 'given up',
  answer: 'Answer',
  answerTitle:
    "How long an answered request took on average, from the engine taking it to giving the answer, which includes what it waited for in the engine's loop; a page that reads and draws it takes longer",
  processor: 'Processor',
  processorTitle:
    "The processor the engine's own process used, as a share of one core, on average over the sampled minutes; the programs it runs are not counted",
  busiest: 'in the busiest minute',
  loop: 'Loop busy',
  loopTitle:
    "How much of the sampled time the engine's loop was busy taking what came to it, and the longest it took one thing in a minute: the pages' reads wait in its one queue",
  longestThing: 'longest thing',
  routes: 'Routes',
  routesTitle: 'The routes the pages asked of the engine in the span; press the tile to list them with how each went',
  routesLabel: 'Routes asked of',
  daysHead: 'Day by day',
  none: 'none',
  avg: 'avg',
  busy: 'busy',
  atMost: 'at most',
  plus: '+',
  day: 'Day',
  runningTitle: 'How many works had a round or a tool running on the day, on average and at most at once',
  failedTitle:
    "How many requests were answered with a fault of the engine's, and how many were given up before any answer was given",
  noRoutes: 'No route was asked of in the sampled minutes.',
  unreadable: "The samples of the engine's load could not be read",
  route: 'Route',
  method: 'Method',
  partial:
    'Minutes with no sample, where the engine did not run, are in none of these figures; a day says how many it was sampled for.',
  minutes: 'Sampled',
  minutesTitle: 'How many minutes of the day the engine sampled itself: it keeps no sample of a minute it did not run',
};

/// The words of a load cell's failures: how many were answered with a fault, and how many were given up.
export const loadFailuresWords = (failures: number, aborted: number): string =>
  `${failures} ${LOAD_WORDS.failed}${aborted === 0 ? '' : ` · ${aborted} ${LOAD_WORDS.givenUp}`}`;

/// The words of a load cell's failures, with the plus sign between the two.
export const failedCellWords = (failures: number, aborted: number): string =>
  aborted === 0 ? `${failures}` : `${failures} ${LOAD_WORDS.plus} ${aborted} ${LOAD_WORDS.givenUp}`;

/// The processor in a load cell: the share of one core on average, and in the busiest minute.
export const processorCellWords = (average: string, busiest: string): string =>
  `${average} ${LOAD_WORDS.avg}, ${busiest} ${LOAD_WORDS.atMost}`;

/// The processor of the busiest minute, in words.
export const busiestWords = (percent: string): string => `${percent} ${LOAD_WORDS.busiest}`;

/// The loop in a load cell: the share of the sampled time it was busy, and the longest it took one thing in a minute.
export const loopCellWords = (average: string, longest: string): string =>
  `${average} ${LOAD_WORDS.busy}, ${longest} ${LOAD_WORDS.atMost}`;

/// The longest answer of a route, and of the loop's longest thing, in words.
export const longestMillisWords = (longest: string): string => `${SYSTEM_SHARED_WORDS.longest} ${longest}`;
export const longestThingWords = (longest: string): string => `${LOAD_WORDS.longestThing} ${longest}`;

/// The note under the day table of the days it leaves out: how many, and that they are the earliest.
export const moreDaysWords = (count: number): string => `and ${count} more days, ${SYSTEM_SHARED_WORDS.theEarliest}`;

/// The words of the outside-flow tables: the commits, merges and projects that cannot be said of, in words.
export const OUTSIDE_WORDS = {
  commits: 'Commits outside the flow',
  merges: 'Merges not on main',
  commitsTitle:
    "The commits of main in the span that came in by no pull request of a work the engine merged: merged by hand, pushed to main, or the pull request of a work whose item was ended as merged outside the engine. Counted from the project's first work, or from the latest merge of a work the engine kept no pull request for.",
  mergesTitle:
    'The works recorded as merged in the span, by the engine or by their item being ended as merged outside it, whose pull request is the pull request of no commit of main.',
  notBy: 'Commits not by the identity',
  notByTitle:
    "The commits of main in the span, brought in by any parent, whose author or committer is not the installation's identity, which every commit of the works is by: made by GitHub's own merge, on GitHub's site, or by a push from elsewhere. Each is timed by when it came into main, however long before it was made, and counted from the same time as the commits outside the flow.",
  cannotTitle: 'The projects the engine cannot say it of are named below.',
  cannotWithout:
    'its host has no pull requests, so the engine cannot say which commits of its main came in through the flow',
  cannotUnreadable: (since: number, why: string): string =>
    `the commits of its main have not been read since ${clock(since)}: ${why}`,
  engineMerged: 'the engine merged it',
  endedOutside: 'its item was ended as merged outside the engine',
  untold: (count: number, since: number | undefined): string =>
    `${count} ${count === 1 ? 'work' : 'works'} the engine merged ${count === 1 ? 'has' : 'have'} no pull request kept, so commits are counted from ${since === undefined ? 'no time' : clock(since)}`,
  pulls: (pulls: number[]): string => (pulls.length === 0 ? 'none' : pulls.map((pull) => `pull request ${pull}`).join(', ')),
};

/// The words of a standing: the tile's name and what it counts, for each standing the view draws a tile of. The running
/// standing has none: the view draws no tile for the rounds under way, which are in their own list.
export const STANDING_WORDS: Record<
  'stuck' | 'broken' | 'owner' | 'due' | 'others' | 'idle' | 'paused' | 'onHold' | 'outOfScope' | 'notStarted',
  { name: string; title: string }
> = {
  stuck: { name: STATE.stuck, title: 'At a fault, or stalled: no cell can move it on' },
  broken: { name: STATE.broken, title: 'Its state cannot be worked out; the card on its item says why' },
  owner: { name: STATE.owner, title: 'Each has a card on its item in the console, where you act on it' },
  due: {
    name: 'Due',
    title: 'Its next round begins once a slot is free',
  },
  others: { name: waitingFor('others'), title: 'Waits for what another gives: a tool, a source outside the work, or the engine' },
  idle: { name: STATE.idle, title: 'Nothing new to do: the work stands at its last cell until something new comes' },
  paused: {
    name: STATE.paused,
    title: 'Paused by the engine, as after a fault: only a note to a cell is answered until it is let on',
  },
  onHold: {
    name: STATE.onHold,
    title:
      'Its item is on hold, or every item of its project that depends on it is: it begins no round until the hold is lifted',
  },
  outOfScope: {
    name: STATE.outOfScope,
    title:
      'Its item is not open, and no running item of its project depends on it: it begins no round until it is in the running scope',
  },
  notStarted: {
    name: STATE.notStarted,
    title: 'Paused by the engine before any round of it began: it begins once you let it on',
  },
};

/// The words of the parts the System view and the settings view share: a tile's hint for the list it counts, and the
/// project of an item added before items had projects.
export const SHARED_PARTS_WORDS = {
  foldList: 'Fold the list away',
  showList: 'Show the list it counts',
  noProject: 'none',
  noProjectTitle: 'Items added before items had projects belong to none',
};

/// The words of the Settings view's boxes for the table of each agents' program.
export const SETTINGS_PROGRAM_WORDS = {
  /// What a box of the context at which a session is compacted says of what its program takes, on pointing at it.
  contextRange: (program: string, least: number, most: number): string =>
    `${program} settings accept ${least} to ${most} tokens.`,
};

/// What a project added on the page and not named yet is called.
const UNNAMED_PROJECT = 'new project';

/// What one work spent, as the sentence of the spending says it, which is read beside a budget of some hundreds of dollars:
/// whole dollars from ten up, else dollars and cents.
const workSpent = (usdMicros: number): string => spentDollars(usdMicros, 10_000_000);

/// How many days back, as a sentence says it: the last day, or the last so many days.
const lastDays = (days: number): string => (days === 1 ? 'the last day' : `the last ${days} days`);

/// The words of the Settings view's Running section.
export const SETTINGS_RUNNING_WORDS = {
  slots: 'Slots',
  spending: 'Spending',
  budget: 'Each work may spend',
  letOn: 'Each let-on adds',
  letOnNote: 'A work stopped at its budget may spend this much more each time the owner lets it on.',
  allProjects: 'All projects',
  /// What a project added on the page and not named yet is called in the table.
  unnamed: UNNAMED_PROJECT,
  /// What the sum of the slots of the projects says on pointing at it.
  allTitle: 'The slots of every project together: the rounds that may go on at once',
  /// What stands in the cell of a project while the engine's state is not read yet.
  reading: 'Reading',
  /// What stands there where the engine's state could not be read, and what it says on pointing.
  notRead: 'Not read',
  notReadTitle: (why: string): string => `The engine's state could not be read: ${why}`,
  /// What stands there for a project the engine does not run, and what it says on pointing.
  notRun: '—',
  notRunTitle: 'The engine does not run it yet: it runs once saved and the engine has started again',
  /// What the stepper of a project whose table the file lacks says on pointing, which is why it cannot be used.
  noTable: (project: string): string =>
    `The file has no table for ${project}: write it there first, then its slots can be changed here`,
  /// What a project's cell says of its slots in use.
  usedOf: (taken: number, slots: number): string => `${taken} of ${slots}`,
  usedTitle: 'Rounds of the project under way, of the slots the engine holds now',
  /// What the total says of the slots in use.
  inUse: (taken: number): string => `${taken} in use`,
  /// What the sentence of what works spent stands as while it is read, and where it could not be, and where none spent.
  spentReading: 'Reading',
  spentNotRead: (why: string): string => `Could not read: ${why}`,
  noWork: (days: number): string => `No work spent anything in ${lastDays(days)}.`,
  /// What the works that ended a round in the last days spent in all their lives, as the budget counts it.
  spentSentence: (
    spent: {
      works: number;
      medianUsdMicros: number;
      ninthDecileUsdMicros: number;
      mostUsdMicros: number;
    },
    days: number,
  ): string =>
    spent.works === 1
      ? `In ${lastDays(days)}, one work spent ${workSpent(spent.mostUsdMicros)}.`
      : `In ${lastDays(days)}, half the works spent under ${workSpent(spent.medianUsdMicros)}, nine in ten under ${workSpent(spent.ninthDecileUsdMicros)}, and the most ${workSpent(spent.mostUsdMicros)}.`,
  /// The head of the table's first column, the head of its last, and the name the table is read by.
  project: 'Project',
  inUseNow: 'In use now',
  tableLabel: 'The slots of each project',
  /// Said after it where some of the works have calls whose price is not known.
  unpricedNote: (unpriced: number): string =>
    `${unpriced} of them had calls with no known price, so the figures are at least these.`,
};

/// The words of the Settings view's Projects section.
export const SETTINGS_PROJECT_WORDS = {
  addProject: 'Add project',
  /// What the name opens, on pointing at it.
  declarationTitle: 'Open its declaration, wf-agents.toml on its main branch, on GitHub',
  /// What the mark of a project the engine holds says on pointing at it.
  held: (why: string): string => `The engine holds this project, and its works pause: ${why}`,
  /// What the check after a checkout says where git finds it a checkout with its main branch.
  found: 'A git checkout, its main branch found',
  /// What the mark after a checkout says where git does not, with git's words.
  notFound: (why: string | undefined): string =>
    `Not a git checkout with its main branch found${why === undefined ? '' : `: ${why}`}`,
  machineTitle: (machine: string): string => `Its checks may run on ${machine}`,
  takeOut: 'Take this new project out',
  /// What the label of a new project in the list of what is not saved says.
  newProject: (name: string): string => `New project · ${name === '' ? UNNAMED_PROJECT : name}`,
  /// What is still to be given of a new project, said after its label.
  needs: (what: string[]): string =>
    `needs ${what.length > 1 ? `${what.slice(0, -1).join(', ')} and ${what[what.length - 1]}` : what[0]}`,
  needName: 'a name',
  needCheckout: 'a checkout',
  needRepository: 'a GitHub repository',
  /// What is wrong with what was typed of a new project.
  problemName: (name: string): string => `${name} is already a project`,
  problemLine: (field: string): string => `The ${field} of a new project is one line`,
  problemRepository: (text: string): string => `${text} is no GitHub repository: it is owner/name`,
  problemMain: 'The main branch of a new project is a name',
  problemSlots: (text: string, least: number | undefined): string =>
    `The slots of a new project are a whole number${least === undefined ? '' : `, ${least} at least`}: ${text}`,
  /// What the list of what is not saved names a key of a project by, by the end of its key.
  keyNames: {
    repo: 'checkout',
    main: 'main branch',
    'github.repository': 'GitHub repository',
    'github.runners': 'checks run on',
  },
  /// The heads of the table's columns before the machines', and the name the table is read by.
  heads: ['Project', 'Checkout on this machine', 'Main branch', 'GitHub repository'],
  tableLabel: 'The projects',
  /// What the box of a machine in the row of a project is named by.
  checksRunOn: (project: string, machine: string): string => `${project} checks run on ${machine}`,
  /// What the boxes of a new project are named by: its place among the new ones and what the box holds.
  newBox: (at: number, field: string): string => `New project ${at} ${field}`,
  newChecksRunOn: (at: number, machine: string): string => `New project ${at} checks run on ${machine}`,
  /// What each box of a new project holds.
  fieldNames: { name: 'name', repo: 'checkout', main: 'main branch', repository: 'GitHub repository' },
  placeholders: { name: 'name', repo: 'its checkout on this machine', main: 'main', repository: 'owner/repository' },
};

/// The words of the Settings view's Levels section: the heads of its tables, what its boxes say on pointing at them, and
/// the tags beside them.
export const SETTINGS_LEVEL_WORDS = {
  level: 'Level',
  itemsUpTo: 'Items up to',
  roundsUpTo: 'Rounds up to',
  runAt: 'run at',
  lastWeek: 'Last 7 days',
  whatFor: 'What it is for',
  model: 'Model',
  prices: 'Price in · cached · out ($ a million tokens)',
  compactsAt: 'Compact at',
  newSessionAt: 'New session',
  newSessionLabel: (level: string): string => `Level ${level} new session at`,
  modelDefault: 'Model default',
  keepSession: 'Continue',
  sessionLimits: 'New session applies to all programs. Leave it blank to keep the architect’s session after compaction. Compact at overrides each model’s default. Both use tokens.',
  compactTip: 'Ordinary sessions keep going after compaction. The model may compact earlier.',
  newSessionTip: 'All programs share this token limit. The architect starts fresh between runs after pending replies. Leave blank to continue.',
  /// What the head of the column of items' highest level says on pointing at it.
  itemsHead: 'items.highest_level: the highest level an item may be put at',
  /// What the head of the column of rounds' highest level says on pointing at it.
  roundsHead: 'agents.highest_level: the highest level one round may run at',
  /// What the head of the column of the lines that run above their item says on pointing at it.
  runAtHead: "These lines of an item's work run above the item's level, as far as rounds may go",
  /// The tag that says the file leaves a highest level out and the engine takes the top level.
  fileLeavesOut: 'default',
  fileLeavesOutTitle: 'The file leaves this out: the engine runs with this value',
  /// What a radio of the items' column says on pointing at it.
  itemsAt: (from: string, to: string): string => `Items may be put at levels ${from} to ${to}`,
  /// What a radio of the rounds' column says on pointing at it.
  roundsAt: (from: string, to: string): string => `Rounds run at levels ${from} to ${to}`,
  /// Why an items' radio above the highest level of rounds cannot be taken.
  noItemAbove: (rounds: string, level: string): string => `Rounds go up to ${rounds}, so no item can be put at ${level}`,
  /// Why an items' radio below the level a new item starts at cannot be taken.
  noItemBelowDefault: (start: string): string => `A new item starts at ${start}, so items must go up to at least ${start}`,
  /// Why a rounds' radio below the highest level of items cannot be taken.
  noRoundsBelow: (items: string): string => `Items go up to ${items}, so rounds must reach ${items}`,
  /// What stands in the column of the lines above the item at a level no item is put at.
  noItemHere: 'No item is put at this level',
  /// What stands in it at the top level, which has none above.
  noLevelAbove: (level: string): string => `No level is above ${level}`,
  /// What the tag of a line held down says: the level it was to run at.
  heldDown: (want: string): string => `held down from ${want}`,
  /// What it says on pointing at the tag.
  heldDownTitle: (rounds: string): string => `Rounds go no higher than ${rounds}`,
  /// What the old value, struck out, says on pointing at it, where a change not saved moves it.
  before: 'Before this change',
  /// What the number of a level no round runs at says on pointing at it.
  noRoundHere: (level: string, rounds: string): string =>
    `No round runs at ${level} while rounds go no higher than ${rounds}`,
  /// What stands where the last week's spend is being read.
  reading: 'Reading the last 7 days',
  /// What stands beside the head of the column where it could not be read.
  notRead: (why: string): string => `The last 7 days could not be read: ${why}`,
  /// A level's spend in the last 7 days.
  spent: (usdMicros: number, rounds: number): string =>
    `${spentDollars(usdMicros)} · ${count(rounds)} ${rounds === 1 ? 'round' : 'rounds'}`,
  /// What the line of a program's table says of whether the program reports its rounds' cost.
  reportsCost: 'reports what each round costs, so no prices are set',
  reportsNoCost: 'reports no cost, so the engine works it out from these prices',
  inUse: 'in use',
  noAccount: 'no account yet',
  /// What the price cell of a program that reports cost says on pointing at it.
  priceReported: (program: string): string => `${program} reports what each round costs, so no prices are set`,
  /// What the price cell of a level says where the level's model is one an earlier level has: the prices are the model's, and are
  /// set in the row of the first level that has it.
  pricesAsLevel: (level: string): string => `as level ${level}`,
  pricesAbove: (level: string): string => `The prices are the model's: they are set in the row of level ${level}, which has it first`,
  /// The tag of a program the file has no table of, which the engine's binary registers, and what it says on pointing: the
  /// owner gives the table here and in the box of its command, and saves them together.
  noTable: 'no table in the file',
  noTableTitle: (program: string): string =>
    `The file has no table of ${program}: give its command (in Others), the model and effort of each level, and the prices of each model, and save them together`,
  /// What stands in a box of a table the file leaves out until the owner gives its value.
  toGive: 'to give',
  /// The button that asks a program again which models it runs, and what it says on pointing at it.
  refreshModels: 'Refresh models',
  refreshTitle: (program: string): string => `Ask ${program} which models it runs, to pick a level's model from`,
  refreshedTitle: (program: string, at: string): string => `Ask ${program} again which models it runs: it last said so at ${at}`,
  askingModels: (program: string): string => `${program} is being asked which models it runs`,
  /// What stands beside the button where the program gave no list.
  modelsNotSaid: (why: string): string => `The models were not refreshed: ${why}`,
  /// What an effort's pick says on pointing at it where the level's model does not run at the effort.
  notAtEffort: (model: string, effort: string): string => `${model} does not run at the effort ${effort}: pick another`,
  /// What the list of what is not saved names the keys of the levels by.
  itemsLabel: 'Items go up to level',
  roundsLabel: 'Rounds go up to level',
  levelLabel: (level: string): string => `Level ${level} is for`,
  priceLabel: (model: string, price: string): string => `${model} price, ${price}`,
  modelWhat: 'model',
  effort: 'Effort',
  effortWhat: 'effort',
  compactsWhat: 'compacts at',
  programLevelLabel: (program: string, level: string, what: string): string => `${program}, level ${level} ${what}`,
  /// What a program's table is named by, and the table of the levels.
  programLevels: (program: string): string => `${program} levels`,
  tableLabel: 'The levels',
  /// What stands beside the head of the week's column where it could not be read.
  notReadTag: 'not read',
};

/// The words of the accounts on the Settings view that say which agents' program an account is for.
export const SETTINGS_ACCOUNT_WORDS = {
  /// The label of the choice of the program an account is added for.
  programLabel: 'Program',
  /// What the choice says on pointing at it.
  programTitle: "The agents' program the account is added for: its calls run with that program",
  /// What a row says on pointing at the program it names.
  rowProgram: (program: string): string => `Added for ${program}.`,
  /// What the program mark of an account says on pointing at it where the settings give its program no table: the
  /// engine cannot run the account until they do.
  noTable: (program: string): string =>
    `Added for ${program}, which the settings give no table of: the engine runs no round under it until they do`,
  /// What stands where the settings give no program a table, so that no account can be added.
  noProgram: "The settings give no agents' program a table, so no account can be added.",
  /// Why a button of an account is off while an act on an account is on its way.
  busy: 'An act on an account is on its way',
  /// Why Add is off until the token is pasted.
  pasteToken: "Paste the account's token",
  /// What the box of the token or key to add holds before it is typed in.
  tokenPlaceholder: 'token or API key',
  /// What Add account says on pointing, and why it is off while the form it opens is open.
  addTitle: 'Add an account: its name, the program it is for and its token',
  formOpen: 'The form to add an account is open below the table',
  /// What the fold of the accounts taken says on pointing at it, and its words with how many there are.
  movesTitle: 'Every account taken in the last 7 days, by the owner or by the engine at a usage limit',
  moves: (n: number): string => `Moves in the last 7 days (${n})`,
  /// What the choices of moving on at a usage limit say on pointing.
  movingOn:
    'When the account in use is at its usage limit, the engine checks the other accounts that are open to moves, takes the ' +
    'one whose usage resets first of those that are well, and the agents go on under it, spending its usage and writing each ' +
    'session to its cache.',
  movingOff: 'The agents wait for the limit to reset, unless you take another account.',
  /// What the head of the column of the mark that says whether the engine may take an account at a usage limit says on
  /// pointing at it.
  openTitle: 'Whether the engine may take the account when the account in use is at its usage limit',
  /// What the choices of that mark say on pointing, for the account named.
  open: (name: string): string => `The engine may take ${name} at a usage limit`,
  closed: (name: string): string =>
    `The engine takes ${name} at no usage limit; you may still take it, and items pinned to it still run under it`,
  /// What the mark says besides, on pointing, while the engine is not to move at all.
  openIdle: 'The engine moves to no account while Move on at the limit is Off, so this takes effect once it is On.',
  /// What the fold says where no account was taken in the span.
  noMoves: 'No account was taken in the last 7 days.',
  /// Why an account was taken, where the owner took it.
  byHand: 'by hand',
  /// What the button of an account at its usage limit says on pointing, with when the limit ends where that was said.
  limitedUntil: (until: string | null): string => (until === null ? 'At its limit' : `At its limit until ${until}`),
  /// What the row of an account of a login says of what it costs and how it stays signed in, on pointing.
  loginWords:
    "A login: the program keeps its own sign-in, which it renews itself. What its calls cost is counted at API prices, as for a token, not at what the subscription takes.",
  /// What a window the service lets calls through in with a warning means, which its look says.
  warnedWindow:
    'In the look of a warning: a window the service lets the account\'s calls through in only with a warning. It is no limit yet.',
  /// What the used cell says where the service named the week and no share of it.
  usedNotSaid: 'share not said',
  /// What the form and the lines under the table say.
  loginSaying: (command: string): string =>
    `To add an account signed in as you sign in to the program, run \`${command}\` in a terminal, sign in there, then add it by the same name.`,
  noneInUse: "No account is in use, and no agent's round runs until one is.",
  signInAgain: (name: string): string => `Sign ${name} in again:`,
  /// Why the usage of an account whose row says it was not seen is not known, in a line under the table: the reading of
  /// it names no week, the latest look under it heard nothing of its usage, or no look under it has ended since the
  /// engine started and no call under it has said its usage.
  weekNotNamed: (name: string, at: string): string =>
    `The week of ${name} is not known: the reading at ${at} names no weekly window.`,
  lookHeardNothing: (name: string, at: string): string =>
    `The usage of ${name} is not known: the look under it at ${at} heard nothing of it.`,
  nothingSinceStart: (name: string): string =>
    `The usage of ${name} is not known: no look under it has ended since the engine started, and no call under it has said it.`,
  lookRefused: (why: string): string => `The usage was not looked at: ${why}`,
  closedWhy: (why: string): string => `No account can be added or taken, and no agent runs: ${why}`,
  checkingToken: 'Checking the token: this may take up to two minutes.',
  checkingLogin: 'Checking the login: this may take up to two minutes.',
  unread: (why: string): string => `The accounts could not be read: ${why}`,
  reading: 'Reading the accounts',
  /// What a time until a limit resets, and a time it reset, are said as.
  resetsIn: (left: string, at: string): string => `resets in ${left} (${at})`,
  resetAt: (at: string): string => `reset ${at}`,
  /// What an act on an account says it came to.
  refused: (why: string): string => `Refused: ${why}`,
  added: (name: string): string => `Added ${name}.`,
  whichResets: (when: string): string => `, which ${when}`,
  addedAtLimit: (name: string, what: 'token' | 'login', resets: string): string =>
    `Added ${name}: its ${what} is at its usage limit${resets}.`,
  movesOnSaid: 'The engine moves to another account at a usage limit.',
  movesOffSaid: 'The engine no longer moves to another account at a usage limit.',
  takenSaid: (name: string): string => `The agents run under ${name}.`,
  openSaid: (name: string): string => `The engine may take ${name} at a usage limit.`,
  closedSaid: (name: string): string => `The engine takes ${name} at no usage limit.`,
  removed: (name: string): string => `Removed ${name}.`,
  removedButLeft: (name: string, login: boolean, notLetGo: string): string =>
    `Removed ${name}, but ${login ? 'its sign-in is still in its login directory' : 'a token is still in the keychain'}, ` +
    `and is let go of again at the next removal and as the engine starts: ${notLetGo}`,
  /// Why a name cannot be taken.
  nameRule: 'A name is small letters, digits and dashes, beginning with a letter or a digit',
  nameTaken: (name: string): string => `An account named ${name} is added already`,
  /// The heads of the table of the accounts, its name, and the heads and name of the table of the moves.
  accountHead: 'Account',
  usedHead: 'Used this week',
  resetsHead: 'Resets',
  openHead: 'Open to moves',
  tableLabel: 'The accounts',
  moveHeads: ['At', 'From → to', 'Why'],
  movesTableLabel: 'The accounts taken in the last 7 days',
  noAccount: 'no account',
  leftAtLimit: (from: string, usableAgain: string | null): string =>
    `${from} at its limit${usableAgain === null ? '' : `, usable again ${usableAgain}`}`,
  leftAtCeiling: (from: string, window: string, percent: string, until: string | null): string =>
    `${from} reached its ${percent}% ${usageWindowName(window)} ceiling${until === null ? '' : `, held until ${until}`}`,
  /// The form's boxes and buttons.
  nameLabel: 'Name',
  namePlaceholder: 'name',
  tokenLabel: 'Token',
  add: 'Add',
  cancel: 'Cancel',
  addAccount: 'Add account',
  addLogin: 'Add login',
  checkToken: (name: string): string => `Check the token and keep it for ${name}`,
  checkLogin: (name: string): string => `Check the login signed in under ${name} and add it`,
  /// The switch of moving on at a limit, and the names of the choices of a switch.
  moveOn: 'Move on at the limit',
  on: 'On',
  off: 'Off',
  /// The row of an account.
  use: 'Use',
  inUse: 'In use',
  runsUnder: (name: string): string => `The agents run under ${name}`,
  /// The turning arrow after the name of the account in use, as it is read aloud, and what it says on pointing.
  check: (name: string): string => `Check ${name}`,
  checkTitle: (name: string): string =>
    `Check ${name} now with a short request: if it can run, waiting rounds start; if it is still at a limit, they wait for its reset; a usage ceiling still holds`,
  checkSaid: (name: string): string => `Checking ${name} now: waiting rounds start if it can run.`,
  takeTitle: (name: string): string =>
    `Run the agents under ${name} from now on: each line's next round writes its session to ${name}'s cache`,
  addedOn: (time: string): string => `Added ${time}.`,
  addedLasts: (time: string, until: string): string => `Added ${time}; its token lasts until ${until}.`,
  loginTag: ' · login',
  tokenEnds: (left: string): string => ` · its token ends in ${left}`,
  tokenEnded: ' · its token ended',
  openLabel: (name: string): string => `${name} open to moves`,
  removeAsk: 'Remove?',
  remove: 'Remove',
  removeTitle: (name: string): string => `Remove ${name}`,
  removeLoginTitle: (name: string): string =>
    `Remove ${name} and delete its login directory, which keeps the sign-in; its sessions stay`,
  removeTokenTitle: (name: string): string => `Remove ${name} and delete its token from the keychain`,
  /// What the Use of an account at its usage limit says on pointing: the limit, and what taking it does.
  takeAtLimit: (limit: string): string => `${limit}. Take it to check now whether it runs again`,
  /// An account's usage ceiling of a window: the head of its column, its box, what the box says on pointing and where
  /// it is no percent, and what stands in it where no ceiling is set, which the list of what is not saved says too.
  ceilingHead: 'Ceiling',
  ceilingName: (account: string, window: string): string => `${account} ${usageWindowName(window)} ceiling`,
  ceilingLabel: (account: string, window: string): string => `${account} ${usageWindowName(window)} ceiling in percent`,
  ceilingTitle: (account: string, window: string): string =>
    `${account} ${usageWindowName(window)} ceiling in percent: from this share of the window used, the engine ` +
    `starts no new round under ${account}. Empty for none; saved with the page.`,
  ceilingRange: 'Enter a percentage from 0 to 100',
  noCeiling: 'none',
  /// What is wrong with a ceiling typed, said under the table and holding the save back.
  ceilingWrong: (account: string, window: string): string =>
    `${account} ${usageWindowName(window)} ceiling is a percentage from 0 to 100`,
  /// What a save says of a ceiling the engine took, and of one it refused, in the engine's words.
  ceilingSet: (account: string, window: string, percent: number): string =>
    `Set ${account}'s ${usageWindowName(window)} ceiling to ${percent}%.`,
  ceilingCleared: (account: string, window: string): string =>
    `Cleared ${account}'s ${usageWindowName(window)} ceiling.`,
  ceilingRefused: (account: string, window: string, why: string): string =>
    `${account} ${usageWindowName(window)} ceiling: ${why}`,
  /// The cells of what is used and when it resets.
  lookFailed: (why: string): string => `The latest look under it failed: ${why}`,
  weekUsed: (percent: string | number): string => `${percent}% of the week's limit used`,
  /// The same, where the account has a weekly ceiling, which the bar marks.
  weekUsedCeiling: (percent: string, ceiling: number): string =>
    `${percent}% of the week's limit used; its ceiling is ${ceiling}%`,
  atLimit: 'At its limit',
  atLimitSaid: 'at its limit',
  looking: 'looking',
  notSeen: 'not seen',
  noUsageReported: 'no usage reported',
  failed: ' failed',
  resetsTitle: (time: string): string => `Resets ${time}`,
  resetTitle: (time: string): string => `Reset ${time}`,
  weekLeft: (left: string): string => `${left} left of the week`,
  limitEnds: (time: string): string => `The limit ends ${time}`,
  /// What the resets cell says, on pointing, where no reset is known.
  resetsNotSaid: 'The service has not said when the account\'s week resets',
};

export function usageWindowName(window: string): string {
  switch (window) {
    case 'seven_day': return 'weekly';
    case 'five_hour': return 'five-hour';
    default: return window;
  }
}

/// What the Settings view says of a key's value being left out of the file: the one word the page says it by.
const KEY_LEFT_OUT = 'left out';

/// The words of the controls the Settings view's sections are drawn with.
export const SETTINGS_CONTROL_WORDS = {
  /// What pointing at a control says where it is not what the file holds: what the file holds, then the key.
  inTheFile: (shown: string, key: string): string => `In the file: ${shown}. ${key}`,
  nothing: 'nothing',
  /// Why a stepper goes no further, at its least and at its most, with where the end comes from where it is said.
  noLower: (least: number, from: string | undefined): string => `No lower than ${least}${from === undefined ? '' : `: ${from}`}`,
  noHigher: (most: number, from: string | undefined): string => `No higher than ${most}${from === undefined ? '' : `: ${from}`}`,
  less: 'Less',
  more: 'More',
  leftOut: KEY_LEFT_OUT,
  /// What the column of what the engine runs with says on pointing, where it is not what the file gives, and what stands
  /// after the value.
  notInForce: (value: string): string => `The engine still uses ${value} tokens: what the file gives is not in force.`,
  runsDiffers: 'The engine runs with this, not with what the file gives: restart it to run with the file',
  writtenWithModel: 'written with the model',
  leftOutOfFile: ' · left out of the file',
  /// A list of names: what takes a name out, adds one, and names the box.
  takeOut: (name: string): string => `Take ${name} out`,
  add: 'Add',
  cancel: 'Cancel',
  nameToAdd: (key: string): string => `${key}: the name to add`,
  /// What the edge between the two blocks of a section is named by.
  dragWidth: 'Drag the width of the first block',
};

/// The words of what the Settings view says of the keys it changes: what is wrong with a value typed.
export const SETTINGS_KEY_WORDS = {
  isName: (key: string): string => `${key} is a name on one line`,
  isCount: (key: string): string => `${key} is a whole number`,
  isCountLeast: (key: string, least: number): string => `${key} is a whole number, ${least} at least`,
  isLevel: (key: string, levels: string[]): string => `${key} is one of the levels: ${levels.join(', ')}`,
  isEffort: (key: string, efforts: string[]): string => `${key} is one of the efforts: ${efforts.join(', ')}`,
  isPrice: (key: string): string => `${key} is a number of dollars a million tokens, none below nothing`,
  isDollars: (key: string): string => `${key} is a number of dollars, none below nothing`,
  isProject: (key: string): string => `${key} is the name of one of the projects`,
  isNames: (key: string): string => `${key} is a list of names, each on one line`,
  leftOut: KEY_LEFT_OUT,
  /// What a key opened beside a choice, with no value yet, says it still needs, and its box says on pointing.
  stillToGive: 'still to be given',
  givenTitle: (key: string): string => `Still to be given: ${key}`,
  /// Where the least of a stepper comes from, where the engine's table gives a least.
  noFewer: 'the engine takes no fewer',
};

/// The words of the bar at the foot of the Settings view, where changes wait to be saved.
export const SETTINGS_BAR_WORDS = {
  label: 'Changes not saved',
  count: (n: number): string => `${n} ${n === 1 ? 'change' : 'changes'} not saved`,
  /// Why Save is off while a save is on its way, and what it says on pointing where nothing holds it back.
  saving: 'Saving',
  saveHint: 'Write what changed into the file and put it in force in the engine, and give the engine the usage ceilings changed',
  /// The list of the changes, and its Undo.
  undo: 'Undo',
  hide: 'Hide changes',
  show: 'Show changes',
  refused: (why: string): string => `Refused: ${why}`,
  undoAll: 'Undo all',
  save: 'Save',
};

/// The words of the Restart control in the line at the top of the Settings view.
export const SETTINGS_RESTART_WORDS = {
  restart: 'Restart',
  /// What pointing at it says, and why it is held back while a restart is on its way.
  hint: 'Restart the engine, which reads the settings file as it stands and runs with it. Changes not saved stay here.',
  restarting: 'Restarting',
  /// The question of what stays open after the restart, and its choices: what is open now, or nothing.
  worksAfter: 'After the restart:',
  goOn: 'keep open what is open now',
  wait: 'open nothing until the owner starts the engine',
  cancel: 'Cancel',
};

/// The words of the frame of the Settings view: its line, what holds a save back, and what a save said.
export const SETTINGS_VIEW_WORDS = {
  name: 'Settings',
  unread: (why: string): string => `The page could not read the settings: ${why}`,
  reading: 'Reading the settings',
  unreadable: (why: string): string => `The file does not read as settings: ${why}`,
  /// How the file's directory keeps it in git.
  gitTitle: "How the file's directory keeps it in git",
  committedInGit: 'committed in git',
  notCommittedInGit: 'changes not committed in git',
  /// Why a save cannot be pressed.
  wrongValue: 'A value is not one the key may have',
  stillToGive: 'Something is still to be given',
  notCommittedWhy: (file: string): string =>
    `${file} has changes not committed in its directory: commit them or drop them first`,
  /// The names of the sections.
  accounts: 'Accounts',
  accountsNote: 'take effect at once; their ceilings are saved with the page',
  levels: 'Levels',
  running: 'Running',
  projects: 'Projects',
  others: 'Others',
  /// What a save said, and what a restart said.
  saved: 'Saved:',
  andCommitted: ', and committed',
  inForce: 'The engine runs with it now.',
  notInForce: (why: string): string =>
    `The engine could not put it in force: ${why}. The file stands as written; restart the engine to run with it.`,
  toldToRestart: 'The engine was told to restart;',
  worksGoOn: 'what is open now stays open',
  worksWait: 'nothing is open until the owner starts the engine',
  notRestarted: (why: string): string => `The engine was not restarted: ${why}`,
  wouldHold: (held: string[]): string =>
    `The engine would hold these projects as it starts on what was written: ${held.join('; ')}`,
};

/// The words of the Others section of the Settings view and of the Look that stands in it.
export const SETTINGS_OTHERS_WORDS = {
  groups: {
    items: 'Items',
    agents: 'Agents',
    waits: 'Waits',
    backup: 'Backup',
    githubApp: 'GitHub App',
    commits: 'Commits and the engine',
    machines: 'Machines',
  },
  /// A row of keeping a session warm, and of the command that runs a program.
  warm: 'Keep a session warm',
  warmOf: (program: string): string => `Keep a ${program} session warm`,
  warmFrom: (program: string, minutes: number | null): string =>
    `${program} keeps a session ${minutes} minutes in its cache`,
  command: 'Command that runs the agents',
  commandOf: (program: string): string => `Command that runs ${program}`,
  labels: {
    itemStart: 'A new item starts at',
    rootItem: 'A project’s root item is at',
    titleMax: 'A title has at most',
    childrenWarn: 'Warn past',
    childrenMax: 'Refuse past',
    language: 'Agents write to the owner in',
    subagents: 'A round may start',
    env: 'Passed on to agents',
    waitMachine: 'For a machine',
    waitQueued: "In GitHub's queue",
    waitTurn: "For the project's turn",
    backupTo: 'Copies go to',
    backupKeep: 'Copies kept',
    backupWith: 'Copies are pushed with',
    appId: 'App ID',
    installationId: 'Installation ID',
    privateKey: 'Private key',
    commitName: 'Commits are by',
    commitEmail: 'Commit email',
    engineProject: "The engine's observations go to",
    engineOnly: 'Kept for the engine alone',
  },
  /// What follows a count, outside its stepper.
  units: {
    minutes: 'minutes',
    words: 'words',
    openChildren: 'open children',
    subagents: 'subagents',
    copies: 'copies',
  },
  /// Why a level of an item cannot be taken above the highest an item may be at.
  noHigher: (highest: string, key: string | undefined): string =>
    `No higher than ${highest}: the highest level an item may be at (${key})`,
  /// The Look: its name, its accent and what the choices of the accent say.
  look: 'Look',
  accent: 'Accent',
  accentLabel: 'The accent, kept in this browser',
  accentDefault: 'Draw the page in its own blue, kept in this browser',
  accentOther: (name: string): string => `Draw the page's accent in ${name.toLowerCase()}, kept in this browser`,
  lookNote: 'Kept in this browser; takes effect at once.',
};

/// What the made-up source of the works page refuses with, where it has no data for a read.
export const SOURCE_WORDS = {
  madeUpChangedNoFiles: (work: string): string => `The made-up ${work} changed no files`,
  noRuns: 'This source gives no runs',
  noVersionPages: 'This source gives no pages of versions',
  noDidPages: 'This source gives no pages of what a work did',
} as const;

/// What a cell the outline does not have is called.
export const OUTLINE_WORDS = {
  notInVersion: 'not in this version',
  versionNotKept: 'of a version not kept',
} as const;

/// What the page reads of a work says where it has no run of the number asked.
export const PAGES_WORDS = {
  workHasNoRun: (run: number): string => `The work has no run ${run}`,
} as const;

/// The words of a line between two runs of the history that says the work's item was ended as merged outside the
/// engine: its key, and what it says shown as words.
export const MERGED_OUTSIDE = 'merged outside';

/// The words of the history's rows: what woke a run, and the lines between runs where the work was paused, let on again
/// or ended outside the engine.
export const PLACING_WORDS = {
  resultsOf: 'the results of ',
  halts: (halts: string): string => `halts ${halts}`,
  wokenBy: 'woken by ',
  notInOutline: ', which the outline does not have · ',
  pausedBy: (who: string): string => `paused by ${who}`,
  enginePaused: (why: string): string => `the engine paused: ${why}`,
  gaveNoReason: 'it gave no reason',
  letOnBy: (who: string): string => `let on again by ${who}`,
  cancelled: 'cancelled',
  cancelledBecause: (why: string): string => `cancelled: ${why}`,
  reopenedBecause: (why: string): string => `reopened: ${why}`,
  mergedOutside: 'merged outside the engine',
  mergedOutsideBecause: (why: string): string => `merged outside the engine: ${why}`,
} as const;

/// What a part of the works page says while it reads, and where a read failed, wherever it is drawn.
export const READ_WORDS = {
  reading: 'Reading',
  empty: '(empty)',
  couldNotBeRead: (why: string): string => `It could not be read: ${why}`,
  /// A cell's mark on the pointer's tip: the cell, what its mark says, and how many of its runs finished.
  cellNow: (cell: string, mark: string, finished: number): string =>
    `${cell}: ${mark}, ${finished} run${finished === 1 ? '' : 's'} finished`,
} as const;

/// A round's rows: the engine's name for a compaction as it writes it, the fold of earlier steps and the system prompt.
export const ROUND_WORDS = {
  compactBoundary: 'compact_boundary',
  earlier: (open: boolean, before: number): string => `${open ? 'Hide' : 'Show'} ${before} earlier`,
  systemPrompt: 'system prompt',
} as const;

/// The words of the history's table: its corner, its rows and what the pointer says on its marks.
export const HISTORY_WORDS = {
  theOutside: 'the outside',
  facts: ['Took', 'Level', 'Effort', 'Model'],
  cornerLabel: 'Steps down the side, cells across',
  cells: 'Cells',
  dragNames: "Drag the width of the names' column",
  nothingYet: 'Nothing has happened to the work yet',
  unreadable: (why: string): string => sentence(`The page could not read the work's history because ${why}`),
  group: 'group',
  sentBack: (times: number): string => `sent back ${times} ${times === 1 ? 'time' : 'times'}`,
  began: (when: string): string => `Began ${when}`,
  effort: (effort: string): string => `effort ${effort}`,
  model: (model: string): string => `model ${model}`,
} as const;

/// The words of a work's page: where it could not be read, and the window of its item.
export const WORK_VIEW_WORDS = {
  couldNotRead: (work: string, why: string): string => `The page could not read ${work}: ${why}`,
  reading: (work: string): string => `Reading ${work}`,
  item: "The work's item",
  putAway: 'Put the item away',
  showItem: "Show the work's item",
  itemUnreadable: (why: string): string => `The page could not read the work's item: ${why}`,
  readingItem: 'Reading the item',
  noItem: (work: string): string => `No item the page read has ${work} for its work`,
} as const;

/// The link back to where the owner came from, on a page that was opened from another.
export const BACK = '← Back';

/// The works list: its name, its columns and what it says where it holds nothing.
export const WORKS_LIST_WORDS = {
  name: 'Works',
  couldNotRead: (why: string): string => `The page could not read the works: ${why}`,
  reading: 'Reading the works',
  column: {
    title: 'Title',
    state: 'State',
    cells: 'Cells',
    level: 'Level',
    cellLevel: 'Cell level',
    cost: 'Cost',
    time: 'Time',
    last: 'Last',
  },
  count: (works: number): string => `${works} works`,
  noItemHasWork: 'No item has a work yet',
  whatItsWorksCost: 'What its works cost',
  noItemOfProject: (project: string | null): string => `No item of project ${project} has a work yet`,
  nothingYet: 'nothing yet',
} as const;

/// What a round's tries say: what was told, what came back and what was left out.
export const TOLD_WORDS = {
  underWay: 'Nothing yet: it is under way',
  nothingKept: 'Nothing was kept of this round',
  nothingCameBack: 'Nothing came back',
  tryNumber: (n: number): string => `try ${n}`,
  leftOut: (n: number): string =>
    `${n} later ${n === 1 ? 'try is' : 'tries are'} left out: the tries before ${n === 1 ? 'it' : 'them'} are as much as is read of a round`,
  cut: (size: string): string => `Cut: only its start is shown; the whole message is ${size}`,
  tryFailed: (why: string): string => `The try failed: ${why}`,
  resultUnreadable: (why: string): string => `The result could not be read: ${why}`,
  structuredReturn: 'structured return',
  noClosingWords: 'It said no closing words',
  whatItWasTold: 'what it was told',
  whatItReturned: 'what it returned',
} as const;

/// The words an act on a work is headed by in its step: one for each kind of act.
export const ACT_STEP_WORDS = {
  releaseExchange: 'Continued exchange',
  letGo: 'Let go on',
  paused: 'Paused',
  resumed: 'Resumed',
  ownerWaitWithdrawn: 'Owner wait withdrawn',
  cancelled: 'Cancelled',
  mergedOutside: 'Merged outside the engine',
  reopened: 'Reopened',
} as const;

/// The words of a step's panel: a run's rounds, what it handed in, and the acts on a work.
export const STEP_WORDS = {
  saidMatters: 'it said this matters to the cells that read it',
  saidChangesNothing: 'it said this changes nothing they read',
  noTry: (attempt: number): string => `The round kept no try ${attempt} of its message`,
  noResult: (halt: number): string => `The work shows no result of halt ${halt}, which has ended`,
  beganUnderWay: (when: string): string => `began ${when}, under way`,
  details: 'Details',
  ranAgain: 'Ran again',
  why: 'Why',
  whySentBack: 'what it handed in the time before was sent back',
  whyFailed: 'the time before failed',
  whyResults: 'the results of the calls it asked for came back',
  back: 'Back',
  nothingYet: 'nothing yet',
  nothingAbandoned: 'nothing: the run was abandoned',
  nothingFailed: (why: string): string => `nothing; it failed: ${why}`,
  askedFor: (calls: number): string => `asked the engine for ${calls === 0 ? 'nothing' : calls === 1 ? '1 call' : `${calls} calls`}`,
  handedIn: (nothing: boolean, sentBack: boolean): string =>
    `handed in ${nothing ? 'nothing' : sentBack ? 'this, which was sent back' : 'what is under Handed in'}`,
  noContent: 'The work shows no content of what the round handed in',
  sentBack: 'Sent back',
  took: 'Took',
  doing: 'Doing',
  did: 'Did',
  when: 'When',
  version: 'Version',
  context: 'Context',
  missed: 'Missed',
  saidNothingYet: 'said nothing yet',
  changedMeaning: 'changed its meaning',
  keptMeaning: (version: number): string => `kept the meaning of v${version}`,
  returnSentBack: 'its return was sent back',
  lastRoundFailed: 'its last round failed',
  compacted: 'Compacted',
  newSession: 'New session',
  runWhen: (began: string, open: boolean, took: string): string => `began ${began}, ${open ? 'open for' : 'took'} ${took}`,
  ranOn: 'Ran on',
  whyItRan: 'Why it ran',
  inputs: 'Inputs',
  noVersionYet: 'None had a version yet',
  newToIt: 'new to it',
  handedInTitle: 'Handed in',
  nothingYetCap: 'Nothing yet',
  abandoned: (when: string): string => `Abandoned ${when}; it wrote nothing`,
  finished: (when: string, blocks: number): string =>
    `Finished ${when}, and wrote ${blocks === 0 ? 'nothing' : `${blocks} block${blocks === 1 ? '' : 's'}`}`,
  noVersionWritten: (block: string): string => `The work shows no version of ${block} its run wrote`,
  by: (who: string): string => `by ${who}`,
  saidNothingYetCap: 'Said nothing yet',
  changedMeaningCap: 'Changed its meaning',
  sameMeaning: 'Same meaning',
  asAt: (version: number): string => `as at v${version}`,
  content: 'Content',
  noVersionHere: (block: string): string => `The work shows no version of ${block} written here`,
  whatWasDone: 'What was done',
  nothingRun: 'Nothing has run yet',
  actReleaseExchange: (who: string, sender: string, recipient: string, version: number): string =>
    `${who} let ${recipient} take input ${version} from ${sender} past the exchange limit`,
  actLetGo: (who: string, cell: string): string => `${who} let ${cell} go on past its limit of send-backs, and its count started anew`,
  actPausedByEngine: (why: string): string => `Only a note to a cell is answered until the pause is lifted. ${why}`,
  noReasonGiven: 'No reason was given',
  actPausedByOwner: 'Only a note to a cell is answered, and a round under way goes on.',
  actResumed: 'Its rounds begin again.',
  actOwnerWaitWithdrawn: 'The work stayed paused.',
  actCancelled: (why: string): string =>
    `The work's item was cancelled: its round under way was stopped, its calls withdrawn, and its runs abandoned. ${why}`,
  actMergedOutside: (why: string): string =>
    `The work's item was ended as merged by a pull request outside the engine: its round under way was stopped, its calls withdrawn, and its runs abandoned. ${why}`,
  actReopened: (why: string): string =>
    `The work was reopened: it makes its place again and goes on from its records where its item runs. ${why}`,
  pausedBy: (who: string): string => `Paused by ${who}`,
  theEngine: 'the engine',
  letOnBy: (who: string): string => `Let on by ${who}`,
} as const;

/// What the console's search says: of the field, on pointing at it and in it while it is empty; of a search that finds
/// nothing.
export const FIND_SAYS = {
  title: 'Find an item by its number or a part of its title',
  empty: 'Find an item',
  none: 'No item has that number or title',
  found: 'The items found',
} as const;

/// What the console's list of projects says: of itself, and of the key before each name.
export const PROJECTS_SAYS = {
  name: 'The projects',
  list: 'The projects: a press of its key or a click shows its tree; drag a name to change the order',
  key: (n: number): string => `Press ${n} to show this project's tree`,
} as const;

/// The name the console gives the project of an item added before items had projects.
export const NO_PROJECT_NAME = 'No project';

/// What the console says where the engine's page of a work does not match what it said was read.
export const REAL_WORDS = {
  noVersionAtPlace: (block: string, place: number): string =>
    `${block} has no version at place ${place}, which the engine says is read`,
} as const;

/// What pointing at the funnel or the dot says a click does, with the key that does it over the card, before how many
/// items stand under the item, by kind.
export const FOLD_SAYS = { folded: 'Show the items under it (e)', shown: 'Fold the items under it away (e)' } as const;

/// How many items under a folded item stand elsewhere, as the tip of the funnel says it.
export const foldShownElsewhere = (n: number): string => `${n} shown elsewhere`;

/// What each kind of stretch of a track is, said on pointing at it: where nothing ran, the state the work stood in, in the
/// words every view names a state by.
export const TRACK_WORDS: Record<BarKind, string> = {
  model: 'A model ran',
  tool: "The tools or the engine's acts ran",
  owner: STATE.owner,
  paused: STATE.paused,
  onHold: STATE.onHold,
  outOfScope: STATE.outOfScope,
  items: STATE.items,
  turn: STATE.turn,
  slot: 'Waiting for a slot: the engine would have begun a round, and no slot of its project was free',
  'usage-limit': `Waiting on the outside: ${failureWords('usageLimit')}`,
  offline: `Waiting on the outside: ${failureWords('offline')}`,
  unavailable: `Waiting on the outside: ${failureWords('unavailable')}`,
  'host-limit': `Waiting on the outside: ${obstacleWords('limit')}`,
  'host-fault': `Waiting on the outside: ${obstacleWords('fault')}`,
  'no-runner': `Waiting on the outside: ${obstacleWords('noRunner')}`,
  gap: 'Nothing ran',
  unknown: 'Nothing ran; the records do not show what the work waited for',
};

/// What the console's list of changed files says of a file's diff, and what it names a diff that names no file.
export const DIFF_WORDS = {
  hide: 'Hide its diff',
  show: 'Show its diff',
  theDiff: 'The diff',
} as const;

/// The keys the console takes, each with what it does.
export const CONSOLE_KEYS: [string, string][] = [
  ['/', 'search'],
  ['e', 'fold or unfold the card under the pointer'],
  ['o', 'fold every card with no work under way and nothing you follow under it'],
  ['O', 'unfold every card'],
  ['n / N', 'next / previous question'],
  ['m / M', 'next / previous message you have not read'],
  ['f', 'follow the item open in the window, or stop following it'],
  ['hold f', 'with no item selected, light the items you follow and dim the rest'],
  [MESSAGE_BOX.key, MESSAGE_BOX.keyDoes],
  ['1 – 9', 'the tree of the project of that place in the list'],
  ['Space', 'the whole tree on the screen, and back'],
  ['Shift + scroll', 'larger or smaller, as a pinch does'],
  ['v', "every project's tree at once"],
  ['Esc', 'close'],
];

/// What the console's help says: what the mark says it shows, on pointing at it and to a reader of the screen, and the
/// heads of its two lists.
export const HELP_SAYS = {
  name: "What the console's marks and keys mean",
  marks: 'Marks',
  marksLabel: "The console's marks",
  keys: 'Keys',
  keysLabel: "The console's keys",
} as const;

/// Each kind of item as the boxes over the console's tree name it, and what pointing at the box says.
export const CONSOLE_SHOWS: Record<ItemStanding, { name: string; title: string }> = {
  open: { name: 'Open', title: 'The items not done or cancelled: running, paused, waiting or not started' },
  done: { name: 'Done', title: 'The items whose work merged or completed without changes' },
  cancelled: { name: 'Cancelled', title: 'The items whose work was cancelled' },
};

/// What the console's page says: of the overview, of a tree with no item to draw, of what it could not read or draw, and
/// of the window of the item selected.
export const CONSOLE_WORDS = {
  overview: "Every project's tree: a click or its key shows it; v or Escape goes back",
  noItems: 'No items in this project yet',
  boxesOr: (first: string, last: string): string => `${first} or ${last}`,
  hiddenByBoxes: (count: number, boxes: string): string =>
    `${count === 1 ? 'The item is' : `All ${count} items are`} hidden by the boxes: tick ${boxes}`,
  whichItems: 'Which items the tree shows',
  couldNotRead: (why: string): string => `The page could not read the items: ${why}`,
  couldNotDraw: (why: string): string => `The browser could not draw the tree: ${why}`,
  itemSelected: 'The item selected',
  putAway: 'Put the item away',
  showSelected: 'Show the item selected',
  clickAnItem: 'Click an item on the left to see it here.',
} as const;

/// The words of an item's window: what it says of its work, its question, its message boxes and the figures of its work.
export const ITEM_WINDOW_WORDS = {
  couldNotReadWork: (why: string): string => `The page could not read the work: ${why}`,
  couldNotReadItem: (why: string): string => `The page could not read the item: ${why}`,
  readingWork: 'Reading the work',
  nextQuestion: 'Go to the next question of this work',
  noOtherQuestion: 'It has no other question',
  next: 'Next',
  sendAll: 'Send every answer picked',
  nothingWritten: 'Nothing is written yet',
  openInConsole: 'Open it in the console',
  showInTree: 'Show it in the tree',
  account: 'Every round of its work runs under this account',
  holdsTitle:
    "Its work waits for a yes before the check that precedes the merge: the owner's, or for a hold the architect set, the architect's too while Architects answer is on",
  holds: 'Holds before merge',
  windowShows: 'What the window shows',
  quote: 'Quote',
  discuss: 'Discuss',
  tier: (tier: string): string => `Tier ${tier}`,
  added: (when: string): string => `Added ${when} ago`,
  ago: (when: string): string => `${when} ago`,
  open: (work: string): string => `Open ${work}`,
  pullNumber: (pull: number): string => `PR${pull}`,
  openPull: (pull: number): string => `Open pull request ${pull} on the host of the work's repository`,
  recommended: 'Recommended',
  messagesAbout: (n: number): string => (n === 1 ? '1 message about it' : `${n} messages about it`),
  gitUnreadable: (why: string): string => `git's account of this work cannot be read: ${why}`,
  gitPending: 'Still reading from git what this work changed',
  filesChanged: 'Files changed',
  none: 'None',
  binary: 'binary',
  cutShort: (bytes: string): string => `Cut short of its whole ${bytes} bytes`,
  rounds: 'Rounds',
  cost: 'Cost',
  started: 'Started',
  notYet: 'Not yet',
  tierName: 'Tier',
  sentBack: 'Sent back',
  flow: 'Flow',
} as const;

/// The words of the engine's part of the bar: how the engine stands, what is open of the items, what its two buttons
/// and its keep-warm switch do, and the slots.
export const ENGINE_BAR_WORDS = {
  slotsTogether: 'Items an exit would interrupt / total slots across all projects.',
  slotsEach: (together: string, each: string): string =>
    `${together} Slots held by each project: ${each}.`,
  cannotReach: 'The page cannot reach the engine; it reconnects by itself. What it shows is from before.',
  offline: 'Offline',
  running: (items: number, slots: number): string => `Running: ${items}/${slots}`,
  runningPart: (items: number, slots: number): string => `Running (part): ${items}/${slots}`,
  partTitle: (open: number[], slots: string): string =>
    `Only part of the items is open: ${open.map((n) => `#${n}`).join(', ')}, with what they depend on. Start opens every project. ${slots}`,
  readingTitle: 'The page is reading how the engine stands.',
  scopeUnknown: 'Not known which items run',
  scopeUnknownTitle:
    'The engine does not say which items are open: it runs a version older than this page. Start and Stop come back once it says.',
  finishing: (items: number, slots: number): string => `Stopping: ${items}/${slots}`,
  stopped: (slots: number): string => `Stopped: 0/${slots}`,
  stoppedTitle: 'Items still finishing / total slots across all projects. Each item counts once, including checks and merges. Start opens every project.',
  stoppingTitle: 'The engine is stopping. Rounds in progress finish and queued works can still merge into main.',
  start: 'Start',
  startTitle: "Opens every project: each item not on hold runs, in its project's order, as slots come free.",
  stop: 'Stop',
  stopTitle:
    'Closes every item: no new round begins. Rounds in progress finish, and checks and merges in progress go on to their end.',
  on: 'On',
  off: 'Off',
  keepWarm: 'Keep warm',
  warmOnTitle: 'A waiting session gets a keep-warm ping before its cache runs out, so that its next round reads the cache.',
  warmOffTitle: 'No keep-warm ping goes out, and a round after an hour writes its cache again whole.',
} as const;

/// What the pointer says on an edge that is dragged to change the width of a column, in any list.
export const DRAG_WORDS = {
  column: (name: string): string => `Drag the width of the column ${name}`,
} as const;

/// What the page's shared parts say: the views' tabs, the edges, a link to a round, and what folds a project's group.
export const PARTS_WORDS = {
  views: 'Views',
  doubleClick: (label: string): string => `${label}; a double click sets it back`,
  dragWidth: 'Drag to change the width',
  hideOrShow: (open: boolean): string => (open ? 'Hide' : 'Show'),
  openRound: 'Open the work with this round chosen',
  fold: (open: boolean, what: string, of: string): string => `${open ? 'Fold' : 'Unfold'} the ${what} of ${of}`,
} as const;

/// What an item's window and the console's search call where an item stands.
export const ITEM_STANDING_WORDS: Record<ItemStanding, string> = { open: 'Open', done: 'Done', cancelled: 'Cancelled' };

/// The tabs of an item's window.
export const ITEM_TAB_NAMES = { item: 'Item', work: 'Work', step: 'Step', usage: 'Usage' } as const;

export const SYSTEM_CHARTS = {
  overview: 'Overview',
  shareTitle: 'Share of the recorded cost for the period',
  mergedShare: 'Share of all works merged in the period',
  processorShare: 'Mean CPU use. A full bar is one core or more.',
  loopShare: 'Share of sampled time the engine loop was busy',
  sections: 'System sections',
  jump: (part: string) => `Go to ${part}`,
  details: 'Show or hide the engine, project slots, shared waits and database copies',
  scope: (scope: RunningScope) => (scope.whole ? 'Running' : scope.open.length > 0 ? 'Running (part)' : 'Stopped'),
  occupied: (taken: number, slots: number) => `${taken} / ${slots}`,
  span: (name: string) => `Results · ${name}`,
  merged: 'Merged',
  added: (n: number) => `${n} items added`,
  elapsed: 'Avg. time to merge',
  mean: 'From first round',
  perMerge: 'Cost per merge',
  included: 'All spending',
  cost: 'Total cost',
  incomplete: 'Some costs are unknown',
  rounds: (n: number) => `${n.toLocaleString('en')} rounds`,
  cache: 'Input from cache',
  fresh: (n: number) => `${tokens(n)} uncached`,
  failed: 'Failed rounds',
  sentBack: 'Sent back',
  waitCI: 'Median CI wait',
  queue: (n: string) => `Job queue ${n}`,
  waitTitle: 'Median wait for a CI run and median time a job queued for a runner. These cover different sets of calls and jobs.',
  merges: 'Recent merges',
  series: 'Measure by merge',
  time: 'Time',
  money: 'Cost',
  ci: 'CI jobs',
  totalTime: 'Elapsed',
  working: 'In rounds',
  costOfWork: 'Lifetime cost',
  timeTitle: 'From the first round to the merge and the sum of round times. Gaps mean a time was not recorded.',
  costTitle: 'Each merged work’s own cost over its lifetime, including rounds before the selected period.',
  history: (n: number, total: number) => `Latest ${n} of ${total} merges in this period, in merge order`,
  ciProject: 'Choose the project whose merged checks to show',
  ciTitle: 'Longest recorded job of each merged check, in merge order across all dates. Jobs can run in parallel. Gaps mean no job reported a duration.',
  ciRange: 'All dates',
  longest: 'Longest job',
  noMerges: 'No works merged in this period.',
  noChecks: 'No timings for merged checks.',
  noTime: 'Time not recorded',
  amount: 'Spending',
  grouped: 'Group spending by',
  work: 'Work',
  project: 'Project',
  costWork: 'Works with the highest recorded cost in this period',
  costProject: 'Projects with the highest recorded cost in this period',
  share: (n: number, share: string, partial: boolean) =>
    `Top ${n} · ${share} of ${partial ? 'known cost' : 'total cost'}`,
  costNone: 'No spending recorded.',
  waits: 'Waiting time',
  compare: 'Compare waits by',
  median: 'Median',
  total: 'Total',
  perStop: 'Per completed wait',
  cumulative: 'Across works, including pauses',
  allWaits: 'Time within the period. Waits on different works may overlap. CI counts completed calls and rounds.',
  typical: 'Median length of waits that ended in the period. Pauses are shown separately.',
  waitNone: 'No waits recorded.',
  noStops: 'No waits ended in this period.',
  unknown: 'Unknown cause',
  otherWaits: (n: number) => `${n} more in Waited`,
  pausedTime: (t: string) => `Paused ${t}`,
  coverage: (n: number) => `${n} works uncounted`,
  missing: 'Not recorded',
} as const;

// System chart titles, explanations and labels. The markup here is static.
export const SYSTEM_TIMELINE = {
  liveBand: '<div class="group-bar"><span class="group-name">Live</span><span class="mono">Last hour</span></div>',
  builder: `<div class="chart-title"><h2>Build machine</h2><span class="mono"></span><span class="grow"></span><span class="sub"></span></div>
    <div class="graph" tabindex="0" role="group" aria-label="Build machine load and the merge queue’s checks. Point or use the arrow keys to read a time."><svg></svg></div>
    <div class="read"></div>`,
  threads: (n: number) => n === 1 ? '1 thread' : n + ' threads',
  sinceReading: 'Reading since ',
  noReading: 'no reading',
  streamLost: 'Live connection lost. Reconnecting…',
  cpu: 'CPU',
  cpuTitle: 'CPU shows the share of all threads doing work, with one-minute load on the detail line.',
  memory: 'Memory',
  memoryTitle: 'Memory in use out of all memory, with ticks when every active program stalled for memory for 1% of the time or more.',
  stalled: 'Stalled for memory',
  diskWait: 'Disk wait',
  diskWaitTitle: 'The share of time when every program with work to do waited for the disk.',
  io: 'Disk I/O',
  ioTitle: 'The solid line shows reads and the dashed line shows writes on the home disk in MB per second.',
  free: ' GB free',
  gb: ' GB',
  rate: ' MB/s',
  readRate: ' read',
  writeRate: ' written',
  namedChecks: 'Repair checks',
  namedTitle: 'What the agent runs while it repairs a batch. A bar is one check while it ran: green passed, red failed.',
  batchChecks: 'Merge checks',
  batchChecksTitle: 'The whole check of a batch, just before it goes into main. A bar is one check while it ran: green passed, red failed.',
  checkPassed: 'passed',
  checkFailed: 'failed',
  noVerdict: 'no verdict',
  waitedFor: ' waited before it',
  failedInRow: ' failed',
  wholeMinutes: 'm',
  ranFor: ' ran',
  runningFor: ' running',
  minutes: 'm ',
  seconds: 's',
  cursor: '<g class="chart-guide">',
  sampleGap: '<g class="sample-gap">',
  loadAverage: '1m load ',
  liveGuide: 'Point or drag to read the last hour',

  quickChecks: 'Quick checks',
  quickChecksTitle: 'The checks an agent asks for while it writes. Each dot is one check at the time it ended.',
  finalChecks: 'Final checks',
  finalChecksTitle: 'A work’s whole check before its review. Each mark is one check at the time it ended.',
  goalTitle: 'Goal ',
  checks: ' checks',
  failedCount: ' failed',
  aboveScale: ' over ',
  median: 'median',
  medianOf: ' · median ',
  quickIn: 'Quick check ',
  passedIn: 'Final check passed ',
  failedIn: 'Final check failed ',
  waitingForMachine: ' waiting for a machine',
  quickCount: ' quick checks',
  finalCount: ' final checks',
  worksWaiting: 'Works waiting',
  waitingTitle: 'Works whose changes wait to be taken into a batch.',
  workWaiting: ' work waiting',
  worksAreWaiting: ' works waiting',
  queueUnknown: 'No merge queue recorded',
  batches: 'Batches',
  batchesTitle: 'Works merged together, from when they are taken from the queue until the batch closes. The number above is its works.',
  batchCount: ' batches',
  batch: 'Batch ',
  oneWork: ' work',
  now: 'now',
  steps: { agent: 'agent', passed: 'check passed', failed: 'check failed', unjudged: 'check without a verdict' },

  noProject: 'No project',
  unknown: 'Unknown',
  ci: 'CI',
  loading: 'Reading charts…',
  retry: 'Try again',
  error: 'Could not read charts',
  invalid: 'The engine returned an incomplete interval.',
  back: 'Charts',
  details: 'Details',
  backTitle: 'Return to the selected chart interval',
  markStyleFill: ' style="fill:',
  markCircleCx: '<circle cx="',
  markStrokeLinejoinRoundStrokeLinecapRoundFill: '" stroke-linejoin="round" stroke-linecap="round" fill="',
  markSpanClass: '<span class="',
  markAClassWorkHrefWorks: '<a class="work" href="/#/works/',
  markTargetBlankRelNoopenerTitleOpenW: '" target="_blank" rel="noopener" title="Open W',
  markInTheConsoleW: ' in the console">W',
  min: ' min',
  markSpanTitle: '<span title="',
  markSpanClassNum: ' <span class="num">',
  allProjects: 'All projects',
  all: 'All',
  linesChanged: 'Lines changed',
  hourlyLines: 'Lines / h',
  hourlyTokens: 'Tokens / h',
  linesDescription: 'Lines added plus lines removed in committed text files, including tests and documentation',
  lineGap: 'No change count',
  unknownDiffs: ' missing change counts',
  lines: ' lines',
  tokensUsed: ' tokens',
  tokenInput: ' uncached in',
  tokenOutput: ' out',
  hourlyHint: 'Lines use merge time. Tokens use the time of each charge. The first and last hours can be partial.',
  costDetails: 'Uncached input and output tokens for the whole work, including maintenance and forks',
  cost: 'Cost',
  uncachedInput: 'Uncached input',
  compactions: 'Compactions',
  mergedPR: ' merged PR',
  markRectIdOverviewSelectedYHeight: '<defs><clipPath id="overview-clip"><rect id="overview-selected" y="0" height="',
  markClippathGIdVolume: '"/></clipPath><g id="volume">',
  markUseHrefVolumeStyleColor: '<use href="#volume" style="color:',
  markOpacityUseHrefVolumeStyleColor: '" opacity=".6"/><use href="#volume" style="color:',
  showingTheLatestReading: 'Showing the latest reading',
  keepThisDurationAndMoveToTheLatest: 'Keep this duration and move to the latest reading',
  previous: 'Previous',
  next: 'Next',
  earliestAvailableWindow: 'Earliest available window',
  latestAvailableWindow: 'Latest available window',
  window: ' window',
  markSvgViewBox: '<svg viewBox="0 0 16 12">',
  totals: ' totals',
  averages: ' averages',
  work: 'work',
  dragToSelectAMergedWork: 'Drag to select a merged work',
  dragToSelectATime: 'Drag to select a time',
  markGClassChartGuideDataGroup: '<g class="chart-guide" data-group="',
  markLineClassGhostY1Y2: '<line class="ghost" y1="3" y2="',
  markLineClassSolidY1Y2: '<g class="fixed"><line class="solid" y1="3" y2="',
  markPathClassGripMarkDMH5V5: '<path class="grip-mark" d="M-5 1 H5 V5 L0 10 L-5 5 Z"/>',
  markRectClassGripXYWidthHeight: '<rect class="grip" x="-6" y="0" width="12" height="',
  markGClassTimeAxisDataLeft: '<g class="time-axis" data-left="',
  mergedPRs: 'Merged PRs',
  avgRunning: 'Avg running',
  windowLabel: 'WINDOW',
  days: ' days',
  wks: ' wks',
  markGIdActivityCursorClassHoverlineG: '<g id="activity-cursor" class="hoverline"></g>',
  runningAverage: ' running on average',
  markRectIdZoneFillTransparentX: '<rect id="zone" fill="transparent" x="',
  merged: ' merged',
  highestCost: 'Highest cost',
  deliveryTime: 'Delivery time',
  firstRoundToMergeExcludingPausesAndEngine: 'First round to merge, excluding pauses and engine stops',
  agentTime: 'Agent time',
  timeWithAnAgentRunningBeforeMergeConcurrent: 'Time with an agent running before merge. Concurrent calls count once',
  quickFailedTitle: 'A quick check counts once if any of its jobs failed. The checks a batch’s agent asks for count too.',
  mergeFailedTitle: 'A whole check of a batch, or of a work before its own merge, counts once if any of its jobs failed.',
  workCostThroughTheLatestReading: 'Work cost through the latest reading, including maintenance and forks',
  uncached: 'Uncached',
  uncachedInputTokens: 'Uncached input tokens',
  output: 'Output',
  outputTokens: 'Output tokens',
  rounds: 'Rounds',
  recordedAgentRoundsInThisWork: 'Completed rounds with recorded usage. Session maintenance and forks do not add rounds.',
  colorMixInSrgb: 'color-mix(in srgb,',
  markGClassAxisLayerDataScale: '<g class="axis-layer" data-scale="',
  merges: 'merges',
  deliveryExcludesPauses: ' · Delivery excludes pauses',
  withGaps: ' with gaps',
  independentScales: ' · Independent scales',
  noEngineMergesInThisInterval: 'No engine merges in this interval',
  seeUsageByWorkInActivityForCharges: 'See Usage by work in Activity for charges in this interval.',
  longTimesOnSquareRootScales: 'Long times on square-root scales',
  markButtonTypeButtonStyleSeries: '<button type="button" style="--series:',
  selectToKeepThisScale: '. Select to keep this scale.">',
  markSvgViewBoxAriaHiddenTrue: '<svg viewBox="0 0 16 12" aria-hidden="true">',
  noValuesRecorded: 'No values recorded',
  markGClassSeriesIdLayer: '<g class="series" id="',
  markPathClassCurveD: '<path class="curve" d="',
  markStrokeLinecapRoundStrokeLinejoinRoundStrokeDasharray:
    '" stroke-linecap="round" stroke-linejoin="round" stroke-dasharray="',
  markInspect: '" class="hoverline"></g><rect class="hit" fill="transparent" x="',
  timingIncomplete: 'Timing incomplete',
  elapsed: ' elapsed, ',
  excluded: ' excluded',
  excludesSeparateToolCallsAndCIWaits: 'Excludes separate tool calls and CI waits',
  selectToKeepThisScale2: '. Select to keep this scale.',
  lifetime: ' lifetime',
  inView: ' in view',
  compactions2: ' compactions · ',
  rounds2: ' rounds',
  recorded: ' recorded · ',
  works: ' works',
  top: ' · Top ',
  accountFor: ' account for ',
  markIStyleWidth: '<span class="hintbar"><i style="width:',
  ofRecorded: '% of recorded ',
  cost2: 'cost',
  uncachedInput2: 'uncached input',
  compactions3: 'compactions',
  from: ' from ',
  withoutAMergeInThisWindow: 'without a merge in this window',
  unpricedRecords: ' unpriced records',
  of: ' of ',
  no: 'No ',
  charges: 'charges',
  recordedInThisInterval: ' recorded in this interval',
  input: 'Input',
  per: ' per ',
  sharedSquareRootScale: ' · Shared square-root scale',
  work2: 'WORK',
  total: 'TOTAL',
  peak: 'Peak ',
  unpriced: 'Unpriced',
  markATargetBlankRelNoopenerHrefWorks: '<a target="_blank" rel="noopener" href="/#/works/',
  total2: ' total',
  noEntry: 'No entry',
  entry: ' entry',
  entries: ' entries',
  work3: ' work',
  inThisInterval: ' in this interval · ',
  noUsageInThisInterval: 'No usage in this interval',
  at: ' at ',
  mergedInPeriod: 'Merged in period',
  noMergeInPeriod: 'No merge in period',
  openInANewTab: 'Open in a new tab',
  markTargetBlankRelNoopener: '" target="_blank" rel="noopener">',
  run: 'Run ',
  openW: 'Open W',
  hideUsageByWork: 'Hide usage by work',
  showUsageByWorkBelowActivity: 'Show usage by work below Activity',
  failedRounds: 'Failed rounds',
  sentBack: 'Sent back',
  quickChecksFailed: 'Quick checks failed',
  mergeChecksFailed: 'Merge checks failed',
  serviceFlaggedRequest: 'Service flagged request',
  usageLimit: 'Usage limit',
  contextGuard: 'Context guard',
  transientFailure: 'Transient failure',
  unreadableResult: 'Unreadable result',
  promptTooLong: 'Prompt too long',
  endedRound: 'Ended by hand',
  offline: 'Offline',
  serviceUnavailable: 'Service unavailable',
  hostHold: 'Host hold',
  otherFailure: 'Other failure',
  noInputAddressed: 'No input addressed',
  waitStillOpen: 'Wait still open',
  answerableWaitStillOpen: 'Wait you may answer still open',
  invalidTreeReference: 'Invalid tree reference',
  outputNotAllowed: 'Output not allowed',
  requiredOutputMissing: 'Required output missing',
  replyMarkedUnchanged: 'Reply marked unchanged',
  nonTestFileChanged: 'Non-test file changed',
  invalidTreeFormat: 'Invalid tree format',
  replyStillOwed: 'Reply still owed',
  anotherCellSQuestion: 'Another cell’s question',
  lineLimitExceeded: 'Line limit exceeded',
  missingReviewFindings: 'Missing review findings',
  noOpenQuestion: 'No open question',
  protectedEditUnexplained: 'Protected edit unexplained',
  unreadableReturn: 'Unreadable return',
  unknownInput: 'Unknown input',
  noFollowUpTriggered: 'No follow-up triggered',
  uncommittedChanges: 'Uncommitted changes',
  questionAlreadyAnswered: 'Question already answered',
  workWouldStall: 'Work would stall',
  duplicateQuestion: 'Duplicate question',
  missingChoice: 'Missing choice',
  expectedValueEditUnexplained: 'Expected value edit unexplained',
  extraOutputs: 'Extra outputs',
  answerMissing: 'Answer missing',
  tooManyToolRequests: 'Too many tool requests',
  treeUnchanged: 'Tree unchanged',
  unwrittenOutput: 'Unwritten output',
  inputDidNotTriggerRun: 'Input did not trigger run',
  notAChoice: 'Not a choice',
  firstOutputMarkedUnchanged: 'First output marked unchanged',
  newerVersionExists: 'Newer version exists',
  unfinishedMerge: 'Unfinished merge',
  choiceMarkedUnchanged: 'Choice marked unchanged',
  markHeightRxFillVarCardStroke: '" height="17" rx="3" fill="var(--card)" stroke="',
  across: ' across ',
  recorded2: ' recorded',
  failedRequestsIncludingLaterRetries: 'Failed requests, including later retries',
  hideCauses: 'Hide causes',
  showCausesBelowFailuresRetries: 'Show causes below Failures & retries',
  noEventsInThisSelection: 'No events in this selection.',
  failedSteps: 'failed steps',
  sentBackForCorrection: 'Sent back for correction',
  markDivClassRowStrong: '<div class="row"><strong>',
  eventHas: 'event has',
  eventsHave: 'events have',
  moreThanOne: ' more than one ',
  failedStep: 'failed step',
  markButtonIdAllReasonsAriaExpanded: '<button id="all-reasons" aria-expanded="',
  top2: 'Top ',
  showAll: 'Show all ',
  markDivDivClassGraphIdCausesTabindexRole:
    '</div><div class="graph" id="causes" tabindex="0" role="group" aria-label="Occurrences by cause and time. Use up and down to select a cause, left and right to inspect its events. Enter pins a selection. Escape clears it."><svg role="img"></svg></div>',
  markDivClassReadIdCauseReadDivDiv: '<div class="read" id="cause-read"></div><div class="read" id="event-read"></div>',
  byWork: 'By work',
  reasonOccurrences: 'Reason · occurrences',
  stepOccurrences: 'Step · occurrences',
  byWorkSmallSegmentsGrouped: 'By work · small segments grouped',
  oneSegmentPerWork: 'One segment per work',
  byTime: 'By time',
  every: 'Every ',
  markGClassHoverlineIdCauseValueG: '<g class="hoverline" id="cause-value"></g>',
  here: ' here',
  groupedWorks: ' grouped works',
  markClearSelection: '<button id="unpin">Clear selection</button>',
  selectABarToPin: 'Select a bar to pin',
  githubRun: 'GitHub run',
  openTheFailedWorkflowOnGitHub: 'Open the failed workflow on GitHub',
  markButtonIdEarlierTitlePreviousEventByTime: '<button id="earlier" title="Previous event by time" ',
  markEarlierButtonIdLaterTitleNextEventBy: '>Earlier</button><button id="later" title="Next event by time" ',
  event: 'Event ',
  latest: 'Latest',
  also: 'Also · ',
  hourlyCounts: 'Hourly counts',
  intervals: ' intervals',
  eachLineGoesFromZeroToItsPeak:
    'Each line goes from zero to its peak in this window. Drag the solid line to compare counts at one time.',
  worksPeak: ' works · Peak ',
  inOneIntervalSelectToInspectCausesAnd: ' in one interval. Select to inspect causes and works.',
  markButtonTypeButtonIdKind: '<button type="button" id="kind',
  markGClassSeriesIdCurve: '<g class="series" id="curve',
  markPathClassCurveD2: '"><path class="curve" d="',
  markFillNoneStroke: '" fill="none" stroke="',
  markStrokeLinecapRoundStrokeLinejoinRound: '" stroke-linecap="round" stroke-linejoin="round"/>',
  noRecordedEvents: 'No recorded events',
  peak2: ' peak ',
  markGIdIssueCursorClassHoverlineG: '<g id="issue-cursor" class="hoverline"></g>',
  markDivClassMeterlineTitle: '<div class="meterline" title="',
  markIStyleWidth2: '<span class="track"><i style="width:',
  stopping: 'Stopping',
  hostFault: 'Host fault',
  accountLimit: 'Account limit',
  noRunner: 'No runner',
  owner: 'Owner',
  otherItems: 'Other items',
  agentSlot: 'Agent slot',
  mergeTurn: 'Merge turn',
  paused: 'Paused',
  unavailable: 'Unavailable',
  hostLimit: 'Host limit',
  inTotalLongest: ' in total · longest ',
  markWaitsAmpLoad: '<div class="chart-title"><h3>Waits &amp; load</h3>',
  recordedWaitsEngineLoadCoversAllProjects: ' · Recorded waits · Engine load covers all projects',
  markDivClassMonitorRecap: '<div class="monitor-recap">',
  waitsByCount: 'Waits by count',
  totalTimeWaiting: 'Total time waiting',
  markEngineLoad: '<div class="chart-title"><h3>Engine load</h3>',
  requests: ' requests · ',
  failed: ' failed · ',
  abortedGapsAreUnsampled: ' aborted · Gaps are unsampled',
  noLoadSamples: 'No load samples',
  markSvgIdRuntimeRoleImgAriaLabelCPU:
    '<svg id="runtime" role="img" aria-label="CPU time per elapsed time, longest engine loop, HTTP request count"></svg>',
  ms: ' ms',
  cpuOneCore: 'CPU · one core',
  longestLoop: 'Longest loop',
  requests2: 'Requests',
  markGIdRuntimeCursorPointerEventsNoneG: '<g id="runtime-cursor" pointer-events="none"></g>',
  codex: 'Codex',
  claude: 'Claude',
  cacheHit: 'Cache hit',
  contextRound: 'Context / round',
  changes: 'Changes / 100',
  architectRequest: 'Architect request',
  promptOrReturnFormat: 'Prompt or return format',
  serviceFlagged: 'Service flagged',
  modelChange: 'Model change',
  agentChange: 'Agent change',
  sessionLimit: 'Session limit',
  accountChange: 'Account change',
  ownerRequest: 'Owner request',
  sessionLost: 'Session lost',
  markButtonStyleSeries: '<button style="--series:',
  selectToHighlight: 'Select to highlight ',
  noCompleted: 'No completed ',
  roundsInThisSelection: ' rounds in this selection',
  markSvgWidthHeight: '><svg width="19" height="12">',
  noRounds: 'no rounds',
  partialRecords: 'Partial records · ',
  sessionChangesPerRounds: 'Session changes per 100 rounds',
  noCompletedAgentRoundsInThisSelection: 'No completed agent rounds in this selection',
  markGClassSeriesIdAgentSeries: '<g class="series" id="agent-series',
  markGClassHoverlineIdAgentCursorG: '<g class="hoverline" id="agent-cursor"></g>',
  noRounds2: ' · no rounds',
  round: ' round',
  unknown2: 'Unknown · ',
  change: ' change',
  changes2: ' changes',
  known: ' known',
  markSpanStyleColor: '<span style="color:',
  hideWorks: 'Hide works',
  showTheTopWorksAndSessionChangesIn: 'Show the top works and session changes in the selected interval',
  contextAdded: 'Context added',
  sessionChanges: 'Session changes',
  markDivClassRow: '<div class="row">',
  topWorksTotalsInInterval: 'Top works · totals in interval',
  markDivDivClassByAgent: '</div><div class="by-agent">',
  markStrongStyleColor: '<strong style="color:',
  partialRecords2: 'Partial records',
  noneRecorded: 'None recorded',
  whySessionsChanged: 'Why sessions changed',
  markDivStyleAgentColor: '<div style="--agent-color:',
  markDivClassAgentSplit: '<div class="agent-split">',
  mixed: 'Mixed',
  noMergedWorksInThisInterval: 'No merged works in this interval',
  works2: ' works, ',
  compactionsPerWork: ' compactions per work',
  compaction: ' compaction',
  compactions4: ' compactions',
  merged2: 'Merged ',
  markup: `<div class="headline row">
  <h1>System</h1>
  <div class="project-picker">
    <select id="project" aria-label="Project" title="Filter the history by project"></select>
    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M 1 3.5 6 8.5 11 3.5"/></svg>
  </div>
  <div class="date-span" id="dates" aria-label="Selected interval"><time id="from"></time><svg width="19" height="12" viewBox="0 0 19 12" aria-hidden="true"><path d="M 1 6H17M12 1l5 5-5 5"/></svg><time id="until"></time><span class="quiet" id="zone-name"></span></div>
  <span class="grow"></span>
  <span class="mono" id="duration"></span>
  <div class="buttons" id="period" role="group" aria-label="Window duration"></div>
  <button type="button" id="latest">Latest</button>
  <button type="button" id="more-details" title="Open live status and the detailed reports">Details</button>
  <span role="status" id="read-notice"></span>
  <div id="time-pick" role="group" aria-label="Time navigation">
    <button id="time-before" type="button"><svg viewBox="0 0 12 12"><path d="M 8 1 3 6 8 11"/></svg></button>
    <div id="timescale" role="group" aria-label="Merged PRs · Drag to select a window, move the selection or resize either edge. Scroll sideways to pan or vertically to zoom.">
      <svg id="overview-bars" role="img" aria-label="Merged PRs in surrounding history"></svg>
      <span id="overview-tip" aria-hidden="true"></span>
      <div id="lens" tabindex="0" role="slider" aria-label="Selected time window"></div>
      <div id="left-edge" class="handle" role="slider" tabindex="0" aria-label="Window start"></div>
      <div id="right-edge" class="handle" role="slider" tabindex="0" aria-label="Window end"></div>
    </div>
    <button id="time-after" type="button"><svg viewBox="0 0 12 12"><path d="M 4 1 9 6 4 11"/></svg></button>
    <button id="zoom-out" type="button" title="Zoom out" aria-label="Zoom out"><svg viewBox="0 0 12 12"><path d="M 1 6H11"/></svg></button>
    <button id="zoom-in" type="button" title="Zoom in" aria-label="Zoom in"><svg viewBox="0 0 12 12"><path d="M 1 6H11M6 1V11"/></svg></button>
  </div>
</div>
<main>
<div id="machines"></div>
<div class="chart-group" id="by-time" role="group" aria-labelledby="time-group">
  <div class="group-bar"><span class="group-name" id="time-group">By time</span><span id="time-selection" class="mono"></span></div>
<section>
  <div class="chart-title"><h2>Activity</h2><span class="grow"></span>
    <span class="statkey" id="totals"></span><span class="statkey" id="averages"></span>
    <button type="button" id="show-ledger" class="fold-label" aria-expanded="false" aria-controls="ledger-panel" title="Show usage by work below Activity"><span>Usage by work</span><span>Hide usage</span></button>
  </div>
  <div class="graph" id="activity" role="group" aria-label="Activity. Click or drag the solid line to read a time. Left and right arrows move one time interval." tabindex="0"><svg role="img" aria-label="Merged PRs, lines changed, cost, tokens and average number of works running by time"></svg></div>
  <div class="read" id="activity-read"></div>
  <div class="fold"><div id="ledger-panel" hidden>
  <div class="chart-title">
    <h3 id="usage-by-work">Usage by work</h3><span id="cost-note" class="sub"></span><span class="grow"></span>
    <div class="buttons" role="group" aria-label="Usage measure" id="usage"></div>
  </div>
  <div class="fold"><div class="graph" id="ranks" role="group" aria-label="Works ranked by usage during the period. Use the arrow keys to select one." tabindex="0"><svg role="img" aria-label="Actual usage per interval with a shared square-root scale across visible works. Empty intervals are blank."></svg></div>
  </div><div class="read" id="rank-read"></div>
  <div class="row"><div id="share" class="read"></div><span class="grow"></span>
  <div class="buttons" id="pages"><button type="button" id="prev" aria-label="Previous works">Previous</button><span class="num" id="range"></span><button type="button" id="next" aria-label="Next works">Next</button></div></div>
  </div></div>
</section>
<section id="issues">
  <div class="chart-title">
    <h2>Failures &amp; retries</h2>
    <span class="sub" id="issue-note"></span>
    <span class="grow"></span>
    <button id="details-button" class="fold-label" type="button" aria-expanded="false" aria-controls="alarm-list" title="Show causes below Failures &amp; retries"><span>Show causes</span><span>Hide causes</span></button>
  </div>
  <div id="alarms">
    <div id="issue-legend" class="line-legend" role="group" aria-label="Event totals and causes"></div>
    <div id="issue-plot" class="graph" tabindex="0" role="group" aria-label="Counts per interval, each line scaled from zero to its own peak. Click or drag the solid line to read a time. Left and right arrows move one time interval."><svg role="img"></svg></div>
  </div>
  <div id="alarm-row"></div>
  <div class="fold"><div id="alarm-list" hidden></div></div>
</section>
<section id="agents">
  <div class="chart-title"><h2>Agent efficiency</h2><span class="sub" id="agents-note"></span><span class="grow"></span>
    <div id="agent-key" class="buttons" role="group" aria-label="Highlight one agent. Select again to show both."></div>
  </div>
  <div class="graph" id="usage-trends" tabindex="0" role="group" aria-label="Click or drag the solid line to select an interval. Show works opens the top works and session changes."><svg role="img" aria-label="Cache hit rate, new context per round and session changes per 100 rounds"></svg></div>
  <div class="row"><div id="agent-read" class="read"></div><span class="grow"></span>
    <button type="button" id="agent-works" class="fold-label" aria-expanded="false" aria-controls="changes" title="Show the top works and session changes in the selected interval"><span>Show works</span><span>Hide works</span></button>
  </div>
  <div class="fold"><div id="changes" hidden></div></div>
</section>
<section id="ci">
  <div class="chart-title"><h2>CI &amp; merge queue</h2></div>
  <div class="chart-title"><h3>Work checks</h3><span class="grow"></span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><path class="quick-mark" d="M 8 6h0"/></svg>Quick check</span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><path class="passed-mark" d="M 8 6h0"/></svg>Final check passed</span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><path class="failed-mark" d="M 5 3l6 6M 11 3l-6 6"/></svg>Final check failed</span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><path class="goal-mark" d="M 0 6h16"/></svg>Goal</span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><path class="above-mark" d="M 5 6l3-4l3 4M 8 9h0"/></svg>Above the scale</span>
  </div>
  <div class="graph" id="work-checks" role="group" tabindex="0" aria-label="How long each check of a work took. Click or drag the solid line to read a time. Left and right arrows move one time interval."><svg role="img" aria-label="One mark per check at the time it ended, higher for longer"></svg></div>
  <div class="read" id="work-checks-read"></div>
  <div class="chart-title"><h3>Merge queue</h3><span class="grow"></span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><path class="wait-mark" d="M 0 10H6V3H16"/></svg>Works waiting</span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><rect class="agent-block" y="1" width="16" height="10"/></svg>Agent mends or reviews</span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><rect class="failed-block" y="1" width="16" height="10"/></svg>Whole check failed</span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><rect class="passed-block" y="1" width="16" height="10"/></svg>Whole check passed</span>
    <span class="statkey"><svg viewBox="0 0 16 12" aria-hidden="true"><rect class="unjudged-block" y="1" width="16" height="10"/></svg>No verdict yet</span>
  </div>
  <div class="graph" id="merge-queue" role="group" tabindex="0" aria-label="Works waiting for a batch, and the batches. Click or drag the solid line to read a time. Left and right arrows move one time interval."><svg role="img" aria-label="Works waiting over time, with each batch below from its start to its end"></svg></div>
  <div class="read" id="merge-queue-read"></div>
</section>
</div>
<div class="chart-group" id="by-work" role="group" aria-labelledby="work-group">
  <div class="group-bar"><span class="group-name" id="work-group">By work</span><span id="work-selection"></span></div>
<section>
  <div class="chart-title">
    <h2>Merged work</h2><span class="sub" id="merge-note"></span>
    <span class="grow"></span>
    <span class="hint" id="merge-guide"></span>
  </div>
  <div class="fold"><div class="graph" id="merge" role="group" aria-label="Click or drag the solid line to a merged work. Left and right arrows select adjacent works." tabindex="0">
    <div id="merge-legend" class="line-legend" role="group" aria-label="Highlight one measure. Select it again to show all."></div>
    <svg id="merge-plot" role="img" aria-label="One point per work, at the time its pull request merged"></svg>
  </div></div>
  <div class="read" id="merge-read"></div>
</section>
<section id="work-compactions">
  <div class="chart-title"><h2>Compactions per work</h2><span class="sub">Mean per agent · Each point is one merged work</span><span class="grow"></span><span class="hint">By merge time · square-root scale</span></div>
  <div class="graph" id="work-points" role="group" tabindex="0" aria-label="Compactions per merged work. Use the arrow keys to inspect a work."><svg role="img"></svg></div>
  <div class="read" id="work-detail"></div>
</section>
</div>
<section>
  <div id="show-more">
    <button type="button" id="show-engine" aria-expanded="false" aria-controls="engine-inspect">Waits &amp; load</button>
    <span id="archive-summary"></span>
  </div>
  <div class="fold"><div id="engine-inspect" hidden></div></div>
</section>
<details><summary>Data and definitions</summary><div class="fold">
  <p>Work and round links open their records in a new tab. Project and time selections affect the history below Live.</p>
  <p>Live always shows the last hour across projects. The solid disk line shows reads and the dashed line shows writes. Ticks mark memory stalls. Only the merge queue uses the machine. Repair checks are what the agent runs while it repairs a batch, and merge checks are the whole check of a batch just before it goes into main. A bar stands for one check while it ran: green for passed, red for failed and gray for running or ended without a verdict. Point at it for its times and the wait before it, and click to keep its work link while moving to it.</p>
  <p>Failures are rounds that ended in failure, including temporary service and usage limits. A return sent back for correction is counted when the correction round starts. The money shown is the recorded cost of those rounds. A CI failure counts a request with a failed job, across its workflows. It can be an expected development failure. No red CI event by itself means a work remains blocked. A work link opens its current record.</p>
  <p>Failures, corrections and CI use the time the engine recorded each event. Each line runs from zero to its own highest count in the selected window. Equal heights indicate the same share of each peak. Click or drag the solid line to compare counts at a time. Hover over a category to see its scale. Select it to keep the scale and see its causes. Each cause bar counts all events with that cause. The gaps separate works, largest first. Pale segments group works too small to draw separately. The time bars share a square-root scale. One event can contribute to several causes. A time bar selects the events in that interval, a segment selects one work. The number on the right is the highest count in one interval. CI totals count requests with job records.</p>
  <p>Times use your browser's time zone. The available history ends at the last reading. The activity rows count merges and charges in each interval. Lines and tokens always use clock hours. Lines count additions plus deletions at merge time, including changes to documentation and tests. A replacement counts twice. Binary files contribute no lines. A dash means the change count is unknown. A lower bound excludes missing counts. Tokens count uncached input and output when recorded, even for work that has not merged. Cache reads are excluded. Avg running is the average number of works running at once. Each step divides their combined running time by the length of the interval, including idle time. Overlapping rounds and tool calls on one work count once. The window and history use the same calculation over their full spans.</p>
  <p>Delivery time runs from the first round to confirmed merge. It excludes recorded pauses and engine stops. Overlapping pauses count once. An agent finishing a turn during a pause still counts. Other waits, including CI and the merge queue, count while the work is unpaused.</p>
  <p>Agent time counts the time an agent program ran before merge, from the recorded start of each try to its reported measurements. It includes work inside the program. Separate engine tool calls, CI and waits between tries add no time. Concurrent agents on a work count once. Missing timing records leave a gap.</p>
  <p>Bar height on the top strip counts merged PRs for the chosen projects. Blue marks the selection. Point at a bar to see its time range and count. Drag across the strip to select an interval, move its middle or resize either edge. Arrows step by one window. Latest keeps the duration. Drag the plots to move their data. Scroll sideways anywhere on the strip or plots to scroll the same data. Shift with the wheel also pans. Pinch or use Ctrl with the wheel to zoom around the pointer. On the top strip the wheel alone zooms. The minimum window is five minutes.</p>
  <p>Compactions per work counts each merged work once at the time it merged. Counts include every recorded compaction through merge, including session maintenance. The mean includes works with zero. Mixed means the work ran both agents before merging. The agent comparisons exclude that group. Select a point to inspect its work.</p>
  <p>Agent efficiency counts completed agent rounds by end time and by the program that ran them. Cache hit is cached input divided by all input tokens. A round whose tokens were not all counted is left out of it, and Show works marks an uncached input that holds such a round with ≥, as at least that much. Added per round uses the measured context growth of rounds with records. Compactions occur in the same session. A change counts the first round that uses a reopened session on that line. Several resets before one round count once. The chart shows changes per 100 completed rounds with a known line. Show works gives totals for the selected interval, including work that has yet to merge. Each set of bars shares its scale across agents. A gap means no observations. Missing line records are excluded from both the count and its denominator.</p>
  <p>Work checks count from when the engine was asked until the answer, waits included. Each stands at the time it ended. Checks that read no new run on the project’s CI are left out. The wait for a machine is the time when a job of the check was queued and none ran. Each scale fits 19 of 20 marks but goes no further than about three times the median, so that short checks stay apart. Marks above it sit at the top edge under a small arrowhead, and pointing at one gives its time. Works waiting counts the works offered to the merge queue and not yet in a batch. A batch runs from when it took its works until it closed. Its agent’s time includes the checks the agent asked for and waited on. Each project has its own queue: the line adds them and each has its own row of batches. Point at a mark or batch for its details, and click to keep them.</p>
  <p>Merged work uses the time the engine confirmed a merge, including the merge records kept by earlier versions. Lines connect adjacent works unless a value is missing. The cost and token figures cover the whole work through the last reading, including charges recorded after the merge. Each measure has its own scale. Long durations use a square-root scale. Point at a measure to read its scale, or select it to keep the scale visible. The dots sit at each merge time.</p>
  <p>Usage by work includes charges for rounds, session maintenance and forks at the time they were recorded. The left bars compare totals on one linear scale across the entire list. Each vertical bar on the right counts only that interval. Heights use a shared square-root scale for the visible rows, so even small charges show. An orange mark indicates a record that is not all known: under Cost one with no price, under Uncached input one whose tokens were not all counted. Empty intervals have no bar. Values in dollars are cost estimates. A lower bound leaves out what those records lack. The selected window applies to the charts below Live.</p>
  <p>The charts in By time share one cursor. It snaps to the start of each average interval. Totals stay the same until the next totals interval. The work and compaction charts share another, snapped to a merge. The solid lines keep their values as you scroll. Point to preview a position with a dashed line. Click to select it or drag the solid line. Drag elsewhere to pan. Intervals start on the clock. The first and last intervals count only the part inside the window. Use Usage by work to see charges for each work under Activity. Point at a series name to highlight it or select it to keep its scale visible. Select a point to move the work cursor.</p>
</div></details>
</main>`,
};
