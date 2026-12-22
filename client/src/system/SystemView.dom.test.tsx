// @vitest-environment happy-dom
import '../dom-setup';

import { act, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { keyed } from '../testing';
import type { Changed, Engine, Item, Items, Outage, Wait } from '../works-api';
import { waitingCount } from '../works/waiting';
import { READ_ALL_TIME_AGAIN, fullTime, STANDING_WORDS, STATE, waitCount, waitCounted } from '../works/words';
import { fixtureCopies, fixtureItems, fixtureWork } from '../works/fixtures';
import { type Source, SourceContext } from '../works/source';
import type { Spent } from '../works-api';
import { FIXTURES, type ProjectSpent, type SystemSource, SystemSourceContext } from './api';
import { fixtureAccounts, fixtureModels, fixtureSettings, fixtureSystem, fixtureUnderWay, withWhole } from './fixtures';
import { standingOf, weekStarts } from './standing';
import { SPAN_EVERY_MS } from './paced';
import { SystemView } from './SystemView';

let unmounts: (() => void)[] = [];
afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  document.body.innerHTML = '';
  window.location.hash = '';
});

/// The works' fixtures with an engine, and the system's, each read counted; the parts that listen are told of a change
/// when the test says.
function sources(
  engine: Engine = {
    slots: [{ project: 'wf', slots: 2, taken: 1 }],
    scope: { open: [], whole: true },
    keepWarm: true,
    architectAnswers: false,
  },
) {
  const listening = new Set<{ onChanged: (c: Changed) => void; onOpened: () => void }>();
  const asked: number[][] = [];
  const goingRead = { count: 0 };
  const works: Source = {
    loadCopies: async () => fixtureCopies(),
    loadItems: async () => fixtureItems(),
    loadProjects: async () => ({ names: [] }),
    loadWork: async (n) => fixtureWork(n),
    loadVersion: async () => {
      throw new Error('not read here');
    },
    loadRound: async () => {
      throw new Error('not read here');
    },
    loadTold: async () => {
      throw new Error('not read here');
    },
    loadDoing: async () => {
      throw new Error('not read here');
    },
    followDoing: () => () => undefined,
    loadChanges: async () => {
      throw new Error('not read here');
    },
    loadDiff: async () => {
      throw new Error('not read here');
    },
    loadSystem: async () => {
      throw new Error('not read here');
    },
    loadHalt: async () => {
      throw new Error('not read here');
    },
    loadTalk: async () => {
      throw new Error('not read here');
    },
    sayInTalk: async () => {
      throw new Error('not said here');
    },
    act: async () => null,
    loadEngine: async () => engine,
    changes: (onChanged, onOpened) => {
      const l = { onChanged, onOpened };
      listening.add(l);
      return () => listening.delete(l);
    },
  };
  const system: SystemSource = {
    loadSystem: async (weeks) => {
      asked.push(weeks);
      return fixtureSystem(weeks);
    },
    loadUnderWay: async () => {
      goingRead.count += 1;
      return fixtureUnderWay();
    },
    loadWorksSpent: async () => null,
    loadSettings: async () => fixtureSettings(),
    saveSettings: async () => ({ said: '', committed: false }),
    restart: async () => undefined,
    loadAccounts: async () => fixtureAccounts(),
    account: async () => ({ atLimit: false, resets: null, notLetGo: null }),
    look: async () => ({ looking: [] }),
    askModels: async (program) => fixtureModels(program),
  };
  return {
    works,
    system,
    asked,
    goingRead,
    changed: (c: Changed) => listening.forEach((l) => l.onChanged(c)),
    opened: () => listening.forEach((l) => l.onOpened()),
  };
}

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

function draw(element: ReactNode, s: ReturnType<typeof sources>) {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  const render = (e: ReactNode) =>
    act(() =>
      root.render(
        <SourceContext.Provider value={s.works}>
          <SystemSourceContext.Provider value={s.system}>{e}</SystemSourceContext.Provider>
        </SourceContext.Provider>,
      ),
    );
  render(element);
  unmounts.push(() => act(() => root.unmount()));
  return { container, render };
}

/// The columns of what a round's calls have come to so far.
const CALLS = ['Context', 'Added', 'Per call', 'Per 1k characters', 'Cost'];

const texts = (root: ParentNode, selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.trim() ?? '');

/// The table under a heading of the view.
function tableUnder(root: ParentNode, heading: string): HTMLElement {
  const head = [...root.querySelectorAll('h4')].find((h) => h.textContent === heading);
  const table = head?.nextElementSibling;
  if (table?.tagName !== 'TABLE') throw new Error(`no table under ${heading}`);
  return table as HTMLElement;
}

/// What was spent: these millionths of a dollar, rounds and milliseconds under way, and nothing else.
const spending = (usdMicros: number, rounds: number, workingMs: number): Spent => ({
  usdMicros,
  inputTokens: 0,
  cacheWrittenTokens: 0,
  unsplitTokens: 0,
  cachedTokens: 0,
  outputTokens: 0,
  workingMs,
  rounds,
});

/// A part of the view by its label.
function part(root: ParentNode, label: string): HTMLElement {
  const found = [...root.querySelectorAll('section.panel-part')].find(
    (s) => s.querySelector('.panel-part-label')?.textContent?.startsWith(label),
  );
  if (!found) throw new Error(`no part ${label}`);
  return found as HTMLElement;
}

describe('the System view', () => {
  it('uses the full count for results, opens recent merges in order and keeps a gap where a check timed no job', async () => {
    const s = sources();
    const calls = vi.fn(async (weeks: number[]) => {
      const span = fixtureSystem(weeks);
      const sample = span.merged[0];
      const jobs = [{ name: 'fast', millis: 8000 }, { name: 'slow', millis: 12000 }];
      return {
        ...span,
        whole: { ...span.whole, counts: { ...span.whole.counts, merged: 81 } },
        merged: [{ ...sample, work: 23 }, { ...sample, work: 11, from: null }],
        tests: [{
          project: 'example', checks: 3, machines: [],
          merges: [11, 17, 23].map((work) => ({
            work, jobs: work === 17 ? [] : jobs, testsMillis: 55000, added: 0, addedMillis: 0,
          })),
        }],
      };
    });
    s.system.loadSystem = calls;
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const click = (text: string) => act(() => {
      [...container.querySelectorAll('button')].find((button) => button.textContent === text)!.click();
    });
    const points = () => [...container.querySelectorAll<HTMLAnchorElement>('.system-point')];
    expect(container.querySelector('.system-fact strong')?.textContent).toBe('81');
    expect(points().map((a) => a.getAttribute('href'))).toEqual(['#/works/11', '#/works/23']);
    expect(points()[0].title).toContain('Elapsed Not recorded');
    click('CI jobs');
    expect(points()[1].title).toContain('Not recorded');
    expect(points()[2].title).toContain('Longest job 12s');
    expect(container.querySelector('.system-lines path')?.getAttribute('d')?.match(/M/g)).toHaveLength(2);
    click('Spent');
    expect(part(container, 'Now').closest('[hidden]')).not.toBeNull();
    expect(part(container, 'Spent').closest('[hidden]')).toBeNull();
    click('Overview');
    expect(points()[2].title).toContain('slow');
    expect(calls).toHaveBeenCalledTimes(1);
  });

  it('keeps pauses apart from typical waits and includes them in cumulative waits, without treating missing prices as zero', async () => {
    const s = sources();
    s.system.loadSystem = async (weeks) => {
      const span = fixtureSystem(weeks);
      return { ...span, spent: { ...span.spent, unpriced: 1 } };
    };
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const bars = () => container.querySelector('.system-graphic:last-child .system-bars')!;
    expect(bars().textContent).not.toContain('Paused');
    expect(container.querySelector('.system-overview')?.textContent).toContain('Paused 20m 0s');
    expect(container.querySelector('.system-results')?.textContent).toContain('Some costs are unknown');
    act(() => {
      [...container.querySelectorAll('button')].find((button) => button.textContent === 'Total')!.click();
    });
    expect(bars().textContent).toContain('Paused1h 0m');
  });

  it('shows no copies of the database where the engine keeps none, as one that runs a script does', async () => {
    const s = sources();
    s.works.loadCopies = async () => ({ ...fixtureCopies(), state: { kind: 'notKept' } });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    expect(texts(part(container, 'Now'), 'dt')).not.toContain('Copies of the database');
    expect(container.textContent).not.toContain('could not be read');
  });

  it('says the read that failed as one line over the view, in the words of the page, with what is shown from before', async () => {
    const s = sources();
    s.works.loadItems = async () => {
      throw new Error('the server went away');
    };
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    expect(container.querySelector('.read-failed')?.textContent).toBe(
      'The works could not be read: the server went away. What is shown is from before.',
    );
  });

  it('names each read that failed in the line over the view, with its own reason: the engine, the span and the going', async () => {
    const s = sources();
    s.works.loadEngine = async () => {
      throw new Error('the engine went away');
    };
    s.system.loadSystem = async () => {
      throw new Error('the span went away');
    };
    s.system.loadUnderWay = async () => {
      throw new Error('the going went away');
    };
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    expect(container.querySelector('.read-failed')?.textContent).toBe(
      'The engine could not be read: the engine went away. The span could not be read: the span went away. What the rounds under way have come to could not be read: the going went away. What is shown is from before.',
    );
  });

  it('says the copies of the database that could not be read in their place, in the words of the page', async () => {
    const s = sources();
    s.works.loadCopies = async () => {
      throw new Error('the copies were not read');
    };
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const label = [...container.querySelectorAll('dt')].find((d) => d.textContent === 'Copies of the database');
    expect(label?.nextElementSibling?.textContent).toBe('could not be read: the copies were not read');
  });

  it('names each span as a link with its title', async () => {
    const { container } = draw(<SystemView period="week" />, sources());
    await settle();
    expect([...container.querySelectorAll('a.span-link')].map((a) => (a as HTMLAnchorElement).title)).toEqual([
      "From this week's Monday",
      'From the Monday three weeks before this one',
      'Everything the engine recorded',
    ]);
  });

  it('says how the engine stands now: which items are open, its slots, the copies, the works by where they stand, the rounds under way', async () => {
    const s = sources({
      slots: [{ project: 'wf', slots: 3, taken: 1 }],
      scope: { open: [12, 40], whole: false },
      keepWarm: true,
      architectAnswers: false,
    });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    expect(container.querySelector('.view-facts')).toBeNull();
    const now = part(container, 'Now');
    const pairs = texts(now, 'dd');
    expect(pairs[0]).toBe('Running (part): only #12, #40 and what they depend on are open');
    expect(container.querySelector('.system-status summary strong')?.textContent).toBe('Running (part)');
    expect(texts(now, 'dt')[1]).toBe('Slots of wf');
    expect(pairs[1]).toBe('1 held of 3, 2 free');
    expect(pairs[2]).toBe('none');
    expect(pairs[3]).toContain('The newest copy of the database was taken');
    // Each work in one place, counted under its standing.
    const items = fixtureItems().items;
    for (const [standing, words] of Object.entries(STANDING_WORDS)) {
      if (standing === 'owner') continue;
      const n = items.filter((i) => standingOf(i.work) === standing).length;
      const tile = [...now.querySelectorAll('.tile')].find((t) => t.querySelector('.label')?.textContent === words.name);
      expect(tile?.querySelector('.tile-value')?.textContent, words.name).toBe(String(n));
    }
    // The works whose round is under way are in the list of the rounds under way, and no tile of the standings counts them.
    expect([...now.querySelectorAll('.tile .label')].map((l) => l.textContent)).not.toContain(STATE.running);

    const running = items.filter((i) => i.work.now.kind === 'round');
    expect(running.length).toBeGreaterThan(0);
    const under = now.querySelectorAll('table')[0];
    expect(texts(under, 'tbody td:first-child')).toEqual(running.map((i) => `W${i.work.number}`));
  });

  it('opens the work with the round of its row chosen from each row of the rounds under way and failed, and the work from each item sent back', async () => {
    const s = sources();
    const sentBack = { work: 41, item: 141, cell: 'plan', run: 2, round: 3, began: Date.now(), spent: null, unmet: [] };
    s.system.loadSystem = async (weeks) => withWhole({ ...fixtureSystem(weeks), sentBack: [sentBack] });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const hrefs = (root: ParentNode) =>
      [...root.querySelectorAll('tbody tr')].map((tr) => tr.querySelector('td a')?.getAttribute('href'));
    // The rounds under way: each work's round, as the work's state says it.
    const running = fixtureItems().items.flatMap((i) => (i.work.now.kind === 'round' ? [{ work: i.work.number, now: i.work.now }] : []));
    expect(running.length).toBeGreaterThan(0);
    expect(hrefs(part(container, 'Now').querySelectorAll('table')[0])).toEqual(
      running.map((r) => `#/works/${r.work}/runs/${r.now.run}/rounds/${r.now.round}`),
    );
    const wrong = part(container, 'Gone wrong');
    // The rounds sent back, unfolded by their count, by item, each opening its work.
    const tile = [...wrong.querySelectorAll('button.tile')].find((t) => t.textContent?.includes('Rounds sent back')) as HTMLElement;
    act(() => tile.click());
    const failed = fixtureSystem([0]).failed;
    expect(failed).toHaveLength(1);
    expect(hrefs(wrong.querySelectorAll('table')[0])).toEqual(['#/works/41']);
    expect(hrefs(wrong.querySelectorAll('table')[1])).toEqual([
      `#/works/${failed[0].work}/runs/${failed[0].run}/rounds/${failed[0].round}`,
    ]);
    expect(wrong.querySelectorAll('table')[1].querySelector('a')?.getAttribute('title')).toBe(
      'Open the work with this round chosen',
    );
  });

  it('counts the rounds sent back and what they cost, and unfolds them by item: how many, each reason by its key and its block, the cells, the cost and the latest, the items most sent back first', async () => {
    const s = sources();
    const at = Date.UTC(2026, 10, 20, 12);
    const round = (work: number, item: number, cell: string, n: number, began: number, usd: number | null, keys: string[]) => ({
      work,
      item,
      cell,
      run: 1,
      round: n,
      began,
      spent: usd === null ? null : spending(usd, 1, 1000),
      unmet: keys.map((key) => ({ key, values: [{ name: 'block', value: 'code' }] })),
    });
    const sentBack = [
      round(52, 152, 'implement', 4, at + 4000, null, ['not_handed_in']),
      round(51, 151, 'plan', 2, at + 3000, 500_000, ['dealt_with_nothing']),
      round(52, 152, 'implement', 3, at + 2000, 1_000_000, ['not_handed_in', 'not_handed_in', 'written_twice']),
      round(52, 152, 'review', 2, at + 1000, 2_000_000, ['not_handed_in']),
    ];
    s.system.loadSystem = async (weeks) => withWhole({ ...fixtureSystem(weeks), sentBack });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const wrong = part(container, 'Gone wrong');
    const tile = [...wrong.querySelectorAll('button.tile')].find((t) => t.textContent?.includes('Rounds sent back')) as HTMLElement;
    // The tile counts the rounds and what those that ended cost.
    expect(tile.querySelector('.tile-value')?.textContent).toBe('4 $3.50');
    expect(wrong.querySelector('table[aria-label="Rounds sent back, by item"]')).toBeNull();
    act(() => tile.click());
    const table = wrong.querySelector('table[aria-label="Rounds sent back, by item"]') as HTMLElement;
    expect(texts(table, 'thead th')).toEqual(['Item', 'Work', 'Sent back', 'Reasons', 'Cells', 'Cost', 'Latest']);
    expect(texts(table, 'thead th.num')).toEqual(['Sent back', 'Cost']);
    const rows = [...table.querySelectorAll('tbody tr')];
    // The item sent back most first; a reason told twice in one round counts that round once.
    expect(rows.map((r) => texts(r, 'td').slice(1, 6))).toEqual([
      ['W52', '3', 'not_handed_in code ×3, written_twice code ×1', 'implement ×2, review ×1', '$3.00'],
      ['W51', '1', 'dealt_with_nothing code ×1', 'plan ×1', '$0.50'],
    ]);
    // Each reason is its key and the block it is about in the monospace, as the Step shows them, and the cells' names are
    // too.
    const reasons = rows[0].querySelectorAll('td')[3];
    expect([...reasons.querySelectorAll('.mono')].map((m) => m.textContent)).toEqual(['not_handed_in code', 'written_twice code']);
    expect(reasons.getAttribute('title')).toContain('[faults] of agents/return/sent_back.toml');
    expect(rows[0].querySelectorAll('td')[5].getAttribute('title')).toContain('1 still under way');
    // When the latest round of each began, whole on the pointer's tip.
    expect(rows.map((r) => r.querySelectorAll('td')[6].getAttribute('title'))).toEqual([
      fullTime(at + 4000),
      fullTime(at + 3000),
    ]);
    expect(rows.map((r) => r.querySelector('td a')?.getAttribute('href'))).toEqual(['#/works/52', '#/works/51']);
  });

  // Reference: the design `the-architect-in-the-flow`, "Slots": each project has its own number of slots. Now says each
  // project's slots, how many are taken and how many free, a pair each; more taken than there are is no slot free.
  it("says each project's slots, taken and free, a pair for each project", async () => {
    const s = sources({
      slots: [
        { project: 'firn', slots: 1, taken: 2 },
        { project: 'wf', slots: 3, taken: 1 },
      ],
      scope: { open: [], whole: true },
      keepWarm: true,
      architectAnswers: false,
    });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const now = part(container, 'Now');
    const heads = texts(now, 'dt');
    const pairs = texts(now, 'dd');
    expect(heads.slice(1, 3)).toEqual(['Slots of firn', 'Slots of wf']);
    expect(pairs.slice(1, 3)).toEqual(['2 held of 1, 0 free', '1 held of 3, 2 free']);
  });

  it('says, while a stop of the engine stands, when the engine is expected to end and how long each round has to go', async () => {
    const s = sources({
      slots: [{ project: 'wf', slots: 3, taken: 1 }],
      scope: { open: [], whole: true },
      keepWarm: true,
      architectAnswers: false,
      stopping: { since: Date.now(), atOnce: false },
    });
    const running = fixtureItems().items.filter((i) => i.work.now.kind === 'round');
    expect(running.length).toBeGreaterThan(0);
    s.system.loadSystem = async (weeks) => ({
      ...fixtureSystem(weeks),
      underWay: running.map((i, n) => {
        const now = i.work.now;
        if (now.kind !== 'round') throw new Error('a round');
        return {
          kind: 'round' as const,
          work: i.work.number,
          item: i.number,
          cell: now.cell,
          run: now.run,
          round: now.round,
          began: now.since,
          time: null,
          rest: n === 0 ? { kind: 'expected' as const, ms: 12 * 60_000 } : { kind: 'longer' as const },
        };
      }),
      stopping: { since: Date.now(), atOnce: false, rest: { kind: 'expected', ms: 12 * 60_000 } },
    });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const now = part(container, 'Now');
    expect(now.querySelector('details.system-status')?.hasAttribute('open')).toBe(false);
    expect(now.querySelector('.system-alerts')?.textContent).toContain('Stopping since');
    expect(texts(now, 'dd')[0]).toMatch(
      /^Stopping since [^:]+:\d\d\. Queued works can still merge\. Current rounds expected to finish in about 12m 0s$/,
    );
    const under = now.querySelectorAll('table')[0];
    expect(texts(under, 'thead th')).toEqual(['Work', 'Item', 'Project', 'Cell', 'Since', 'To go', ...CALLS]);
    expect(texts(under, 'thead th.num')).toEqual(CALLS);
    const rests = texts(under, 'tbody td:nth-child(6)');
    expect(rests[0]).toBe('about 12m 0s');
    expect(rests.slice(1)).toEqual(running.slice(1).map(() => 'longer than any before'));
  });

  it('says, of a project whose main is red, the tests, the head and the works that wait, in red; of one whose main is not, nothing', async () => {
    const s = sources();
    s.system.loadSystem = async (weeks) => ({
      ...fixtureSystem(weeks),
      redMain: [
        {
          project: 'Firn-wf',
          since: Date.now() - 3_600_000,
          tests: [{ unit: 'firn', name: 'firn_runs_scripts', head: 'f4e3d6c0123456789' }],
          waiting: [184, 190],
        },
      ],
    });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const now = part(container, 'Now');
    const heading = [...now.querySelectorAll('dt')].find((dt) => dt.textContent === 'Main of Firn-wf');
    expect(heading).toBeDefined();
    const said = heading?.nextElementSibling;
    expect(said?.className).toBe('failed');
    expect(said?.textContent).toContain('firn_runs_scripts fails on its head f4e3d6c01234');
    expect(said?.textContent).toContain('2 works wait for it to pass');

    const quiet = draw(<SystemView period="week" />, sources());
    await settle();
    expect(texts(part(quiet.container, 'Now'), 'dt').filter((dt) => dt.startsWith('Main of'))).toEqual([]);
  });

  it('says, of a project whose main head could not be read, since when and why, in red and in one entry with its red main', async () => {
    const s = sources();
    s.system.loadSystem = async (weeks) => ({
      ...fixtureSystem(weeks),
      redMain: [
        {
          project: 'Firn-wf',
          since: Date.now() - 3_600_000,
          tests: [{ unit: 'firn', name: 'firn_runs_scripts', head: 'f4e3d6c0123456789' }],
          waiting: [184],
        },
      ],
      unreadableMain: [
        { project: 'Firn-wf', since: Date.now() - 600_000, why: 'GitHub answered 502' },
        { project: 'Other', since: Date.now() - 60_000, why: 'the network is down' },
      ],
    });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const now = part(container, 'Now');
    const titles = texts(now, 'dt').filter((dt) => dt.startsWith('Main of'));
    expect(titles).toEqual(['Main of Firn-wf', 'Main of Other']);
    const said = (project: string) =>
      [...now.querySelectorAll('dt')].find((dt) => dt.textContent === `Main of ${project}`)?.nextElementSibling;
    expect(said('Firn-wf')?.className).toBe('failed');
    expect(said('Firn-wf')?.textContent).toContain('firn_runs_scripts fails on its head f4e3d6c01234');
    expect(said('Firn-wf')?.textContent).toContain('the head has not been read since');
    expect(said('Firn-wf')?.textContent).toContain('GitHub answered 502');
    expect(said('Other')?.className).toBe('failed');
    expect(said('Other')?.textContent).toContain('the network is down');
    expect(said('Other')?.textContent).not.toContain('fails on its head');
  });

  it('counts the commits that came into main outside the flow, the merges main does not hold and the commits not by the identity in three tiles, each unfolding its list, and says the projects it cannot say it of', async () => {
    const s = sources();
    const at = Date.UTC(2026, 10, 25, 14, 3);
    s.system.loadSystem = async (weeks) => ({
      ...fixtureSystem(weeks),
      outsideMain: [
        {
          project: 'Firn-wf',
          since: at - 3_600_000,
          untold: [{ work: 11, item: 11, at: at - 3_600_000 }],
          commits: [
            { sha: 'a1b2c3d4e5f60718293a4b5c6d7e8f9012345678', time: at, author: 'Ada', subject: 'Fix the clock', pulls: [] },
            { sha: 'b1b2c3d4e5f60718293a4b5c6d7e8f9012345678', time: at - 60_000, author: 'Bo', subject: 'Merge by hand', pulls: [479] },
          ],
          unreachable: [{ work: 5, item: 105, at, pull: 44, by: 'outside', why: 'done in a session' }],
          notBy: [
            {
              sha: 'c1b2c3d4e5f60718293a4b5c6d7e8f9012345678',
              time: at,
              author: 'Ada <ada@example.org>',
              committer: 'GitHub <noreply@github.com>',
              subject: 'Merge by GitHub',
            },
          ],
        },
        { project: 'Local', untold: [], commits: [], unreachable: [], cannot: { kind: 'without' } },
        { project: 'Down', untold: [], commits: [], unreachable: [], cannot: { kind: 'unreadable', since: at, why: 'git failed' } },
      ],
    });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const produced = part(container, 'Produced');
    const tile = (label: string) =>
      [...produced.querySelectorAll('.tile')].find((t) => t.querySelector('.label')?.textContent === label) as HTMLElement;
    const commits = tile('Commits outside the flow');
    expect(commits.querySelector('.tile-value')?.textContent?.trim()).toBe('2 2 not said');
    expect(tile('Merges not on main').querySelector('.tile-value')?.textContent?.trim()).toBe('1');
    // The projects it cannot say it of, and the works it cannot count from, are said where the numbers are.
    const notes = texts(produced, 'p.small');
    expect(notes).toContain('Local: its host has no pull requests, so the engine cannot say which commits of its main came in through the flow');
    expect(notes.some((n) => n.startsWith('Down: the commits of its main have not been read since') && n.endsWith('git failed'))).toBe(true);
    expect(notes.some((n) => n.startsWith('Firn-wf: 1 work the engine merged has no pull request kept, so commits are counted from'))).toBe(true);
    expect(produced.querySelector('table')).toBeNull();
    act(() => commits.click());
    expect(commits.getAttribute('aria-expanded')).toBe('true');
    const rows = [...produced.querySelectorAll('tbody tr')].map((tr) => texts(tr, 'td'));
    expect(rows.map((r) => [r[0], r[1], r[3], r[4], r[5]])).toEqual([
      ['Firn-wf', 'a1b2c3d4e', 'Ada', 'Fix the clock', 'none'],
      ['Firn-wf', 'b1b2c3d4e', 'Bo', 'Merge by hand', 'pull request 479'],
    ]);
    act(() => tile('Merges not on main').click());
    expect(commits.getAttribute('aria-expanded')).toBe('false');
    const merges = [...produced.querySelectorAll('tbody tr')].map((tr) => texts(tr, 'td'));
    expect(merges).toHaveLength(1);
    expect(merges[0][0]).toBe('Firn-wf');
    expect(merges[0][2]).toBe('W5');
    expect(merges[0][4]).toBe('its item was ended as merged outside the engine');
    expect(merges[0][5]).toBe('44');
    expect([...produced.querySelectorAll('tbody td')].some((td) => td.getAttribute('title') === 'done in a session')).toBe(true);
    const notBy = tile('Commits not by the identity');
    expect(notBy.querySelector('.tile-value')?.textContent?.trim()).toBe('1');
    act(() => notBy.click());
    const made = [...produced.querySelectorAll('tbody tr')].map((tr) => texts(tr, 'td'));
    expect(made.map((r) => [r[0], r[1], r[3], r[4], r[5]])).toEqual([
      ['Firn-wf', 'c1b2c3d4e', 'Ada <ada@example.org>', 'GitHub <noreply@github.com>', 'Merge by GitHub'],
    ]);
  });

  it('cuts the list of merges main does not hold at the rows a list draws, as the lists beside it, and says how many it left out and what the mark of the projects not said means', async () => {
    const s = sources();
    const at = Date.UTC(2026, 10, 25, 14, 3);
    s.system.loadSystem = async (weeks) => ({
      ...fixtureSystem(weeks),
      outsideMain: [
        {
          project: 'Firn-wf',
          since: at - 3_600_000,
          untold: [],
          commits: [],
          unreachable: Array.from({ length: 53 }, (_, n) => ({ work: 100 + n, item: 200 + n, at: at - n * 60_000, pull: 300 + n, by: 'engine' as const })),
        },
        { project: 'Local', untold: [], commits: [], unreachable: [], cannot: { kind: 'without' } },
      ],
    });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const produced = part(container, 'Produced');
    const tile = [...produced.querySelectorAll('.tile')].find((t) => t.querySelector('.label')?.textContent === 'Merges not on main') as HTMLElement;
    expect(tile.querySelector('.tile-value')?.textContent?.trim()).toBe('53');
    const commits = [...produced.querySelectorAll('.tile')].find((t) => t.querySelector('.label')?.textContent === 'Commits outside the flow') as HTMLElement;
    expect(commits.querySelector('.tile-more span')?.getAttribute('title')).toBe('The projects the engine cannot say it of are named below.');
    act(() => tile.click());
    expect(produced.querySelectorAll('tbody tr')).toHaveLength(50);
    expect(texts(produced, 'p.small')).toContain('and 3 more, the earliest');
  });

  it('shows no tile of main where the engine says nothing of any project\'s main', async () => {
    const s = sources();
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const labels = texts(part(container, 'Produced'), '.tile .label');
    expect(labels).not.toContain('Commits outside the flow');
    expect(labels).not.toContain('Merges not on main');
    expect(labels).not.toContain('Commits not by the identity');
  });

  it('says, of a nightly workflow that failed on main, its commit, jobs and tests in red with a link to its run and the end of its failed step a click away; of one the engine cannot say, why, in orange but for what GitHub refused', async () => {
    const s = sources();
    s.system.loadSystem = async (weeks) => ({
      ...fixtureSystem(weeks),
      redMain: [
        {
          project: 'Firn-wf',
          since: Date.now() - 3_600_000,
          tests: [],
          waiting: [],
          nightly: [
            {
              workflow: 'nightly.yml',
              url: 'https://github.example/actions/runs/77',
              commit: '0123456789abcdef0123',
              ended: Date.now() - 3_600_000,
              jobs: [{ name: 'lint', tail: 'error: this `if` statement can be collapsed' }, { name: 'tests' }],
              failed: [{ unit: 'io', name: 'reads::a_file' }],
              unbuilt: [],
            },
          ],
        },
      ],
      nightlyUnknown: [
        { project: 'Firn-wf', workflow: 'soak.yml', since: Date.now(), reason: { kind: 'notRun', why: 'it has no run on main' } },
        { project: 'Firn-wf', workflow: 'slow.yml', since: Date.now(), reason: { kind: 'unreadable', why: 'HTTP 502: Bad Gateway', held: true } },
        { project: 'Firn-wf', workflow: 'gone.yml', since: Date.now(), reason: { kind: 'unreadable', why: 'HTTP 404: Not Found', held: false } },
        { project: 'Firn-wf', workflow: 'once.yml', since: Date.now(), reason: { kind: 'cadenceUnknown' } },
      ],
    });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const now = part(container, 'Now');
    const dd = (name: string) =>
      [...now.querySelectorAll('dt')].find((dt) => dt.textContent === name)?.nextElementSibling;
    expect(dd('Main of Firn-wf'), 'no test fails on the head: no row of tests').toBeUndefined();
    const red = dd('Nightly nightly.yml of Firn-wf');
    expect(red?.className).toBe('failed');
    expect(red?.textContent).toContain('failed on commit 0123456789ab');
    expect(red?.textContent).toContain('failed jobs: lint, tests; failed tests: reads::a_file');
    const link = red?.querySelector('a');
    expect(link?.getAttribute('href')).toBe('https://github.example/actions/runs/77');
    const tail = red?.querySelector('details');
    expect(tail?.querySelector('summary')?.textContent).toBe('lint');
    expect(tail?.querySelector('pre')?.textContent).toBe('error: this `if` statement can be collapsed');
    expect(red?.querySelectorAll('details'), 'a job with no failed step to say has none').toHaveLength(1);
    expect(dd('Nightly soak.yml of Firn-wf')?.className).toBe('warn-text');
    expect(dd('Nightly soak.yml of Firn-wf')?.textContent).toContain('has not run on main as it usually does');
    expect(dd('Nightly slow.yml of Firn-wf')?.className).toBe('warn-text');
    expect(dd('Nightly slow.yml of Firn-wf')?.textContent).toContain('the engine reads it again');
    expect(dd('Nightly gone.yml of Firn-wf')?.className).toBe('failed');
    expect(dd('Nightly gone.yml of Firn-wf')?.textContent).toContain('was refused by GitHub');
    expect(dd('Nightly once.yml of Firn-wf')?.className).toBe('warn-text');

    const quiet = draw(<SystemView period="week" />, sources());
    await settle();
    expect(texts(part(quiet.container, 'Now'), 'dt').filter((dt) => dt.startsWith('Nightly'))).toEqual([]);
  });

  // A read of the span took the engine 132 ms on average, and a minute held up to 51 reads of it
  // (research/system-span-read-rate-measured.md). Fails where each change of a work reads the span, where a change is
  // left unread, or where the stream opening again or a nightly workflow read waits.
  it('reads the span again at most once a minute as works change or a nightly workflow is read, and at once as the stream opens again', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setTimeout', 'clearTimeout'] });
    try {
      const pass = (ms: number) =>
        act(async () => {
          await vi.advanceTimersByTimeAsync(ms);
        });
      const s = sources();
      draw(<SystemView period="week" />, s);
      await pass(0);
      const read = s.asked.length;
      const quiet = { works: [], items: false, copies: false, accounts: false, observations: false };
      for (let i = 0; i < 10; i += 1) {
        act(() => s.changed({ ...quiet, works: [41] }));
        await pass(5_000);
      }
      expect(s.asked.length, 'ten changes in under a minute read nothing yet').toBe(read);
      await pass(SPAN_EVERY_MS - 50_000);
      expect(s.asked.length, 'and once a minute after the read before').toBe(read + 1);
      // A change that says nothing of the works or the nightly workflows reads nothing.
      act(() => s.changed({ ...quiet, copies: true }));
      await pass(SPAN_EVERY_MS);
      expect(s.asked.length).toBe(read + 1);
      // A nightly workflow read reads the span at once: what the Now part says of it may have changed.
      act(() => s.changed({ ...quiet, nightly: true }));
      await pass(0);
      expect(s.asked.length).toBe(read + 2);
      act(() => s.opened());
      await pass(0);
      expect(s.asked.length).toBe(read + 3);
    } finally {
      vi.useRealTimers();
    }
  });

  // What the Now part says of how things stand now is read at once where it may have changed: here a stop that comes
  // to stand, within the minute the span is otherwise read once in. Fails where the Now part is a minute late.
  it('reads the span at once where a stop comes to stand', async () => {
    const s = sources();
    let engine: Engine = {
      slots: [{ project: 'wf', slots: 2, taken: 1 }],
      scope: { open: [], whole: true },
      keepWarm: true,
      architectAnswers: false,
    };
    s.works.loadEngine = async () => engine;
    draw(<SystemView period="week" />, s);
    await settle();
    const read = s.asked.length;
    engine = { ...engine, stopping: { since: Date.now(), atOnce: false } };
    act(() => s.changed({ works: [41], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(s.asked.length).toBe(read + 1);
  });

  // A main that turned red, could not be read or came right is said by the engine's notice, `main`, and read at once,
  // within the minute the span is otherwise read once in, with no work changed. Fails where the Now part says a main a
  // minute late.
  it('reads the span at once where the engine says a main turned red or could not be read', async () => {
    const s = sources();
    draw(<SystemView period="week" />, s);
    await settle();
    const read = s.asked.length;
    act(() => s.changed({ works: [], items: false, copies: false, accounts: false, observations: false, main: true }));
    await settle();
    expect(s.asked.length).toBe(read + 1);
  });

  // All time reads everything the engine recorded, and a refresh of it grows slower over the years, so it is read once
  // as the owner picks it and again only as the owner picks it again; what the Now part says is read meanwhile of the
  // week under way, paced as the span is otherwise. Fails where a change, a minute, the stream opening again or a
  // week's start reads All time again, where the Now part goes stale while All time is shown, or where the line does
  // not say when All time was read.
  it('reads All time once as it is picked and again as it is picked again, and the week under way for the Now part as changes come', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setTimeout', 'clearTimeout'] });
    try {
      const pass = (ms: number) =>
        act(async () => {
          await vi.advanceTimersByTimeAsync(ms);
        });
      // A Sunday two minutes before midnight, in the browser's time zone, so that a week begins within the test.
      vi.setSystemTime(new Date(2026, 10, 15, 23, 58));
      const s = sources();
      // Every item added the week before, so that All time is two weeks and the week under way one: each week more
      // draws more of the view at every reading.
      const items = fixtureItems();
      const added = new Date(2026, 10, 4).getTime();
      s.works.loadItems = async () => ({ ...items, items: items.items.map((item) => ({ ...item, added })) });
      let red = false;
      s.system.loadSystem = async (weeks) => {
        s.asked.push(weeks);
        const span = fixtureSystem(weeks);
        const main = {
          project: 'Firn-wf',
          since: Date.now(),
          tests: [{ unit: 'firn', name: 'firn_runs_scripts', head: 'f4e3d6c0123456789' }],
          waiting: [184],
        };
        return { ...span, redMain: red ? [main] : [] };
      };
      const allTime = () => s.asked.filter((weeks) => weeks.length > 1);
      const weeks = () => s.asked.filter((weeks) => weeks.length === 1);
      const { container } = draw(<SystemView period="all" />, s);
      await pass(0);
      expect(allTime(), 'All time from the week the items were added in').toEqual([
        weekStarts('all', Date.now(), added),
      ]);
      expect(weeks(), 'and the week under way for the Now part').toEqual([[new Date(2026, 10, 9).getTime()]]);
      const readAt = () => container.querySelector('.view-end .muted')?.textContent;
      expect(readAt()).toBe('as of 23:58');
      const inUse = container.querySelector('a.span-link[aria-current="true"]') as HTMLAnchorElement;
      expect([inUse.textContent, inUse.title]).toEqual(['All time', READ_ALL_TIME_AGAIN]);

      // Changes of works read the week at most once a minute, as they read the span of the other two.
      const quiet = { works: [], items: false, copies: false, accounts: false, observations: false };
      for (let i = 0; i < 2; i += 1) {
        act(() => s.changed({ ...quiet, works: [41] }));
        await pass(25_000);
      }
      expect(weeks(), 'two changes in under a minute read nothing yet').toHaveLength(1);
      await pass(SPAN_EVERY_MS - 50_000);
      expect(weeks()).toHaveLength(2);
      // A main that turned red is read at once, of the week, and the Now part says it.
      red = true;
      act(() => s.changed({ ...quiet, main: true }));
      await pass(0);
      expect(weeks()).toHaveLength(3);
      expect(texts(part(container, 'Now'), 'dt')).toContain('Main of Firn-wf');
      act(() => s.opened());
      await pass(0);
      expect(weeks()).toHaveLength(4);
      // Monday's midnight reads the week anew.
      await pass(2 * 60_000);
      expect(weeks().at(-1)).toEqual([new Date(2026, 10, 16).getTime()]);
      expect(allTime(), 'none of which reads All time again').toHaveLength(1);
      expect(readAt(), 'which was read the day before').toBe('as of 11-15 23:58');

      // A click on All time, the span in use, reads it again, now with the week that began, and leaves the address.
      const at = window.location.hash;
      act(() => inUse.click());
      await pass(0);
      expect(allTime()).toHaveLength(2);
      expect(allTime().at(-1)?.at(-1)).toBe(new Date(2026, 10, 16).getTime());
      expect(readAt()).toBe('as of 00:01');
      expect(window.location.hash).toBe(at);
    } finally {
      vi.useRealTimers();
    }
  });

  // The week and the four weeks are read as changes come, so the line says nothing of when they were read, and their
  // reading serves the Now part: nothing more is read. Fails where those spans read the week twice or say a time.
  it('reads the week and the four weeks once each as they are picked, and says no time for them', async () => {
    const s = sources();
    const { container, render } = draw(<SystemView period="week" />, s);
    await settle();
    expect(s.asked).toHaveLength(1);
    render(<SystemView period="4w" />);
    await settle();
    expect(s.asked.map((weeks) => weeks.length)).toEqual([1, 4]);
    expect(container.querySelector('.view-end .muted')).toBeNull();
    const inUse = container.querySelector('a.span-link[aria-current="true"]') as HTMLAnchorElement;
    expect([inUse.textContent, inUse.title]).toEqual(['4 weeks', 'From the Monday three weeks before this one']);
  });

  // The engine gives the first rows of a long list with how many it has, and what the view shows of it whole: the
  // tiles and the rest each list holds read the counts, not the rows. Fails where the view counts the rows it was given.
  it('counts what the engine counted, not the rows it gave', async () => {
    const s = sources();
    s.system.loadSystem = async (weeks) => {
      const span = fixtureSystem(weeks);
      const counts = { ...span.whole.counts, merged: 300, added: 781, sentBack: 954, failed: 832 };
      return { ...span, whole: { ...span.whole, counts } };
    };
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const tile = (part_: string, label: string) =>
      [...part(container, part_).querySelectorAll('.tile')]
        .find((t) => t.querySelector('.label')?.textContent === label)
        // The count itself, before what the tile says beside it.
        ?.querySelector('.tile-value')?.firstChild?.textContent;
    expect(tile('Produced', 'Works merged')).toBe('300');
    expect(tile('Produced', 'Items added')).toBe('781');
    expect(tile('Gone wrong', 'Rounds sent back')).toBe('954');
    expect(tile('Gone wrong', 'Rounds failed')).toBe('832');
  });

  it('says no rest of a round, and nothing of a stop, while no stop stands', async () => {
    const s = sources();
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const now = part(container, 'Now');
    expect(texts(now, 'dd')[0]).toBe('Running: every project is open, and each item not on hold runs as slots come free');
    expect(texts(now.querySelectorAll('table')[0], 'thead th')).toEqual(['Work', 'Item', 'Project', 'Cell', 'Since', ...CALLS]);
  });

  it('counts a work whose state could not be worked out in a tile of its own and lists it there, not among the stuck', async () => {
    const s = sources();
    const items = fixtureItems();
    const first = items.items.find((i) => standingOf(i.work) === 'due' || standingOf(i.work) === 'paused') as Item;
    const broken: Items = {
      ...items,
      items: items.items.map((i) =>
        i === first
          ? { ...i, work: keyed({ ...i.work, waits: [], now: { kind: 'broken', words: 'the driver names no turn' } as const }) }
          : i,
      ),
    };
    s.works.loadItems = async () => broken;
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const now = part(container, 'Now');
    const count = (name: string) =>
      [...now.querySelectorAll('.tile')]
        .find((t) => t.querySelector('.label')?.textContent === name)
        ?.querySelector('.tile-value')?.textContent;
    const among = (standing: string) => broken.items.filter((i) => standingOf(i.work) === standing).length;
    expect(among('broken')).toBe(1);
    expect(count(STANDING_WORDS.broken.name)).toBe('1');
    expect(count(STANDING_WORDS.stuck.name)).toBe(String(among('stuck')));
    const tile = [...now.querySelectorAll('button.tile')].find((t) => t.textContent?.includes('Broken')) as HTMLElement;
    act(() => tile.click());
    const list = now.querySelector('table[aria-label="Broken"]');
    expect(texts(list!, 'tbody td:first-child')).toEqual([`W${first.work.number}`]);
  });

  it('counts what waits for the owner by the one count, the things that wait, as the bar says it', async () => {
    const s = sources();
    const items = fixtureItems();
    const first = items.items.find((i) => standingOf(i.work) === 'owner') as Item;
    const extra: Wait = { key: 'limit', why: 'The cell ran 3 times in a row, its limit.', ends: { kind: 'letGo', cell: 'plan' } };
    const more: Items = {
      ...items,
      items: items.items.map((i) => (i === first ? { ...i, work: keyed({ ...i.work, waits: [...(i.work.waits ?? []), extra] }) } : i)),
    };
    s.works.loadItems = async () => more;
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const works = more.items.filter((i) => standingOf(i.work) === 'owner');
    const waiting = waitingCount(works.map((i) => i.work));
    expect(waiting).toBe(works.length + 1);
    const tile = [...part(container, 'Now').querySelectorAll('.tile')].find(
      (t) => t.querySelector('.label')?.textContent === waitCounted(waiting),
    );
    expect(`${tile?.querySelector('.tile-value')?.textContent} ${tile?.querySelector('.label')?.textContent}`).toBe(
      waitCount(waiting),
    );
  });

  /// A wait every work shares, the check of the outside having found it down, as the latest check says it.
  const sharedWait = (holds: boolean): Outage => ({
    service: 'agents',
    failure: 'cannotRun',
    why: 'Not logged in',
    work: 3,
    run: 2,
    round: 1,
    since: 0,
    checked: {
      at: 0,
      taken: 2,
      found: holds
        ? { kind: 'down', failure: 'cannotRun', why: 'It is not signed in, as `claude auth status` says.' }
        : { kind: 'well' },
    },
    until: { kind: holds ? 'checked' : 'well', at: 0 },
    holds,
    mayMove: false,
    unchecked: false,
  });

  it('says none where the wait every work shares holds no work, in no colour of a problem', async () => {
    const s = sources();
    const items = fixtureItems();
    s.works.loadItems = async () => ({ ...items, outage: sharedWait(false) });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const shared = part(container, 'Now').querySelectorAll('dd')[2] as HTMLElement;
    expect(shared.textContent).toBe('none');
    expect(shared.classList.contains('failed')).toBe(false);
  });

  it("says the wait every work shares in sentences, the names and values it marks in the monospace", async () => {
    const s = sources();
    const items = fixtureItems();
    s.works.loadItems = async () => ({ ...items, outage: sharedWait(true) });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const shared = part(container, 'Now').querySelector('.system-alerts dd.failed') as HTMLElement;
    expect(shared.closest('details')).toBeNull();
    expect([...shared.querySelectorAll('code')].map((c) => c.textContent)).toEqual(['claude auth status']);
    expect(shared.textContent).not.toContain('`');
    expect(shared.textContent).toMatch(
      / the check found: It is not signed in, as claude auth status says\. No agent's round begins until it runs again\.$/,
    );
    expect(shared.textContent).not.toContain('Not logged in');
    expect(shared.textContent).not.toContain('W3');
  });

  it('unfolds the works a count counts, and folds them again', async () => {
    const s = sources();
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const now = part(container, 'Now');
    const stuck = [...now.querySelectorAll('button.tile')].find((t) => t.textContent?.includes('Stuck')) as HTMLElement;
    act(() => stuck.click());
    expect(stuck.getAttribute('aria-expanded')).toBe('true');
    const list = now.querySelector('table[aria-label="Stuck"]');
    const expected = fixtureItems()
      .items.filter((i) => standingOf(i.work) === 'stuck')
      .map((i) => `W${i.work.number}`);
    expect(texts(list!, 'tbody td:first-child')).toEqual(expected);
    act(() => stuck.click());
    expect(now.querySelector('table[aria-label="Stuck"]')).toBeNull();
  });

  it('counts over the span picked, kept in the address, and reads the span again when a work changes', async () => {
    const s = sources();
    const { container, render } = draw(<SystemView period="week" />, s);
    await settle();
    expect(s.asked).toHaveLength(1);
    expect(s.asked[0]).toHaveLength(1);
    expect(new Date(s.asked[0][0]).getDay()).toBe(1);
    const produced = part(container, 'Produced');
    expect(produced.querySelector('.tile-value')?.textContent).toBe(String(fixtureSystem(s.asked[0]).merged.length));
    const spent = part(container, 'Spent');
    expect(texts(spent, '.tile .label')).toEqual(['Cost', 'Rounds', 'Under way', 'Tokens', 'Read from the cache']);
    expect(texts(spent, 'h4')).toContain('By cell');
    const wrong = part(container, 'Gone wrong');
    expect(wrong.textContent).toContain("The agent's program could not start.");
    // The spans are links, each to its own address, the one in use marked.
    const links = [...container.querySelectorAll('a.span-link')];
    expect(links.map((a) => [a.textContent, a.getAttribute('href'), a.getAttribute('aria-current')])).toEqual([
      ['This week', '#/system/week', 'true'],
      ['4 weeks', '#/system/4w', null],
      ['All time', '#/system/all', null],
    ]);
    const before = s.asked.length;
    render(<SystemView period="all" />);
    await settle();
    // All time from the week the earliest item was added in, and the week under way for the Now part.
    const earliest = Math.min(...fixtureItems().items.map((i) => i.added));
    const [allTime, week] = s.asked.slice(before).sort((a, b) => a[0] - b[0]);
    expect(allTime[0]).toBeLessThanOrEqual(earliest);
    expect(allTime[0]).toBeGreaterThan(earliest - 7 * 24 * 60 * 60 * 1000);
    expect(week).toEqual(weekStarts('week', Date.now()));
    expect(
      [...container.querySelectorAll('a.span-link')].map((a) => [a.textContent, a.getAttribute('aria-current')]),
    ).toEqual([
      ['This week', null],
      ['4 weeks', null],
      ['All time', 'true'],
    ]);
  });

  it("cuts the week anew once Monday's midnight has passed, and reads the span then", async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setTimeout', 'clearTimeout'] });
    try {
      // A Sunday a minute before midnight, in the browser's time zone.
      vi.setSystemTime(new Date(2026, 10, 15, 23, 59));
      const s = sources();
      draw(<SystemView period="week" />, s);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(0);
      });
      expect(s.asked.at(-1)).toEqual([new Date(2026, 10, 9).getTime()]);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(2 * 60 * 1000);
      });
      expect(s.asked.at(-1)).toEqual([new Date(2026, 10, 16).getTime()]);
    } finally {
      vi.useRealTimers();
    }
  });

  /// The fixtures' round under way, cloned into four works, each with what its calls have come to in one of the cases a
  /// figure is in: past its lines, within them, with no line, and none told yet; the works' own round has none.
  function fourRounds(s: ReturnType<typeof sources>) {
    const items = fixtureItems();
    const base = items.items.find((i) => i.work.now.kind === 'round') as Item;
    const clones = [500, 501, 502, 503].map((n) => ({ ...base, number: n + 1000, work: { ...base.work, number: n } }));
    s.works.loadItems = async () => ({ ...items, items: [...items.items, ...clones] });
    const now = base.work.now;
    if (now.kind !== 'round') throw new Error('a round');
    const at = { run: now.run, round: now.round };
    const line = (value: number, scope: 'cell' | 'flow') => ({ value, samples: 12, scope });
    s.system.loadUnderWay = async () => {
      s.goingRead.count += 1;
      return [
        {
          work: 500,
          ...at,
          context: 182_400,
          added: { value: 96_000, line: line(60_000, 'cell'), past: true },
          perCall: { value: 8_000, line: line(5_000, 'cell'), past: true },
          perThousandChars: { value: 12_000, line: line(5_000, 'cell'), past: true },
          cost: { value: 1_240_000, line: line(900_000, 'flow'), past: true },
        },
        {
          work: 501,
          ...at,
          context: 64_000,
          added: { value: 21_000, line: line(60_000, 'cell'), past: false },
          perCall: { value: 3_000, line: line(5_000, 'cell'), past: false },
          perThousandChars: { value: 1_500, line: line(5_000, 'cell'), past: false },
          cost: { value: 310_000, line: line(900_000, 'flow'), past: false },
        },
        {
          work: 502,
          ...at,
          context: 12_000,
          added: { value: 4_000, line: null, past: false },
          perCall: { value: 2_000, line: null, past: false },
          perThousandChars: { value: 1_500, line: null, past: false },
          cost: { value: 52_000, line: null, past: false },
        },
        { work: 503, ...at, context: null, added: null, perCall: null, perThousandChars: null, cost: null },
      ];
    };
  }

  const rowOf = (container: ParentNode, work: number) => {
    const rows = [...part(container, 'Now').querySelectorAll('table')[0].querySelectorAll('tbody tr')];
    const row = rows.find((r) => r.querySelector('td a')?.textContent === `W${work}`);
    if (!row) throw new Error(`no row of W${work}`);
    return row;
  };

  it('says of each round under way what its calls have come to, with the line beside each figure, and marks a figure past its line', async () => {
    const s = sources();
    fourRounds(s);
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    // Past: each figure beside its line, in the colour of a warning.
    const past = rowOf(container, 500);
    expect(texts(past, 'td').slice(5)).toEqual(['182k', '96k of 60k', '8.0k of 5.0k', '12k of 5.0k', '$1.24 of $0.90']);
    expect(past.querySelectorAll('.warn-text')).toHaveLength(4);
    const added = past.querySelectorAll('td')[6].querySelector('span') as HTMLElement;
    expect(added.getAttribute('title')).toContain("The tokens the round's context has grown by since it began.");
    expect(added.getAttribute('title')).toContain(
      'stops a round only where its growth over the round, its growth for each call after the first and its growth for each thousand characters',
    );
    expect(added.getAttribute('title')).toContain('Its line is 60k, which 12 rounds of its cell give; it is past it.');
    const perChars = past.querySelectorAll('td')[8].querySelector('span') as HTMLElement;
    expect(perChars.getAttribute('title')).toContain('for each thousand characters of the message it was given');
    expect(perChars.getAttribute('title')).toContain('it is past it.');
    const cost = past.querySelectorAll('td')[9].querySelector('span') as HTMLElement;
    expect(cost.getAttribute('title')).toContain("12 agents' rounds of its flow give");
    // Within: the line beside each, in no colour.
    const within = rowOf(container, 501);
    expect(texts(within, 'td').slice(5)).toEqual(['64k', '21k of 60k', '3.0k of 5.0k', '1.5k of 5.0k', '$0.31 of $0.90']);
    expect(within.querySelectorAll('.warn-text')).toHaveLength(0);
    expect(within.querySelectorAll('td')[6].querySelector('span')?.getAttribute('title')).toContain('it is within it.');
    // No line yet: the figure alone, and the title says why.
    const alone = rowOf(container, 502);
    expect(texts(alone, 'td').slice(5)).toEqual(['12k', '4.0k', '2.0k', '1.5k', '$0.05']);
    expect(alone.querySelectorAll('.warn-text')).toHaveLength(0);
    expect(alone.querySelectorAll('td')[6].querySelector('span')?.getAttribute('title')).toContain('No line yet');
    // No call told yet, as of an engine's act, which makes none: said so, not left empty or shown as nought.
    const none = rowOf(container, 503);
    expect(texts(none, 'td').slice(5)).toEqual(['none yet', 'none yet', 'none yet', 'none yet', 'none yet']);
    expect(none.querySelectorAll('td')[5].querySelector('.muted')?.getAttribute('title')).toContain(
      'Told once the round has made a call',
    );
  });

  it('reads what the rounds have come to when the stream says it changed, for no other change and not while hidden', async () => {
    const s = sources();
    const { render } = draw(<SystemView period="week" />, s);
    await settle();
    expect(s.goingRead.count).toBe(1);
    const read = s.asked.length;
    const only = { works: [], items: false, copies: false, accounts: false, observations: false, going: true };
    act(() => s.changed(only));
    await settle();
    expect(s.goingRead.count).toBe(2);
    expect(s.asked.length, 'what the span holds is not read again for it').toBe(read);
    // A change of a work does not read what the rounds have come to; the span it reads within a minute (the test above).
    act(() => s.changed({ ...only, works: [41], going: false }));
    await settle();
    expect(s.goingRead.count).toBe(2);
    expect(s.asked.length).toBe(read);
    // One that says both is for both.
    act(() => s.changed({ ...only, works: [41] }));
    await settle();
    expect(s.goingRead.count).toBe(3);
    // The stream opening again, when changes may have been missed, reads it too, and the span at once.
    act(() => s.opened());
    await settle();
    expect(s.goingRead.count).toBe(4);
    expect(s.asked.length).toBe(read + 1);
    // Hidden, the view is told nothing; shown again, it reads once what it missed.
    render(<SystemView period="week" active={false} />);
    await settle();
    act(() => s.changed(only));
    await settle();
    expect(s.goingRead.count).toBe(4);
    render(<SystemView period="week" active />);
    await settle();
    expect(s.goingRead.count).toBe(5);
    act(() => s.changed(only));
    await settle();
    expect(s.goingRead.count).toBe(6);
  });

  it('says what a merge cost on average as what the whole span spent for each merge, beside what the merged works cost themselves', async () => {
    const s = sources();
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const system = fixtureSystem(s.asked[0]);
    expect(system.merged.length).toBeGreaterThan(0);
    const tileOf = (root: ParentNode) =>
      [...part(root, 'Produced').querySelectorAll('.tile')].find(
        (t) => t.querySelector('.label')?.textContent === "A merge's cost, on average",
      ) as HTMLElement;
    const per = system.spent.usdMicros / system.merged.length;
    const own = system.merged.reduce((sum, m) => sum + m.spent.usdMicros, 0) / system.merged.length;
    expect(per).not.toBe(own);
    const dollar = (micros: number) => (micros > 0 && micros < 10_000 ? '<$0.01' : `$${(micros / 1_000_000).toFixed(2)}`);
    const tile = tileOf(container);
    expect(tile.querySelector('.tile-value')?.firstChild?.textContent).toBe(dollar(per));
    expect(tile.querySelector('.tile-more')?.textContent?.trim()).toBe(`the merged works' own: ${dollar(own)}`);
    expect(tile.getAttribute('title')).toContain('for each work merged in it');
    // No merge in the span: none, and nothing beside it.
    s.system.loadSystem = async (weeks) => withWhole({ ...fixtureSystem(weeks), merged: [] });
    const none = draw(<SystemView period="4w" />, s);
    await settle();
    const empty = tileOf(none.container);
    expect(empty.querySelector('.tile-value')?.textContent).toBe('none');
  });

  it('says what the works waited for after Produced: each cause with how long, how often and the median, what CI took, the slots held, and each week by itself', async () => {
    const s = sources();
    const { container } = draw(<SystemView period="4w" />, s);
    await settle();
    const labels = [...container.querySelectorAll('section.panel-part .panel-part-label')].map((l) => l.textContent?.trim());
    const at = (label: string) => labels.findIndex((l) => l?.startsWith(label));
    expect(at('Waited')).toBe(at('Produced') + 1);
    expect(at('Spent')).toBe(at('Waited') + 1);
    const waited = part(container, 'Waited');
    const tiles = [...waited.querySelectorAll('.tile')].map((t) => ({
      label: t.querySelector('.label')?.textContent,
      value: t.querySelector('.tile-value')?.firstChild?.textContent,
      more: t.querySelector('.tile-more')?.textContent?.trim(),
    }));
    expect(tiles).toEqual([
      { label: 'For the owner', value: '2h 0m', more: '6 stops · median 20m 0s, longest 50m 0s' },
      { label: 'For items', value: '30m 0s', more: '2 stops · median 15m 0s, longest 20m 0s' },
      { label: 'For a slot', value: '15m 0s', more: '9 stops · median 1m 0s, longest 5m 0s' },
      { label: 'For its turn', value: '10m 0s', more: '1 stop · median 10m 0s, longest 10m 0s' },
      { label: 'Paused', value: '1h 0m', more: '3 stops · median 20m 0s, longest 40m 0s' },
      { label: 'Usage limit', value: 'none', more: '0 stops' },
      { label: 'Offline', value: 'none', more: '0 stops' },
      { label: 'Service unavailable', value: 'none', more: '0 stops' },
      { label: 'GitHub limit', value: 'none', more: '0 stops' },
      { label: 'GitHub fault', value: 'none', more: '0 stops' },
      { label: 'No CI runner', value: 'none', more: '0 stops' },
      { label: 'For CI', value: '25m 0s', more: '5 calls · median 4m 0s, longest 9m 0s' },
      { label: 'Job in the queue', value: '20s', more: 'longest 3m 0s · 12 jobs' },
      { label: 'Slots held', value: '2.4', more: '3 at most, of 3' },
      { label: 'Works running', value: '2.9', more: '4 at most' },
    ]);
    // What the engine does not know is said, never shown as nothing: the works whose waits are not known, and the waits
    // that were kept before a wait for a slot was told apart, after the description of when a work's time starts.
    const notes = texts(waited, 'p.small');
    expect(notes).toEqual([
      "A work's time starts at its first release or first round, whichever came first.",
      '20m 0s of waiting has an unknown cause in the records.',
      '1 works are not counted: their flow was not kept.',
    ]);
    // Over more than one week, each week has a row: how long each cause held the works, CI, and the slots taken.
    const week = tableUnder(waited, 'Week by week');
    expect(texts(week, 'th')).toEqual([
      'Week of',
      'For the owner',
      'For items',
      'For a slot',
      'For its turn',
      'Paused',
      'For CI',
      'Slots held',
      'Works running',
    ]);
    const rows = [...week.querySelectorAll('tbody tr')];
    expect(rows).toHaveLength(4);
    expect(texts(rows[0], 'td').slice(1)).toEqual([
      '2h 0m',
      '30m 0s',
      '15m 0s',
      '10m 0s',
      '1h 0m',
      '25m 0s',
      '2.4 avg, 3 at most, of 3',
      '2.9 avg, 4 at most',
    ]);
    expect(texts(rows[1], 'td').slice(1, 7)).toEqual(['none', 'none', 'none', 'none', 'none', 'none']);
  });

  it('says how the engine itself ran after Gone wrong: the requests and how they went, the answer, the processor and the loop, the routes unfolding, and each day with its slots and works', async () => {
    const s = sources();
    const { container } = draw(<SystemView period="4w" />, s);
    await settle();
    const labels = [...container.querySelectorAll('section.panel-part .panel-part-label')].map((l) => l.textContent?.trim());
    expect(labels.indexOf('Load')).toBe(labels.indexOf('Gone wrong') + 1);
    const load = part(container, 'Load');
    const tile = (label: string) =>
      [...load.querySelectorAll('.tile')].find((t) => t.querySelector('.label')?.textContent === label) as HTMLElement;
    const said = (label: string) => ({
      value: tile(label).querySelector('.tile-value')?.firstChild?.textContent,
      more: tile(label).querySelector('.tile-more')?.textContent?.trim(),
    });
    expect(said('Requests')).toEqual({ value: '14000', more: '2 failed · 1 given up' });
    expect(said('Answer')).toEqual({ value: '571 ms', more: 'longest 9.8 s' });
    expect(said('Processor')).toEqual({ value: '40%', more: '120% in the busiest minute' });
    expect(said('Loop busy')).toEqual({ value: '25%', more: 'longest thing 3.2 s' });
    expect(said('Routes').value).toBe('3');
    expect(tile('Routes').getAttribute('aria-expanded')).toBe('false');
    expect(load.querySelector('table[aria-label="Routes asked of"]')).toBeNull();
    // Each day: what was sampled, how the requests went, the processor and the loop, and the slots and works from the
    // works' records, the one day with no sample saying so and nothing else of the samples.
    const days = tableUnder(load, 'Day by day');
    expect(texts(days, 'th')).toEqual([
      'Day',
      'Sampled',
      'Requests',
      'Failed',
      'Answer',
      'Processor',
      'Loop busy',
      'Slots held',
      'Works running',
    ]);
    const rows = [...days.querySelectorAll('tbody tr')];
    expect(rows).toHaveLength(3);
    expect(texts(rows[0], 'td').slice(1)).toEqual([
      '600',
      '5000',
      '2 + 1 given up',
      '700 ms',
      '40% avg, 120% at most',
      '25% busy, 3.2 s at most',
      '2.4 avg, 3 at most, of 3',
      '2.9 avg, 4 at most',
    ]);
    expect(texts(rows[1], 'td').slice(1, 5)).toEqual(['1440', '9000', '0', '500 ms']);
    // Every cell of a day with a sample says what it counts, each in its own words: pointing at it gives the meaning of
    // its column.
    const explained = (row: Element) => [...row.querySelectorAll('td')].map((td) => td.getAttribute('title') ?? '');
    const dayTitles = explained(rows[0]);
    expect(dayTitles.every((title) => title.length > 0)).toBe(true);
    expect(new Set(dayTitles).size).toBe(dayTitles.length);
    expect(texts(rows[2], 'td').slice(1)).toEqual([
      'not kept',
      '',
      '',
      '',
      '',
      '',
      '0.0 avg, 3 at most, of 3',
      '0.0 avg, 4 at most',
    ]);
    // Pressing Routes lists them, the slowest on average first.
    act(() => tile('Routes').click());
    expect(tile('Routes').getAttribute('aria-expanded')).toBe('true');
    const routes = load.querySelector('table[aria-label="Routes asked of"]') as HTMLElement;
    expect(texts(routes, 'th')).toEqual(['Method', 'Route', 'Requests', 'Failed', 'Answer', 'Longest']);
    const routeTitles = [...routes.querySelectorAll('tbody tr')[0].querySelectorAll('td')].map((td) => td.getAttribute('title') ?? '');
    expect(routeTitles.slice(1).every((title) => title.length > 0)).toBe(true);
    expect(new Set(routeTitles.slice(1)).size).toBe(routeTitles.length - 1);
    expect([...routes.querySelectorAll('tbody tr')].map((row) => texts(row, 'td'))).toEqual([
      ['GET', '/api/v1/items', '4000', '2 + 1 given up', '1.8 s', '9.8 s'],
      ['GET', '/api/v1/works/{work}', '9000', '0', '100 ms', '700 ms'],
      ['POST', '/api/v1/works/{work}/acts', '1000', '0', '100 ms', '400 ms'],
    ]);
  });

  it('says that the engine kept no sample and why, never as no requests or no processor', async () => {
    const s = sources();
    s.system.loadSystem = async (weeks) => {
      const system = fixtureSystem(weeks);
      const days = system.load!.days.map((day) => ({ ...day, recorded: null }));
      return { ...system, load: { days, routes: [], unreadable: 'the engine keeps no samples of its load' } };
    };
    const { container } = draw(<SystemView period="4w" />, s);
    await settle();
    const load = part(container, 'Load');
    expect(texts(load, 'p.warn-text')).toEqual(["The samples of the engine's load could not be read: the engine keeps no samples of its load."]);
    const values = [...load.querySelectorAll('.tile')].map((t) => t.querySelector('.tile-value')?.firstChild?.textContent);
    expect(values).toEqual(['not kept', 'not kept', 'not kept', 'not kept', '0']);
    const tile = [...load.querySelectorAll('.tile')].find((t) => t.querySelector('.label')?.textContent === 'Routes') as HTMLElement;
    act(() => tile.click());
    expect(texts(load, 'p.small')).toContain('No route was asked of in the sampled minutes.');
  });

  it('lists the latest fourteen days and says how many more there are', async () => {
    const s = sources();
    s.system.loadSystem = async (weeks) => {
      const system = fixtureSystem(weeks);
      const first = system.load!.days[0];
      const days = Array.from({ length: 20 }, (_, n) => ({ ...first, day: first.day - n * 86_400_000 }));
      return { ...system, load: { ...system.load!, days } };
    };
    const { container } = draw(<SystemView period="4w" />, s);
    await settle();
    const load = part(container, 'Load');
    expect(tableUnder(load, 'Day by day').querySelectorAll('tbody tr')).toHaveLength(14);
    expect(texts(load, 'p.small')).toContain('and 6 more days, the earliest');
  });

  it('says that no slots were kept where the engine kept none, and that no job said how long it waited, never as nothing', async () => {
    const s = sources();
    s.system.loadSystem = async (weeks) => {
      const system = fixtureSystem(weeks);
      const waited = system.waited!;
      return {
        ...system,
        waited: {
          ...waited,
          unseparated: { stops: 0, totalMs: 0, medianMs: null, longestMs: null },
          uncounted: 0,
          ci: { ...waited.ci, jobs: 0, queuedMedianMs: null, queuedLongestMs: null },
          occupancy: { ...waited.occupancy, slots: null, recorded: false },
        },
      };
    };
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const waited = part(container, 'Waited');
    const tile = (label: string) =>
      [...waited.querySelectorAll('.tile')].find((t) => t.querySelector('.label')?.textContent === label) as HTMLElement;
    expect(tile('Job in the queue').querySelector('.tile-value')?.textContent?.trim()).toBe('not kept');
    expect(tile('Slots held').querySelector('.tile-more')?.textContent?.trim()).toBe('3 at most, of not kept');
    expect(tile('Slots held').getAttribute('title')).toContain('only from the time it began to');
    // Only what holds for every span is said.
    expect(texts(waited, 'p.small')).toEqual([
      "A work's time starts at its first release or first round, whichever came first.",
    ]);
  });

  it('says of a week that the slots were kept for only part of it, and counts a single job as one job', async () => {
    const s = sources();
    s.system.loadSystem = async (weeks) => {
      const system = fixtureSystem(weeks);
      const waited = system.waited!;
      return {
        ...system,
        // The weeks are given latest first: the oldest week of the span began before the engine kept the slots.
        weeks: system.weeks.map((w, i) =>
          i === system.weeks.length - 1 && w.waited
            ? { ...w, waited: { ...w.waited, occupancy: { ...w.waited.occupancy, slots: 3, recorded: false } } }
            : w,
        ),
        waited: { ...waited, ci: { ...waited.ci, jobs: 1 } },
      };
    };
    const { container } = draw(<SystemView period="4w" />, s);
    await settle();
    const waited = part(container, 'Waited');
    const rows = [...tableUnder(waited, 'Week by week').querySelectorAll('tbody tr')];
    const taking = (row: Element) => row.querySelectorAll('td')[7] as HTMLElement;
    // Slots held is the eighth cell of a row, after the week, the five causes and CI.
    const [latest, oldest] = [rows[0], rows[rows.length - 1]];
    expect(rows).toHaveLength(4);
    expect(taking(oldest).textContent?.trim()).toBe('0.0 avg, 3 at most, of 3 (kept in part)');
    expect(taking(oldest).getAttribute('title')).toContain('only from the time it began to');
    expect(taking(latest).textContent?.trim()).toBe('2.4 avg, 3 at most, of 3');
    expect(taking(latest).getAttribute('title')).not.toContain('only from the time it began to');
    const queue = [...waited.querySelectorAll('.tile')].find(
      (t) => t.querySelector('.label')?.textContent === 'Job in the queue',
    ) as HTMLElement;
    expect(queue.querySelector('.tile-more')?.textContent?.trim()).toBe('longest 3m 0s · 1 job');
  });

  it("shows what each project spent before the cells and the models, the costliest first as given, each project's share of the totals, which count every project", async () => {
    const s = sources();
    const byProject: ProjectSpent[] = [
      { project: 'wf-agents', spent: spending(3_000_000, 12, 3_600_000) },
      { project: 'Whitefoot', spent: spending(1_000_000, 5, 600_000) },
      { project: null, spent: spending(500_000, 2, 90_000) },
    ];
    s.system.loadSystem = async (weeks) => ({ ...fixtureSystem(weeks), spent: spending(4_500_000, 19, 4_290_000), byProject });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const spent = part(container, 'Spent');
    expect(texts(spent, 'h4')).toEqual(['By project', 'By cell', 'By model', 'The costliest works']);
    const table = tableUnder(spent, 'By project');
    expect(texts(table, 'thead th')).toEqual(['Project', 'Rounds', 'Under way', 'Cost', 'Share']);
    expect(texts(table, 'thead th.num')).toEqual(['Rounds', 'Under way', 'Cost', 'Share']);
    const rows = [...table.querySelectorAll('tbody tr')].map((r) => texts(r, 'td'));
    expect(rows).toEqual([
      ['wf-agents', '12', '1h 0m', '$3.00', '67%'],
      ['Whitefoot', '5', '10m 0s', '$1.00', '22%'],
      ['none', '2', '1m 30s', '$0.50', '11%'],
    ]);
    // A project by its name in the monospace, whole on the pointer's tip; the items of none muted, saying why.
    const names = [...table.querySelectorAll('tbody td:first-child > span')];
    expect(names[0].classList.contains('mono')).toBe(true);
    expect(names[0].getAttribute('title')).toBe('wf-agents');
    expect(names[2].classList.contains('muted')).toBe(true);
    expect(names[2].getAttribute('title')).toBe('Items added before items had projects belong to none');
    // The totals at the top are over every project.
    const cost = [...spent.querySelectorAll('.tile')].find((t) => t.querySelector('.label')?.textContent === 'Cost');
    expect(cost?.querySelector('.tile-value')?.textContent).toBe('$4.50');
  });

  it('shows the one project as all of what was spent, and no table by project where nothing was spent', async () => {
    const s = sources();
    const one = spending(2_000_000, 7, 60_000);
    s.system.loadSystem = async (weeks) => ({ ...fixtureSystem(weeks), spent: one, byProject: [{ project: 'wf-agents', spent: one }] });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const rows = [...tableUnder(part(container, 'Spent'), 'By project').querySelectorAll('tbody tr')];
    expect(rows.map((r) => texts(r, 'td'))).toEqual([['wf-agents', '7', '1m 0s', '$2.00', '100%']]);
    s.system.loadSystem = async (weeks) =>
      withWhole({ ...fixtureSystem(weeks), spent: spending(0, 0, 0), byProject: [], byWork: [] });
    const none = draw(<SystemView period="4w" />, s);
    await settle();
    expect(texts(part(none.container, 'Spent'), 'h4')).not.toContain('By project');
  });

  it("names the project of each round's item among the rounds under way, and none, muted, for an item of none", async () => {
    const s = sources();
    const items = fixtureItems();
    const base = items.items.find((i) => i.work.now.kind === 'round') as Item;
    expect(base.project).not.toBeNull();
    const clones = [
      { ...base, number: 1600, project: 'Whitefoot', work: { ...base.work, number: 600 } },
      { ...base, number: 1601, project: null, work: { ...base.work, number: 601 } },
    ];
    s.works.loadItems = async () => ({ ...items, items: [...items.items, ...clones] });
    const { container } = draw(<SystemView period="week" />, s);
    await settle();
    const under = part(container, 'Now').querySelectorAll('table')[0];
    expect(texts(under, 'thead th')).toEqual(['Work', 'Item', 'Project', 'Cell', 'Since', ...CALLS]);
    expect(texts(under, 'thead th.num')).toEqual(CALLS);
    const project = (work: number) => rowOf(container, work).querySelectorAll('td')[2].querySelector('span') as HTMLElement;
    expect([base.work.number, 600, 601].map((w) => project(w).textContent)).toEqual([base.project, 'Whitefoot', 'none']);
    expect(project(600).classList.contains('mono')).toBe(true);
    expect(project(601).classList.contains('muted')).toBe(true);
    expect(project(601).getAttribute('title')).toBe('Items added before items had projects belong to none');
  });

  it('spends, in the fixtures, over as many projects as the address asks for, else three and the items of none, adding up to what was spent', async () => {
    const added = (list: ProjectSpent[]) =>
      list.reduce(
        (sum, p) => ({
          usdMicros: sum.usdMicros + p.spent.usdMicros,
          inputTokens: sum.inputTokens + p.spent.inputTokens,
          cacheWrittenTokens: sum.cacheWrittenTokens + p.spent.cacheWrittenTokens,
          unsplitTokens: sum.unsplitTokens + p.spent.unsplitTokens,
          cachedTokens: sum.cachedTokens + p.spent.cachedTokens,
          outputTokens: sum.outputTokens + p.spent.outputTokens,
          workingMs: sum.workingMs + p.spent.workingMs,
          rounds: sum.rounds + p.spent.rounds,
        }),
        spending(0, 0, 0),
      );
    const where = window.location.href;
    try {
      for (const [address, named, none] of [
        ['/?fixtures', 3, 1],
        ['/?fixtures&projects=1', 1, 0],
        ['/?fixtures&projects=12', 12, 0],
      ] as const) {
        window.history.replaceState(null, '', address);
        const system = await FIXTURES.loadSystem([Date.now()]);
        const projects = system.byProject.map((p) => p.project);
        expect(projects.filter((p) => p !== null), address).toHaveLength(named);
        expect(new Set(projects).size, address).toBe(projects.length);
        expect(projects.filter((p) => p === null), address).toHaveLength(none);
        expect(added(system.byProject), address).toEqual(system.spent);
        const costs = system.byProject.map((p) => p.spent.usdMicros);
        expect(costs, address).toEqual([...costs].sort((a, b) => b - a));
      }
    } finally {
      window.history.replaceState(null, '', where);
    }
    // With one project asked for, the project of the works' fixtures' round under way is that one alone.
    const running = fixtureItems(1).items.find((i) => i.work.now.kind === 'round');
    expect(fixtureSystem([Date.now()], 1).byProject.map((p) => p.project)).toEqual([running?.project]);
  });
});
