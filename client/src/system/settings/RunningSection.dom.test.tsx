// @vitest-environment happy-dom
import '../../dom-setup';

import { afterEach, describe, expect, it } from 'vitest';

import { box, cleanUp, draw, part, settingsSource, settle } from './harness';

afterEach(cleanUp);

describe("the Settings view's Running section", () => {
  // A project's slots are a box beside what the engine runs with, which a save gives it at once; the section holds them for
  // every project, with the two amounts of money. Fails where the slots are no box of the section, or the row does not say
  // that a save gives them to the engine now.
  it('shows the slots of each project in a box with what the engine runs with, a save of which gives them at once', async () => {
    const page = draw(settingsSource().source);
    await settle();
    const running = part(page, 'Running');
    expect(box(running, 'projects.wf-agents.slots').value).toBe('3');
    const slots = box(running, 'projects.wf-agents.slots').closest('tr')!;
    expect(slots.lastElementChild?.textContent).toBe('2');
    expect(slots.lastElementChild?.getAttribute('title')).toBe('The engine runs with this now: a save here gives it at once');
    expect(box(running, 'agents.work_budget_usd')).not.toBeNull();
    expect(box(running, 'agents.let_on_allowance_usd')).not.toBeNull();
  });
});
