// Where a work's time went, as the item window draws it: one block for each stretch of a model or of the tools, and one
// for each stretch no round ran between them in the colour of what the work waited for, from the first time the owner
// let the work on, or its first round where that came first, to its last round, on a muted ground; of a work that never
// ends, its latest seven days. The bar is the engine's (`Summary.bar`), and the page works none out of its own.

import type { CSSProperties } from 'react';

import type { BarLot } from '../works-api';
import { failureWords, LOT_WORDS, obstacleWords, STATE } from '../works/words';

/// What a stretch of a work's time was: a model at work, the tools running, or no round running while the work waited
/// for the owner, was paused, waited for the items its item depends on, waited for its project's turn to check and
/// merge, or for anything else; or no round running while what the work waited for is not known, its flow's version
/// not having been kept.
export type TrackKind = 'model' | 'tool' | 'owner' | 'paused' | 'items' | 'turn' | 'gap' | 'unknown';

/// A wait on the outside, which the engine lifts by itself, by what held back the work: the agents' account's usage
/// limit, no network, the agents' service not serving, GitHub's limit on its requests, a fault of GitHub's own, no
/// machine of the project's CI taking the run.
export type OutsideKind = 'usage-limit' | 'offline' | 'unavailable' | 'host-limit' | 'host-fault' | 'no-runner';

/// What a block of a track may be: any of the kinds the legend lists, a wait for a slot and each wait on the outside,
/// which are drawn as the turn is, in the yellow of waiting its turn, and say what they are only on pointing at them, so
/// that they have no entry of their own in the legend.
export type BarKind = TrackKind | 'slot' | OutsideKind;

/// Every kind a track draws a colour for, in the order its legend lists them.
export const TRACK_KINDS: TrackKind[] = ['model', 'tool', 'owner', 'paused', 'items', 'turn', 'gap', 'unknown'];

/// One stretch of a track, from `left` for `width`, both in percent of the track.
export type TrackSpan = {
  key: string;
  kind: BarKind;
  left: number;
  width: number;
  /// The lots the work was in over the cells of the block, where it was in any: said on pointing at the block.
  lots?: BarLot[];
};

/// The kind of each character of the engine's bar (`Summary.bar`).
export const BAR_KINDS: Record<string, BarKind> = {
  m: 'model',
  t: 'tool',
  o: 'owner',
  p: 'paused',
  w: 'items',
  q: 'turn',
  s: 'slot',
  l: 'usage-limit',
  n: 'offline',
  u: 'unavailable',
  g: 'host-limit',
  f: 'host-fault',
  r: 'no-runner',
  '.': 'gap',
  '?': 'unknown',
};

/// What each kind of stretch is, said on pointing at it: where nothing ran, the state the work stood in, in the words
/// every view names a state by.
export const TRACK_WORDS: Record<BarKind, string> = {
  model: 'A model ran',
  tool: "The tools or the engine's acts ran",
  owner: STATE.owner,
  paused: STATE.paused,
  items: STATE.items,
  turn: STATE.turn,
  slot: 'Waiting for a slot: the engine would have begun a round, and every slot was taken',
  'usage-limit': `Waiting on the outside: ${failureWords('usageLimit')}`,
  offline: `Waiting on the outside: ${failureWords('offline')}`,
  unavailable: `Waiting on the outside: ${failureWords('unavailable')}`,
  'host-limit': `Waiting on the outside: ${obstacleWords('limit')}`,
  'host-fault': `Waiting on the outside: ${obstacleWords('fault')}`,
  'no-runner': `Waiting on the outside: ${obstacleWords('noRunner')}`,
  gap: 'Nothing ran',
  unknown: 'Nothing ran; what the work waited for is not known, the version of the flow it ran on not having been kept',
};

const pct = (part: number, whole: number) => (whole > 0 ? (part / whole) * 100 : 0);

/// One block of a track, in the colour of what it was, saying what it is on pointing at it, and then `note` where one is
/// given: the track draws it where the time was, and the legend draws it as a sample of the colour.
export function TrackBlock({
  kind,
  style,
  note,
  lots,
}: {
  kind: BarKind;
  style?: CSSProperties;
  note?: string;
  lots?: BarLot[];
}) {
  // default: a block that lay in no lot says no lot.
  const said = [TRACK_WORDS[kind], ...(note === undefined ? [] : [note]), ...(lots ?? []).map(LOT_WORDS.onBar)];
  return <span className={`us-block us-${kind}`} title={said.join('\n')} style={style} />;
}

/// A work's time laid out from its first round's start to its last round's end, each block at least two pixels wide,
/// each saying what it is on pointing at it, and `note` besides where it is given, as where the track lays out only a
/// work's latest days: the blocks cover the track, so each says it, as does the track's bare end.
export function TimeTrack({ spans, note }: { spans: TrackSpan[]; note?: string }) {
  return (
    <div className="us-track" title={note}>
      {spans.map((s) => (
        <TrackBlock
          key={s.key}
          kind={s.kind}
          note={note}
          lots={s.lots}
          style={{ left: `${s.left}%`, width: `max(${s.width}%, 2px)` }}
        />
      ))}
    </div>
  );
}

/// The stretches of a track from the bar the engine lays a work's time out in (`Summary.bar`): one character for each
/// cell of equal width, `m` where a model worked, `t` where the tools did, and where neither did what the work waited
/// for, `o` the owner, `p` a pause, `w` the items it depends on, `q` its project's turn to check and merge, `s` a slot,
/// `l` the account's usage limit, `n` no network, `u` the agents' service not serving, `g` GitHub's limit, `f` a fault of
/// GitHub's, `r` no machine to run the project's CI, `.` anything else, `?` not known. A run of the same character is
/// one block; the bar begins where the work's time does, so that its first cells are what the work waited for before its
/// first round, and ends where its last round does: the end after the last block that is not `.` is left bare. Each block
/// holds the lots whose cells reach its own (`lots`, the engine's `bar_lots`).
export function barSpans(bar: string, lots: BarLot[] = []): TrackSpan[] {
  const cells = [...bar];
  const last = cells.length - 1 - [...cells].reverse().findIndex((c) => c !== '.');
  if (last >= cells.length) return [];
  const spans: TrackSpan[] = [];
  for (let i = 0; i <= last; ) {
    let j = i;
    while (j < last && cells[j + 1] === cells[i]) j++;
    const kind = BAR_KINDS[cells[i]];
    if (kind !== undefined) {
      // The lots whose cells reach the block's, from the earliest.
      const lay = lots.filter((lot) => lot.from <= j && lot.to >= i);
      spans.push({
        key: String(i),
        kind,
        left: pct(i, cells.length),
        width: pct(j - i + 1, cells.length),
        ...(lay.length > 0 ? { lots: lay } : {}),
      });
    }
    i = j + 1;
  }
  return spans;
}
