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
    quick: [],
    finals: [],
    waiting: [],
    batches: [],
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
    expect(chart.querySelectorAll('.chart-guide[data-group="work"]')).toHaveLength(2);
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
    step('work-points');
    expect(at('merge-read').textContent).toContain('40 lines · +30 / −10');
    expect(guide('merge')).not.toBe(work);
    expect(guide('work-points')).toBe(guide('merge'));
    step('merge');
    for (const id of ['work-selection', 'merge-read', 'work-detail']) expect(at(id).textContent).toContain('W1');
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

it('follows the visible builder independently and shows what the merge queue runs on it', async () => {
  const frame = document.body.appendChild(document.createElement('div'));
  frame.className = 'view';
  const root = createRoot(frame);
  let opened = 0;
  let closed = 0;
  let send: (data: unknown) => void = () => { throw new Error('No stream'); };
  const source = {
    ...reports,
    machineStream: () => {
      opened++;
      const stream = { close: () => closed++ } as unknown as EventSource;
      send = (data) => stream.onmessage!.call(stream, new MessageEvent('message', { data: JSON.stringify(data) }));
      return stream;
    },
    loadChartPage: async (): Promise<ChartPage> => ({
      first: from, from, until, works: [merged(1, until - hour)], load: [], load_error: null,
    }),
  };
  const render = (active: boolean) => root.render(
    <SourceContext.Provider value={FIXTURES}>
      <SystemSourceContext.Provider value={source}>
        <SystemView period="week" active={active} />
      </SystemSourceContext.Provider>
    </SourceContext.Provider>,
  );
  const reading = (ago: number) => ({
    at: until - ago, threads: 8, cpu: 55, load: 4, used: 6e9, total: 12e9, stalled: true,
    wait: 2, read: 4e6, written: 7e6, free: 120e9,
  });
  const checks = [true, false, null].map((passed, i) => ({
    asked: until - (i + 1) * 600000, work: 10 + i, kind: 'named', waited: 60000, ran: 120000, passed,
  }));
  const empty = { since: until - 900000, samples: [], checks: [], running: [] };
  try {
    render(true);
    await expect.poll(() => opened).toBe(1);
    const shadow = Array.from(frame.children).find((el) => el.shadowRoot)!.shadowRoot!;
    const live = shadow.getElementById('machines')!;
    const activity = shadow.getElementById('activity')!;
    send({ now: until, machines: { builder: empty } });
    expect(live.nextElementSibling!.id).toBe('by-time');
    expect(live.textContent).toContain('Reading since');
    expect(live.textContent).toContain('no reading');
    const data = { ...empty, samples: [reading(800000), reading(798000), reading(2000), reading(0)], checks };
    send({ now: until, machines: { builder: data, other: empty } });
    expect(live.querySelectorAll('section')).toHaveLength(2);
    const builder = live.querySelector('section')!;
    expect(builder.textContent).toContain('builder · 8 threads');
    expect(builder.textContent).toContain('55.0%');
    expect(builder.querySelectorAll('.sample-gap')).toHaveLength(2);
    expect(builder.querySelectorAll('path[fill="var(--measure)"]')).toHaveLength(2);
    const runs = () => Array.from(builder.querySelectorAll('rect[height="6"]'));
    expect(runs().map((run) => run.getAttribute('fill'))).toEqual(['var(--muted)', 'var(--red)', 'var(--green)']);
    // The wait stands before the run, half as long here.
    const wait = builder.querySelectorAll('rect[height="2"]')[1];
    expect(Number(wait.getAttribute('width'))).toBeCloseTo(Number(runs()[1].getAttribute('width')) / 2);
    const point = (mark: Element) => {
      const box = mark.getBoundingClientRect();
      mark.dispatchEvent(new PointerEvent('pointermove', {
        bubbles: true, clientX: box.left + box.width / 2, clientY: box.top + box.height / 2,
      }));
    };
    const detail = builder.querySelector('.read')!;
    point(runs()[1]);
    expect(detail.querySelector('a')?.getAttribute('href')).toBe('/#/works/11');
    for (const words of ['Named checks', 'failed', '1m 0s waited', '2m 0s ran']) expect(detail.textContent).toContain(words);
    const whole = { ...checks[0], kind: 'whole', work: 20, ran: 300000, passed: null };
    send({ name: 'builder', span: { ...whole, ran: 0 }, active: true });
    expect(runs()).toHaveLength(4);
    point(runs()[3]);
    expect(detail.textContent).toContain('Whole checks');
    expect(detail.textContent).toContain('9m 0s running');
    expect(detail.querySelector('a')?.textContent).toBe('W20');
    send({ name: 'builder', span: { ...whole, ran: 0 }, active: false });
    send({ name: 'builder', check: { ...whole, passed: true } });
    expect(runs()[3].getAttribute('fill')).toBe('var(--green)');
    point(runs()[3]);
    expect(detail.textContent).toContain('5m 0s ran');
    // What a row means shows while its name is pointed at, and stays as the next reading draws the chart again.
    const named = Array.from(builder.querySelectorAll('.label')).find((name) => name.textContent === 'Named checks')!;
    point(named);
    expect(detail.textContent).toContain('while it mends a batch');
    const first = activity.querySelector('svg')!.firstChild;
    send({ name: 'builder', sample: { ...reading(0), cpu: 75 } });
    expect(detail.textContent).toContain('while it mends a batch');
    expect(wait.getAttribute('fill')).toBe('var(--muted)');
    expect(builder.textContent).toContain('75.0%');
    expect(activity.querySelector('svg')!.firstChild).toBe(first);
    render(false);
    await expect.poll(() => closed).toBe(1);
    render(true);
    await expect.poll(() => opened).toBe(2);
    send({ now: until, machines: {} });
    expect(live.childElementCount).toBe(0);
    expect(closed).toBe(2);
  } finally {
    root.unmount();
    frame.remove();
  }
  expect(closed).toBe(opened);
});

it('draws the checks of works and the merge queue on the shared time, and says what a mark is', async () => {
  const minute = 60000;
  const work = merged(1, until - 2 * hour);
  work.pull_url = 'https://github.com/example/sample/pull/7';
  // Forty short checks and one of forty minutes: the long one stands above the scale.
  work.quick = Array.from({ length: 40 }, (_, i) => {
    const ended = from + hour + i * 10 * minute;
    return [ended, ended - 3 * minute, minute];
  });
  work.quick.push([until - 3 * hour, until - 3 * hour - 40 * minute, 0]);
  work.finals = [
    [until - 6 * hour, until - 6 * hour - 8 * minute, 2 * minute, false],
    [until - 5 * hour, until - 5 * hour - 12 * minute, 0, true],
  ];
  const queue: ChartPage['works'][number] = {
    ...merged(9, until), merged: null, charges: [], agents: [], issues: [], checks: [], running: [],
    waiting: [[from, 1], [until - 4 * hour, 3], [until - 3 * hour, 0]],
    batches: [{
      number: 4, from: until - 3 * hour, until: until - 2 * hour, works: [[1, 7], [2, null], [3, 8]],
      course: [
        [until - 3 * hour, until - 3 * hour + 10 * minute, 'failed'],
        [until - 3 * hour + 10 * minute, until - 2 * hour - 10 * minute, 'agent'],
        [until - 2 * hour - 10 * minute, until - 2 * hour, 'passed'],
      ],
    }],
  };
  const frame = document.body.appendChild(document.createElement('div'));
  frame.className = 'view';
  const root = createRoot(frame);
  const source = {
    ...reports,
    loadChartPage: async (): Promise<ChartPage> => ({
      first: from, from, until, works: [work, queue], load: [], load_error: null,
    }),
  };
  try {
    root.render(
      <SourceContext.Provider value={FIXTURES}>
        <SystemSourceContext.Provider value={source}>
          <SystemView period="week" />
        </SystemSourceContext.Provider>
      </SourceContext.Provider>,
    );
    const charts = () => Array.from(frame.children).find((el) => el.shadowRoot)?.shadowRoot;
    await expect.poll(() => charts()?.getElementById('work-checks')?.textContent).toContain('41 checks');
    const chart = charts()!;
    const at = (id: string) => chart.getElementById(id)!;
    expect(at('ci').closest('.chart-group')!.id).toBe('by-time');
    const checks = at('work-checks');
    for (const words of ['1 over 5m', '3m 0s', '2 checks · 1 failed', '10m 0s']) expect(checks.textContent).toContain(words);
    const axis = checks.querySelector<SVGGElement>('.time-axis')!;
    const x = (time: number) =>
      checks.getBoundingClientRect().left + Number(axis.dataset.left) + (Number(axis.dataset.width) * (time - from)) / (until - from);
    const event = (id: string, type: string, time: number, y: number) => {
      const svg = at(id).querySelector('svg')!;
      svg.dispatchEvent(new PointerEvent(type, {
        bubbles: true, clientX: x(time), clientY: svg.getBoundingClientRect().top + y,
      }));
    };
    // The mark above the scale stands at its top edge.
    event('work-checks', 'pointermove', until - 3 * hour, 14);
    const read = at('work-checks-read');
    for (const words of ['W1', 'Quick check 40m 0s', '0s waiting']) expect(read.textContent).toContain(words);
    const queued = at('merge-queue').querySelector('svg')!;
    // The line drops where the batch starts.
    const waiting = queued.querySelector('path[stroke="var(--measure)"]')!.getAttribute('d')!;
    const batch = queued.querySelector('rect[fill="var(--red)"]')!;
    expect(waiting).toContain('H' + batch.getAttribute('x') + 'V58');
    expect(queued.querySelector('.val')!.textContent).toBe('3');
    event('merge-queue', 'click', until - 2.5 * hour, 95);
    const said = at('merge-queue-read');
    for (const words of ['Batch 4 · 3 works', 'check failed 10m 0s → agent 40m 0s → check passed 10m 0s']) {
      expect(said.textContent).toContain(words);
    }
    const links = Array.from(said.querySelectorAll('a'), (a) => a.getAttribute('href'));
    expect(links).toEqual([
      '/#/works/1', 'https://github.com/example/sample/pull/7', '/#/works/2', '/#/works/3',
      'https://github.com/example/sample/pull/8',
    ]);
    // What was clicked stays while the pointer goes to its links.
    event('merge-queue', 'pointermove', from + hour, 95);
    expect(said.textContent).toContain('Batch 4');
    // The section shares the cursor of the charts by time.
    const guide = (id: string) => at(id).querySelector<SVGGElement>('.chart-guide')!.dataset.x;
    expect(guide('merge-queue')).toBe(guide('activity'));
    expect(guide('work-checks')).toBe(guide('activity'));
  } finally {
    root.unmount();
    frame.remove();
  }
});
