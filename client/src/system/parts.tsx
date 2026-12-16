// The parts the system's and the settings' views share: a number that stands alone, a table of the view's, the links
// to a work and to an item, and a project's name.

import type { ReactNode } from 'react';
import { itemName, SHARED_PARTS_WORDS, workName } from '../works/words';

/// A number that stands alone, with what it counts under it, and, small after the number, what more it says. Where it
/// counts a list, pressing it unfolds the list under the numbers, and folds it again.
export function Tile({ value, label, more, title, open, onOpen }: {
  value: ReactNode;
  label: string;
  more?: ReactNode;
  title?: string;
  /// Whether the list it counts is unfolded; none where it counts no list.
  open?: boolean;
  onOpen?: () => void;
}) {
  const inner = (
    <>
      <span className="tile-value">
        {value}
        {more !== undefined && <span className="tile-more small muted"> {more}</span>}
      </span>
      <span className="label">{label}</span>
    </>
  );
  if (onOpen === undefined) {
    return (
      <span className="tile" title={title}>
        {inner}
      </span>
    );
  }
  return (
    <button
      type="button"
      className="tile tile-opens"
      aria-expanded={open}
      // default: `title` is an optional prop: the hint says what the button does where none is given.
      title={title ?? (open ? SHARED_PARTS_WORDS.foldList : SHARED_PARTS_WORDS.showList)}
      onClick={onOpen}
    >
      {inner}
    </button>
  );
}

/// The numbers of a part, side by side.
export function Tiles({ children }: { children: ReactNode }) {
  return <div className="tiles">{children}</div>;
}

/// A head of a table of a view: its words, or its words and what pointing at it says.
export type Head = string | { head: ReactNode; title?: string };

/// A table of a view: its heads in labels, a column of numbers at the right of its cells; every cell on one line, cut
/// at its edge and whole on the pointer's tip, which each cell that may be cut gives. Given `shares`, the table is laid out
/// as wide as its room and each column takes its share of it, so that no value, however long, widens the table.
export function ViewTable({ heads, numbers = [], shares, children, label }: {
  heads: Head[];
  /// The columns, by their place, that hold numbers.
  numbers?: number[];
  /// How many parts of the table's width each column takes.
  shares?: number[];
  label?: string;
  children: ReactNode;
}) {
  // default: a table with no shares is laid out by its content, and needs no sum.
  const whole = shares?.reduce((a, b) => a + b, 0) ?? 0;
  return (
    <table className={shares === undefined ? 'table view-table' : 'table view-table view-table-shared'} aria-label={label}>
      {shares !== undefined && (
        <colgroup>
          {shares.map((share, i) => (
            // A table's columns stand in the order they are given and are never moved.
            <col key={i} style={{ width: `${(100 * share) / whole}%` }} />
          ))}
        </colgroup>
      )}
      <thead>
        <tr>
          {heads.map((h, i) => (
            <th key={i} scope="col" className={numbers.includes(i) ? 'label num' : 'label'} title={typeof h === 'string' ? undefined : h.title}>
              {typeof h === 'string' ? h : h.head}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>{children}</tbody>
    </table>
  );
}

/// A work by its number, which opens it.
export function WorkLink({ work }: { work: number }) {
  return (
    <a href={`#/works/${work}`} className="link mono">{workName(work)}</a>
  );
}

/// An item by its number and its title; its number alone where its title is not known.
export function ItemName({ item, title }: { item: number; title?: string }) {
  return (
    <span title={title}>
      <span className="mono muted">{itemName(item)}</span>
      {title !== undefined && <> {title}</>}
    </span>
  );
}

/// A project by the name the installation's settings give it; none, for the items added before items had projects,
/// which says so on the pointer's tip.
export function ProjectName({ project }: { project: string | null }) {
  return project === null ? (
    <span className="muted" title={SHARED_PARTS_WORDS.noProjectTitle}>
      {SHARED_PARTS_WORDS.noProject}
    </span>
  ) : (
    <span className="mono" title={project}>
      {project}
    </span>
  );
}

/// A bar behind a table value. The number still fits where the column is narrow.
export function ShareBar({ value, total, title }: { value: number; total: number; title: string }) {
  if (total <= 0) return null;
  return <i aria-hidden="true" className="system-share" style={{ width: `${100 * value / total}%` }} title={title} />;
}
