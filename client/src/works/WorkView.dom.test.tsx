// @vitest-environment happy-dom
import '../dom-setup';

import { type ReactNode, act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { age } from '../console/items';
import { CHOICE_KEYS } from '../kept';
import { levelWords } from '../marks';
import { keyed } from '../testing';
import type { Act, Changed, Items, Now, Pauser, Wait, WorkPage } from '../works-api';
import {
  fixtureHalt,
  fixtureCopies,
  fixtureDoing,
  fixtureItems,
  fixtureProjects,
  fixtureRound,
  fixtureSystem,
  fixtureTalk,
  fixtureTold,
  fixtureVersion,
  fixtureWork,
  manyRuns,
} from './fixtures';
import { pauseDiffers } from './marks';
import { latestPartOf, partOf, runPageOf } from './pages';
import { placeSteps } from './placing';
import { type Source, SourceContext, readerOf, useChanges, useWorkParts } from './source';
import {
  CHOSEN_SECTION,
  EARLIER_RUNS_WORDS,
  NOT_KEPT,
  RESULT_NOT_KEPT,
  clock,
  dollars,
  duration,
  mergesFirstWords,
  ranLast,
  runTook,
} from './words';
import { WorkScreen, WorkView } from './WorkView';
import { WorksList, WorksTable } from './WorksList';

let unmounts: (() => void)[] = [];
afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  document.body.innerHTML = '';
  localStorage.clear();
  vi.restoreAllMocks();
});

/// A promise kept apart, answered when the test says.
interface Deferred<T> {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (e: Error) => void;
}

function deferred<T>(): Deferred<T> {
  let resolve: (value: T) => void = () => undefined;
  let reject: (e: Error) => void = () => undefined;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

/// A source answered from the fixtures, which keeps what the owner did and how often each thing was read, and lets a
/// test say that something changed or that the stream opened again.
interface TestSource extends Source {
  acts: { work: number; what: Act }[];
  reads: { work: number; round: number; items: number };
  changed: (c: Changed) => void;
  opened: () => void;
}

function fixtureSource(over: Partial<Source> = {}): TestSource {
  // Every part that listens, as each opens a stream of its own: the list of the works and the line of the copies in it.
  const listening = new Set<{ onChanged: (c: Changed) => void; onOpened: () => void }>();
  const s: TestSource = {
    acts: [],
    reads: { work: 0, round: 0, items: 0 },
    changed: (c) => listening.forEach((l) => l.onChanged(c)),
    opened: () => listening.forEach((l) => l.onOpened()),
    loadCopies: async () => fixtureCopies(),
    loadItems: async () => {
      s.reads.items += 1;
      return fixtureItems();
    },
    loadProjects: async () => fixtureProjects(),
    loadWork: async (n) => {
      s.reads.work += 1;
      return fixtureWork(n);
    },
    loadVersion: async (n, block, number) => fixtureVersion(n, block, number),
    // One run in full, out of the work this source gives, as the engine would give it.
    loadRun: async (n, run) => runPageOf(over.loadWork === undefined ? fixtureWork(n) : await over.loadWork(n), run),
    loadRound: async (n, run, round) => {
      s.reads.round += 1;
      return fixtureRound(n, run, round);
    },
    loadTold: async (n, run, round) => fixtureTold(n, run, round),
    loadDoing: async (n, run, round) => fixtureDoing(n, run, round),
    followDoing: () => () => undefined,
    loadChanges: (n) => Promise.reject(new Error(`work ${n} changed no files`)),
    loadDiff: (n) => Promise.reject(new Error(`work ${n} changed no files`)),
    loadSystem: async (n, line, session) => fixtureSystem(n, line, session),
    loadHalt: async (n, call) => fixtureHalt(n, call),
    loadTalk: async (item) => fixtureTalk(item),
    sayInTalk: () => Promise.reject(new Error('not said here')),
    act: async (work, what) => {
      s.acts.push({ work, what });
      return null;
    },
    changes: (onChanged, onOpened) => {
      const listener = { onChanged, onOpened };
      listening.add(listener);
      return () => listening.delete(listener);
    },
    ...over,
  };
  return s;
}

/// Lets what was set going (reads, acts) come to its end.
async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

function draw(element: ReactNode, source: Source): HTMLElement {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  act(() => root.render(<SourceContext.Provider value={source}>{element}</SourceContext.Provider>));
  unmounts.push(() => act(() => root.unmount()));
  return container;
}

/// Draws the work as the fixtures give it, its item read, and counts how often what the owner did had it read again.
async function drawWork(
  work: number | WorkPage,
  // A page drawn as it is given has its runs read whole from it, as the engine would give them.
  source = fixtureSource(typeof work === 'number' ? {} : { loadRun: async (_work, run) => runPageOf(work as WorkPage, run) }),
) {
  const acted = { times: 0 };
  const page = draw(
    <WorkScreen page={typeof work === 'number' ? fixtureWork(work) : work} onActed={() => (acted.times += 1)} />,
    source,
  );
  await settle();
  return { page, source, acted };
}

/// Why the round of the fixtures' work 50 failed.
const FAILED = "The agent's program exited with status 1: the session could not be resumed.";

const texts = (root: ParentNode, selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.trim() ?? '');

async function click(element: Element | null | undefined) {
  if (!element) throw new Error('nothing to click');
  await act(async () => {
    (element as HTMLElement).click();
    // What the click reads (a content, a round) comes after a few turns of the event loop.
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

const button = (root: ParentNode, words: string) =>
  [...root.querySelectorAll('button')].find((b) => b.textContent?.trim() === words) as HTMLButtonElement | undefined;

/// The works the list shows, by their numbers, in its order.
const listed = (page: ParentNode) =>
  [...page.querySelectorAll<HTMLElement>('tbody tr.work-row')].map((r) => Number(r.dataset.work));

/// The fixtures' items, every one of one project, so that the list is one group, in the list's own order.
const ofOneProject = (items: Items): Items => ({
  ...items,
  items: items.items.map((item) => ({ ...item, project: 'wf-agents' })),
});

/// The list's groups, each its section, in order.
const groupsOf = (page: ParentNode) => [...page.querySelectorAll<HTMLElement>('main > section.project-group')];

/// A group's head: its name, its count with what it counts, and its note.
const headOf = (group: HTMLElement) => {
  const head = group.querySelector('h2.project-head') as HTMLElement;
  const count = head.querySelector('.project-count') as HTMLElement;
  return {
    head,
    button: head.querySelector('button') as HTMLButtonElement,
    name: head.querySelector('button > .mono, button > .muted')?.textContent,
    count: `${count.textContent} (${count.title})`,
    note: head.querySelector('.project-note')?.textContent,
  };
};

/// What the works of a project of the fixtures' items cost, as their column of costs counts it.
const costOf = (items: Items, project: string | null) =>
  dollars(items.items.filter((i) => i.project === project).reduce((sum, i) => sum + i.work.spent.usdMicros, 0));

/// The rows of the work's history: a run's, and the lines between them.
const runRows = (page: HTMLElement) => [...page.querySelectorAll<HTMLElement>('tbody tr.step-row')];

/// Chooses the run of the row at this place among the runs' rows, by its names at the left.
async function chooseRun(page: HTMLElement, index: number) {
  await click(runRows(page)[index]?.querySelector('.step-lead button'));
}

/// What the item's window shows under its tabs: the Step, once a run is chosen.
const step = (page: HTMLElement) => page.querySelector('aside .drawer-body') as HTMLElement;

/// A part of the Step by its label's first words.
const part = (root: ParentNode, label: string) =>
  [...root.querySelectorAll<HTMLElement>('section.cw-fold')].find((p) =>
    p.querySelector('.cw-fold-head')?.textContent?.startsWith(label),
  ) as HTMLElement;

describe('the list of works', () => {
  // Every state shown, so that each work of the fixtures is listed: the filter by state is tried on its own, below.
  beforeEach(() => localStorage.setItem(CHOICE_KEYS.worksHidden, ''));

  it('lists the work of every item, what happened last first, those waiting for the owner edged, and a row opens its work', async () => {
    const page = draw(<WorksTable items={ofOneProject(fixtureItems())} />, fixtureSource());
    const rows = [...page.querySelectorAll('tbody tr.work-row')] as HTMLElement[];
    // The list is the record of every work, ordered by when something last happened; a work's state orders it only by
    // its own column.
    expect(rows.map((r) => Number(r.dataset.work))).toEqual([42, 50, 43, 44, 45, 46, 49, 41, 47, 48]);
    expect(rows.map((r) => r.classList.contains('for-owner'))).toEqual([
      false,
      true,
      true,
      true,
      true,
      false,
      false,
      true,
      false,
      false,
    ]);
    // The column of states holds the state and the cell alone, never why (principle a-column-holds-what-is-alike).
    expect(rows[2].querySelector('.now-words')?.textContent).toBe('Waiting for the owner · plan');
    expect(rows[2].querySelectorAll('.strip .state-mark')).toHaveLength(6);
    await click(rows[7]);
    expect(window.location.hash).toBe('#/works/41');
  });

  it('orders the list by the column whose head is pressed, a second press turning it, and keeps the order in the browser', async () => {
    const page = draw(<WorksTable items={ofOneProject(fixtureItems())} />, fixtureSource());
    const head = (name: string) => button(page, name) as HTMLButtonElement;
    await click(head('#'));
    expect(listed(page)).toEqual([50, 49, 48, 47, 46, 45, 44, 43, 42, 41]);
    expect(head('#').closest('th')?.getAttribute('aria-sort')).toBe('descending');
    await click(head('#'));
    expect(listed(page)).toEqual([41, 42, 43, 44, 45, 46, 47, 48, 49, 50]);
    expect(head('#').closest('th')?.getAttribute('aria-sort')).toBe('ascending');
    // By state: what waits for the owner first, then the stuck, what runs, what waits for another, what is paused,
    // what merged and what was cancelled; works of one state as the list's first order has them.
    await click(head('State'));
    expect(listed(page)).toEqual([50, 43, 44, 45, 41, 49, 42, 46, 47, 48]);
    // Drawn anew, the list keeps the order last pressed.
    expect(listed(draw(<WorksTable items={ofOneProject(fixtureItems())} />, fixtureSource()))).toEqual([
      50, 43, 44, 45, 41, 49, 42, 46, 47, 48,
    ]);
  });

  it('orders each group by the order pressed in any group, the same for every group', async () => {
    const page = draw(<WorksTable items={fixtureItems()} projects={fixtureProjects().names} />, fixtureSource());
    const heads = (name: string) =>
      [...page.querySelectorAll<HTMLButtonElement>('th button.order-head')].filter((b) => b.textContent === name);
    // Every group's table has its own head, with a button for each column that orders the list.
    expect(heads('#')).toHaveLength(4);
    await click(heads('#')[2]);
    expect(groupsOf(page).map(listed)).toEqual([[47, 45, 43], [50, 46, 42], [48, 44, 41], [49]]);
    expect(heads('#').map((h) => h.closest('th')?.getAttribute('aria-sort'))).toEqual(Array(4).fill('descending'));
  });

  it("stands each work in its own project's group, in order of the projects' names, the group of no project last, each headed outside its table", () => {
    const items = fixtureItems();
    const page = draw(<WorksTable items={items} projects={fixtureProjects().names} />, fixtureSource());
    const groups = groupsOf(page);
    expect(groups.map((g) => headOf(g).name)).toEqual(['Whitefoot', 'example', 'wf-agents', 'no project']);
    // A work that waits for the owner stands in its own project's group, as every other does: 50 in example's, 44 and
    // 41 in wf-agents'.
    expect(groups.map(listed)).toEqual([[43, 45, 47], [42, 50, 46], [44, 41, 48], [49]]);
    expect(groups.map((g) => [...g.querySelectorAll('tr.for-owner')].map((r) => Number((r as HTMLElement).dataset.work)))).toEqual([
      [43, 45],
      [50],
      [44, 41],
      [],
    ]);
    // Each head says how many works its group holds and what they cost, and stands outside the group's table, which
    // has a head of its own.
    expect(groups.map((g) => [headOf(g).count, headOf(g).note])).toEqual([
      ['3 (3 works)', costOf(items, 'Whitefoot')],
      ['3 (3 works)', costOf(items, 'example')],
      ['3 (3 works)', costOf(items, 'wf-agents')],
      ['1 (1 work)', costOf(items, null)],
    ]);
    for (const g of groups) {
      expect(headOf(g).head.closest('table')).toBeNull();
      expect(g.querySelectorAll('table.works > thead th')).toHaveLength(9);
    }
    // The view's line counts every work and what waits for the owner, and holds no choice of a project.
    expect(page.querySelector('.view-facts')?.textContent).toBe('10 works, 5 things wait for the owner');
    expect(page.querySelector('.view-line select')).toBeNull();
  });

  it('orders the groups as the owner ordered the projects in the console, and takes a new order at the next drawing', () => {
    localStorage.setItem('wf-agents.project-order', JSON.stringify(['wf-agents', 'gone', 'Whitefoot']));
    const container = document.body.appendChild(document.createElement('div'));
    const root = createRoot(container);
    unmounts.push(() => act(() => root.unmount()));
    const source = fixtureSource();
    const list = () => (
      <SourceContext.Provider value={source}>
        <WorksTable items={fixtureItems()} projects={fixtureProjects().names} />
      </SourceContext.Provider>
    );
    const names = () => groupsOf(container).map((g) => headOf(g).name);
    act(() => root.render(list()));
    // The projects the order names that have a group, then the others in order of their names, no project last.
    expect(names()).toEqual(['wf-agents', 'Whitefoot', 'example', 'no project']);
    // The console orders the projects anew while the list is open: the list's next drawing takes the new order.
    localStorage.setItem('wf-agents.project-order', JSON.stringify(['example']));
    act(() => root.render(list()));
    expect(names()).toEqual(['example', 'Whitefoot', 'wf-agents', 'no project']);
    expect(listed(groupsOf(container)[0])).toEqual([42, 50, 46]);
  });

  it('heads a project with no work as any other, its count nought, and says under it that it has none', () => {
    const page = draw(<WorksTable items={fixtureItems(8)} projects={fixtureProjects(8).names} />, fixtureSource());
    const groups = groupsOf(page);
    expect(groups.map((g) => headOf(g).name)).toEqual([
      'Whitefoot',
      'example',
      'project-4',
      'project-5',
      'project-6',
      'project-7',
      'project-8',
      'wf-agents',
      'no project',
    ]);
    const none = groups[6];
    expect([headOf(none).count, headOf(none).note]).toEqual(['0 (0 works)', '$0.00']);
    expect(none.querySelector('table')).toBeNull();
    expect(none.querySelector('.message')?.textContent).toBe('No item of project project-8 has a work yet');
    expect(groups.map((g) => listed(g).length)).toEqual([3, 1, 1, 1, 1, 1, 0, 1, 1]);
  });

  it('folds a group away at a press on its head and opens it again at the next, and keeps which are folded in the browser', async () => {
    const page = draw(<WorksTable items={fixtureItems()} projects={fixtureProjects().names} />, fixtureSource());
    const example = () => groupsOf(page)[1];
    await click(headOf(example()).button);
    expect(headOf(example()).button.getAttribute('aria-expanded')).toBe('false');
    expect(example().querySelector('table')).toBeNull();
    // Folded, its head still says what it holds, and the other groups stay open.
    expect(headOf(example()).count).toBe('3 (3 works)');
    expect(listed(page)).toEqual([43, 45, 47, 44, 41, 48, 49]);
    expect(JSON.parse(localStorage.getItem('wf-agents.works-folded') ?? '')).toEqual(['example']);
    // Drawn anew, the list keeps the group folded.
    const again = draw(<WorksTable items={fixtureItems()} projects={fixtureProjects().names} />, fixtureSource());
    expect(groupsOf(again).map((g) => headOf(g).button.getAttribute('aria-expanded'))).toEqual([
      'true',
      'false',
      'true',
      'true',
    ]);
    await click(headOf(example()).button);
    expect(listed(example())).toEqual([42, 50, 46]);
    expect(localStorage.getItem('wf-agents.works-folded')).toBeNull();
  });

  it('groups the works by the projects their items name where the projects cannot be read', async () => {
    const page = draw(<WorksList />, fixtureSource({ loadProjects: () => Promise.reject(new Error('no such route')) }));
    await settle();
    expect(groupsOf(page).map((g) => headOf(g).name)).toEqual(['Whitefoot', 'example', 'wf-agents', 'no project']);
    expect(listed(page)).toHaveLength(10);
  });

  it('gives each column one width in every group, the widest it is in any, worked out again as a group folds', async () => {
    // Each column of a table as wide as a hundred and ten for each of the table's rows; the title's is not fitted.
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
      const column = (this as HTMLElement).dataset?.column;
      const rows = this.closest('table')?.querySelectorAll('tbody tr').length ?? 0;
      const width = column === undefined ? 0 : 100 + 10 * rows;
      return { width, height: 0, x: 0, y: 0, top: 0, left: 0, right: width, bottom: 0, toJSON: () => ({}) } as DOMRect;
    });
    const page = draw(<WorksTable items={fixtureItems(8)} projects={fixtureProjects(8).names} />, fixtureSource());
    const list = page.querySelector('main.list-view') as HTMLElement;
    const fitted = () =>
      ['item', 'title', 'state', 'cells', 'level', 'cell-level', 'cost', 'time', 'last'].map((c) =>
        list.style.getPropertyValue(`--fit-col-${c}`),
      );
    // Whitefoot's table has three rows, every other one.
    expect(fitted()).toEqual(['130px', '', '130px', '130px', '130px', '130px', '130px', '130px', '130px']);
    await click(headOf(groupsOf(page)[0]).button);
    expect(fitted()).toEqual(['110px', '', '110px', '110px', '110px', '110px', '110px', '110px', '110px']);
    await click(headOf(groupsOf(page)[0]).button);
    expect(fitted()[0]).toBe('130px');
  });

  it("says that a work the engine paused waits for the owner in the owner's tone, its stop's cell in red, and a fault in the tone of what failed", () => {
    const page = draw(<WorksTable items={fixtureItems()} />, fixtureSource());
    const row = page.querySelector('[data-work="50"]') as HTMLElement;
    expect(row.querySelector('.now-words')?.textContent).toBe('Waiting for the owner · implement');
    expect(row.querySelector('.now')?.className).toContain('now-owner');
    expect(row.querySelector('.now-paused')).toBeNull();
    // The cell the work is stopped at is filled in the stop's red, and no other, and says it is stopped.
    const marks = [...row.querySelectorAll<HTMLElement>('.strip .state-mark')];
    expect(marks.filter((m) => m.style.background === 'var(--red)').map((m) => m.title)).toEqual([
      'implement: stopped, 0 runs finished',
    ]);
    const fault = page.querySelector('[data-work="49"]') as HTMLElement;
    expect(fault.querySelector('.now-words')?.textContent).toBe('Stuck');
    expect(fault.querySelector('.now')?.className).toContain('now-failed');
  });

  it('says beside its state that a work merges first, and until when', () => {
    const items = fixtureItems();
    const until = Date.UTC(2026, 10, 9, 15, 30);
    items.items.find((item) => item.work.number === 46)!.work.mergesFirstUntil = until;
    const page = draw(<WorksTable items={items} />, fixtureSource());
    expect(page.querySelector('[data-work="46"] .now-first')?.textContent).toBe(mergesFirstWords(until));
  });

  it("says the owner's pause beside its state wherever it holds the work, and the engine's pause by the state alone", () => {
    const at = (now: Now, paused: Pauser | null, waits: Wait[] = []) => keyed({ now, cells: [], waits, paused });
    const pause: Wait = { key: 'pause', why: 'x', ends: { kind: 'resume' } };
    const question: Wait = { key: 'answer-scope', why: 'Which scope?', ends: { kind: 'answer', question: 'scope', version: 3 } };
    const merge: Now = { kind: 'waits', at: 'merge', on: [{ kind: 'precondition', test: 'asked', words: 'asked', by: [{ kind: 'owner' }] }] };
    expect(pauseDiffers(at({ kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null }, 'owner'))).toBe(false);
    const engine = at({ kind: 'paused', ran: true, at: 'plan', by: 'engine', why: 'A round failed.' }, 'engine', [pause]);
    expect(pauseDiffers(engine)).toBe(false);
    // The owner's pause holds a work that waits for the owner as well: both are said.
    expect(pauseDiffers(at(merge, 'owner', [question]))).toBe(true);
    // The engine's pause beside what else waits for the owner is said by the state alone.
    expect(pauseDiffers(at(merge, 'engine', [pause, question]))).toBe(false);
    expect(pauseDiffers(at({ kind: 'waits', at: 'plan', on: [{ kind: 'slot' }] }, 'owner'))).toBe(true);
    expect(pauseDiffers(at({ kind: 'round', cell: 'plan', run: 1, round: 1, since: 0 }, 'owner'))).toBe(true);
    expect(pauseDiffers(at({ kind: 'merged', time: 5000 }, 'owner'))).toBe(false);
    // Not started is the state of a pause no round of the work has begun: it says the pause itself, and no `Paused` stands
    // beside it; a round under way under the pause is something else, and the pause is said beside it.
    expect(pauseDiffers(at({ kind: 'paused', ran: false, at: 'plan', by: 'owner', why: null }, 'owner'))).toBe(false);
    expect(pauseDiffers(at({ kind: 'waits', at: 'plan', on: [{ kind: 'slot' }] }, null))).toBe(false);
    const page = draw(<WorksTable items={fixtureItems()} />, fixtureSource());
    expect(page.querySelector('[data-work="46"] .now-paused')).toBeNull();
  });

  it('keeps the list when a read fails, says so, and reads again when the stream opens again', async () => {
    let fail = false;
    const source = fixtureSource();
    const base = source.loadItems;
    source.loadItems = () => (fail ? Promise.reject(new Error('the server went away')) : base());
    const page = draw(<WorksList />, source);
    await settle();
    expect(page.querySelectorAll('tbody tr.work-row')).toHaveLength(10);
    fail = true;
    act(() => source.changed({ works: [41], items: true, copies: false, accounts: false, observations: false }));
    await settle();
    expect(page.querySelectorAll('tbody tr.work-row')).toHaveLength(10);
    expect(page.querySelector('.read-failed')?.textContent).toContain('the server went away');
    fail = false;
    const before = source.reads.items;
    act(() => source.opened());
    await settle();
    expect(source.reads.items).toBe(before + 1);
    expect(page.querySelector('.read-failed')).toBeNull();
  });
});

describe('the filter of the list of works by state', () => {
  /// What the owner sees, followed by the pressed state, title and spoken name.
  const buttons = (page: ParentNode) =>
    [...page.querySelectorAll<HTMLButtonElement>('.state-choices button')].map((b) => [
      b.querySelector('.state-choice-name')?.textContent,
      b.querySelector('.mono')?.textContent,
      b.querySelector('.state-choice-status')?.textContent,
      b.getAttribute('aria-pressed'),
      b.title,
      b.getAttribute('aria-label'),
    ]);
  const pressing = (page: ParentNode, says: string) =>
    [...page.querySelectorAll<HTMLButtonElement>('.state-choices button')].find((b) => b.title.startsWith(says));

  it('hides the works merged, cancelled and not started until the owner chooses, and says how many it hides', () => {
    const page = draw(<WorksTable items={ofOneProject(fixtureItems())} />, fixtureSource());
    // 47 merged and 48 cancelled are left out; the rest stand in the list's order.
    expect(listed(page)).toEqual([42, 50, 43, 44, 45, 46, 49, 41]);
    expect(page.querySelector('.view-facts')?.textContent).toBe('10 works, 2 hidden by state, 5 things wait for the owner');
    // Every state has a button in the same order, even when no works are in it.
    expect.soft(buttons(page)).toEqual([
      ['5', 'true', 'Waiting for the owner: 5 works, shown. Press to hide them'],
      ['1', 'true', 'Stuck: 1 work, shown. Press to hide it'],
      ['1', 'true', 'Running: 1 work, shown. Press to hide it'],
      ['0', 'true', 'Waiting: 0 works, shown. Press to hide them'],
      ['0', 'true', 'Idle: 0 works, shown. Press to hide them'],
      ['1', 'true', 'Paused: 1 work, shown. Press to hide it'],
      ['0', 'true', 'On hold: 0 works, shown. Press to hide them'],
      ['0', 'true', 'Out of scope: 0 works, shown. Press to hide them'],
      ['0', 'false', 'Not started: 0 works, hidden. Press to show them'],
      ['1', 'false', 'Merged: 1 work, hidden. Press to show it'],
      ['0', 'false', 'Completed without changes: 0 works, hidden. Press to show them'],
      ['1', 'false', 'Cancelled: 1 work, hidden. Press to show it'],
    ].map(([count, pressed, says]) => [says.split(':')[0], count, pressed === 'true' ? 'Shown' : 'Hidden', pressed, says, says]));
    // Each button's sign is the dot of its state, in the tone the state lines of its works take: On hold's in the
    // orange of a hold (decision a-hold-has-an-orange-of-its-own).
    const dots = [...page.querySelectorAll('.state-choices button .now')].map((d) => d.className);
    expect(dots).toEqual([
      'now now-owner', 'now now-failed', 'now now-running', 'now now-quiet', 'now now-quiet',
      'now now-quiet', 'now now-onHold', 'now now-quiet', 'now now-quiet', 'now now-done', 'now now-done',
      'now now-quiet',
    ]);
  });

  it('shows a state again at a press, hides one at a press, and keeps in the browser the states hidden', async () => {
    const page = draw(<WorksTable items={ofOneProject(fixtureItems())} />, fixtureSource());
    await click(pressing(page, 'Merged'));
    expect(listed(page)).toEqual([42, 50, 43, 44, 45, 46, 49, 41, 47]);
    expect(localStorage.getItem(CHOICE_KEYS.worksHidden)).toBe('notStarted,completed,cancelled');
    await click(pressing(page, 'Running'));
    expect(listed(page)).toEqual([50, 43, 44, 45, 46, 49, 41, 47]);
    expect(page.querySelector('.view-facts')?.textContent).toBe('10 works, 2 hidden by state, 5 things wait for the owner');
    expect(localStorage.getItem(CHOICE_KEYS.worksHidden)).toBe('running,notStarted,completed,cancelled');
    // Drawn anew, as after a reload, the list hides what the owner last chose.
    expect(listed(draw(<WorksTable items={ofOneProject(fixtureItems())} />, fixtureSource()))).toEqual([
      50, 43, 44, 45, 46, 49, 41, 47,
    ]);
    // Every state shown, it says nothing of hidden works.
    for (const state of ['Not started', 'Completed without changes', 'Cancelled', 'Running']) {
      await click(pressing(page, state));
    }
    expect(listed(page)).toHaveLength(10);
    expect(page.querySelector('.view-facts')?.textContent).toBe('10 works, 5 things wait for the owner');
    expect(localStorage.getItem(CHOICE_KEYS.worksHidden)).toBe('');
  });

  it('keeps the states hidden, not those shown, so that a state it does not know is shown', () => {
    // Kept by a page that knew a state this one does not: only merged is hidden, and cancelled is shown.
    localStorage.setItem(CHOICE_KEYS.worksHidden, 'merged,gone');
    const page = draw(<WorksTable items={ofOneProject(fixtureItems())} />, fixtureSource());
    expect(listed(page)).toEqual([42, 50, 43, 44, 45, 46, 49, 41, 48]);
  });

  it("says in each group's head how many of its works are shown and how many hidden, and in a group whose works are all hidden, that they are", async () => {
    const items = fixtureItems();
    const page = draw(<WorksTable items={items} projects={fixtureProjects().names} />, fixtureSource());
    await click(pressing(page, 'Stuck'));
    const groups = groupsOf(page);
    expect(groups.map((g) => [headOf(g).name, headOf(g).count, headOf(g).note])).toEqual([
      ['Whitefoot', '2 (2 works shown, 1 hidden by state)', costOf(items, 'Whitefoot')],
      ['example', '3 (3 works)', costOf(items, 'example')],
      ['wf-agents', '2 (2 works shown, 1 hidden by state)', costOf(items, 'wf-agents')],
      ['no project', '0 (0 works shown, 1 hidden by state)', costOf(items, null)],
    ]);
    // What a group's works cost counts those hidden too, and says so where it hides any.
    expect(groups.map((g) => g.querySelector('.project-note')?.getAttribute('title'))).toEqual([
      'What all its works cost, those hidden too',
      'What its works cost',
      'What all its works cost, those hidden too',
      'What all its works cost, those hidden too',
    ]);
    expect(groups[3].querySelector('table')).toBeNull();
    expect(groups[3].querySelector('.message')?.textContent).toBe('Its one work is hidden by state');
  });
});

describe("a work's line", () => {
  it('leads back where the owner came from and names the item by its number and its title, with the legend of the history at its right, and nothing the window says', async () => {
    const { page } = await drawWork(41);
    const line = page.querySelector('.view-line') as HTMLElement;
    expect(line.querySelector('a.link')?.getAttribute('href')).toBe('#/works');
    expect(texts(line, '.view-title > *')).toEqual([
      '← Back',
      'W41 #141',
      'Show the cost of each round on the works page',
    ]);
    expect(texts(line, '.legend li').slice(0, 2)).toEqual(['wakes', 'way back']);
    // Where the page was opened on the work itself, with nothing of it to go back to, the way back leads to the works.
    await click(line.querySelector('.view-title a.link') as HTMLElement);
    expect(window.location.hash).toBe('#/works');
    // What the item's window says, the state, the cost and the owner's buttons, is not said again here.
    expect(line.querySelector('.now-words')).toBeNull();
    expect(button(line, 'Cancel item')).toBeUndefined();
  });

  it("names the work by its number, as the engine writes it, where no item the page read has it for its work", async () => {
    const { page } = await drawWork(41, fixtureSource({ loadItems: async () => ({ items: [] }) }));
    expect(page.querySelector('.cw-empty')?.textContent).toBe('No item the page read has W41 for its work');
  });
});

describe('a work as it is read', () => {
  it('says it is reading, then shows the work, and reads it again when it changed', async () => {
    const source = fixtureSource();
    const page = draw(<WorkView work={41} />, source);
    expect(page.textContent).toContain('Reading W41');
    await settle();
    expect(page.querySelector('.view-name')?.textContent).toBe('Show the cost of each round on the works page');
    act(() => source.changed({ works: [41], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(source.reads.work).toBe(2);
    // A change to another work does not read this one again.
    act(() => source.changed({ works: [42], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(source.reads.work).toBe(2);
  });

  it('keeps what is shown when a read fails, says so, and reads again when the stream opens again', async () => {
    let fail = false;
    const source = fixtureSource();
    const base = source.loadWork;
    source.loadWork = (n) => (fail ? Promise.reject(new Error('the server went away')) : base(n));
    const page = draw(<WorkView work={41} />, source);
    await settle();
    fail = true;
    act(() => source.changed({ works: [41], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(page.querySelector('.read-failed')?.textContent).toBe(
      'The work could not be read again: the server went away. What is shown is from before.',
    );
    expect(runRows(page)).toHaveLength(placeSteps(fixtureWork(41)).filter((r) => r.divider === null).length);
    fail = false;
    act(() => source.opened());
    await settle();
    expect(page.querySelector('.read-failed')).toBeNull();
  });

  it('reads one at a time, and once more after a read that changes came during, so the newest is shown last', async () => {
    const answers: Deferred<WorkPage>[] = [];
    const source = fixtureSource({
      loadWork: () => {
        const d = deferred<WorkPage>();
        answers.push(d);
        return d.promise;
      },
    });
    const page = draw(<WorkView work={41} />, source);
    answers[0].resolve(fixtureWork(41));
    await settle();
    act(() => source.changed({ works: [41], items: false, copies: false, accounts: false, observations: false }));
    act(() => source.changed({ works: [41], items: false, copies: false, accounts: false, observations: false }));
    act(() => source.changed({ works: [41], items: false, copies: false, accounts: false, observations: false }));
    expect(answers).toHaveLength(2);
    answers[1].resolve({ ...fixtureWork(41), title: 'Older' });
    await settle();
    expect(answers).toHaveLength(3);
    answers[2].resolve({ ...fixtureWork(41), title: 'Newer' });
    await settle();
    expect(answers).toHaveLength(3);
    expect(page.querySelector('.view-name')?.textContent).toBe('Newer');
  });

  it('reads a round under way each time, and an ended round once', async () => {
    const source = fixtureSource();
    const reader = readerOf(source, 41);
    await reader.round(1, 2, true);
    await reader.round(1, 2, true);
    expect(source.reads.round).toBe(1);
    await reader.round(1, 2, false);
    await reader.round(1, 2, false);
    expect(source.reads.round).toBe(3);
  });
});

describe('the history of a work', () => {
  it("has a column for each cell, headed by its id, and a row for each run, named by what woke it, its mark in its cell's column", async () => {
    const { page } = await drawWork(41);
    expect(texts(page, 'thead .cell-id')).toEqual(['plan', 'deep_research', 'implement', 'review', 'check', 'merge']);
    // A head chooses nothing on the history: it says the cell's title on pointing at it.
    expect(page.querySelector('thead [data-key="cell:plan"] .head-still')?.getAttribute('title')).toContain('plan Plan');
    // The flow's lines are drawn as the flow's matrix draws them: under the title `lines`, and with no word of their
    // kind after their names.
    expect(texts(page, 'thead .band-title th')).toEqual(['lines']);
    const lineRows = [...page.querySelectorAll('thead tr.line-row')];
    expect(lineRows.length).toBeGreaterThan(0);
    expect(lineRows[0].previousElementSibling?.classList.contains('band-title')).toBe(true);
    expect(page.querySelectorAll('thead .row-label')).toHaveLength(0);
    const rows = runRows(page);
    // A run is a row, and a write is none: the owner's request and words and what the outside wrote woke the runs
    // whose rows name them.
    expect(rows).toHaveLength(12);
    expect(rows.map((r) => texts(r, '.step-lead .block-name').join(' '))).toEqual([
      'request',
      'plan',
      'solution',
      'opinions_plan',
      'plan',
      'plan',
      'code',
      'opinions_implement',
      'code',
      'opinions_implement',
      'code',
      'main',
    ]);
    // Who wrote what woke a run, where it is not a run: the owner's sign and the outside's.
    expect(rows[0].querySelector('.step-lead svg')?.getAttribute('aria-label')).toBe('the owner');
    expect(rows[11].querySelector('.step-lead svg')?.getAttribute('aria-label')).toBe('the outside');
    // The run abandoned stands in the implementation's column, marked as one that runs again.
    const abandoned = rows[2].querySelectorAll('td')[2];
    expect(abandoned.querySelector('.state-mark')?.getAttribute('title')).toBe('implement: runs again');
    expect(rows[2].querySelectorAll('.state-mark')).toHaveLength(1);
  });

  it('draws an arrow from the column of the cell whose run wrote what woke a run to its mark, in the accent where it runs back', async () => {
    const { page } = await drawWork(41);
    const rows = runRows(page);
    // The review's opinions sent the implementation round twice: those two arrows run back.
    expect(rows.map((r, i) => (r.querySelector('.row-arrow.back') ? i : -1)).filter((i) => i >= 0)).toEqual([7, 9]);
    // Every other run woken by another cell's run has an arrow a write runs; those the owner and the outside woke, and
    // the plan's first run, none.
    expect(rows.map((r, i) => (r.querySelector('.row-arrow.wakes') ? i : -1)).filter((i) => i >= 0)).toEqual([
      1, 2, 4, 5, 6, 8, 10,
    ]);
    // The arrow's start says the run that wrote, on pointing at it.
    expect(rows[7].querySelectorAll('td')[3].getAttribute('title')).toBe('review: outputs opinions_implement v1');
  });

  it('marks on the mark of a run how many times what it handed in was sent back, saying it on pointing, and on no other run', async () => {
    // In the long history the deep research, the second run, was sent back once.
    const long = runRows((await drawWork(41)).page).map((r) => r.querySelector('.sent-back'));
    expect(long.map((m) => m?.textContent ?? null)).toEqual(long.map((_, i) => (i === 1 ? '1' : null)));
    expect(long[1]?.getAttribute('title')).toBe('sent back 1 time');
    // In work 44 the implementation, after the plan, was sent back twice.
    const twice = runRows((await drawWork(44)).page).map((r) => r.querySelector('.sent-back'));
    expect(twice.map((m) => m?.textContent ?? null)).toEqual([null, '2']);
    expect(twice[1]?.getAttribute('title')).toBe('sent back 2 times');
  });

  it('says at the right how long each run took, coloured as a card colours its age, and its level, effort and model', async () => {
    const work = structuredClone(fixtureWork(41));
    // The plan's first run made to take two hours, past the hour after which a run is red.
    const first = work.steps.find((s) => s.kind === 'run');
    if (first?.kind !== 'run' || first.end === null) throw new Error('not the fixture');
    first.end = { ...first.end, time: first.time + 2 * 3_600_000 };
    const { page } = await drawWork(work);
    const runs = work.steps.flatMap((s) => (s.kind === 'run' ? [s] : []));
    const rows = runRows(page);
    const facts = rows.map((r) => [...r.querySelectorAll('td.words .run-facts > span')].map((s) => s.textContent));
    expect(facts).toEqual(
      runs.map((run) => {
        const ran = ranLast(run);
        return [
          duration(runTook(run, 0)),
          ran === null ? '' : levelWords(ran.level, 0),
          ran?.effort ?? '',
          ran?.model ?? '',
        ];
      }),
    );
    // Grey under half an hour, amber to an hour, red past it: the implementation's first run took 31m 36s, and the
    // plan's two hours.
    const tones = rows.map((r) => r.querySelector('.step-time')?.className.split(' ').at(-1));
    expect(tones).toEqual(runs.map((run) => age(runTook(run, 0)).tone));
    expect(tones.slice(0, 3)).toEqual(['danger', 'success', 'attention']);
    // The check, an engine's cell, ran on no model.
    expect(facts[11].slice(1)).toEqual(['', '', '']);
    expect(rows[11].querySelector('td.words')?.getAttribute('title')).toMatch(/^Began \d{4}-/);
  });

  it("draws a line between the runs where the work was paused, saying what was done at the right", async () => {
    const { page } = await drawWork(50);
    expect(page.querySelectorAll('tbody tr.divider-row')).toHaveLength(1);
    const divider = page.querySelector('tbody tr.divider-row') as HTMLElement;
    expect(divider.querySelector('.divider-words')?.textContent).toBe('paused');
    expect(divider.title).toContain(`the engine paused: ${FAILED}`);
    // The run the work is stopped at is marked so.
    expect(runRows(page)[1].querySelector('.state-mark')?.getAttribute('title')).toBe('implement: stopped');
    expect((await drawWork(41)).page.querySelectorAll('tbody tr.divider-row')).toHaveLength(0);
  });

  it('draws the end of an item as merged outside the engine as a line like a cancel, with its reason, and no pull request in it', async () => {
    const work = structuredClone(fixtureWork(41));
    const last = work.steps[work.steps.length - 1];
    work.steps.push({ kind: 'mergedOutside', at: last.at + 1, time: last.time + 1000, why: 'Done in a session.' });
    const { page } = await drawWork(work);
    expect(page.querySelectorAll('tbody tr.divider-row')).toHaveLength(1);
    const divider = page.querySelector('tbody tr.divider-row') as HTMLElement;
    expect(divider.querySelector('.divider-words')?.textContent).toBe('merged outside');
    expect(divider.title).toContain('merged outside the engine: Done in a session.');
    expect(divider.title).not.toContain('#');
  });

  it('draws a work by the version of its flow it ran on, as its outline has it, and needs no flow for one that ended', async () => {
    const work = structuredClone(fixtureWork(41));
    // The version it ran on titled the plan otherwise than the flow the engine reads now.
    work.outline.cells = work.outline.cells.map((c) => (c.id === 'plan' ? { ...c, title: 'Plan as it ran' } : c));
    work.flow = null;
    const { page } = await drawWork(work);
    expect(page.querySelector('thead [data-key="cell:plan"] .head-still')?.getAttribute('title')).toContain(
      'plan Plan as it ran',
    );
    expect(runRows(page)).toHaveLength(12);
    expect(page.textContent).not.toContain(NOT_KEPT);
  });

  it('draws a work on no version kept with a column for each cell its runs name, in the order they first ran, and says why', async () => {
    const work = structuredClone(fixtureWork(41));
    const ran = [...new Set(work.steps.flatMap((s) => (s.kind === 'run' ? [s.cell] : [])))];
    work.outline = {
      kept: false,
      cells: ran.map((id) => ({ id, title: null, line: null, agent: false, given: [], watches: [], reads: [], words: null })),
      lines: [],
      groups: [],
      card: ['request'],
    };
    work.flow = null;
    const { page } = await drawWork(work);
    expect(texts(page, 'thead .cell-id')).toEqual(ran);
    expect(page.textContent).toContain(NOT_KEPT);
    // No title stands for one the version did not keep.
    expect(page.querySelector('thead [data-key="cell:plan"] .head-still')?.getAttribute('title')).toContain(
      'plan of a version not kept',
    );
    expect(runRows(page)).toHaveLength(12);
  });
});

describe("the Step of the work's item window", () => {
  /// The words of the Step that say when a run of a made-up work began, which tell that run from the cell's others.
  const began = (work: number, run: number) => {
    const s = fixtureWork(work).steps.find((x) => x.kind === 'run' && x.run === run);
    return `began ${clock(s?.time ?? 0)}`;
  };

  it('shows the run chosen: how it stands, why it ran, what it started from, what it handed in, its rounds and its calls', async () => {
    const { page } = await drawWork(41);
    await chooseRun(page, 2);
    const panel = step(page);
    expect(page.querySelector('aside [role="tab"][aria-selected="true"]')?.textContent).toBe('Step');
    expect(panel.querySelector('.status-line')?.textContent).toContain('Runs again');
    // A run is told by its cell and its time, never by the number the engine keeps it by.
    expect(panel.querySelector('.status-line')?.textContent).not.toMatch(/run \d/);
    expect(panel.textContent).toContain(began(41, 3));
    expect(part(panel, 'Why it ran').textContent).toContain('it had not run before');
    expect(texts(panel, '.cw-fold-head')).toEqual(expect.arrayContaining(['Why it ran 1', 'Handed in']));
    expect(texts(panel, '.cw-fold-head').some((l) => l.startsWith('Inputs'))).toBe(true);
    // No part of its own for its calls, nor a round by its number: each call stands under the time that asked for it.
    expect(texts(panel, '.cw-fold-head').some((l) => l.startsWith('Calls') || /Round \d/.test(l))).toBe(false);
    expect(panel.textContent).toContain('Should the cached tokens be shown apart from the others?');
    // The question it rested at was withdrawn with it.
    expect(panel.textContent).toContain('withdrawn with its run');
    expect(part(panel, 'Handed in').textContent).toContain('it wrote nothing');
    // A result is read only when it is opened.
    const calls = part(panel, 'Details');
    expect(calls.querySelector('pre.content')).toBeNull();
    await click(button(calls, 'Show result'));
    expect(calls.querySelector('pre.content')?.textContent).toBe('Found 0 errors.');
  });

  it('says the work shows no result where a call that has ended is read with none, and shows no empty result', async () => {
    const source = fixtureSource({ loadHalt: async (n, call) => ({ ...fixtureHalt(n, call), result: null }) });
    const { page } = await drawWork(41, source);
    await chooseRun(page, 2);
    const calls = part(step(page), 'Details');
    await click(button(calls, 'Show result'));
    expect(calls.querySelector('pre.content')).toBeNull();
    expect(calls.textContent).toContain('The work shows no result of halt');
  });

  it('shows a call whose result the engine does not hold by the message that gave it, and says so where no round was given it yet', async () => {
    // Every call that has ended is read as one of a tool whose results are not kept, given in the first try of the
    // first round of the run it was made in, or, drawn the second time, given to no round yet.
    const unkept = (sent: boolean): WorkPage => {
      const page = fixtureWork(41);
      const steps = page.steps.map((s) =>
        s.kind !== 'run'
          ? s
          : {
              ...s,
              halts: s.halts.map((c) =>
                c.done === null ? c : { ...c, chars: null, sentIn: sent ? { run: s.run, round: 1, attempt: 1 } : null },
              ),
            },
      );
      return { ...page, steps };
    };
    const message = 'The results of what you asked for: no row.';
    const told = { tries: [{ message, cut: null, back: { kind: 'nothing' as const }, ran: null }], leftOut: 0 };
    const sourceOf = (sent: boolean) =>
      fixtureSource({
        loadWork: async () => unkept(sent),
        loadTold: async () => told,
        loadHalt: () => Promise.reject(new Error('a result the engine does not hold is not read')),
      });
    const { page } = await drawWork(unkept(true), sourceOf(true));
    await chooseRun(page, 2);
    const calls = part(step(page), 'Details');
    expect(button(calls, 'Show result')).toBeUndefined();
    expect(calls.textContent).toContain(RESULT_NOT_KEPT.sent);
    await click(button(calls, `Show ${RESULT_NOT_KEPT.message}`));
    expect(calls.querySelector('pre.content')?.textContent).toBe(message);
    const none = await drawWork(unkept(false), sourceOf(false));
    await chooseRun(none.page, 2);
    const unsent = part(step(none.page), 'Details');
    expect(button(unsent, `Show ${RESULT_NOT_KEPT.message}`)).toBeUndefined();
    expect(unsent.textContent).toContain(RESULT_NOT_KEPT.none);
  });

  it('says the work shows no content of what a sent-back return handed in where the round holds none of it, and shows no empty content', async () => {
    const source = fixtureSource({ loadRound: async (n, run, round) => ({ ...fixtureRound(n, run, round), handed: [] }) });
    const { page } = await drawWork(41, source);
    await chooseRun(page, 1);
    // The openers under Back are those of what the round handed in, which was sent back.
    const openers = [...step(page).querySelectorAll('dd ul button')].filter((b) => b.textContent?.trim() === 'Show content');
    expect(openers.length).toBeGreaterThan(0);
    for (const opener of openers) await click(opener as HTMLButtonElement);
    expect(step(page).textContent).toContain('The work shows no content of what the round handed in');
  });

  it('shows the run the address names, chosen as the work is first shown, and with nothing chosen the run the work stands at', async () => {
    const named = draw(<WorkScreen page={fixtureWork(41)} onActed={() => undefined} run={3} />, fixtureSource());
    await settle();
    expect(named.querySelector('aside [role="tab"][aria-selected="true"]')?.textContent).toBe('Step');
    expect(step(named).textContent).toContain(began(41, 3));
    expect(runRows(named)[2].classList.contains('chosen')).toBe(true);
    // Work 42 stands at its implementation's second run, which its Step shows with no row chosen.
    const { page } = await drawWork(42);
    await click(button(page.querySelector('aside') as HTMLElement, 'Step'));
    expect(step(page).textContent).toContain(began(42, 2));
  });

  /// The work's first run, which ran its cell twice, and the number of its second time.
  const twice = () => {
    const page = fixtureWork(41);
    const run = page.steps.find((s) => s.kind === 'run');
    if (run?.kind !== 'run' || run.rounds.length < 2) throw new Error('the first run did not run twice');
    return { page, run: run.run, second: run.rounds[1].number };
  };

  /// Draws the work where it can be drawn again with other props, as the page does as the address changes.
  function drawAgain(source = fixtureSource()) {
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    const render = (element: ReactNode) =>
      act(() => root.render(<SourceContext.Provider value={source}>{element}</SourceContext.Provider>));
    unmounts.push(() => act(() => root.unmount()));
    return { container, render };
  }

  it('shows the round the address names open and lit under the run chosen, and scrolls to it once for each time the address names it', async () => {
    const { page, run, second } = twice();
    // Kept folded by the owner: a round the address names is open all the same.
    localStorage.setItem('console-window-folded', JSON.stringify(['Ran again']));
    const scrolled = vi.spyOn(Element.prototype, 'scrollIntoView');
    const { container, render } = drawAgain();
    const work = (props: { round?: number; active?: boolean }) => (
      <WorkScreen page={page} onActed={() => undefined} run={run} {...props} />
    );
    render(work({ round: second }));
    await settle();
    expect(container.querySelector('aside [role="tab"][aria-selected="true"]')?.textContent).toBe('Step');
    expect(runRows(container)[0].classList.contains('chosen')).toBe(true);
    // The first time is not lit, the second is, open, and says what its light is without a word of round.
    const lit = [...container.querySelectorAll<HTMLElement>('section.cw-fold-chosen')];
    expect(lit).toHaveLength(1);
    expect(lit[0].querySelector('.cw-fold-head')?.textContent).toMatch(/^Ran again/);
    expect(lit[0].querySelector('.cw-fold-head')?.getAttribute('aria-expanded')).toBe('true');
    expect(lit[0].getAttribute('title')).toBe(CHOSEN_SECTION);
    expect(CHOSEN_SECTION).not.toMatch(/round/i);
    expect(lit[0].querySelector('.cw-fold-head')?.getAttribute('title')).toBeNull();
    const scrolledTo = (section: Element | null) => scrolled.mock.contexts.filter((c) => c === section).length;
    expect(scrolledTo(lit[0])).toBe(1);
    // Drawn again, the Step left and come back to, the window put away and out, the view hidden and shown: the owner's
    // place stays where he left it.
    render(work({ round: second }));
    render(work({ round: second, active: false }));
    render(work({ round: second }));
    await settle();
    const tab = (name: string) =>
      [...container.querySelectorAll<HTMLElement>('aside [role="tab"]')].find((t) => t.textContent === name);
    await click(tab('Item'));
    await click(tab('Step'));
    const again = container.querySelector<HTMLElement>('section.cw-fold-chosen');
    expect(again).not.toBeNull();
    expect(scrolledTo(lit[0])).toBe(1);
    expect(scrolledTo(again)).toBe(0);
    // A round the run has not is no light, and the run is chosen all the same.
    render(work({ round: 99 }));
    await settle();
    expect(container.querySelector('section.cw-fold-chosen')).toBeNull();
    expect(runRows(container)[0].classList.contains('chosen')).toBe(true);
    // The address naming the round again is a new time of its being named: the Step is scrolled to it once more.
    render(work({ round: second }));
    await settle();
    expect(scrolledTo(container.querySelector('section.cw-fold-chosen'))).toBe(1);
  });

  it('has the section open when it is scrolled to, though it was drawn folded before the address named it', async () => {
    const { page, run, second } = twice();
    localStorage.setItem('console-window-folded', JSON.stringify(['Ran again']));
    // What the section shows at the moment it is scrolled to: its body is drawn only while it is open.
    const open: boolean[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      if (this.classList.contains('cw-fold-chosen')) open.push(this.querySelector('.cw-fold-body') !== null);
    });
    const { container, render } = drawAgain();
    const work = (props: { round?: number }) => (
      <WorkScreen page={page} onActed={() => undefined} run={run} {...props} />
    );
    render(work({}));
    await settle();
    // The run is chosen and its Step drawn, the round kept folded: no light, no scroll.
    const ranAgain = () =>
      [...container.querySelectorAll<HTMLElement>('.cw-fold-head')].find((h) => h.textContent?.startsWith('Ran again'));
    expect(ranAgain()?.getAttribute('aria-expanded')).toBe('false');
    expect(open).toEqual([]);
    render(work({ round: second }));
    await settle();
    expect(open).toEqual([true]);
    expect(ranAgain()?.getAttribute('aria-expanded')).toBe('true');
  });

  it('follows the address as it changes, choosing the run it names and bringing the window out on its Step, and lights nothing for another run', async () => {
    const { page, run, second } = twice();
    const { container, render } = drawAgain();
    const work = (props: { run?: number; round?: number }) => (
      <WorkScreen page={page} onActed={() => undefined} {...props} />
    );
    render(work({}));
    await settle();
    expect(runRows(container).some((r) => r.classList.contains('chosen'))).toBe(false);
    render(work({ run, round: second }));
    await settle();
    expect(runRows(container)[0].classList.contains('chosen')).toBe(true);
    expect(container.querySelectorAll('section.cw-fold-chosen')).toHaveLength(1);
    // Another run named: its row is chosen and the first run's light is out.
    render(work({ run: 3 }));
    await settle();
    expect(runRows(container).map((r) => r.classList.contains('chosen'))).toEqual(
      runRows(container).map((_, i) => i === 2),
    );
    expect(container.querySelector('section.cw-fold-chosen')).toBeNull();
    // No run named: the row is let go.
    render(work({}));
    await settle();
    expect(runRows(container).some((r) => r.classList.contains('chosen'))).toBe(false);
  });

  it('writes the address of the row the owner chooses, and of none when it is let go, and the light goes out', async () => {
    const { page, run, second } = twice();
    const { container, render } = drawAgain();
    render(<WorkScreen page={page} onActed={() => undefined} run={run} round={second} />);
    await settle();
    expect(container.querySelectorAll('section.cw-fold-chosen')).toHaveLength(1);
    // Another row chosen: the address says it, with no round, so a link to the round is another address.
    await chooseRun(container, 2);
    expect(window.location.hash).toBe('#/works/41/runs/3');
    expect(container.querySelector('section.cw-fold-chosen')).toBeNull();
    render(<WorkScreen page={page} onActed={() => undefined} run={3} />);
    await settle();
    expect(container.querySelector('section.cw-fold-chosen')).toBeNull();
    // The same row pressed again lets it go.
    await chooseRun(container, 2);
    expect(window.location.hash).toBe('#/works/41');
  });

  // The engine says of the run's cell that its round is to be given again; a pause holds it back, so that it is given
  // once the pause is lifted, which the first line of the Step says beside why.
  it('says in the Step that a run to be given again is given once the pause is lifted, where a pause holds it', async () => {
    const work = structuredClone(fixtureWork(50));
    work.summary.now = { kind: 'paused', ran: true, at: 'implement', by: 'owner', why: null };
    work.summary.paused = 'owner';
    work.summary.waits = [];
    work.summary.state = 'paused';
    const { page } = await drawWork(work);
    const rows = runRows(page).map((r) => r.textContent?.includes('implement') === true);
    await chooseRun(page, rows.lastIndexOf(true));
    expect(step(page).querySelector('.status-word')?.textContent).toBe(
      'Failed: its last round failed, to be given once the pause is lifted',
    );
  });

  it('shows why a return was sent back, and a way round', async () => {
    const { page } = await drawWork(41);
    await chooseRun(page, 1);
    // The reason is its key in `sent_back.toml` and the value recorded under its name, with no sentence of the page's own.
    const reason = step(page).querySelector('.reasons li');
    expect(Array.from(reason?.querySelectorAll('.mono') ?? []).map((e) => e.textContent)).toEqual([
      'not_an_output',
      'block',
      'code',
    ]);
    expect(step(page).textContent).not.toContain('which the cell may not write');
    await chooseRun(page, 7);
    expect(step(page).querySelector('.way-back')?.textContent).toContain('by a cell after it: a way round');
  });

  it('says what a run said of each change, and what the engine made of each block it wrote', async () => {
    const { page } = await drawWork(41);
    // The deep research's second run said its change did not matter, and the solution kept its meaning.
    await chooseRun(page, 4);
    expect(step(page).textContent).toContain('it said this changes nothing they read');
    expect(step(page).textContent).toMatch(/kept the meaning of v\d+/);
    // The plan's second run wrote needs_deep_research as it was: a choice keeps its meaning while its value does.
    await chooseRun(page, 3);
    const written = [...part(step(page), 'Handed in').querySelectorAll('.list-row')];
    expect(written.map((r) => [r.querySelector('.mono')?.textContent, r.textContent?.includes('changed its meaning')])).toEqual([
      ['plan', true],
      ['needs_deep_research', false],
    ]);
  });

  // A version whose meaning is none, a block's first version handed in as changing nothing, has said nothing yet.
  it('says of a version a run wrote that has said nothing yet just that', async () => {
    const work = structuredClone(fixtureWork(41));
    const run = work.steps.find((s) => s.kind === 'run' && s.run === 4);
    if (run?.kind !== 'run' || run.end?.kind !== 'finished') throw new Error('not the fixture');
    const at = run.end.at;
    const version = work.blocks.find((b) => b.name === 'needs_deep_research')?.versions.find((v) => v.at === at);
    if (!version) throw new Error('not the fixture');
    version.meaning = null;
    const { page } = await drawWork(work);
    await chooseRun(page, 3);
    const written = [...part(step(page), 'Handed in').querySelectorAll('.list-row')].find(
      (r) => r.querySelector('.mono')?.textContent === 'needs_deep_research',
    );
    expect(written?.textContent).toContain('said nothing yet');
  });

  // A version is shown by `v` and its number among its block's versions, never by its place among the work's steps; and
  // the inputs are the blocks the cell is given alone: the versions the run began with of what it may only write are
  // none of them, and what it wrote of those is under Handed in.
  it('names each input a run began with by v and its number among its block’s versions, those new to it first', async () => {
    const { page } = await drawWork(41);
    // The implementation's run that the review's first finding sent round again: it began from that finding, new to it,
    // from the plan and the solution as they stood, and from the code and the answer it may write, which it is given by
    // nothing.
    await chooseRun(page, 7);
    const started = part(step(page), 'Inputs');
    const rows = [...started.querySelectorAll('.list-row')];
    expect(rows.map((r) => r.querySelector('.mono')?.textContent)).toEqual([
      'opinions_implement v1',
      'plan v2',
      'solution v2',
    ]);
    expect(rows.map((r) => r.textContent?.includes('new to it'))).toEqual([true, false, false]);
    expect(started.textContent).not.toContain('@');
  });
});

describe('what the owner does', () => {
  it("does it in the work's item window, and reads the work again once it is taken", async () => {
    const { page, source, acted } = await drawWork(42);
    const window = page.querySelector('aside') as HTMLElement;
    await click(button(window, 'Cancel item'));
    const box = window.querySelector('.cw-ask textarea') as HTMLTextAreaElement;
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(box, 'Joined into #41');
      box.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await click(button(window, 'Cancel the work'));
    expect(source.acts).toEqual([{ work: 42, what: { kind: 'cancel', why: 'Joined into #41' } }]);
    expect(acted.times).toBe(1);
  });
});

describe("a work's history read a part at a time", () => {
  /// A source of the long work `whole` as it stands now, which gives its latest part and each part before a place as
  /// the engine gives them, and keeps the places the parts before were read before.
  function partsSource(whole: { page: WorkPage }) {
    const before: number[] = [];
    const source = fixtureSource({
      loadWork: async () => {
        source.reads.work += 1;
        return latestPartOf(whole.page);
      },
      loadSteps: async (_work, at) => {
        before.push(at);
        return partOf(whole.page, at);
      },
      loadRun: async (_work, run) => runPageOf(whole.page, run),
    });
    return { source, before };
  }
  const earlierRow = (page: HTMLElement) => page.querySelector<HTMLButtonElement>('tr.earlier-row button');
  const runsOf = (page: WorkPage) => page.steps.filter((s) => s.kind === 'run');
  const chosenKey = (page: HTMLElement) => page.querySelector('tr.step-row.chosen th')?.getAttribute('data-key');
  const quiet = { works: [900], items: false, copies: false, accounts: false, observations: false };

  // The chart draws the latest 50 runs and, above them, how many came before, which a press reads and puts above,
  // saying on pointing at it how many it reads; the row chosen stays chosen as rows come above it, and once every run is
  // read the row is gone. The parts read 50 runs at a time are the placing's test's. Fails where the chart draws every
  // run at first, where a press reads anything but the part before those read, or where a part read above moves the
  // choice to another row.
  it('draws the latest 50 runs and the runs before them as a row that reads them at a press, keeping the row chosen', async () => {
    const whole = { page: manyRuns(70) };
    const all = runsOf(whole.page).length;
    const { source, before } = partsSource(whole);
    const page = draw(<WorkView work={900} />, source);
    await settle();
    expect(runRows(page)).toHaveLength(50);
    expect(earlierRow(page)?.textContent).toBe(EARLIER_RUNS_WORDS.row(all - 50));
    expect(earlierRow(page)?.title).toBe(EARLIER_RUNS_WORDS.press(all - 50));
    await chooseRun(page, 0);
    const chosen = chosenKey(page);
    expect(chosen).toBeTruthy();
    await click(earlierRow(page));
    expect(runRows(page)).toHaveLength(all);
    expect(earlierRow(page)).toBeNull();
    expect(chosenKey(page), 'the same step stays chosen').toBe(chosen);
    expect(before).toHaveLength(1);
  });

  /// What the view draws its history from, read as the view reads it (`useWorkParts`, read again as the work changes)
  /// and drawn as no more than how many runs the page holds, how many of them are open, how many come before them, and
  /// the press that reads the part before them: the tests of the parts held as the work goes on read it, and leave the drawing of the rows to the
  /// tests that draw the view.
  function PartsHeld({ work }: { work: number }) {
    const { value, read, more } = useWorkParts(work);
    useChanges((c) => {
      if (c.works.includes(work)) read();
    }, read);
    return (
      <p
        className="parts-held"
        data-runs={value === null ? 0 : runsOf(value).length}
        data-open={value === null ? 0 : runsOf(value).filter((s) => s.kind === 'run' && s.end === null).length}
        // default: nothing comes before the parts held.
        data-earlier={more?.runs ?? 0}
      >
        {more?.read && (
          <button type="button" onClick={more.read}>
            earlier
          </button>
        )}
      </p>
    );
  }
  /// How many runs the parts held hold, and how many come before them, as `PartsHeld` draws them.
  const held = (page: HTMLElement) => {
    const p = page.querySelector<HTMLElement>('p.parts-held');
    return { runs: Number(p?.dataset.runs), earlier: Number(p?.dataset.earlier) };
  };
  /// How many of the runs the parts held hold are open, as `PartsHeld` draws them.
  const openRuns = (page: HTMLElement) => Number(page.querySelector<HTMLElement>('p.parts-held')?.dataset.open);

  /// A work of 55 runs read as the view reads it, its part before the latest read at a press: the source, the places
  /// the parts before were read before, the page drawn, how many runs it has, and when it began.
  async function readBack() {
    const now = Date.now();
    const whole = { page: manyRuns(55, now) };
    const all = runsOf(whole.page).length;
    const { source, before } = partsSource(whole);
    const page = draw(<PartsHeld work={900} />, source);
    await settle();
    await click(button(page, 'earlier'));
    expect(held(page).runs).toBe(all);
    return { whole, source, before, page, all, now };
  }

  // As the work goes on a run, its latest part moves on: the part right before it is read, and fills the gap the latest
  // leaves above the part read. Fails where a run goes missing between the part read and the latest.
  it('fills the gap the latest part leaves above the parts read as the work goes on', async () => {
    const { whole, source, before, page, all, now } = await readBack();
    whole.page = manyRuns(56, now + 30 * 60_000);
    act(() => source.changed(quiet));
    await settle();
    await settle();
    expect(held(page).runs).toBe(all + 1);
    expect(before, 'the part right before the latest').toHaveLength(2);
  });

  // As the work goes on past a part's runs, the part right before the latest reaches none of those read, and they are
  // dropped, the latest 50 held with the runs before them to be read. Fails where a gap is shut.
  it('drops the parts read where the work went on past a part', async () => {
    const { whole, source, page, now } = await readBack();
    whole.page = manyRuns(110, now + 55 * 30 * 60_000);
    act(() => source.changed(quiet));
    await settle();
    await settle();
    expect(held(page)).toEqual({ runs: 50, earlier: runsOf(whole.page).length - 50 });
  });

  // A change of the work reads its latest part again and no part before it, but a part that held a run still open as
  // it was read: once that run has ended, which the latest part no longer holds, its part is read again and the run is
  // held as it ended. That a run held as ended is drawn as handed in is the chart's own tests'. Fails where a change
  // reads every part, or where a run of a part read before is held open after it ended.
  it('reads the latest part again as the work changes, and a part read before again once a run it held open has ended', async () => {
    // The fewest runs that put a run before the latest part's 50, and the run open among them.
    const ended = manyRuns(55);
    const open = structuredClone(ended);
    const run = runsOf(open)[2];
    if (run.kind !== 'run') throw new Error('a run');
    run.end = null;
    const whole = { page: open };
    const { source, before } = partsSource(whole);
    const page = draw(<PartsHeld work={900} />, source);
    await settle();
    // The run still open is held by the latest part, above its 50.
    expect(held(page).runs).toBe(51);
    await click(button(page, 'earlier'));
    expect(before).toHaveLength(1);
    expect(openRuns(page)).toBe(1);
    const reads = source.reads.work;
    act(() => source.changed(quiet));
    await settle();
    expect(source.reads.work).toBe(reads + 1);
    expect(before, 'nothing ended: no part is read again').toHaveLength(1);
    whole.page = ended;
    act(() => source.changed(quiet));
    await settle();
    await settle();
    expect(before, 'the part that held the run is read again').toHaveLength(2);
    expect(before[1]).toBe(before[0]);
    expect(openRuns(page), 'the run is held as it ended').toBe(0);
  });

  // A work of fewer than 50 runs is drawn whole, as before: no row of earlier runs, every run's row.
  it('draws a work of fewer than 50 runs whole, with no row of earlier runs', async () => {
    const whole = { page: manyRuns(30) };
    const { source, before } = partsSource(whole);
    const page = draw(<WorkView work={900} />, source);
    await settle();
    expect(runRows(page)).toHaveLength(runsOf(whole.page).length);
    expect(earlierRow(page)).toBeNull();
    expect(before).toHaveLength(0);
  });
});
