// GET /api/v1/system/charts. Time is Unix milliseconds. Each page excludes its right edge.
// Keep names on the fixed columns at the boundary with crates/web/src/system/charts.rs.
import type { Spent } from '../works-api';
import { SYSTEM_TIMELINE as words } from '../works/words';

interface Merge {
  at: number;
  pull: number | null;
  spent: Spent;
  elapsed: number | null;
  delivery: number | null;
  agent: number | null;
  programs: string[];
  compactions: number;
}

/// What was done for a batch, from its start to its end; none while it goes on.
export type Course = [from: number, until: number | null, step: 'agent' | 'passed' | 'failed' | 'unjudged'];
interface Batch {
  number: number;
  from: number;
  until: number | null;
  works: [work: number, pull: number | null][];
  course: Course[];
}

interface WorkSeries {
  work: number;
  item: number;
  project: string | null;
  pull_url: string | null;
  merged: Merge | null;
  charges: [
    time: number,
    cost: number,
    input: number,
    compactions: number,
    rounds: number,
    unpriced: number,
    output: number,
    uncounted: number,
  ][];
  agents: [
    end: number,
    program: string,
    cached: number,
    fresh: number,
    added: number | null,
    compactions: number,
    change: string | null,
    known: boolean,
    counted: boolean,
  ][];
  issues: [
    time: number,
    run: number,
    round: number,
    cell: string,
    cost: number | null,
    failure: string | null,
    reasons: string[],
  ][];
  checks: [time: number, full: boolean, failed: string[], run: number | null][];
  quick: [ended: number, asked: number, waited: number][];
  finals: [ended: number, asked: number, waited: number, failed: boolean][];
  waiting: [time: number, works: number][];
  batches: Batch[];
  running: [number, number][];
  waits: [number, number, string | null][];
}

interface MachineCheck {
  work: number;
  kind: 'named' | 'whole';
  asked: number;
  waited: number;
  ran: number | null;
  passed: boolean | null;
}

// The sample ends at the same time as the engine minute. CPU, load and wait are hundredths.
type Minute = [
  end: number, cpu: number, peakCpu: number, load: number, threads: number, used: number, total: number,
  stalled: number, wait: number, peakWait: number, read: number, written: number, free: number, readings: number,
];

interface MachinePage {
  since: number | null;
  minutes: Minute[];
  checks: MachineCheck[];
}

export interface ChartPage {
  machines: Record<string, MachinePage>;
  first: number;
  from: number;
  until: number;
  works: WorkSeries[];
  load: number[][];
  load_error: string | null;
}
export type ChartReader = (from?: number, before?: number) => Promise<ChartPage>;

const day = 86_400_000;
type Amount = number | null;
type Incident = [number, number, number, number, number, string, Amount, string, Amount];
type Agent = [number, number, string, number, number, Amount, number, string | null, boolean, boolean];
type Checked = [ended: number, work: number, took: number, waited: number, failed: boolean];
type Wait = [number, number, string, number];

// The server cuts intervals at page edges. Join adjoining pieces of the same wait once.
function waitsInOrder(waits: Wait[]) {
  waits.sort((a, b) => a[3] - b[3] || a[0] - b[0]);
  const joined: Wait[] = [];
  for (const entry of waits) {
    const last = joined.at(-1);
    if (last && last[3] === entry[3] && last[2] === entry[2] && last[1] === entry[0]) last[1] = entry[1];
    else joined.push(entry);
  }
  return joined;
}

function reading(row: Minute, cut: number, span: number) {
  const [at, cpu, peakCpu, load, threads, used, total, stalled, wait, peakWait, read, written, free, count] = row;
  return {
    start: at - cut - span, end: at - cut, cpu: cpu / 100, peakCpu: peakCpu / 100, load: load / 100,
    threads, used, total, stalled, wait: wait / 100, peakWait: peakWait / 100, read, written, free, count,
  };
}

export interface Builder {
  since: number | null;
  minutes: ReturnType<typeof reading>[];
  checks: MachineCheck[];
}

function builders(pages: ChartPage[], cut: number) {
  const machines = new Map<string, Builder>();
  const seen = new Set<string>();
  for (const page of pages) {
    const spans = new Map(page.load.map(([end, span]) => [end, span]));
    for (const [name, data] of Object.entries(page.machines)) {
      let machine = machines.get(name);
      if (!machine) {
        machine = { since: data.since === null ? null : data.since - cut, minutes: [], checks: [] };
        machines.set(name, machine);
      }
      for (const row of data.minutes) {
        const span = spans.get(row[0]);
        if (span === undefined) throw new Error(words.invalid);
        machine.minutes.push(reading(row, cut, span));
      }
      for (const check of data.checks) {
        // Only the latest page knows what still runs. A finished bar can cross several pages.
        if (check.ran === null && page !== pages[0]) continue;
        const key = JSON.stringify([name, check.work, check.kind, check.asked, check.waited]);
        if (seen.has(key)) continue;
        seen.add(key);
        machine.checks.push({ ...check, asked: check.asked - cut });
      }
    }
  }
  for (const machine of machines.values()) {
    const minutes = machine.minutes.sort((a, b) => a.end - b.end);
    // The engine measures the span at the timer and stamps it when the loop takes it.
    // Ignore small differences between those clocks, keeping a missing minute as a gap.
    for (let i = 1; i < minutes.length; i++) {
      const previous = minutes[i - 1].end;
      if (Math.abs(minutes[i].start - previous) < 1000) minutes[i].start = previous;
    }
  }
  return machines;
}

// Pages run from newest to oldest. Use one origin for every plot, including older reads.
export function seriesFor(pages: ChartPage[]) {
  const cut = pages[0].until;
  const projects: string[] = [];
  const works: Record<number, [number, number]> = {};
  const repositories: Record<number, string> = {};
  const mergedPrograms: Record<number, [number, number]> = {};
  const merges: Amount[][] = [],
    charges: number[][] = [],
    agents: Agent[] = [],
    issues: Incident[] = [],
    ciEvents: number[][] = [],
    load: number[][] = [];
  const quick: Checked[] = [],
    finals: Checked[] = [],
    waiting: [time: number, root: number, works: number][] = [];
  const batches = new Map<string, Batch & { root: number }>();
  const waits: Wait[] = [],
    events: [number, number, number][] = [];
  let loadError: string | null = null;
  for (const page of pages) {
    if (page.load_error) loadError = page.load_error;
    for (const [t, ...sample] of page.load) load.push([t - cut, ...sample]);
    for (const entry of page.works) {
      const { work: w, merged: m } = entry;
      // default: records from before projects were named belong to a separate group.
      const project = entry.project ?? words.noProject;
      if (!projects.includes(project)) projects.push(project);
      const index = projects.indexOf(project);
      works[w] = [index, entry.item];
      const repo = entry.pull_url?.match(/^(https:\/\/github\.com\/[\w.-]+\/[\w.-]+)\/pull\/\d+$/);
      if (repo) repositories[w] = repo[1];
      for (const [a, b] of entry.running) events.push([a - cut, index, 1], [b - cut, index, -1]);
      for (const [a, b, why] of entry.waits) {
        // default: some older versions did not distinguish the causes.
        waits.push([a - cut, b - cut, why ?? words.unknown, w]);
      }
      for (const [t, ...row] of entry.charges) charges.push([t - cut, w, ...row]);
      for (const [t, ...row] of entry.agents) agents.push([t - cut, w, ...row]);
      for (const [t, run, round, cell, cost, failure, reasons] of entry.issues) {
        const cause = failure === null ? reasons.join(', ') : failure;
        issues.push([t - cut, failure === null ? 1 : 0, w, run, round, cause, cost, cell, null]);
      }
      for (const [t, full, failed, run] of entry.checks) {
        ciEvents.push([t - cut, Number(full), w]);
        if (failed.length) issues.push([t - cut, full ? 3 : 2, w, 0, 0, words.ci, null, failed.join(', '), run]);
      }
      for (const [t, asked, waited] of entry.quick) quick.push([t - cut, w, t - asked, waited, false]);
      for (const [t, asked, waited, failed] of entry.finals) finals.push([t - cut, w, t - asked, waited, failed]);
      for (const [t, n] of entry.waiting) waiting.push([t - cut, w, n]);
      for (const batch of entry.batches) {
        // Every page a batch reaches gives it whole. The newest page read it last.
        const key = w + '/' + batch.number;
        if (batches.has(key)) continue;
        const end = (t: number | null) => (t === null ? null : t - cut);
        const course = batch.course.map(([a, b, step]): Course => [a - cut, end(b), step]);
        batches.set(key, { ...batch, root: w, from: batch.from - cut, until: end(batch.until), course });
      }
      if (!m) continue;
      const { spent: s } = m;
      // default: the engine omits the unpriced count when all charges have a price.
      const unpriced = s.unpriced ?? 0;
      merges.push([
        m.at - cut,
        w,
        m.pull,
        s.usdMicros,
        s.inputTokens + s.unsplitTokens + s.cacheWrittenTokens,
        s.outputTokens,
        m.compactions,
        s.rounds,
        unpriced,
        m.elapsed,
        m.delivery,
        m.agent,
        // default: the engine omits the uncounted count when every token is counted.
        s.uncounted ?? 0,
      ]);
      const kind = m.programs.length > 1 ? 2 : m.programs[0] === 'codex' ? 0 : m.programs[0] === 'claude' ? 1 : 3;
      mergedPrograms[w] = [kind, m.compactions];
    }
  }
  // The part for a work has already united its overlapping running stretches.
  const running: number[][] = [];
  const counts = projects.map(() => 0);
  let total = 0;
  events.sort((a, b) => a[0] - b[0]);
  events.forEach(([t, p, delta], i) => {
    total += delta;
    counts[p] += delta;
    if (events[i + 1]?.[0] !== t) running.push([t, total, ...counts]);
  });
  const archived = waitsInOrder(waits);
  for (const list of [quick, finals, waiting]) list.sort((a, b) => a[0] - b[0]);
  merges.sort((a, b) => Number(a[0]) - Number(b[0]) || Number(a[1]) - Number(b[1]));
  issues.sort((a, b) => b[0] - a[0]);
  charges.sort((a, b) => a[0] - b[0]);
  agents.sort((a, b) => a[0] - b[0]);
  const first = Math.min(-day, Math.floor((pages[0].first - cut) / 60_000) * 60_000);
  const since = Math.max(first, pages[pages.length - 1].from - cut);
  return {
    cut,
    first,
    since,
    projects,
    works,
    repositories,
    merges,
    mergedPrograms,
    charges,
    agents,
    issues,
    ciEvents,
    quick,
    finals,
    waiting,
    batches: [...batches.values()].sort((a, b) => a.from - b.from),
    running,
    archived,
    load,
    loadError,
    machines: builders(pages, cut),
  };
}

export type ChartData = ReturnType<typeof seriesFor>;
