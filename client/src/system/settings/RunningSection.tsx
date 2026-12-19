// The Running section of the Settings view: how many rounds of each project may run at once and how many do now, and what a
// work may spend. Two blocks, side by side where the window is wide: the table of the projects' slots, each with the
// rounds under way of them as the engine says now, and the two amounts of money with what works have spent lately beside
// the first.

import { useCallback, useEffect, useRef } from 'react';

import { Meter } from '../../parts';
import type { Engine } from '../../works-api';
import { useEngine, useReading } from '../../works/source';
import { SETTINGS_RUNNING_WORDS as words } from '../../works/words';
import { type SettingsPage, useSystemSource, type WorksSpent } from '../api';
import { ViewTable } from '../parts';
import { Field, Stepper, TextBox, Unit } from './controls';
import { Problems } from './KeyTable';
import {
  addedSlots,
  type Changeable,
  type Label,
  lacksTable,
  problem,
  problemsOf,
  rangeOf,
  type SectionProps,
  sectionOf,
  slotsLeast,
} from './model';
import { SettingsTwo } from './SettingsTwo';

const MONEY: Record<string, string> = {
  'agents.work_budget_usd': words.budget,
  'agents.let_on_allowance_usd': words.letOn,
};

/// How many parts of the width of the table the project, the slots and what is in use take.
const SHARES = [3, 3, 4];

/// What the page keeps of the slots of a project beside the engine's own least: the most its stepper goes to.
const SLOTS_MOST = 50;

/// How many days back the works that spent are counted: what is asked of the engine and what the sentences say.
const SPENT_DAYS = 7;

/// The keys of the section, each named as the section names it, in the order the page lists them.
export function runningLabels(keys: SectionProps['keys']): Label[] {
  return keys
    .filter((c) => sectionOf(c.key) === 'running')
    .map((c) => ({
      key: c.key,
      // default: a key of slots is named by its project, as the section's own words do not name it.
      label: MONEY[c.key] ?? (c.project === undefined ? c.key : `${c.project} slots`),
    }));
}

/// A number typed in a box, or nothing where it is no number.
const countOf = (text: string): number => (/^\d+$/.test(text.trim()) ? Number(text) : 0);

export function RunningSection({ page, keys, valueOf, set, named, added, setAdded }: SectionProps) {
  const own = keys.filter((c) => sectionOf(c.key) === 'running');
  const slots = own.filter((c) => c.project !== undefined);
  const money = own.filter((c) => c.project === undefined);
  const engine = useEngine();
  const least = slotsLeast(keys);
  const rows = [
    ...slots.map((c) => ({
      name: c.project as string,
      c,
      value: valueOf(c),
      onChange: (v: string) => set(c.key, v),
      added: false,
      off: lacksTable(page, c.project as string) ? words.noTable(c.project as string) : undefined,
    })),
    ...added.map((a) => {
      const c = addedSlots(a, least);
      return {
        name: a.name.trim() === '' ? words.unnamed : a.name.trim(),
        c,
        value: a.slots,
        onChange: (v: string) => setAdded(a.id, 'slots', v),
        added: true,
        off: undefined,
      };
    }),
  ];
  const state = engineState(engine);
  const taken = (project: string) => state.engine?.slots.find((s) => s.project === project);
  // Every project the engine runs counts, the table's or not: the total is how many slots are taken now.
  const inUse = state.engine === null ? 0 : state.engine.slots.reduce((sum, s) => sum + s.taken, 0);
  return (
    <SettingsTwo
      widthKey="settings-running"
      first={
        <>
          <ViewTable heads={[words.project, words.slots, words.inUseNow]} shares={SHARES} label={words.tableLabel}>
            {rows.map((r) => (
              <tr key={r.c.key}>
                <td className={r.added || r.value !== r.c.value ? 'mono unsaved-row' : 'mono'} title={r.name}>
                  {r.name}
                </td>
                <td>
                  <Stepper
                    c={r.c}
                    value={r.value}
                    step={1}
                    range={rangeOf(r.c, keys, valueOf, { min: 0, max: SLOTS_MOST })}
                    // default: a project added is no key of the file, so the file has nothing to say beside it.
                    title={r.added ? words.notRunTitle : undefined}
                    off={r.off}
                    onChange={r.onChange}
                  />
                </td>
                <td>{r.added ? <NotRun /> : <InUse state={state} slots={taken(r.name)} />}</td>
              </tr>
            ))}
            <tr>
              <td title={words.allTitle}>{words.allProjects}</td>
              <td className="mono">
                <span className="settings-total">{rows.reduce((sum, r) => sum + countOf(r.value), 0)}</span>
              </td>
              <td>
                <InUseTotal state={state} total={inUse} />
              </td>
            </tr>
          </ViewTable>
          <Problems list={problemsOf(slots, valueOf, named)} />
        </>
      }
      second={
        <>
          <h4 className="view-sub label settings-sub">{words.spending}</h4>
          {money.map((c) => (
            <MoneyField key={c.key} c={c} value={valueOf(c)} set={set} named={named} page={page} />
          ))}
        </>
      }
    />
  );
}

/// What the page knows of the engine's state: it, where read; and what stands in a cell for it where it is not.
type EngineState =
  | { kind: 'read'; engine: Engine }
  | { kind: 'reading'; engine: null }
  | { kind: 'failed'; engine: null; why: string };

function engineState(engine: ReturnType<typeof useEngine>): EngineState {
  // A read that failed is said so, whatever was read before it: the numbers it left would pass for the engine's now.
  if (engine.failed !== null) return { kind: 'failed', engine: null, why: engine.failed };
  if (engine.value === null) return { kind: 'reading', engine: null };
  return { kind: 'read', engine: engine.value };
}

/// What stands in the cell of a project the engine does not run: it runs once saved and the engine has started again.
function NotRun() {
  return (
    <span className="muted" title={words.notRunTitle}>
      {words.notRun}
    </span>
  );
}

/// What stands where the engine's state is not read: that it is being read, or that it could not be, with why.
function NotRead({ state }: { state: Exclude<EngineState, { kind: 'read' }> }) {
  return state.kind === 'reading' ? (
    <span className="table-read">{words.reading}</span>
  ) : (
    <span className="failed" title={words.notReadTitle(state.why)}>
      {words.notRead}
    </span>
  );
}

/// How many of a project's slots are taken by rounds under way now, as the engine says: a meter and the count; or that the
/// engine does not run the project; or that its state is not read.
function InUse({ state, slots }: { state: EngineState; slots: Engine['slots'][number] | undefined }) {
  if (state.kind !== 'read') return <NotRead state={state} />;
  if (slots === undefined) return <NotRun />;
  return (
    <>
      {/* None taken is an empty meter, of no slots too; any taken of none fills it, as more taken than there are does. */}
      <Meter share={slots.taken === 0 ? 0 : slots.taken / slots.slots} tone="neutral" label={words.usedTitle} />
      <span className="mono muted">{words.usedOf(slots.taken, slots.slots)}</span>
    </>
  );
}

/// How many slots of all the projects are taken now.
function InUseTotal({ state, total }: { state: EngineState; total: number }) {
  if (state.kind !== 'read') return <NotRead state={state} />;
  return <span className="mono muted">{words.inUse(total)}</span>;
}

/// A row of the money of the section: its label, a box for the dollars after the `$` that stands outside it, and what is
/// said of it under.
function MoneyField({ c, value, set, named, page }: {
  c: Changeable;
  value: string;
  set: SectionProps['set'];
  named: SectionProps['named'];
  page: SettingsPage;
}) {
  const budget = c.key === 'agents.work_budget_usd';
  return (
    <Field
      c={c}
      value={value}
      // default: a key the section has no words for is named by its key, as every box of the page is.
      label={MONEY[c.key] ?? c.key}
      // A value as the file has it is no fault of what was typed.
      problem={value === c.value ? null : problem(c, value, named)}
      note={budget ? <SpentNote asOf={page} /> : words.letOnNote}
    >
      <Unit>$</Unit>
      <TextBox c={c} value={value} short onChange={(v) => set(c.key, v)} />
    </Field>
  );
}

/// What the works that ended a round in the last days spent in all their lives: read as the page's settings are, and again
/// each time they are (`asOf`); the figures that tell what a budget is for, said where they are not read as well.
function SpentNote({ asOf }: { asOf: SettingsPage }) {
  const source = useSystemSource();
  // The wrapping tells a read that found no work from one not made yet.
  const load = useCallback(async () => ({ spent: await source.loadWorksSpent(SPENT_DAYS) }), [source]);
  const { value, failed, read } = useReading(load);
  // The first read is the hook's own; the figures are read again each time the settings are.
  const seen = useRef(asOf);
  useEffect(() => {
    if (seen.current === asOf) return;
    seen.current = asOf;
    read();
  }, [asOf, read]);
  if (failed !== null) {
    return (
      <span className="failed" role="status">
        {words.spentNotRead(failed)}
      </span>
    );
  }
  if (value === null) return <span role="status">{words.spentReading}</span>;
  return <span role="status">{spentWords(value.spent)}</span>;
}

function spentWords(spent: WorksSpent | null): string {
  if (spent === null) return words.noWork(SPENT_DAYS);
  const said = words.spentSentence(spent, SPENT_DAYS);
  return spent.unpricedWorks > 0 ? `${said} ${words.unpricedNote(spent.unpricedWorks)}` : said;
}
