// One agents' program's table of the Levels section: for each level the model its rounds run on, the reasoning effort they
// run at, what the engine counts a million tokens of the model at (for a program that reports no cost of its rounds), and
// the compaction override.
// The head line says whether the program is the one the rounds run with and whether it reports what a round
// costs, and has the button that asks the program again which models it runs. A model is picked among those the program
// says and those the file names, and an effort among those its model runs at. Each box marks itself where it is not the file's, and a value that is wrong is said under the tables.

import {
  SETTINGS_CONTROL_WORDS,
  SETTINGS_KEY_WORDS,
  SETTINGS_LEVEL_WORDS as WORDS,
  SETTINGS_PROGRAM_WORDS,
  fullTime,
} from '../../works/words';
import type { ProgramFacts, ProgramModels } from '../api';
import { ViewTable } from '../parts';
import { FormInput } from './controls';
import { SessionLimit } from './KeyTable';
import { highestAt } from './levels';
import { type Changeable, keyText, problem, type SectionProps } from './model';

/// What a program's table of the Levels section needs besides the keys.
interface ProgramProps extends SectionProps {
  program: ProgramFacts;
  /// How the program stands among the accounts: it is the one the rounds run with, it has accounts but is not that,
  /// it has none; none while the accounts are not read.
  standing: 'using' | 'holds' | 'none' | null;
  /// What the program last said of the models it runs; none where it was not asked.
  said: ProgramModels | null;
  /// Whether it is being asked now.
  asking: boolean;
  onAsk: () => void;
}

/// The model a key of a program's prices is of, where the key is such a price: the program, the model and which price.
export function priceOf(key: string): { program: string; model: string; price: string } | null {
  const found = /^agents\.programs\.([^.]+)\.prices\.(?:"((?:[^"\\]|\\.)*)"|([^."]+))\.(input|cached|output)$/.exec(key);
  if (found === null) return null;
  // default: a quoted model is read as the file writes a string; one that does not read is taken as it stands.
  const model = found[2] === undefined ? found[3] : tryJson(`"${found[2]}"`) ?? found[2];
  return { program: found[1], model, price: found[4] };
}

function tryJson(text: string): string | undefined {
  try {
    return JSON.parse(text) as string;
  } catch { // default: a text that does not read is left to the caller
    return undefined;
  }
}

/// The keys of one program's table the section draws, in the order it draws them: for each level its model, its effort,
/// its prices and its context.
export function programKeys(program: string, levels: string[], keys: Changeable[], valueOf: (c: Changeable) => string): Changeable[] {
  const byKey = new Map(keys.map((c) => [c.key, c]));
  const out: Changeable[] = [];
  for (const level of levels) {
    const model = byKey.get(`agents.programs.${program}.models.${keyText(level)}`);
    if (model !== undefined) out.push(model);
    const effort = byKey.get(`agents.programs.${program}.efforts.${keyText(level)}`);
    if (effort !== undefined) out.push(effort);
    // The prices are the model's: those of a model that an earlier level has are already among the keys.
    out.push(...pricesOf(program, model === undefined ? '' : valueOf(model), byKey).filter((c) => !out.includes(c)));
    const compact = byKey.get(`agents.programs.${program}.compact_at.${keyText(level)}`);
    if (compact !== undefined) out.push(compact);
  }
  return out;
}

/// The three prices of a model of a program, where the keys hold them.
export function pricesOf(program: string, model: string, byKey: Map<string, Changeable>): Changeable[] {
  if (model.trim() === '') return [];
  return ['input', 'cached', 'output'].flatMap((price) => {
    const c = byKey.get(`agents.programs.${program}.prices.${keyText(model.trim())}.${price}`);
    return c === undefined ? [] : [c];
  });
}

/// The models a program's table names: those of its levels as they stand and those the file gives prices of, each once.
function modelsOf(program: string, levels: string[], keys: Changeable[], valueOf: (c: Changeable) => string): string[] {
  const named = [
    ...levels.flatMap((level) => {
      const c = keys.find((k) => k.key === `agents.programs.${program}.models.${keyText(level)}`);
      return c === undefined ? [] : [c.value, valueOf(c)];
    }),
    ...keys.flatMap((c) => {
      const price = priceOf(c.key);
      return price !== null && price.program === program && !c.opened ? [price.model] : [];
    }),
  ];
  return [...new Set(named.map((m) => m.trim()).filter((m) => m !== ''))];
}

/// What a change not saved, or the key, says of a pick on pointing at it.
function pickTip(c: Changeable, value: string): string {
  if (value === c.value) return c.key;
  return SETTINGS_CONTROL_WORDS.inTheFile(c.value === '' ? SETTINGS_CONTROL_WORDS.nothing : c.value, c.key);
}

/// A pick of a level's model or of its reasoning effort: the options, and the value as it stands where it is none of
/// them; a level the file gives none is still to give.
function LevelPick({ c, value, options, wrong, onChange }: {
  c: Changeable;
  value: string;
  options: string[];
  /// What is wrong with the value; none where nothing is.
  wrong?: string | null;
  onChange: (value: string) => void;
}) {
  return (
    <select
      className={value === c.value ? 'select mono' : 'select mono unsaved'}
      aria-label={c.key}
      // default: a pick that is given nothing wrong says its key, or what the file holds.
      title={wrong ?? pickTip(c, value)}
      aria-invalid={typeof wrong === 'string'}
      value={value}
      onChange={(e) => onChange(e.target.value)}
    >
      {!options.includes(value) && <option value={value}>{value === '' ? WORDS.toGive : value}</option>}
      {options.map((o) => (
        <option key={o} value={o}>
          {o}
        </option>
      ))}
    </select>
  );
}

/// A box of one of a model's prices, as the file writes the number.
function PriceBox({ c, value, wrong, onChange }: {
  c: Changeable;
  value: string;
  wrong: string | null;
  onChange: (value: string) => void;
}) {
  const unsaved = value === c.value ? '' : ' unsaved';
  const given = c.opened === true && value.trim() === '';
  let title: string;
  if (wrong !== null) title = wrong;
  else if (given) title = SETTINGS_KEY_WORDS.givenTitle(c.key);
  else if (value === c.value) title = c.key;
  else title = SETTINGS_CONTROL_WORDS.inTheFile(c.value === '' ? SETTINGS_CONTROL_WORDS.nothing : c.value, c.key);
  return (
    <FormInput
      className={`field mono price-box${unsaved}`}
      aria-label={c.key}
      aria-invalid={wrong !== null}
      title={title}
      inputMode="decimal"
      placeholder={given ? WORDS.toGive : undefined}
      value={value}
      onText={onChange}
    />
  );
}

export function ProgramLevels({ page, keys, valueOf, set, named, program, standing, said, asking, onAsk }: ProgramProps) {
  const p = program.name;
  const byKey = new Map(keys.map((c) => [c.key, c]));
  const roundsKey = byKey.get('agents.highest_level');
  // The file has a table of the program where it writes its command.
  const command = byKey.get(`agents.programs.${p}.command`);
  const noTable = command !== undefined && command.leftOut;
  // default: no highest level for rounds among the keys is the top level, which no level is above.
  const roundsAt = roundsKey === undefined ? page.levels.length - 1 : highestAt(valueOf(roundsKey), page.levels);
  // default: a program that was not asked, or has not answered, says no models, and the file's are all there is to pick.
  const reported = said?.models ?? [];
  const models = [...new Set([...reported.map((m) => m.name), ...modelsOf(p, page.levels, keys, valueOf)])];
  let askTip: string;
  if (asking) askTip = WORDS.askingModels(p);
  else if (said === null || said.saidAt === null) askTip = WORDS.refreshTitle(p);
  else askTip = WORDS.refreshedTitle(p, fullTime(said.saidAt));
  // The level whose row draws a model's prices: the first that has the model, as the prices are the model's.
  const firstUse = new Map<string, string>();
  for (const level of page.levels) {
    const c = byKey.get(`agents.programs.${p}.models.${keyText(level)}`);
    const model = c === undefined ? '' : valueOf(c).trim();
    if (model !== '' && !firstUse.has(model)) firstUse.set(model, level);
  }
  const range = SETTINGS_PROGRAM_WORDS.contextRange(p, ...program.compactRange);
  return (
    <div className="program-levels" aria-label={WORDS.programLevels(p)} role="group">
      <div className="program-head">
        <b className="mono">{p}</b>
        {standing === 'using' && <span className="settings-tag strong">{WORDS.inUse}</span>}
        {standing === 'none' && <span className="settings-tag">{WORDS.noAccount}</span>}
        {noTable && (
          <span className="settings-tag" title={WORDS.noTableTitle(p)}>
            {WORDS.noTable}
          </span>
        )}
        <span className="muted small">{program.priced ? WORDS.reportsNoCost : WORDS.reportsCost}</span>
        <button type="button" className="button" disabled={asking} title={askTip} onClick={onAsk}>
          {WORDS.refreshModels}
        </button>
        {said !== null && said.failed !== null && (
          <span className="failed small" role="alert">
            {WORDS.modelsNotSaid(said.failed)}
          </span>
        )}
      </div>
      <ViewTable heads={[WORDS.level, WORDS.model, WORDS.effort, WORDS.prices, WORDS.compactsAt]} shares={[8, 27, 15, 32, 18]} label={`${p} levels`}>
        {page.levels.map((level, at) => {
          const model = byKey.get(`agents.programs.${p}.models.${keyText(level)}`);
          const compact = byKey.get(`agents.programs.${p}.compact_at.${keyText(level)}`);
          const effort = byKey.get(`agents.programs.${p}.efforts.${keyText(level)}`);
          const modelValue = model === undefined ? '' : valueOf(model);
          const prices = pricesOf(p, modelValue, byKey);
          // The efforts the program says the model runs at; a model it says nothing of may run at any.
          const runsAt = reported.find((m) => m.name === modelValue.trim());
          const efforts = runsAt === undefined ? page.efforts : runsAt.efforts;
          const effortValue = effort === undefined ? '' : valueOf(effort);
          const effortWrong = effortValue === '' || efforts.includes(effortValue) ? null : WORDS.notAtEffort(modelValue, effortValue);
          // The level whose row has this model's prices; a level with no model has none.
          const first = firstUse.get(modelValue.trim());
          const rowUnsaved = [model, effort, compact, ...prices].some((c) => c !== undefined && valueOf(c) !== c.value);
          const above = roundsAt >= 0 && at > roundsAt;
          const wrongOf = (c: Changeable) => (valueOf(c) === c.value ? null : problem(c, valueOf(c), named));
          return (
            <tr key={level} className={above ? 'above-rounds' : undefined}>
              <td
                className={rowUnsaved ? 'mono dimmable unsaved-row' : 'mono dimmable'}
                title={above ? WORDS.noRoundHere(level, page.levels[roundsAt]) : undefined}
              >
                {level}
              </td>
              <td>
                {model !== undefined && (
                  <LevelPick c={model} value={modelValue} options={models} onChange={(v) => set(model.key, v)} />
                )}
              </td>
              <td>
                {effort !== undefined && (
                  <LevelPick
                    c={effort}
                    value={effortValue}
                    options={efforts}
                    wrong={effortWrong}
                    onChange={(v) => set(effort.key, v)}
                  />
                )}
              </td>
              {program.priced ? (
                <td>
                  {first === undefined || first === level || prices.length === 0 ? (
                    <span className="price-boxes">
                      {prices.map((c) => (
                        <PriceBox key={c.key} c={c} value={valueOf(c)} wrong={wrongOf(c)} onChange={(v) => set(c.key, v)} />
                      ))}
                    </span>
                  ) : (
                    <span className="muted small" title={WORDS.pricesAbove(first)}>
                      {WORDS.pricesAsLevel(first)}
                    </span>
                  )}
                </td>
              ) : (
                <td className="muted" title={WORDS.priceReported(p)}>
                  —
                </td>
              )}
              <td>
                {compact !== undefined && (
                  <SessionLimit
                    c={compact}
                    value={valueOf(compact)}
                    wrong={wrongOf(compact)}
                    hint={WORDS.modelDefault}
                    help={`${WORDS.compactTip} ${range}`}
                    onChange={(v) => set(compact.key, v)}
                  />
                )}
              </td>
            </tr>
          );
        })}
      </ViewTable>
    </div>
  );
}
