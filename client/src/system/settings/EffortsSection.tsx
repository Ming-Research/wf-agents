// The Reasoning effort section of the Settings view: the effort each agents' cell of a flow runs its rounds at, for
// each level. One flow is shown at a time, picked in the switch over the table, which leaves out a flow with no such
// cell: a row for each level, a column for each cell. A box the file sets nothing for shows the effort the flow's own
// file sets, muted; its list gives that back, or sets another.

import { type CSSProperties, useState } from 'react';

import { Switch } from '../../parts';
import { SETTINGS_CONTROL_WORDS, SETTINGS_EFFORT_WORDS as words, SETTINGS_LEVEL_WORDS } from '../../works/words';
import type { AgentCell, FlowCells, SettingsPage } from '../api';
import { ViewTable } from '../parts';
import { highestAt } from './levels';
import { type Changeable, effortKey, type Label, type SectionProps } from './model';

/// The keys of the section the page names in the list of what is not saved: each flow's cells in order, by level.
export function effortsLabels(page: SettingsPage): Label[] {
  return page.flows.flatMap((flow) =>
    flow.cells.flatMap((cell) =>
      page.levels.map((level) => ({
        key: effortKey(flow.name, cell.id, level),
        label: words.label(flow.name, cell.id, level),
      })),
    ),
  );
}

/// The flows with an effort to set: those with an agent's cell.
const settable = (flows: FlowCells[]) => flows.filter((flow) => flow.cells.length > 0);

/// The flow shown first: the one with the most agents' cells, the first of those with as many; none where no flow has any.
export function firstFlow(flows: FlowCells[]): FlowCells | undefined {
  return settable(flows).reduce<FlowCells | undefined>(
    (most, flow) => (most === undefined || flow.cells.length > most.cells.length ? flow : most),
    undefined,
  );
}

export function EffortsSection({ page, keys, valueOf, set }: SectionProps) {
  const [picked, setPicked] = useState<string | null>(null);
  // default: before the owner picks a flow, or where the one picked is gone, the first one is shown.
  const flow = settable(page.flows).find((f) => f.name === picked) ?? firstFlow(page.flows);
  if (flow === undefined) return <p className="muted small">{words.noFlow}</p>;
  const byKey = new Map(keys.map((c) => [c.key, c]));
  const highest = byKey.get('agents.highest_level');
  const rounds = highestAt(highest === undefined ? '' : valueOf(highest), page.levels);
  return (
    <>
      <div className="efforts-line">
        <Switch
          label={words.flow}
          value={flow.name}
          onChange={setPicked}
          choices={settable(page.flows).map((f) => ({ value: f.name, name: f.name, title: words.flowTitle(f.name) }))}
        />
        <span className="muted small">{words.note}</span>
      </div>
      <div className="efforts" style={{ '--efforts-columns': flow.cells.length + 1 } as CSSProperties}>
        <ViewTable
          label={words.table(flow.name)}
          shares={[1, ...flow.cells.map(() => 1)]}
          heads={[words.level, ...flow.cells.map((cell) => ({ head: <span className="mono">{cell.id}</span>, title: cell.title }))]}
        >
          {page.levels.map((level, at) => {
            const above = rounds >= 0 && at > rounds;
            const boxes = flow.cells.map((cell) => ({ cell, c: byKey.get(effortKey(flow.name, cell.id, level)) }));
            const moved = boxes.some(({ c }) => c !== undefined && valueOf(c) !== c.value);
            return (
              <tr key={level} className={above ? 'above-rounds' : undefined}>
                <td
                  className={moved ? 'mono dimmable unsaved-row' : 'mono dimmable'}
                  title={above ? SETTINGS_LEVEL_WORDS.noRoundHere(level, page.levels[rounds]) : undefined}
                >
                  {level}
                </td>
                {boxes.map(({ cell, c }) => (
                  <td key={cell.id} className="dimmable">
                    {c !== undefined && (
                      <EffortBox c={c} cell={cell} level={level} efforts={page.efforts} value={valueOf(c)} onChange={(v) => set(c.key, v)} />
                    )}
                  </td>
                ))}
              </tr>
            );
          })}
        </ViewTable>
      </div>
    </>
  );
}

/// The effort of a cell at a level: the flow's own, muted, where the file sets none, or the one set.
function EffortBox({ c, cell, level, efforts, value, onChange }: {
  c: Changeable;
  cell: AgentCell;
  level: string;
  efforts: string[];
  /// The effort set; empty where the flow's own stands.
  value: string;
  onChange: (value: string) => void;
}) {
  // default: a cell whose file sets no effort runs at the agents' program's.
  const own = cell.effort ?? words.programs;
  const said = (v: string) => (v === '' ? words.flowsOwn(own) : v);
  const tip = value === c.value ? c.key : SETTINGS_CONTROL_WORDS.inTheFile(said(c.value), c.key);
  const classes = ['select mono', ...(value === '' ? ['flows-own'] : []), ...(value === c.value ? [] : ['unsaved'])];
  return (
    <select
      className={classes.join(' ')}
      aria-label={c.key}
      title={words.boxTitle(cell.title, level, said(value), tip)}
      value={value}
      onChange={(e) => onChange(e.target.value)}
    >
      <optgroup label={words.ownGroup}>
        <option value="">{own}</option>
      </optgroup>
      <optgroup label={words.setGroup}>
        {efforts.map((effort) => (
          <option key={effort} value={effort}>
            {effort}
          </option>
        ))}
      </optgroup>
    </select>
  );
}
