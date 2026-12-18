// Every mark the page draws, in one table: what draws each, one part for each look, and its name, one or two words in
// the system's own terms; and the legend, which draws a list of them on one line. The flow's matrix, the flowchart, the
// strip of a work's cells, a work's history and the console each list in their legend the marks they
// draw, so that one thing has one name and one look in every view (Article 8). What the flow's files define is named by
// its key (principle definitions-shown-as-written); how a run ended or stands has one set of marks, which the strip
// draws for each cell, as its run stands, and the history for each run (`works/state-marks.ts`). Beside the table, the
// looks of the level a work's cell runs at and of a work's lines added and removed, which the page and the console's
// cards both draw from.

import type { ReactNode } from 'react';

import { ConditionGlyph, DataGlyphs, LineGlyph, ToolGlyph } from './Chart';
import { type Mark, NO_MARK } from './matrix';
import { TrackBlock, type TrackKind } from './console/track';
import { Sign, TICK } from './parts';
import { RUN_STATES, type RunState, lookStyle, pulses } from './works/state-marks';
import type { Held } from './works-api';
import { NO_LEVEL, REPLY_READ, keysLine, linesAdded, linesRemoved } from './works/words';
import { MARK_NAMES, MARK_SAMPLES } from './words';

/// A mark the page draws: of the flow's definition, as its files' keys name it; of a line between cells; of who
/// writes a datum besides the cells; of how a run ended or stands.
export type MarkKey =
  | 'line'
  | 'whenYes'
  | 'whenNo'
  | 'requires'
  | 'tools'
  | 'watches'
  | 'reads'
  | 'latest'
  | 'lastAndLatest'
  | 'all'
  | 'outputs'
  | 'wakes'
  | 'wayBack'
  | 'sentBackWay'
  | 'mainPath'
  | 'fromOutside'
  | 'when'
  | 'writer'
  | 'people'
  | 'outside'
  | 'shown'
  | 'filesChanged'
  | RunState
  | TrackMark
  | ConsoleMark;

/// A colour of the time track the item window draws for a work, drawn here as a sample for the console's legend: a
/// model that ran, the tools that ran, and what the work waited for while nothing ran.
export type TrackMark = `track${Capitalize<TrackKind>}`;

/// The mark of each kind of stretch a track draws, so that the legend lists every colour the track has.
export const TRACK_MARKS: Record<TrackKind, TrackMark> = {
  model: 'trackModel',
  tool: 'trackTool',
  owner: 'trackOwner',
  paused: 'trackPaused',
  onHold: 'trackOnHold',
  outOfScope: 'trackOutOfScope',
  items: 'trackItems',
  turn: 'trackTurn',
  gap: 'trackGap',
  unknown: 'trackUnknown',
};

/// A mark of the console's tree, drawn on its canvas (`console/snap.ts`) and here as a sample for its legend: a card by
/// how its work stands, a shadow, the tags and rows of a card, what joins the cards, and the map of the columns.
export type ConsoleMark =
  | 'cardStopped'
  | 'cardRunning'
  | 'cardWaiting'
  | 'cardPaused'
  | 'cardAbove'
  | 'cardGlows'
  | 'pointedAt'
  | 'chosen'
  | 'cardMerged'
  | 'cardCancelled'
  | 'cardElsewhere'
  | 'followed'
  | 'heldHere'
  | 'forYou'
  | 'answerAhead'
  | 'unreadReplies'
  | 'notTakenIn'
  | 'takenIn'
  | 'sentBack'
  | 'level'
  | 'cells'
  | 'lines'
  | 'age'
  | 'spentLately'
  | 'guardAbandoned'
  | 'ended'
  | 'funnel'
  | 'folded'
  | 'litWay'
  | 'stillWay'
  | 'map';

/// How a run ended or stands, as a square of its look, a round running and waiting for a call pulsing; `title` says
/// it on pointing at it, its name where none is given.
export function StateMark({ state, title }: { state: RunState; title?: string }) {
  return (
    <span
      className={`state-mark${pulses(state) ? ' pulses' : ''}`}
      style={lookStyle(RUN_STATES[state])}
      // default: `title` is an optional prop whose default is the state's name.
      title={title ?? MARKS[state].name}
      aria-hidden="true"
    />
  );
}

/// A line between cells, as the flowchart draws it and a work's history along its rows: an arrow a write runs to a
/// cell that watches what it writes, thin in the colour of the data's lines; a way back, thick in the accent, and on a
/// work's history, where it is a send-back, in red; the main path, thick in the text's colour; an arrow from what is
/// written outside the cells, dashed.
function LineSample({ kind }: { kind: 'wakes' | 'back' | 'sent' | 'main' | 'outside' }) {
  return <span className={`legend-line ${kind}`} aria-hidden="true" />;
}

/// A node of the flowchart: the way into a cell, by its `when` and its `requires`; edged in the accent, a cell that
/// writes what the chosen cell takes.
function NodeSample({ lit = false }: { lit?: boolean }) {
  return <span className={`legend-node${lit ? ' lit' : ''}`} aria-hidden="true" />;
}

type CardLook = 'stopped' | 'running' | 'waiting' | 'paused' | 'done' | 'elsewhere';

/// A card of the console's tree, as a sample, by who moves it next, as the canvas draws it (`Tone`): filled red for
/// the owner, filled blue for the system; edged in yellow while it waits its turn; grey, plain, where it does not move
/// by itself; edged in green where it is done; a shadow of an item shown elsewhere edged in dashes. A card whose own work moves `glows` round its edges
/// in its colour.
function CardSample({ look, glows = false }: { look: CardLook; glows?: boolean }) {
  return <span className={`legend-card ${look}${glows ? ' glows' : ''}`} aria-hidden="true" />;
}

/// A card lit along its edges: the card the pointer is over, the light reaching in from both its ends along its top
/// and bottom edges, its sides lit; or the card chosen, lit all round.
function LitSample({ whole }: { whole: boolean }) {
  return (
    <svg className="legend-lit-card" viewBox="0 0 32 12" width="32" height="12" aria-hidden="true">
      <rect x="1" y="1" width="30" height="10" rx="2" />
      {whole ? (
        <rect className="lit" x="1" y="1" width="30" height="10" rx="2" />
      ) : (
        <path className="lit" d="M10 1H3a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h7M22 1h7a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2h-7" />
      )}
    </svg>
  );
}

/// The title of a cancelled item's card, as a sample: grey and struck through, as the page writes a cancelled item's
/// title wherever it shows one (`.title-cancelled`).
function CancelledSample() {
  return (
    <span aria-hidden="true">
      <span className="title-cancelled">{MARK_SAMPLES.cancelledTitle}</span>
    </span>
  );
}

/// How many times what a run handed in was sent back, as a work's history marks it on the run's cell: an arrow turning
/// back and the count, in red and strong, so that the runs sent back stand out; `says` is what it says on pointing at
/// it, none in a legend.
export function SentBackMark({ count, says }: { count: number; says?: string }) {
  return (
    <span className="sent-back" title={says} aria-label={says} aria-hidden={says === undefined}>
      <svg viewBox="0 0 10 10" width="10" height="10" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
        <path d="M8 1.5v5H2M4 4.5 2 6.5l2 2" />
      </svg>
      {count}
    </span>
  );
}

/// What joins a card to the items under it, as a sample: the grey funnel; or a lit way into an item that moves, in
/// the colour of the item it leads to, `tone`, ending in the dot that ends it while the item is folded away.
function JoinSample({ look, tone = 'blue' }: { look: 'funnel' | 'lit'; tone?: 'red' | 'blue' | 'yellow' | 'grey' }) {
  return look === 'funnel' ? (
    <svg className="legend-funnel" viewBox="0 0 16 12" width="16" height="12" aria-hidden="true">
      <path d="M0 3C8 3 8 0 16 0V12C8 12 8 9 0 9Z" />
    </svg>
  ) : (
    <svg className={`legend-lit ${tone}`} viewBox="0 0 16 12" width="16" height="12" aria-hidden="true">
      <path d="M0 6H11" stroke="currentColor" strokeWidth="1.5" />
      <circle cx="12.5" cy="6" r="2.5" fill="currentColor" />
    </svg>
  );
}

/// How long a work has gone on, as a sample: grey under half an hour, amber to an hour, red past it.
function AgeSample() {
  return (
    <span className="mono" aria-hidden="true">
      <span style={{ color: 'var(--muted)' }}>{MARK_SAMPLES.ageShort}</span>{' '}
      <span style={{ color: 'var(--orange-text)' }}>{MARK_SAMPLES.ageMiddle}</span>{' '}
      <span style={{ color: 'var(--red)' }}>{MARK_SAMPLES.ageLong}</span>
    </span>
  );
}

/// The flow's files in the directory shown differ from those the engine started with: a tag framed in grey, in the
/// text's colour, with the sign for unequal. It takes none of the colours that mean a state.
export function FilesChangedMark() {
  return (
    <span className="files-changed" aria-hidden="true">
      ≠
    </span>
  );
}

const data = (fields: Partial<Mark>) => <DataGlyphs mark={{ ...NO_MARK, ...fields }} />;

/// What draws a mark, with `words` said on pointing at it where its part says anything, and the mark's name.
type Entry = { name: string; draw: (words?: string) => ReactNode };

const ofRun = (state: RunState, name: string): Entry => ({
  name,
  draw: (words) => <StateMark state={state} title={words} />,
});

/// A sample of a colour of the time track: the track's own block in a small box, saying on pointing at it what the
/// colour is.
function TrackSample({ kind }: { kind: TrackKind }) {
  return (
    <span className="legend-track">
      <TrackBlock kind={kind} />
    </span>
  );
}

const ofTrack = (kind: TrackKind, name: string): Entry => ({ name, draw: () => <TrackSample kind={kind} /> });

/// The table: every mark, its part and its name.
export const MARKS: Record<MarkKey, Entry> = {
  line: { name: MARK_NAMES.line, draw: () => <LineGlyph on /> },
  whenYes: { name: MARK_NAMES.whenYes, draw: () => <ConditionGlyph spot={{ when: true, requires: false }} /> },
  whenNo: { name: MARK_NAMES.whenNo, draw: () => <ConditionGlyph spot={{ when: true, value: 'no', requires: false }} /> },
  requires: { name: MARK_NAMES.requires, draw: () => <ConditionGlyph spot={{ when: false, requires: true }} /> },
  tools: { name: MARK_NAMES.tools, draw: () => <ToolGlyph on /> },
  watches: { name: MARK_NAMES.watches, draw: () => data({ watch: true }) },
  reads: { name: MARK_NAMES.reads, draw: () => data({ read: true }) },
  latest: { name: MARK_NAMES.latest, draw: () => data({ read: true, kind: 'latest' }) },
  lastAndLatest: { name: MARK_NAMES.lastAndLatest, draw: () => data({ read: true, kind: 'lastAndLatest' }) },
  all: { name: MARK_NAMES.all, draw: () => data({ read: true, kind: 'all' }) },
  outputs: { name: MARK_NAMES.outputs, draw: () => data({ write: true }) },
  wakes: { name: MARK_NAMES.wakes, draw: () => <LineSample kind="wakes" /> },
  wayBack: { name: MARK_NAMES.wayBack, draw: () => <LineSample kind="back" /> },
  sentBackWay: { name: MARK_NAMES.sentBackWay, draw: () => <LineSample kind="sent" /> },
  mainPath: { name: MARK_NAMES.mainPath, draw: () => <LineSample kind="main" /> },
  fromOutside: { name: MARK_NAMES.fromOutside, draw: () => <LineSample kind="outside" /> },
  when: { name: MARK_NAMES.when, draw: () => <NodeSample /> },
  writer: { name: MARK_NAMES.writer, draw: () => <NodeSample lit /> },
  people: { name: MARK_NAMES.people, draw: (words) => <Sign name="people" words={words} /> },
  outside: { name: MARK_NAMES.outside, draw: (words) => <Sign name="outside" words={words} /> },
  shown: { name: MARK_NAMES.shown, draw: (words) => <Sign name="shown" words={words} /> },
  filesChanged: { name: MARK_NAMES.filesChanged, draw: () => <FilesChangedMark /> },
  running: ofRun('running', MARK_NAMES.running),
  waiting: ofRun('waiting', MARK_NAMES.waiting),
  queued: ofRun('queued', MARK_NAMES.queued),
  atRest: ofRun('atRest', MARK_NAMES.atRest),
  failed: ofRun('failed', MARK_NAMES.failed),
  stopped: ofRun('stopped', MARK_NAMES.stopped),
  handedIn: ofRun('handedIn', MARK_NAMES.handedIn),
  again: ofRun('again', MARK_NAMES.again),
  notYet: ofRun('notYet', MARK_NAMES.notYet),
  skipped: ofRun('skipped', MARK_NAMES.skipped),
  notRun: ofRun('notRun', MARK_NAMES.notRun),
  trackModel: ofTrack('model', MARK_NAMES.trackModel),
  trackTool: ofTrack('tool', MARK_NAMES.trackTool),
  trackOwner: ofTrack('owner', MARK_NAMES.trackOwner),
  trackPaused: ofTrack('paused', MARK_NAMES.trackPaused),
  trackOnHold: ofTrack('onHold', MARK_NAMES.trackOnHold),
  trackOutOfScope: ofTrack('outOfScope', MARK_NAMES.trackOutOfScope),
  trackItems: ofTrack('items', MARK_NAMES.trackItems),
  trackTurn: ofTrack('turn', MARK_NAMES.trackTurn),
  trackGap: ofTrack('gap', MARK_NAMES.trackGap),
  trackUnknown: ofTrack('unknown', MARK_NAMES.trackUnknown),
  cardStopped: { name: MARK_NAMES.cardStopped, draw: () => <CardSample look="stopped" /> },
  cardRunning: { name: MARK_NAMES.cardRunning, draw: () => <CardSample look="running" /> },
  cardWaiting: { name: MARK_NAMES.cardWaiting, draw: () => <CardSample look="waiting" /> },
  cardPaused: { name: MARK_NAMES.cardPaused, draw: () => <CardSample look="paused" /> },
  cardAbove: { name: MARK_NAMES.cardAbove, draw: () => <CardSample look="running" /> },
  cardGlows: { name: MARK_NAMES.cardGlows, draw: () => <CardSample look="running" glows /> },
  pointedAt: { name: MARK_NAMES.pointedAt, draw: () => <LitSample whole={false} /> },
  chosen: { name: MARK_NAMES.chosen, draw: () => <LitSample whole /> },
  cardMerged: { name: MARK_NAMES.cardMerged, draw: () => <CardSample look="done" /> },
  cardCancelled: { name: MARK_NAMES.cardCancelled, draw: () => <CancelledSample /> },
  cardElsewhere: { name: MARK_NAMES.cardElsewhere, draw: () => <CardSample look="elsewhere" /> },
  followed: { name: MARK_NAMES.followed, draw: () => <FollowStar /> },
  heldHere: { name: MARK_NAMES.heldHere, draw: () => <HoldMark /> },
  forYou: {
    name: MARK_NAMES.forYou,
    draw: () => (
      <span className="tag legend-for-you" aria-hidden="true">
        1
      </span>
    ),
  },
  answerAhead: {
    name: MARK_NAMES.answerAhead,
    draw: () => (
      <span className="tag legend-ahead" aria-hidden="true">
        1
      </span>
    ),
  },
  unreadReplies: {
    name: MARK_NAMES.unreadReplies,
    draw: () => (
      <span className="tag legend-unread" aria-hidden="true">
        1
      </span>
    ),
  },
  notTakenIn: { name: MARK_NAMES.notTakenIn, draw: () => <ReceiptMark taken={false} words={REPLY_READ.unread} /> },
  takenIn: { name: MARK_NAMES.takenIn, draw: () => <ReceiptMark taken words={REPLY_READ.read} /> },
  sentBack: { name: MARK_NAMES.sentBack, draw: () => <SentBackMark count={2} /> },
  level: { name: MARK_NAMES.level, draw: () => <LevelMark level="2" raise={0} /> },
  cells: {
    name: MARK_NAMES.cells,
    draw: () => (
      <span className="legend-cells" aria-hidden="true">
        <StateMark state="handedIn" />
        <StateMark state="running" />
        <StateMark state="queued" />
        <StateMark state="stopped" />
        <StateMark state="notYet" />
      </span>
    ),
  },
  lines: { name: MARK_NAMES.lines, draw: () => <LinesChanged added={210} removed={40} /> },
  age: { name: MARK_NAMES.age, draw: () => <AgeSample /> },
  spentLately: {
    name: MARK_NAMES.spentLately,
    draw: () => (
      <span className="mono" aria-hidden="true">
        <span style={{ color: 'var(--muted)' }}>$1.20</span> <span style={{ color: 'var(--orange-text)' }}>$9.40</span>
      </span>
    ),
  },
  guardAbandoned: {
    name: MARK_NAMES.guardAbandoned,
    draw: () => (
      <span className="mono" style={{ color: 'var(--orange-text)' }} aria-hidden="true">
        <svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
          <path d="M0 9L5 1L10 9Z" fill="currentColor" />
        </svg>
        2
      </span>
    ),
  },
  ended: {
    name: MARK_NAMES.ended,
    draw: () => (
      <span className="mono" style={{ color: 'var(--muted)' }} aria-hidden="true">
        {MARK_SAMPLES.ended}
      </span>
    ),
  },
  funnel: { name: MARK_NAMES.funnel, draw: () => <JoinSample look="funnel" /> },
  folded: { name: MARK_NAMES.folded, draw: () => <span className="dot" aria-hidden="true" /> },
  litWay: {
    name: MARK_NAMES.litWay,
    draw: () => (
      <span className="legend-cells" aria-hidden="true">
        <JoinSample look="lit" tone="blue" />
        <JoinSample look="lit" tone="red" />
        <JoinSample look="lit" tone="yellow" />
      </span>
    ),
  },
  stillWay: { name: MARK_NAMES.stillWay, draw: () => <JoinSample look="lit" tone="grey" /> },
  map: {
    name: MARK_NAMES.map,
    draw: () => <span className="legend-map" aria-hidden="true" />,
  },
};

/// How far in the five-pointed star that marks an item the owner follows goes at its waists, as a part of how far out its
/// points go.
export const STAR_WAIST = 0.45;

/// The corners of the star that marks an item the owner follows, round `(x, y)`, its points `r` out and its top point
/// straight up: x and y of each in turn, from the top point round to the right.
export function starPoints(x: number, y: number, r: number): number[] {
  const points: number[] = [];
  for (let n = 0; n < 10; n += 1) {
    const out = n % 2 === 0 ? r : r * STAR_WAIST;
    const a = -Math.PI / 2 + (n * Math.PI) / 5;
    points.push(x + out * Math.cos(a), y + out * Math.sin(a));
  }
  return points;
}

/// The star of an item the owner follows, as the console draws it at a card's top left corner: gold with a grey edge.
function FollowStar() {
  return (
    <svg className="legend-star" viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
      <polygon points={starPoints(6, 6.4, 5.2).join(' ')} />
    </svg>
  );
}

/// The mark of an item put on hold itself, as the console draws it beside the star at a card's top left corner: a disc
/// in the orange of a hold with two white bars, drawn and no character (principle marks-are-drawn-not-typed).
function HoldMark() {
  return (
    <svg className="legend-hold" viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
      <circle cx="6" cy="6" r="6" />
      <rect x="3.3" y="2.85" width="1.8" height="6.3" />
      <rect x="6.9" y="2.85" width="1.8" height="6.3" />
    </svg>
  );
}

/// Whether the one a message is for has taken it in: a clock until it has, then the page's tick. On the owner's words it
/// says whether the cell they went to has taken them; on a cell's reply, whether the owner has read it. `words` says on
/// pointing which it is.
export function ReceiptMark({ taken, words }: { taken: boolean; words: string }) {
  return (
    <svg
      className={taken ? 'cw-taken' : 'cw-waiting'}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.5"
      strokeLinecap="round"
      role="img"
      aria-label={words}
    >
      <title>{words}</title>
      {taken ? (
        <path d={TICK} />
      ) : (
        <>
          <circle cx="12" cy="12" r="8" />
          <path d="M12 7.5 V12 L15 14" />
        </>
      )}
    </svg>
  );
}

/// A mark's name.
export const markName = (key: MarkKey): string => MARKS[key].name;

/// The looks of the level a work's cell really runs at, its item's level raised as far as the cell's line gets it,
/// lowest first: the first muted, the second in the text's colour, the third in the accent, and each above it in the
/// accent and strong. Each colour is a token's name, as small text takes it.
export const LEVEL_LOOKS = [
  { colour: '--muted', strong: false },
  { colour: '--text', strong: false },
  { colour: '--accent-text', strong: false },
  { colour: '--accent-text', strong: true },
] as const;

export type LevelLook = (typeof LEVEL_LOOKS)[number];

/// A level as a card and the item's window write it: `L2`, and `L2+1` where the cell really runs one level above it.
export const levelWords = (level: string, raise: number): string => (raise > 0 ? `L${level}+${raise}` : `L${level}`);

/// The look of the level a cell runs at, by the number the level's name is and how far it is raised; a level whose
/// name is no number takes the second.
export function levelLook(level: string, raise: number): LevelLook {
  const real = /^\d+$/.test(level) ? Number(level) + raise : 2;
  return LEVEL_LOOKS[Math.min(LEVEL_LOOKS.length, Math.max(1, real)) - 1];
}

/// What pointing at a work's level says, as the keys of the definitions name it: the item's `level`, the line's
/// `levels_above` where it asks for any, and, where a round was held below what its line asks, the setting that held it
/// with the level it held the cell at (`cellLevel`). Where the engine gives no level, why it gives none.
export function levelPointed(level: string | null, raise: number, held: Held | null, cellLevel: string | null): string {
  if (level === null) return NO_LEVEL.level;
  const keys: [string, string][] = [['level', level]];
  const asks = held === null ? raise : held.asks;
  if (asks > 0) keys.push(['levels_above', String(asks)]);
  if (held !== null && held.by !== null && cellLevel !== null) keys.push([held.by, cellLevel]);
  return keysLine(keys);
}

/// The level a work's cell runs at, `L2` or `L2+1`, in its look, saying on pointing at it what `levelPointed` says;
/// where the engine gives no level, a dash.
export function LevelMark({ level, raise, held = null, cellLevel = null }: {
  level: string | null;
  raise: number;
  held?: Held | null;
  cellLevel?: string | null;
}) {
  if (level === null) {
    return (
      <span className="mono muted" title={levelPointed(null, raise, held, cellLevel)}>
        {NO_LEVEL.shown}
      </span>
    );
  }
  const look = levelLook(level, raise);
  return (
    <span
      className="mono"
      style={{ color: `var(${look.colour})`, fontWeight: look.strong ? 'var(--weight-strong)' : undefined }}
      title={levelPointed(level, raise, held, cellLevel)}
    >
      {levelWords(level, raise)}
    </span>
  );
}

/// The colours of lines added and removed, as tokens' names: the green and the red a diff draws added and removed text
/// in (`console/diff.tsx`), as small text takes them.
export const LINES_LOOKS = { added: '--green-text', removed: '--red-text' } as const;

/// Lines added and removed, `+210 −40`, each in its colour; on pointing at them, what they count by its keys, with the
/// files where they are given.
export function LinesChanged({ added, removed, files }: { added: number; removed: number; files?: number }) {
  const keys: [string, string][] = [
    ...(files === undefined ? [] : [['files', String(files)] as [string, string]]),
    ['added', String(added)],
    ['removed', String(removed)],
  ];
  return (
    <span className="mono lines-changed" title={keysLine(keys)}>
      <span style={{ color: `var(${LINES_LOOKS.added})` }}>{linesAdded(added)}</span>{' '}
      <span style={{ color: `var(${LINES_LOOKS.removed})` }}>{linesRemoved(removed)}</span>
    </span>
  );
}

/// The legend of a view: each mark it draws, as the table draws it, with its name and, where one is given, how many
/// of it the view has, `way back (3)`; on one line, wrapping only where the view's line has no room for it. The marks
/// only this view draws, `own`, follow the marks it shares with others, after a divider.
export function Legend({ marks, own = [], counts = {}, label = MARK_SAMPLES.legend }: {
  marks: MarkKey[];
  own?: MarkKey[];
  counts?: Partial<Record<MarkKey, number>>;
  label?: string;
}) {
  const item = (key: MarkKey) => (
    <li key={key}>
      {MARKS[key].draw()} {MARKS[key].name}
      {counts[key] !== undefined && ` (${counts[key]})`}
    </li>
  );
  return (
    <ul className="legend" aria-label={label}>
      {marks.map(item)}
      {own.length > 0 && <li className="legend-divider" aria-hidden="true" />}
      {own.map(item)}
    </ul>
  );
}
