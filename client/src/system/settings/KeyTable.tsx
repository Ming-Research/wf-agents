// The rows the sections that still list their keys as the file writes them draw them with: the key, the box its value is
// typed or picked in, and what the engine runs with, in a table of their own, and what is wrong with the values typed.

import { SETTINGS_CONTROL_WORDS } from '../../works/words';
import { atOnce, type Changeable } from './model';

/// An empty limit leaves the session or the model's compaction policy alone.
export function SessionLimit({ c, value, wrong, hint, help, onChange }: {
  c: Changeable;
  value: string;
  wrong: string | null;
  hint: string;
  help: string;
  onChange: (value: string) => void;
}) {
  return (
    <input
      className={`field session-limit${value === c.value ? '' : ' unsaved'}`}
      aria-label={c.key}
      aria-invalid={wrong !== null}
      inputMode="numeric"
      placeholder={hint}
      // default: explain the setting when there is no error to show.
      title={wrong ?? (c.running === null ? help : `${SETTINGS_CONTROL_WORDS.untilRestart(c.running)} ${help}`)}
      value={value}
      onChange={(e) => onChange(e.target.value)}
    />
  );
}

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
        title={atOnce(c) ? SETTINGS_CONTROL_WORDS.runsNow : SETTINGS_CONTROL_WORDS.runsLater}
      >
        {/* default: a key the engine runs as the file says is blank in the column of what runs. */}
        {c.running ?? ''}
        {c.opened === true ? SETTINGS_CONTROL_WORDS.writtenWithModel : c.leftOut && SETTINGS_CONTROL_WORDS.leftOutOfFile}
      </td>
    </tr>
  );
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
        {!choices.includes(value) && <option value={value}>{value === '' ? SETTINGS_CONTROL_WORDS.leftOut : value}</option>}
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
