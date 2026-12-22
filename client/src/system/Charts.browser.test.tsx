// A real layout is needed for the guide positions. Two far apart merges must
// remain connected. Moving either cursor leaves the other group alone.
import '../styles/tokens.css';
import '../styles/parts.css';
import { createRoot } from 'react-dom/client';
import { expect, it } from 'vitest';
import { SourceContext, FIXTURES } from '../works/source';
import { SystemSourceContext, FIXTURES as reports } from './api';
import type { ChartPage } from './series';
import { SystemView } from './SystemView';

const hour = 3600000;
const until = Date.UTC(2025, 1, 3, 12);
const from = until - 24 * hour;
const spent = {
  usdMicros: 1200000,
  inputTokens: 7,
  cacheWrittenTokens: 2,
  unsplitTokens: 0,
  cachedTokens: 21,
  outputTokens: 4,
  workingMs: 4000,
  rounds: 1,
};
function merged(work: number, at: number): ChartPage['works'][number] {
  return {
    work,
    item: work,
    project: 'Sample',
    pull_url: null,
    merged: {
      at,
      pull: work,
      queue: 5000,
      fast: [4500],
      full: 65000,
      spent,
      elapsed: 80000,
      delivery: 75000,
      agent: 4000,
      programs: ['codex'],
      compactions: work - 1,
    },
    charges: [[at, 1200000, 9, work - 1, 1, 0, 4, 0]],
    // The second round's tokens are not all counted: it gives no share read from the cache.
    agents: [
      [at, 'codex', 21, 9, 6, work - 1, null, true, true],
      [at, 'codex', 0, 1000, 6, 0, null, true, false],
    ],
    issues: [[at, 1, 1, 'E1', 1200000, null, ['missing']]],
    checks: [[at, false, [], null]],
    running: [[at - 4000, at]],
    waits: [],
  };
}

it('keeps the System time and work guides independent across reports', async () => {
  const data: ChartPage = {
    first: from - 24 * hour,
    from,
    until,
    works: [merged(1, from + hour), merged(2, until - 25 * 60000), merged(3, until - hour / 4)],
    load: [],
    load_error: null,
  };
  // The cursor starts half an hour before the end. In five minutes W2 runs
  // throughout and W3 runs for half. W2 runs for two minutes in the prior step.
  const cursor = until - hour / 2;
  data.works[1].running = [[cursor - 120000, cursor + 300000]];
  data.works[2].running = [[cursor + 60000, cursor + 210000]];
  // An additional charge in the last hour is independent of when a work merged.
  data.works[0].charges.push([until - 1, 200, 3, 0, 0, 0, 2, 1]);
  const base = (await FIXTURES.loadItems()).items[0];
  const items = [
    [19, 3],
    [30, 10],
    [12, 4],
  ].map(([added, removed], i) => ({
    ...base,
    number: i + 1,
    work: { ...base.work, number: i + 1, item: i + 1, changed: { files: 1, added, removed }, lookFailed: null },
  }));
  const works = { ...FIXTURES, loadItems: async () => ({ items }) };
  const frame = document.body.appendChild(document.createElement('div'));
  frame.className = 'view';
  const root = createRoot(frame);
  const source = {
    ...reports,
    loadChartPage: async (start?: number, before?: number): Promise<ChartPage> => {
      if (start === undefined || before === undefined) return data;
      return { ...data, from: start, until: before, works: [] };
    },
  };
  try {
    root.render(
      <SourceContext.Provider value={works}>
        <SystemSourceContext.Provider value={source}>
          <SystemView period="week" />
        </SystemSourceContext.Provider>
      </SourceContext.Provider>,
    );
    const charts = () => Array.from(frame.children).find((el) => el.shadowRoot)?.shadowRoot;
    await expect
      .poll(
        () => frame.querySelector('[role="alert"]')?.textContent || charts()?.getElementById('merge-read')?.textContent,
      )
      .toContain('W3');
    const chart = charts()!;
    const at = (id: string) => chart.getElementById(id)!;
    const step = (id: string) =>
      at(id).dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
    const guide = (id: string) => at(id).querySelector<SVGGElement>('.chart-guide')!.dataset.x;
    await expect.poll(() => at('merge-read').textContent).toContain('16 lines · +12 / −4');
    expect(at('merge-read').textContent).toContain('9 uncached in / 4 out');
    expect(at('activity-read').textContent).toContain('+42 / −14');
    expect(at('activity-read').textContent).toContain('31 tokens');
    expect(at('activity-cursor').textContent).toContain('56');
    expect(at('activity-read').textContent).toContain('1.5 running on average');
    expect(at('activity-cursor').textContent).toContain('1.5');
    expect(at('work-selection').textContent).toContain('W3');
    const selection = at('time-selection').textContent;
    expect(at('ci-plot').querySelectorAll('path.curve')).toHaveLength(3);
    expect(chart.querySelectorAll('.chart-guide[data-group="work"]')).toHaveLength(3);
    expect(at('merge-plot').innerHTML).not.toContain('NaN');
    // The axis of the cache hit starts just below the 70% of the counted rounds.
    expect(at('usage-trends').textContent).toContain('65%');
    const curves = at('merge-plot').querySelectorAll('path.curve');
    expect(curves).toHaveLength(5);
    for (const curve of curves) expect(curve.getAttribute('d')).toMatch(/^M[^M]*L/);
    // Even when the owner changes the accent, the selected work and time
    // stand out from the data in dark mode. Keep the four series distinct.
    const doc = document.documentElement;
    const theme = doc.getAttribute('data-theme');
    try {
      doc.dataset.theme = 'dark';
      const fixed = chart.querySelectorAll('.chart-guide .solid');
      for (const line of fixed) expect(getComputedStyle(line).stroke).toBe('rgb(255, 255, 255)');
      for (const mode of ['dark', 'light']) {
        doc.dataset.theme = mode;
        const strokes = Array.from(
          at('issue-plot').querySelectorAll('path.curve'),
          (line) => getComputedStyle(line).stroke,
        );
        expect(new Set(strokes).size).toBe(4);
      }
    } finally {
      if (theme === null) doc.removeAttribute('data-theme');
      else doc.setAttribute('data-theme', theme);
    }
    const time = guide('activity');
    const work = guide('merge');
    step('activity');
    expect(guide('activity')).not.toBe(time);
    expect(at('time-selection').textContent).not.toBe(selection);
    expect(at('activity-read').textContent).toContain('0.4 running on average');
    expect(guide('merge')).toBe(work);
    const selected = guide('activity');
    step('ci');
    expect(at('merge-read').textContent).toContain('40 lines · +30 / −10');
    expect(at('ci-read').textContent).toContain('W2');
    expect(guide('merge')).not.toBe(work);
    expect(guide('ci')).toBe(guide('merge'));
    step('merge');
    for (const id of ['work-selection', 'merge-read', 'ci-read', 'work-detail']) expect(at(id).textContent).toContain('W1');
    expect(guide('activity')).toBe(selected);
    at('more-details').click();
    await expect.poll(() => frame.querySelector<HTMLElement>('.view-line button')?.textContent).toBe('Charts');
    frame.querySelector<HTMLElement>('.view-line button')!.click();
    await expect.poll(() => chart.host.getBoundingClientRect().width).toBeGreaterThan(0);
    expect(guide('activity')).toBe(selected);
    expect(at('work-detail').textContent).toContain('W1');
    at('time-before').click();
    expect(at('until').getAttribute('datetime')).toBe(new Date(from).toISOString());
    expect(at('from').getAttribute('datetime')).toBe(new Date(data.first).toISOString());
    expect(at('merge-plot').textContent).toContain('No engine merges');
    expect(at('work-selection').textContent).toBe('');
    expect(at('activity-read').textContent).toContain('0.0 running on average');
    at('time-after').click();
    expect(at('until').getAttribute('datetime')).toBe(new Date(until).toISOString());
    expect(at('from').getAttribute('datetime')).toBe(new Date(from).toISOString());
    expect(at('work-detail').textContent).toContain('W1');
    // W1 has a charge whose tokens are not all counted: the peak of the input tokens is at least what it says.
    at('show-ledger').click();
    at('usage').querySelectorAll('button')[1].click();
    await expect.poll(() => at('ranks').textContent).toMatch(/Peak ≥\d/);
  } finally {
    root.unmount();
    frame.remove();
  }
});
