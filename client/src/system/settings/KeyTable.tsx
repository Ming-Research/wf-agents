// The rows the sections that still list their keys as the file writes them draw them with: the key, the box its value is
// typed or picked in, and what the engine runs with, in a table of their own, and what is wrong with the values typed.

import { SETTINGS_PROGRAM_WORDS } from '../../works/words';
import type { ProgramFacts } from '../api';
import { atOnce, type Changeable } from './model';

/// How many parts of the width of a table of keys each of its columns takes: the key, its box, what the engine runs with.
export const KEY_SHARES = [4, 4, 3];

/// A row of a key the page changes: the key, the box its value is typed or picked in, and what the engine runs with,
/// beside which the page says whether a save gives it to the engine at once.
export function KeyRow({ c, value, choices, title, onChange }: {
  c: Changeable;
  value: string;
  choices: string[] | null;
  title?: string;
  onChange: (value: string) => void;
}) {
  return (
    <tr>
      <td className={value === c.value ? 'mono' : 'mono unsaved-row'} title={c.key}>
        {c.key}
      </td>
      <td>
        <ValueBox c={c} value={value} choices={choices} title={title} onChange={onChange} />
      </td>
      <td
        className="mono muted"
        title={
          atOnce(c)
            ? 'The engine runs with this now: a save here gives it at once'
            : 'The engine reads the file as it starts, and runs with what it read until it starts again'
        }
      >
        {/* default: a key the engine runs as the file says is blank in the column of what runs. */}
        {c.running ?? ''}
        {c.opened === true ? 'written with the model' : c.leftOut && ' · left out of the file'}
      </td>
    </tr>
  );
}

/// What a box of the context at which a session is compacted says of what its program takes, on pointing at it; none for
/// any other key.
export function compactTitle(c: Changeable, programs: ProgramFacts[]): string | undefined {
  const at = /^agents\.programs\.([^.]+)\.compact_at\.[^.]+$/.exec(c.key);
  const facts = at === null ? undefined : programs.find((p) => p.name === at[1]);
  return facts === undefined ? undefined : SETTINGS_PROGRAM_WORDS.contextRange(facts.name, ...facts.compactRange);
}

/// The box a key's value is typed in, or the select it is picked in among `choices`.
export function ValueBox({ c, value, choices, title, onChange }: {
  c: Changeable;
  value: string;
  choices: string[] | null;
  title?: string;
  onChange: (value: string) => void;
}) {
  if (choices !== null) {
    return (
      <select className={value === c.value ? 'select mono' : 'select mono unsaved'} aria-label={c.key} value={value} onChange={(e) => onChange(e.target.value)}>
        {!choices.includes(value) && <option value={value}>{value === '' ? 'left out' : value}</option>}
        {choices.map((l) => (
          <option key={l} value={l}>
            {l}
          </option>
        ))}
      </select>
    );
  }
  return (
    <input
      className={value === c.value ? 'field mono' : 'field mono unsaved'}
      aria-label={c.key}
      title={title}
      inputMode={
        c.change.kind === 'count' ? 'numeric' : c.change.kind === 'price' || c.change.kind === 'dollars' ? 'decimal' : undefined
      }
      value={value}
      onChange={(e) => onChange(e.target.value)}
    />
  );
}


/// What is wrong with the values typed, one line for each, said under the table of the keys they are in.
export function Problems({ list }: { list: string[] }) {
  if (list.length === 0) return null;
  return (
    <ul className="failed" role="alert">
      {list.map((p) => (
        <li key={p}>{p}</li>
      ))}
    </ul>
  );
}
