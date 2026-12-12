// The Observations list in Chromium: which rows the filters show, where a title stands, and how the source line fits.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/works.css';
import '../styles/observations.css';

import { flushSync } from 'react-dom';
import type { ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';

import { ItemTitlesProvider } from '../itemNumbers';
import { CHOICE_KEYS } from '../kept';
import type { Observation, ObservationTags } from '../observations-api';
import { fixtureItems } from '../works/fixtures';
import { INTERFACE, type Source, SourceContext } from '../works/source';
import type { Changed } from '../works-api';
import { fixtureObservations } from './fixtures';
import { type ObservationsSource, ObservationsList, ObservationsView } from './ObservationsView';

const AT = new Date(2026, 10, 14, 9, 0).getTime();

/// An observation the engine added for the work 9, which had ended; no item took it in.
const ENGINE: Observation = {
  number: 6,
  text: 'The work W9 had ended, so nothing was paused. The end of a round of run 3 was refused by it.',
  title: 'A work that had ended refused what happened to it',
  tags: [],
  project: 'wf-agents',
  reportedBy: 'example',
  round: null,
  engineWork: 9,
  kept: AT,
  takenInBy: null,
  handled: false,
};

let host: HTMLDivElement;
let root: Root;
afterEach(() => {
  root.unmount();
  host.remove();
  localStorage.clear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

/// The list of observations drawn in a container this wide.
function draw(width: number, observations = [ENGINE]): HTMLElement {
  const page = { observations, kept: observations.length, matching: observations.length, next: null };
  return mount(width, <ObservationsList page={page} projects={['wf-agents', 'example']} />);
}

function mount(width: number, view: ReactNode): HTMLElement {
  host = document.createElement('div');
  host.style.width = `${width}px`;
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root.render(view));
  return host;
}

function observationChanges() {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('visible');
  const listeners = new Set<(changed: Changed) => void>();
  const changes: Source['changes'] = (listener) => {
    listeners.add(listener);
    return () => { listeners.delete(listener); };
  };
  const notify = () => {
    for (const listener of listeners) {
      listener({ works: [], items: false, copies: false, accounts: false, observations: true });
    }
  };
  return { changes, notify };
}

function factsAt(width: number): HTMLElement {
  draw(width);
  return host.querySelector('[data-observation="6"] .observation-facts') as HTMLElement;
}

describe('the row of an observation the engine added', () => {
  it('names the engine and its work on one line and cuts the line where it is narrow', () => {
    const facts = factsAt(900);
    const number = facts.querySelector('.mono') as HTMLElement;
    const link = facts.querySelector('a.link') as HTMLElement;
    const work = link.getBoundingClientRect();
    expect(work.width).toBeGreaterThan(0);
    expect(facts.textContent).toContain('added by engine');
    expect(link.textContent).toBe('W9');
    // The number, the engine and the work stand on one line, and nothing of the line is cut.
    expect(Math.abs(work.top - number.getBoundingClientRect().top)).toBeLessThan(3);
    expect(facts.scrollWidth).toBeLessThanOrEqual(facts.clientWidth);

    const wideHeight = facts.getBoundingClientRect().height;
    expect(wideHeight).toBeGreaterThan(0);
    host.style.width = '160px';
    const narrowHeight = facts.getBoundingClientRect().height;
    expect(narrowHeight).toBeGreaterThan(0);
    expect(narrowHeight).toBeCloseTo(wideHeight, 0);
    expect(facts.scrollWidth).toBeGreaterThan(facts.clientWidth);
  });
});

describe('Observations list', () => {
  it('draws the recorded title above the text and starts an untitled row with its text', async () => {
    const untitled = { ...ENGINE, number: 5, title: null, text: 'The line where this observation begins.' };
    const list = draw(900, [ENGINE, untitled]);
    const first = (number: number) =>
      list.querySelector(`[data-observation="${number}"] .observation-body`)?.firstElementChild;

    const title = first(6);
    expect(title?.textContent).toBe(ENGINE.title);
    expect(title?.checkVisibility({ checkVisibilityCSS: true, checkOpacity: true })).toBe(true);
    expect(title?.getBoundingClientRect().height).toBeGreaterThan(0);
    const text = list.querySelector('[data-observation="6"] .observation-text');
    await expect.poll(() => text?.getBoundingClientRect().height).toBeGreaterThan(0);
    expect(title?.getBoundingClientRect().bottom).toBeLessThanOrEqual(text!.getBoundingClientRect().top);
    expect(first(5)?.textContent).toBe(untitled.text);
    expect(first(5)?.classList.contains('observation-text')).toBe(true);
  });

  it('matches any choice within each filter and every filter across the list', async () => {
    const takenByCancelled = fixtureObservations().observations[0];
    const observations: Observation[] = [
      { ...takenByCancelled, number: 9, tags: ['flow'] },
      { ...ENGINE, number: 8, project: 'example', tags: ['tests'], takenInBy: 2, handled: true },
      { ...ENGINE, number: 7, tags: ['docs', 'tests'] },
      ENGINE,
      { ...ENGINE, number: 5, takenInBy: 2, handled: true },
    ];
    const responses = new Map<string, number[]>([
      ['|', [9, 8, 7, 6, 5]],
      ['|false', [9, 7, 6]],
      ['|true', [8, 5]],
      ['flow|', [9]],
      ['flow,tests|', [9, 8, 7]],
      ['flow,tests|false', [9, 7]],
      ['flow,tests|true', [8]],
      ['flow|true', []],
    ]);
    const requests: URL[] = [];
    const firstTags = ['docs', 'flow', ...Array.from({ length: 22 }, (_, i) => 'tag-' + String(i).padStart(2, '0'))];
    const lastOnFirstPage = firstTags[firstTags.length - 1];
    vi.stubGlobal('fetch', async (path: string) => {
      const url = new URL(path, 'https://example.test');
      if (url.pathname === '/api/v1/observations/tags') {
        expect(url.searchParams.get('limit')).toBe('24');
        const after = url.searchParams.get('after');
        expect([null, lastOnFirstPage]).toContain(after);
        const tags = after === null ? firstTags : ['tests'];
        return Response.json({ tags: tags.map((tag) => ({ tag })), next: after === null ? lastOnFirstPage : null });
      }
      expect(url.pathname).toBe('/api/v1/observations');
      requests.push(url);
      const numbers = responses.get([url.searchParams.get('tags'), url.searchParams.get('handled')].join('|'));
      expect(numbers).toBeDefined();
      return Response.json({
        observations: observations.filter((o) => numbers!.includes(o.number)),
        kept: observations.length,
        matching: numbers!.length,
        next: null,
      });
    });
    const works = {
      ...INTERFACE,
      loadProjects: async () => ({ names: ['wf-agents', 'example'] }),
      changes: () => () => undefined,
    };
    const list = mount(900, (
      <SourceContext.Provider value={works}>
        <ItemTitlesProvider items={fixtureItems()}><ObservationsView /></ItemTitlesProvider>
      </SourceContext.Provider>
    ));
    const rows = () => {
      const page = list.querySelector('.list-view');
      if (page === null) return undefined;
      return Array.from(page.querySelectorAll<HTMLElement>('[data-observation]'), (row) => Number(row.dataset.observation))
        .sort((a, b) => b - a);
    };
    const shows = async (numbers: number[]) => expect.poll(rows, { interval: 5 }).toEqual(numbers);
    const buttonNamed = (name: string, within = list) => Array.from(within.querySelectorAll('button')).find((b) =>
      (b.querySelector('.state-choice-name')?.textContent ?? b.getAttribute('aria-label') ?? b.textContent) === name);
    const press = (name: string, within = list) => {
      const button = buttonNamed(name, within);
      expect(button?.checkVisibility({ visibilityProperty: true }), `button ${name}`).toBe(true);
      flushSync(() => button!.click());
    };

    const all = [9, 8, 7, 6, 5];
    await shows(all);
    expect(requests.at(-1)?.searchParams.get('limit')).toBe('50');
    const status = list.querySelector<HTMLElement>('[role="group"][aria-label="Observation status"]');
    expect(status).not.toBeNull();
    const trigger = buttonNamed('Filter by status')!;
    expect(trigger.getAttribute('aria-expanded')).toBe('false');
    const pressStatus = (name: string) => {
      flushSync(() => trigger.focus());
      expect(trigger.getAttribute('aria-expanded')).toBe('true');
      press(name, status!);
      flushSync(() => trigger.blur());
    };
    pressStatus('Open');
    await shows([9, 7, 6]);
    const cancelled = list.querySelector('[data-observation="9"]');
    const end = cancelled?.querySelector('.observation-end');
    expect(end?.textContent).toBe('Open');
    expect(end?.checkVisibility({ checkVisibilityCSS: true, checkOpacity: true })).toBe(true);
    expect(cancelled?.querySelector('.observation-facts')?.textContent).toContain('taken in by #148');
    const takingItem = cancelled?.querySelector('.observation-taken-title.title-cancelled');
    expect(takingItem?.textContent).toBe('Draw the chart in a canvas');
    expect(takingItem?.checkVisibility({ checkVisibilityCSS: true, checkOpacity: true })).toBe(true);
    pressStatus('Open');
    await shows(all);
    pressStatus('Handled');
    await shows([8, 5]);
    pressStatus('Handled');
    await shows(all);
    press('Filter by tag');
    await expect.poll(() => list.querySelectorAll('.observation-tag-options [aria-pressed]').length, {
      interval: 5,
    }).toBe(24);
    expect(buttonNamed('tests')).toBeUndefined();
    const addTagTitle = buttonNamed('flow')?.title;
    press('flow');
    expect([addTagTitle, buttonNamed('flow')?.title]).toEqual(['Filter by flow', 'Remove flow from the filter']);
    await shows([9]);
    press('Next tags');
    await expect.poll(() => buttonNamed('tests')?.checkVisibility(), { interval: 5 }).toBe(true);
    expect(list.querySelectorAll('.observation-tag-options [aria-pressed]')).toHaveLength(1);
    expect(buttonNamed('flow')).toBeUndefined();
    press('tests');
    await shows([9, 8, 7]);
    press('Filter by tag');
    pressStatus('Open');
    await shows([9, 7]);
    pressStatus('Handled');
    await shows([9, 8, 7]);
    pressStatus('Open');
    await shows([8]);
    press('Filter by tag');
    press('tests');
    await shows([]);
    press('Filter by tag');
    press('Clear filters');
    await shows(all);
  });
});

describe('the observation page buttons', () => {
  it('keeps keyboard focus by the observation list when a page button disappears', async () => {
    // The owner keeps their place and focus always shows (frontend principles).
    // Observations are paged with buttons (the Observations page decision).
    const older = { ...ENGINE, number: 5 };
    vi.stubGlobal('fetch', async (path: string) => {
      const url = new URL(path, 'https://example.test');
      if (url.pathname === '/api/v1/observations/tags') return Response.json({ tags: [], next: null });
      expect(url.pathname).toBe('/api/v1/observations');
      const from = url.searchParams.get('from');
      expect([null, String(older.number)]).toContain(from);
      return Response.json({
        observations: [from === null ? ENGINE : older],
        kept: 51,
        matching: 51,
        down: from === null ? 51 : 1,
        next: from === null ? older.number : null,
      });
    });
    const works = { ...INTERFACE, loadProjects: async () => ({ names: [] }), changes: () => () => undefined };
    const view = mount(900, <SourceContext.Provider value={works}><ObservationsView /></SourceContext.Provider>);
    const button = (name: string) => [...view.querySelectorAll('button')].find((b) => b.textContent === name);
    const showing = (number: number) => view.querySelector(`[data-observation="${number}"]`)?.checkVisibility();

    await expect.poll(() => showing(ENGINE.number), { interval: 5 }).toBe(true);
    expect(button('Older')?.checkVisibility(), 'Older button on the newest page').toBe(true);
    button('Older')!.focus();
    await userEvent.keyboard('{Enter}');
    await expect.poll(() => showing(older.number), { interval: 5 }).toBe(true);
    expect(button('Older')).toBeUndefined();
    const focusedOnOlderPage = view.querySelector('.view-line')?.contains(document.activeElement);

    button('Newer')!.focus();
    await userEvent.keyboard('{Enter}');
    await expect.poll(() => showing(ENGINE.number), { interval: 5 }).toBe(true);
    expect(button('Newer')).toBeUndefined();
    const focusedOnNewestPage = view.querySelector('.view-line')?.contains(document.activeElement);
    expect({ focusedOnOlderPage, focusedOnNewestPage }).toEqual({ focusedOnOlderPage: true, focusedOnNewestPage: true });
  });

  it('returns focus to the list heading when its focused control disappears', async () => {
    // The owner keeps their place and focus always shows (frontend principles).
    localStorage.setItem(CHOICE_KEYS.observationsFilters, JSON.stringify({ tags: ['docs'], hidden: null }));
    const { changes, notify } = observationChanges();
    const works = { ...INTERFACE, loadProjects: async () => ({ names: [] }), changes };
    let next: number | null = 5;
    const source: ObservationsSource = {
      load: async () => {
        const kept = next === null ? 1 : 51;
        return { observations: [{ ...ENGINE, tags: ['docs'] }], kept, matching: kept, next };
      },
      loadTags: async () => ({ tags: [{ tag: 'docs' }], next: null }),
    };
    const view = mount(900, <SourceContext.Provider value={works}><ObservationsView source={source} /></SourceContext.Provider>);
    const heading = view.querySelector('.view-name');
    const button = (name: string) => [...view.querySelectorAll('button')].find((b) => b.textContent === name);

    await expect.poll(() => button('Older')?.checkVisibility(), { interval: 5 }).toBe(true);
    button('Older')!.focus();
    expect(document.activeElement).toBe(button('Older'));
    next = null;
    notify();
    await expect.poll(() => button('Older'), { interval: 5 }).toBeUndefined();
    expect.soft(document.activeElement, 'Older removed by a refresh').toBe(heading);

    button('Clear filters')!.focus();
    await userEvent.keyboard('{Enter}');
    expect(button('Clear filters')).toBeUndefined();
    expect.soft(document.activeElement, 'Clear filters removed after activation').toBe(heading);

    next = 5;
    notify();
    await expect.poll(() => button('Older')?.checkVisibility(), { interval: 5 }).toBe(true);
    const tags = button('Tags')!;
    tags.focus();
    next = null;
    notify();
    await expect.poll(() => button('Older'), { interval: 5 }).toBeUndefined();
    expect(document.activeElement, 'Older removed while Tags has focus').toBe(tags);
  });
});

describe('the observation tag picker', () => {
  function drawPicker(loadTags: ObservationsSource['loadTags'], {
    width = 900,
    next = null,
    changes = () => () => undefined,
  }: { width?: number; next?: number | null; changes?: Source['changes'] } = {}) {
    const works = { ...INTERFACE, loadProjects: async () => ({ names: [] }), changes };
    const observations = next === null ? [] : [ENGINE];
    const kept = next === null ? 0 : 51;
    const source = { load: async () => ({ observations, kept, matching: kept, down: kept, next }), loadTags };
    const view = mount(width, <SourceContext.Provider value={works}><ObservationsView source={source} /></SourceContext.Provider>);
    const picker = view.querySelector<HTMLElement>('.observation-tag-picker');
    expect(picker, 'the Observations view has a tag picker').not.toBeNull();
    if (picker === null) throw new Error('The observation tag picker is missing');
    const trigger = picker.querySelector<HTMLButtonElement>('button[aria-expanded]')!;
    const buttonNamed = (name: string) => [...picker.querySelectorAll('button')].find((button) => button.textContent === name);
    trigger.focus();
    return { picker, trigger, buttonNamed };
  }

  it('fits the tag picker within a narrow view with list controls present', async () => {
    // The owner page fits at every width (principle room-goes-to-content).
    const tag = 'W'.repeat(40);
    localStorage.setItem(CHOICE_KEYS.observationsFilters, JSON.stringify({ tags: [tag], hidden: null }));
    const { trigger, buttonNamed } = drawPicker(async () => ({ tags: [{ tag }], next: null }), { width: 320, next: 5 });
    await expect.poll(() => [...host.querySelectorAll('button')].some((b) => b.textContent === 'Older'), {
      interval: 5,
    }).toBe(true);
    expect(trigger.textContent).toBe('Tags (1)');
    await userEvent.keyboard('{Enter}');
    await expect.poll(() => buttonNamed(tag)?.checkVisibility(), { interval: 5 }).toBe(true);
    const control = buttonNamed(tag)!.getBoundingClientRect();
    const view = host.getBoundingClientRect();
    expect(control.left).toBeGreaterThanOrEqual(view.left);
    expect(control.right).toBeLessThanOrEqual(view.right);
  });

  it('distinguishes an empty later tag page from an empty catalogue', async () => {
    // The tag picker pages by name (the Observations page decision). The message must describe the actual state
    // (principle nothing-passes-for-normal), and the owner keeps their place (frontend principle).
    const first = Array.from({ length: 24 }, (_, i) => ({ tag: 'tag-' + String(i).padStart(2, '0') }));
    const cursor = first[first.length - 1].tag;
    let lastTagPresent = true;
    const { changes, notify } = observationChanges();
    const { picker, buttonNamed } = drawPicker(async (after) => {
      if (after === null) return { tags: first, next: lastTagPresent ? cursor : null };
      expect(after).toBe(cursor);
      return { tags: lastTagPresent ? [{ tag: 'z' }] : [], next: null };
    }, { changes });

    await userEvent.keyboard('{Enter}');
    await expect.poll(() => buttonNamed('Next tags')?.checkVisibility(), { interval: 5 }).toBe(true);
    flushSync(() => buttonNamed('Next tags')!.click());
    await expect.poll(() => buttonNamed('z')?.checkVisibility(), { interval: 5 }).toBe(true);
    buttonNamed('z')!.focus();

    lastTagPresent = false;
    notify();
    await expect.poll(() => buttonNamed('z'), { interval: 5 }).toBeUndefined();
    const focusKept = picker.contains(document.activeElement);
    const message = picker.querySelector('.observation-tag-options p')?.textContent;
    const previous = buttonNamed('Previous tags');
    if (previous !== undefined) flushSync(() => previous.click());
    await expect.poll(() => buttonNamed(first[0].tag)?.checkVisibility(), { interval: 5 }).toBe(true);
    expect.soft(message).toBe('No observation tags on this page');
    expect(focusKept, 'focus after the last tag on this page is deleted').toBe(true);
  });

  it('returns focus to Tags when a refresh removes the focused Next tags button', async () => {
    // The owner keeps their place and focus always shows (frontend principles).
    const { changes, notify } = observationChanges();
    let next: string | null = 'docs';
    const { trigger, buttonNamed } = drawPicker(async () => ({ tags: [{ tag: 'docs' }], next }), { changes });

    await userEvent.keyboard('{Enter}');
    await expect.poll(() => buttonNamed('Next tags')?.checkVisibility(), { interval: 5 }).toBe(true);
    buttonNamed('Next tags')!.focus();
    expect(document.activeElement).toBe(buttonNamed('Next tags'));
    next = null;
    notify();
    await expect.poll(() => buttonNamed('Next tags'), { interval: 5 }).toBeUndefined();
    expect(document.activeElement).toBe(trigger);
    expect(trigger.getAttribute('aria-expanded')).toBe('true');
  });

  it('keeps keyboard focus in the picker as the next page loads', async () => {
    let giveLater!: (page: ObservationTags) => void;
    const later = new Promise<ObservationTags>((resolve) => { giveLater = resolve; });
    const { picker, trigger, buttonNamed } = drawPicker(async (after) =>
      after === null ? { tags: [{ tag: 'docs' }], next: 'docs' } : later);

    await userEvent.keyboard('{Enter}');
    await expect.poll(() => buttonNamed('Next tags')?.checkVisibility(), { interval: 5 }).toBe(true);
    await userEvent.keyboard('{Tab}');
    expect(document.activeElement).toBe(buttonNamed('Next tags'));
    await userEvent.keyboard('{Enter}');
    expect(buttonNamed('Next tags')).toBeUndefined();
    expect(picker.contains(document.activeElement), 'focus while the next page is loading').toBe(true);

    giveLater({ tags: [{ tag: 'flow' }], next: null });
    await expect.poll(() => buttonNamed('flow')?.checkVisibility(), { interval: 5 }).toBe(true);
    expect(trigger.getAttribute('aria-expanded')).toBe('true');
    await userEvent.keyboard('{Tab}{Tab}');
    expect(document.activeElement).toBe(buttonNamed('flow'));
  });

  it('keeps keyboard focus in the picker when a selected tag is removed', async () => {
    localStorage.setItem(CHOICE_KEYS.observationsFilters, JSON.stringify({ tags: ['docs', 'flow'], hidden: null }));
    const { picker, trigger, buttonNamed } = drawPicker(async () => ({ tags: [], next: null }));

    await userEvent.keyboard('{Enter}{Tab}{Enter}{Tab}');
    expect(document.activeElement).toBe(buttonNamed('docs'));
    await userEvent.keyboard('{Enter}');
    expect(buttonNamed('docs')).toBeUndefined();
    expect(document.activeElement).toBe(buttonNamed('flow'));
    await userEvent.keyboard('{Enter}');
    expect(buttonNamed('flow')).toBeUndefined();
    expect(picker.contains(document.activeElement), 'focus after removing the last tag').toBe(true);
    expect(trigger.getAttribute('aria-expanded')).toBe('true');
  });
});
