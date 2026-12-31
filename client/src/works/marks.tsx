// The marks of the works page: the strip of a work's cells, one mark per cell of its flow, each standing as its run
// does, and the marks its legend lists; the line of what a work does now, a dot in its tone and its words, the dot
// alone as the sign of a state, and how long a work has waited for the calls of tools, kept current; a line of pieces
// of words; and a part that opens a content, or anything read, only when the owner asks for it, with the read it makes
// once it is wanted.

import { type ReactNode, useEffect, useRef, useState } from 'react';

import { ItemLink } from '../itemNumbers';
import { type MarkKey, StateMark, markName } from '../marks';
import type { CellNow, Summary } from '../works-api';
import { type RunState, cellRunState, stripStyle } from './state-marks';
import {
  type Part,
  PARTS_WORDS,
  READ_WORDS,
  type Tone,
  callsTook,
  callsWaited,
  nowTone,
  mqWords,
  nowWords,
  pausedUnder,
  pausedWords,
  stateOf,
  stateWords,
  LEADS,
  LEADS_MARK,
  stoppedAt,
  waitsItsTurn,
} from './words';

/// A line of pieces, each name or value in monospace, a link out of the page opened beside it, and an item a link to it
/// in the console.
export function Parts({ parts }: { parts: Part[] }) {
  return (
    <>
      {parts.map((p, i) =>
        typeof p === 'string' ? (
          p
        ) : 'name' in p ? (
          <span key={i} className="mono">
            {p.name}
          </span>
        ) : 'item' in p ? (
          <ItemLink key={i} item={p.item} />
        ) : (
          <a key={i} className="link" href={p.href} target="_blank" rel="noreferrer">
            {p.link}
          </a>
        ),
      )}
    </>
  );
}

/// The time now, kept current each second while `on`: how long a work has waited for the calls of tools, or a run has
/// been under way, is said where it is shown, and would otherwise stand still until something else changed.
export function useNow(on: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!on) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [on]);
  return now;
}

/// How long a work has waited for the calls of tools it waits for, kept current; nothing where it waits for none, or
/// the engine does not say when they were made.
export function CallsTook({ work }: { work: Pick<Summary, 'now' | 'cells'> }) {
  const calls = callsWaited(work);
  const now = useNow(calls.length > 0);
  const took = callsTook(calls, now);
  return took === null ? null : <span className="muted">{took}</span>;
}

/// What a cell's mark says on the pointer's tip, the cell standing as `state`: `plan: handed in, 2 runs finished`.
export function cellNowWords(c: CellNow, state: RunState): string {
  return READ_WORDS.cellNow(c.cell, markName(state), c.finished);
}

/// One mark per cell of a work's flow, in the order of the walk, each as its run stands in the work (`cellRunState`):
/// the cell the work is stopped at as stopped, the cell of a work that waits its turn as queued.
export function Strip({ work }: { work: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'> }) {
  const stopped = stoppedAt(work);
  const queued = waitsItsTurn(work);
  const cells = work.cells.map((c) => ({ c, state: cellRunState(c.state, c.cell === stopped, queued) }));
  return (
    <span
      className="strip"
      style={stripStyle()}
      role="img"
      aria-label={cells.map(({ c, state }) => cellNowWords(c, state)).join('; ')}
    >
      {cells.map(({ c, state }) => (
        <StateMark key={c.cell} state={state} title={cellNowWords(c, state)} />
      ))}
    </span>
  );
}

/// The marks the strip draws, in the order its legend lists them (`Legend` in marks.tsx).
export const STRIP_MARKS: MarkKey[] = [
  'handedIn',
  'running',
  'waiting',
  'queued',
  'atRest',
  'failed',
  'again',
  'notYet',
  'skipped',
  'notRun',
  'stopped',
];

/// Whether a person's pause of a work is to be said beside its state in the head: wherever it holds the work and the
/// state says something else, a round still under way or whatever it waits for, what waits on the owner among it, so
/// that the head says each thing that holds it ([`pausedUnder`]). A pause's own states, Paused and Not started, say it
/// themselves, as does the engine's pause, as what waits on the owner; a work that has ended is held by no pause. The
/// work's title, which holds no state of its own beside its word, says who paused a work not started too.
export function pauseDiffers(work: Pick<Summary, 'state' | 'now' | 'cells' | 'waits' | 'paused'>): boolean {
  return pausedUnder(work) && stateOf(work).which !== 'notStarted';
}

/// What a work does now: a dot in its tone, its state's words, the state's word first, from the one catalogue, with how
/// long it has waited for the calls of tools it waits for, kept current, and why, but where it stands in a column of
/// states, which holds the state alone (principle a-column-holds-what-is-alike); and its pause where the state says
/// something else.
export function NowLine({ work, why = true }: {
  work: Pick<Summary, 'item' | 'state' | 'now' | 'cells' | 'waits' | 'paused' | 'pausedBy' | 'leads' | 'mq' | 'number'>;
  why?: boolean;
}) {
  const now = useNow(callsWaited(work).length > 0);
  const words = work.mq === undefined ? (why ? nowWords(work, now) : stateWords(work, now)) : mqWords(work.mq, work.number);
  return (
    <span className={`now now-${nowTone(work)}`} title={words}>
      <span className="now-dot" aria-hidden="true" />
      <span className="now-words">{words}</span>
      {pauseDiffers(work) && <span className="now-paused">{pausedWords(work.pausedBy)}</span>}
      {work.leads === true && <span className="now-first" title={LEADS}>{LEADS_MARK}</span>}
    </span>
  );
}

/// The dot of a work's state alone, in the tone its state line's dot takes (`NowLine`), as the sign of a state.
export function StateDot({ tone }: { tone: Tone }) {
  return (
    <span className={`now now-${tone}`} aria-hidden="true">
      <span className="now-dot" />
    </span>
  );
}

/// A content as it is, preformatted.
export function Content({ text }: { text: string }) {
  return <pre className="content">{text === '' ? <span className="muted">{READ_WORDS.empty}</span> : text}</pre>;
}

/// What was read: its value, or why it could not be read.
export type Got<T> = { value: T } | { failed: string };

/// What `load` reads once it is `wanted`: none until then and while it is read, then what it read or why it could
/// not. What was read is kept while `of` stays the same, and read again, when next wanted, once it changes: what was
/// read of a round under way is not what it is once the round has ended.
export function useWanted<T>(wanted: boolean, load: () => Promise<T>, of: unknown = null): Got<T> | null {
  const [content, setContent] = useState<{ of: unknown; got: Got<T> } | null>(null);
  const latest = useRef(load);
  const asked = useRef<{ of: unknown } | null>(null);
  useEffect(() => {
    latest.current = load;
  });
  const got = content !== null && Object.is(content.of, of) ? content.got : null;
  const asking = wanted && got === null;
  useEffect(() => {
    if (!asking || (asked.current !== null && Object.is(asked.current.of, of))) return;
    const ask = { of };
    asked.current = ask;
    // default: a failed read is kept as `failed` and said as `It could not be read`.
    latest.current().then(
      (value) => {
        if (asked.current === ask) setContent({ of, got: { value } });
      },
      (e: unknown) => {
        if (asked.current === ask) setContent({ of, got: { failed: e instanceof Error ? e.message : String(e) } });
      },
    );
  }, [asking, of]);
  return got;
}

/// What was read, as `show` draws it; until it is, that it is being read; or why it could not be.
export function Loaded<T>({ got, show }: { got: Got<T> | null; show: (value: T) => ReactNode }) {
  if (got === null) return <p className="muted small">{READ_WORDS.reading}</p>;
  if ('failed' in got) return <p className="small failed">{READ_WORDS.couldNotBeRead(got.failed)}</p>;
  return <>{show(got.value)}</>;
}

/// What the owner opens: read when first opened (`useWanted`), then shown as `show` draws it.
export function Unfold<T>({ label, load, show, of = null }: {
  label: ReactNode;
  load: () => Promise<T>;
  show: (value: T) => ReactNode;
  of?: unknown;
}) {
  const [open, setOpen] = useState(false);
  const got = useWanted(open, load, of);
  return (
    <div className="opener">
      <button type="button" className="link" aria-expanded={open} onClick={() => setOpen(!open)}>
        {PARTS_WORDS.hideOrShow(open)} {label}
      </button>
      {open && <Loaded got={got} show={show} />}
    </div>
  );
}

/// A content the owner opens: read when first opened, then shown as it is, preformatted.
export function Opener({ label, load }: { label: ReactNode; load: () => Promise<string> }) {
  return <Unfold label={label} load={load} show={(text) => <Content text={text} />} />;
}
