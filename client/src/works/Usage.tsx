// What a work used, as the engine works it out from the work's records (`UsagePage`), each thing by the keys the records
// keep it under, said plainly: what it took and the share read from the cache; where the time went, as one bar and as
// a line of time with a block for each round and each tool's call, each gap saying its own length; each model at the
// level and effort its rounds recorded; the cost by cell; each session of a line with why it began, a page at a time,
// and the context after each round; and how long each tool ran. The totals cover the work's whole life; the time and
// the context, of a work that never ends, its latest days, which the tab says. Every mark says what it is on pointing
// at it. It is the Usage of the item's window on the work's page, read from the engine as it is shown and again as a
// round of the work ends or what it spent changes.

import { type CSSProperties, type ReactNode, useEffect, useRef, useState } from 'react';

import { Attr, Fold, ListRow } from '../parts';
import {
  type SessionWhy,
  type UsageAsked,
  type UsagePage,
  type UsedRecent,
  type UsedRound,
  type UsedSession,
  type UsedStretch,
  type WorkPage,
  USAGE_MOST,
  USAGE_SESSIONS,
} from '../works-api';
import { Keys } from './Round';
import { useSource } from './source';
import {
  DOLLARS,
  type Key,
  PART_WORDS,
  USAGE_WORDS,
  clock,
  count,
  dollars,
  duration,
  keysLine,
  share,
  spentKeys,
  tokens,
} from './words';

const pct = (part: number, whole: number) => (whole > 0 ? (100 * part) / whole : 0);

/// How long rounds were under way together, said plainly.
const UNDER_WAY = USAGE_WORDS.underWay;

/// A round by its key: its cell, the time beside it saying which of the cell's it was.
const roundKeys = (r: UsedRound): Key[] => [['cell', r.cell]];

/// When a stretch began and ended, and how long it was.
const whenKeys = (s: UsedStretch): Key[] => [
  ['from', clock(s.start)],
  ['to', clock(s.end)],
  [UNDER_WAY, duration(s.end - s.start)],
];

/// What a stretch of the work's time was, on pointing at it: a round, a tool's call, or a gap, which says its length.
function spanTip(s: UsedStretch): string {
  if (s.round) {
    const took: Key[] = s.round.usdMicros === null ? [] : [[DOLLARS, dollars(s.round.usdMicros)]];
    return keysLine([...roundKeys(s.round), ...whenKeys(s), ...took]);
  }
  if (s.call) {
    return keysLine([['call', String(s.call.halt)], ['tool', s.call.tool], ...whenKeys(s)]);
  }
  return USAGE_WORDS.notRunningBetween(keysLine([['from', clock(s.start)], ['to', clock(s.end)], ['for', duration(s.end - s.start)]]));
}

/// The work's time over the span, a block for each stretch.
function Timeline({ spans, start, end }: { spans: UsedStretch[]; start: number; end: number }) {
  const whole = end - start;
  return (
    <div className="usage-timeline">
      <div className="us-track">
        {spans.map((s, i) => (
          <span
            key={i}
            className={`us-block us-${s.kind}`}
            title={spanTip(s)}
            style={{ left: `${pct(s.start - start, whole)}%`, width: `max(${pct(s.end - s.start, whole)}%, 2px)` }}
          />
        ))}
      </div>
      <div className="usage-axis muted small">
        <span>{clock(start)}</span>
        <span>{clock(end)}</span>
      </div>
    </div>
  );
}

/// How long models ran, the tools and the engine's acts, and how long nothing did, as one bar with its legend; the
/// tools and the engine's acts in one colour, as the line of time and the console's track draw them.
function TimeBar({ time }: { time: UsedRecent['time'] }) {
  const parts = [
    { kind: 'model', name: USAGE_WORDS.models, ms: time.model },
    { kind: 'tool', name: USAGE_WORDS.toolsAndEngine, ms: time.tool + time.engine },
    { kind: 'gap', name: USAGE_WORDS.notRunning, ms: time.notRunning },
  ].filter((p) => p.ms > 0);
  const whole = parts.reduce((n, p) => n + p.ms, 0);
  return (
    <>
      <div className="us-track usage-stack">
        {parts.map((p) => (
          <span
            key={p.name}
            className={`us-block us-${p.kind}`}
            title={`${p.name}: ${duration(p.ms)}`}
            style={{ width: `${pct(p.ms, whole)}%` }}
          />
        ))}
      </div>
      <ul className="legend" aria-label={USAGE_WORDS.legend}>
        {parts.map((p) => (
          <li key={p.name}>
            <span className={`usage-swatch us-${p.kind}`} aria-hidden="true" /> {p.name} {duration(p.ms)}
          </li>
        ))}
      </ul>
    </>
  );
}

/// Bars of a share of a whole, each with its name and its value, the longest the whole width.
function Bars({ rows }: { rows: { key: string; name: ReactNode; value: number; text: string; tip: string }[] }) {
  const most = Math.max(0, ...rows.map((r) => r.value));
  return (
    <ul>
      {rows.map((r) => (
        <ListRow key={r.key}>
          <span className="usage-bar-name">{r.name}</span>
          <span className="usage-bar" title={r.tip}>
            <span style={{ width: `${pct(r.value, most)}%` }} />
          </span>
          <span className="mono">{r.text}</span>
        </ListRow>
      ))}
    </ul>
  );
}

/// Why a session began, by the kind the records name and the values it carries; the line's first began with it.
function WhyKeys({ why }: { why: SessionWhy | null }) {
  if (why === null) return <span className="muted">{USAGE_WORDS.lineFirst}</span>;
  const keys: Key[] = [['why', why.kind]];
  if (why.kind === 'limit') keys.push(['context', count(why.context)], ['limit', count(why.limit)]);
  if (why.kind === 'model') keys.push(['was', why.was]);
  if (why.kind === 'changed' && why.context !== null) keys.push(['context', count(why.context)]);
  return <Keys keys={keys} />;
}

/// A session as the usage names it: its line, and its number among the line's as the records count them.
const sessionName = (s: { line: string; number: number }) => `${s.line} ${s.number}`;

/// The colours the flow's lines are told apart by in a chart, in the order the flow lists them (`--flow-line-*`).
const LINE_COLOURS = 5;

/// The colour of a line of the flow, by its place among the flow's lines; a line past the colours, or one the flow does
/// not list, takes the muted grey, its name beside it still saying which it is.
function lineColour(lines: readonly string[], line: string): string {
  const at = lines.indexOf(line);
  return at >= 0 && at < LINE_COLOURS ? `var(--flow-line-${at + 1})` : 'var(--muted)';
}

/// Each session's context after each of its rounds, a line for each session in the colour of the flow's line it is of,
/// labelled at its end with its name after a dash of that colour, a compaction marked by a larger point; each point says
/// its round and its context on pointing at it. Drawn in the pixels it is shown at, so that its words are the page's
/// size however wide it is; a name that would lie over one already placed goes down a line, and the chart grows to
/// hold it.
function ContextChart({ sessions, rounds, lines }: {
  sessions: UsedRecent['context'];
  rounds: number;
  lines: readonly string[];
}) {
  const box = useRef<SVGSVGElement>(null);
  const [W, setW] = useState(320);
  useEffect(() => {
    const el = box.current;
    if (el === null) return;
    // default: a chart not yet laid out, `clientWidth` 0, is drawn 320 wide until the observer gives its width.
    setW(el.clientWidth || 320);
    if (typeof ResizeObserver === 'undefined') return;
    // default: a chart not yet laid out, `clientWidth` 0, is drawn 320 wide until the observer gives its width.
    const watch = new ResizeObserver(() => setW(el.clientWidth || 320));
    watch.observe(el);
    return () => watch.disconnect();
  }, []);
  const points = sessions.flatMap((s) => s.points);
  if (points.length === 0) return <p className="muted small">{USAGE_WORDS.noContext}</p>;
  // What a character and a line of the chart's words take, and the dash before a name.
  const [H, top, bottom, char, line, dash, gap] = [120, 6, 6, 6.6, 13, 12, 6];
  const most = Math.max(...points.map((p) => p.context));
  // The scale at the left, its top the most context a round ended with and its foot none; the names at the right.
  const scale = [tokens(most), '0'];
  const left = gap + Math.max(...scale.map((t) => t.length)) * char + gap;
  const right = 12 + dash + Math.max(...sessions.map((s) => sessionName(s).length)) * char;
  const x = (at: number) => left + ((W - left - right) * at) / Math.max(rounds - 1, 1);
  const y = (context: number) => top + (H - top - bottom) * (1 - context / most);
  // Each name at the end of its line; one that would lie over a name placed before it goes down a line at a time.
  const placed: { name: string; colour: string; x: number; y: number; width: number }[] = [];
  for (const s of sessions) {
    const last = s.points[s.points.length - 1];
    if (last === undefined) continue;
    const name = sessionName(s);
    const at = { name, colour: lineColour(lines, s.line), x: x(last.at) + 6, y: y(last.context) + 4, width: dash + name.length * char };
    while (placed.some((p) => at.x < p.x + p.width && p.x < at.x + at.width && Math.abs(at.y - p.y) < line)) at.y += line;
    placed.push(at);
  }
  const height = Math.max(H, ...placed.map((p) => p.y + bottom));
  return (
    <svg ref={box} className="usage-chart" viewBox={`0 0 ${W} ${height}`} role="img" aria-label={USAGE_WORDS.contextChart}>
      <line className="usage-grid" x1={left} x2={W - right} y1={y(most)} y2={y(most)} />
      <line className="usage-grid" x1={left} x2={W - right} y1={y(0)} y2={y(0)} />
      <text className="usage-chart-text" x={left - gap} y={y(most) + 4} textAnchor="end">
        {scale[0]}
      </text>
      <text className="usage-chart-text" x={left - gap} y={y(0) + 4} textAnchor="end">
        {scale[1]}
      </text>
      {sessions.map((s) => (
        <g key={sessionName(s)} style={{ '--usage-line': lineColour(lines, s.line) } as CSSProperties}>
          {s.points.length > 1 && (
            <polyline className="usage-line" points={s.points.map((p) => `${x(p.at)},${y(p.context)}`).join(' ')} />
          )}
          {s.points.map((p) => (
            <circle key={p.at} className="usage-point" cx={x(p.at)} cy={y(p.context)} r={p.compacted ? 4 : 2.5}>
              <title>
                {keysLine([
                  ...roundKeys(p.round),
                  ['line', s.line],
                  ['session', String(s.number)],
                  ['context_tokens', count(p.context)],
                  ...(p.compacted ? ([['compactions', String(p.round.compactions)]] as Key[]) : []),
                ])}
              </title>
            </circle>
          ))}
        </g>
      ))}
      {placed.map((p) => (
        <g key={p.name}>
          <line className="usage-key" x1={p.x} x2={p.x + dash - 4} y1={p.y - 4} y2={p.y - 4} style={{ stroke: p.colour }} />
          <text className="usage-chart-text" x={p.x + dash} y={p.y}>
            {p.name}
          </text>
        </g>
      ))}
    </svg>
  );
}

/// What the tab holds of a work's usage: the latest page, read again as the work changes; the sessions held, newest
/// first, the latest page's and those read before them at a press; and how many sessions come before those held.
interface UsageHeld {
  work: number;
  page: UsagePage;
  sessions: UsedSession[];
  earlier: number;
}

/// The latest page the tab reads of the work's usage: as many sessions as it holds of the work, a page's at least and
/// at most the most a page holds, so that the sessions read at a press stay as the work goes on.
function latestAsked(held: UsageHeld | null, work: number): UsageAsked {
  if (held === null || held.work !== work) return { count: USAGE_SESSIONS };
  return { count: Math.min(USAGE_MOST, Math.max(USAGE_SESSIONS, held.sessions.length)) };
}

/// What the tab holds once a page read so is taken: the latest page replaces what was held of the latest sessions, and
/// the sessions held before those it reaches, which presses read, stay under them; a page of the sessions before those
/// held, which a press asks for, is added under them where it was asked before those held now, and is dropped where
/// what was held was replaced while it was read.
function tookUsage(held: UsageHeld | null, work: number, page: UsagePage, asked: UsageAsked): UsageHeld | null {
  if (asked.before === undefined) {
    const latest = { work, page, sessions: page.sessions, earlier: page.earlier };
    // The sessions are placed by how many come before each, the oldest held having `held.earlier` before it: the engine
    // places each round in the line of the version of the flow it ran on, so that a later version numbers none of them
    // again. Where more came than the latest page reaches, those held are let go rather than drawn with a gap above them.
    if (held === null || held.work !== work || page.earlier > held.earlier + held.sessions.length) return latest;
    const before = Math.max(0, page.earlier - held.earlier);
    const kept = held.sessions.slice(held.sessions.length - before);
    return { work, page, sessions: [...page.sessions, ...kept], earlier: Math.min(page.earlier, held.earlier) };
  }
  if (held === null || held.work !== work || held.earlier !== asked.before) return held;
  return { ...held, sessions: [...held.sessions, ...page.sessions], earlier: page.earlier };
}

/// Why a read was refused, in its own words.
const why = (e: unknown): string => (e instanceof Error ? e.message : String(e));

const DAY_MS = 24 * 60 * 60 * 1000;

/// What the work of this page used, read from the engine as the tab opens and again as a round of the work ends or what
/// it spent changes, the sessions before those held a press away.
export function UsageTab({ page }: { page: WorkPage }) {
  const work = page.summary.number;
  const { rounds: ended, usdMicros: spent } = page.summary.spent;
  const source = useSource();
  const [held, setHeld] = useState<UsageHeld | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const heldNow = useRef(held);
  useEffect(() => {
    heldNow.current = held;
  });
  // Reads the page asked for and takes it into what is held.
  const read = (asked: UsageAsked, alive: () => boolean) => {
    const reading: Promise<UsagePage> =
      source.loadUsage === undefined ? Promise.reject(new Error(USAGE_WORDS.unsourced)) : source.loadUsage(work, asked);
    // default: the failure of the read is said at the top of the tab, and what is held stays as it was.
    return reading.then(
      (got) => {
        if (!alive()) return;
        setHeld((was) => tookUsage(was, work, got, asked));
        setFailed(null);
      },
      (e: unknown) => alive() && setFailed(why(e)),
    );
  };
  const readNow = useRef(read);
  useEffect(() => {
    readNow.current = read;
  });
  useEffect(() => {
    let alive = true;
    void readNow.current(latestAsked(heldNow.current, work), () => alive);
    return () => {
      alive = false;
    };
  }, [work, ended, spent]);
  const failedLine = failed === null ? null : <p className="failed small">{USAGE_WORDS.unreadable(failed)}</p>;
  if (held === null || held.work !== work) {
    return failed === null ? <p className="muted small">{USAGE_WORDS.reading}</p> : failedLine;
  }
  const u = held.page;
  if (u.rounds === 0) {
    return (
      <>
        {failedLine}
        <p className="muted">{USAGE_WORDS.noRound}</p>
      </>
    );
  }
  const whole: Key[] = [
    ['rounds', String(u.rounds)],
    [USAGE_WORDS.agentRounds, String(u.agentRounds)],
    ['sent_back', String(u.sentBack)],
    ['compactions', String(u.compactions)],
    [USAGE_WORDS.firstToLast, duration(u.end - u.start)],
    [UNDER_WAY, duration(u.underWay)],
  ];
  const since = u.recent.since;
  const days = since === null ? null : Math.round((u.recent.end - since) / DAY_MS);
  const earlier = held.earlier;
  return (
    <>
      {failedLine}
      <div className="usage-totals">
        <Keys keys={spentKeys(u.spent)} />
        <Keys keys={whole} />
        {u.pinged.rounds > 0 && <Keys keys={[[USAGE_WORDS.pings, String(u.pinged.rounds)], ...spentKeys(u.pinged)]} />}
        {u.forked.rounds > 0 && <Keys keys={[['forks', String(u.forked.rounds)], ...spentKeys(u.forked)]} />}
      </div>
      <Fold title={USAGE_WORDS.whereTime}>
        {since !== null && days !== null && (
          <p className="muted small">{USAGE_WORDS.span(days, clock(since), clock(u.recent.end))}</p>
        )}
        <TimeBar time={u.recent.time} />
        <Timeline spans={u.recent.stretches} start={u.recent.start} end={u.recent.end} />
      </Fold>
      <Fold title={USAGE_WORDS.models} count={u.models.length}>
        <ul>
          {u.models.map((m) => (
            // default: a model with no effort has none in the key of its row.
            <ListRow key={m.ran === null ? '' : `${m.ran.model} ${m.ran.level} ${m.ran.effort ?? ''}`}>
              {m.ran === null ? (
                <span className="muted">{USAGE_WORDS.notRecorded}</span>
              ) : (
                <>
                  <Attr name="model" value={m.ran.model} />
                  <Attr name="level" value={m.ran.level} />
                  {m.ran.effort !== null && <Attr name="effort" value={m.ran.effort} />}
                </>
              )}
              <span className="row-note small">
                <Keys
                  keys={[
                    ['rounds', String(m.spent.rounds)],
                    [UNDER_WAY, duration(m.spent.workingMs)],
                    ...spentKeys(m.spent),
                  ]}
                />
              </span>
            </ListRow>
          ))}
        </ul>
      </Fold>
      <Fold title={USAGE_WORDS.whereCost} count={u.cells.length}>
        <Bars
          rows={u.cells.map((c) => {
            // default: a cell the outline lacks has no title.
            const title = page.outline.cells.find((x) => x.id === c.cell)?.title ?? null;
            return {
              key: c.cell,
              name: (
                <>
                  <span className="mono">{c.cell}</span>
                  {title !== null && title !== c.cell && <span className="muted"> {title}</span>}
                </>
              ),
              value: c.usdMicros,
              text: dollars(c.usdMicros),
              tip: keysLine([
                ['cell', c.cell],
                [DOLLARS, dollars(c.usdMicros)],
                [USAGE_WORDS.shareOfCost, share(c.usdMicros, u.spent.usdMicros)],
                ['rounds', String(c.rounds)],
              ]),
            };
          })}
        />
      </Fold>
      <Fold title={USAGE_WORDS.sessions} count={u.sessionCount}>
        <ul>
          {held.sessions.map((s) => (
            <ListRow key={sessionName(s)}>
              <Attr name="line" value={s.line} />
              <Attr name="session" value={s.number} />
              <WhyKeys why={s.why} />
              <span className="row-note small">
                <Keys
                  keys={[
                    ['rounds', String(s.spent.rounds)],
                    [UNDER_WAY, duration(s.spent.workingMs)],
                    ['context_tokens', s.context === null ? '–' : count(s.context)],
                    ['compactions', String(s.compactions)],
                    ...spentKeys(s.spent),
                  ]}
                />
              </span>
            </ListRow>
          ))}
        </ul>
        {earlier > 0 && (
          <button
            type="button"
            className="link small cw-earlier-rows"
            onClick={() => void read({ before: earlier, count: USAGE_SESSIONS }, () => true)}
          >
            {PART_WORDS.earlier(Math.min(USAGE_SESSIONS, earlier))}
          </button>
        )}
        <p className="usage-sub">{days === null ? USAGE_WORDS.context : USAGE_WORDS.contextOf(days)}</p>
        <ContextChart
          sessions={u.recent.context}
          rounds={u.recent.rounds}
          lines={page.outline.lines.map((l) => l.name)}
        />
      </Fold>
      {u.tools.length > 0 && (
        <Fold title={USAGE_WORDS.tools} count={u.tools.length}>
          <Bars
            rows={u.tools.map((t) => ({
              key: t.name,
              name: <span className="mono">{t.name}</span>,
              value: t.ms,
              text: duration(t.ms),
              tip: keysLine([
                ['tool', t.name],
                [UNDER_WAY, duration(t.ms)],
                ['calls', String(t.calls)],
              ]),
            }))}
          />
        </Fold>
      )}
    </>
  );
}
