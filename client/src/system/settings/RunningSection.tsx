// The Running section of the Settings view: how many rounds of each project run at once, and what a work may spend. Here
// as the file writes them, each key a row with its box; the section is drawn anew by its own item.

import { ViewTable } from '../parts';
import { KEY_SHARES, KeyRow, Problems } from './KeyTable';
import { choicesOf, type Label, problemsOf, type SectionProps, sectionOf } from './model';

const MONEY: Record<string, string> = {
  'agents.work_budget_usd': 'Each work may spend',
  'agents.let_on_allowance_usd': 'Each let-on adds',
};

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

export function RunningSection({ keys, valueOf, set, named }: SectionProps) {
  const own = keys.filter((c) => sectionOf(c.key) === 'running');
  return (
    <>
      <ViewTable heads={['Key', 'Value', 'The engine runs with']} shares={KEY_SHARES} label="The settings of the running the page changes">
        {own.map((c) => (
          <KeyRow key={c.key} c={c} value={valueOf(c)} choices={choicesOf(c, named)} onChange={(v) => set(c.key, v)} />
        ))}
      </ViewTable>
      <Problems list={problemsOf(own, valueOf, named)} />
    </>
  );
}
