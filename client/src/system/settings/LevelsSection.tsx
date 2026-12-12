// The Levels section of the Settings view: each program's model, prices and context for each level, and the highest
// levels. Here as the file writes them, each key a row with its box; the section is drawn anew as a table of levels by its
// own item.

import { ViewTable } from '../parts';
import { compactTitle, KEY_SHARES, KeyRow, Problems } from './KeyTable';
import { choicesOf, type Label, problemsOf, type SectionProps, sectionOf } from './model';

/// The keys of the section, each named by its key, in the order the page lists them.
export function levelsLabels(keys: SectionProps['keys']): Label[] {
  return keys.filter((c) => sectionOf(c.key) === 'levels').map((c) => ({ key: c.key, label: c.key }));
}

export function LevelsSection({ page, keys, valueOf, set, named }: SectionProps) {
  const own = keys.filter((c) => sectionOf(c.key) === 'levels');
  return (
    <>
      <ViewTable heads={['Key', 'Value', 'The engine runs with']} shares={KEY_SHARES} label="The settings the page changes">
        {own.map((c) => (
          <KeyRow
            key={c.key}
            c={c}
            value={valueOf(c)}
            choices={choicesOf(c, named)}
            title={compactTitle(c, page.programs)}
            onChange={(v) => set(c.key, v)}
          />
        ))}
      </ViewTable>
      <Problems list={problemsOf(own, valueOf, named)} />
    </>
  );
}
