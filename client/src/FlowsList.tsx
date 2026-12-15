// The list of the flows: every flow the engine runs, one to a row, in the order the engine was given them, each as what
// its definition writes of it and nothing the engine counts as it runs. A row says the flow's name, the version of its
// files the engine runs it on, its cells in the order of the walk, its lines, its tools and its limits; it opens the
// flow, at an address that holds its name. A flow whose definition does not compile, or whose directory cannot be read,
// is a row too, which says so in the place of its cells and leaves the cells that would hold what its definition writes
// empty: what is not known is not drawn as nothing (principle `nothing-passes-for-normal`). The owner drags the width
// of each column by its head's right edge, kept in the browser.

import { type CSSProperties, useEffect, useRef, useState } from 'react';

import { type FlowRow, type Installed, type Listed, loadFlows as readFlows } from './api';
import { Legend, MARKS, type MarkKey } from './marks';
import { Edge } from './parts';
import { hashOf } from './route';
import { WIDTH_KEYS, useKeptWidths } from './sizes';
import { FLOWS_LIST_WORDS, NO_TOOLS, UNREADABLE, faultsCounted, flowsCounted, limitsKeys } from './words';
import { DRAG_WORDS } from './works/words';

/// The version of the flow the engine runs, by the start of its digest; and, where the files in the directory read
/// differ from it, the mark that says so.
export function InstalledVersion({ installed }: { installed: Installed }) {
  return (
    <span className="view-installed">
      <span
        className="mono muted"
        title={FLOWS_LIST_WORDS.installedTitle(installed.version)}
      >
        {installed.version.slice(0, 8)}
      </span>
      {installed.same === false && (
        <span title={FLOWS_LIST_WORDS.differs}>
          {MARKS.filesChanged.draw()} {MARKS.filesChanged.name}
        </span>
      )}
    </span>
  );
}

/// A column of the list: its key, by which its width is kept; its head's name; the least width it is dragged to; and
/// the class of its head and cells, by which its width is set.
interface Column {
  key: string;
  name: string;
  least: number;
  className: string;
}

const COLUMNS: Column[] = [
  { key: 'name', name: FLOWS_LIST_WORDS.column.name, least: 96, className: 'col-flow-name' },
  { key: 'version', name: FLOWS_LIST_WORDS.column.version, least: 96, className: 'col-flow-version' },
  { key: 'cells', name: FLOWS_LIST_WORDS.column.cells, least: 120, className: 'col-flow-cells' },
  { key: 'lines', name: FLOWS_LIST_WORDS.column.lines, least: 80, className: 'col-flow-lines' },
  { key: 'tools', name: FLOWS_LIST_WORDS.column.tools, least: 80, className: 'col-flow-tools' },
  { key: 'limits', name: FLOWS_LIST_WORDS.column.limits, least: 160, className: 'col-flow-limits' },
];

/// The least and the most a column of the list is dragged to; each keeps its own least besides.
const WIDTHS = { least: 56, most: 1600 };

/// A column's head, with the edge that drags its width.
function Head({ column, onWidth }: { column: Column; onWidth: (width: number | null) => void }) {
  const head = useRef<HTMLTableCellElement>(null);
  const { key, name, least, className } = column;
  return (
    <th ref={head} scope="col" className={`label ${className}`} data-column={key}>
      {name}
      <Edge
        side="right"
        label={DRAG_WORDS.column(name)}
        // default: a drag of a column's edge starts from its least width where the head is not mounted.
        start={() => head.current?.getBoundingClientRect().width ?? least}
        onDrag={onWidth}
        onReset={() => onWidth(null)}
      />
    </th>
  );
}

/// What a row's cells column says: the cells in the order of the walk, or why there are none to say.
function CellsOf({ row }: { row: FlowRow }) {
  if (row.state === 'compiled') {
    const cells = row.cells.join(' ');
    return (
      <span className="mono" title={cells}>
        {cells}
      </span>
    );
  }
  const says = row.state === 'faults' ? faultsCounted(row.faults) : `${UNREADABLE}: ${row.reason}`;
  return <span title={says}>{says}</span>;
}

/// The address of the flow a row opens.
const addressOf = (row: FlowRow) => hashOf({ view: 'flow', name: row.name });

function FlowRowView({ row }: { row: FlowRow }) {
  const compiled = row.state === 'compiled' ? row : null;
  const tools = compiled === null ? '' : compiled.tools.length === 0 ? NO_TOOLS : compiled.tools.join(', ');
  // default: a flow that does not compile or cannot be read has an empty lines column, because its row says so in the
  // cells column.
  const lines = compiled?.lines.join(', ') ?? '';
  const limits = compiled === null ? '' : limitsKeys(compiled.limits);
  return (
    <tr
      className="flow-row"
      data-flow={row.name}
      onClick={() => {
        window.location.hash = addressOf(row);
      }}
    >
      <td className="mono flow-name col-flow-name">
        <a href={addressOf(row)} title={row.name} onClick={(e) => e.stopPropagation()}>
          {row.name}
        </a>
      </td>
      <td className="col-flow-version">{row.installed !== undefined && <InstalledVersion installed={row.installed} />}</td>
      <td className="col-flow-cells">
        <CellsOf row={row} />
      </td>
      <td className="mono col-flow-lines" title={lines}>
        {lines}
      </td>
      <td className="mono col-flow-tools" title={tools}>
        {tools}
      </td>
      <td className="mono muted col-flow-limits" title={limits}>
        {limits}
      </td>
    </tr>
  );
}

/// The flows, as the list of them reads them from the interface.
export function FlowsList({ loadFlows = readFlows }: { loadFlows?: () => Promise<Listed> }) {
  const [listed, setListed] = useState<Listed | { failed: string } | null>(null);
  useEffect(() => {
    // default: a failed read is kept as `failed` and drawn.
    loadFlows().then(setListed, (e: unknown) => setListed({ failed: e instanceof Error ? e.message : String(e) }));
  }, [loadFlows]);
  const [widths, setWidth] = useKeptWidths(WIDTH_KEYS.flowsColumns, WIDTHS.least, WIDTHS.most);
  if (listed === null) return <p className="message muted">{FLOWS_LIST_WORDS.reading}</p>;
  if ('failed' in listed) return <p className="message">{FLOWS_LIST_WORDS.couldNotRead(listed.failed)}</p>;
  // The widths the owner dragged, each at least its column's least, set on the table for every row's cells.
  const style: Record<string, string> = Object.fromEntries(
    COLUMNS.flatMap((c) => {
      const w = widths[c.key];
      return w === undefined ? [] : [[`--${c.className}`, `${Math.max(c.least, w)}px`]];
    }),
  );
  // The mark of files that differ from the engine's is listed in the legend only while a row draws it.
  const changed: MarkKey[] = listed.flows.some((f) => f.installed?.same === false) ? ['filesChanged'] : [];
  return (
    <>
      <div className="view-line">
        <span className="view-name">{FLOWS_LIST_WORDS.name}</span>
        <span className="view-facts">{flowsCounted(listed.flows.length)}</span>
        {changed.length > 0 && (
          <span className="view-end">
            <Legend marks={changed} />
          </span>
        )}
      </div>
      <main className="list-view">
        {listed.flows.length === 0 ? (
          <p className="message muted">{FLOWS_LIST_WORDS.none}</p>
        ) : (
          <table className="works flows" style={style as CSSProperties}>
            <thead>
              <tr>
                {COLUMNS.map((column) => (
                  <Head
                    key={column.key}
                    column={column}
                    onWidth={(w) => setWidth(column.key, w === null ? null : Math.max(column.least, w))}
                  />
                ))}
              </tr>
            </thead>
            <tbody>
              {listed.flows.map((row) => (
                <FlowRowView key={row.name} row={row} />
              ))}
            </tbody>
          </table>
        )}
      </main>
    </>
  );
}
