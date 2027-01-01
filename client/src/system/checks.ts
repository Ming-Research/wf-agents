// The checks of the works and the batches of the merge queue, on the time axis the charts by time share. Pointing at a
// mark says what it was. A click keeps that until the next one, so that the pointer can reach its links.
import type { ChartData, Course } from './series';
import { SYSTEM_TIMELINE as words } from '../works/words';

const minute = 60_000;
const goals = [2 * minute, 10 * minute];
const green = 'var(--green)';
const red = 'var(--red)';
const blue = 'var(--measure)';
const muted = 'var(--muted)';
const stepColor = { agent: blue, passed: green, failed: red, unjudged: muted };
// default: what goes on lasts to the end of the last page, which is time 0.
const over = (until: number | null) => until ?? 0;
const strip = 108;
const lane = 50;

/// The window drawn, the room of the charts and the project shown, as the charts by time have them.
export interface Frame {
  left: number;
  right: number;
  start: number;
  finish: number;
  narrow: boolean;
  shown(work: number): boolean;
}

export interface Drawing {
  text(x: number, y: number, value: string, align?: string, style?: string): string;
  line(x: number, y: number, end: number, bottom: number, color?: string, width?: number, opacity?: number, dash?: string): string;
  rect(x: number, y: number, width: number, height: number, color?: string, opacity?: number): string;
  path(d: string, color: string, width?: number, dash?: string, fill?: string, opacity?: number): string;
  timeAxis(left: number, right: number, y: number, start: number, finish: number): string;
  word(value: string, style?: string): string;
  work(work: number): string;
  project(work: number): string;
  pull(root: number, pull: number): string;
  duration(ms: number): string;
  clock(at: number): string;
  stamp(at: number): string;
  esc(value: string): string;
}

export interface Hit {
  x0: number;
  x1: number;
  y0: number;
  y1: number;
  detail: string;
}

const cross = (x: number, y: number, r: number) =>
  'M' + (x - r) + ',' + (y - r) + 'l' + 2 * r + ',' + 2 * r + 'M' + (x + r) + ',' + (y - r) + 'l' + -2 * r + ',' + 2 * r;

function median(values: number[]) {
  const sorted = values.slice().sort((a, b) => a - b);
  const n = sorted.length;
  return (sorted[Math.floor((n - 1) / 2)] + sorted[Math.floor(n / 2)]) / 2;
}

/// The amounts a strip's scale names, in minutes, each about twice the one before.
const amounts = [1, 2, 5, 10, 25, 60, 120, 240, 480, 960, 1920];

/// A strip's scale goes up by ratio: the many short checks stay apart and the longest still fits, each as one mark.
/// It begins at a minute, and ends at the first amount that holds every check and lies above the goal.
function scale(times: number[], goal: number) {
  const longest = times.reduce((most, took) => Math.max(most, took), goal * 1.5) / minute;
  const last = amounts.findIndex((n) => n >= longest);
  // default: a check of more than 32 hours stands at the top, and its detail says how long it took.
  const named = last < 0 ? amounts : amounts.slice(0, last + 1);
  const room = Math.log(named[named.length - 1]);
  return {
    named: named.slice(1),
    share: (took: number) => Math.max(0, Math.min(1, Math.log(Math.max(took / minute, 1)) / room)),
  };
}

/// Keeps what is said under a chart: of the mark pointed at or kept, else of the time cursor.
export function reader(graph: HTMLElement, read: HTMLElement) {
  const svg = graph.querySelector('svg')!;
  let hits: Hit[] = [];
  let kept = false;
  let rest = () => '';
  let preview: ((x: number) => string) | undefined;
  function under(event: MouseEvent) {
    const box = svg.getBoundingClientRect();
    const x = event.clientX - box.left;
    const y = event.clientY - box.top;
    let found: Hit | undefined;
    let best = 7;
    for (const hit of hits) {
      const far = Math.hypot(Math.max(hit.x0 - x, x - hit.x1, 0), Math.max(hit.y0 - y, y - hit.y1, 0));
      if (far < best) {
        best = far;
        found = hit;
      }
    }
    return found;
  }
  svg.onpointermove = (event) => {
    if (kept || event.buttons) return;
    const hit = under(event);
    if (hit) read.innerHTML = hit.detail;
    else if (preview) read.innerHTML = preview(event.clientX - svg.getBoundingClientRect().left);
  };
  svg.onclick = (event) => {
    const hit = under(event);
    kept = !!hit;
    read.innerHTML = hit ? hit.detail : rest();
  };
  return {
    draw(body: string, height: number, marks: Hit[], atCursor: () => string, atPointer?: (x: number) => string) {
      svg.setAttribute('height', String(height));
      svg.innerHTML = body;
      hits = marks;
      rest = atCursor;
      preview = atPointer;
      kept = false;
      read.innerHTML = rest();
    },
    /// The time cursor moved. A click on a mark moves it as well and keeps the mark.
    moved() {
      if (!kept) read.innerHTML = rest();
    },
  };
}

export function checkStrips(graph: HTMLElement, read: HTMLElement, draw: Drawing) {
  const { text, line, path, word, work, duration } = draw;
  const reading = reader(graph, read);
  return {
    ...reading,
    draw(data: ChartData, frame: Frame, interval: () => [number, number]) {
      const { left, right, start, finish, narrow } = frame;
      const x = (at: number) => left + ((right - left) * (at - start)) / (finish - start);
      const hits: Hit[] = [];
      let body = '';
      const rows = [data.quick, data.finals].map((checks) =>
        checks.filter(([at, w]) => at >= start && at < finish && frame.shown(w)));
      rows.forEach((checks, i) => {
        const base = (i + 1) * strip - 8;
        const height = strip - 22;
        const times = checks.map(([, , took]) => took);
        const { named, share } = scale(times, goals[i]);
        const y = (took: number) => base - height * share(took);
        const failed = checks.filter((check) => check[4]).length;
        const name = i ? words.finalChecks : words.quickChecks;
        body += '<g><title>' + draw.esc(i ? words.finalChecksTitle : words.quickChecksTitle) + '</title>' +
          text(0, base - height / 2 - 12, name, 'start', 'label') + '</g>';
        body += text(0, base - height / 2 + 5, checks.length + words.checks + (i ? ' · ' + failed + words.failedCount : ''));
        if (times.length) body += text(0, base - height / 2 + 21, words.longest + duration(Math.max(...times)));
        const middle = times.length ? duration(median(times)) : '—';
        body += text(left - 12, base - height / 2 - 12, middle, 'end', 'amount');
        body += text(left - 12, base - height / 2 + 5, words.median, 'end');
        body += line(left, base, right, base);
        body += '<g><title>' + words.goalTitle + goals[i] / minute + 'm</title>' +
          line(left, y(goals[i]), right, y(goals[i]), muted, 1, 1, '6 4') + '</g>';
        // The goal is always named, and the others where their words have room.
        const placed: number[] = [];
        for (const amount of [goals[i] / minute, ...named.slice().reverse()]) {
          const level = y(amount * minute);
          if (placed.some((other) => Math.abs(other - level) < 12)) continue;
          placed.push(level);
          if (amount * minute !== goals[i]) body += line(left, level, right, level, 'var(--line)', 1, 0.6);
          if (!narrow) body += text(right + 6, level + 4, amount < 120 ? amount + 'm' : amount / 60 + 'h', 'start', 'axis');
        }
        // A mark of no length with round ends is a dot, so that one path draws them all.
        let dots = '', crosses = '';
        for (const [at, w, took, waited, bad] of checks) {
          const px = x(at), py = y(took);
          if (bad) crosses += cross(px, py, 3.5);
          else dots += 'M' + px + ',' + py + 'h0';
          hits.push({
            x0: px, x1: px, y0: py, y1: py,
            detail: word(draw.stamp(at), 'num') + work(w) + word(draw.project(w)) +
              word((i ? (bad ? words.failedIn : words.passedIn) : words.quickIn) + duration(took), 'num') +
              word(duration(waited) + words.waitingForMachine, 'num'),
          });
        }
        body += path(dots, i ? green : blue, i ? 7 : 4, '', 'none', i ? 0.85 : 0.55);
        body += path(crosses, red, 2);
      });
      body += draw.timeAxis(left, right, 2 * strip + 8, start, finish);
      reading.draw(body, 2 * strip + 14, hits, () => {
        const [from, until] = interval();
        const [quick, finals] = rows.map((checks) => checks.filter(([at]) => at >= from && at < until));
        const middle = (checks: typeof quick) =>
          checks.length ? words.medianOf + duration(median(checks.map((check) => check[2]))) : '';
        const failed = finals.filter((check) => check[4]).length;
        return word(draw.clock(from) + '–' + draw.clock(until), 'num') +
          word(quick.length + words.quickCount + middle(quick), 'num') +
          word(finals.length + words.finalCount + middle(finals) + (failed ? ' · ' + failed + words.failedCount : ''), 'num');
      });
    },
  };
}

type Batch = ChartData['batches'][number];

export function queueChart(graph: HTMLElement, read: HTMLElement, draw: Drawing) {
  const { text, line, path, rect, word, work, duration } = draw;
  const reading = reader(graph, read);
  return {
    ...reading,
    draw(data: ChartData, frame: Frame, cursor: () => number) {
      const { left, right, start, finish, narrow } = frame;
      const x = (at: number) => left + ((right - left) * (Math.max(start, Math.min(at, finish)) - start)) / (finish - start);
      const hits: Hit[] = [];
      let body = '';
      // Each project keeps a queue of its own. The line adds those shown.
      const held = new Map<number, number>();
      const levels: [number, number][] = [];
      for (const [at, root, waiting] of data.waiting) {
        if (!frame.shown(root) || at >= finish) continue;
        held.set(root, waiting);
        let total = 0;
        for (const n of held.values()) total += n;
        if (at <= start) levels.length = 0;
        levels.push([Math.max(at, start), total]);
      }
      const last = levels.at(-1);
      const peak = Math.max(1, ...levels.map(([, n]) => n));
      const base = 58;
      const y = (n: number) => base - (42 * n) / peak;
      body += '<g><title>' + draw.esc(words.waitingTitle) + '</title>' + text(0, 34, words.worksWaiting, 'start', 'label') + '</g>';
      body += text(left - 12, 34, last ? String(last[1]) : '—', 'end', 'amount');
      body += line(left, base, right, base);
      if (last) {
        let d = '';
        for (const [at, n] of levels) d += (d ? 'H' + x(at) + 'V' : 'M' + x(at) + ',') + y(n);
        body += path(d + 'H' + right, blue, 1.5);
        if (!narrow) body += text(right + 6, y(peak) + 4, String(peak), 'start', 'axis');
      }

      const shown = data.batches.filter((batch) => frame.shown(batch.root) && batch.from < finish && over(batch.until) >= start);
      const roots = [...new Set(shown.map((batch) => batch.root))].sort((a, b) => a - b);
      const lanes = Math.max(1, roots.length);
      for (let i = 0; i < lanes; i++) {
        const top = base + 30 + i * lane;
        const batches = shown.filter((batch) => batch.root === roots[i]);
        const closed = batches.filter((batch) => batch.until !== null).map((batch) => batch.until! - batch.from);
        const name = lanes > 1 ? words.batches + ' · ' + draw.project(roots[i]) : words.batches;
        body += '<g><title>' + draw.esc(words.batchesTitle) + '</title>' + text(0, top + 9, name, 'start', 'label') + '</g>';
        body += text(0, top + 26, batches.length + words.batchCount);
        body += text(left - 12, top + 9, closed.length ? duration(median(closed)) : '—', 'end', 'amount');
        body += text(left - 12, top + 26, words.median, 'end');
        body += line(left, top + 24, right, top + 24);
        let labelled = -Infinity;
        for (const batch of batches) {
          const x0 = x(batch.from);
          const x1 = Math.max(x0 + 2, x(over(batch.until)));
          body += rect(x0, top, x1 - x0, 24, blue, 0.12);
          for (const [from, until, step] of batch.course) {
            const end = over(until);
            if (end < start || from >= finish) continue;
            const width = x(end) - x(from);
            body += rect(x(from), top, Math.max(1, width - (width > 4 ? 1 : 0)), 24, stepColor[step]);
          }
          const count = String(batch.works.length);
          const middle = (x0 + x1) / 2;
          if (middle - 4 * count.length > labelled) {
            body += text(middle, top - 5, count, 'middle', 'val');
            labelled = middle + 4 * count.length + 2;
          }
          hits.push({ x0, x1, y0: top - 14, y1: top + 24, detail: detail(batch) });
        }
      }
      const bottom = base + 30 + lanes * lane - 20;
      body += draw.timeAxis(left, right, bottom + 12, start, finish);
      reading.draw(body, bottom + 18, hits, () => {
        const at = cursor();
        const level = levels.findLast(([from]) => from <= at);
        const open = shown.filter((batch) => batch.from <= at && over(batch.until) > at);
        return word(draw.clock(at), 'num') +
          word(level ? level[1] + (level[1] === 1 ? words.workWaiting : words.worksAreWaiting) : words.queueUnknown, 'num') +
          open.map(detail).join('');
      });
    },
  };
  function detail(batch: Batch) {
    const step = ([from, until, kind]: Course) => words.steps[kind] + ' ' + duration(over(until) - from);
    const span = draw.stamp(batch.from) + '–' + (batch.until === null ? words.now : draw.clock(batch.until));
    return word(span, 'num') + word(words.batch + batch.number + ' · ' + batch.works.length +
      (batch.works.length === 1 ? words.oneWork : words.works)) +
      // One line has room for a few steps. The last ones tell how it stands.
      word((batch.course.length > 5 ? '… → ' : '') + batch.course.slice(-5).map(step).join(' → '), 'num') +
      batch.works.map(([w, pull]) => work(w) + (pull === null ? '' : draw.pull(batch.root, pull))).join('');
  }
}
