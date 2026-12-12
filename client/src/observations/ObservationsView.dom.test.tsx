// @vitest-environment happy-dom
import '../dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import type { Observation } from '../observations-api';
import { type Source, SourceContext } from '../works/source';
import type { Changed, Item } from '../works-api';
import { fixtureObservations } from './fixtures';
import { type ObservationsSource, ObservationsView } from './ObservationsView';

let unmounts: (() => void)[] = [];
afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  document.body.innerHTML = '';
  localStorage.clear();
  vi.unstubAllGlobals();
});

/// The engine as the view reaches it: the observations it holds, and the way to say that a work changed. The projects
/// the installation names are `projects`, or cannot be read.
function engine(projects?: string[]) {
  const held: Observation[] = fixtureObservations().observations.map((o) => ({ ...o }));
  // Every part that listens to the stream: the view, and its reading of the projects.
  const listening = new Set<(c: Changed) => void>();
  const opening = new Set<() => void>();
  const observations: ObservationsSource = {
    load: async () => ({ observations: held.map((o) => ({ ...o })), kept: held.length, matching: held.length, next: null }),
    loadTags: async () => ({ tags: [], next: null }),
  };
  const never = () => Promise.reject(new Error('not read'));
  // The works' source, of which the view reads only the projects and listens only to the stream of changes.
  const works: Source = {
    loadCopies: never,
    loadItems: never,
    loadProjects: projects === undefined ? never : async () => ({ names: projects }),
    loadWork: never,
    loadVersion: never,
    loadRound: never,
    loadTold: never,
    loadDoing: never,
    followDoing: () => () => undefined,
    loadChanges: never,
    loadDiff: never,
    loadSystem: never,
    loadHalt: never,
    loadTalk: never,
    sayInTalk: never,
    act: async () => null,
    changes: (onChanged, onOpened) => {
      listening.add(onChanged);
      if (onOpened !== undefined) opening.add(onOpened);
      return () => {
        listening.delete(onChanged);
        if (onOpened !== undefined) opening.delete(onOpened);
      };
    },
  };
  return {
    held, observations, works,
    changed: (c: Changed) => listening.forEach((on) => on(c)),
    reopened: () => opening.forEach((on) => on()),
  };
}

/// Lets what was set going (reads) come to its end.
async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function drawn(e: ReturnType<typeof engine>, items: Item[] = [], production = false): Promise<HTMLElement> {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  act(() =>
    root.render(
      <SourceContext.Provider value={e.works}>
        <ItemTitlesProvider items={{ items }}>
          <ObservationsView source={production ? undefined : e.observations} />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  unmounts.push(() => act(() => root.unmount()));
  await settle();
  return container;
}

/// The items of the works fixtures that took observations in, as the page has read them: one whose round is under
/// way, one merged and one cancelled.
const TAKERS = [
  { number: 142, title: "Keep the panel's width" },
  { number: 147, title: "Show a block's signs" },
  { number: 148, title: 'Draw the chart in a canvas' },
] as Item[];

const row = (page: ParentNode, number: number) => page.querySelector(`[data-observation="${number}"]`);

/// The view's groups, each its section, in order.
const groupsOf = (page: ParentNode) => [...page.querySelectorAll<HTMLElement>('main > section.project-group')];

/// A group: the name its head says, its count with what it counts, its note, the button that folds it, and its rows'
/// numbers in order.
const groupOf = (group: HTMLElement) => {
  const count = group.querySelector('.project-head .project-count') as HTMLElement;
  return {
    name: group.querySelector('.project-head button > .mono, .project-head button > .muted')?.textContent,
    count: `${count.textContent} (${count.title})`,
    note: group.querySelector('.project-head .project-note')?.textContent,
    button: group.querySelector('.project-head button') as HTMLButtonElement,
    rows: [...group.querySelectorAll('.observation')].map((r) => r.getAttribute('data-observation')),
  };
};

const facts = (page: ParentNode, number: number) => row(page, number)?.querySelector('.observation-facts')?.textContent;

/// Whether an observation is handled, as its row's end says it: its dot's class, its word and what it says on pointing.
const standing = (page: ParentNode, number: number) => {
  const end = row(page, number)?.querySelector('.observation-end') as HTMLElement;
  return { dot: end.querySelector('.dot')?.className, word: end.textContent, title: end.title };
};

describe('the observations', () => {
  it("lists every observation in its project's group, the newest first, each with where it came from", async () => {
    const page = await drawn(engine());
    // Where the projects cannot be read, the groups are those of the projects the observations are of.
    expect(groupsOf(page).map((g) => [groupOf(g).name, groupOf(g).rows])).toEqual([
      ['Whitefoot', ['4']],
      ['example', ['3', '2', '1']],
      ['wf-agents', ['5']],
    ]);
    expect(page.querySelector('.view-facts')?.textContent).toBe('5 observations');
    const two = row(page, 2) as HTMLElement;
    expect(two.querySelector('.observation-text')?.textContent).toBe('The greeting has no test of an empty name.');
    // Its source opens its work with its run and its round chosen.
    const source = two.querySelector('.observation-facts a.link');
    expect(source?.getAttribute('href')).toBe('#/works/1/runs/7/rounds/1');
    expect(source?.getAttribute('title')).toBe('Open the work with this round chosen');
    expect(source?.textContent).toBe('W1');
    expect(facts(page, 2)).toContain('O2');
    expect(facts(page, 2)).toContain('cell I1');
    expect(facts(page, 2)).toContain('#1 Greet the user');
  });

  it('says of each whether it is handled, as an item says it is done or open, and nothing of whether it was read', async () => {
    const page = await drawn(engine(), TAKERS);
    const handled = {
      dot: 'dot dot-added',
      word: 'Handled',
      title: 'An item whose work is not cancelled took it in',
    };
    const open = {
      dot: 'dot dot-running',
      word: 'Open',
      title: 'No item took it in yet, or only one whose work was cancelled',
    };
    expect([5, 4, 3, 2, 1].map((n) => standing(page, n))).toEqual([open, handled, open, handled, open]);
    // Nothing on the page marks one read or unread, or asks for it to be.
    expect(page.querySelectorAll('.observation button')).toHaveLength(0);
    expect(page.querySelector('.legend')).toBeNull();
    expect(page.querySelector('.dot-unread')).toBeNull();
  });

  it('names the item that took one in, leading to it, and strikes its title through where its work was cancelled', async () => {
    const page = await drawn(engine(), TAKERS);
    const taken = (n: number) => row(page, n)?.querySelector('.observation-facts a[href^="#/console/"]');
    expect(facts(page, 2)).toContain("taken in by #142 Keep the panel's width");
    expect([taken(2)?.getAttribute('href'), taken(2)?.getAttribute('title'), taken(2)?.textContent]).toEqual([
      '#/console/items/142',
      "#142 Keep the panel's width",
      '#142',
    ]);
    expect(facts(page, 4)).toContain("taken in by #147 Show a block's signs");
    // Taken in by an item whose work was cancelled, it is open, and the item's title is struck through.
    expect(facts(page, 5)).toContain('taken in by #148 Draw the chart in a canvas');
    const struck = row(page, 5)?.querySelector('.observation-taken-title.title-cancelled') as HTMLElement;
    expect([struck.textContent, struck.title]).toEqual(['Draw the chart in a canvas', 'Its work was cancelled']);
    expect(row(page, 2)?.querySelector('.title-cancelled')).toBeNull();
    // One no item took in names none.
    expect(facts(page, 3)).not.toContain('taken in by');
  });

  it('names by its number alone an item that took one in which the page has not read, still leading to it', async () => {
    const page = await drawn(engine());
    expect(facts(page, 2)).toContain('taken in by #142');
    expect(row(page, 2)?.querySelector('.observation-taken-title')).toBeNull();
    expect(row(page, 2)?.querySelector('a[href="#/console/items/142"]')?.getAttribute('title')).toBe('#142');
  });

  it("heads each group outside its rows with the project's name, how many it holds and how many of them are open", async () => {
    const page = await drawn(engine());
    expect(groupsOf(page).map((g) => [groupOf(g).count, groupOf(g).note])).toEqual([
      ['1 (1 observation)', undefined],
      ['3 (3 observations)', '2 open'],
      ['1 (1 observation)', '1 open'],
    ]);
    expect((groupsOf(page)[1].querySelector('.project-note') as HTMLElement).title).toBe('2 not handled yet');
    for (const g of groupsOf(page)) expect(g.querySelector('.project-head')?.closest('ul')).toBeNull();
  });

  it('orders the groups as the owner ordered the projects in the console, the others after them as before', async () => {
    localStorage.setItem('wf-agents.project-order', JSON.stringify(['wf-agents', 'gone', 'Whitefoot']));
    const page = await drawn(engine());
    expect(groupsOf(page).map((g) => groupOf(g).name)).toEqual(['wf-agents', 'Whitefoot', 'example']);
  });

  // Fails where a failed read of the projects is taken as no projects with no word of it, or where the message stands
  // while they are read.
  it("says, with the reason, that the installation's projects could not be read and that the list holds only the projects of the observations, and nothing where they were read", async () => {
    const page = await drawn(engine());
    expect(page.querySelector('.read-failed')?.textContent?.replace(/\s+/g, ' ').trim()).toBe(
      "The page could not read the installation's projects: not read. A project with no item yet is not listed.",
    );
    // The list stands as it did.
    expect(groupsOf(page).map((g) => groupOf(g).name)).toEqual(['Whitefoot', 'example', 'wf-agents']);
    const read = await drawn(engine(['Whitefoot', 'example', 'wf-agents']));
    expect(read.querySelector('.read-failed')).toBeNull();
  });

  it('shows a group for every project the installation names, one with no observation saying so', async () => {
    const page = await drawn(engine(['Whitefoot', 'example', 'project-4', 'wf-agents']));
    const groups = groupsOf(page);
    expect(groups.map((g) => groupOf(g).name)).toEqual(['Whitefoot', 'example', 'project-4', 'wf-agents']);
    expect([groupOf(groups[2]).count, groupOf(groups[2]).note]).toEqual(['0 (0 observations)', undefined]);
    expect(groups[2].querySelector('.message')?.textContent).toBe('No observation of project project-4 yet');
  });

  it('folds a group away at a press on its head and opens it again at the next, and keeps which are folded in the browser', async () => {
    const page = await drawn(engine());
    const example = () => groupOf(groupsOf(page)[1]);
    await act(async () => example().button.click());
    expect(example().button.getAttribute('aria-expanded')).toBe('false');
    expect(example().rows).toEqual([]);
    expect(example().count).toBe('3 (3 observations)');
    expect(groupOf(groupsOf(page)[0]).rows).toEqual(['4']);
    expect(JSON.parse(localStorage.getItem('wf-agents.observations-folded') ?? '')).toEqual(['example']);
    // Drawn anew, the view keeps the group folded; the list of works keeps its folds apart.
    const again = await drawn(engine());
    expect(groupsOf(again).map((g) => groupOf(g).button.getAttribute('aria-expanded'))).toEqual(['true', 'false', 'true']);
    expect(localStorage.getItem('wf-agents.works-folded')).toBeNull();
    await act(async () => example().button.click());
    expect(example().rows).toEqual(['3', '2', '1']);
  });

  it('names the project that reported one only where that is another than the one it is of', async () => {
    const e = engine();
    e.held.unshift({ ...e.held[0], number: 6, text: 'Reported by its own project.', project: 'example', reportedBy: 'example' });
    const page = await drawn(e);
    // O5 is of wf-agents, and Whitefoot reported it; its group's head says the project it is of.
    expect(facts(page, 5)).toContain('reported by Whitefoot');
    expect(facts(page, 5)).not.toContain('wf-agents');
    expect(facts(page, 6)).not.toContain('reported by');
    // One a run kept is reported by the project of its work's item, which is its own.
    expect(facts(page, 4)).not.toContain('reported by');
  });

  it('reads the list again when a work changes, as a run that finishes keeps the observations of its return', async () => {
    const e = engine();
    const page = await drawn(e);
    e.held.unshift({ ...e.held[2], number: 6, text: 'A run kept another.' });
    act(() => e.changed({ works: [1], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(groupOf(groupsOf(page)[1]).rows).toEqual(['6', '3', '2', '1']);
    expect(row(page, 6)?.querySelector('.observation-text')?.textContent).toBe('A run kept another.');
  });

  // What the calls of the rounds under way have come to comes with every call and holds no observation: a change that
  // says only that does not read the list again; any other does. Fails where the list is read for each call.
  it('is not read again for what the calls of the rounds under way have come to', async () => {
    const e = engine();
    const page = await drawn(e);
    e.held.unshift({ ...e.held[2], number: 6, text: 'A run kept another.' });
    const only = { works: [], items: false, copies: false, accounts: false, observations: false, going: true };
    act(() => e.changed(only));
    await settle();
    expect(row(page, 6)).toBeNull();
    act(() => e.changed({ ...only, works: [1] }));
    await settle();
    expect(row(page, 6)?.querySelector('.observation-text')?.textContent).toBe('A run kept another.');
  });

  it('says who reported one an architect added, which has no work to open, and one a run kept still opens its work', async () => {
    const e = engine();
    e.held.unshift({
      ...e.held[0],
      number: 6,
      text: 'The merge cell names no tests.',
      project: 'wf-agents',
      reportedBy: 'compiler',
      round: null,
      takenInBy: null,
      handled: false,
    });
    const page = await drawn(e);
    const six = row(page, 6) as HTMLElement;
    expect(six.querySelector('a.link')).toBeNull();
    expect(facts(page, 6)).toContain('reported by compiler');
    expect(facts(page, 6)).not.toContain('cell');
    // One a run kept has its work to open, with the round that kept it chosen.
    expect((row(page, 2) as HTMLElement).querySelector('.observation-facts a.link')?.getAttribute('href')).toBe(
      '#/works/1/runs/7/rounds/1',
    );
  });

  // The engine adds an observation for a work that had ended and refused what happened to it, which has no pause to say
  // it: its row says the engine added it, and leads to that work. Fails where the row shows it as an architect's, whose
  // source line names neither.
  it('says of one the engine added that the engine did, leading to the work it was added for', async () => {
    const e = engine();
    e.held.unshift({
      ...e.held[0],
      number: 6,
      text: 'The work W9 had ended, so nothing was paused. The end of a round of run 3 was refused by it.',
      title: 'A work that had ended refused what happened to it',
      project: 'wf-agents',
      reportedBy: 'example',
      round: null,
      engineWork: 9,
      takenInBy: null,
      handled: false,
    });
    const page = await drawn(e);
    const six = row(page, 6) as HTMLElement;
    expect(facts(page, 6)).toContain('added by engine');
    const link = six.querySelector('.observation-facts a.link');
    expect([link?.getAttribute('href'), link?.textContent]).toEqual(['#/works/9', 'W9']);
    // The project that reported it stays said, as for every other; it names no cell or round, as a run's does.
    expect(facts(page, 6)).toContain('reported by example');
    expect(facts(page, 6)).not.toContain('cell');
    // One a run kept, and one an architect added, say nothing of the engine.
    for (const n of [5, 4, 2]) expect(facts(page, n)).not.toContain('added by');
  });

  it('reads the list again when the stream says an observation was added or changed, and no work changed', async () => {
    const e = engine();
    const page = await drawn(e);
    e.held.unshift({ ...e.held[0], number: 6, text: 'An architect added another.', round: null, reportedBy: 'compiler' });
    act(() => e.changed({ works: [], items: false, copies: false, accounts: false, observations: true }));
    await settle();
    expect(groupOf(groupsOf(page)[2]).rows).toEqual(['6', '5']);
  });

  it('says that the list could not be read again, with why, and that what is shown is from before', async () => {
    const e = engine([]);
    const [open, handled] = e.held;
    let fail = false;
    const requests = observationFetch((query) => {
      if (query.get('handled') !== 'false') return pageReply([open, handled]);
      return fail ? new Response('the server went away', { status: 500 }) : pageReply([open]);
    }, () => tagCatalogue());
    const page = await drawn(e, [], true);
    await press(page, 'Open');
    expect(row(page, open.number)).not.toBeNull();
    expect(row(page, handled.number)).toBeNull();
    fail = true;
    act(() => e.changed(OBSERVATIONS_CHANGED));
    await settle();
    const lastPage = requests.filter((url) => url.pathname === '/api/v1/observations').at(-1);
    expect(lastPage?.searchParams.get('handled')).toBe('false');
    expect(page.querySelector('.read-failed')?.textContent).toBe(
      'The observations could not be read again: /api/v1/observations?limit=50&handled=false answered 500: ' +
      'the server went away. What is shown is from before.',
    );
    expect(row(page, open.number)).not.toBeNull();
    expect(row(page, handled.number)).toBeNull();
  });

  it('draws the number of an item in the text as a link to the item, where the page has read the item', async () => {
    const e = engine();
    const text = 'Item #46 and #9999 both say it; the test of #46 is missing.';
    (e.held.find((o) => o.number === 2) as Observation).text = text;
    const linked = await drawn(e, [{ number: 46, title: 'Link the numbers' } as Item]);
    const links = [...(row(linked, 2)?.querySelectorAll('.observation-text a') ?? [])];
    expect(links.map((a) => [a.getAttribute('href'), a.getAttribute('title'), a.textContent])).toEqual([
      ['#/console/items/46', '#46 Link the numbers', '#46'],
      ['#/console/items/46', '#46 Link the numbers', '#46'],
    ]);
    expect(row(linked, 2)?.querySelector('.observation-text')?.textContent).toBe(text);
    // With no item read, the text is as it was written.
    const plain = await drawn(e);
    expect(row(plain, 2)?.querySelectorAll('.observation-text a').length).toBe(0);
  });

  it('says so when there is none', async () => {
    const e = engine();
    e.held.splice(0);
    const page = await drawn(e);
    expect(page.querySelector('.list-view')?.textContent).toBe('No observation yet');
    expect(page.querySelector('.view-facts')?.textContent).toBe('0 observations');
  });
});

const KEPT_FILTERS = 'wf-agents.observations-filters';
const OBSERVATIONS_CHANGED: Changed = { works: [], items: false, copies: false, accounts: false, observations: true };
const jsonReply = (data: unknown) => new Response(JSON.stringify(data));
const tagCatalogue = (...tags: string[]) => jsonReply({ tags: tags.map((tag) => ({ tag })), next: null });
const pageReply = (observations: Observation[], next: number | null = null, matching = 52, down = matching) =>
  jsonReply({ observations, next, kept: 52, matching, down });

type FetchPage = (query: URLSearchParams) => Response | Promise<Response>;

function observationFetch(load: FetchPage, tags: FetchPage) {
  const requests: URL[] = [];
  vi.stubGlobal('fetch', async (path: string) => {
    const url = new URL(path, 'https://example.test');
    requests.push(url);
    if (url.pathname === '/api/v1/observations/tags') return tags(url.searchParams);
    if (url.pathname === '/api/v1/observations') return load(url.searchParams);
    throw new Error(`Unexpected request to ${path}`);
  });
  return requests;
}

function control(page: HTMLElement, name: string) {
  return [...page.querySelectorAll('button')].find((b) =>
    (b.querySelector('.state-choice-name')?.textContent ?? b.getAttribute('aria-label') ?? b.textContent) === name);
}

async function press(page: HTMLElement, name: string) {
  const button = control(page, name);
  expect(button, `button ${name}`).toBeDefined();
  act(() => {
    if (button!.closest('.state-choices') !== null) control(page, 'Filter by status')!.focus();
    button!.click();
  });
  await settle();
}

describe('the requests of the Observations page', () => {
  it('pages through the tag catalogue and keeps selected tags removable during a refresh failure', async () => {
    const e = engine(['wf-agents']);
    const [newest, older] = e.held;
    older.tags = ['z+&'];
    const first = [...Array.from({ length: 23 }, (_, i) => 'tag-' + String(i).padStart(2, '0')), 'x&y'];
    const names = (tags: string[], next: string | null) => jsonReply({ tags: tags.map((tag) => ({ tag })), next });
    let failed = false;
    let holdFirst = false;
    let finishFirst: ((response: Response) => void) | undefined;
    const requests = observationFetch(
      (query) => query.get('tags') === 'z+&' ? pageReply([older]) : pageReply([newest]),
      (query) => {
        if (query.get('after') !== 'x&y') {
          return holdFirst ? new Promise((resolve) => { finishFirst = resolve; }) : names(first, 'x&y');
        }
        return failed ? new Response('catalogue unavailable', { status: 500 }) : names(['z+&'], null);
      },
    );
    const catalogueRequests = () => requests.filter((url) => url.pathname.endsWith('/tags'));
    const catalogue = () => catalogueRequests().at(-1)!;
    const catalogueQueriesSince = (count: number) => catalogueRequests().slice(count)
      .map((url) => Object.fromEntries(url.searchParams));
    const page = await drawn(e, [], true);
    expect(Object.fromEntries(catalogue().searchParams)).toEqual({ limit: '24' });
    await press(page, 'Filter by tag');
    expect(page.querySelectorAll('.observation-tag-options [aria-pressed]')).toHaveLength(24);
    expect(control(page, 'z+&')).toBeUndefined();
    holdFirst = true;
    act(() => e.changed(OBSERVATIONS_CHANGED));
    await settle();
    expect(finishFirst).toBeDefined();
    await press(page, 'Next tags');
    expect(Object.fromEntries(catalogue().searchParams)).toEqual({ limit: '24', after: 'x&y' });
    expect(catalogue().search).toContain('after=x%26y');
    expect(control(page, first[0])).toBeUndefined();
    expect(control(page, 'z+&')).toBeDefined();
    holdFirst = false;
    finishFirst!(names(first, 'x&y'));
    await settle();
    expect(control(page, first[0])).toBeUndefined();
    await press(page, 'z+&');
    expect(row(page, older.number)).not.toBeNull();
    expect(row(page, newest.number)).toBeNull();
    const beforeChange = catalogueRequests().length;
    act(() => e.changed(OBSERVATIONS_CHANGED));
    await settle();
    expect(catalogueQueriesSince(beforeChange)).toEqual([{ limit: '24', after: 'x&y' }]);
    failed = true;
    const beforeReconnect = catalogueRequests().length;
    act(e.reopened);
    await settle();
    expect(catalogueQueriesSince(beforeReconnect)).toEqual([{ limit: '24', after: 'x&y' }]);
    expect(page.textContent).toContain('catalogue unavailable');
    expect(control(page, 'z+&')?.getAttribute('aria-pressed')).toBe('true');
    await press(page, 'Previous tags');
    expect(control(page, 'z+&')).toBeUndefined();
    await press(page, 'Selected tags');
    expect(control(page, 'z+&')?.getAttribute('aria-pressed')).toBe('true');
    await press(page, 'z+&');
    expect(control(page, 'Clear filters')).toBeUndefined();
    expect(row(page, newest.number)).not.toBeNull();
  });

  it('encodes the selected tags and status, keeps them on a bounded page, and clears the cursor with the filters', async () => {
    const e = engine(['wf-agents']);
    const newest = e.held[0];
    const older = e.held[1];
    const requests = observationFetch(
      (query) => query.has('from') ? pageReply([older], null, 51, 1) : pageReply([newest], older.number, 51),
      () => tagCatalogue('a+b', 'x&y'),
    );
    const sent = () => requests.filter((url) => url.pathname === '/api/v1/observations').at(-1);
    const page = await drawn(e, [], true);
    expect(Object.fromEntries(sent()!.searchParams)).toEqual({ limit: '50' });
    await press(page, 'Filter by tag');
    await press(page, 'a+b');
    await press(page, 'x&y');
    await press(page, 'Open');
    expect(Object.fromEntries(sent()!.searchParams)).toEqual({ limit: '50', tags: 'a+b,x&y', handled: 'false' });
    expect(sent()!.search).toContain('a%2Bb%2Cx%26y');
    await press(page, 'Open');
    await press(page, 'Handled');
    expect(sent()!.searchParams.get('handled')).toBe('true');
    await press(page, 'Older');
    expect(Object.fromEntries(sent()!.searchParams)).toEqual({
      limit: '50', tags: 'a+b,x&y', handled: 'true', from: String(older.number),
    });
    expect(row(page, older.number)).not.toBeNull();
    expect(row(page, newest.number)).toBeNull();
    expect(page.querySelector('.view-facts')?.textContent).toBe('51 of 52 observations');
    const group = row(page, older.number)?.closest<HTMLElement>('.project-group');
    expect(group).not.toBeNull();
    expect(groupOf(group!).count).toBe('1 (1 observation on this page)');
    await press(page, 'Newer');
    expect(sent()!.searchParams.has('from')).toBe(false);
    expect(row(page, newest.number)).not.toBeNull();
    await press(page, 'Older');
    await press(page, 'x&y');
    expect(Object.fromEntries(sent()!.searchParams)).toEqual({ limit: '50', tags: 'a+b', handled: 'true' });
    expect(row(page, newest.number)).not.toBeNull();
    expect(row(page, older.number)).toBeNull();
    await press(page, 'Older');
    await press(page, 'Clear filters');
    expect(Object.fromEntries(sent()!.searchParams)).toEqual({ limit: '50' });
    expect(row(page, newest.number)).not.toBeNull();
  });

  it('reads the tag catalogue again on changes and reconnect and reports failures separately', async () => {
    localStorage.setItem(KEPT_FILTERS, JSON.stringify({ tags: ['saved'], hidden: null }));
    const e = engine([]);
    const [newest, older] = e.held;
    newest.tags = ['flow'];
    let catalogue = () => new Response('catalogue unavailable', { status: 500 });
    observationFetch(
      (query) => {
        const tag = query.get('tags');
        if (tag === null) return pageReply([newest], older.number);
        const matches = [newest, older].filter((observation) => observation.tags.includes(tag));
        return pageReply(matches, null, matches.length);
      },
      () => catalogue(),
    );
    const page = await drawn(e, [], true);
    expect(page.querySelector('.list-view')?.textContent).toBe('No observations match the filters');
    expect(page.textContent).toContain('catalogue unavailable');
    expect(page.textContent).not.toContain('What is shown is from before');
    await press(page, 'Filter by tag');
    await press(page, 'Selected tags');
    await press(page, 'saved');
    expect(control(page, 'Clear filters')).toBeUndefined();
    expect(row(page, newest.number)).not.toBeNull();
    await press(page, 'All tags');

    newest.tags = ['flow', 'saved'];
    catalogue = () => tagCatalogue('flow', 'saved');
    act(e.reopened);
    await settle();
    expect(control(page, 'flow')).toBeDefined();
    expect(control(page, 'older')).toBeUndefined();
    await press(page, 'saved');
    newest.tags = ['flow'];
    catalogue = () => tagCatalogue('flow');
    act(() => e.changed(OBSERVATIONS_CHANGED));
    await settle();
    catalogue = () => new Response('catalogue unavailable again', { status: 500 });
    act(() => e.changed(OBSERVATIONS_CHANGED));
    await settle();
    expect(control(page, 'flow')).toBeDefined();
    expect(page.textContent).toContain('catalogue unavailable again');
    expect(page.textContent).toContain('What is shown is from before');
    await press(page, 'Selected tags');
    expect(control(page, 'saved')?.getAttribute('aria-pressed')).toBe('true');
    await press(page, 'saved');
    expect(control(page, 'saved')).toBeUndefined();
    expect(row(page, newest.number)).not.toBeNull();
    await press(page, 'All tags');
    expect(control(page, 'older')).toBeUndefined();

    older.tags = [...older.tags, 'older'];
    catalogue = () => tagCatalogue('flow', 'older');
    act(() => e.changed(OBSERVATIONS_CHANGED));
    await settle();
    expect(row(page, older.number)).toBeNull();
    expect(page.textContent).not.toContain('catalogue unavailable');
    await press(page, 'older');
    expect(row(page, older.number)).not.toBeNull();
    expect(row(page, newest.number)).toBeNull();
  });

  it('restores hidden statuses and distinguishes explicit all from no status selected', async () => {
    const e = engine();
    const requests = observationFetch(() => pageReply(e.held), () => tagCatalogue('flow'));
    const pressed = (page: HTMLElement) => ['Open', 'Handled'].map((name) => control(page, name)?.getAttribute('aria-pressed'));
    const saved = (hidden: string[] | null) => localStorage.setItem(KEPT_FILTERS, JSON.stringify({ tags: [], hidden }));
    expect(pressed(await drawn(e, [], true))).toEqual(['false', 'false']);
    saved(['handled', 'retired']);
    expect(pressed(await drawn(e, [], true))).toEqual(['true', 'false']);
    saved(['retired']);
    const all = await drawn(e, [], true);
    expect(pressed(all)).toEqual(['true', 'true']);
    await press(all, 'Open');
    expect(JSON.parse(localStorage.getItem(KEPT_FILTERS)!).hidden).toContain('open');
    const handled = await drawn(e, [], true);
    expect(pressed(handled)).toEqual(['false', 'true']);
    await press(handled, 'Open');
    expect(JSON.parse(localStorage.getItem(KEPT_FILTERS)!).hidden).toEqual([]);
    const tagged = await drawn(e, [], true);
    expect(pressed(tagged)).toEqual(['true', 'true']);
    await press(tagged, 'Filter by tag');
    await press(tagged, 'flow');
    const reopened = await drawn(e, [], true);
    await press(reopened, 'Filter by tag');
    expect(control(reopened, 'flow')?.getAttribute('aria-pressed')).toBe('true');
    const lastPage = requests.filter((url) => url.pathname === '/api/v1/observations').at(-1);
    expect(lastPage?.searchParams.get('tags')).toBe('flow');
  });

  it('keeps a late response for the original filter out of the current page', async () => {
    const e = engine();
    const [newest, older] = e.held;
    let finishOriginal: (() => void) | undefined;
    observationFetch(
      (query) => query.get('handled') === 'false'
        ? pageReply([older])
        : new Promise<Response>((resolve) => { finishOriginal = () => resolve(pageReply([newest])); }),
      () => tagCatalogue(),
    );
    const page = await drawn(e, [], true);
    await press(page, 'Open');
    expect(row(page, older.number)).not.toBeNull();
    expect(finishOriginal).toBeDefined();
    finishOriginal!();
    await settle();
    expect(row(page, newest.number)).toBeNull();
    expect(row(page, older.number)).not.toBeNull();
  });
});
