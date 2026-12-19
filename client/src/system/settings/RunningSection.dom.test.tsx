// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { Engine } from '../../Engine';
import { fixtureItems } from '../../works/fixtures';
import { SourceContext } from '../../works/source';
import type { Changed } from '../../works-api';
import { fixtureSettings, fixtureSettingsOf, type SettingsSlice } from '../fixtures';
import {
  box,
  cleanUp,
  pageOfThisFile,
  dock,
  dockButton,
  draw,
  part,
  settingsEngine,
  settingsSource,
  settle,
  stepperValue,
  stepTo,
  unmountAll,
} from './harness';

afterEach(cleanUp);

// The tests of this section look at the slots of the projects and the money, and the bar at the foot.
const CUT: SettingsSlice = { sections: ['running'], projects: ['wf-agents', 'site', 'notes', 'drafts'] };
pageOfThisFile(CUT);

const quiet: Changed = { works: [], items: false, copies: false, accounts: false, observations: false };

/// The rows of the table of slots, by the project's name; the last row is the total, named All projects.
const rowOf = (root: ParentNode, project: string) =>
  [...part(root, 'Running').querySelectorAll('table[aria-label="The slots of each project"] tbody tr')].find(
    (r) => r.children[0].textContent === project,
  )!;
/// What each cell of a row says.
const cells = (root: ParentNode, project: string) => [...rowOf(root, project).children].map((c) => c.textContent);
const names = (root: ParentNode) =>
  [...part(root, 'Running').querySelectorAll('table[aria-label="The slots of each project"] tbody tr')].map(
    (r) => r.children[0].textContent,
  );

describe("the Settings view's Running section: the slots", () => {
  // One row for each project of the file with its stepper and what is in use, and the total of the steppers' values in the last.
  // Fails where a project has no row, or the total does not follow a stepper.
  it('lists each project of the file with a stepper, and sums the steppers in an All projects row', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect(names(page)).toEqual(['wf-agents', 'site', 'notes', 'drafts', 'All projects']);
    expect(['wf-agents', 'site', 'notes', 'drafts'].map((p) => stepperValue(page, `projects.${p}.slots`))).toEqual([
      '3',
      '1',
      '1',
      '1',
    ]);
    expect(cells(page, 'All projects')[1]).toBe('6');
    stepTo(page, 'projects.site.slots', 4);
    expect(cells(page, 'All projects')[1]).toBe('9');
  });

  // The least of a project's slots is the engine's, which the key gives: the stepper holds to it and says where it comes
  // from. Fails where the page keeps a least of its own: here the engine's is 2, which no number of the page's is.
  it('holds a stepper to the least the engine’s key gives, and says on pointing where it comes from', async () => {
    const page0 = fixtureSettings();
    const slots = page0.projects.find((p) => p.name === 'site')!.tables[0].keys.find((k) => k.key === 'slots')!;
    slots.written = '2';
    slots.least = 2;
    const page = draw(settingsSource(page0).source);
    await settle();
    const less = box(page, 'projects.site.slots').querySelector<HTMLButtonElement>('[aria-label="Less"]')!;
    expect(less.disabled).toBe(true);
    expect(less.title).toBe('No lower than 2: the engine takes no fewer');
    const wf = box(page, 'projects.wf-agents.slots').querySelector<HTMLButtonElement>('[aria-label="Less"]')!;
    expect(wf.disabled).toBe(false);
    stepTo(page, 'projects.wf-agents.slots', 1);
    expect(stepperValue(page, 'projects.wf-agents.slots')).toBe('1');
  });

  // A project's slots go down to 0, which the engine takes (of the project's agents only its architect then runs), and a
  // save sends 0. A project the engine holds at 0 says 0 of 0 with an empty meter, and one whose rounds still take slots
  // of none a full one. Fails where the stepper stops above 0, a save sends no 0, or no slots draw a share of nothing.
  it('steps a project’s slots down to 0 and saves 0, and says 0 of 0 with an empty meter', async () => {
    const s = settingsSource();
    const none = { site: 0, notes: 1 } as Record<string, number>;
    s.engine = {
      ...settingsEngine(),
      slots: settingsEngine().slots.map((p) => (p.project in none ? { ...p, slots: 0, taken: none[p.project] } : p)),
    };
    const page = draw(s.source, s.works);
    await settle();
    stepTo(page, 'projects.site.slots', 0);
    expect(stepperValue(page, 'projects.site.slots')).toBe('0');
    expect(box(page, 'projects.site.slots').querySelector<HTMLButtonElement>('[aria-label="Less"]')!.disabled).toBe(true);
    act(() => dockButton(page, 'Save').click());
    await settle();
    expect(s.sent).toEqual([{ base: 'fixture', set: [{ key: 'projects.site.slots', value: 0 }] }]);
    const meter = (project: string) => rowOf(page, project).querySelector('[role="meter"]')!.getAttribute('aria-valuenow');
    expect([cells(page, 'site')[2], meter('site')]).toEqual(['0 of 0', '0']);
    expect([cells(page, 'notes')[2], meter('notes')]).toEqual(['1 of 0', '100']);
  });

  // The slots of a project whose table the file lacks cannot be changed on the page: a table of one key is no project the
  // engine reads. Its row stays, with the stepper grey and the reason on pointing; a project whose table lacks only the
  // slots has its stepper as any other. Fails where the stepper of a project with no table can be pressed, or where
  // leaving out the slots alone turns it off.
  it('turns off the stepper of a project whose table the file lacks, and says why on pointing', async () => {
    const page0 = fixtureSettings();
    const notes = page0.projects.find((p) => p.name === 'notes')!;
    notes.tables.forEach((t) => {
      t.leftOut = true;
      t.keys.forEach((k) => (k.written = null));
    });
    const site = page0.projects.find((p) => p.name === 'site')!;
    site.tables[0].keys.find((k) => k.key === 'slots')!.written = null;
    const page = draw(settingsSource(page0).source);
    await settle();
    expect(names(page)).toContain('notes');
    const ends = (key: string) => [...box(page, key).querySelectorAll<HTMLButtonElement>('button')];
    expect(ends('projects.notes.slots').map((b) => b.disabled)).toEqual([true, true]);
    expect(box(page, 'projects.notes.slots').title).toBe(
      'The file has no table for notes: write it there first, then its slots can be changed here',
    );
    expect(ends('projects.notes.slots').map((b) => b.title)).toEqual([
      box(page, 'projects.notes.slots').title,
      box(page, 'projects.notes.slots').title,
    ]);
    expect(ends('projects.site.slots').every((b) => !b.disabled || b.title.startsWith('No '))).toBe(true);
    expect(box(page, 'projects.site.slots').title).not.toContain('no table');
    stepTo(page, 'projects.site.slots', 3);
    expect(stepperValue(page, 'projects.site.slots')).toBe('3');
  });

  // The slots in use are the engine's own, as it holds them now, whatever the box says: the file gives 3 for wf-agents, the
  // engine runs 2. Fails where the page shows the draft's slots or no live count.
  it('reads what is in use of the engine’s own slots, and again where the engine says something happened', async () => {
    const s = settingsSource();
    const page = draw(s.source, s.works);
    await settle();
    expect(cells(page, 'wf-agents')[2]).toBe('1 of 2');
    expect(cells(page, 'site')[2]).toBe('0 of 1');
    expect(cells(page, 'All projects')[2]).toBe('1 in use');
    stepTo(page, 'projects.wf-agents.slots', 5);
    expect(cells(page, 'wf-agents')[2], 'a change not saved is not what runs').toBe('1 of 2');
    s.engine = {
      ...settingsEngine(),
      slots: settingsEngine().slots.map((p) => (p.project === 'wf-agents' ? { ...p, taken: 2 } : p)),
    };
    act(() => s.changed({ ...quiet, works: [7] }));
    await settle();
    expect(cells(page, 'wf-agents')[2]).toBe('2 of 2');
    expect(cells(page, 'All projects')[2]).toBe('2 in use');
    expect(box(page, 'projects.wf-agents.slots').querySelector('.stepper-value')?.textContent).toBe('5');
  });

  // A project the engine does not run has no slots in use to say: it says it is not run yet. Fails where it shows a count.
  it('says a project the engine does not run is not run, in a dash with the reason on pointing', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect(cells(page, 'drafts')[2]).toBe('—');
    expect(rowOf(page, 'drafts').children[2].querySelector('[title]')?.getAttribute('title')).toBe(
      'The engine does not run it yet: it runs once saved and the engine has started again',
    );
  });

  // While the engine's state is not read nothing is said of what is in use; and where it could not be read, that is said in
  // red with why on pointing, and never as a project that is not run. Fails where a failed read passes for a dash, or a
  // read on its way for a count.
  it('says Reading while the engine’s state is not read, and Not read with why, never a dash, where it could not be', async () => {
    const s = settingsSource();
    const gate: { open: (() => void) | null } = { open: null };
    s.works.loadEngine = () =>
      new Promise((resolve) => {
        gate.open = () => resolve(s.engine);
      });
    const page = draw(s.source, s.works);
    await settle();
    expect(['wf-agents', 'site', 'notes', 'drafts', 'All projects'].map((p) => cells(page, p)[2])).toEqual([
      'Reading',
      'Reading',
      'Reading',
      'Reading',
      'Reading',
    ]);
    act(() => gate.open!());
    await settle();
    expect(cells(page, 'wf-agents')[2]).toBe('1 of 2');

    const failing = settingsSource();
    failing.refuseEngine = 'the engine did not answer';
    unmountAll();
    const failed = draw(failing.source, failing.works);
    await settle();
    expect(['wf-agents', 'site', 'notes', 'drafts', 'All projects'].map((p) => cells(failed, p)[2])).toEqual([
      'Not read',
      'Not read',
      'Not read',
      'Not read',
      'Not read',
    ]);
    const mark = rowOf(failed, 'drafts').children[2].querySelector('.failed')!;
    expect(mark.getAttribute('title')).toBe("The engine's state could not be read: the engine did not answer");
  });

  // The engine's state is read once for the bar at the top and for the section, however many show it. Fails where the
  // section reads it again for itself.
  it('shares one read of the engine’s state with the bar at the top of the page', async () => {
    const s = settingsSource();
    const bar = document.createElement('div');
    document.body.append(bar);
    const root = createRoot(bar);
    act(() =>
      root.render(
        <SourceContext.Provider value={s.works}>
          <Engine items={fixtureItems()} failed={null} />
        </SourceContext.Provider>,
      ),
    );
    const page = draw(s.source, s.works);
    await settle();
    expect(cells(page, 'wf-agents')[2]).toBe('1 of 2');
    expect(s.engineReads).toBe(1);
    act(() => s.changed({ ...quiet, works: [7] }));
    await settle();
    expect(s.engineReads).toBe(2);
    act(() => root.unmount());
  });

  // What a save gives the engine at once and what it takes as it starts again is the key's, as the engine says it: the slots
  // of a project it runs are taken when saved, those of one it does not run after a restart.
  it('lists a change of the slots of a project the engine runs as when saved, and of one it does not as after a restart', async () => {
    const page = draw(settingsSource().source);
    await settle();
    stepTo(page, 'projects.wf-agents.slots', 4);
    stepTo(page, 'projects.drafts.slots', 2);
    act(() => dockButton(page, 'Show changes').click());
    expect([...dock(page)!.querySelectorAll('tbody tr')].map((r) => [...r.children].map((c) => c.textContent))).toEqual([
      ['wf-agents slots', '3 → 4', 'when saved', 'Undo'],
      ['drafts slots', '1 → 2', 'after a restart', 'Undo'],
    ]);
  });
});

describe("the Settings view's Running section: the spending", () => {
  const money = (page: ParentNode, key: string) => box(page, key).closest('.settings-field') as HTMLElement;
  const note = (page: ParentNode) => money(page, 'agents.work_budget_usd').querySelector('.settings-field-note')!.textContent;

  // The `$` stands outside the box, before it, in the muted colour of a unit: the box holds the number alone. Fails where the
  // sign is typed in the box or after it.
  it('puts each amount of money in a box of dollars with the $ outside it, before it', async () => {
    const page = draw(settingsSource().source);
    await settle();
    for (const key of ['agents.work_budget_usd', 'agents.let_on_allowance_usd']) {
      const input = box(page, key);
      expect(input.value).not.toContain('$');
      const before = input.previousElementSibling!;
      expect(before.textContent).toBe('$');
      expect(before.classList.contains('unit')).toBe(true);
      expect(before.classList.contains('muted')).toBe(true);
    }
    expect(money(page, 'agents.work_budget_usd').querySelector('.settings-field-label')?.textContent).toBe('Each work may spend');
    expect(money(page, 'agents.let_on_allowance_usd').querySelector('.settings-field-note')?.textContent).toBe(
      'A work stopped at its budget may spend this much more each time the owner lets it on.',
    );
  });

  // What works have spent lately, from the engine's figures, in the sentence of the sample. Fails where a figure is not the
  // engine's, or the unpriced note stands where no work has unpriced calls.
  it('says what the works of the last 7 days spent, from the engine’s figures, and that some are unpriced only where some are', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    expect(note(page)).toBe('In the last 7 days, half the works spent under $18, nine in ten under $95, and the most $513.');
    expect(s.spentReads).toBe(1);

    s.spent = { works: 3, medianUsdMicros: 2_340_000, ninthDecileUsdMicros: 9_990_000, mostUsdMicros: 12_400_000, unpricedWorks: 2 };
    const again = draw(s.source);
    await settle();
    expect(note(again)).toBe(
      'In the last 7 days, half the works spent under $2.34, nine in ten under $9.99, and the most $12. ' +
        '2 of them had calls with no known price, so the figures are at least these.',
    );
  });

  // The days the sentence says are the days the page asked the engine for. Fails where the two are written apart.
  it('says in its sentences the number of days it asked the engine for', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    expect(s.spentAsked).toHaveLength(1);
    expect(note(page)).toContain(`In the last ${s.spentAsked[0]} days, `);
    s.spent = null;
    const none = draw(s.source);
    await settle();
    expect(note(none)).toBe(`No work spent anything in the last ${s.spentAsked[1]} days.`);
  });

  it('says one work in a sentence of its own, and no work only where the engine answers none', async () => {
    const s = settingsSource();
    s.spent = { works: 1, medianUsdMicros: 41_000_000, ninthDecileUsdMicros: 41_000_000, mostUsdMicros: 41_000_000, unpricedWorks: 0 };
    const one = draw(s.source);
    await settle();
    expect(note(one)).toBe('In the last 7 days, one work spent $41.');
    s.spent = null;
    const none = draw(s.source);
    await settle();
    expect(note(none)).toBe('No work spent anything in the last 7 days.');
  });

  // A read on its way says so, and one that failed says why: neither says that no work spent anything. Fails where a failed
  // read passes for none.
  it('says Reading while the figures are read, and Could not read with why where they could not be, never that none spent', async () => {
    const s = settingsSource();
    const gate: { open: (() => void) | null } = { open: null };
    s.source.loadWorksSpent = () =>
      new Promise((resolve) => {
        gate.open = () => resolve(s.spent);
      });
    const page = draw(s.source);
    await settle();
    expect(note(page)).toBe('Reading');
    act(() => gate.open!());
    await settle();
    expect(note(page)).toContain('half the works spent under $18');

    const failing = settingsSource();
    failing.refuseSpent = 'the engine did not answer';
    const failed = draw(failing.source);
    await settle();
    expect(note(failed)).toBe('Could not read: the engine did not answer');
    expect(money(failed, 'agents.work_budget_usd').querySelector('.settings-field-note .failed')).not.toBeNull();
  });

  it('reads the figures again as the settings are read again', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    expect(s.spentReads).toBe(1);
    stepTo(page, 'projects.wf-agents.slots', 4);
    // The engine answers the next read of the settings with the file as it is then, a page of its own.
    s.page = fixtureSettingsOf(CUT);
    act(() => dockButton(page, 'Save').click());
    await settle();
    expect(s.reads).toBe(2);
    expect(s.spentReads).toBe(2);
  });
});
