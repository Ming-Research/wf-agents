// The page's parts, its own small design system: the bar, the view's line, a button, a segmented switch, the buttons
// that filter a list by state, a label, a list row, a panel, the window that floats over a view and shows it, the head of a project's group in a list,
// and the few signs the chart's heads use.
// Each is drawn by its class in styles/parts.css from the tokens in styles/tokens.css.

import {
  type AriaRole,
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent as Press,
  type ReactNode,
  type Ref,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';

import { useKeptPlace } from './place';
import { hashOf } from './route';
import { NEW_WORD, NO_PROJECT, workName } from './works/words';

/// The bar: the page's name, the views as text tabs (the one shown marked), and at its right what belongs to the page
/// as a whole.
export function Bar({ name, views, current, end }: {
  name: string;
  /// A view's `count` is how many things wait for the owner there, in red; its `ahead`, how many questions the owner
  /// may answer ahead, in orange, left of it, and its `unread`, how many replies the owner has not read, in the accent,
  /// left of that, as a card's tags stand. Each is drawn beside the name while it is above nought.
  views: {
    name: string;
    href: string;
    count?: number;
    countTitle?: string;
    ahead?: number;
    aheadTitle?: string;
    unread?: number;
    unreadTitle?: string;
  }[];
  current: string;
  end?: ReactNode;
}) {
  return (
    <header className="bar">
      <span className="bar-name">{name}</span>
      <nav className="bar-tabs" aria-label="Views">
        {views.map((v) => (
          <a key={v.href} className="bar-tab" href={v.href} aria-current={v.href === current ? 'page' : undefined}>
            {v.name}
            {v.unread !== undefined && v.unread > 0 && (
              <span className="bar-count unread" title={v.unreadTitle}>
                {v.unread}
              </span>
            )}
            {v.ahead !== undefined && v.ahead > 0 && (
              <span className="bar-count ahead" title={v.aheadTitle}>
                {v.ahead}
              </span>
            )}
            {v.count !== undefined && v.count > 0 && (
              <span className="bar-count" title={v.countTitle}>
                {v.count}
              </span>
            )}
          </a>
        ))}
      </nav>
      {end !== undefined && <div className="bar-end">{end}</div>}
    </header>
  );
}

/// A button: words in a box edged in the accent, the one look of what can be pressed. `submit` sends the form it is in;
/// `disabled` while it cannot be pressed yet, or while what it sent is on its way.
export function Button({ submit, disabled, taken, title, keys, onClick, children, ref }: {
  submit?: boolean;
  disabled?: boolean;
  /// That what it names is the choice taken: filled as a switch's choice taken is, and not to be pressed.
  taken?: boolean;
  title?: string;
  /// The keys that press it, drawn in brackets after its words.
  keys?: string;
  onClick?: () => void;
  children: ReactNode;
  ref?: Ref<HTMLButtonElement>;
}) {
  return (
    <button
      ref={ref}
      type={submit ? 'submit' : 'button'}
      className={taken === true ? 'button button-taken' : 'button'}
      disabled={disabled}
      title={title}
      data-keys={keys}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

/// A share of a whole as a bar: the fill is `share` of the track, from none at 0 to all at 1, in the tone's colour: grey
/// for how much is used, red where it is used up, the accent for how much time is left. What it counts is `label`, which
/// the bar says on pointing and to a screen reader.
export function Meter({ share, tone, label }: { share: number; tone: 'neutral' | 'red' | 'accent'; label: string }) {
  // default: a share outside the track is drawn at the nearest end of it.
  const held = Math.min(1, Math.max(0, share));
  return (
    <span
      className={`meter meter-${tone}`}
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(held * 100)}
      title={label}
    >
      <i className="meter-fill" style={{ width: `${held * 100}%` }} />
    </span>
  );
}

/// The page's own question before a command whose effect reaches past what it names: the question as its title,
/// what follows as its body, and two buttons, the one that goes on named by the command's verb. It is laid over the
/// page and nothing under it can be reached until it is answered; Escape answers no. Where `ready` is false, what the
/// body asks for is not given yet, and the verb cannot be pressed.
export function Confirm({ title, children, verb, ready, onAnswer }: {
  title: string;
  children: ReactNode;
  verb: string;
  ready?: boolean;
  onAnswer: (yes: boolean) => void;
}) {
  const box = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = box.current;
    if (dialog && !dialog.open) dialog.showModal();
  }, []);
  return (
    <dialog
      ref={box}
      className="confirm"
      aria-labelledby="confirm-title"
      onCancel={(e) => {
        e.preventDefault();
        onAnswer(false);
      }}
      onClick={(e) => {
        if (e.target === box.current) onAnswer(false);
      }}
    >
      <div className="confirm-box">
        <h2 id="confirm-title" className="confirm-title">
          {title}
        </h2>
        <div className="confirm-body">{children}</div>
        <div className="confirm-buttons">
          <Button onClick={() => onAnswer(false)}>Cancel</Button>
          <Button disabled={ready === false} onClick={() => onAnswer(true)}>
            {verb}
          </Button>
        </div>
      </div>
    </dialog>
  );
}

/// The fill of the choice taken of a switch, which slides to it as it is taken: it stands under the choices, whose edges
/// and words stay where they are (`.switch`), and is drawn by whatever draws them, beside them.
export function SwitchTaken({ value }: { value: string | undefined }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [at, setAt] = useState<{ left: number; width: number } | null>(null);
  useLayoutEffect(() => {
    const group = ref.current?.parentElement;
    if (group == null) return;
    const place = () => {
      const taken = group.querySelector(".switch-choice[aria-pressed='true']")?.getBoundingClientRect();
      setAt(taken === undefined ? null : { left: taken.left - group.getBoundingClientRect().left, width: taken.width });
    };
    place();
    if (typeof ResizeObserver === 'undefined') return;
    const seen = new ResizeObserver(place);
    seen.observe(group);
    return () => seen.disconnect();
  }, [value]);
  // default: a null measurement hides the mark until a choice is measured.
  return <span ref={ref} className="switch-taken" aria-hidden="true" hidden={at === null} style={at ?? undefined} />;
}

/// A fold's own turn, where a fold stands under what it folds: a line with a double chevron on it, up where it folds what
/// is shown away and down where it shows the rest; what it does is said on pointing at it.
export function FoldLine({ open, says, onTurn }: { open: boolean; says: string; onTurn: () => void }) {
  return (
    <button type="button" className="fold-line" title={says} aria-label={says} onClick={onTurn}>
      <span className="fold-rule" />
      <svg viewBox="0 0 14 14" width="14" height="14" aria-hidden="true">
        {open ? <path d="M3 7l4-4 4 4M3 11l4-4 4 4" /> : <path d="M3 3l4 4 4-4M3 7l4 4 4-4" />}
      </svg>
      <span className="fold-rule" />
    </button>
  );
}

/// A box ticked or not, as the page draws its marks: the tick a stroke in a square, the real box under it for the keyboard,
/// and, where what it holds is not saved, the one fill of what is not saved. `label` names it for what reads the page.
export function Checkbox({ checked, label, title, unsaved, of, onChange }: {
  checked: boolean;
  label: string;
  title?: string;
  unsaved?: boolean;
  /// The key of the setting it is one of the boxes of, where it is one of several that hold one.
  of?: string;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className={unsaved === true ? 'checkbox unsaved' : 'checkbox'} title={title}>
      <input
        type="checkbox"
        className="checkbox-input"
        aria-label={label}
        data-key={of}
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className="checkbox-box" aria-hidden="true">
        <svg className="stroke" viewBox="0 0 24 24">
          <path d={TICK} />
        </svg>
      </span>
    </label>
  );
}

/// A segmented switch between a few choices, each a button pressed while chosen, named in words or with a mark beside
/// them. A choice may be `disabled`, its `title` saying why; `unsaved` marks the choice taken as one the owner has not
/// saved yet, as a box that holds such a value is marked.
export function Switch<T extends string>({ label, choices, value, onChange, unsaved }: {
  label: string;
  choices: { value: T; name: ReactNode; title?: string; disabled?: boolean }[];
  value: T;
  onChange: (value: T) => void;
  unsaved?: boolean;
}) {
  return (
    <span className={unsaved === true ? 'switch switch-unsaved' : 'switch'} role="group" aria-label={label}>
      <SwitchTaken value={value} />
      {choices.map((c) => (
        <button
          key={c.value}
          type="button"
          className="switch-choice"
          aria-pressed={c.value === value}
          disabled={c.disabled}
          title={c.title}
          onClick={() => onChange(c.value)}
        >
          {c.name}
        </button>
      ))}
    </span>
  );
}

/// A button and a panel that stays open while the pointer or keyboard focus is in either of them.
export function HoverPanel({ label, className, mark, role, children }: {
  label: string;
  className: string;
  mark?: ReactNode;
  role?: AriaRole;
  children: ReactNode;
}) {
  const panel = useId();
  const [pointedAt, setPointedAt] = useState(false);
  const [focused, setFocused] = useState(false);
  const shown = pointedAt || focused;
  // default: without a mark, the button shows its label so the owner can see what it opens.
  const buttonContent = mark ?? label;

  return (
    <div
      className={`hover-panel ${className}`}
      onPointerEnter={() => setPointedAt(true)}
      onPointerLeave={() => setPointedAt(false)}
      onFocus={() => setFocused(true)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setFocused(false);
      }}
    >
      <button
        type="button"
        className="button hover-panel-mark"
        aria-label={label}
        aria-expanded={shown}
        aria-controls={panel}
        title={label}
      >
        {buttonContent}
      </button>
      <div
        id={panel}
        className={shown ? 'hover-panel-body shown' : 'hover-panel-body'}
        role={role}
        aria-label={role ? label : undefined}
        aria-hidden={!shown}
        inert={!shown}
      >
        {children}
      </div>
    </div>
  );
}

/// The buttons that filter a list by state, one for every state in the order given, so a choice stays in place.
/// Each button shows the state's sign, name, count where given, and selection. Its title and spoken name say what a
/// press does.
export function StateButtons<T extends string>({ label, states, selected, unselected, onTurn }: {
  label: string;
  states: { value: T; name: string; sign: ReactNode; count?: number; says: string; pressed: boolean }[];
  selected: string;
  unselected: string;
  onTurn: (value: T, pressed: boolean) => void;
}) {
  return (
    <div className="state-choices" role="group" aria-label={label}>
      {states.map((s) => {
        return (
          <button
            key={s.value}
            type="button"
            className="switch-choice"
            aria-pressed={s.pressed}
            aria-label={s.says}
            title={s.says}
            onClick={() => onTurn(s.value, !s.pressed)}
          >
            {s.sign}
            <span className="state-choice-name">{s.name}</span>
            {s.count !== undefined && <span className="mono">{s.count}</span>}
            <span
              className="state-choice-status muted"
              data-other-status={s.pressed ? unselected : selected}
            >
              <span>{s.pressed ? selected : unselected}</span>
            </span>
          </button>
        );
      })}
    </div>
  );
}

/// The spans of time a view counts over, side by side as links: each opens the view over its span and can be copied as
/// an address, the one in use is marked and keeps the address it stands at. Which span a view is over is in its address,
/// so that a span is a place the owner can send someone to. A view whose span is not read again by itself gives
/// `again`, which a plain click of the link in use calls, as its address is already the one the page stands at; its
/// title says so.
export function SpanLinks<T extends string>({ label, choices, value, again }: {
  label: string;
  choices: { value: T; name: ReactNode; href: string; title?: string }[];
  value: T;
  again?: (value: T) => void;
}) {
  const onAgain = (e: MouseEvent<HTMLAnchorElement>) => {
    // A click that opens the address elsewhere, in a new tab or window, is the browser's.
    if (again === undefined || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    again(value);
  };
  return (
    <nav className="span-links" aria-label={label}>
      {choices.map((c) => (
        <a
          key={c.value}
          className="span-link link"
          href={c.href}
          title={c.title}
          aria-current={c.value === value ? 'true' : undefined}
          onClick={c.value === value ? onAgain : undefined}
        >
          {c.name}
        </a>
      ))}
    </nav>
  );
}

/// The tabs of what a window shows, drawn as the bar's views are: each a word, muted, the one shown in the text's
/// colour over a line in the accent, all on a hairline. The arrows move from one to the next, as tabs do.
export function Tabs<T extends string>({ label, choices, value, onChange }: {
  label: string;
  choices: { value: T; name: ReactNode; title?: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  const move = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    const at = choices.findIndex((c) => c.value === value);
    if (step === 0 || at < 0) return;
    e.preventDefault();
    const to = (at + step + choices.length) % choices.length;
    onChange(choices[to].value);
    (e.currentTarget.children[to] as HTMLElement | undefined)?.focus();
  };
  return (
    <div className="tabs" role="tablist" aria-label={label} onKeyDown={move}>
      {choices.map((c) => (
        <button
          key={c.value}
          type="button"
          role="tab"
          className="tab"
          aria-selected={c.value === value}
          tabIndex={c.value === value ? 0 : -1}
          title={c.title}
          onClick={() => onChange(c.value)}
        >
          {c.name}
        </button>
      ))}
    </div>
  );
}

/// An edge the owner drags to change the width of what it is the edge of: a hairline that shows under the pointer and
/// the cursor of a resize. `onDrag` is told the width at the start of the drag and how far the pointer has moved since
/// (to the right for an edge at the right, to the left for one at the left); a double click resets the width.
export function Edge({ side, label, start, onDrag, onReset }: {
  side: 'left' | 'right';
  label: string;
  /// The width when a drag starts.
  start: () => number;
  onDrag: (width: number) => void;
  onReset: () => void;
}) {
  const press = (e: Press<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const el = e.currentTarget;
    const from = e.clientX;
    const was = start();
    el.setPointerCapture(e.pointerId);
    const move = (m: PointerEvent) => onDrag(was + (side === 'right' ? m.clientX - from : from - m.clientX));
    const up = () => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', up);
      el.removeEventListener('pointercancel', up);
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', up);
    el.addEventListener('pointercancel', up);
  };
  return (
    <div
      className={`edge edge-${side}`}
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      title={`${label}; a double click sets it back`}
      onPointerDown={press}
      onDoubleClick={(e) => {
        e.stopPropagation();
        onReset();
      }}
      onClick={(e) => e.stopPropagation()}
    />
  );
}

/// A label: what a part holds or what a value is, small, upper case and muted.
export function Label({ children }: { children: ReactNode }) {
  return <span className="label">{children}</span>;
}

/// A list row: one thing, at least a row high.
export function ListRow({ children }: { children: ReactNode }) {
  return <li className="list-row">{children}</li>;
}

/// The line that says what a page could not read, and why: the one look of every such line, its words given by the page.
export function ReadFailed({ children }: { children: ReactNode }) {
  return (
    <p className="read-failed" role="alert">
      {children}
    </p>
  );
}

/// An attribute as the flow's files write it: its key, then its value (principle definitions-shown-as-written).
export function Attr({ name, value }: { name: string; value: ReactNode }) {
  return (
    <span>
      <span className="muted mono">{name}</span> <span className="mono">{value}</span>
    </span>
  );
}

/// A reason as the engine says it: each name or value it marks in backticks, on one line, in the monospace (principle
/// monospace-for-names-and-values), and the rest as the plain text it is, whatever it holds: a program's own words
/// keep their stars, underscores, fences and leading signs.
export function Coded({ text }: { text: string }) {
  const out: ReactNode[] = [];
  let at = 0;
  for (const m of text.matchAll(/`([^`\n]+)`/g)) {
    if (m.index > at) out.push(text.slice(at, m.index));
    out.push(
      <code key={m.index} className="mono">
        {m[1]}
      </code>,
    );
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push(text.slice(at));
  return <>{out}</>;
}

/// A word that opens something on the page.
export function LinkButton({ onClick, children }: { onClick: () => void; children: ReactNode }) {
  return (
    <button type="button" className="link" onClick={onClick}>
      {children}
    </button>
  );
}

/// The panel of a view, as a window (`Drawer`) shows it: a head with the thing's id and title on one line and what it
/// belongs to at the right; one or more status lines under it; then its sections; and room at its bottom for a box that
/// answers (`foot`).
export function Panel({ label, id, title, belongs, lines, foot, children }: {
  /// What the panel is about, for a reader of the screen.
  label: string;
  id?: ReactNode;
  /// None for a panel that has nothing to show yet, which has no head.
  title?: ReactNode;
  belongs?: ReactNode;
  lines?: ReactNode;
  foot?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="drawer-inner" aria-label={label}>
      {title !== undefined && (
        <header className="drawer-head">
          {id !== undefined && <span className="drawer-id">{id}</span>}
          <h2 className="drawer-title">{title}</h2>
          {belongs !== undefined && <span className="drawer-belongs">{belongs}</span>}
        </header>
      )}
      {lines}
      <div className="drawer-body">{children}</div>
      {foot !== undefined && <div className="drawer-foot">{foot}</div>}
    </section>
  );
}

/// The least width of a window, and its width before the owner first drags it.
const WINDOW = { least: 360, first: 560 };

/// The width of a window kept under `key` from last time, or its first width.
function keptWindow(key: string): number {
  try {
    const v = Number(localStorage.getItem(key));
    return Number.isFinite(v) && v >= WINDOW.least ? v : WINDOW.first;
  } catch { // default: a window width not kept or unreadable is the first width, a choice of this browser only
    return WINDOW.first;
  }
}

/// The window beside a view, the console's and that of the flow and of a work, kept at the right of the screen like a page of a binder: a narrow tab
/// stuck to its left edge, which stays on the screen while the window is out of it; a press on the tab slides the
/// window in along the edge, the tab with it, and another slides it back. Its left edge dragged changes its width,
/// which the browser keeps under `widthKey`. It floats over the view, which keeps its whole width under it. When it
/// comes and goes besides the tab is its view's to say (`open`); `label` names it, and `hide` and `show` say what the
/// tab does. A window given `shows`, what it shows, keeps where it is scrolled in the history record from the time it is
/// given (`useKeptPlace`), and brings it back once its content is `drawn` (read, where it is read after the window comes);
/// with no `shows` it keeps nothing.
export function Drawer({
  open,
  onToggle,
  panel,
  label,
  hide,
  show,
  widthKey,
  shows,
  drawn = true,
  children,
}: {
  open: boolean;
  onToggle: () => void;
  panel: RefObject<HTMLElement | null>;
  label: string;
  hide: string;
  show: string;
  widthKey: string;
  shows?: string;
  drawn?: boolean;
  children: ReactNode;
}) {
  const [width, setWidth] = useState(() => keptWindow(widthKey));
  const inner = useRef<HTMLDivElement>(null);
  useKeptPlace(inner, shows, drawn, open);
  // Dragging the left edge: the window keeps its right side and takes the rest, within its least width and most of
  // the screen; the width is kept once the drag ends.
  const drag = (e: Press<HTMLDivElement>) => {
    e.preventDefault();
    const from = e.clientX;
    const was = width;
    let now = was;
    const move = (m: PointerEvent) => {
      now = Math.round(Math.min(window.innerWidth * 0.85, Math.max(WINDOW.least, was + from - m.clientX)));
      setWidth(now);
    };
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      try {
        localStorage.setItem(widthKey, String(now));
      } catch { // default: a browser that refuses the width keeps it for this page only
        // Kept for this page only.
      }
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  };
  return (
    <aside ref={panel} className={open ? 'cw cw-open' : 'cw'} style={{ width }} aria-label={label}>
      <button
        type="button"
        className="cw-tab"
        aria-expanded={open}
        aria-label={open ? hide : show}
        title={open ? hide : show}
        onClick={onToggle}
      >
        {open ? '›' : '‹'}
      </button>
      <div className="cw-edge" title="Drag to change the width" onPointerDown={drag} />
      <div ref={inner} className="cw-inner" aria-hidden={!open} inert={!open}>
        {children}
      </div>
    </aside>
  );
}

/// The colours a status line's dot takes: none; green for done; red for a stop, for the owner or because something
/// failed; orange for a change of a block's meaning; the running colour for running.
export type Tone = 'quiet' | 'added' | 'removed' | 'changed' | 'running';

/// A status line of a panel: a dot in the colour of what it says, a word in semibold, and the facts after it. A line
/// with nothing for the dot to say takes `dot={false}` and draws none.
export function StatusLine({ tone = 'quiet', dot = true, word, children }: {
  tone?: Tone;
  dot?: boolean;
  word: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="status-line">
      {dot && <span className={`dot dot-${tone}`} aria-hidden="true" />}
      <span className="status-word">{word}</span>
      {children !== undefined && <span className="muted">{children}</span>}
    </div>
  );
}

/// A section of a panel: a small semibold label, how many it holds, and what it holds. `last` ends a group of
/// sections with a hairline.
export function PanelPart({ label, count, last, children }: {
  label: ReactNode;
  count?: number;
  last?: boolean;
  children: ReactNode;
}) {
  return (
    <section className={last ? 'panel-part panel-part-last' : 'panel-part'}>
      <h3 className="panel-part-label">
        {label}
        {count !== undefined && <span className="muted mono"> {count}</span>}
      </h3>
      {children}
    </section>
  );
}

/// Which sections of the item's window the owner folded away, by their names, kept in this browser, so that one folded
/// stays folded from item to item and from tab to tab.
const FOLDED = 'console-window-folded';
function foldedNow(): string[] {
  try {
    // default: no list kept is no section folded.
    const kept = JSON.parse(localStorage.getItem(FOLDED) ?? '[]') as unknown;
    return Array.isArray(kept) ? kept.filter((k): k is string => typeof k === 'string') : [];
  } catch { // default: a list kept that cannot be read is no section folded, a choice of this browser only
    return [];
  }
}

/// A work by its number, which opens it with one round of one of its runs chosen.
export function RoundLink({ work, run, round }: { work: number; run: number; round: number }) {
  return (
    <a
      href={hashOf({ view: 'work', work, run, round })}
      className="link mono"
      title="Open the work with this round chosen"
    >{workName(work)}</a>
  );
}

/// A section of the item's window, in every tab of it: a whole row in the accent's colour that names it and folds it
/// away at a press, how many it holds and a muted note beside the name, and under it what it holds. The spaces between
/// the name and what follows it are not drawn, the row's gap being, but keep them apart where the row is read as text.
/// A section `chosen` is one the owner was brought to, as by a link: it is open whatever was kept, stands in the accent's
/// soft light and says in these words, on pointing at it, what the light is; it keeps nothing of its being opened.
/// `section` is the section's element, for the one that scrolls to it.
export function Fold({ title, count, note, children, chosen, section, isNew = false, shut = false, onTurn }: {
  title: string;
  count?: number;
  note?: ReactNode;
  children: ReactNode;
  chosen?: string;
  section?: RefObject<HTMLElement | null>;
  /// Whether what it holds is new to the owner, as the engine says: the word New after its name (`NewMark`). The
  /// ground of what is new lies only under what changed in it (`.cw-md-edit`), never under the whole of it.
  isNew?: boolean;
  /// Whether it is drawn folded at first though the owner has not folded it, as the item's window folds what holds
  /// nothing new; a press opens it as any other, and keeps nothing more of it.
  shut?: boolean;
  /// Told of each press of its head, with whether the section is now open.
  onTurn?: (open: boolean) => void;
}) {
  const [folded, setFolded] = useState(() => chosen === undefined && (shut || foldedNow().includes(title)));
  // A section that becomes the one chosen opens as it is drawn, not in an effect after it: the one that scrolls to it
  // measures the section open.
  const [wasChosen, setWasChosen] = useState(chosen);
  if (wasChosen !== chosen) {
    setWasChosen(chosen);
    if (chosen !== undefined) setFolded(false);
  }
  const turn = () => {
    const now = !folded;
    setFolded(now);
    try {
      const kept = foldedNow().filter((k) => k !== title);
      localStorage.setItem(FOLDED, JSON.stringify(now ? [...kept, title] : kept));
    } catch { // default: a browser that refuses the fold keeps it only where it lets it be
      // Kept only where the browser lets it be.
    }
    onTurn?.(!now);
  };
  return (
    <section
      ref={section}
      className={[
        'cw-fold',
        ...(chosen === undefined ? [] : ['cw-fold-chosen']),
        ...(isNew ? ['cw-fold-new'] : []),
      ].join(' ')}
      title={chosen}
      data-new={isNew ? '' : undefined}
    >
      <button type="button" className="cw-fold-head" aria-expanded={!folded} onClick={turn}>
        <span className="cw-fold-sign" aria-hidden="true">
          <FoldMark open={!folded} />
        </span>
        <span>{title}</span>
        {isNew && (
          <>
            {' '}
            <NewMark />
          </>
        )}
        {count !== undefined && (
          <>
            {' '}
            <span className="cw-fold-count mono">{count}</span>
          </>
        )}
        {note !== undefined && (
          <>
            {' '}
            <span className="cw-fold-note">{note}</span>
          </>
        )}
      </button>
      {!folded && <div className="cw-fold-body">{children}</div>}
    </section>
  );
}

/// The mark of what is new or unread to the owner in an item's window, after the name of a section (`New`) or the writer
/// of a message of the conversation (`Unread`): the word, bold, in the accent's text.
export function NewMark({ word = NEW_WORD }: { word?: string }) {
  return <span className="new-mark">{word}</span>;
}

/// The head of a project's group in a list grouped by project (the works, the observations), outside the group's rows:
/// the project's name, how many things the group holds, and a note on them, such as what its works cost. The whole row
/// is the button that folds the group away and opens it again, as a section of the item's window folds (`Fold`), and it
/// is drawn as that section's head is: in the head's colour, the fold's mark before the name, a line after it to the
/// edge. The name is in the monospace, as a project's name is wherever the page shows it; the group of what belongs to
/// no project is named so, muted. `what` names the things the group holds, as in `works`, for the button to say what it
/// does on pointing at it; `controls` is the id of the rows it folds.
export function ProjectHead({ id, project, what, count, countTitle, note, noteTitle, open, onToggle, controls }: {
  id: string;
  project: string | null;
  what: string;
  count: number;
  /// What the count counts, said on pointing at it: `7 works`.
  countTitle: string;
  note?: ReactNode;
  noteTitle?: string;
  open: boolean;
  onToggle: () => void;
  controls: string;
}) {
  const of = project === null ? `${NO_PROJECT.shown}: ${NO_PROJECT.title}` : project;
  return (
    <h2 className="project-head" id={id}>
      <button
        type="button"
        className="project-fold"
        aria-expanded={open}
        aria-controls={controls}
        title={`${open ? 'Fold' : 'Unfold'} the ${what} of ${of}`}
        onClick={onToggle}
      >
        <span className="project-fold-sign" aria-hidden="true">
          <FoldMark open={open} />
        </span>
        {project === null ? (
          <span className="project-name muted">{NO_PROJECT.shown}</span>
        ) : (
          <span className="project-name mono">{project}</span>
        )}{' '}
        <span className="project-count mono" title={countTitle}>
          {count}
        </span>
        {note !== undefined && (
          <>
            {' '}
            <span className="project-note" title={noteTitle}>
              {note}
            </span>
          </>
        )}
      </button>
    </h2>
  );
}

/// A project's group in a list grouped by project: its head (`ProjectHead`), and under it, while it is open, its rows.
export function ProjectGroup({ open, children, ...head }: Omit<Parameters<typeof ProjectHead>[0], 'id' | 'controls'> & {
  children: ReactNode;
}) {
  const id = useId();
  return (
    <section className="project-group" aria-labelledby={`${id}head`}>
      <ProjectHead id={`${id}head`} controls={`${id}rows`} open={open} {...head} />
      {open && <div id={`${id}rows`}>{children}</div>}
    </section>
  );
}

/// The signs a block's name carries: people write it, the outside writes it, it is shown. Drawn by the page, 12px, in
/// the colour of the text round them.
export type SignName = 'people' | 'outside' | 'shown';

export const SIGN_WORDS: Record<SignName, string> = {
  people: 'people write it',
  outside: 'the outside writes it',
  shown: 'shown on the page',
};

/// A sign: `words` say what it stands for where it stands for more than who writes a block, as in a work's history.
export function Sign({ name, className, words = SIGN_WORDS[name] }: { name: SignName; className?: string; words?: string }) {
  const shape = {
    people: (
      <>
        <circle cx="6" cy="4" r="2.25" />
        <path d="M1.75 11c0-2.5 1.9-4 4.25-4s4.25 1.5 4.25 4" />
      </>
    ),
    outside: (
      <>
        <circle cx="6" cy="6" r="4.75" />
        <path d="M1.25 6h9.5M6 1.25c-2.4 2.6-2.4 6.9 0 9.5M6 1.25c2.4 2.6 2.4 6.9 0 9.5" />
      </>
    ),
    shown: (
      <>
        <path d="M1 6c1.4-2.3 3-3.5 5-3.5s3.6 1.2 5 3.5c-1.4 2.3-3 3.5-5 3.5S2.4 8.3 1 6z" />
        <circle cx="6" cy="6" r="1.5" />
      </>
    ),
  }[name];
  return (
    <svg
      className={className ? `sign ${className}` : 'sign'}
      viewBox="0 0 12 12"
      width="12"
      height="12"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.25"
      role="img"
      aria-label={words}
    >
      <title>{words}</title>
      {shape}
    </svg>
  );
}

/// The arrow's path for each way it points, on a box 12 wide.
const ARROWS = {
  right: 'M1.5 6h9M7 2.5 10.5 6 7 9.5',
  down: 'M6 1.5v9M2.5 7 6 10.5 9.5 7',
  up: 'M6 10.5v-9M2.5 5 6 1.5 9.5 5',
} as const;

/// An arrow that says which way a label's things run, to the right, down or up, drawn by the page as the signs are, in
/// the colour of the words round it; the words say what it means.
export function Arrow({ to }: { to: keyof typeof ARROWS }) {
  return (
    <svg
      className="label-arrow"
      viewBox="0 0 12 12"
      width="12"
      height="12"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.25"
      aria-hidden="true"
    >
      <path d={ARROWS[to]} />
    </svg>
  );
}

/// The mark of a part that folds: a small triangle drawn by the page, to the right while it is folded and turned down
/// while it is open (by `open`, or by the styles where a `details` element folds it), in the colour its place gives it.
export function FoldMark({ open }: { open?: boolean }) {
  return (
    <svg
      className={open ? 'fold-mark fold-open' : 'fold-mark'}
      viewBox="0 0 12 12"
      width="12"
      height="12"
      fill="currentColor"
      aria-hidden="true"
    >
      <path d="M4 2.5v7L9 6z" />
    </svg>
  );
}

/// The matrix's tick, where a cell runs when a test holds or a block is yes, and its cross, where it runs when the
/// block is no, as paths on a box 24 wide: drawn so wherever the page marks a branch so.
export const TICK = 'M5.5 12.5 L10 17 L18.5 7';
export const CROSS = 'M7 7 L17 17 M17 7 L7 17';

/// The stepper's minus and plus, as paths on the same box 24 wide: drawn, not typed, so that they look alike in every
/// font (principle marks-are-drawn-not-typed).
export const MINUS = 'M7 12 L17 12';
export const PLUS = 'M7 12 L17 12 M12 7 L12 17';
