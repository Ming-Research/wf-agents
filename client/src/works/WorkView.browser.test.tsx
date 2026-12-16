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
import type { Actor, Changed, HaltRow, Now, Outage, StateOf } from '../works-api';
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
  it('updates the visible shared wait through the item cursor when the retry is answered', async () => {
    const page = structuredClone(fixtureWork(41));
    const outage: Outage = {
      service: 'agents', failure: 'cannotRun', why: 'The command line failed to start',
      work: 2, run: 1, round: 1, since: 1000, checked: null, until: { kind: 'checked', at: 31000 },
      holds: true, mayMove: false, unchecked: false,
    };
    const wait = (outage: Outage): Now => ({ kind: 'waits', at: 'plan', on: [{ kind: 'agents', outage }] });
    const failed = {
      ...page.summary, state: 'owner' as const, now: wait(outage), paused: null,
      bar: 'o'.repeat(96), waits: [],
    };
    const retry = {
      ...failed, state: 'waiting' as const, now: wait({ ...outage, first: 2,
        until: { kind: 'well', at: 31000 }, effective: { failure: 'cannotRun', since: 31000, recovering: true },
      }), bar: 'o'.repeat(72) + 'u'.repeat(24),
    };
    const slot = {
      ...retry, now: { kind: 'waits', at: 'plan', on: [{ kind: 'slot' }] } satisfies Now,
      bar: 'o'.repeat(64) + 'u'.repeat(24) + 's'.repeat(8),
    };
    const items = fixtureItems();
    const selected = items.items.find((item) => item.number === page.summary.item);
    if (selected === undefined) throw new Error('the fixture has no selected item');
    const listeners = new Set<(changed: Changed) => void>();
    const cursors: (string | undefined)[] = [];
    let current = failed as typeof page.summary;
    let cursor = 'boot.1';
    const replay: Source = {
      ...source,
      loadItems: async (since) => {
        cursors.push(since);
        return { ...items, items: [{ ...selected, work: current }], full: since === undefined, cursor, againAfterMs: null };
      },
      changes: (changed) => {
        listeners.add(changed);
        return () => { listeners.delete(changed); };
      },
    };
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    unmount = () => flushSync(() => root.unmount());
    root.render(
      <div className="page">
        <div className="view">
          <SourceContext.Provider value={replay}>
            <WorkScreen page={page} onActed={() => undefined} />
          </SourceContext.Provider>
        </div>
      </div>,
    );
    const line = () => host.querySelectorAll('.cw-item > .status-line > .status-word')[1]?.textContent;
    const tip = (kind: string) => host.querySelector(`.cw-track .us-${kind}`)?.getAttribute('title');
    const advance = (to: typeof page.summary, next: string) => {
      current = to;
      cursor = next;
      listeners.forEach((changed) => changed({ works: [], items: true, copies: false, accounts: false, observations: false }));
    };
    const soon = { interval: 5 };
    await expect.poll(line, soon).toContain('Waiting for the owner');
    await expect.poll(() => cursors.includes('boot.1'), soon).toBe(true);
    advance(retry, 'boot.2');
    await expect.poll(line, soon).toContain("Waiting for a reply to W2's retry");
    expect(tip('unavailable')).toContain("Waiting for the agents' service to respond, including the first retry");
    const reads = cursors.length;
    advance(slot, 'boot.3');
    await expect.poll(line, soon).toContain('Waiting for a slot');
    expect(tip('slot')).toContain('Waiting for a slot');
    expect(cursors.slice(reads)).toEqual(['boot.2']);
  });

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
    await expect.poll(() => host.querySelector('.cw-track .us-owner')?.getAttribute('title') ?? '').toContain('Waiting for the owner');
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

describe("the people named in a work's page", () => {
  it('names the recorded pauser in its state and history line', async () => {
    await browserPage.viewport(1280, 600);
    const page = structuredClone(fixtureWork(50));
    const stopped = { kind: 'paused', ran: true, at: 'implement', by: 'owner', why: null } as const;
    page.summary.paused = 'owner';
    page.summary.waits = [];
    const last = page.steps.at(-1);
    if (last === undefined) throw new Error('the work has no history step');
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    unmount = () => flushSync(() => root.unmount());
    const cases: [Actor | null, string, StateOf, Now, string][] = [
      [{ Session: 'reviewer' }, 'the session reviewer', 'paused', stopped, 'Paused'],
      [
        { Architect: { project: 'wf-agents', work: 1, run: 2, call: 3 } },
        'the architect of wf-agents',
        'notStarted',
        { ...stopped, ran: false },
        'Not started',
      ],
      [
        null,
        'someone who was not kept',
        'running',
        { kind: 'round', cell: 'implement', run: 1, round: 1, since: last.time },
        'Running',
      ],
    ];
    const titles: (string | null | undefined)[] = [];
    for (const [actor, who, state, now, status] of cases) {
      const paused = structuredClone(page);
      Object.assign(paused.summary, { pausedBy: actor, now, state });
      paused.steps.push({ kind: 'paused', at: last.at + 1, time: last.time + 1000, by: 'owner', why: null, actor });
      const items = fixtureItems();
      items.items = items.items.map((item) =>
        item.work.number === paused.summary.number ? { ...item, work: paused.summary } : item,
      );
      flushSync(() =>
        root.render(
          <div className="page">
            <div className="view">
              <SourceContext.Provider value={{ ...source, loadItems: async () => items }}>
                <WorkScreen key={who} page={paused} onActed={() => undefined} />
              </SourceContext.Provider>
            </div>
          </div>,
        ),
      );
      const title = () => host.querySelectorAll('.cw-item > .status-line > .status-word')[1]?.textContent;
      // The window draws its title once the items are read, a turn after the first drawing: a poll every 5 ms, in place of
      // vitest's 50 ms, keeps the three cases from costing a wait of 50 ms each.
      await expect.poll(title, { interval: 5 }).toContain(status);
      titles.push(title());
      expect(host.querySelector('.divider-row:last-child')?.getAttribute('title')).toContain(`paused by ${who}`);
    }
    expect(titles).toEqual([
      'Paused by the session reviewer',
      'Not started · Paused by the architect of wf-agents',
      'Running · Paused by someone who was not kept',
    ]);
  });

  it('names the person who answered a question in the history mark, or says the maker was not kept', async () => {
    await browserPage.viewport(1280, 600);
    const page = manyRuns(6, Date.now());
    const runs = page.steps.filter((step) => step.kind === 'run');
    const calls = runs.filter((run) => run.kind === 'run' && run.halts.length > 0);
    const [unknown, session] = calls;
    if (unknown?.kind !== 'run' || session?.kind !== 'run') throw new Error('the history has no calls to name');
    const first = unknown.halts[0];
    const second = session.halts[0];
    if (first === undefined || second === undefined) throw new Error('a call is missing');
    first.what = { kind: 'question', who: 'owner', question: 'First answer' };
    Object.assign(first, { actor: null });
    second.what = { kind: 'question', who: 'owner', question: 'Second answer' };
    Object.assign(second, { actor: { Session: 'reviewer' } });
    const next = runs.find(
      (run) => run.kind === 'run' && run.because.some((cause) => cause.kind === 'results' && cause.halts.includes(second.halt)),
    );
    if (next?.kind !== 'run') throw new Error('no run uses the question result');
    const results = next.because.find((cause) => cause.kind === 'results' && cause.halts.includes(second.halt));
    if (results?.kind !== 'results') throw new Error('the run has no question result');
    results.halts.push(first.halt);
    next.because = [results];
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
    await expect.poll(() => host.querySelector('svg[aria-label="the session reviewer"]')).not.toBeNull();
    expect(host.querySelector('svg[aria-label="someone who was not kept"]')).not.toBeNull();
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

  it('distinguishes a pending run limit from a release and names its recorded maker', async () => {
    const page = runPageOf(fixtureWork(41), 1);
    const round = page.run.rounds[0]!;
    round.back = { kind: 'asked', asks: [] };
    const pending: HaltRow = {
      halt: 101, what: { kind: 'atLimit', limit: { of: 'returns', sentBack: 2 } },
      made: round.began, done: null, chars: null, size: null, time: null,
    };
    const done = { ...pending, done: round.began + 1, chars: 5 };
    page.run.halts = [
      pending,
      { ...done, halt: 102, actor: { Session: 'reviewer' } },
      { ...done, halt: 103, actor: { Architect: { project: 'trial', work: 1, run: 2, call: 3 } } },
      { ...done, halt: 104 },
    ];
    const host = drawRun(page.run.run, { loadRun: async () => page });
    await expect.poll(() => host.querySelectorAll('aside .round dd li').length).toBeGreaterThanOrEqual(4);
    for (const words of [
      'waiting to go on past its limit',
      'let on by the session reviewer',
      'let on by the architect of trial',
      'let on by someone who was not kept',
    ]) {
      expect(host.querySelector('aside')?.textContent).toContain(words);
    }
  });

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
