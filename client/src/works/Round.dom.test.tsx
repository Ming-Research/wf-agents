// @vitest-environment happy-dom
import '../dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { REOPEN_MS } from '../changes';
import {
  type Done,
  type Following,
  type Run,
  type UsageAsked,
  type UsagePage,
  USAGE_SESSIONS,
  type WorkPage,
} from '../works-api';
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
} from './fixtures';
import { runPageOf } from './pages';
import { placeSteps } from './placing';
import { type Source, SourceContext, readerOf } from './source';
import { StepTab } from './StepPanel';
import { usagePageOf } from './used';
import { WorkScreen } from './WorkView';

let unmounts: (() => void)[] = [];
afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  document.body.innerHTML = '';
  localStorage.clear();
  vi.useRealTimers();
});

/// A source answered from the fixtures, with these reads over them, which counts how often what each round's agent did
/// and each session's system prompt were read.
function sourceOf(over: Partial<Source> = {}): Source & { reads: { doing: number; system: string[] } } {
  const reads = { doing: 0, system: [] as string[] };
  return {
    reads,
    loadCopies: async () => fixtureCopies(),
    loadItems: async () => fixtureItems(),
    loadProjects: async () => fixtureProjects(),
    loadWork: async (n) => fixtureWork(n),
    loadVersion: async (n, block, number) => fixtureVersion(n, block, number),
    loadRound: async (n, run, round) => fixtureRound(n, run, round),
    loadTold: async (n, run, round) => fixtureTold(n, run, round),
    loadDoing: async (n, run, round) => {
      reads.doing += 1;
      return fixtureDoing(n, run, round);
    },
    followDoing: () => () => undefined,
    loadChanges: () => Promise.reject(new Error('not read here')),
    loadDiff: () => Promise.reject(new Error('not read here')),
    loadSystem: async (n, line, session) => {
      reads.system.push(`${line} ${session}`);
      return fixtureSystem(n, line, session);
    },
    loadHalt: async (n, call) => fixtureHalt(n, call),
    loadUsage: async (n, asked) => usagePageOf(fixtureWork(n), Date.now(), asked),
    loadTalk: async (item) => fixtureTalk(item),
    sayInTalk: () => Promise.reject(new Error('not said here')),
    act: async () => null,
    changes: () => () => undefined,
    ...over,
  };
}

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function click(element: Element | null | undefined) {
  if (!element) throw new Error('nothing to click');
  await act(async () => {
    (element as HTMLElement).click();
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

/// Draws the work as this page gives it.
function drawWork(page: WorkPage, source: Source): HTMLElement {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  // Each run is read whole from the page drawn, as the engine would give it, where the source reads none itself.
  const reading: Source = { loadRun: async (_work, run) => runPageOf(page, run), ...source };
  act(() =>
    root.render(
      <SourceContext.Provider value={reading}>
        <WorkScreen page={page} onActed={() => undefined} />
      </SourceContext.Provider>,
    ),
  );
  unmounts.push(() => act(() => root.unmount()));
  return container;
}

/// Draws the work, its item read, chooses the run of the row at this place among the runs' rows, and gives the item's
/// window, whose Step then shows it.
async function runPanel(page: WorkPage, run: number, source: Source): Promise<HTMLElement> {
  const container = drawWork(page, source);
  await settle();
  await click(container.querySelectorAll('tbody tr.step-row')[run]?.querySelector('.step-lead button'));
  return container.querySelector('aside') as HTMLElement;
}

/// The part of a run's panel of the time its cell ran of this number: the first its details, the others each time it
/// ran again.
function roundPart(panel: HTMLElement, number: number): HTMLElement {
  const parts = [...panel.querySelectorAll('section.cw-fold')].filter((p) =>
    /^(Details|Ran again)( |$)/.test(p.querySelector('.cw-fold-head')?.textContent ?? ''),
  );
  const part = parts[number - 1];
  if (!part) throw new Error(`no time ${number}`);
  return part as HTMLElement;
}

/// What a round's pair of this name holds; none where the round has no such pair.
function pair(round: HTMLElement, name: string): HTMLElement | undefined {
  const dt = [...round.querySelectorAll('dl.pairs > dt')].find((d) => d.textContent === name);
  return (dt?.nextElementSibling as HTMLElement | null) ?? undefined;
}

/// Each key and its value in a pair, as the page writes them.
const keys = (dd: HTMLElement | undefined) => [...(dd?.querySelectorAll('.keys > span') ?? [])].map((k) => k.textContent);

/// The rows of a pair's list.
const rows = (dd: HTMLElement | undefined) => [...(dd?.querySelectorAll('li.list-row') ?? [])].map((r) => r.textContent);

const button = (root: ParentNode, words: string) =>
  [...root.querySelectorAll('button')].find((b) => b.textContent?.trim() === words) as HTMLButtonElement | undefined;

describe("a round's part of a run's panel", () => {
  it('shows what it ran on, what it took and the context it ended with, by their keys', async () => {
    // The long history's plan: its first round runs in the builder's first session, which the records count as none,
    // and asks for two calls.
    const panel = await runPanel(fixtureWork(41), 0, sourceOf());
    const first = roundPart(panel, 1);
    // What it ran on is the run's, said once above its times.
    expect(pair(first, 'Ran')).toBeUndefined();
    // The records' keys, and what the page works out from them said plainly.
    expect(keys(pair(first, 'Took'))).toEqual([
      'usd_micros in dollars $0.09',
      'input_tokens 404',
      'cache_written_tokens 19,796',
      'cached_tokens 14,140',
      'output_tokens 1,500',
      'cached_tokens / (input_tokens + cache_written_tokens + cached_tokens) 41%',
    ]);
    expect(keys(pair(first, 'Context'))).toEqual(['context_tokens 34,340', 'compactions 0']);
    expect(pair(first, 'Missed')).toBeUndefined();
  });

  it('shows how a round missed its session\'s cache, and that what it took was priced from its calls', async () => {
    const page = fixtureWork(41);
    const run = page.steps.find((s) => s.kind === 'run');
    if (run?.kind !== 'run') throw new Error('no run');
    const second = run.rounds[1];
    second.missed = { read: 1_200, held: 34_340, differs: ['model'], unknown: false };
    second.estimated = true;
    const panel = await runPanel(page, 0, sourceOf());
    const round = roundPart(panel, 2);
    expect(keys(pair(round, 'Missed'))).toEqual(['first_read 1,200', 'held 34,340', 'differs model']);
    expect(keys(pair(round, 'Took')).at(-1)).toBe('priced true');
  });

  // A round's miss says why in its `differs` key: the parts that differed, that the records do not say, or none, which
  // is a fault of wf-agents.
  const why: [string, { differs: string[]; unknown: boolean }, string][] = [
    ['names what differed from the call before', { differs: ['program_tools'], unknown: false }, 'differs program_tools'],
    ['says that the records do not say why', { differs: [], unknown: true }, 'differs unknown'],
    ['says that nothing differed, a fault of wf-agents', { differs: [], unknown: false }, 'differs none'],
  ];
  for (const [title, missed, said] of why) {
    it(`a round that missed its cache ${title}`, async () => {
      const page = fixtureWork(41);
      const run = page.steps.find((s) => s.kind === 'run');
      if (run?.kind !== 'run') throw new Error('no run');
      run.rounds[1].missed = { read: 1_200, held: 34_340, ...missed };
      const panel = await runPanel(page, 0, sourceOf());
      expect(keys(pair(roundPart(panel, 2), 'Missed')).at(-1)).toBe(said);
    });
  }

  it('names its times by what they were and never by a number, and says why it ran again', async () => {
    const panel = await runPanel(fixtureWork(41), 0, sourceOf());
    const labels = [...panel.querySelectorAll('.cw-fold-head')].map((l) => l.textContent ?? '');
    expect(labels.filter((l) => l.startsWith('Details ')).length).toBe(1);
    expect(labels.filter((l) => l.startsWith('Ran again ')).length).toBe(1);
    expect(labels.some((l) => /Round \d/.test(l))).toBe(false);
    // The second time is given the results of the first one's calls; nothing filled into the session is listed.
    expect(pair(roundPart(panel, 2), 'Why')?.textContent).toBe('the results of the calls it asked for came back');
    expect(pair(roundPart(panel, 1), 'Filled')).toBeUndefined();
    // The calls the first time asked for are under it, by what they are, with no number.
    expect(rows(pair(roundPart(panel, 1), 'Back')).length).toBeGreaterThan(0);
    expect(pair(roundPart(panel, 1), 'Back')?.textContent).not.toMatch(/call \d/);
  });

  it("shows on each round the system prompt of its session, which each round is sent, read once when opened", async () => {
    const source = sourceOf();
    const panel = await runPanel(fixtureWork(41), 0, source);
    const [first, second] = [roundPart(panel, 1), roundPart(panel, 2)];
    expect(source.reads.system).toEqual([]);
    await click(button(first, 'Show system prompt'));
    await click(button(second, 'Show system prompt'));
    expect(source.reads.system).toEqual(['builder 0']);
    const text = fixtureSystem(41, 'builder', 0).text;
    expect([first, second].map((r) => r.querySelector('pre.content')?.textContent)).toEqual([text, text]);
  });

  it('follows what the agent of a round under way does as it comes, while the Step is shown, the latest two open', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const streams: { following: Following; stopped: boolean }[] = [];
    const source = sourceOf({
      followDoing: (_work, _run, _round, following) => {
        const stream = { following, stopped: false };
        streams.push(stream);
        return () => {
          stream.stopped = true;
        };
      },
    });
    // Work 42's implementation has its second round under way: it is followed from its start, and its first round,
    // which ended, is read once, whole.
    const panel = await runPanel(fixtureWork(42), 1, source);
    expect(streams).toHaveLength(1);
    expect(source.reads.doing).toBe(1);
    expect(pair(roundPart(panel, 1), 'Did')?.textContent).toBe('[]');
    expect(pair(roundPart(panel, 2), 'Doing')?.textContent).toBe('[]');
    const told: Done[] = [
      { kind: 'tool', name: 'Read', on: 'client/src/sizes.ts' },
      { kind: 'said', text: 'The width is kept under its key.' },
      { kind: 'tool', name: 'Edit', on: 'client/src/sizes.ts' },
    ];
    act(() => told.forEach((d) => streams[0].following.done(d)));
    const doing = () => pair(roundPart(panel, 2), 'Doing');
    // The latest two stand open; those before them are folded behind one line that opens them all.
    expect(rows(doing())).toEqual(['The width is kept under its key.', 'Editclient/src/sizes.ts']);
    await click(button(doing() as HTMLElement, 'Show 1 earlier'));
    expect(rows(doing())).toEqual(['Readclient/src/sizes.ts', 'The width is kept under its key.', 'Editclient/src/sizes.ts']);
    await click(button(doing() as HTMLElement, 'Hide 1 earlier'));
    // The window put away, nothing is followed; brought back, the round is followed anew from its start, passing over
    // what the list holds.
    await click(panel.querySelector('.cw-tab'));
    expect(streams[0].stopped).toBe(true);
    await click(panel.querySelector('.cw-tab'));
    expect(streams).toHaveLength(2);
    const fourth: Done = { kind: 'compacting' };
    act(() => [...told, fourth].forEach((d) => streams[1].following.done(d)));
    expect(rows(doing())).toEqual(['Editclient/src/sizes.ts', 'compact_boundary']);
    expect(button(doing() as HTMLElement, 'Show 2 earlier')).toBeDefined();
    // A stream the browser lost is followed again a few seconds later; once all was told, nothing more is followed.
    act(() => streams[1].following.lost());
    expect(streams).toHaveLength(2);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(REOPEN_MS);
    });
    expect(streams).toHaveLength(3);
    act(() => streams[2].following.end());
    await click(panel.querySelector('.cw-tab'));
    await click(panel.querySelector('.cw-tab'));
    expect(streams).toHaveLength(3);
  });

  it('says why what the agent did could not be read', async () => {
    const held: { following: Following | null } = { following: null };
    const source = sourceOf({
      followDoing: (_work, _run, _round, following) => {
        held.following = following;
        return () => undefined;
      },
    });
    const panel = await runPanel(fixtureWork(42), 1, source);
    act(() => held.following?.failed('the round kept nothing that can be read'));
    expect(pair(roundPart(panel, 2), 'Doing')?.querySelector('.failed')?.textContent).toBe(
      'It could not be read: the round kept nothing that can be read',
    );
  });
});

describe('what a work used', () => {
  it("is the Usage of the work's item window", async () => {
    const page = drawWork(fixtureWork(41), sourceOf());
    await settle();
    const window = page.querySelector('aside') as HTMLElement;
    await click(button(window, 'Usage'));
    expect(window.querySelector('[role="tab"][aria-selected="true"]')?.textContent).toBe('Usage');
    const panel = window.querySelector('.drawer-body') as HTMLElement;
    // What it took and its rounds, by the records' keys and what the page works out from them said plainly.
    const totals = [...panel.querySelectorAll('.usage-totals .keys > span > span:first-child')];
    expect(totals.map((k) => k.textContent)).toEqual([
      'usd_micros in dollars',
      'input_tokens',
      'cache_written_tokens',
      'cached_tokens',
      'output_tokens',
      'cached_tokens / (input_tokens + cache_written_tokens + cached_tokens)',
      'rounds',
      "rounds of agents' cells",
      'sent_back',
      'compactions',
      "first round's begin to last round's end",
      'under way',
    ]);
    expect([...panel.querySelectorAll('.cw-fold-head > span:nth-child(2)')].map((l) => l.textContent)).toEqual([
      'Where the time went',
      'Models',
      'Where the cost went',
      'Sessions',
      'Tools',
    ]);
    // Every model row says the level and effort its rounds recorded, by their keys.
    const models = [...panel.querySelectorAll('section.cw-fold')][1];
    expect([...models.querySelectorAll('li.list-row > span:not(.row-note)')].map((k) => k.textContent)).toEqual([
      'model claude-sonnet-5-5',
      'level 2',
      'effort high',
    ]);
    // Each gap on the line of time says its own length on pointing at it.
    const gaps = [...panel.querySelectorAll('.usage-timeline .us-gap')].map((g) => g.getAttribute('title') ?? '');
    expect(gaps.length).toBeGreaterThan(0);
    for (const gap of gaps) expect(gap).toMatch(/^Not running: from .+, to .+, for \d+[smhd]/);
  });

  // The forks of a work are listed after its totals, with their count and spend by the same keys as the rounds', where
  // it asked any, and not otherwise. One page drawn three times in a few tens of milliseconds; the data test cannot see
  // the line, which is the only place the owner reads the count of forks.
  it('lists its forks after its totals where it asked any, and no line where it asked none', async () => {
    const labels = async (forked: WorkPage['summary']['forked']) => {
      const page = fixtureWork(41);
      const forking = { ...page, summary: { ...page.summary, forked } };
      const drawn = drawWork(forking, sourceOf({ loadUsage: async (_, asked) => usagePageOf(forking, Date.now(), asked) }));
      await settle();
      const window = drawn.querySelector('aside') as HTMLElement;
      await click(button(window, 'Usage'));
      const panel = window.querySelector('.drawer-body') as HTMLElement;
      return [...panel.querySelectorAll('.usage-totals .keys > span > span:first-child')].map((k) => k.textContent);
    };
    const spent = {
      usdMicros: 300_000,
      inputTokens: 10,
      cacheWrittenTokens: 5,
      unsplitTokens: 0,
      cachedTokens: 20,
      outputTokens: 3,
      workingMs: 0,
      rounds: 2,
    };
    const without = await labels(undefined);
    expect(without).not.toContain('forks');
    expect(await labels({ ...spent, rounds: 0 })).toEqual(without);
    const withForks = await labels(spent);
    expect(withForks.slice(0, without.length)).toEqual(without);
    expect(withForks.slice(without.length)).toEqual([
      'forks',
      'usd_micros in dollars',
      'input_tokens',
      'cache_written_tokens',
      'cached_tokens',
      'output_tokens',
      'cached_tokens / (input_tokens + cache_written_tokens + cached_tokens)',
    ]);
  });

  // The engine says where the time and the context of a work that never ends begin, and the tab says the span; its
  // sessions are read ten at a time, the latest first, and the earlier a press away until the first, the fold counting
  // them all. Fails where the tab says nothing of a span shorter than the work's life, or where a press reads a page
  // twice, skips one or loses the sessions held.
  it('says the span a work that never ends is drawn over, and reads its sessions ten at a time', async () => {
    const DAY = 24 * 60 * 60 * 1000;
    const asked: UsageAsked[] = [];
    const base = usagePageOf(fixtureWork(41), Date.now());
    const loadUsage = async (_: number, a: UsageAsked = {}): Promise<UsagePage> => {
      asked.push(a);
      const below = a.before ?? 25;
      const from = Math.max(0, below - (a.count ?? USAGE_SESSIONS));
      const sessions = Array.from({ length: below - from }, (_, i) => ({
        line: 'engineer',
        number: below - 1 - i,
        why: null,
        spent: base.spent,
        context: null,
        compactions: 0,
      }));
      const recent = { ...base.recent, since: base.recent.end - 7 * DAY };
      return { ...base, recent, sessions, sessionCount: 25, earlier: from };
    };
    const drawn = drawWork(fixtureWork(41), sourceOf({ loadUsage }));
    await settle();
    const window = drawn.querySelector('aside') as HTMLElement;
    await click(button(window, 'Usage'));
    const panel = window.querySelector('.drawer-body') as HTMLElement;
    const time = [...panel.querySelectorAll('section.cw-fold')][0];
    expect(time.textContent).toContain('The latest 7 days, from ');
    const fold = [...panel.querySelectorAll('section.cw-fold')][3];
    expect(fold.querySelector('.cw-fold-count')?.textContent).toBe('25');
    const numbers = () =>
      [...fold.querySelectorAll('li.list-row > span:nth-child(2) > span:last-child')].map((n) => Number(n.textContent));
    const down = (from: number, to: number) => Array.from({ length: from - to + 1 }, (_, i) => from - i);
    expect(numbers()).toEqual(down(24, 15));
    expect(fold.textContent).toContain('Context after each round of the latest 7 days');
    await click(button(fold, 'Show 10 earlier'));
    expect(numbers()).toEqual(down(24, 5));
    await click(button(fold, 'Show 5 earlier'));
    expect(numbers()).toEqual(down(24, 0));
    expect(fold.querySelector('.cw-earlier-rows')).toBeNull();
    expect(asked).toEqual([{ count: 10 }, { before: 15, count: 10 }, { before: 5, count: 10 }]);
  });

  // The tab reads the work's usage again as a round of the work ends, and not as anything else happens to it, and the
  // sessions a press read stay held under the latest. Fails where the tab reads at every moment of the work, or drops
  // what the owner read further back.
  it('reads again as a round ends, keeping the sessions read at a press', async () => {
    const asked: UsageAsked[] = [];
    let sessionCount = 25;
    const base = usagePageOf(fixtureWork(41), Date.now());
    const loadUsage = async (_: number, a: UsageAsked = {}): Promise<UsagePage> => {
      asked.push(a);
      const below = a.before ?? sessionCount;
      const from = Math.max(0, below - (a.count ?? USAGE_SESSIONS));
      const sessions = Array.from({ length: below - from }, (_, i) => ({
        line: 'engineer',
        number: below - 1 - i,
        why: null,
        spent: base.spent,
        context: null,
        compactions: 0,
      }));
      return { ...base, sessions, sessionCount, earlier: from };
    };
    const source = sourceOf({ loadUsage });
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    const draw = (p: WorkPage) =>
      act(() =>
        root.render(
          <SourceContext.Provider value={source}>
            <WorkScreen page={p} onActed={() => undefined} />
          </SourceContext.Provider>,
        ),
      );
    unmounts.push(() => act(() => root.unmount()));
    const page = fixtureWork(41);
    draw(page);
    await settle();
    const window = container.querySelector('aside') as HTMLElement;
    await click(button(window, 'Usage'));
    const panel = window.querySelector('.drawer-body') as HTMLElement;
    const fold = () => [...panel.querySelectorAll('section.cw-fold')][3];
    const numbers = () =>
      [...fold().querySelectorAll('li.list-row > span:nth-child(2) > span:last-child')].map((n) => Number(n.textContent));
    const down = (from: number, to: number) => Array.from({ length: from - to + 1 }, (_, i) => from - i);
    await click(button(fold(), 'Show 10 earlier'));
    expect(numbers()).toEqual(down(24, 5));
    // Something happens to the work that ends no round: nothing is read.
    draw({ ...page, summary: { ...page.summary, last: (page.summary.last ?? 0) + 1000 } });
    await settle();
    expect(asked).toHaveLength(2);
    // A round ends, and began a new session: the latest are read again, as many as are held, and the earliest held stay.
    sessionCount = 26;
    const spent = { ...page.summary.spent, rounds: page.summary.spent.rounds + 1 };
    draw({ ...page, summary: { ...page.summary, spent } });
    await settle();
    expect(asked.at(-1)).toEqual({ count: 20 });
    expect(numbers()).toEqual(down(25, 5));
    expect(button(fold(), 'Show 5 earlier')).toBeDefined();
  });
});

describe("a run's Step", () => {
  // The Step reads the run it shows whole from the engine, once for a run that ended, and draws the sessions and the
  // versions that read gives, not what the work's page holds of the run. Fails where the Step draws the run from the
  // work's page, or reads it again for nothing.
  it('draws the run it shows as the engine gives it whole', async () => {
    const page = fixtureWork(41);
    const asked: number[] = [];
    const loadRun = async (_work: number, run: number) => {
      asked.push(run);
      const whole = runPageOf(page, run);
      const session = { kind: 'session' as const, at: 999, time: whole.run.time, line: 'line-of-the-engine', why: { kind: 'owner' as const } };
      return { ...whole, sessions: [session] };
    };
    const panel = await runPanel(page, 0, sourceOf({ loadRun }));
    // Each run shown is read once: the run the window showed before the row was chosen, if any, and the one chosen.
    expect(asked.length).toBeGreaterThan(0);
    expect(new Set(asked).size).toBe(asked.length);
    expect(panel.querySelector('.drawer-body')?.textContent).toContain('line-of-the-engine');
  });

  /// Draws the work as this page gives it, chooses the run of the row at this place, and gives the item's window, the
  /// way to draw the work again as another page gives it, and the runs read whole, each from the page drawn last.
  async function stepOf(page: WorkPage, row: number) {
    const reads: number[] = [];
    let current = page;
    const loadRun = async (_work: number, run: number) => {
      reads.push(run);
      return runPageOf(current, run);
    };
    const source = sourceOf({ loadRun });
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    const draw = (p: WorkPage) => {
      current = p;
      act(() =>
        root.render(
          <SourceContext.Provider value={source}>
            <WorkScreen page={p} onActed={() => undefined} />
          </SourceContext.Provider>,
        ),
      );
    };
    unmounts.push(() => act(() => root.unmount()));
    draw(page);
    await settle();
    await click(container.querySelectorAll('tbody tr.step-row')[row]?.querySelector('.step-lead button'));
    return { panel: container.querySelector('aside') as HTMLElement, draw, reads };
  }

  /// Whether a run can change no more: it ended, every round of it ended, and every call of it has its result.
  const settled = (run: Run) =>
    run.end !== null && run.rounds.every((r) => r.ended !== null) && run.halts.every((h) => h.done !== null);

  // A run abandoned while its round was under way is read again as the work is read again, until that round ends with
  // what it took: the Step then draws the round ended. Fails where the Step stops reading a run once it has an end.
  it('reads an abandoned run again until its round under way ends', async () => {
    const page: WorkPage = structuredClone(fixtureWork(42));
    const run = page.steps[2];
    if (run.kind !== 'run' || run.rounds[1]?.ended !== null) throw new Error('step 2 is no run with its second round under way');
    run.end = { kind: 'abandoned', at: 99, time: run.rounds[1].began + 30_000 };
    const { panel, draw, reads } = await stepOf(page, 1);
    // The second time it ran says when, and that it is under way.
    const when = () => roundPart(panel, 2).querySelector('.cw-fold-note')?.textContent ?? '';
    expect(when()).toContain('under way');
    const ended: WorkPage = structuredClone(page);
    const again = ended.steps[2];
    if (again.kind !== 'run') throw new Error('step 2 is no run');
    again.rounds[1].ended = again.rounds[1].began + 60_000;
    draw(ended);
    await settle();
    expect(reads.filter((r) => r === run.run)).toHaveLength(2);
    expect(when()).not.toContain('under way');
    // Settled now, it is read no more as the work is read again.
    draw(structuredClone(ended));
    await settle();
    expect(reads.filter((r) => r === run.run)).toHaveLength(2);
  });

  // A run that ended, every round and call of it ended, is read once, and not again as the work is read again. Fails
  // where the Step reads a run that cannot change at every change of the work.
  it('reads a run that can change no more once', async () => {
    const page = fixtureWork(41);
    const { draw, reads } = await stepOf(page, 0);
    const shown = page.steps.find((s) => s.kind === 'run' && s.run === reads.at(-1));
    if (shown?.kind !== 'run' || !settled(shown)) throw new Error('the first row is no run that ended');
    const before = reads.length;
    draw(structuredClone(page));
    await settle();
    expect(reads).toHaveLength(before);
  });

  // The Step reads the run only while it is shown: none while it is folded, one as it is shown, and one more as it is
  // shown again after the work was read meanwhile, for a run that may still change. Fails where a window folded or not
  // in front reads the run at every change of the work.
  it('reads the run only while the Step is shown', async () => {
    const page = fixtureWork(42);
    const row = placeSteps(page).find((r) => r.step.kind === 'run' && r.step.run === (page.steps[2] as Run).run);
    if (row === undefined) throw new Error('step 2 has no row');
    const reads: number[] = [];
    const reader = {
      ...readerOf(sourceOf(), 42),
      run: async (run: number) => {
        reads.push(run);
        return runPageOf(page, run);
      },
    };
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    unmounts.push(() => act(() => root.unmount()));
    const draw = (p: WorkPage, shown: boolean) =>
      act(() => root.render(<StepTab page={p} row={row} reader={reader} shown={shown} />));
    draw(page, false);
    await settle();
    expect(reads).toHaveLength(0);
    draw(page, true);
    await settle();
    expect(reads).toHaveLength(1);
    draw(page, false);
    const later = structuredClone(page);
    draw(later, false);
    await settle();
    expect(reads).toHaveLength(1);
    draw(later, true);
    await settle();
    expect(reads).toHaveLength(2);
  });

  // A run asked for by its number, such as one the run guard abandoned, is read by that number and drawn though the
  // part of the work's history read holds no row of it, and what it handed in says why the engine abandoned it. Fails
  // where the Step shows a run only through a row, or leaves out why the run was abandoned.
  it('draws a run asked for by its number with no row of it read, and says why it was abandoned', async () => {
    const whole: WorkPage = structuredClone(fixtureWork(42));
    const asked = whole.steps[2];
    if (asked.kind !== 'run') throw new Error('step 2 is no run');
    const why = 'The run guard stopped the run\'s round twice.';
    asked.end = { kind: 'abandoned', at: 99, time: asked.rounds[0].began + 30_000, why };
    const page: WorkPage = { ...structuredClone(whole), steps: whole.steps.filter((s) => s !== asked) };
    const reads: number[] = [];
    const reader = {
      ...readerOf(sourceOf(), 42),
      run: async (run: number) => {
        reads.push(run);
        return runPageOf(whole, run);
      },
    };
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    unmounts.push(() => act(() => root.unmount()));
    act(() => root.render(<StepTab page={page} row={undefined} run={asked.run} reader={reader} shown />));
    await settle();
    expect(reads).toEqual([asked.run]);
    expect(container.textContent).not.toContain('Nothing has run yet');
    expect(roundPart(container, 1)).toBeDefined();
    const handedIn = [...container.querySelectorAll('section.cw-fold')].find(
      (p) => p.querySelector('.cw-fold-head')?.textContent?.startsWith('Handed in'),
    );
    expect(handedIn?.textContent).toContain(`it wrote nothing. ${why}`);
  });
});
