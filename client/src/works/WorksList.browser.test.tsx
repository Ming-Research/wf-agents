// The works list's state filters in Chromium: the trigger fits the view's line, and on pointing at it every state
// fits and works even in a narrow window.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/chart.css';
import '../styles/works.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { page as browserPage, userEvent } from 'vitest/browser';

import { Shell, Views } from '../App';
import { fixtureItems } from './fixtures';
import { NowLine } from './marks';
import { INTERFACE, SourceContext, type Source } from './source';

const source: Source = {
  ...INTERFACE,
  loadItems: async () => ({ items: [] }),
  loadProjects: async () => ({ names: [] }),
  loadEngine: async () => ({
    slots: [],
    scope: { open: [], whole: true },
    keepWarm: true,
    architectAnswers: false,
  }),
  changes: () => () => undefined,
};

const route = { view: 'works' } as const;

describe("the works list's state filters", () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(async () => {
    localStorage.clear();
    host = document.createElement('div');
    document.body.append(host);
    root = createRoot(host);
    flushSync(() =>
      root.render(
        <SourceContext.Provider value={source}>
          <Shell route={route}>
            <button className="visually-hidden" type="button">Before Works</button>
            <Views route={route} />
          </Shell>
        </SourceContext.Provider>,
      ),
    );
    await expect.poll(
      () => host.querySelector('.view-line') !== null && host.querySelector('.engine-warm') !== null,
      { interval: 5 },
    ).toBe(true);
  });

  afterEach(() => {
    root.unmount();
    host.remove();
    localStorage.clear();
  });

  const button = () => host.querySelector<HTMLButtonElement>('button[aria-label^="Merged: 0 works"]')!;

  it('keeps the zero-count button in place as the owner shows and hides the state', async () => {
    const page = host.querySelector<HTMLElement>('.page')!;
    const view = page.querySelector<HTMLElement>('.view')!;
    const line = view.querySelector<HTMLElement>('.view-line')!;
    const group = view.querySelector<HTMLElement>('.state-choices')!;
    const triggers = () => [...page.querySelectorAll<HTMLButtonElement>('button[aria-label="Filter by state"]')]
      .filter((button) => button.checkVisibility({ visibilityProperty: true, opacityProperty: true }));
    const [trigger] = triggers();
    const checkClosed = () => {
      expect.soft(getComputedStyle(group).visibility).toBe('hidden');
      expect.soft(triggers()).toHaveLength(1);
    };
    const checkLine = () => {
      const bounds = line.getBoundingClientRect();
      const height = Number.parseFloat(getComputedStyle(line).getPropertyValue('--view-line'));
      expect.soft(bounds.height).toBe(height);
      const buttonBounds = trigger?.getBoundingClientRect();
      if (buttonBounds) {
        expect.soft(buttonBounds.left).toBeGreaterThanOrEqual(bounds.left);
        expect.soft(buttonBounds.right).toBeLessThanOrEqual(bounds.right);
        expect.soft(buttonBounds.top).toBeGreaterThanOrEqual(bounds.top);
        expect.soft(buttonBounds.bottom).toBeLessThanOrEqual(bounds.bottom);
      }
    };
    expect(window.innerWidth).toBe(1280);
    checkClosed();
    checkLine();

    const { innerWidth, innerHeight } = window;
    try {
      await browserPage.viewport(320, innerHeight);
      await expect.poll(() => window.innerWidth).toBe(320);

      checkLine();
      checkClosed();
      expect(trigger?.getAttribute('aria-expanded')).toBe('false');
      await userEvent.hover(trigger!, { force: true });
      await expect.poll(() => trigger?.getAttribute('aria-expanded'), { interval: 5 }).toBe('true');
      expect(getComputedStyle(group).visibility).toBe('visible');
      checkLine();

      const narrowLine = line.getBoundingClientRect();
      const filters = [...group.querySelectorAll('button')];
      expect.soft(filters).toHaveLength(12);
      expect.soft(view.scrollWidth, 'Works view').toBe(view.clientWidth);
      const boxes = filters.map((filter) => filter.getBoundingClientRect());
      expect.soft(new Set(boxes.map(({ top }) => top)).size).toBeGreaterThan(1);
      for (const [i, filter] of filters.entries()) {
        const { left, right, top, bottom, width, height } = boxes[i];
        expect.soft(left).toBeGreaterThanOrEqual(0);
        expect.soft(right).toBeLessThanOrEqual(window.innerWidth);
        expect.soft(top).toBeGreaterThanOrEqual(Math.max(0, narrowLine.bottom));
        expect.soft(bottom).toBeLessThanOrEqual(window.innerHeight);
        const hit = document.elementFromPoint(left + width / 2, top + height / 2);
        expect.soft(!filter.disabled && filter.contains(hit), filter.title).toBe(true);
      }

      const merged = button();
      const before = merged.getBoundingClientRect().toJSON();
      const check = (pressed: string, hint: string, status: string) => {
        expect(button().getAttribute('aria-pressed')).toBe(pressed);
        expect(button().title).toBe(`Merged: 0 works, ${hint}`);
        expect(button().getAttribute('aria-label')).toBe(`Merged: 0 works, ${hint}`);
        expect(button().textContent).toContain(status);
        expect(button().getBoundingClientRect().toJSON()).toEqual(before);
      };

      check('false', 'hidden. Press to show them', 'Hidden');
      await userEvent.click(button(), { force: true });
      await expect.poll(() => button()?.getAttribute('aria-pressed')).toBe('true');
      check('true', 'shown. Press to hide them', 'Shown');
      expect(trigger?.getAttribute('aria-expanded')).toBe('true');
      expect(getComputedStyle(group).visibility).toBe('visible');
      const { left, top, width, height } = button().getBoundingClientRect();
      expect(button().contains(document.elementFromPoint(left + width / 2, top + height / 2))).toBe(true);
      await userEvent.click(button(), { force: true });
      await expect.poll(() => button()?.getAttribute('aria-pressed')).toBe('false');
      check('false', 'hidden. Press to show them', 'Hidden');

      // The hit tests above check pointer reach. Native clicks check the remaining buttons' handlers in Chromium.
      for (const [i, filter] of filters.entries()) {
        if (filter === merged) continue;
        const hint = filter.title;
        const pressed = filter.getAttribute('aria-pressed');
        expect(pressed, hint).toMatch(/^(true|false)$/);
        flushSync(() => filter.click());
        expect(filter.getAttribute('aria-pressed'), hint).toBe(pressed === 'true' ? 'false' : 'true');
        expect(filter.getBoundingClientRect().toJSON(), hint).toEqual(boxes[i].toJSON());
      }

      // Start a keyboard visit from outside the menu while the pointer rests on the view name.
      await userEvent.hover(line.querySelector<HTMLElement>('.view-name')!, { force: true });
      const beforeWorks = page.querySelector<HTMLButtonElement>('button.visually-hidden')!;
      flushSync(() => beforeWorks.focus());
      expect(trigger?.getAttribute('aria-expanded')).toBe('false');
      let focusedTrigger = false;
      trigger!.addEventListener('focus', () => {
        focusedTrigger = true;
      }, { once: true });

      const first = filters[0];
      const nextPressed = first.getAttribute('aria-pressed') === 'true' ? 'false' : 'true';
      let optionOnExit: { expanded: string | null; pressed: string | null } | undefined;
      first.addEventListener('blur', () => {
        optionOnExit = {
          expanded: trigger.getAttribute('aria-expanded'),
          pressed: first.getAttribute('aria-pressed'),
        };
      }, { once: true });

      await userEvent.keyboard('{Tab}{Tab}[Space]{Shift>}{Tab}{Tab}{/Shift}');
      expect(focusedTrigger).toBe(true);
      expect(optionOnExit).toEqual({ expanded: 'true', pressed: nextPressed });
      expect(document.activeElement).toBe(beforeWorks);
      await expect.poll(() => trigger?.getAttribute('aria-expanded')).toBe('false');
    } finally {
      await browserPage.viewport(innerWidth, innerHeight);
    }
  });
});

describe("a work's state line in a narrow column", () => {
  it('keeps the state in sight beside the mark of a work that leads the merge queue', () => {
    const { work } = fixtureItems().items.find((item) => item.work.number === 46)!;
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    try {
      flushSync(() =>
        root.render(
          <div style={{ width: 400 }}>
            <NowLine work={{ ...work, leads: true }} why={false} />
          </div>,
        ),
      );
      const words = host.querySelector<HTMLElement>('.now-words')!;
      expect(words.textContent).not.toBe('');
      expect(words.scrollWidth).toBeLessThanOrEqual(words.clientWidth);
    } finally {
      root.unmount();
      host.remove();
    }
  });
});

it('shows the queue position and then the open batch on the same work', () => {
  const { work } = fixtureItems().items.find((item) => item.work.number === 46)!;
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  try {
    flushSync(() => root.render(<NowLine work={{ ...work, mq: { kind: 'queue', before: 5 } }} />));
    expect(host.querySelector('.now-words')?.textContent).toBe('waits in mq, 5 before it');
    const mq = { kind: 'batch', phase: 'mending', number: 12 } as const;
    flushSync(() => root.render(<NowLine work={{ ...work, root: false, mq: { ...mq, works: [46] } }} />));
    expect(host.querySelector('.now-words')?.textContent).toBe('in batch 12, being mended');
  } finally {
    root.unmount();
    host.remove();
  }
});
