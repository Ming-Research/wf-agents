// The Settings view: the installation's settings in five sections, each in its own file under settings/: the accounts the
// agents run under, which change at once and are no part of what the page saves; the levels; how
// much runs at once; the projects; and the rest, in groups. This file is the frame they stand in: it reads the file, holds
// what the owner typed and did not save (the draft, kept in the browser through a reload, a read of the file anew and a
// save refused), works out from the draft what changed, and draws the bar at the foot of the page that says what is
// not saved and saves it, with a restart where the owner asks for one. The sections draw their own keys and give the
// frame the words the list of changes names them by; the frame knows nothing of what a section holds.

import { useCallback, useEffect, useMemo, useState } from 'react';

import { PanelPart, ReadFailed } from '../parts';
import { useReading } from '../works/source';
import { readAgainWords, SETTINGS_VIEW_WORDS as words } from '../works/words';
import { type OnRestart, type Saved, type SettingsPage, useSystemSource } from './api';
import { Accounts } from './settings/AccountsSection';
import { Dock } from './settings/Dock';
import { LevelsSection, levelsLabels } from './settings/LevelsSection';
import {
  type AddedField,
  addedKey,
  addedPendings,
  addedProblems,
  addedProjects,
  addedSets,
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
  takes,
  withAdded,
  withoutAdded,
  withoutAnyAdded,
} from './settings/model';
import { Look, OthersSection, othersLabels } from './settings/OthersSection';
import { ProjectsSection, projectsLabels } from './settings/ProjectsSection';
import { RunningSection, runningLabels } from './settings/RunningSection';

/// What a request said: done, with what and what came of a restart asked for, or refused, with why.
type Said =
  | { ok: true; saved: Saved; keys: string[]; restart?: { works: OnRestart } | { failed: string } }
  | { ok: false; why: string }
  | null;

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
    programs: page.programs,
    configured: new Set(page.programs.filter((p) => page.tables.some((t) => t.name === `agents.programs.${p.name}` && !t.leftOut)).map((p) => p.name)),
  }), [page.levels, page.programs, page.tables]);
  // What was typed is kept as it was typed, the file read anew under it: each key it changes stays changed. The keys a
  // model typed opens are among the keys while it stays typed.
  const [typed, setTyped] = useState<Draft>(keptDraft);
  // default: a key not typed has the value the file gives it.
  const keys = useMemo(() => opened(written, (c) => typed[c.key] ?? c.value, priced), [written, typed, priced]);
  const values = useMemo(() => stillChanged(typed, keys), [typed, keys]);
  const [sending, setSending] = useState(false);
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
  // The names the list of what is not saved gives the keys, in the order the sections stand in.
  const ordered = [
    ...levelsLabels(page, keys, valueOf),
    ...runningLabels(keys),
    ...projectsLabels(keys),
    ...othersLabels(page, keys),
  ];
  const pending = [...pendings(changed, valueOf, ordered), ...addedPendings(added)];
  const addedWrong = addedProblems(
    added,
    page.projects.map((p) => p.name),
    slotsLeast(keys),
  );
  const problems = [...problemsOf(keys, valueOf, named), ...addedWrong];
  const notCommitted = page.git !== null && !page.git.committed;
  const why = problems.length > 0
    ? words.wrongValue
    : pending.some((p) => p.missing !== undefined)
      ? words.stillToGive
      : notCommitted
        ? words.notCommittedWhy(page.file)
        : undefined;
  // Whether a change waits for a restart: without one, a restart is not asked for.
  const later = pending.some((p) => p.when === 'restart');
  /// Writes what changed into the file, and tells how it went; the draft keeps what was not saved.
  const write = async (): Promise<NonNullable<Said>> => {
    setSending(true);
    onSaid(null);
    try {
      const sets = [...changed.map((c) => ({ key: c.key, value: sent(c, valueOf(c)) })), ...addedSets(added)];
      const saved = await source.saveSettings({ base: page.base, set: sets });
      const left = withoutAnyAdded(
        Object.fromEntries(Object.entries(values).filter(([key]) => !changed.some((c) => c.key === key))),
      );
      setTyped(left);
      keepDraft(left);
      return { ok: true, saved, keys: sets.map((s) => s.key) };
    } catch (e) { // default: a save refused is said as the page's answer to it, and what was typed stays.
      return { ok: false, why: message(e) };
    } finally {
      setSending(false);
    }
  };
  const save = async () => {
    if (why !== undefined || sending) return;
    const done = await write();
    onSaid(done);
    reread();
  };
  const saveAndRestart = async (works: OnRestart) => {
    if (why !== undefined || sending || !later) return;
    const done = await write();
    onSaid(done);
    // The engine is asked to restart only on what is saved.
    if (done.ok) {
      try {
        await source.restart(works);
        onSaid({ ...done, restart: { works } });
      } catch (e) { // default: a restart that was refused after the save is said beside the save, which stands.
        onSaid({ ...done, restart: { failed: message(e) } });
      }
    }
    reread();
  };
  const own = { page, keys, valueOf, set, named, added, addedProblems: addedWrong, addProject, dropProject, setAdded };
  return (
    <>
      <div className="view-line">
        <span className="view-name">{words.name}</span>
        <span className="view-facts mono" title={page.file}>
          {page.file}
        </span>
        {page.git !== null && (
          <span
            className={notCommitted ? 'warn-text small view-end' : 'muted small view-end'}
            title={words.gitTitle}
          >
            {page.git.committed ? words.committedInGit : words.notCommittedInGit}
          </span>
        )}
      </div>
      {failed !== null && <ReadFailed>{readAgainWords('settings', failed)}</ReadFailed>}
      <main className="view-page settings-page">
        <div className="view-sections">
          {page.unreadable !== null && (
            <p className="failed view-fault" role="alert">
              {words.unreadable(page.unreadable)}
            </p>
          )}
          {said !== null && said.ok && <Told said={said} keys={keys} />}
          <PanelPart
            label={
              <>
                {words.accounts} <span className="muted">{words.accountsNote}</span>
              </>
            }
          >
            <Accounts />
          </PanelPart>
          <PanelPart label={words.levels}>
            <LevelsSection {...own} />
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
            refused={said !== null && !said.ok ? said.why : null}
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
            onSaveAndRestart={(works) => void saveAndRestart(works)}
          />
        )}
      </main>
    </>
  );
}

/// What a save did: what it wrote and whether it committed it, when the engine takes it, and what came of the restart asked
/// for; the projects the engine would hold as it starts on what was written.
function Told({ said, keys }: { said: Extract<Said, { ok: true }>; keys: Changeable[] }) {
  const { saved, restart } = said;
  // default: a save that names no project the engine would hold held none.
  const held = saved.held ?? [];
  return (
    <div role="status">
      <p className="said">
        {words.saved} <span className="mono">{saved.said}</span>
        {saved.committed ? words.andCommitted : ''}. {takes(said.keys, keys)}
        {restart !== undefined && 'works' in restart && (
          <>
            {' '}
            {words.toldToRestart}{' '}
            {restart.works === 'GoOn' ? words.worksGoOn : words.worksWait}.
          </>
        )}
      </p>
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
