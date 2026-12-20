// @vitest-environment happy-dom
import './dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { Engine } from './Engine';
import { forgetServed, reloadIfServedAnew } from './served';
import { SERVED_WORDS } from './works/words';
import type { Changed, Engine as EngineState, EngineAct } from './works-api';
import { fixtureItems } from './works/fixtures';
import { type Source, SourceContext } from './works/source';

let unmounts: (() => void)[] = [];
afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  document.body.innerHTML = '';
  sessionStorage.clear();
  forgetServed();
});

/// An engine with every project open, with these parts of it changed.
function engineWith(part: Partial<EngineState> = {}): EngineState {
  return {
    slots: [{ project: 'wf', slots: 3, taken: 1 }],
    scope: { open: [], whole: true },
    keepWarm: true,
    architectAnswers: false,
    ...part,
  };
}

/// The bar's engine part, on an engine that stands so, or one never read where `null`, and the fixtures' items; the
/// acts the owner does on it are given to `acts`.
async function drawn(engine: EngineState | null, acts: EngineAct[] = []): Promise<HTMLElement> {
  const source = {
    loadEngine: () => (engine === null ? new Promise<EngineState>(() => undefined) : Promise.resolve(engine)),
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
        <Engine items={fixtureItems()} failed={null} />
      </SourceContext.Provider>,
    ),
  );
  unmounts.push(() => act(() => root.unmount()));
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  return container;
}

describe("the bar's engine part", () => {
  // Reference: principle nothing-passes-for-normal, decision a-page-left-open-across-an-install-reloads-itself: a tab
  // that was read again for the page the engine serves and still runs the old one says so beside how the engine stands,
  // and says nothing of it while it runs the page served. Fails where a tab left on an old page looks as any other.
  it('says the tab runs an old page where reading it again did not bring the one the engine serves', async () => {
    const current = await drawn(engineWith());
    expect(current.querySelector('.engine .failed')).toBeNull();
    sessionStorage.setItem('wf-agents.reloaded-for', '/assets/index-new.js');
    const served = `<html><head><script type="module" src="/assets/index-new.js"></script></head></html>`;
    const read = () => Promise.resolve(served);
    await act(async () => {
      expect(await reloadIfServedAnew({ running: '/assets/index-old.js', read, reload: () => undefined })).toBe(false);
    });
    const old = await drawn(engineWith());
    const said = old.querySelector('.engine .failed');
    expect(said?.textContent).toBe(SERVED_WORDS.old);
    expect(said?.getAttribute('title')).toBe(SERVED_WORDS.why);
  });

  // Reference: the design `the-architect-in-the-flow`, "Slots": each project has its own number of slots, and a work
  // that has begun holds one until it ends or stops running. The bar says the slots held of every project's together
  // in how the engine stands, and each project's own on pointing at them, so that a project whose slots are all held is
  // not hidden by another's that are free.
  it("says the slots held of every project together as it runs, and each project's own on pointing at them", async () => {
    const drawnEngine = await drawn(
      engineWith({
        slots: [
          { project: 'firn', slots: 1, taken: 1 },
          { project: 'wf', slots: 3, taken: 0 },
        ],
      }),
    );
    expect(drawnEngine.querySelector('.engine-words')?.textContent).toBe('Running: 1/4');
    expect(drawnEngine.querySelector('.engine-dot-run')).not.toBeNull();
    expect(drawnEngine.querySelector('.engine-state')?.getAttribute('title')).toContain('firn 1/1, wf 0/3');
  });

  // The stop is asked for on the command line or by a restart on the Settings view: the bar only says that it stands,
  // where the engine's state is said, drawn as a pause the rounds finish under, and offers neither Start nor Stop while
  // it does.
  it('says the engine is stopping while a stop stands, with the rounds it waits for, and offers neither Start nor Stop', async () => {
    const running = fixtureItems().items.filter((i) => i.work.now.kind === 'round').length;
    expect(running).toBeGreaterThan(0);
    const stopping = await drawn(engineWith({ stopping: { since: Date.now(), atOnce: false } }));
    const words = stopping.querySelector('.engine-words')?.textContent;
    expect(words).toBe(`Stopping: ${running} ${running === 1 ? 'round' : 'rounds'} finishing`);
    expect(stopping.querySelector('.engine-dot-pausing')).not.toBeNull();
    expect(stopping.querySelector('.engine-state')?.getAttribute('title')).toContain('can still merge into main');
    const controls = [...stopping.querySelectorAll('button')].map((b) => b.textContent ?? '');
    expect(controls.filter((c) => c === 'Start' || c === 'Stop')).toEqual([]);

    const going = await drawn(engineWith());
    expect(going.querySelector('.engine-words')?.textContent).toMatch(/^Running/);
  });

  const buttons = (bar: HTMLElement) =>
    [...bar.querySelectorAll('button')].map((b) => b.textContent ?? '').filter((b) => b === 'Start' || b === 'Stop');
  const press = (bar: HTMLElement, name: string) =>
    act(() => [...bar.querySelectorAll('button')].find((b) => b.textContent === name)?.click());

  // Reference: decision the-running-scope-is-the-owners. Start and Stop each stand on their own condition: Stop while
  // any item is open, Start while not every project is. With every project open the bar says Running and offers Stop;
  // with none, it counts the last round and offers Start. With only some items open, as the command line leaves
  // it, Running (part), naming the open items on pointing, and offers both. Fails where one button is the other's
  // switch, or where a part of the items open reads as all of them.
  it('offers Stop while an item is open and Start while not every project is, and says when only part runs', async () => {
    const whole = await drawn(engineWith());
    expect(buttons(whole)).toEqual(['Stop']);

    const none = await drawn(engineWith({ scope: { open: [], whole: false } }));
    expect(buttons(none)).toEqual(['Start']);
    expect(none.querySelector('.engine-words')?.textContent).toBe('Stopping: 1/3');
    expect(none.querySelector('.engine-dot-pausing')).not.toBeNull();

    const part = await drawn(engineWith({ scope: { open: [12, 40], whole: false } }));
    expect(buttons(part)).toEqual(['Start', 'Stop']);
    expect(part.querySelector('.engine-words')?.textContent).toBe('Running (part): 1/3');
    expect(part.querySelector('.engine-state')?.getAttribute('title')).toContain('#12, #40');

  });

  // Reference: principle nothing-passes-for-normal. An engine not read yet, or too old to say which items are open, may
  // be running: the bar says it is being read, or that it is not known, never Stopped or Running, and offers neither
  // Start nor Stop. Fails where a scope that is not known reads as one with nothing open.
  it('says the engine is being read, or that what runs is not known, where it gives no running scope', async () => {
    const unread = await drawn(null);
    expect(unread.querySelector('.engine-words')?.textContent).toBe('Reading');
    expect(buttons(unread)).toEqual([]);

    const older = engineWith();
    delete older.scope;
    const unsaid = await drawn(older);
    expect(unsaid.querySelector('.engine-words')?.textContent).toBe('Not known which items run');
    expect(unsaid.querySelector('.engine-state')?.getAttribute('title')).toContain('older than this page');
    expect(buttons(unsaid)).toEqual([]);
  });

  // Each button does what its name says to the engine, through the one interface: Stop closes every item, and Start
  // opens every project.
  it('sends Stop as a close of every item and Start as an open of every project', async () => {
    const acts: EngineAct[] = [];
    const bar = await drawn(engineWith({ scope: { open: [12], whole: false } }), acts);
    press(bar, 'Stop');
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    press(bar, 'Start');
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(acts).toEqual([{ kind: 'close' }, { kind: 'open' }]);
  });

  // The architects' answers are a switch of the bar's own, off until the owner turns it on. Its name stays the same in
  // either state, so that turning it moves nothing in the bar, and its pressed state says which it stands at. Each press
  // sends the state the switch is to stand at. Fails where the switch is not offered, its words change with its state, or
  // it sends the wrong state.
  it("has the switch of the architects' answers, whose words stay as they are and which sends the state it is to stand at", async () => {
    const acts: EngineAct[] = [];
    const off = await drawn(engineWith(), acts);
    const group = () => off.querySelector("[aria-label='Architects answer']") as HTMLElement;
    expect(group().querySelector("[aria-pressed='true']")?.textContent).toBe('Off');
    const offWords = group().parentElement?.textContent;
    act(() => [...group().querySelectorAll('button')].find((b) => b.textContent === 'On')?.click());
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(acts).toEqual([{ kind: 'architectAnswers', on: true }]);
    const on = await drawn(engineWith({ architectAnswers: true }));
    const onGroup = on.querySelector("[aria-label='Architects answer']") as HTMLElement;
    expect(onGroup.querySelector("[aria-pressed='true']")?.textContent).toBe('On');
    expect(onGroup.parentElement?.textContent).toBe(offWords);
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
        return engineWith();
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

  // An act the engine refuses is told where the owner sent it, beside the buttons, and the next act clears it. Fails
  // where the rejection is dropped by reading the engine again, as the owner would see the button do nothing.
  it('says why the engine refused a stop the owner sent, and clears it once another act is sent', async () => {
    let refusing = true;
    const acts: unknown[] = [];
    const source = {
      loadEngine: async () => engineWith(),
      changes: () => () => undefined,
      actOnEngine: async (what: unknown) => {
        acts.push(what);
        if (refusing) throw new Error('the engine refused: it is going down');
        return null;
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
    const stop = () => [...container.querySelectorAll('button')].find((b) => b.textContent === 'Stop');
    expect(container.querySelector('.failed')).toBeNull();
    act(() => stop()?.click());
    await settle();
    expect(acts).toEqual([{ kind: 'close' }]);
    expect(container.querySelector('.failed')?.textContent).toBe('the engine refused: it is going down');
    refusing = false;
    act(() => stop()?.click());
    await settle();
    expect(acts).toEqual([{ kind: 'close' }, { kind: 'close' }]);
    expect(container.querySelector('.failed')).toBeNull();
  });
});
