// A work's page opened on the address of one of its rounds, in a real browser (Chromium), whose layout and scrolling are
// its own: the round the address names is brought into view in the item's window, which scrolls to it, and the page
// itself does not move, as it would if the window were scrolled to the round while it was still out of the page's view.
// The browser is made short, so that the round lies below what the window shows until the window is scrolled to it; and
// the round is judged against the browser's own view as well as the window's, so that a window left out of the page fails.
// A work's history where its item was ended as merged outside the engine draws the end as the line between runs that a
// cancel is drawn as, a row half as high as a run's, with the dashed line across it, which only a browser's layout
// shows. Where the work holds no result of a call and no content of what a sent-back return handed in, the Step says so
// where the owner reads it, not an empty text. A work's history read a part at a time: the row of the runs before those
// drawn says on pointing at it what a press reads, is reached by the keys with its focus shown in the accent's outline,
// and reads the part before at a press, the rows in view left where they stood; and the chart still follows new rows at
// its end. Where rows stand on the screen and which control shows its focus only a browser's layout and focus tell.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/chart.css';
import '../styles/graph.css';
import '../styles/works.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { page as browserPage, userEvent } from 'vitest/browser';

import { CHOICE_KEYS } from '../kept';
import type { Changed } from '../works-api';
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
import { latestPartOf, partOf, runPageOf } from './pages';
import { type Source, SourceContext } from './source';
import { EARLIER_RUNS_WORDS } from './words';
import { WorkScreen, WorkView } from './WorkView';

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

let unmount: (() => void) | undefined;
afterEach(async () => {
  await browserPage.viewport(1280, 800);
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
});

describe("a work's time bar", () => {
  it('draws the wait after the last round when its item opens', async () => {
    const page = structuredClone(fixtureWork(41));
    page.summary.bar = 'm'.repeat(96);
    const waiting: Source = {
      ...source,
      loadItems: async (_since?: string, bar?: number) => {
        const items = structuredClone(fixtureItems());
        const selected = items.items.find((item) => item.number === page.summary.item);
        if (selected === undefined) throw new Error('the fixture has no selected item');
        selected.work.bar = bar === selected.number ? 'm'.repeat(48) + 'o'.repeat(48) : page.summary.bar;
        return items;
      },
    };
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    unmount = () => flushSync(() => root.unmount());
    root.render(
      <SourceContext.Provider value={waiting}>
        <WorkScreen page={page} onActed={() => undefined} />
      </SourceContext.Provider>,
    );
    await expect.poll(() => host.querySelector('.cw-track .us-owner')?.getAttribute('title') ?? '').toContain('Waiting for you');
  });
});

describe("a work's page opened on a round's address", () => {
  it("scrolls the item's window to the round, in view, and leaves the page where it was", async () => {
    await browserPage.viewport(1280, 360);
    // The owner had put the window away: the address brings it out, or the round could not be seen.
    localStorage.setItem(CHOICE_KEYS.workWindow, 'in');
    const page = fixtureWork(41);
    const run = page.steps.find((s) => s.kind === 'run');
    if (run?.kind !== 'run' || run.rounds.length < 2) throw new Error('the first run did not run twice');
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    flushSync(() =>
      root.render(
        // In the page's own frame, which is as high as the browser and gives each view what is left of it: only so is
        // the window bound in height and scrolls.
        <div className="page">
          <div className="view">
            <SourceContext.Provider value={source}>
              <WorkScreen page={page} onActed={() => undefined} run={run.run} round={run.rounds[1].number} />
            </SourceContext.Provider>
          </div>
        </div>,
      ),
    );
    unmount = () => flushSync(() => root.unmount());
    await expect.poll(() => host.querySelector('section.cw-fold-chosen')).not.toBeNull();
    const lit = host.querySelector('section.cw-fold-chosen') as HTMLElement;
    // The window's scrolling part: the item's panel is as high as the window and its part scrolls.
    const inner = lit.closest('.cw-inner') as HTMLElement;
    // The window has scrolled, and the section's middle lies in the part of it that is seen, inside the browser's view.
    // What the measure holds is told as it is when the test fails.
    const measure = () => {
      const seen = inner.getBoundingClientRect();
      const at = lit.getBoundingClientRect();
      const middle = (at.top + at.bottom) / 2;
      return JSON.stringify({
        tall: inner.scrollHeight > inner.clientHeight,
        scrolled: inner.scrollTop > 0,
        centred: middle >= seen.top && middle <= seen.bottom,
        across: at.left >= Math.max(seen.left, 0) && at.right <= Math.min(seen.right, window.innerWidth),
        window: [seen.top, seen.bottom, seen.left, seen.right],
        section: [at.top, at.bottom, at.left, at.right],
        browser: [window.innerWidth, window.innerHeight],
      });
    };
    await expect.poll(measure).toMatch(/^\{"tall":true,"scrolled":true,"centred":true,"across":true,/);
    // Nothing else has been scrolled to it: not the page's frame nor the view over which the window floats (both are
    // hidden, which a section can still scroll) nor the document.
    for (const outer of [host.querySelector('.page'), host.querySelector('.view-body'), document.scrollingElement]) {
      expect(outer?.scrollTop).toBe(0);
      expect(outer?.scrollLeft).toBe(0);
    }
    expect(window.scrollX).toBe(0);
    expect(window.scrollY).toBe(0);
  });
});

describe("a work's history where its item was ended as merged outside the engine", () => {
  it('draws the end as a line half as high as a run, a dashed line across the cells, saying so at the right', async () => {
    const page = structuredClone(fixtureWork(41));
    const last = page.steps[page.steps.length - 1];
    page.steps.push({ kind: 'mergedOutside', at: last.at + 1, time: last.time + 1000, why: 'Done in a session.' });
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    flushSync(() =>
      root.render(
        <div className="page">
          <div className="view">
            <SourceContext.Provider value={source}>
              <WorkScreen page={page} onActed={() => undefined} />
            </SourceContext.Provider>
          </div>
        </div>,
      ),
    );
    unmount = () => flushSync(() => root.unmount());
    await expect.poll(() => host.querySelector('tbody tr.divider-row')).not.toBeNull();
    const divider = host.querySelector('tbody tr.divider-row') as HTMLElement;
    const run = host.querySelector('tbody tr.step-row') as HTMLElement;
    expect(divider.querySelector('.divider-words')?.textContent).toBe('merged outside');
    // Half the height of a run's row, drawn by the stylesheet, which a line between runs of any kind takes alike.
    const heights = { line: divider.getBoundingClientRect().height, run: run.getBoundingClientRect().height };
    expect(heights.line, JSON.stringify(heights)).toBeGreaterThan(0);
    expect(heights.line, JSON.stringify(heights)).toBeLessThan(heights.run * 0.75);
    expect(getComputedStyle(divider.querySelector('.divider-line') as HTMLElement).backgroundImage).toContain(
      'gradient',
    );
  });
});

describe("the Step of a work's item window, where the work holds nothing of what it is asked for", () => {
  /// The work's page with its run of this number chosen, drawn in the page's own frame over this source.
  function drawRun(run: number, over: Partial<Source>): HTMLElement {
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    flushSync(() =>
      root.render(
        <div className="page">
          <div className="view">
            <SourceContext.Provider value={{ ...source, ...over }}>
              <WorkScreen page={fixtureWork(41)} onActed={() => undefined} run={run} />
            </SourceContext.Provider>
          </div>
        </div>,
      ),
    );
    unmount = () => flushSync(() => root.unmount());
    return host;
  }

  /// Presses the first button of the Step with these words, once it is drawn.
  async function press(host: HTMLElement, words: string, where = 'aside button') {
    const opener = () =>
      [...host.querySelectorAll<HTMLButtonElement>(where)].find((b) => b.textContent?.trim() === words);
    await expect.poll(opener).toBeDefined();
    flushSync(() => opener()?.click());
  }

  /// What the innermost element that says these words is seen as: it has a size, is not hidden by the style, and lies
  /// inside the browser across.
  const said = (host: HTMLElement, words: string) => {
    const line = [...host.querySelectorAll<HTMLElement>('aside *')].find(
      (e) => e.children.length === 0 && e.textContent?.includes(words),
    );
    if (line === undefined) return null;
    const at = line.getBoundingClientRect();
    return (
      at.width > 0 &&
      at.height > 0 &&
      line.checkVisibility({ checkVisibilityCSS: true }) &&
      at.left >= 0 &&
      at.right <= window.innerWidth
    );
  };

  it('says the work shows no result where a call that has ended is read with none, and the words are seen', async () => {
    const host = drawRun(3, { loadHalt: async (n, call) => ({ ...fixtureHalt(n, call), result: null }) });
    await press(host, 'Show result');
    await expect.poll(() => said(host, 'The work shows no result of halt')).toBe(true);
    expect(host.querySelector('aside pre.content')).toBeNull();
  });

  it('says the work shows no content where a sent-back return is read with none, and the words are seen', async () => {
    const host = drawRun(2, { loadRound: async (n, run, round) => ({ ...fixtureRound(n, run, round), handed: [] }) });
    // The openers under Back are those of what the round handed in, which was sent back.
    await press(host, 'Show content', 'aside dd ul button');
    await expect.poll(() => said(host, 'The work shows no content of what the round handed in')).toBe(true);
  });
});

/// The colour the browser draws a token in, as it gives a colour.
function drawnIn(token: string): string {
  const probe = document.createElement('span');
  probe.style.color = `var(${token})`;
  document.body.append(probe);
  const colour = getComputedStyle(probe).color;
  probe.remove();
  return colour;
}

/// Lets the browser lay out and paint what was asked, and tell of the scrolling it did.
const frames = async (n = 2) => {
  for (let i = 0; i < n; i += 1) await new Promise((resolve) => requestAnimationFrame(() => resolve(null)));
};

describe("a work's history read a part at a time", () => {
  /// How often a poll of these tests looks again: what it waits for is read from the stand-in in a few milliseconds, and
  /// a poll's own interval of 50 would add most of a test's time.
  const SOON = { interval: 5 };

  /// Draws the work's page of a work of a few runs more than a part holds, as the view reads it a part at a time, the
  /// stream of changes telling every part that listens; gives the page drawn, its chart's frame, its row of earlier
  /// runs, its runs' rows, how many runs the work has, and how to have the work go on a run and say so.
  async function drawn() {
    await browserPage.viewport(1280, 600);
    const start = Date.now();
    const whole = { page: manyRuns(52, start) };
    const listening = new Set<(c: Changed) => void>();
    const read = { latest: 0 };
    const parts: Source = {
      ...source,
      loadWork: async () => {
        read.latest += 1;
        return latestPartOf(whole.page);
      },
      loadSteps: async (_work, before) => partOf(whole.page, before),
      loadRun: async (_work, run) => runPageOf(whole.page, run),
      changes: (onChanged) => {
        listening.add(onChanged);
        return () => listening.delete(onChanged);
      },
    };
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    flushSync(() =>
      root.render(
        <div className="page">
          <div className="view">
            <SourceContext.Provider value={parts}>
              <WorkView work={900} />
            </SourceContext.Provider>
          </div>
        </div>,
      ),
    );
    unmount = () => flushSync(() => root.unmount());
    const row = () => host.querySelector<HTMLButtonElement>('tr.earlier-row button');
    await expect.poll(row, SOON).not.toBeNull();
    // The same work one run on, its runs before alike, and the stream saying it changed.
    const goOn = () => {
      whole.page = manyRuns(53, start + 30 * 60_000);
      const c: Changed = { works: [900], items: false, copies: false, accounts: false, observations: false };
      listening.forEach((l) => l(c));
    };
    return {
      host,
      frame: host.querySelector('.frame') as HTMLElement,
      row,
      steps: () => [...host.querySelectorAll<HTMLElement>('tbody tr.step-row')],
      all: whole.page.steps.filter((s) => s.kind === 'run').length,
      read,
      goOn,
    };
  }

  it('reads the runs before those drawn at a press of their row by the keys, leaving the rows in view where they stood', async () => {
    const { host, frame, row, steps, all } = await drawn();
    // The chart opens at its end; the owner goes to its top, where the row is.
    expect(frame.scrollHeight).toBeGreaterThan(frame.clientHeight);
    frame.scrollTop = 0;
    await frames(1);
    const button = row() as HTMLButtonElement;
    // Pointed at, it says what a press reads, in the catalogue's words.
    expect(button.title).toBe(EARLIER_RUNS_WORDS.press(all - 50));
    // Reached by the keys, from what takes the keys before it, it shows its focus in the accent's outline.
    const keyed = [...host.querySelectorAll<HTMLElement>('button, a[href], input, [tabindex]')].filter(
      (e) => e.tabIndex >= 0 && !(e as HTMLButtonElement).disabled,
    );
    keyed[keyed.indexOf(button) - 1].focus();
    await userEvent.keyboard('{Tab}');
    expect(document.activeElement).toBe(button);
    expect(button.matches(':focus-visible')).toBe(true);
    const outline = getComputedStyle(button);
    expect([outline.outlineStyle, outline.outlineColor]).toEqual(['solid', drawnIn('--accent')]);
    expect(parseFloat(outline.outlineWidth)).toBeGreaterThan(0);
    // The oldest run drawn, where it stands on the screen.
    const oldest = steps()[0];
    const stood = oldest.getBoundingClientRect().top;
    await userEvent.keyboard('{Enter}');
    await expect.poll(() => steps().length, SOON).toBe(all);
    expect(oldest.isConnected).toBe(true);
    expect(Math.abs(oldest.getBoundingClientRect().top - stood), 'the oldest run read before stays where it stood').toBeLessThanOrEqual(1);
    expect(frame.scrollTop).toBeGreaterThan(0);
  });

  it('follows a run that comes while the chart stands at its end', async () => {
    const { frame, steps, read, goOn } = await drawn();
    await expect.poll(() => steps().length, SOON).toBe(50);
    expect(frame.scrollTop + frame.clientHeight).toBeGreaterThanOrEqual(frame.scrollHeight - 4);
    const reads = read.latest;
    const last = () => steps().at(-1)?.querySelector('th')?.dataset.key;
    const was = last();
    goOn();
    // The latest part is read again, and its new run drawn last and followed.
    await expect.poll(() => read.latest, SOON).toBe(reads + 1);
    await expect.poll(last, SOON).not.toBe(was);
    await frames(1);
    expect(frame.scrollTop + frame.clientHeight).toBeGreaterThanOrEqual(frame.scrollHeight - 4);
  });
});
