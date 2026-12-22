// The Settings view in a real browser (Chromium), where the page's styles apply and the layout is the browser's own: the five
// sections in order; the page whole inside the window at each width the owner's windows have, whatever the length of the
// path, the project's name or the number of projects; the groups of the Others section no narrower than the room a label and
// its control need; the bar at the foot of the page, which covers none of the page and is drawn apart from it; the marks of
// what is not saved, which only a browser's computed styles show; and the two blocks of a section that stand side by side
// from 1200 pixels and above one another below it, whose edge is dragged; and the Levels section's table, whose line of range
// runs through the radios of a column and is hidden behind each, whose rows hold the same cells in each program's table, and
// whose words and boxes stay within their cells.

import '../../styles/tokens.css';
import '../../styles/parts.css';
import '../../styles/chart.css';
import '../../styles/system.css';
import '../../styles/settings.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { page as browserPage, userEvent } from 'vitest/browser';

import { type Source, SourceContext, sourceOf } from '../../works/source';
import { clock } from '../../works/words';
import type { Engine } from '../../works-api';
import { type AccountAsked, type ProjectSettings, type SettingsPage, type SystemSource, SystemSourceContext } from '../api';
import {
  fixtureAccounts,
  fixtureModels,
  fixtureProjects,
  fixtureSettings,
  fixtureSettingsOf,
  fixtureSettingsOfAccounts,
  fixtureSettingsWithCodex,
  fixtureSettingsWithUnwrittenCodex,
  fixtureSystem,
  fixtureWorksSpent,
} from '../fixtures';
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

/// The engine as it stands when the page is drawn: it runs the first fixture project with one slot of two taken.
const ENGINE: Engine = {
  slots: [{ project: 'wf-agents', slots: 2, taken: 1 }],
  scope: { open: [], whole: true },
  keepWarm: true,
  architectAnswers: false,
};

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

async function drawn(
  width: number,
  settings: SettingsPage = fixtureSettings(),
  accounts?: Partial<Pick<SystemSource, 'loadAccounts' | 'account'>>,
): Promise<HTMLElement> {
  await browserPage.viewport(width, 800);
  const source: SystemSource = {
    loadSystem: async (weeks) => fixtureSystem(weeks),
    loadUnderWay: async () => [],
    loadWorksSpent: async () => fixtureWorksSpent(),
    loadSettings: async () => settings,
    saveSettings: async () => ({ said: '', committed: false }),
    restart: async () => undefined,
    loadAccounts: async () => fixtureAccounts(),
    account: async () => ({ atLimit: false, resets: null, notLetGo: null }),
    look: async () => ({ looking: [] }),
    askModels: async (program) => fixtureModels(program),
    ...accounts,
  };
  const works: Source = { ...sourceOf(''), changes: () => () => undefined, loadEngine: async () => ENGINE };
  const view = column();
  root!.render(
    <SourceContext.Provider value={works}>
      <SystemSourceContext.Provider value={source}>
        <SettingsView />
      </SystemSourceContext.Provider>
    </SourceContext.Provider>,
  );
  await expect.poll(() => view.querySelectorAll('.settings-group').length, { interval: 5 }).toBeGreaterThan(0);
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
  // A ceiling is typed into its box in the account's row, listed in the bar at the foot, and given to the engine by Save;
  // the ceiling saved then stands in the box and on the bar of the week without a press, and the share used and its reset
  // stay as the engine measured them. Only a browser lays out the box and the line on the bar, and computes the marks of
  // a box not saved and of a wrong one, so one ceiling is taken through that here. Changing a ceiling saved, clearing it
  // and what Save sends for each are held by the test of the accounts in happy-dom, `lists a ceiling typed in the bar as a
  // change not saved, and Save gives it to the engine, an empty box clearing it`, and are not repeated in this one, whose
  // time they would double. Fails where typing sends anything, Save sends another ceiling or none, the ceiling saved is
  // not in view, a wrong value can be saved, or the box or the line stands outside its cell or its bar.
  it('sets a weekly usage ceiling in its box beside the measured account usage, with Save', async () => {
    let percent: number | null = null;
    const changes: AccountAsked[] = [];
    const view = await drawn(1024, fixtureSettingsOfAccounts(), {
      loadAccounts: async () => {
        const accounts = fixtureAccounts();
        const work = accounts.accounts[0];
        // When the service reported both readings, the extra label pushed the weekly box out of the column.
        const week = work.usage.windows.find((w) => w.name === 'seven_day')!;
        work.usage.windows = [
          { ...week, utilization: 0.8999 },
          { ...week, name: 'seven_day_overage_included', lapses: false },
        ];
        if (percent !== null) work.ceilings = [{ window: 'seven_day', percent }];
        return accounts;
      },
      account: async (asked) => {
        changes.push(asked);
        if (asked.kind === 'setUsageCeiling') percent = asked.percent;
        return { atLimit: false, resets: null, notLetGo: null };
      },
    });
    const box = () => boxOf<HTMLInputElement>(view, 'work weekly ceiling in percent');
    await expect.poll(box, { interval: 5 }).not.toBeNull();
    const account = box().closest('tr')!;
    const dock = () => view.querySelector<HTMLElement>('section.dock');
    const press = (text: string) =>
      flushSync(() => [...dock()!.querySelectorAll('button')].find((b) => b.textContent === text)!.click());
    const listed = () =>
      [...dock()!.querySelectorAll('tbody tr')].map((r) => [...r.children].map((c) => c.textContent));
    // The one box of the week, with no name before it and `%` after it, stands whole inside its cell.
    box().scrollIntoView({ block: 'nearest' });
    const cell = box().closest('td')!;
    expect(account.children[3].getAttribute('title')).toContain('seven_day_overage_included');
    expect(cell.querySelectorAll('input')).toHaveLength(1);
    expect(cell.textContent).toBe(' %');
    const room = cell.getBoundingClientRect();
    const whole = box().closest('.account-ceiling')!.getBoundingClientRect();
    expect(whole.width).toBeGreaterThan(0);
    expect(whole.left).toBeGreaterThanOrEqual(room.left - 0.5);
    expect(whole.right).toBeLessThanOrEqual(room.right + 0.5);
    expect([box().value, box().placeholder]).toEqual(['', 'none']);
    const reset = account.children[5].getAttribute('title');
    expect(reset).toMatch(/^Resets /);
    // Typed, the ceiling is a change not saved: listed in the bar, the box in the fill of what is not saved, and nothing
    // sent.
    flushSync(() => typed(box(), '90'));
    expect(getComputedStyle(box()).backgroundColor).toBe(computed('background-color', 'var(--unsaved)'));
    press('Show changes');
    expect(listed()).toEqual([['work weekly ceiling', 'none → 90%', 'Undo']]);
    expect(changes).toEqual([]);
    press('Save');
    await expect.poll(() => [box().value, dock()], { interval: 5 }).toEqual(['90', null]);
    expect(changes).toEqual([{ kind: 'setUsageCeiling', name: 'work', window: 'seven_day', percent: 90 }]);
    // Saved, the ceiling stands on the bar of the week as a line at its share, inside the track.
    await expect.poll(() => account.querySelector('.meter-mark'), { interval: 5 }).not.toBeNull();
    const track = account.children[3].querySelector('[role="meter"]')!.getBoundingClientRect();
    const line = account.querySelector('.meter-mark')!.getBoundingClientRect();
    expect(line.width).toBeGreaterThan(0);
    expect(line.left).toBeGreaterThanOrEqual(track.left);
    expect(line.right).toBeLessThanOrEqual(track.right);
    expect((line.left - track.left) / track.width).toBeCloseTo(0.9, 1);
    expect(account.children[3].querySelector('.num')?.textContent).toBe('89.99%');
    expect(account.children[5].getAttribute('title')).toBe(reset);
    // A value that is no percentage from 0 to 100 has the red edge of a wrong value, and holds Save back.
    flushSync(() => typed(box(), '101'));
    expect(getComputedStyle(box()).borderTopColor).toBe(computed('color', 'var(--red)'));
    const save = [...dock()!.querySelectorAll('button')].find((b) => b.textContent === 'Save')!;
    expect([save.disabled, save.title]).toEqual([true, 'A value is not one the key may have']);
  });

  // An account whose usage the page cannot show is said not seen in its row, and a line under the table says why, in view:
  // no look under it has ended since the engine started and no call under it has said its usage, the look that ended
  // heard nothing of it, or the reading the engine has of it names no week. On the owner's page an account stayed not
  // seen after the engine started again, with no reason anywhere. Fails where an account is shown not seen and no line
  // in view says why.
  it('says in a line under the accounts why the usage of each account not seen is not known', async () => {
    const view = await drawn(1024, fixtureSettingsOfAccounts(), {
      loadAccounts: async () => {
        const accounts = fixtureAccounts();
        const old = accounts.accounts[2];
        const five = {
          name: 'five_hour',
          utilization: 0.1,
          resets: accounts.now + 3_600_000,
          allowed: true,
          refused: false,
          lapses: false,
        };
        const short = { ...old, name: 'short', usage: { ...old.usage, windows: [five], readAt: accounts.now - 60_000 } };
        const heard = { ...old, name: 'heard', usage: { ...old.usage, lookedAt: accounts.now - 120_000 } };
        accounts.accounts.push(short, heard);
        return accounts;
      },
    });
    const rows = () => [...view.querySelectorAll<HTMLElement>('table[aria-label="The accounts"] tbody tr')];
    await expect.poll(() => rows().length, { interval: 5 }).toBe(5);
    expect(rows().map((r) => r.children[3].textContent?.startsWith('not seen'))).toEqual([false, false, true, true, true]);
    const now = fixtureAccounts().now;
    const why = [
      'The usage of old is not known: no look under it has ended since the engine started, and no call under it has said it.',
      `The week of short is not known: the reading at ${clock(now - 60_000)} names no weekly window.`,
      `The usage of heard is not known: the look under it at ${clock(now - 120_000)} heard nothing of it.`,
    ];
    const lines = [...view.querySelectorAll<HTMLElement>('.accounts p')].filter((p) => why.includes(p.textContent ?? ''));
    expect(lines.map((p) => p.textContent)).toEqual(why);
    const table = view.querySelector('table[aria-label="The accounts"]')!.getBoundingClientRect();
    for (const line of lines) {
      const drawnAt = line.getBoundingClientRect();
      expect(drawnAt.height, 'the line is drawn').toBeGreaterThan(0);
      expect(drawnAt.top, 'under the table').toBeGreaterThanOrEqual(table.bottom);
    }
  });

  it('has its five sections in order, the accounts saying that they take effect at once', async () => {
    const page = await drawn(1280);
    expect([...page.querySelectorAll('h3.panel-part-label')].map((h) => h.textContent)).toEqual([
      'Accounts take effect at once; their ceilings are saved with the page',
      'Levels',
      'Running',
      'Projects',
      'Others',
    ]);
  });

  // The switch of each account that says whether the engine may take it at a usage limit stands whole in a cell of its own, the
  // choice taken filled and the other not, and no row is taller for it than another. Only a browser lays out the cells and
  // computes the fill, so only a browser tells that the switch fits where the columns are shared out.
  it('holds the switch of each account that says whether the engine may take it inside its cell, the choice taken filled', async () => {
    const page = await drawn(1280);
    const rows = [...page.querySelectorAll<HTMLElement>('table[aria-label="The accounts"] tbody tr')];
    expect(rows).toHaveLength(3);
    const heights = rows.map((r) => r.getBoundingClientRect().height);
    expect(Math.max(...heights) - Math.min(...heights), `row heights ${heights.join(', ')}`).toBeLessThanOrEqual(1);
    for (const row of rows) {
      const cell = row.children[6] as HTMLElement;
      const mark = cell.querySelector<HTMLElement>('.switch')!;
      const room = cell.getBoundingClientRect();
      const at = mark.getBoundingClientRect();
      expect(at.width).toBeGreaterThan(0);
      expect(at.left).toBeGreaterThanOrEqual(room.left - 0.5);
      expect(at.right).toBeLessThanOrEqual(room.right + 0.5);
      const [on, off] = [...mark.querySelectorAll('button')];
      expect([on.textContent, off.textContent, on.getAttribute('aria-pressed')]).toEqual(['On', 'Off', 'true']);
      // The fill of the choice taken stands under it, as wide, and is not clear.
      const fill = mark.querySelector<HTMLElement>('.switch-taken')!;
      await expect.poll(() => fill.hidden, { interval: 5 }).toBe(false);
      expect(Math.abs(fill.getBoundingClientRect().left - on.getBoundingClientRect().left)).toBeLessThanOrEqual(1);
      expect(Math.abs(fill.getBoundingClientRect().width - on.getBoundingClientRect().width)).toBeLessThanOrEqual(1);
      expect(getComputedStyle(fill).backgroundColor).not.toBe('rgba(0, 0, 0, 0)');
      expect(off.getAttribute('aria-pressed')).toBe('false');
    }
  });

  it.each([1280, 1512, 1920])('stays inside a window %i wide with a long path, long names and twelve projects', async (width) => {
    const settings = fixtureSettings();
    settings.file = `/Users/someone/${'a-directory-with-a-long-name/'.repeat(6)}install.toml`;
    settings.projects = manyProjects(12);
    const page = await drawn(width, settings);
    // A change is made, so that the bar at the foot is in the window too.
    typed(boxOf(page, 'owner.language'), 'English');
    await expect.poll(() => page.querySelector('.dock'), { interval: 5 }).not.toBeNull();
    // A project is added, with a checkout of 120 characters, so that its row is in the window too.
    [...page.querySelectorAll('button')].find((b) => b.textContent === 'Add project')!.click();
    await expect.poll(() => boxOf(page, 'New project 1 checkout'), { interval: 5 }).not.toBeNull();
    typed(boxOf(page, 'New project 1 name'), `a-new-project-${'n'.repeat(40)}`);
    typed(boxOf(page, 'New project 1 checkout'), `/${'a-directory/'.repeat(10)}`);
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
    await expect.poll(() => page.querySelector('.dock'), { interval: 5 }).not.toBeNull();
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
        await expect.poll(() => dock.querySelector('.dock-list'), { interval: 5 }).not.toBeNull();
      }
      view.scrollTop = view.scrollHeight;
      await expect
        .poll(() => sections.getBoundingClientRect().bottom <= dock.getBoundingClientRect().top + 0.5, {
          message: `the last row ends above the bar${open ? ' with the list open' : ''}`,
        })
        .toBe(true);
    }
  });

  // The Restart stands at the end of the line at the top of the view, where it can be pressed with nothing waiting to be
  // saved, and the question it asks in place of its button stays inside the line at the widths the owner's windows have;
  // the bar at the foot, which a change typed brings, holds no Restart. Fails where the Restart is only in the bar, the
  // question runs out of the line, or the bar has a Restart.
  it.each([1280, 800])('puts the Restart at the end of the line at the top, pressable with nothing to save, its question inside the line, in a window %i wide', async (width) => {
    const page = await drawn(width);
    const line = page.querySelector<HTMLElement>('.view-line')!;
    const restart = () => [...line.querySelectorAll('button')].find((b) => b.textContent === 'Restart')!;
    expect(page.querySelector('.dock'), `${width}: nothing is waiting`).toBeNull();
    expect(restart().disabled).toBe(false);
    flushSync(() => restart().click());
    await expect.poll(() => line.textContent).toContain('After the restart:');
    const edge = line.getBoundingClientRect();
    for (const el of line.querySelectorAll<HTMLElement>('.restart-asking, .restart-asking label, .restart-asking button')) {
      const at = el.getBoundingClientRect();
      expect(at.left, `${width}: ${el.textContent}`).toBeGreaterThanOrEqual(edge.left - 0.5);
      expect(at.right, `${width}: ${el.textContent}`).toBeLessThanOrEqual(edge.right + 0.5);
    }
    typed(boxOf(page, 'owner.language'), 'English');
    await expect.poll(() => page.querySelector('.dock')).not.toBeNull();
    const inBar = [...page.querySelector('.dock')!.querySelectorAll('button')].map((b) => b.textContent);
    expect(inBar).toContain('Save');
    expect(inBar).not.toContain('Restart');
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
    const slotsBox = boxOf(page, 'projects.wf-agents.slots');
    const slots = slotsBox.querySelector('.stepper-value')!;
    const row = (e: Element) => e.closest('.settings-field')!;
    // Before: none of them is filled in the fill of what is not saved, and no row has a bar.
    for (const e of [language, name, title.querySelector('.stepper-value')!, level.querySelector('.switch-taken')!, slots]) {
      expect(fill(e)).not.toBe(filled);
    }
    expect(getComputedStyle(row(language).firstElementChild!).boxShadow).toBe('none');
    typed(language, 'English');
    typed(name, 'someone');
    slotsBox.querySelector<HTMLButtonElement>('[aria-label="More"]')!.click();
    title.querySelector<HTMLButtonElement>('[aria-label="More"]')!.click();
    level.querySelectorAll('button')[0].click();
    await expect.poll(() => fill(language), { interval: 5 }).toBe(filled);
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
    await expect.poll(() => view.querySelector('.settings-two'), { interval: 5 }).not.toBeNull();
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
    await expect.poll(() => Math.round(first().getBoundingClientRect().width), { interval: 5 }).toBe(Math.round(half + 100));
    expect(localStorage.getItem(KEY)).toBe(String(Math.round(half + 100)));
  });

  it('stand at the width kept, and go back to half of the room on a double click on the edge, forgetting the kept one', async () => {
    localStorage.setItem(KEY, '600');
    const block = await two(1200);
    const first = block.querySelector<HTMLElement>('.settings-two-first')!;
    const second = block.querySelector<HTMLElement>('.settings-two-second')!;
    expect(Math.round(first.getBoundingClientRect().width)).toBe(600);
    block.querySelector<HTMLElement>('.edge')!.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    await expect.poll(() => Math.abs(first.getBoundingClientRect().width - second.getBoundingClientRect().width), { interval: 5 }).toBeLessThan(1);
    expect(localStorage.getItem(KEY)).toBeNull();
  });
});

describe("the Settings view's Running and Projects sections", () => {
  const rect = (e: Element) => e.getBoundingClientRect();
  const hairline = () => getComputedStyle(document.documentElement).getPropertyValue('--hairline').trim();

  // The sections' own two blocks: the table of slots and the spending. Side by side with a line between them from 1200, one
  // above the other below, and the head of the spending as high as the table's.
  it('stands the slots and the spending side by side with a line between at 1280, and one above the other at 1000', async () => {
    const wide = await drawn(1280);
    const block = wide.querySelector<HTMLElement>('.settings-two')!;
    const first = block.querySelector<HTMLElement>('.settings-two-first')!;
    const second = block.querySelector<HTMLElement>('.settings-two-second')!;
    expect(getComputedStyle(block).display).toBe('grid');
    expect(rect(first).right).toBeLessThanOrEqual(rect(second).left + 0.5);
    expect(getComputedStyle(second).borderLeftWidth).toBe(hairline());
    expect(first.querySelector('table[aria-label="The slots of each project"]')).not.toBeNull();
    expect(second.querySelector('.settings-sub')?.textContent).toBe('Spending');
    // The head of the spending stands where the table's head stands, as high.
    const head = first.querySelector('thead th')!;
    expect(Math.abs(rect(second.querySelector('.settings-sub')!).top - rect(head).top)).toBeLessThan(1);
    expect(Math.abs(rect(second.querySelector('.settings-sub')!).height - rect(head).height)).toBeLessThan(1);
    root?.unmount();
    host?.remove();
    const narrow = await drawn(1000);
    const stacked = narrow.querySelector<HTMLElement>('.settings-two')!;
    expect(getComputedStyle(stacked).display).toBe('flex');
    expect(rect(stacked.querySelector('.settings-two-second')!).top).toBeGreaterThanOrEqual(
      rect(stacked.querySelector('.settings-two-first')!).bottom,
    );
  });

  // The dollar sign stands before the box, outside it and in the muted colour; the figure after a project's slots is a meter
  // drawn in the colours of the tokens, not a character.
  it('draws the $ outside the box in the muted colour, and a meter for the slots in use', async () => {
    const page = await drawn(1280);
    const box = boxOf<HTMLInputElement>(page, 'agents.work_budget_usd');
    const unit = box.previousElementSibling as HTMLElement;
    expect(unit.textContent).toBe('$');
    expect(rect(unit).right).toBeLessThanOrEqual(rect(box).left + 0.5);
    expect(getComputedStyle(unit).color).toBe(computed('color', 'var(--muted)'));
    // The meter of the slots, not one of the accounts' bars, which stand above it on the page.
    const slots = 'table[aria-label="The slots of each project"] .meter';
    await expect.poll(() => page.querySelector(slots), { interval: 5 }).not.toBeNull();
    const meter = page.querySelector<HTMLElement>(slots)!;
    expect(getComputedStyle(meter).backgroundColor).toBe(computed('background-color', 'var(--meter-track)'));
    const fill = meter.querySelector('i')!;
    expect(getComputedStyle(fill).backgroundColor).toBe(computed('background-color', 'var(--meter-fill)'));
    // One of two slots is taken: the fill is half of the meter.
    expect(Math.abs(rect(fill).width - rect(meter).width / 2)).toBeLessThan(1);
  });

  // The marks are drawn, in the colour of the state each says: the check green after a checkout git finds, a warning in the
  // warning colour after one it does not and beside a project the engine holds.
  it('draws the check, the warning and the cross as marks of the colours of their states, under the table the Add project button', async () => {
    const page = await drawn(1280);
    const rowOf = (name: string) => [...page.querySelectorAll('table[aria-label="The projects"] tbody tr')].find((r) => r.children[0].textContent === name)!;
    const good = rowOf('wf-agents').querySelector<HTMLElement>('.mark-good')!;
    expect(good.querySelector('svg path')).not.toBeNull();
    expect(getComputedStyle(good).color).toBe(computed('color', 'var(--green-text)'));
    expect(rect(good).width).toBeGreaterThan(0);
    const warn = rowOf('notes').children[1].querySelector<HTMLElement>('.mark-warn')!;
    expect(getComputedStyle(warn).color).toBe(computed('color', 'var(--orange-text)'));
    expect(rowOf('notes').children[0].querySelector('.mark-warn')).not.toBeNull();
    const table = page.querySelector('table[aria-label="The projects"]')!;
    const add = [...page.querySelectorAll('button')].find((b) => b.textContent === 'Add project')!;
    expect(rect(add).top).toBeGreaterThanOrEqual(rect(table).bottom);
    add.click();
    await expect.poll(() => boxOf(page, 'New project 1 name'), { interval: 5 }).not.toBeNull();
    const out = page.querySelector<HTMLButtonElement>('button.row-out')!;
    expect(out.querySelector('svg path')).not.toBeNull();
    expect(rect(out).width).toBeGreaterThan(0);
    // The cross stands at the end of the name's box, in the row.
    expect(rect(out).left).toBeGreaterThanOrEqual(rect(boxOf(page, 'New project 1 name')).right - 0.5);
  });

  // A box ticked shows its tick and one not does not; the keyboard's place on one is a ring in the accent. A box not saved is
  // in the one fill of what is not saved.
  it('draws a box with its tick only where it is ticked, rings the one the keyboard is on and fills one not saved', async () => {
    // The boxes are the Projects section's: the rest of the page takes time to draw and none of what is asserted.
    const page = await drawn(1280, fixtureSettingsOf({ sections: ['projects'], projects: ['wf-agents', 'site', 'notes', 'drafts'] }));
    const ticked = boxOf<HTMLInputElement>(page, 'wf-agents checks run on github');
    const unticked = boxOf<HTMLInputElement>(page, 'wf-agents checks run on nuc');
    const mark = (box: HTMLInputElement) => box.nextElementSibling!.querySelector('svg')!;
    expect(ticked.checked).toBe(true);
    expect(getComputedStyle(mark(ticked)).visibility).toBe('visible');
    expect(getComputedStyle(mark(unticked)).visibility).toBe('hidden');
    await userEvent.click(unticked);
    await expect.poll(() => getComputedStyle(mark(unticked)).visibility, { interval: 5 }).toBe('visible');
    expect(getComputedStyle(unticked.nextElementSibling!).backgroundColor).toBe(computed('background-color', 'var(--unsaved)'));
    expect(getComputedStyle(ticked.nextElementSibling!).backgroundColor).not.toBe(computed('background-color', 'var(--unsaved)'));
    ticked.focus();
    await userEvent.keyboard('{Shift}');
    ticked.blur();
    ticked.focus();
    await expect.poll(() => getComputedStyle(ticked.nextElementSibling!).outlineStyle, { interval: 5 }).toBe('solid');
    expect(getComputedStyle(ticked.nextElementSibling!).outlineColor).toBe(computed('color', 'var(--accent)'));
  });
});

describe("the Settings view's Levels section", () => {
  /// The table of the levels and the tables of the programs of a page drawn in a window `width` wide.
  async function levelsAt(width: number, settings: SettingsPage = fixtureSettingsWithCodex()) {
    const page = await drawn(width, settings);
    await expect.poll(() => page.querySelectorAll('.program-levels').length, { interval: 5 }).toBeGreaterThan(0);
    const section = [...page.querySelectorAll<HTMLElement>('section.panel-part')].find(
      (p) => p.querySelector('h3')?.textContent === 'Levels',
    )!;
    return { page, section, table: section.querySelector<HTMLTableElement>('table[aria-label="The levels"]')! };
  }

  // The line of range is the cell's own mark: upright through the middle of the radio, from the middle of the first level's
  // row to the bottom of its cell, whole through the rows between, to the middle of the one taken, and in the colour of a
  // button's edge; the radio stands on a round ground of the card's colour, which hides the line behind it. Only the browser
  // places a mark of a cell, so only a browser tells that the line goes where the radio is.
  it('draws the line of range through the middle of each radio of a column, whole between the rows and ending in the middle of the one taken', async () => {
    const { table } = await levelsAt(1280);
    const rows = [...table.querySelectorAll('tbody tr')];
    // Rounds up to the top level, which the file leaves out: its line runs from the first row to the last.
    const column = 2;
    const wanted = ['first', 'mid', 'last'];
    for (const [i, row] of rows.entries()) {
      const cell = row.querySelectorAll('td')[column];
      expect(cell.className).toContain(`range-${wanted[i]}`);
      const mark = getComputedStyle(cell, '::before');
      expect(mark.backgroundColor, 'the line is in the colour of a button’s edge').toBe(computed('background-color', 'var(--button-edge)'));
      const width = Number.parseFloat(mark.width);
      expect(width).toBe(Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--range-line')));
      const radio = cell.querySelector<HTMLElement>('input')!.getBoundingClientRect();
      const cellBox = cell.getBoundingClientRect();
      const x = cellBox.left + Number.parseFloat(mark.left) + width / 2;
      expect(Math.abs(x - (radio.left + radio.width / 2)), `row ${i + 1}: the line is through the radio`).toBeLessThan(1);
      // Vertically: from the cell's top (or its middle in the first row) to its bottom (or its middle in the last), over the
      // hairline between rows.
      const top = cellBox.top + Number.parseFloat(mark.top);
      const bottom = cellBox.top + Number.parseFloat(mark.top) + Number.parseFloat(mark.height);
      const middle = radio.top + radio.height / 2;
      if (wanted[i] === 'first') expect(Math.abs(top - middle)).toBeLessThan(2);
      else expect(Math.abs(top - cellBox.top)).toBeLessThan(3);
      if (wanted[i] === 'last') expect(Math.abs(bottom - middle)).toBeLessThan(2);
      else expect(bottom).toBeGreaterThanOrEqual(cellBox.bottom - 1);
      // The ground of the radio is round and of the card's colour, so that the line is hidden behind it.
      const ground = getComputedStyle(cell.querySelector('.radio-ground')!);
      expect(ground.backgroundColor).toBe(computed('background-color', 'var(--card)'));
      expect(ground.borderRadius).toBe('50%');
    }
  });

  it('fills the ground of the radio taken and not saved with the fill of what is not saved', async () => {
    const { table } = await levelsAt(1280);
    const ground = (n: number) => table.querySelectorAll('tbody tr')[n].querySelectorAll('td')[1].querySelector('.radio-ground')!;
    expect(getComputedStyle(ground(1)).backgroundColor).toBe(computed('background-color', 'var(--card)'));
    table.querySelectorAll('tbody tr')[1].querySelectorAll('td')[1].querySelector<HTMLInputElement>('input')!.click();
    await expect.poll(() => getComputedStyle(ground(1)).backgroundColor, { interval: 5 }).toBe(computed('background-color', 'var(--unsaved)'));
  });

  // The levels no round runs at have their number and words faint, as the look names; the rest of their rows is as any other.
  it('makes faint only the number and the words of a level no round runs at', async () => {
    const settings = fixtureSettingsWithCodex();
    settings.tables.find((t) => t.name === 'items')!.keys.find((k) => k.key === 'highest_level')!.written = '"2"';
    settings.tables.find((t) => t.name === 'agents')!.keys.find((k) => k.key === 'highest_level')!.written = '"2"';
    const { table } = await levelsAt(1280, settings);
    const faint = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--dim'));
    expect(faint).toBeGreaterThan(0);
    const [, , third] = [...table.querySelectorAll('tbody tr')];
    const cells = [...third.querySelectorAll('td')];
    expect(cells.map((c) => Number.parseFloat(getComputedStyle(c).opacity))).toEqual([faint, 1, 1, 1, 1, faint, 1]);
  });

  // Two programs stand side by side from 1200 pixels and one above the other below it, and the page stays in the window.
  it('puts the two programs’ tables side by side from 1200 pixels and one above the other below, a line between them', async () => {
    for (const [width, side] of [[1200, true], [1199, false]] as const) {
      const { section } = await levelsAt(width);
      const [first, second] = [...section.querySelectorAll<HTMLElement>('.program-levels')].map((p) => p.getBoundingClientRect());
      if (side) {
        expect(first.right).toBeLessThanOrEqual(second.left + 0.5);
        expect(Math.abs(first.top - second.top)).toBeLessThan(1);
      } else {
        expect(first.bottom).toBeLessThanOrEqual(second.top + 0.5);
        expect(Math.abs(first.left - second.left)).toBeLessThan(1);
      }
      cleanUpHost();
    }
  });

  it.each([1280, 1512, 1920])('stays inside a window %i wide with a long description, a long model and long prices', async (width) => {
    const settings = fixtureSettingsWithCodex();
    settings.tables.find((t) => t.name === 'agents.levels.2')!.keys[0].written = `"${'A description that goes on and on '.repeat(12)}"`;
    settings.tables.find((t) => t.name === 'agents.programs.codex.models')!.keys[0].written = `"${'a-model-with-a-long-name-'.repeat(8)}"`;
    const { page, section, table } = await levelsAt(width, settings);
    const view = page.querySelector<HTMLElement>('.view-page')!;
    expect(view.scrollWidth, 'the page does not scroll sideways').toBeLessThanOrEqual(view.clientWidth);
    // Each box of the section stays within the cell it stands in.
    for (const input of section.querySelectorAll<HTMLElement>('td input, td select')) {
      const cell = input.closest('td')!.getBoundingClientRect();
      expect(input.getBoundingClientRect().right, `${input.getAttribute('aria-label')} is within its cell`).toBeLessThanOrEqual(cell.right + 0.5);
    }
    // The description is cut at the cell's edge, and is whole on the pointer's tip.
    const description = table.querySelector<HTMLInputElement>('[aria-label="agents.levels.2.desc"]')!;
    expect(description.scrollWidth).toBeGreaterThan(description.clientWidth);
    expect(getComputedStyle(description).textOverflow).toBe('ellipsis');
    expect(description.title).toBe(description.value);
    // The model's pick is no wider than the named limit.
    const limit = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--model-pick'));
    for (const pick of section.querySelectorAll<HTMLElement>('select')) {
      expect(pick.getBoundingClientRect().width).toBeLessThanOrEqual(limit + 0.5);
    }
  });

  // The table of a program the file has none of stands whole: the tag in its head line inside the head, and the pick and the
  // session limits of each level, which say they are still to be given, inside their cells. Only a browser lays the cells out.
  it('draws the table of a program the file has none of whole, its tag in its head and its boxes inside their cells', async () => {
    const { section } = await levelsAt(1280, fixtureSettingsWithUnwrittenCodex());
    const codex = section.querySelectorAll<HTMLElement>('.program-levels')[1];
    const head = codex.querySelector<HTMLElement>('.program-head')!;
    const tag = [...head.querySelectorAll<HTMLElement>('.settings-tag')].find((t) => t.textContent === 'no table in the file')!;
    expect(tag.getBoundingClientRect().width).toBeGreaterThan(0);
    expect(tag.getBoundingClientRect().right).toBeLessThanOrEqual(head.getBoundingClientRect().right + 0.5);
    const shared = [...section.querySelectorAll<HTMLInputElement>('[aria-label$=".new_session_at"]')];
    expect(shared).toHaveLength(3);
    for (const field of shared) {
      expect(field.placeholder).toBe('Continue');
      expect(field.getBoundingClientRect().width).toBeGreaterThan(0);
      expect(field.getBoundingClientRect().right).toBeLessThanOrEqual(field.closest('td')!.getBoundingClientRect().right + 0.5);
    }
    const rows = [...codex.querySelectorAll('tbody tr')];
    expect(rows).toHaveLength(3);
    for (const row of rows) {
      for (const box of [...row.querySelectorAll<HTMLElement>('select'), ...row.querySelectorAll<HTMLElement>('.session-limit')]) {
        const room = box.closest('td')!.getBoundingClientRect();
        expect(box.getBoundingClientRect().right).toBeLessThanOrEqual(room.right + 0.5);
        expect(box.getBoundingClientRect().left).toBeGreaterThanOrEqual(room.left - 0.5);
      }
      expect([...row.querySelectorAll<HTMLInputElement>('.session-limit')].map((box) => box.placeholder)).toEqual(['Model default']);
      expect([...row.querySelectorAll('select')].map((s) => s.selectedOptions[0].textContent)).toEqual(['to give', 'to give']);
    }
    expect(section.scrollWidth).toBeLessThanOrEqual(section.clientWidth);
  });

  // A program that reports cost has a dash in the price cell of each row, and the rows have the same cells in both tables:
  // no cell stands over its neighbours.
  it('gives every row of both programs’ tables five cells of the same widths, the dash of a program that reports cost one in each', async () => {
    const { section } = await levelsAt(1280);
    for (const program of section.querySelectorAll<HTMLElement>('.program-levels')) {
      const rows = [...program.querySelectorAll('tbody tr')];
      const widths = rows.map((r) => [...r.querySelectorAll('td')].map((c) => Math.round(c.getBoundingClientRect().width)));
      expect(widths.every((w) => w.length === 5)).toBe(true);
      expect(new Set(widths.map((w) => w.join(','))).size).toBe(1);
      expect(rows.every((r) => r.querySelectorAll('td')[3].rowSpan === 1)).toBe(true);
    }
    const claude = section.querySelector('.program-levels')!;
    expect([...claude.querySelectorAll('tbody tr')].map((r) => r.querySelectorAll('td')[3].textContent)).toEqual(['—', '—', '—']);
  });
});

/// Takes down what a test drew, to draw another in the same test.
function cleanUpHost() {
  root?.unmount();
  host?.remove();
  host = undefined;
  root = undefined;
}
