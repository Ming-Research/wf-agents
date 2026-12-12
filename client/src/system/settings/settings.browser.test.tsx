// The Settings view in a real browser (Chromium), where the page's styles apply and the layout is the browser's own: the five
// sections in order; the page whole inside the window at each width the owner's windows have, whatever the length of the
// path, the project's name or the number of projects; the groups of the Others section no narrower than the room a label and
// its control need; the bar at the foot of the page, which covers none of the page and is drawn apart from it; the marks of
// what is not saved, which only a browser's computed styles show; and the two blocks of a section that stand side by side
// from 1200 pixels and above one another below it, whose edge is dragged.

import '../../styles/tokens.css';
import '../../styles/parts.css';
import '../../styles/chart.css';
import '../../styles/system.css';
import '../../styles/settings.css';

import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { page as browserPage } from 'vitest/browser';

import { type Source, SourceContext, sourceOf } from '../../works/source';
import { type ProjectSettings, type SettingsPage, type SystemSource, SystemSourceContext } from '../api';
import { fixtureAccounts, fixtureProjects, fixtureSettings, fixtureSystem } from '../fixtures';
import { SettingsView } from '../SettingsView';
import { SettingsTwo } from './SettingsTwo';

let host: HTMLDivElement | undefined;
let root: Root | undefined;
afterEach(async () => {
  await browserPage.viewport(1280, 800);
  root?.unmount();
  host?.remove();
  host = undefined;
  root = undefined;
  localStorage.clear();
});

/// The way the page stands in the window: a column as high as the window, as the app's own is.
function column(): HTMLDivElement {
  host = document.createElement('div');
  host.style.display = 'flex';
  host.style.flexDirection = 'column';
  host.style.height = '100vh';
  document.body.append(host);
  root = createRoot(host);
  return host;
}

async function drawn(width: number, settings: SettingsPage = fixtureSettings()): Promise<HTMLElement> {
  await browserPage.viewport(width, 800);
  const source: SystemSource = {
    loadSystem: async (weeks) => fixtureSystem(weeks),
    loadUnderWay: async () => [],
    loadSettings: async () => settings,
    saveSettings: async () => ({ said: '', committed: false }),
    restart: async () => undefined,
    loadAccounts: async () => fixtureAccounts(),
    account: async () => ({ atLimit: false, resets: null, notLetGo: null }),
    look: async () => ({ looking: [] }),
  };
  const works: Source = { ...sourceOf(''), changes: () => () => undefined };
  const view = column();
  root!.render(
    <SourceContext.Provider value={works}>
      <SystemSourceContext.Provider value={source}>
        <SettingsView />
      </SystemSourceContext.Provider>
    </SourceContext.Provider>,
  );
  await expect.poll(() => view.querySelectorAll('.settings-group').length).toBeGreaterThan(0);
  return view;
}

/// Types into a box as the owner does.
function typed(box: HTMLInputElement | HTMLSelectElement, value: string) {
  const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(box), 'value')!.set!;
  set.call(box, value);
  box.dispatchEvent(new Event(box instanceof HTMLSelectElement ? 'change' : 'input', { bubbles: true }));
}

function boxOf<T extends HTMLElement>(page: ParentNode, key: string): T {
  return page.querySelector<T>(`[aria-label="${key}"]`)!;
}

/// What the browser computes of a style `value` as the page's tokens give it, so that a colour is compared as the browser
/// writes it.
function computed(property: 'color' | 'background-color' | 'font-weight', value: string): string {
  const probe = document.createElement('i');
  probe.style.setProperty(property, value);
  document.body.append(probe);
  const out = getComputedStyle(probe).getPropertyValue(property);
  probe.remove();
  return out;
}

/// Twelve projects, each named at length, with a long path for its repository, as an installation that has many has.
function manyProjects(count: number): ProjectSettings[] {
  const first = fixtureProjects()[0];
  return Array.from({ length: count }, (_, i) => {
    const name = `a-project-whose-name-is-long-${i}-${'x'.repeat(30)}`;
    return {
      ...first,
      name,
      tables: first.tables.map((t) => ({
        ...t,
        name: t.name.replace('projects.wf-agents', `projects.${name}`),
        keys: t.keys.map((k) =>
          k.key === 'repo' ? { ...k, written: `"/a/very/long/path/${'to-a-directory/'.repeat(8)}${name}"` } : k,
        ),
      })),
    };
  });
}

describe('the Settings view', () => {
  it('has its five sections in order, the accounts saying that they take effect at once', async () => {
    const page = await drawn(1280);
    expect([...page.querySelectorAll('h3.panel-part-label')].map((h) => h.textContent)).toEqual([
      'Accounts take effect at once, not saved with the page',
      'Levels',
      'Running',
      'Projects',
      'Others',
    ]);
  });

  it.each([1280, 1512, 1920])('stays inside a window %i wide with a long path, long names and twelve projects', async (width) => {
    const settings = fixtureSettings();
    settings.file = `/Users/someone/${'a-directory-with-a-long-name/'.repeat(6)}install.toml`;
    settings.projects = manyProjects(12);
    const page = await drawn(width, settings);
    // A change is made, so that the bar at the foot is in the window too.
    typed(boxOf(page, 'owner.language'), 'English');
    await expect.poll(() => page.querySelector('.dock')).not.toBeNull();
    const view = page.querySelector<HTMLElement>('.view-page')!;
    // What stands past the right edge of the room the page gives its sections, named so that a failure says what it is.
    const room = view.querySelector<HTMLElement>('.view-sections')!;
    const edge = room.getBoundingClientRect().right - Number.parseFloat(getComputedStyle(room).paddingRight);
    const beyond = [...room.querySelectorAll<HTMLElement>('*')]
      .filter((e) => e.checkVisibility() && e.getBoundingClientRect().right > edge + 0.5)
      .slice(0, 6)
      .map((e) => `${e.tagName.toLowerCase()}.${e.className} ${e.getAttribute('aria-label') ?? ''} ends at ${e.getBoundingClientRect().right}`.trim());
    expect(view.scrollWidth, `the page does not scroll sideways; past the edge ${edge}: ${beyond.join('; ')}`).toBeLessThanOrEqual(view.clientWidth);
    expect(document.documentElement.scrollWidth, 'the window does not scroll sideways').toBeLessThanOrEqual(window.innerWidth);
    expect(beyond, `no element of the sections stands past the right edge ${edge} of their room`).toEqual([]);
  });

  it.each([1280, 1512, 1920])('lays the groups of Others in columns none narrower than the named least, in a window %i wide', async (width) => {
    const page = await drawn(width);
    const others = page.querySelector<HTMLElement>('.others')!;
    const style = getComputedStyle(others);
    const least = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--others-column'));
    const gap = Number.parseFloat(style.columnGap);
    const tracks = style.gridTemplateColumns.split(' ').map(Number.parseFloat);
    expect(least).toBeGreaterThan(0);
    expect(tracks.every((t) => t >= least - 0.5), `columns ${tracks.join(', ')}`).toBe(true);
    // As many columns as the room holds at that least.
    expect(tracks.length).toBe(Math.max(1, Math.floor((others.clientWidth + gap) / (least + gap))));
    // A group's name is in the colour of the text, semibold.
    const name = page.querySelector<HTMLElement>('.settings-group-name')!;
    expect(getComputedStyle(name).color).toBe(computed('color', 'var(--text)'));
    expect(getComputedStyle(name).fontWeight).toBe(computed('font-weight', 'var(--weight-strong)'));
  });

  it('puts the bar at the foot of the page in its own look, covering none of the page, with the list of changes open or shut', async () => {
    const page = await drawn(1280);
    const view = page.querySelector<HTMLElement>('.view-page')!;
    expect(page.querySelector('.dock')).toBeNull();
    typed(boxOf(page, 'owner.language'), 'English');
    await expect.poll(() => page.querySelector('.dock')).not.toBeNull();
    const dock = page.querySelector<HTMLElement>('.dock')!;
    const style = getComputedStyle(dock);
    // The page's ground, where the page itself is on the card: a line of the accent over it and a shadow that falls upward.
    expect(style.backgroundColor).toBe(computed('background-color', 'var(--ground)'));
    expect(style.backgroundColor).not.toBe(getComputedStyle(view).backgroundColor);
    expect(style.borderTopColor).toBe(computed('color', 'var(--accent)'));
    expect(Number.parseFloat(style.borderTopWidth)).toBeGreaterThan(0);
    const [, , up] = /(-?\d+(?:\.\d+)?)px (-?\d+(?:\.\d+)?)px/.exec(style.boxShadow) ?? [];
    expect(Number(up), `the shadow ${style.boxShadow} falls upward`).toBeLessThan(0);
    // The bar stands at the foot of the window while the page is at its top.
    expect(Math.abs(dock.getBoundingClientRect().bottom - view.getBoundingClientRect().bottom)).toBeLessThan(1);
    const sections = view.querySelector<HTMLElement>('.view-sections')!;
    for (const open of [false, true]) {
      if (open) {
        const show = [...dock.querySelectorAll('button')].find((b) => b.textContent === 'Show changes')!;
        show.click();
        await expect.poll(() => dock.querySelector('.dock-list')).not.toBeNull();
      }
      view.scrollTop = view.scrollHeight;
      await expect
        .poll(() => sections.getBoundingClientRect().bottom <= dock.getBoundingClientRect().top + 0.5, {
          message: `the last row ends above the bar${open ? ' with the list open' : ''}`,
        })
        .toBe(true);
    }
  });

  it('marks what is not saved: a bar of the accent at the first cell of its row, and the one fill on the control', async () => {
    const page = await drawn(1280);
    const filled = computed('background-color', 'var(--unsaved)');
    const accent = computed('color', 'var(--accent)');
    const fill = (e: Element) => getComputedStyle(e).backgroundColor;
    const language = boxOf<HTMLSelectElement>(page, 'owner.language');
    const name = boxOf<HTMLInputElement>(page, 'commits.name');
    const title = boxOf(page, 'items.title_max');
    const level = boxOf(page, 'items.default_level');
    const slots = boxOf<HTMLInputElement>(page, 'projects.wf-agents.slots');
    const row = (e: Element) => e.closest('.settings-field')!;
    // Before: none of them is filled in the fill of what is not saved, and no row has a bar.
    for (const e of [language, name, title.querySelector('.stepper-value')!, level.querySelector('.switch-taken')!, slots]) {
      expect(fill(e)).not.toBe(filled);
    }
    expect(getComputedStyle(row(language).firstElementChild!).boxShadow).toBe('none');
    typed(language, 'English');
    typed(name, 'someone');
    typed(slots, '4');
    title.querySelector<HTMLButtonElement>('[aria-label="More"]')!.click();
    level.querySelectorAll('button')[0].click();
    await expect.poll(() => fill(language)).toBe(filled);
    expect(fill(name)).toBe(filled);
    expect(fill(slots)).toBe(filled);
    expect(fill(title.querySelector('.stepper-value')!)).toBe(filled);
    // The one taken of a few choices is filled, and ringed inside in the accent.
    const taken = level.querySelector('.switch-taken')!;
    expect(fill(taken)).toBe(filled);
    expect(getComputedStyle(taken).boxShadow).toContain(accent);
    expect(getComputedStyle(taken).boxShadow).toContain('inset');
    // The first cell of the row: a bar of the accent on its left, as wide as the named bar.
    const bar = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--accent-bar'));
    for (const cell of [row(language).firstElementChild!, row(name).firstElementChild!, slots.closest('tr')!.firstElementChild!]) {
      const shadow = getComputedStyle(cell).boxShadow;
      expect(shadow, 'the bar is in the accent').toContain(accent);
      expect(shadow, 'the bar is as wide as the named bar').toContain(`${bar}px`);
    }
  });
});

describe('the two blocks of a section', () => {
  const KEY = 'wf-agents.test-two-width';

  async function two(width: number): Promise<HTMLElement> {
    await browserPage.viewport(width, 800);
    const view = column();
    root!.render(<SettingsTwo widthKey={KEY} first={<p>The first block</p>} second={<p>The second block</p>} />);
    await expect.poll(() => view.querySelector('.settings-two')).not.toBeNull();
    return view.querySelector<HTMLElement>('.settings-two')!;
  }

  it('stand one above the other in a window of 1199 pixels, the second under a line and no edge between them', async () => {
    const block = await two(1199);
    const first = block.querySelector<HTMLElement>('.settings-two-first')!;
    const second = block.querySelector<HTMLElement>('.settings-two-second')!;
    expect(getComputedStyle(block).display).toBe('flex');
    expect(second.getBoundingClientRect().top).toBeGreaterThanOrEqual(first.getBoundingClientRect().bottom);
    expect(getComputedStyle(second).borderTopWidth).toBe(getComputedStyle(document.documentElement).getPropertyValue('--hairline').trim());
    expect(getComputedStyle(second).borderLeftWidth).toBe('0px');
    expect(getComputedStyle(block.querySelector('.edge')!).display).toBe('none');
  });

  it('stand side by side from 1200 pixels, half of the room each, with an edge between them', async () => {
    const block = await two(1200);
    const first = block.querySelector<HTMLElement>('.settings-two-first')!;
    const second = block.querySelector<HTMLElement>('.settings-two-second')!;
    const edge = block.querySelector<HTMLElement>('.edge')!;
    expect(getComputedStyle(block).display).toBe('grid');
    expect(first.getBoundingClientRect().right).toBeLessThanOrEqual(second.getBoundingClientRect().left + 0.5);
    expect(Math.abs(first.getBoundingClientRect().width - second.getBoundingClientRect().width)).toBeLessThan(1);
    expect(getComputedStyle(second).borderLeftWidth).toBe(getComputedStyle(document.documentElement).getPropertyValue('--hairline').trim());
    expect(edge.getAttribute('role')).toBe('separator');
    expect(getComputedStyle(edge).cursor).toBe('col-resize');
    expect(edge.getBoundingClientRect().width).toBeGreaterThan(0);
  });

  it('change the width of the first block as the edge is dragged, and keep it', async () => {
    const block = await two(1200);
    const first = () => block.querySelector<HTMLElement>('.settings-two-first')!;
    const edge = () => block.querySelector<HTMLElement>('.edge')!;
    const half = first().getBoundingClientRect().width;
    // A drag of the edge 100 pixels to the right: the pointer's capture is the browser's, so it is left out of the stand-in.
    const from = edge().getBoundingClientRect().left;
    (edge() as unknown as { setPointerCapture: () => void }).setPointerCapture = () => undefined;
    const at = (x: number) => ({ bubbles: true, button: 0, pointerId: 1, clientX: x });
    edge().dispatchEvent(new PointerEvent('pointerdown', at(from)));
    edge().dispatchEvent(new PointerEvent('pointermove', at(from + 100)));
    edge().dispatchEvent(new PointerEvent('pointerup', at(from + 100)));
    await expect.poll(() => Math.round(first().getBoundingClientRect().width)).toBe(Math.round(half + 100));
    expect(localStorage.getItem(KEY)).toBe(String(Math.round(half + 100)));
  });

  it('stand at the width kept, and go back to half of the room on a double click on the edge, forgetting the kept one', async () => {
    localStorage.setItem(KEY, '600');
    const block = await two(1200);
    const first = block.querySelector<HTMLElement>('.settings-two-first')!;
    const second = block.querySelector<HTMLElement>('.settings-two-second')!;
    expect(Math.round(first.getBoundingClientRect().width)).toBe(600);
    block.querySelector<HTMLElement>('.edge')!.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    await expect.poll(() => Math.abs(first.getBoundingClientRect().width - second.getBoundingClientRect().width)).toBeLessThan(1);
    expect(localStorage.getItem(KEY)).toBeNull();
  });
});
