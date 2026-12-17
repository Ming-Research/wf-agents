// The console refreshes its work and project count from the source's change notices after a pause action.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { createRoot } from 'react-dom/client';
import { describe, expect, it } from 'vitest';

import type { Act, Changed, Now, Wait } from '../works-api';
import { stateKeyOf } from '../testing';
import { fixtureSource } from './fixtures';
import { ConsolePage } from './index';
import type { Source } from './source';

describe('a pause that asks the owner to decide', () => {
  it('keeps the work paused on withdrawal and binds both controls to the displayed wait', async () => {
    const fixture = fixtureSource();
    const initial = await fixture.items.loadItems();
    const item = initial.items.find(({ number }) => number === 1);
    if (item === undefined || item.project === null) throw new Error('The fixture has no project item to pause.');
    const project = item.project;
    const work = item.work.number;
    const page = await fixture.loadWork(work);
    const overlaid = { overlaidWhy: 'Keep the draft on hold.' };
    const now: Now = { kind: 'paused', ran: true, at: 'research', by: 'owner', why: overlaid.overlaidWhy };
    let pause: number | null = 17;
    const sent: Act[] = [];
    const listeners = new Set<(change: Changed) => void>();
    const changes = (on: (change: Changed) => void) => {
      listeners.add(on);
      return () => { listeners.delete(on); };
    };
    const tell = () => {
      const change = { works: [work], items: true, copies: false, accounts: false, observations: false };
      listeners.forEach((on) => on(change));
    };
    const summary = () => {
      const waits: Wait[] = [{ key: 'limit', why: 'The round reached its limit.', ends: { kind: 'goOn', halt: 1 } }];
      if (pause !== null) {
        waits.push({ key: 'owner-decides', why: `Choose the wording for draft ${pause}.`, architect: project, ends: { kind: 'ownerPause', pause, ...overlaid } });
      }
      return { ...item.work, now, paused: 'owner' as const, waits, state: stateKeyOf({ now, cells: item.work.cells, waits }) };
    };
    const source: Source = {
      ...fixture,
      items: {
        loadItems: async () => ({ items: [{ ...item, dependsOn: [], mainDependent: null, work: summary() }] }),
        changes,
      },
      loadWork: async () => ({ ...page, summary: summary() }),
      act: async (number, what) => {
        if (number !== work) throw new Error(`Unexpected work ${number}.`);
        if (what.kind !== 'resume' && what.kind !== 'withdrawOwnerWait') return null;
        sent.push(what);
        const reference = what.kind === 'resume' ? what.ownerWait : what.pause;
        if (reference !== pause) {
          // The replacement notice reaches the page after the click on the old card.
          tell();
          throw new Error(`The owner wait for draft ${reference} no longer stands.`);
        }
        if (what.kind !== 'withdrawOwnerWait') throw new Error('The test only releases an old card.');
        pause = null;
        tell();
        return null;
      },
      changes,
      projects: async () => [project],
    };
    const host = document.createElement('div');
    host.style.cssText = 'position: fixed; inset: 0; display: flex';
    document.body.append(host);
    const root = createRoot(host);
    const count = () => host.querySelector('.console-project-counts .bar-count:not(.unread):not(.ahead)')?.textContent;
    const card = () => host.querySelector('[data-wait="owner-decides"]');
    const keys = () => Array.from(host.querySelectorAll<HTMLElement>('.cw-waits [data-wait]'), (card) => card.dataset.wait);
    const rejection = () => host.querySelector('.cw-waits .failed')?.textContent;
    const pauseSwitch = () => host.querySelector('.cw-acts .switch-choice[aria-pressed="true"]')?.textContent;
    const controls = () => Array.from(card()?.querySelector('.cw-stop-acts')?.querySelectorAll('button') ?? []);
    const press = (label: string) => {
      const button = controls().find((control) => control.textContent?.trim() === label);
      if (button === undefined) throw new Error(`The pause card has no ${label} button.`);
      button.click();
    };
    const reloadAfterRefusal = async (label: string, before: number, after: number) => {
      pause = after;
      press(label);
      await expect.poll(() => ({ refusal: rejection(), card: card()?.textContent, count: count() })).toEqual({
        refusal: `The owner wait for draft ${before} no longer stands.`,
        card: expect.stringContaining(`Choose the wording for draft ${after}.`),
        count: '2',
      });
      expect(pauseSwitch()).toBe('Pause');
    };
    const location = window.location.href;
    const history = window.history.state;
    window.history.replaceState(null, '', `#/console/items/${item.number}`);
    try {
      root.render(<ConsolePage source={source} named={item.number} />);
      await expect.poll(() => card()?.textContent).toContain('Choose the wording for draft 17.');
      expect(count()).toBe('2');
      expect(keys()).toEqual(['limit', 'owner-decides']);
      expect(controls().map((button) => button.textContent?.trim())).toEqual([
        'Withdraw wait', 'Resume work', 'Keep paused', 'Cancel item',
      ]);
      expect(controls().every((button) => button.getBoundingClientRect().width > 0)).toBe(true);
      expect(card()?.textContent).toContain('Withdrawal keeps the work paused. Resume lets the work continue.');
      expect(card()?.textContent).toContain(`Resume also lifts this pause. ${overlaid.overlaidWhy}`);
      expect(card()?.textContent).toContain(`Waiting for the owner. The architect of ${project} can withdraw this wait.`);
      await reloadAfterRefusal('Resume work', 17, 18);
      expect(sent).toEqual([{ kind: 'resume', ownerWait: 17 }]);
      await reloadAfterRefusal('Withdraw wait', 18, 19);
      expect(sent).toEqual([{ kind: 'resume', ownerWait: 17 }, { kind: 'withdrawOwnerWait', pause: 18 }]);
      press('Withdraw wait');
      await expect.poll(() => ({ keys: keys(), count: count(), text: host.textContent })).toMatchObject({
        keys: ['limit'],
        count: '1',
        text: expect.stringContaining('Keep the draft on hold.'),
      });
      expect(card()).toBeNull();
      expect(pauseSwitch()).toBe('Pause');
      expect(rejection()).toBeUndefined();
      expect(host.textContent).toContain('The round reached its limit.');
      expect(sent[2]).toEqual({ kind: 'withdrawOwnerWait', pause: 19 });
    } finally {
      root.unmount();
      host.remove();
      window.history.replaceState(history, '', location);
    }
  });
});
