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

/// An engine with works going on and none paused together, with these parts of it changed.
function engineWith(part: Partial<EngineState> = {}): EngineState {
  return {
    slots: [{ project: 'wf', slots: 3, taken: 1 }],
    going: 5,
    pausedTogether: { byOwner: 0, byEngine: 0, since: null },
    keepWarm: true,
    architectAnswers: false,
    ...part,
  };
}

/// The bar's engine part, on an engine that stands so, and the fixtures' items; the acts the owner does on it are given
/// to `acts`.
async function drawn(engine: EngineState, acts: EngineAct[] = []): Promise<HTMLElement> {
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

  // Reference: the design `the-architect-in-the-flow`, "Slots": each project has its own number of slots. The bar says
  // the slots of every project together, and each project's own on pointing at them, so that a project whose slots are
  // all taken is not hidden by another's that are free.
  it("says the slots of every project together, and each project's own on pointing at them", async () => {
    const drawnEngine = await drawn(
      engineWith({
        slots: [
          { project: 'firn', slots: 1, taken: 1 },
          { project: 'wf', slots: 3, taken: 0 },
        ],
      }),
    );
    const slots = [...drawnEngine.querySelectorAll('.engine span.muted')].find((s) => s.textContent?.startsWith('Slots'));
    expect(slots?.textContent).toBe('Slots 1/4');
    expect(slots?.getAttribute('title')).toContain('firn 1/1, wf 0/3');
  });

  // The stop is asked for on the command line or by a restart on the Settings view: the bar only says that it stands,
  // where the engine's state is said, drawn as a pause the rounds finish under, and offers nothing to stop with.
  it('says the engine is stopping while a stop stands, with the rounds it waits for, and offers no stop', async () => {
    const running = fixtureItems().items.filter((i) => i.work.now.kind === 'round').length;
    expect(running).toBeGreaterThan(0);
    const stopping = await drawn(engineWith({ stopping: { since: Date.now(), atOnce: false } }));
    const words = stopping.querySelector('.engine-words')?.textContent;
    expect(words).toBe(`Stopping: ${running} ${running === 1 ? 'round' : 'rounds'} finishing`);
    expect(stopping.querySelector('.engine-dot-pausing')).not.toBeNull();
    expect(stopping.querySelector('.engine-state')?.getAttribute('title')).toContain('can still merge into main');
    const controls = [...stopping.querySelectorAll('button')].map((b) => b.textContent ?? '');
    expect(controls).toContain('Pause all');
    expect(controls.filter((c) => /stop/i.test(c))).toEqual([]);

    const going = await drawn(engineWith());
    expect(going.querySelector('.engine-words')?.textContent).toMatch(/^Running/);
  });

  const buttons = (bar: HTMLElement) => [...bar.querySelectorAll('button')].map((b) => b.textContent ?? '');
  const press = (bar: HTMLElement, name: string) =>
    act(() => [...bar.querySelectorAll('button')].find((b) => b.textContent === name)?.click());

  // Pause all and Start all each stand on their own condition, so that after one work is let on from a batch both are
  // there: Pause all while a work goes on, Start all while a work stands paused together. Fails where one is the other's
  // switch, and the owner can press only one of them.
  it('offers Pause all while a work goes on and Start all while a work stands paused together, each by its own condition', async () => {
    const none = await drawn(engineWith());
    expect(buttons(none).filter((b) => /all$/.test(b))).toEqual(['Pause all']);
    expect(none.querySelector('.engine-words')?.textContent).not.toContain('paused together');
    expect(none.querySelector('.engine-dot-run')).not.toBeNull();

    const stopped = await drawn(
      engineWith({ going: 0, pausedTogether: { byOwner: 3, byEngine: 0, since: Date.now() } }),
    );
    expect(buttons(stopped).filter((b) => /all$/.test(b))).toEqual(['Start all']);

    const both = await drawn(
      engineWith({ going: 1, pausedTogether: { byOwner: 0, byEngine: 93, since: Date.now() } }),
    );
    expect(buttons(both).filter((b) => /all$/.test(b))).toEqual(['Pause all', 'Start all']);
  });

  // The bar says how many works stand paused together after how the engine stands, and what colour the dot is follows who
  // pressed it: the red of the engine's own pause while any work it paused as it started again stands, whoever pressed
  // the latest batch, the grey of the owner's own where only theirs stand. Fails where the dot follows the latest batch.
  it('says how many works stand paused together, by who, and its dot is red while the engine\'s batch stands', async () => {
    const running = fixtureItems().items.filter((i) => i.work.now.kind === 'round').length;
    const base = `Running: ${running} ${running === 1 ? 'round' : 'rounds'}`;
    const owners = await drawn(engineWith({ going: 0, pausedTogether: { byOwner: 3, byEngine: 0, since: Date.now() } }));
    expect(owners.querySelector('.engine-words')?.textContent).toBe(`${base}, 3 paused together`);
    expect(owners.querySelector('.engine-dot-paused')).not.toBeNull();
    expect(owners.querySelector('.engine-dot-held')).toBeNull();
    expect(owners.querySelector('.engine-state')?.getAttribute('title')).toContain(
      '3 works stand paused together: 3 by the owner, a session or an architect of a project',
    );

    const engines = await drawn(engineWith({ going: 1, pausedTogether: { byOwner: 0, byEngine: 93, since: 1_700_000_000_000 } }));
    expect(engines.querySelector('.engine-words')?.textContent).toMatch(/, 93 paused together$/);
    expect(engines.querySelector('.engine-dot-held')).not.toBeNull();
    expect(engines.querySelector('.engine-state')?.getAttribute('title')).toContain('93 by the engine as it started again');

    // The owner pressed Pause all after the engine's batch, and the engine's works still stand: the dot stays red.
    const mixed = await drawn(engineWith({ going: 0, pausedTogether: { byOwner: 2, byEngine: 90, since: 1_700_000_000_000 } }));
    expect(mixed.querySelector('.engine-words')?.textContent).toBe(`${base}, 92 paused together`);
    expect(mixed.querySelector('.engine-dot-held')).not.toBeNull();
    const title = mixed.querySelector('.engine-state')?.getAttribute('title') ?? '';
    expect(title).toContain('2 by the owner, a session or an architect of a project');
    expect(title).toContain('90 by the engine');
  });

  // Each button does what its name says to the engine, through the one interface: the pause of each work going on, and
  // the letting on of each work that stands paused together.
  it('sends Pause all as a pause and Start all as a resume', async () => {
    const acts: EngineAct[] = [];
    const bar = await drawn(engineWith({ going: 1, pausedTogether: { byOwner: 0, byEngine: 2, since: Date.now() } }), acts);
    press(bar, 'Pause all');
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    press(bar, 'Start all');
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(acts).toEqual([{ kind: 'pause' }, { kind: 'resume' }]);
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
  it('says why the engine refused a pause the owner sent, and clears it once another act is sent', async () => {
    let refusing = true;
    const acts: unknown[] = [];
    const source = {
      loadEngine: async () => engineWith({ going: 5 }),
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
    const pause = () => [...container.querySelectorAll('button')].find((b) => b.textContent === 'Pause all');
    expect(container.querySelector('.failed')).toBeNull();
    act(() => pause()?.click());
    await settle();
    expect(acts).toEqual([{ kind: 'pause' }]);
    expect(container.querySelector('.failed')?.textContent).toBe('the engine refused: it is going down');
    refusing = false;
    act(() => pause()?.click());
    await settle();
    expect(acts).toEqual([{ kind: 'pause' }, { kind: 'pause' }]);
    expect(container.querySelector('.failed')).toBeNull();
  });
});
