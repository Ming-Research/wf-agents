// The table of the levels in the Levels section: for each level the highest level of items and of rounds as two columns of
// radios, each with a line of range from the first level to the one taken; what the lines that run above their item run
// at; what the level's rounds took in the last 7 days; and what the level is for. A radio the engine would refuse is
// grey and says why on pointing; a level no round runs at is drawn with its number and description faint.

import { SETTINGS_CONTROL_WORDS, SETTINGS_LEVEL_WORDS as WORDS } from '../../works/words';
import type { LevelSpent } from '../api';
import { ViewTable } from '../parts';
import { FormInput } from './controls';
import { SessionLimit } from './KeyTable';
import { groupsOf, highestAt, itemsOff, rangeOf, type Reach, roundsOff, runsAt } from './levels';
import { type Changeable, keyText, problem, type SectionProps } from './model';

/// What the last 7 days gave, as the table says it of each level: the spend of each level that ran, or why none is known.
export type Week = { kind: 'reading' } | { kind: 'read'; byLevel: LevelSpent[]; failed: string | null } | { kind: 'failed'; why: string };

/// A highest level as the file has it and as it stands now, and the key's own state.
interface Highest {
  c: Changeable | undefined;
  /// Its value now, as the box holds it: empty where the file leaves it out and the owner has not taken one.
  value: string;
  /// Where it stands now among the levels.
  at: number;
  /// Where it stands in the file.
  file: number;
}

function highestOf(c: Changeable | undefined, valueOf: (c: Changeable) => string, levels: string[]): Highest {
  // default: no such key among the keys is the top level, which the engine takes for a key left out.
  if (c === undefined) return { c, value: '', at: levels.length - 1, file: levels.length - 1 };
  const value = valueOf(c);
  return { c, value, at: highestAt(value, levels), file: highestAt(c.value, levels) };
}

export function LevelsTable({ page, keys, valueOf, set, week, named }: SectionProps & { week: Week }) {
  const levels = page.levels;
  const byKey = new Map(keys.map((c) => [c.key, c]));
  const items = highestOf(byKey.get('items.highest_level'), valueOf, levels);
  const rounds = highestOf(byKey.get('agents.highest_level'), valueOf, levels);
  const start = byKey.get('items.default_level');
  // default: no level a new item starts at among the keys, or one that is no level, holds no radio back.
  const defaultAt = start === undefined ? -1 : levels.indexOf(valueOf(start));
  const reach: Reach = { items: items.at, rounds: rounds.at };
  const fileReach: Reach = { items: items.file, rounds: rounds.file };
  const groups = groupsOf(page.raisedLines);
  const names = page.raisedLines.map((r) => r.line).join(', ');
  // Why the last 7 days are not known: the read failed, or a read again failed with the earlier answer still shown.
  const notRead = week.kind === 'failed' ? week.why : week.kind === 'read' ? week.failed : null;
  const heads = [
    WORDS.level,
    { head: WORDS.itemsUpTo, title: WORDS.itemsHead },
    { head: WORDS.roundsUpTo, title: WORDS.roundsHead },
    ...(groups.length === 0
      ? []
      : [
          {
            head: (
              <>
                <span className="mono">{names}</span> {WORDS.runAt}
              </>
            ),
            title: WORDS.runAtHead,
          },
        ]),
    {
      head: (
        <>
          {WORDS.lastWeek}
          {notRead !== null ? (
            <span className="failed small" role="alert" title={WORDS.notRead(notRead)}>
              {' '}
              {WORDS.notReadTag}
            </span>
          ) : null}
        </>
      ),
    },
    WORDS.whatFor,
    { head: WORDS.newSessionAt, title: WORDS.newSessionTip },
  ];
  const shares = groups.length === 0 ? [6, 9, 10, 18, 45, 12] : [5, 8, 9, 25, 15, 26, 12];
  return (
    <ViewTable heads={heads} shares={shares} label={WORDS.tableLabel}>
      {levels.map((level, at) => {
        const above = rounds.at >= 0 && at > rounds.at;
        const description = byKey.get(`agents.levels.${keyText(level)}.desc`);
        const limit = byKey.get(`agents.levels.${keyText(level)}.new_session_at`);
        const said = description === undefined ? '' : valueOf(description);
        const itemsTaken = items.at === at;
        const roundsTaken = rounds.at === at;
        const moved =
          (itemsTaken && items.c !== undefined && items.value !== items.c.value) ||
          (roundsTaken && rounds.c !== undefined && rounds.value !== rounds.c.value) ||
          (description !== undefined && said !== description.value) ||
          (limit !== undefined && valueOf(limit) !== limit.value);
        return (
          <tr key={level} className={above ? 'above-rounds' : undefined}>
            <td
              className={moved ? 'mono dimmable unsaved-row' : 'mono dimmable'}
              title={above ? WORDS.noRoundHere(level, levels[rounds.at]) : undefined}
            >
              {level}
            </td>
            <RadioCell
              kind="items"
              level={level}
              at={at}
              levels={levels}
              highest={items}
              off={itemsOff(at, reach, defaultAt, levels)}
              onTake={(c) => set(c.key, level)}
            />
            <RadioCell
              kind="rounds"
              level={level}
              at={at}
              levels={levels}
              highest={rounds}
              off={roundsOff(at, reach, levels)}
              onTake={(c) => set(c.key, level)}
            />
            {groups.length > 0 && (
              <td>
                <RunAt at={at} groups={groups} levels={levels} reach={reach} fileReach={fileReach} multiple={groups.length > 1} />
              </td>
            )}
            <td>
              <Spent level={level} week={week} />
            </td>
            <td className="muted dimmable">
              {description !== undefined && (
                <FormInput
                  className={said === description.value ? 'field desc-box' : 'field desc-box unsaved'}
                  aria-label={description.key}
                  title={said === description.value ? said : SETTINGS_CONTROL_WORDS.inTheFile(description.value, description.key)}
                  value={said}
                  onText={(text) => set(description.key, text)}
                />
              )}
            </td>
            <td>
              {limit !== undefined && (
                <SessionLimit
                  c={limit}
                  value={valueOf(limit)}
                  wrong={valueOf(limit) === limit.value ? null : problem(limit, valueOf(limit), named)}
                  hint={WORDS.keepSession}
                  help={WORDS.newSessionTip}
                  onChange={(v) => set(limit.key, v)}
                />
              )}
            </td>
          </tr>
        );
      })}
    </ViewTable>
  );
}

/// The cell of a level in a column of radios: the radio, on a round ground that the line of range runs behind, and the tag
/// that says the file leaves the highest level out, beside the one taken.
function RadioCell({ kind, level, at, levels, highest, off, onTake }: {
  kind: 'items' | 'rounds';
  level: string;
  at: number;
  levels: string[];
  highest: Highest;
  off: string | null;
  onTake: (c: Changeable) => void;
}) {
  const range = rangeOf(at, highest.at);
  const taken = highest.at === at;
  const unsaved = taken && highest.c !== undefined && highest.value !== highest.c.value;
  const words = kind === 'items' ? WORDS.itemsAt(levels[0], level) : WORDS.roundsAt(levels[0], level);
  const c = highest.c;
  return (
    <td className={range === null ? undefined : `range range-${range}`}>
      <span className={unsaved ? 'radio-ground unsaved' : 'radio-ground'}>
        <input
          type="radio"
          name={`${kind}-highest`}
          aria-label={`${kind === 'items' ? WORDS.itemsUpTo : WORDS.roundsUpTo} ${level}`}
          checked={taken}
          disabled={c === undefined || off !== null}
          // default: a radio that can be taken says what taking it does; one that cannot says why.
          title={off ?? words}
          onChange={() => c !== undefined && onTake(c)}
        />
      </span>
      {taken && c !== undefined && c.leftOut && highest.value === c.value && (
        <span className="settings-tag" title={WORDS.fileLeavesOutTitle}>
          {WORDS.fileLeavesOut}
        </span>
      )}
    </td>
  );
}

/// What the lines that run above their item run at, for an item at this level: the level they get, the level they asked
/// for where rounds go no higher, and, where a change not saved moves it, the level it was before.
function RunAt({ at, groups, levels, reach, fileReach, multiple }: {
  at: number;
  groups: { above: number; lines: string[] }[];
  levels: string[];
  reach: Reach;
  fileReach: Reach;
  multiple: boolean;
}) {
  if (at > reach.items) {
    return (
      <span className="muted small" title={WORDS.noItemHere}>
        —
      </span>
    );
  }
  if (at === levels.length - 1) {
    return (
      <span className="muted small" title={WORDS.noLevelAbove(levels[at])}>
        —
      </span>
    );
  }
  return (
    <>
      {groups.map(({ above, lines }) => {
        const now = runsAt(at, above, reach, levels);
        const before = runsAt(at, above, fileReach, levels);
        const moved = at <= fileReach.items && now.up !== before.up;
        return (
          <span key={above} className="run-at" title={lines.join(', ')}>
            {multiple && <span className="muted small">{lines.join(', ')} </span>}
            <span className="mono">{levels[now.up]}</span>
            {moved ? (
              <span className="old mono" title={WORDS.before}>
                {levels[before.up]}
              </span>
            ) : (
              now.up < now.want && (
                <span className="settings-tag" title={WORDS.heldDownTitle(levels[reach.rounds])}>
                  {WORDS.heldDown(levels[now.want])}
                </span>
              )
            )}
          </span>
        );
      })}
    </>
  );
}

/// What a level's rounds took in the last 7 days.
function Spent({ level, week }: { level: string; week: Week }) {
  if (week.kind === 'reading') {
    return (
      <span className="muted" title={WORDS.reading}>
        …
      </span>
    );
  }
  if (week.kind === 'failed') {
    return (
      <span className="muted" title={WORDS.notRead(week.why)}>
        —
      </span>
    );
  }
  const took = week.byLevel.find((l) => l.level === level)?.spent;
  return (
    <span className="mono num">{took === undefined ? WORDS.spent(0, 0) : WORDS.spent(took.usdMicros, took.rounds)}</span>
  );
}
