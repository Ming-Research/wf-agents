// The controls the Settings view's sections are drawn with: a stepper, a choice of a few, a pick from a list, a box to type
// in, a list of names, the tag that says a value is the engine's own default, and the row a label stands in with its
// control. Each marks itself where the value it holds is not the file's, in the one look of what is not saved yet, and
// says on pointing what the file holds.

import { type ComponentProps, type ReactNode, useState } from 'react';

import { read, write } from '../../kept';
import { MINUS, PLUS, Switch } from '../../parts';
import { SETTINGS_CONTROL_WORDS as words, SETTINGS_LEVEL_WORDS } from '../../works/words';
import { type Changeable, namesOf, type Range, shown } from './model';

/// What pointing at a control says: where it is not saved, what the file holds, then the key.
export function tip(c: Changeable, value: string): string {
  return value === c.value ? c.key : words.inTheFile(shown(c.value), c.key);
}

const unsavedClass = (base: string, c: Changeable, value: string) => (value === c.value ? base : `${base} unsaved`);

/// A mark drawn on a box 24 wide, in the colour of the words round it.
export function Stroke({ d }: { d: string }) {
  return (
    <svg className="stroke" viewBox="0 0 24 24" aria-hidden="true">
      <path d={d} />
    </svg>
  );
}

/// A number with a button at each end, the number alone inside it, its unit beside it as the caller draws that. An end it
/// has reached is grey, and says on pointing why it goes no further; a value the file holds beyond an end is shown as it is,
/// and goes back within it.
export function Stepper({ c, value, step, range, title, drawn, off, onChange }: {
  c: Changeable;
  value: string;
  step: number;
  range: Range;
  /// What pointing at it says, where it is not what the file holds beside the key.
  title?: string;
  /// How the number is written inside the stepper, where it is not as it is typed in the file; the title says it as the file has it.
  drawn?: (value: string) => string;
  /// Why it cannot be used at all, where it cannot: both ends are grey and pointing at it says why.
  off?: string;
  onChange: (value: string) => void;
}) {
  const n = Number(value);
  const at = value.trim() !== '' && Number.isFinite(n) ? n : null;
  // default: a value that is no number steps from the least.
  const to = (delta: number) => onChange(String(Math.min(range.max, Math.max(range.min, (at ?? range.min) + delta))));
  const stopped = off !== undefined;
  const low = stopped || (at !== null && at <= range.min);
  const high = stopped || (at !== null && at >= range.max);
  const lowWhy = words.noLower(range.min, range.minFrom);
  const highWhy = words.noHigher(range.max, range.maxFrom);
  return (
    // default: a stepper whose own words are not given says what the file holds beside the key.
    <span className={unsavedClass('stepper', c, value)} role="group" aria-label={c.key} title={off === undefined ? (title ?? tip(c, value)) : off}>
      <button type="button" className="stepper-end" aria-label={words.less} disabled={low} title={low ? (stopped ? off : lowWhy) : undefined} onClick={() => to(-step)}>
        <Stroke d={MINUS} />
      </button>
      <span className="stepper-value mono">{drawn === undefined ? value : drawn(value)}</span>
      <button type="button" className="stepper-end" aria-label={words.more} disabled={high} title={high ? (stopped ? off : highWhy) : undefined} onClick={() => to(step)}>
        <Stroke d={PLUS} />
      </button>
    </span>
  );
}

/// A choice of a few, side by side, one taken. A choice that cannot be taken is grey and says on pointing why.
export function Choices({ c, value, options, onChange }: {
  c: Changeable;
  value: string;
  options: { value: string; off?: string }[];
  onChange: (value: string) => void;
}) {
  return (
    <span title={tip(c, value)}>
      <Switch
        label={c.key}
        value={value}
        unsaved={value !== c.value}
        onChange={onChange}
        choices={options.map((o) => ({
          value: o.value,
          name: o.value,
          ...(o.off === undefined ? {} : { disabled: true, title: o.off }),
        }))}
      />
    </span>
  );
}

/// A pick from a list. The value the file holds that the list does not name stays among the choices, as it is.
export function SelectBox({ c, value, options, onChange }: {
  c: Changeable;
  value: string;
  options: string[];
  onChange: (value: string) => void;
}) {
  return (
    <select
      className={unsavedClass('select mono', c, value)}
      aria-label={c.key}
      title={tip(c, value)}
      value={value}
      onChange={(e) => onChange(e.target.value)}
    >
      {!options.includes(value) && <option value={value}>{value === '' ? words.leftOut : value}</option>}
      {options.map((o) => (
        <option key={o} value={o}>
          {o}
        </option>
      ))}
    </select>
  );
}

/// The text input of the Settings view, every box of it: what is typed is given to `onText`, which writes it through the
/// view's form or keeps it until it joins the form. The guard of text fields lets this input alone take text in the view.
export function FormInput({ onText, ...props }: Omit<ComponentProps<'input'>, 'onChange'> & { onText: (text: string) => void }) {
  return <input {...props} onChange={(e) => onText(e.target.value)} />;
}

/// A box to type a value in: a `short` one is as wide as a number of a dozen figures, any other as wide as the room it stands in.
export function TextBox({ c, value, short, title, placeholder, onChange }: {
  c: Changeable;
  value: string;
  short?: boolean;
  /// What pointing at it says, where it is not what the file holds beside the key.
  title?: string;
  placeholder?: string;
  onChange: (value: string) => void;
}) {
  return (
    <FormInput
      className={unsavedClass(short === true ? 'field mono text-box text-box-short' : 'field mono text-box', c, value)}
      aria-label={c.key}
      // default: a box whose own words are not given says what the file holds beside the key.
      title={title ?? tip(c, value)}
      placeholder={placeholder}
      inputMode={c.change.kind === 'count' ? 'numeric' : undefined}
      value={value}
      onText={onChange}
    />
  );
}

/// The words after a control that say what its number counts, outside it.
export function Unit({ children }: { children: ReactNode }) {
  return <span className="unit muted small">{children}</span>;
}

/// The tag that says the file leaves a key out and the engine runs with its own value.
export function DefaultTag({ c, value }: { c: Changeable; value: string }) {
  if (!c.leftOut || c.default?.kind !== 'value' || value !== c.value) return null;
  return (
    <span className="settings-tag" title={SETTINGS_LEVEL_WORDS.fileLeavesOutTitle}>
      {SETTINGS_LEVEL_WORDS.fileLeavesOut}
    </span>
  );
}

/// The key under which what was typed in the box that adds a name to a list, and not yet added, is kept in this browser.
const adding = (key: string) => `wf-agents.settings-add.${key}`;

/// A list of names, each a tag the owner takes out with its drawn cross, and an Add that opens a box to type the next in.
/// What was typed in the box and not added is kept in this browser under the list's key, so that it stands through a
/// reload; adding or cancelling forgets it.
export function NameTags({ c, value, onChange }: { c: Changeable; value: string; onChange: (value: string) => void }) {
  // default: a value that is no list of names holds none, and the problem it is is said where the keys are checked.
  const names = namesOf(value) ?? [];
  const [typed, setTyped] = useState<string | null>(() => {
    const kept = read(adding(c.key));
    return kept !== null && kept !== '' ? kept : null;
  });
  const type = (text: string | null) => {
    setTyped(text);
    write(adding(c.key), text === null || text === '' ? null : text);
  };
  // A list given back as the file writes it is no change, whatever the spacing of the file's list.
  const give = (next: string[]) => {
    // default: a file's value that is no list holds no name.
    const file = namesOf(c.value) ?? [];
    onChange(JSON.stringify(next) === JSON.stringify(file) ? c.value : JSON.stringify(next));
  };
  const add = () => {
    // default: a box not open adds nothing.
    const name = (typed ?? '').trim();
    if (name !== '' && !names.includes(name)) give([...names, name]);
    type(null);
  };
  return (
    <span className="name-tags" role="group" aria-label={c.key} title={tip(c, value)}>
      {names.map((name) => (
        <span key={name} className={unsavedClass('settings-tag strong mono', c, value)}>
          {name}
          <button type="button" className="tag-out" aria-label={words.takeOut(name)} title={words.takeOut(name)} onClick={() => give(names.filter((n) => n !== name))}>
            <Stroke d="M7 7 L17 17 M17 7 L7 17" />
          </button>
        </span>
      ))}
      {typed === null ? (
        <button type="button" className="link" onClick={() => type('')}>
          {words.add}
        </button>
      ) : (
        <>
          <FormInput
            className="field mono"
            aria-label={words.nameToAdd(c.key)}
            // default: a box that opens at the owner's press is the one to type in.
            autoFocus
            value={typed}
            onText={type}
            onKeyDown={(e) => {
              if (e.key === 'Enter') add();
              if (e.key === 'Escape') type(null);
            }}
          />
          <button type="button" className="button" onClick={add}>
            {words.add}
          </button>
          <button type="button" className="button" onClick={() => type(null)}>
            {words.cancel}
          </button>
        </>
      )}
    </span>
  );
}

/// A row of a group of fields: the label, the control, and what follows it. A row not saved takes the mark of the accent at
/// its left. What is wrong with the value is said under the control, in red.
export function Field({ c, value, label, problem, note, children }: {
  c: Changeable;
  value: string;
  label: string;
  problem: string | null;
  /// What is said of the key under its row, where something is.
  note?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className={value === c.value ? 'settings-field' : 'settings-field unsaved-row'} data-key={c.key}>
      <div className="settings-field-label" title={label}>
        {label}
      </div>
      <div className="settings-field-control">
        {children}
        {problem !== null && (
          <span className="failed small settings-field-problem" role="alert">
            {problem}
          </span>
        )}
      </div>
      {note !== undefined && <div className="settings-field-note small muted">{note}</div>}
    </div>
  );
}

/// A mark the page draws, in the colour of the state it says, with the words that explain it on pointing.
export function Mark({ d, tone, words }: { d: string; tone: 'good' | 'bad' | 'warn'; words: string }) {
  return (
    <span className={`mark mark-${tone}`} role="img" aria-label={words} title={words}>
      <Stroke d={d} />
    </span>
  );
}

/// The exclamation mark, as a path on a box 24 wide: a line and a point.
export const EXCLAIM = 'M12 6 L12 13.5 M12 17.5 L12 17.6';
