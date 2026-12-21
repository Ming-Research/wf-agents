// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';

import { fixtureSettings } from '../fixtures';
import { box, button, buttons, cleanUp, dock, dockButton, draw, pageOfThisFile, part, save, settingsSource, settle, type } from './harness';

afterEach(cleanUp);

pageOfThisFile({ sections: ['efforts'], keys: ['agents.highest_level'] });

const section = (page: ParentNode) => part(page, 'Reasoning effort');
const heads = (page: ParentNode) => [...section(page).querySelectorAll('thead th')].map((h) => h.textContent);
const rows = (page: ParentNode) => [...section(page).querySelectorAll<HTMLElement>('tbody tr')];
/// What the boxes of each row show: the word of the option taken.
const shownIn = (page: ParentNode) =>
  rows(page).map((r) => [...r.querySelectorAll('select')].map((s) => s.selectedOptions[0].textContent));
const I1 = (level: string) => `agents.efforts.engineer.I1.${level}`;

describe("the Settings view's Reasoning effort section", () => {
  // The flow with the most agents' cells is shown first, a row for each level and a column for each cell, each box at the
  // effort in force: the flow's own, muted, or the one the file sets. Fails where another flow is shown first, a cell or a
  // level is missing, or an effort the file sets looks as the flow's own.
  it('shows the flow with the most cells first, by level and cell, the flow’s own efforts muted', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect(heads(page)).toEqual(['Level', 'R1', 'I1', 'T1']);
    expect(rows(page).map((r) => r.children[0].textContent)).toEqual(['1', '2', '3']);
    expect(shownIn(page)).toEqual([
      ['high', 'xhigh', 'high'],
      ['high', 'xhigh', 'high'],
      ['high', 'high', 'high'],
    ]);
    expect(box(page, I1('2')).className).toContain('flows-own');
    expect(box(page, I1('3')).className).not.toContain('flows-own');
  });

  // Another flow is picked in the switch, which holds no flow with no agent's cell. Fails where the table does not follow the
  // pick, or a flow with nothing to set is shown.
  it('shows the flow picked, and leaves out a flow with no agent’s cell', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect(buttons(section(page))).toEqual(['architect', 'engineer']);
    act(() => button(section(page), 'architect').click());
    expect(heads(page)).toEqual(['Level', 'K1']);
    expect(box(page, 'agents.efforts.architect.K1.1')).not.toBeNull();
    expect(box(page, I1('1'))).toBeNull();
  });

  // An effort set is sent by its key, and one given back to the flow is sent as none, which leaves the key out of the file;
  // both stay in the list of what is not saved while another flow is shown. Fails where either is lost or sent otherwise.
  it('saves an effort set and one given back to the flow, though another flow is shown', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    type(box(page, I1('2')), 'medium');
    type(box(page, I1('3')), '');
    expect(box(page, I1('2')).className).toContain('unsaved');
    act(() => button(section(page), 'architect').click());
    act(() => dockButton(page, 'Show changes').click());
    const listed = [...dock(page)!.querySelectorAll('tbody tr')].map((r) => r.textContent);
    expect(listed).toEqual([
      expect.stringMatching(/engineer I1 effort, level 2.*xhigh \(the flow's own\).*medium/),
      expect.stringMatching(/engineer I1 effort, level 3.*high.*xhigh \(the flow's own\)/),
    ]);
    act(() => save(page).click());
    await settle();
    expect(s.sent[0].set).toEqual([
      { key: I1('2'), value: 'medium' },
      { key: I1('3'), value: null },
    ]);
  });

  // The number of a level above the highest one a round may run at is faint, as in the table of the levels, and its boxes,
  // which can be set all the same, are not. Fails where such a level reads as one rounds run at, or its boxes as off.
  it('draws the number of a level no round runs at faint, and not its boxes', async () => {
    const settings = fixtureSettings();
    settings.tables.find((t) => t.name === 'agents')!.keys.find((k) => k.key === 'highest_level')!.written = '"2"';
    const page = draw(settingsSource(settings).source);
    await settle();
    expect(rows(page).map((r) => r.className)).toEqual(['', '', 'above-rounds']);
    expect([...rows(page)[2].children].map((c) => c.classList.contains('dimmable'))).toEqual([true, false, false, false]);
  });
});
