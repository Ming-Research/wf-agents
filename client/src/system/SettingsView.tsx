// The Settings view: the installation's settings in six sections, each in its own file under settings/: the accounts
// the agents run under, which change at once, but for their usage ceilings, which are saved with the page; the levels;
// the reasoning effort of each cell by level; how much runs at once; the projects; and the rest, in groups. This file is
// the frame they stand in: it reads the file and the accounts, holds what the owner typed and did not save (the draft,
// kept in the browser through a reload, a read of the file anew and a save refused), works out from the draft what
// changed, and draws the bar at the foot of the page that says what is not saved and saves it, which puts it in force in
// the engine at once, and, in the line at the top, the Restart of the engine. The sections draw their own keys and give
// the frame the words the list of changes names them by; the frame knows nothing of what a section holds.

import { useCallback, useEffect, useMemo, useState } from 'react';

import { PanelPart, ReadFailed } from '../parts';
import { useChanges, useReading } from '../works/source';
import { readAgainWords, SETTINGS_ACCOUNT_WORDS, SETTINGS_VIEW_WORDS as words } from '../works/words';
import { type OnRestart, type Saved, type SettingsPage, useSystemSource } from './api';
import { Accounts } from './settings/AccountsSection';
import { Dock } from './settings/Dock';
import { EffortsSection, effortsLabels } from './settings/EffortsSection';
import { LevelsSection, levelsLabels } from './settings/LevelsSection';
import {
  type AddedField,
  addedKey,
  addedPendings,
  addedProblems,
  addedProjects,
  addedSets,
  type CeilingChange,
  ceilingChanges,
  ceilingPendings,
  ceilingPercent,
  ceilingProblems,
  ceilingsStillChanged,
  type Changeable,
  changeables,
  type Draft,
  isChanged,
  keepDraft,
  keptDraft,
  message,
  opened,
  pendings,
  problemsOf,
  sent,
  slotsLeast,
  stillChanged,
  withAdded,
  withoutAdded,
  withoutAnyAdded,
} from './settings/model';
import { Look, OthersSection, othersLabels } from './settings/OthersSection';
import { ProjectsSection, projectsLabels } from './settings/ProjectsSection';
import { Restart } from './settings/Restart';
import { RunningSection, runningLabels } from './settings/RunningSection';

/// What a save came to: what it wrote into the file, where it wrote any, and whether the engine runs with it; what it said
/// of each usage ceiling the engine took; what was refused of it, the file's save or a ceiling, each in its words; and
/// what came of a restart asked for.
type Said = {
  wrote: { saved: Saved } | null;
  ceilings: string[];
  refused: string[];
  restart?: { works: OnRestart } | { failed: string };
} | null;

export function SettingsView() {
  const source = useSystemSource();
  const load = useCallback(() => source.loadSettings(), [source]);
  const { value: page, failed, read } = useReading(load);
  const [said, setSaid] = useState<Said>(null);
  if (page === null) {
    // While the file is read, the look waits with the rest, so that it does not stand first and then move.
    return failed ? (
      <>
        <p className="message">{words.unread(failed)}</p>
        <main className="view-page">
          <div className="others">
            <Look />
          </div>
        </main>
      </>
    ) : (
      <p className="message muted">{words.reading}</p>
    );
  }
  return <SettingsForm page={page} failed={failed} said={said} onSaid={setSaid} reread={read} />;
}

function SettingsForm({ page, failed, said, onSaid, reread }: {
  page: SettingsPage;
  failed: string | null;
  said: Said;
  onSaid: (said: Said) => void;
  reread: () => void;
}) {
  const source = useSystemSource();
  const written = useMemo(() => changeables(page), [page]);
  const priced = useMemo(() => page.programs.filter((p) => p.priced).map((p) => p.name), [page.programs]);
  const named = useMemo(() => ({
    levels: page.levels,
    efforts: page.efforts,
    programs: page.programs,
    configured: new Set(page.programs.filter((p) => page.tables.some((t) => t.name === `agents.programs.${p.name}` && !t.leftOut)).map((p) => p.name)),
  }), [page.levels, page.efforts, page.programs, page.tables]);
  // What was typed is kept as it was typed, the file read anew under it: each key it changes stays changed. The keys a
  // model typed opens are among the keys while it stays typed.
  const [typed, setTyped] = useState<Draft>(keptDraft);
  // The accounts, whose usage ceilings are in the draft beside the file's keys: the Accounts section draws them, and
  // they are read again each time the engine says they changed, and after a save gives the engine a ceiling.
  const loadAccounts = useCallback(() => source.loadAccounts(), [source]);
  const accounts = useReading(loadAccounts);
  const readAccounts = accounts.read;
  useChanges((c) => {
    if (c.accounts) readAccounts();
  }, readAccounts);
  // default: a key not typed has the value the file gives it.
  const keys = useMemo(() => opened(written, (c) => typed[c.key] ?? c.value, priced), [written, typed, priced]);
  const values = useMemo(
    () => ceilingsStillChanged(stillChanged(typed, keys), accounts.value),
    [typed, keys, accounts.value],
  );
  const [sending, setSending] = useState(false);
  const [restarting, setRestarting] = useState(false);
  useEffect(() => keepDraft(values), [values]);
  // default: a key not typed has the value the file gives it.
  const valueOf = (c: Changeable) => values[c.key] ?? c.value;
  // Each change is made on the draft as it stands when it is applied, so that two changes made before the page is drawn
  // again, as a fast hand or a script makes them, both stay. The draft is kept in this browser as it changes (above).
  const set = (key: string, value: string) =>
    setTyped((current) => {
      const draft = { ...current, [key]: value };
      // default: a key not typed has the value the file gives it.
      return stillChanged(draft, opened(written, (c) => draft[c.key] ?? c.value, priced));
    });
  const changed = keys.filter((c) => isChanged(c, valueOf));
  // The projects added on the page are no key of the file: they stand in the draft by themselves, and a save writes their
  // keys in the same change.
  const added = addedProjects(values);
  const addProject = (machines: string[]) => setTyped((current) => withAdded(current, machines));
  const dropProject = (id: number) => setTyped((current) => withoutAdded(current, id));
  const setAdded = (id: number, field: AddedField, value: string) =>
    setTyped((current) => ({ ...current, [addedKey(id, field)]: value }));
  // An account's usage ceiling typed: a change of the draft as a key's is, which typing back the one saved takes back.
  const setCeiling = (key: string, value: string) =>
    setTyped((current) => ceilingsStillChanged({ ...current, [key]: value }, accounts.value));
  const ceilings = ceilingChanges(values, accounts.value);
  // The names the list of what is not saved gives the keys, in the order the sections stand in.
  const ordered = [
    ...levelsLabels(page, keys, valueOf),
    ...effortsLabels(page),
    ...runningLabels(keys),
    ...projectsLabels(keys),
    ...othersLabels(page, keys),
  ];
  // The Accounts section stands first on the page, and its ceilings first in the list.
  const pending = [...ceilingPendings(ceilings), ...pendings(changed, valueOf, ordered), ...addedPendings(added)];
  const addedWrong = addedProblems(
    added,
    page.projects.map((p) => p.name),
    slotsLeast(keys),
  );
  const ceilingsWrong = ceilingProblems(ceilings);
  const problems = [...problemsOf(keys, valueOf, named), ...addedWrong, ...ceilingsWrong];
  const notCommitted = page.git !== null && !page.git.committed;
  // A save of the ceilings alone writes nothing into the file, so changes not committed in it hold back only a save
  // that writes.
  const writes = changed.length > 0 || added.length > 0;
  const why = problems.length > 0
    ? words.wrongValue
    : pending.some((p) => p.missing !== undefined)
      ? words.stillToGive
      : notCommitted && writes
        ? words.notCommittedWhy(page.file)
        : undefined;
  /// Writes what changed into the file, where a key did, then gives the engine each usage ceiling changed, one at a
  /// time, and tells how each went; the draft keeps what was not saved: the file's keys where their save was refused,
  /// and each ceiling the engine refused.
  const write = async (): Promise<NonNullable<Said>> => {
    setSending(true);
    onSaid(null);
    const told: NonNullable<Said> = { wrote: null, ceilings: [], refused: [] };
    try {
      if (writes) {
        try {
          const sets = [...changed.map((c) => ({ key: c.key, value: sent(c, valueOf(c)) })), ...addedSets(added)];
          const saved = await source.saveSettings({ base: page.base, set: sets });
          const left = withoutAnyAdded(
            Object.fromEntries(Object.entries(values).filter(([key]) => !changed.some((c) => c.key === key))),
          );
          setTyped(left);
          keepDraft(left);
          told.wrote = { saved };
        } catch (e) { // default: a save refused is said as the page's answer to it, and what was typed stays.
          told.refused.push(message(e));
        }
      }
      for (const c of ceilings) await giveCeiling(c, told);
      return told;
    } finally {
      setSending(false);
    }
  };
  /// Gives the engine one usage ceiling changed: an empty box clears it. Taken, its draft goes and the save says so;
  /// refused, its draft stays and the refusal is said with the save's.
  const giveCeiling = async (c: CeilingChange, told: NonNullable<Said>) => {
    const percent = ceilingPercent(c.typed);
    // A ceiling that is no percentage is a problem that holds the save back, so none reaches here; were one to, it is
    // not sent.
    if (percent === undefined) return;
    try {
      await source.account({ kind: 'setUsageCeiling', name: c.account, window: c.window, percent });
      setTyped((current) => Object.fromEntries(Object.entries(current).filter(([key]) => key !== c.key)));
      told.ceilings.push(
        percent === null
          ? SETTINGS_ACCOUNT_WORDS.ceilingCleared(c.account, c.window)
          : SETTINGS_ACCOUNT_WORDS.ceilingSet(c.account, c.window, percent),
      );
    } catch (e) { // default: a ceiling refused is said with the save's refusals, and what was typed of it stays.
      told.refused.push(SETTINGS_ACCOUNT_WORDS.ceilingRefused(c.account, c.window, message(e)));
    }
  };
  /// After a save, the file is read again, and the accounts too where a ceiling was given, so that its row shows the
  /// ceiling the engine holds.
  const readAfter = () => {
    reread();
    if (ceilings.length > 0) readAccounts();
  };
  const save = async () => {
    if (why !== undefined || sending) return;
    const done = await write();
    onSaid(done);
    readAfter();
  };
  /// Restarts the engine on the file as it stands: what is typed and not saved stays in the draft.
  const restart = async (works: OnRestart) => {
    if (restarting) return;
    setRestarting(true);
    try {
      await source.restart(works);
      onSaid({ wrote: null, ceilings: [], refused: [], restart: { works } });
    } catch (e) { // default: a restart that was refused is said as the page's answer to it.
      onSaid({ wrote: null, ceilings: [], refused: [], restart: { failed: message(e) } });
    } finally {
      setRestarting(false);
    }
  };
  const own = { page, keys, valueOf, set, named, added, addedProblems: addedWrong, addProject, dropProject, setAdded };
  return (
    <>
      <div className="view-line">
        <span className="view-name">{words.name}</span>
        <span className="view-facts mono" title={page.file}>
          {page.file}
        </span>
        <span className="view-end">
          {page.git !== null && (
            <span className={notCommitted ? 'warn-text small' : 'muted small'} title={words.gitTitle}>
              {page.git.committed ? words.committedInGit : words.notCommittedInGit}
            </span>
          )}
          <Restart restarting={restarting} onRestart={(works) => void restart(works)} />
        </span>
      </div>
      {failed !== null && <ReadFailed>{readAgainWords('settings', failed)}</ReadFailed>}
      <main className="view-page settings-page">
        <div className="view-sections">
          {page.unreadable !== null && (
            <p className="failed view-fault" role="alert">
              {words.unreadable(page.unreadable)}
            </p>
          )}
          {said !== null && (said.wrote !== null || said.ceilings.length > 0 || said.restart !== undefined) && (
            <Told said={said} />
          )}
          <PanelPart
            label={
              <>
                {words.accounts} <span className="muted">{words.accountsNote}</span>
              </>
            }
          >
            <Accounts reading={accounts} drafts={values} problems={ceilingsWrong} onCeiling={setCeiling} />
          </PanelPart>
          <PanelPart label={words.levels}>
            <LevelsSection {...own} />
          </PanelPart>
          <PanelPart label={words.efforts}>
            <EffortsSection {...own} />
          </PanelPart>
          <PanelPart label={words.running}>
            <RunningSection {...own} />
          </PanelPart>
          <PanelPart label={words.projects}>
            <ProjectsSection {...own} />
          </PanelPart>
          <PanelPart label={words.others} last>
            <OthersSection {...own} />
          </PanelPart>
        </div>
        {pending.length > 0 && (
          <Dock
            pendings={pending}
            why={why}
            saving={sending}
            refused={said !== null && said.refused.length > 0 ? said.refused.join('; ') : null}
            onUndo={(key) => {
              // A project added is undone with all its fields: its pending key is `new.<id>`.
              const next = key.startsWith('new.')
                ? withoutAdded(values, Number(key.slice('new.'.length)))
                : Object.fromEntries(Object.entries(values).filter(([k]) => k !== key));
              setTyped(next);
              keepDraft(next);
            }}
            onUndoAll={() => {
              setTyped({});
              keepDraft({});
            }}
            onSave={() => void save()}
          />
        )}
      </main>
    </>
  );
}

/// What a save did: what it wrote and whether it committed it, whether the engine runs with it now, and why it does not
/// where it could not take it; the usage ceilings the engine took; the projects the engine would hold as it starts on
/// what was written; and what came of a restart asked for.
function Told({ said }: { said: NonNullable<Said> }) {
  const { wrote, restart } = said;
  // default: a save that wrote nothing into the file, or names no project the engine would hold, held none.
  const held = wrote?.saved.held ?? [];
  const notInForce = wrote?.saved.notInForce;
  return (
    <div role="status">
      {wrote !== null && (
        <p className="said">
          {words.saved} <span className="mono">{wrote.saved.said}</span>
          {wrote.saved.committed ? words.andCommitted : ''}. {notInForce === undefined && words.inForce}
        </p>
      )}
      {notInForce !== undefined && (
        <p className="failed" role="alert">
          {words.notInForce(notInForce)}
        </p>
      )}
      {said.ceilings.length > 0 && <p className="said">{said.ceilings.join(' ')}</p>}
      {restart !== undefined && 'works' in restart && (
        <p className="said">
          {words.toldToRestart} {restart.works === 'GoOn' ? words.worksGoOn : words.worksWait}.
        </p>
      )}
      {restart !== undefined && 'failed' in restart && (
        <p className="failed" role="alert">
          {words.notRestarted(restart.failed)}
        </p>
      )}
      {held.length > 0 && (
        <p className="warn-text small">{words.wouldHold(held)}</p>
      )}
    </div>
  );
}
