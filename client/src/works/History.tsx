// A work's history, drawn as the flow's matrix is: the cells of the version of its flow the work runs on across, as its
// outline has them (`outline.ts`), each head the matrix's own; down the side the runs, one to a row in the order they happened, the oldest at the top. At the
// left of a row, what woke its run, named as the matrix names its rows, with the owner's sign, the outside's or the
// tool's mark (`placing.ts`). Under the cells, an arrow from the middle of the column of the cell whose run wrote what
// woke it to the run's own column, drawn as the matrix draws its ways back and in red where it runs back, a send-back,
// to an earlier cell, and in the run's column its mark, how it ended or stands, alone. At the right, how long the run
// took, or has been under way while it is open, in the colour a console card gives a work's age, and when it began on
// pointing at it; then what its latest round ran on, as the records of its try kept it: the level, in the look a level
// has, the reasoning effort and the model, none of a run of the engine's own cell. A run whose rounds ran on more than
// one says them all in the step's window. Where the work was paused, let on
// again, cancelled or reopened, a row half as high lies between the runs it fell between: a dashed line in the accent
// across the cells, and at the right what was done, and when on pointing at it. The table keeps its whole width under
// the window over its right, as the flow's chart does, and the frame scrolls on past what the window covers. The chart opens scrolled to its end, the newest step, and follows new
// steps while the owner is at the end. The chart draws the parts of the history read: at first the latest 50 runs, and
// above them, while runs came before, a row that says how many and reads the 50 before at a press, putting their rows
// above with what was in view left where it stood (`history-parts.ts`).

import { type CSSProperties, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';

import type { Cell } from '../api';
import { BandTitle, CellHead, LineLine, RowArrow, WIDTHS, WordsHead, useWheel } from '../Chart';
import { matrix } from '../matrix';
import { LevelMark, MARKS, type MarkKey, SentBackMark, markName } from '../marks';
import { age } from '../console/items';
import { Arrow, Edge } from '../parts';
import { WIDTH_KEYS, useKeptWidth, useKeptWidths } from '../sizes';
import type { WorkPage } from '../works-api';
import { versionFlow } from './outline';
import { PART_RUNS } from './history-parts';
import { type HistoryRow, type Named } from './placing';
import type { EarlierRuns } from './source';
import { colourOf } from './state-marks';
import { useNow } from './marks';
import { EARLIER_RUNS_WORDS, HISTORY_WORDS, NOT_KEPT, duration, fullTime, isOpen, partsText, ranLast, runTook } from './words';

/// The marks the history draws, in the order its legend lists them (`Legend` in marks.tsx): the arrow from a write to
/// the run it woke and the way back; the signs of who wrote what woke a run, and a tool's mark; how a run
/// ended, then how an open one stands; and how many times what a run handed in was sent back.
export const HISTORY_MARKS: MarkKey[] = [
  'wakes',
  'sentBackWay',
  'sentBack',
  'people',
  'outside',
  'tools',
  'handedIn',
  'running',
  'waiting',
  'atRest',
  'failed',
  'again',
  'stopped',
];

/// The width of a cell's column at first, which holds one mark and the arrows through it, and the least it is dragged
/// to.
const CELLS = { first: 36, min: 28 };

/// The least width of the column at the right, which holds how long each run took and what it ran on.
const FACTS_MIN = 360;

/// The heads of what the column at the right holds, in the order its rows give them.
const FACTS = HISTORY_WORDS.facts;

/// The width of the column of names at first, and the least and most it is dragged to.
const NAMES = { first: 240, min: WIDTHS.namesMin, max: WIDTHS.namesMax };

/// How far a run's mark reaches from its middle, in the units of a glyph's box: half its side (`--space-8`) where the
/// box is `--chart-mark` wide in 24 units.
const RUN_REACH = 6;

/// What a name's mark says on pointing at it: who wrote it or acted.
const WHO: Record<NonNullable<Named['mark']>, string | undefined> = {
  people: undefined,
  outside: HISTORY_WORDS.theOutside,
  tools: undefined,
};

/// How the arrow of a run's row runs through a cell's column: out of the writer's column's middle, through, or into the
/// run's mark, along the side it comes from; and whether it is a way back, to an earlier cell.
function lineAt(row: HistoryRow, column: number): { left: boolean; right: boolean; back: boolean } | null {
  if (row.run === null || row.from === null) return null;
  const [low, high] = [Math.min(row.from.column, row.run.column), Math.max(row.from.column, row.run.column)];
  if (column < low || column > high) return null;
  return { left: column > low, right: column < high, back: row.from.column > row.run.column };
}

export function HistoryChart({ page, rows, chosen, onChoose, covered, more = null }: {
  page: WorkPage;
  rows: HistoryRow[];
  /// The runs before those drawn, and the read of the part before them; none where none came before.
  more?: EarlierRuns | null;
  /// The place of the step chosen in the order of what happened to the work; none where nothing is.
  chosen: number | null;
  onChoose: (step: number | null) => void;
  /// How much of the frame's right the window over it covers, in pixels; none while it is away.
  covered: number;
}) {
  // The version of its flow the work runs on, as its outline has it, whatever flow the engine reads now.
  const flow = useMemo(() => versionFlow(page), [page]);
  const cells = flow.cells;
  const frame = useRef<HTMLDivElement>(null);
  const [lead, setLead] = useKeptWidth(WIDTH_KEYS.historyNames, NAMES.min, NAMES.max);
  const [widths, setWidth] = useKeptWidths(WIDTH_KEYS.historyCells, CELLS.min, WIDTHS.cellMax);
  const [pointed, setPointed] = useState<number | null>(null);
  // The version's lines, each the matrix's own row of it, under their title and the cells' heads.
  const lines = useMemo(() => matrix(flow).lines, [flow]);
  // The version's groups, whose names a step's row writes with the word `group` after them.
  const groups = useMemo(() => new Set(flow.groups.map((g) => g.name)), [flow]);
  // How long an open run has been under way counts on each second while one is.
  const now = useNow(rows.some((r) => r.step.kind === 'run' && isOpen(r.step)));
  useWheel(frame);
  // default: `lead` is an optional prop: the first column has the first width where none is given.
  const leadWidth = lead ?? NAMES.first;
  // default: a column the owner has not widened keeps its first width.
  const widthOf = (id: string) => widths[id] ?? CELLS.first;
  const taken = cells.reduce((sum, cell) => sum + widthOf(cell.id), leadWidth);
  // Under the window the table keeps its whole width, as the flow's chart does (styles/chart.css).
  const size = { width: 'calc(100% + var(--window-covers, 0px))', minWidth: taken + FACTS_MIN };
  const unpoint = () => setPointed(null);

  // The chart opens at its end, the newest step; it follows new steps while the owner is at the end, and stays where
  // the owner scrolled to otherwise: where rows of an earlier part are put above, what was in view stays where it stood,
  // as far from the chart's end as it was.
  const atEnd = useRef(true);
  const fromEnd = useRef(0);
  // Rows that came with the latest row the same came above it: those of an earlier part.
  // default: a chart with no rows has no last one.
  const last = rows.at(-1)?.key ?? null;
  const was = useRef({ last, count: rows.length });
  useLayoutEffect(() => {
    const el = frame.current;
    const above = was.current.last === last && rows.length > was.current.count;
    was.current = { last, count: rows.length };
    if (!el) return;
    if (atEnd.current) el.scrollTop = el.scrollHeight;
    else if (above) el.scrollTop = el.scrollHeight - fromEnd.current;
  }, [rows.length, last]);
  const scrolled = () => {
    const el = frame.current;
    if (!el) return;
    atEnd.current = el.scrollTop + el.clientHeight >= el.scrollHeight - 4;
    fromEnd.current = el.scrollHeight - el.scrollTop;
  };
  // The step chosen, here, from the address or in the window, is brought into view.
  useEffect(() => {
    if (chosen === null) return;
    frame.current?.querySelector(`[data-key="step:${chosen}"]`)?.scrollIntoView({ block: 'nearest' });
  }, [chosen]);

  return (
    <div
      className="frame"
      ref={frame}
      onScroll={scrolled}
      onMouseLeave={unpoint}
      style={covered > 0 ? ({ '--window-covers': `${covered}px` } as CSSProperties) : undefined}
    >
      {!page.outline.kept && <p className="message muted">{NOT_KEPT}</p>}
      <table className="matrix flow history" style={size as CSSProperties}>
        <colgroup>
          <col style={{ width: leadWidth }} />
          {cells.map((cell) => (
            <col key={cell.id} style={{ width: widthOf(cell.id) }} />
          ))}
          <col />
        </colgroup>
        <thead>
          <tr>
            <th className="lead corner" scope="col" aria-label={HISTORY_WORDS.cornerLabel} onMouseEnter={unpoint}>
              <span className="label corner-cells">
                {HISTORY_WORDS.cells} <Arrow to="right" />
              </span>
              <Edge
                side="right"
                label={HISTORY_WORDS.dragNames}
                start={() => leadWidth}
                onDrag={setLead}
                onReset={() => setLead(null)}
              />
            </th>
            {cells.map((cell, c) => (
              <CellHead
                key={cell.id}
                cell={cell}
                chosen={false}
                pointed={pointed === c}
                onPoint={() => setPointed(c)}
                onUnpoint={unpoint}
                width={widthOf(cell.id)}
                onWidth={(w) => setWidth(cell.id, w)}
              />
            ))}
            <WordsHead
              // default: no column pointed at has no head words.
              about={pointed !== null ? (cells[pointed] ?? null) : null}
              saying={null}
              onPoint={unpoint}
              label={
                <span className="run-facts">
                  {FACTS.map((f) => (
                    <span key={f}>{f}</span>
                  ))}
                </span>
              }
            />
          </tr>
          {lines.length > 0 && <BandTitle kind="lines" span={cells.length + 1} />}
          {lines.map((row) => (
            <LineLine
              key={row.name}
              row={row}
              chosen={false}
              onChoose={() => undefined}
              cells={cells}
              chosenCell={null}
              saying={null}
              pointed={pointed}
              onPoint={setPointed}
            />
          ))}
        </thead>
        <tbody>
          {more !== null && <EarlierRow more={more} span={cells.length + 1} />}
          {rows.map((row) =>
            row.divider !== null ? (
              <DividerRow key={row.key} row={row} span={cells.length} />
            ) : (
              <StepRow
                key={row.key}
                row={row}
                cells={cells}
                groups={groups}
                chosen={chosen === row.at}
                pointed={pointed}
                onChoose={() => onChoose(chosen === row.at ? null : row.at)}
                onPoint={setPointed}
                now={now}
              />
            ),
          )}
        </tbody>
      </table>
      {page.historyFailed !== undefined ? (
        <p className="message">{HISTORY_WORDS.unreadable(page.historyFailed)}</p>
      ) : rows.length === 0 && <p className="message muted">{HISTORY_WORDS.nothingYet}</p>}
    </div>
  );
}

/// Above the rows, the runs that came before those drawn: how many, as a word that reads the part before them at a
/// press, saying on pointing at it what a press reads; while the part is read, and why it could not be, at its right.
function EarlierRow({ more, span }: { more: EarlierRuns; span: number }) {
  const { runs, reading, failed, read } = more;
  const says = read === null ? EARLIER_RUNS_WORDS.none : reading ? EARLIER_RUNS_WORDS.reading : EARLIER_RUNS_WORDS.press(Math.min(runs, PART_RUNS));
  return (
    <tr className="earlier-row">
      <th scope="row" className="lead">
        <button
          type="button"
          className="link small"
          title={says}
          disabled={read === null || reading}
          onClick={() => read?.()}
        >
          {EARLIER_RUNS_WORDS.row(runs)}
        </button>
      </th>
      <td className="words" colSpan={span}>
        {reading && <span className="muted small">{EARLIER_RUNS_WORDS.reading}</span>}
        {failed !== null && (
          <span className="failed small" role="alert">
            {EARLIER_RUNS_WORDS.unreadable(failed)}
          </span>
        )}
      </td>
    </tr>
  );
}

/// Where the work was paused, let on again, cancelled or reopened, between two runs: a line across the cells, and at
/// the right what was done; when, on pointing at it.
function DividerRow({ row, span }: { row: HistoryRow; span: number }) {
  const { step } = row;
  const did = partsText(row.did);
  return (
    <tr className="divider-row" title={`${fullTime(step.time)}: ${did}`}>
      <th scope="row" className="lead">
        <span className="visually-hidden">{did}</span>
      </th>
      <td className="divider-line" colSpan={span} aria-hidden="true" />
      <td className="words">
        <span className="divider-words">{row.divider}</span>
      </td>
    </tr>
  );
}

/// A run: what woke it, the arrow and its mark under the cells, how long it took, coloured as a card colours a work's
/// age, and what it ran on.
function StepRow(props: {
  row: HistoryRow;
  cells: Cell[];
  /// The names of the flow's groups.
  groups: ReadonlySet<string>;
  chosen: boolean;
  pointed: number | null;
  onChoose: () => void;
  onPoint: (column: number | null) => void;
  /// The time now, against which an open run's time under way is counted.
  now: number;
}) {
  const { row, cells, groups, chosen, pointed, onChoose, onPoint, now } = props;
  const { step } = row;
  const did = partsText(row.did);
  const ms = step.kind === 'run' ? runTook(step, now) : null;
  const ran = step.kind === 'run' ? ranLast(step) : null;
  // How many times the engine sent back what the run handed in: each round after the first that was told why.
  const sentBack = step.kind === 'run' ? step.rounds.filter((r) => r.given.kind === 'sentBack').length : 0;
  return (
    <tr className={`row step-row ${chosen ? 'chosen' : ''}`} onClick={onChoose}>
      <th
        scope="row"
        className="lead step-lead"
        data-key={`step:${row.at}`}
        // default: no words are no hint: the title is left off.
        title={did || undefined}
        onMouseEnter={() => onPoint(null)}
      >
        <button
          type="button"
          className="head-button"
          aria-pressed={chosen}
          aria-label={`${fullTime(step.time)}: ${did}`}
          onClick={(e) => {
            e.stopPropagation();
            onChoose();
          }}
        >
          {row.names.map((n) => (
            <span key={[n.name, n.mark, n.who].join(' ')} className="step-name">
              <span className="block-name">{n.name}</span>
              {groups.has(n.name) && <span className="row-label">{HISTORY_WORDS.group}</span>}
              {/* default: a mark that names no person is said by its own words, and the tools' none. */}
              {n.mark !== null && MARKS[n.mark].draw(n.who ?? WHO[n.mark])}
            </span>
          ))}
        </button>
      </th>
      {cells.map((cell, c) => {
        const line = lineAt(row, c);
        const runHere = row.run !== null && row.run.column === c ? row.run : null;
        const fromHere = row.from !== null && row.from.column === c ? row.from : null;
        // default: a row with no mark from another cell has no words for it.
        const words = runHere ? `${runHere.words}: ${markName(runHere.state)}` : (fromHere?.words ?? '');
        const kind = line?.back ? 'back' : 'wakes';
        return (
          <td
            key={cell.id}
            className={[
              'spot',
              pointed === c ? 'pointed' : '',
              runHere || fromHere ? 'has-mark' : '',
              runHere ? 'ran' : '',
            ].join(' ')}
            style={runHere ? ({ '--ran': colourOf(runHere.state) } as CSSProperties) : undefined}
            // default: no words are no hint: the title is left off.
            title={words || undefined}
            onMouseEnter={() => onPoint(c)}
          >
            {line?.left && <span className={`seg seg-left ${kind}`} aria-hidden="true" />}
            {line?.right && <span className={`seg seg-right ${kind}`} aria-hidden="true" />}
            {runHere && <span className="glyphs">{MARKS[runHere.state].draw(words)}</span>}
            {runHere && sentBack > 0 && (
              <SentBackMark count={sentBack} says={HISTORY_WORDS.sentBack(sentBack)} />
            )}
            {runHere && row.from !== null && (
              <RowArrow reach={RUN_REACH} from={row.from.column > runHere.column ? 'right' : 'left'} />
            )}
            {words && <span className="visually-hidden">{words}</span>}
          </td>
        );
      })}
      <td className="words" title={HISTORY_WORDS.began(fullTime(step.time))} onMouseEnter={() => onPoint(null)}>
        <span className="run-facts">
          <span className={ms === null ? '' : `step-time ${age(ms).tone}`}>{ms !== null && duration(ms)}</span>
          <span>{ran !== null && <LevelMark level={ran.level} raise={0} />}</span>
          <span className="muted" title={ran?.effort ? HISTORY_WORDS.effort(ran.effort) : undefined}>
            {ran?.effort}
          </span>
          <span className="mono muted" title={ran ? HISTORY_WORDS.model(ran.model) : undefined}>
            {ran?.model}
          </span>
        </span>
      </td>
    </tr>
  );
}
