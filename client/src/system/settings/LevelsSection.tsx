// The Levels section of the Settings view: a table of the levels (the highest level of items and of rounds, what the lines
// above their item run at, what each level's rounds took in the last 7 days, what each level is for and when to start fresh) over a table for each
// agents' program (its model, its reasoning effort, its prices where it reports no cost, and its compaction override, for
// each level), the programs side by side where the window is wide. What is typed goes to the draft of the frame; a value that is
// wrong is said under the tables, by its key.

import { useCallback, useEffect, useRef, useState } from 'react';

import { useChanges, useReading } from '../../works/source';
import { SETTINGS_LEVEL_WORDS as WORDS } from '../../works/words';
import { type ProgramModels, useSystemSource } from '../api';
import { LevelsTable, type Week } from './LevelsTable';
import { Problems } from './KeyTable';
import { keyText, type Label, problemsOf, type SectionProps, sectionOf } from './model';
import { priceOf, ProgramLevels, programKeys } from './ProgramLevels';
import { SettingsTwo } from './SettingsTwo';

/// How long the last 7 days are, in milliseconds.
const WEEK_MS = 7 * 24 * 60 * 60 * 1000;

/// What a program's key of a level is called in the list of what is not saved, by the table of the program it is in.
const LEVEL_KEYS = { models: WORDS.modelWhat, efforts: WORDS.effortWhat, compact_at: WORDS.compactsWhat };

/// The keys of the section the page names in the list of what is not saved, in the order the section draws them: the
/// highest levels, then each program's keys by level.
export function levelsLabels(page: SectionProps['page'], keys: SectionProps['keys'], valueOf: SectionProps['valueOf']): Label[] {
  const labels: Label[] = [];
  const has = (key: string) => keys.some((c) => c.key === key);
  if (has('items.highest_level')) labels.push({ key: 'items.highest_level', label: WORDS.itemsLabel });
  if (has('agents.highest_level')) labels.push({ key: 'agents.highest_level', label: WORDS.roundsLabel });
  for (const level of page.levels) {
    const key = `agents.levels.${keyText(level)}.desc`;
    if (has(key)) labels.push({ key, label: WORDS.levelLabel(level) });
    const limit = `agents.levels.${keyText(level)}.new_session_at`;
    if (has(limit)) labels.push({ key: limit, label: WORDS.newSessionLabel(level) });
  }
  const PRICES = { input: 'in', cached: 'cached', output: 'out' } as const;
  for (const program of page.programs) {
    for (const c of programKeys(program.name, page.levels, keys, valueOf)) {
      const price = priceOf(c.key);
      const level = /\.(models|efforts|compact_at)\.([^.]+)$/.exec(c.key);
      if (price !== null) {
        labels.push({ key: c.key, label: WORDS.priceLabel(price.model, PRICES[price.price as keyof typeof PRICES]) });
      } else if (level !== null) {
        const what = LEVEL_KEYS[level[1] as keyof typeof LEVEL_KEYS];
        labels.push({ key: c.key, label: WORDS.programLevelLabel(program.name, level[2], what) });
      }
    }
  }
  return labels;
}

export function LevelsSection(props: SectionProps) {
  const { page, keys, valueOf, named } = props;
  const source = useSystemSource();
  const loadAccounts = useCallback(() => source.loadAccounts(), [source]);
  const accounts = useReading(loadAccounts);
  useChanges((changed) => {
    if (changed.accounts) accounts.read();
  }, accounts.read);
  const loadWeek = useCallback(() => source.loadSystem([Date.now() - WEEK_MS]), [source]);
  const spent = useReading(loadWeek);
  let week: Week;
  if (spent.value !== null) week = { kind: 'read', byLevel: spent.value.byLevel, failed: spent.failed };
  else if (spent.failed !== null) week = { kind: 'failed', why: spent.failed };
  else week = { kind: 'reading' };

  // What each program said of its models as this page had it asked, which is later than what the page was read with; and
  // the programs being asked now.
  const [answers, setAnswers] = useState<Record<string, ProgramModels | undefined>>({});
  const [asking, setAsking] = useState<string[]>([]);
  const saidOf = (program: string): ProgramModels | null =>
    // default: a program neither asked from this page nor before it was read has said nothing.
    answers[program] ?? page.models.find((m) => m.program === program) ?? null;
  const ask = (program: string) => {
    const before = saidOf(program);
    setAsking((now) => [...now, program]);
    void source
      .askModels(program)
      // default: an asking that fails leaves the models said before it, with why, which stands beside the button.
      .catch((e: unknown): ProgramModels => ({
        program,
        models: before === null ? [] : before.models,
        saidAt: before === null ? null : before.saidAt,
        failed: e instanceof Error ? e.message : String(e),
      }))
      .then((said) => {
        setAnswers((all) => ({ ...all, [program]: said }));
        setAsking((now) => now.filter((p) => p !== program));
      });
  };
  // A program the file has a table of, which nobody asked since the engine started, is asked once as the page opens.
  const opened = useRef(false);
  useEffect(() => {
    if (opened.current) return;
    opened.current = true;
    for (const { name } of page.programs) {
      const command = keys.find((c) => c.key === `agents.programs.${name}.command`);
      if (command !== undefined && !command.leftOut && saidOf(name) === null) ask(name);
    }
  });

  // How each program stands among the accounts: known only once they are read.
  const standingOf = (program: string) => {
    if (accounts.value === null) return null;
    const using = accounts.value.accounts.find((a) => a.name === accounts.value?.inUse);
    if (using?.program === program) return 'using' as const;
    return accounts.value.accounts.some((a) => a.program === program) ? ('holds' as const) : ('none' as const);
  };
  const tables = page.programs.map((program) => (
    <ProgramLevels
      key={program.name}
      {...props}
      program={program}
      standing={standingOf(program.name)}
      said={saidOf(program.name)}
      asking={asking.includes(program.name)}
      onAsk={() => ask(program.name)}
    />
  ));
  // The keys the section draws, which what is wrong with is said for.
  const drawn = keys.filter((c) => sectionOf(c.key) === 'levels');
  return (
    <>
      <LevelsTable {...props} week={week} />
      <div className="program-tables">
        <div className="muted small">{WORDS.sessionLimits}</div>
        {tables.length === 2 ? (
          <SettingsTwo first={tables[0]} second={tables[1]} widthKey="settings-levels-programs" />
        ) : (
          tables.map((t) => (
            <div key={t.key} className="program-table-one">
              {t}
            </div>
          ))
        )}
      </div>
      <Problems list={problemsOf(drawn, valueOf, named)} />
    </>
  );
}
