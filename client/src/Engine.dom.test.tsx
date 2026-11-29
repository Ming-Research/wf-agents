// @vitest-environment happy-dom
import './dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { Engine } from './Engine';
import type { Everything } from './everything';
import type { Changed, EngineAct, Engine as EngineState } from './works-api';
import { fixtureItems } from './works/fixtures';
import { type Source, SourceContext } from './works/source';

let unmounts: (() => void)[] = [];
afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  document.body.innerHTML = '';
});

/// The bar's engine part, on an engine that stands so, and the fixtures' items; what the owner does to the engine is
/// kept in `acts`, and what the part tells the page of the pause of everything in `told`.
async function drawn(
  engine: EngineState,
  acts: EngineAct[] = [],
  told: Everything[] = [],
): Promise<HTMLElement> {
  const source = {
    loadEngine: async () => engine,
    actOnEngine: async (what: EngineAct) => {
      acts.push(what);
      return null;
    },
    changes: () => () => undefined,
  } as unknown as Source;
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  act(() =>
    root.render(
      <SourceContext.Provider value={source}>
        <Engine items={fixtureItems()} failed={null} onEverything={(everything) => told.push(everything)} />
      </SourceContext.Provider>,
    ),
  );
  unmounts.push(() => act(() => root.unmount()));
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  return container;
}

/// The words of each button of the part.
const buttons = (el: HTMLElement) => [...el.querySelectorAll('button')].map((b) => b.textContent ?? '');

describe("the bar's engine part", () => {
  // The stop is asked for on the command line alone: the bar only says that it stands, where the engine's state is
  // said, drawn as a pause the rounds finish under, and offers nothing to stop with.
  it('says the engine is stopping while a stop stands, with the rounds it waits for, and offers no stop', async () => {
    const running = fixtureItems().items.filter((i) => i.work.now.kind === 'round').length;
    expect(running).toBeGreaterThan(0);
    const stopping = await drawn({
      slots: 3,
      taken: 1,
      paused: null,
      keepWarm: true,
      stopping: { since: Date.now(), atOnce: false },
    });
    const words = stopping.querySelector('.engine-words')?.textContent;
    expect(words).toBe(`Stopping: ${running} ${running === 1 ? 'round' : 'rounds'} finishing`);
    expect(stopping.querySelector('.engine-dot-pausing')).not.toBeNull();
    expect(stopping.querySelector('.engine-state')?.getAttribute('title')).toContain('asked to stop');
    const controls = [...stopping.querySelectorAll('button')].map((b) => b.textContent ?? '');
    expect(controls).toContain('Pause all');
    expect(controls.filter((c) => /stop/i.test(c))).toEqual([]);

    const going = await drawn({ slots: 3, taken: 1, paused: null, keepWarm: true });
    expect(going.querySelector('.engine-words')?.textContent).toMatch(/^Running/);
  });

  // The works let through the pause of everything are counted in the state's words and named on pointing at it, Pause
  // all stands beside Start all while there are any, and presses clear them, as the pause set again; with none let
  // through, Start all stands alone, as before. The pause is told to the page as the engine says it. Fails where the
  // bar says nothing of the works let through, offers no way to clear them, or offers both buttons with none.
  it('counts the works let through the pause of everything, names them, and offers Pause all beside Start all', async () => {
    const acts: EngineAct[] = [];
    const told: Everything[] = [];
    const letThrough = [
      { work: 46, title: 'Greet the user' },
      { work: 51, title: 'Fix the list' },
    ];
    const letting = await drawn(
      { slots: 3, taken: 1, paused: { since: 1, by: 'owner', letThrough }, keepWarm: true },
      acts,
      told,
    );
    expect(letting.querySelector('.engine-words')?.textContent).toMatch(/^Paused by you, 2 let through/);
    expect(letting.querySelector('.engine-dot-pausing')).toBeNull();
    expect(letting.querySelector('.engine-state')?.getAttribute('title')).toContain(
      'Let through it: W46 Greet the user, W51 Fix the list.',
    );
    expect(buttons(letting).filter((b) => b === 'Start all' || b === 'Pause all')).toEqual(['Start all', 'Pause all']);
    expect(told.at(-1)).toEqual({ paused: true, letThrough });
    const pauseAll = [...letting.querySelectorAll('button')].find((b) => b.textContent === 'Pause all') as HTMLElement;
    await act(async () => pauseAll.click());
    expect(acts).toEqual([{ kind: 'pause' }]);
    const startAll = [...letting.querySelectorAll('button')].find((b) => b.textContent === 'Start all') as HTMLElement;
    await act(async () => startAll.click());
    expect(acts).toEqual([{ kind: 'pause' }, { kind: 'resume' }]);

    const alone = await drawn({ slots: 3, taken: 1, paused: { since: 1, by: 'owner', letThrough: [] }, keepWarm: true });
    expect(buttons(alone).filter((b) => b === 'Start all' || b === 'Pause all')).toEqual(['Start all']);
    expect(alone.querySelector('.engine-words')?.textContent).not.toContain('let through');
  });

  // What the calls of the rounds under way have come to changes with every call and holds nothing the engine's state
  // does: a change that says only that is not a reason to read the engine again, though any other is. Fails where the
  // bar reads for each call of each round.
  it('is not read again for what the calls of the rounds under way have come to, but for any other change', async () => {
    const listening = new Set<(c: Changed) => void>();
    let reads = 0;
    const source = {
      loadEngine: async () => {
        reads += 1;
        return { slots: 3, taken: 1, paused: null, keepWarm: true } as EngineState;
      },
      changes: (onChanged: (c: Changed) => void) => {
        listening.add(onChanged);
        return () => listening.delete(onChanged);
      },
    } as unknown as Source;
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    act(() =>
      root.render(
        <SourceContext.Provider value={source}>
          <Engine items={fixtureItems()} failed={null} />
        </SourceContext.Provider>,
      ),
    );
    unmounts.push(() => act(() => root.unmount()));
    const settle = () =>
      act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
    await settle();
    expect(reads).toBe(1);
    const only = { works: [], items: false, copies: false, accounts: false, observations: false, going: true };
    act(() => listening.forEach((l) => l(only)));
    await settle();
    expect(reads).toBe(1);
    act(() => listening.forEach((l) => l({ ...only, works: [7] })));
    await settle();
    expect(reads).toBe(2);
    act(() => listening.forEach((l) => l({ ...only, going: false, accounts: true })));
    await settle();
    expect(reads).toBe(3);
  });
});
