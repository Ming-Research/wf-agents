// @vitest-environment happy-dom
import './dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Definition, Given, Listed, SentPart } from './api';
import { Views } from './App';
import type { Route } from './route';
import type { Serves } from './serves';
import { small } from './testing';
import {
  fixtureHalt,
  fixtureCopies,
  fixtureItems,
  fixtureProjects,
  fixtureRound,
  fixtureTold,
  fixtureDoing,
  fixtureSystem,
  fixtureTalk,
  fixtureVersion,
  fixtureWork,
} from './works/fixtures';
import { runPageOf } from './works/pages';
import { type Source, SourceContext } from './works/source';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
  vi.restoreAllMocks();
});

const source: Source = {
  loadCopies: async () => fixtureCopies(),
  loadItems: async () => fixtureItems(),
  loadProjects: async () => fixtureProjects(),
  loadWork: async (n) => fixtureWork(n),
  loadVersion: async (n, block, number) => fixtureVersion(n, block, number),
  loadRun: async (n, run) => runPageOf(fixtureWork(n), run),
  loadRound: async (n, run, round) => fixtureRound(n, run, round),
  loadTold: async (n, run, round) => fixtureTold(n, run, round),
  loadDoing: async (n, run, round) => fixtureDoing(n, run, round),
  followDoing: () => () => undefined,
  loadChanges: async () => {
    throw new Error('not read here');
  },
  loadDiff: async () => {
    throw new Error('not read here');
  },
  loadSystem: async (n, line, session) => fixtureSystem(n, line, session),
  loadHalt: async (n, call) => fixtureHalt(n, call),
  loadTalk: async (item) => fixtureTalk(item),
  sayInTalk: () => Promise.reject(new Error('not said here')),
  act: async () => null,
  changes: () => () => undefined,
};

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

/// The flows the engine of these tests runs.
const LISTED: Listed = {
  flows: [
    { name: 'small', state: 'compiled', cells: ['plan'], lines: ['engineer'], tools: [], limits: small().limits },
  ],
};

/// What the agent of the plan cell is sent as the flow of this name enters it: a task of its own for each flow.
function givenOf(name: string): Given {
  const task: SentPart = {
    what: 'task',
    carried: 'message',
    name: 'task',
    source: 'cells/plan.toml',
    only: null,
    block: null,
    kind: null,
    pieces: [{ piece: 'text', text: `Task of the flow ${name}.` }],
    held: [],
    heldNew: [],
    whole: [],
    items: [],
    after: [],
  };
  return { state: 'compiled', cells: { plan: [task] }, acts: {}, toolFiles: {}, unknown: [], unchecked: null };
}

/// Draws the views and gives the way to go to another route, and how often the flows were read, the list of them and
/// each flow by its name.
function drawViews(first: Route, serves: Serves | null = 'all') {
  let reads = 0;
  const flowsRead: string[] = [];
  const loadFlow = async (name: string): Promise<{ definition: Definition; given: Given }> => {
    reads += 1;
    flowsRead.push(name);
    return { definition: { state: 'compiled', flow: small() }, given: givenOf(name) };
  };
  const loadList = async (): Promise<Listed> => LISTED;
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  const go = (route: Route) =>
    act(() =>
      root.render(
        <SourceContext.Provider value={source}>
          <Views route={route} loadFlow={loadFlow} loadList={loadList} serves={serves} />
        </SourceContext.Provider>,
      ),
    );
  go(first);
  unmount = () => act(() => root.unmount());
  return { container, go, reads: () => reads, flowsRead };
}

const shown = (container: HTMLElement) => container.querySelector('.view:not([hidden])') as HTMLElement;

describe('the views on a server that gives the flow alone', () => {
  it('say so in place of the console and the works, and offer the flow and the sample data', async () => {
    const { container, go } = drawViews({ view: 'works' }, 'flow');
    await settle();
    expect(shown(container).querySelector('table.works')).toBeNull();
    expect(shown(container).textContent).toContain('This server gives the flow alone');
    const links = () => [...shown(container).querySelectorAll('a')].map((a) => a.getAttribute('href'));
    expect(links()).toEqual(['#/flow', '?fixtures#/works']);
    go({ view: 'console' });
    expect(links()).toEqual(['#/flow', '?fixtures#/console']);
    go({ view: 'work', work: 43 });
    expect(links()).toEqual(['#/flow', '?fixtures#/works/43']);
  });

  it('still show the list of the flows, and a flow opened from it', async () => {
    const { container, go } = drawViews({ view: 'flow' }, 'flow');
    await settle();
    expect(shown(container).querySelector('tr.flow-row')).not.toBeNull();
    go({ view: 'flow', name: 'small' });
    await settle();
    expect(shown(container).querySelector('.matrix')).not.toBeNull();
  });

  it('show neither a view nor a failure while the server is being asked', async () => {
    const { container } = drawViews({ view: 'works' }, null);
    await settle();
    expect(shown(container).textContent).toBe('Reading');
  });
});

describe('the views', () => {
  it('shows the view each route names', async () => {
    const { container, go } = drawViews({ view: 'works' });
    await settle();
    expect(shown(container).querySelector('table.works')).not.toBeNull();
    go({ view: 'console' });
    // The console is read when it is first shown.
    expect(shown(container).textContent).toBe('Reading the console');
    go({ view: 'work', work: 43 });
    await settle();
    expect(shown(container).querySelector('.view-name')?.textContent).toBe('List every work');
    go({ view: 'flow' });
    await settle();
    expect(shown(container).querySelector('table.flows')).not.toBeNull();
    go({ view: 'flow', name: 'small' });
    await settle();
    expect(shown(container).querySelector('.matrix')).not.toBeNull();
  });

  it('keeps the flow as the owner left it while another tab or the list of the flows is shown, and does not read it again', async () => {
    const { container, go, reads } = drawViews({ view: 'flow', name: 'small' });
    await settle();
    const plan = () =>
      [...container.querySelectorAll('tbody tr')].find((tr) => tr.querySelector('.block-name')?.textContent === 'plan');
    act(() => (plan()?.querySelector('.head-button') as HTMLElement).click());
    expect(plan()?.className).toContain('chosen');
    go({ view: 'works' });
    await settle();
    expect(container.querySelector('.matrix')?.closest('.view')?.hasAttribute('hidden')).toBe(true);
    // Escape on another tab is not the flow's.
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    });
    go({ view: 'flow', name: 'small' });
    await settle();
    expect(reads()).toBe(1);
    expect(plan()?.className).toContain('chosen');
    // The list of the flows is another view of the flow's tab: the flow opened last stands behind it as it was left.
    go({ view: 'flow' });
    await settle();
    expect(shown(container).querySelector('table.flows')).not.toBeNull();
    expect(container.querySelector('.matrix')?.closest('.view')?.hasAttribute('hidden')).toBe(true);
    go({ view: 'flow', name: 'small' });
    await settle();
    expect(reads()).toBe(1);
    expect(plan()?.className).toContain('chosen');
  });

  it('opens another flow of the list as that flow, with what its agents are sent, not as the one before it', async () => {
    const { container, go, flowsRead } = drawViews({ view: 'flow', name: 'small' });
    await settle();
    // The task the plan cell's panel says its agent is sent, with the text of the task shown.
    const taskOfThePlan = () => {
      act(() => (shown(container).querySelector('thead .cell-head .head-button') as HTMLElement).click());
      const panel = shown(container).querySelector('section[aria-label="Cell plan"]') as HTMLElement;
      const show = [...panel.querySelectorAll('button')].find((b) => b.textContent === 'Show the text');
      if (show !== undefined) act(() => show.click());
      return panel.textContent ?? '';
    };
    expect(taskOfThePlan()).toContain('Task of the flow small.');
    go({ view: 'flow', name: 'other' });
    await settle();
    const other = taskOfThePlan();
    expect(flowsRead).toEqual(['small', 'other']);
    expect(other).toContain('Task of the flow other.');
    expect(other).not.toContain('Task of the flow small.');
  });

  it('chooses the round a link names again however the owner chose after it, and draws the work anew for none of them', async () => {
    const first = fixtureWork(41).steps.find((x) => x.kind === 'run');
    if (first?.kind !== 'run' || first.rounds.length < 2) throw new Error('the first run did not run twice');
    const round = { view: 'work', work: 41, run: first.run, round: first.rounds[1].number } as const;
    // The scrolls to a section that is lit as it is scrolled to, counted as they are made.
    let scrolledToRound = 0;
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      if (this.classList.contains('cw-fold-chosen')) scrolledToRound += 1;
    });
    const { container, go } = drawViews(round);
    await settle();
    expect(scrolledToRound).toBe(1);
    const lit = () => shown(container).querySelectorAll('section.cw-fold-chosen').length;
    const tab = () => shown(container).querySelector('aside [role="tab"][aria-selected="true"]')?.textContent;
    expect(lit()).toBe(1);
    const line = shown(container).querySelector('.view-line') as HTMLElement;
    line.dataset.drawnFirst = 'yes';
    // The owner chooses another row, which the address then says, and looks at another tab of the window.
    go({ view: 'work', work: 41, run: 3 });
    await settle();
    expect(lit()).toBe(0);
    expect(scrolledToRound).toBe(1);
    act(() => {
      [...shown(container).querySelectorAll<HTMLElement>('aside [role="tab"]')].find((t) => t.textContent === 'Usage')?.click();
    });
    expect(tab()).toBe('Usage');
    // The same link followed again chooses its round, on the Step, in the work as it stood.
    go(round);
    await settle();
    expect(lit()).toBe(1);
    expect(scrolledToRound).toBe(2);
    expect(tab()).toBe('Step');
    expect((shown(container).querySelector('.view-line') as HTMLElement).dataset.drawnFirst).toBe('yes');
  });
});
