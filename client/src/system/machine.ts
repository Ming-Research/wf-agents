import { REOPEN_MS } from '../changes';
import { pageSeen, watchSeen } from '../seen';
import { SYSTEM_TIMELINE as words } from '../works/words';

interface Sample {
  at: number;
  threads: number;
  cpu: number;
  load: number;
  used: number;
  total: number;
  stalled: boolean;
  wait: number;
  read: number;
  written: number;
  free: number;
}
interface Check {
  work: number;
  kind: 'named' | 'whole';
  asked: number;
  waited: number;
  ran: number;
  /// null while it runs, and where the machine gave no verdict.
  passed: boolean | null;
}
interface Hour {
  since: number;
  samples: Sample[];
  checks: Check[];
  running: Check[];
}
type Change =
  | { now: number; machines: Record<string, Hour> }
  | { name: string; sample: Sample }
  | { name: string; check: Check }
  | { name: string; span: Check; active: boolean };

interface Drawing {
  text(x: number, y: number, value: string, align?: string, style?: string): string;
  line(x: number, y: number, end: number, bottom: number, color?: string, width?: number, opacity?: number, dash?: string): string;
  rect(x: number, y: number, width: number, height: number, color?: string, opacity?: number): string;
  path(d: string, color: string, width?: number, dash?: string, fill?: string, opacity?: number): string;
  work(number: number): string;
  word(value: string, style?: string): string;
  esc(value: string): string;
}

const hour = 3_600_000;
const cadence = 2000;
const blue = 'var(--measure)';
const second = 'var(--flow-line-3)';
const muted = 'var(--muted)';
const passed = 'var(--green)';
const failed = 'var(--red)';
const row = 40;
const lane = 36;
const plotTop = 12;
const barTop = plotTop + 4 * row + 6;
const reach = 3;
const clamp = (n: number, low: number, high: number) => Math.max(low, Math.min(n, high));
const elapsed = (check: Check) => check.waited + check.ran;
const seconds = (ms: number) => {
  if (ms < 60_000) return Math.round(ms / 100) / 10 + words.seconds;
  const whole = Math.round(ms / 1000);
  return Math.floor(whole / 60) + words.minutes + (whole % 60) + words.seconds;
};
const gb = (bytes: number) => (bytes / 1e9).toFixed(1) + words.gb;
const rate = (bytes: number) => (bytes / 1e6).toFixed(1) + words.rate;
const percent = (value: number) => value.toFixed(1) + '%';
const clock = (at: number) => new Date(at).toTimeString().slice(0, 8);

interface Hit {
  left: number;
  right: number;
  y: number;
  detail: string;
}

// Split before thinning. A missing interval must survive even when both ends fall in one pixel.
function segments(samples: Sample[], x: (at: number) => number) {
  const groups: Sample[][] = [];
  let last: Sample | undefined;
  for (const sample of samples) {
    if (!last || sample.at - last.at > cadence * 1.5) groups.push([]);
    const group = groups[groups.length - 1];
    if (group.length && Math.floor(x(group[group.length - 1].at)) === Math.floor(x(sample.at))) group.pop();
    group.push(sample);
    last = sample;
  }
  return groups;
}

function chart(section: HTMLElement, name: string, draw: Drawing) {
  const { text, line, rect, path, word, work, esc } = draw;
  section.innerHTML = words.builder;
  const graph = section.querySelector<HTMLElement>('.graph')!;
  const svg = graph.querySelector('svg')!;
  const read = section.querySelector<HTMLElement>('.read')!;
  const title = section.querySelector<HTMLElement>('.mono')!;
  const since = section.querySelector<HTMLElement>('.sub')!;
  let lastRead = '';
  let pinned = false;
  let explained = false;
  let pointed: { at: number; y: number } | undefined;
  const tip = (why: string, body: string) => '<g><title>' + esc(why) + '</title>' + body + '</g>';

  return (data: Hour, now: number) => {
    const width = graph.clientWidth;
    if (!width) return;
    const start = now - hour;
    data.samples = data.samples.filter((s) => s.at >= start);
    data.checks = data.checks.filter((c) => c.asked + elapsed(c) >= start);
    const samples = data.samples;
    const last = samples.at(-1);
    const recent = last && now - last.at <= cadence * 1.5 ? last : undefined;
    title.textContent = last ? name + ' · ' + words.threads(last.threads) : name;
    since.textContent = data.since > start ? words.sinceReading + clock(data.since) : '';
    const compact = width < 570;
    const left = compact ? 132 : 224;
    const right = Math.max(left + 1, width - (compact ? 74 : 86));
    const x = (at: number) => left + (right - left) * clamp((at - start) / hour, 0, 1);
    const groups = segments(samples, x);
    const hits: Hit[] = [];
    const names: { y: number; why: string }[] = [];
    let body = '';
    const label = (y: number, name: string, why: string, value: string) => {
      names.push({ y, why });
      body += text(0, y, name, 'start', 'label') + text(left - 12, y, value, 'end', 'val');
    };
    const scale = (y: number, amount: string) => text(right + 8, y, amount, 'start', 'axis');
    const speed = Math.max(1, Math.ceil(samples.reduce((n, s) => Math.max(n, s.read, s.written), 0) / 1e6));
    const rows: [string, string, string | undefined, string | undefined][] = [
      [words.cpu, words.cpuTitle, recent && percent(recent.cpu), '100%'],
      [words.memory, words.memoryTitle, recent && (recent.used / 1e9).toFixed(1) + ' / ' + gb(recent.total), last && gb(last.total)],
      [words.diskWait, words.diskWaitTitle, recent && percent(recent.wait), '100%'],
      [words.io, words.ioTitle, recent && (recent.free / 1e9).toFixed(1) + words.free, speed + words.rate],
    ];
    rows.forEach(([name, why, value, peak], i) => {
      const y = plotTop + row * (i + 1) - 6;
      const amount = value === undefined ? words.noReading : value;
      if (compact) {
        names.push({ y: y - 11, why });
        body += text(0, y - 19, name, 'start', 'label') + text(0, y - 3, amount, 'start', 'val');
      } else label(y - 10, name, why, amount);
      body += line(left, y, right, y);
      if (samples.length) body += scale(y, '0');
      if (peak && samples.length) body += scale(y - row + 15, peak);
      function curve(value: (s: Sample) => number, color: string, dash = '') {
        for (const group of groups) {
          let d = '';
          for (const sample of group) {
            const level = y - (row - 12) * value(sample);
            d += (d ? 'H' + x(sample.at) + 'V' : 'M' + x(sample.at) + ',') + level;
          }
          if (group.length === 1) d += 'h1';
          if (i === 0) body += path(d + 'V' + y + 'H' + x(group[0].at) + 'Z', 'none', 0, '', blue, 0.12);
          body += path(d, color, 1.5, dash);
        }
      }
      if (i === 0) curve((s) => s.cpu / 100, blue);
      if (i === 1) {
        curve((s) => s.used / s.total, blue);
        const stalls = new Set(samples.filter((s) => s.stalled).map((s) => Math.round(x(s.at))));
        for (const px of stalls) body += tip(words.stalled, line(px, y, px, y - 9, muted, 2));
      }
      if (i === 2) curve((s) => s.wait / 100, blue);
      if (i === 3) {
        curve((s) => s.read / 1e6 / speed, blue);
        curve((s) => s.written / 1e6 / speed, second, '5 3');
      }
    });

    let previous = start;
    function gap(end: number) {
      if (end - previous <= cadence * 1.5) return;
      const a = x(previous), b = x(end);
      body += words.sampleGap + '<title>' + words.noReading + '</title>';
      if (b - a > 68) body += text((a + b) / 2, plotTop + row * 2 - 14, words.noReading, 'middle');
      else body += line((a + b) / 2, plotTop, (a + b) / 2, plotTop + row * 4 - 6, muted, 1, 0.6, '2 3');
      body += '</g>';
    }
    for (const s of samples) {
      gap(s.at);
      previous = s.at;
    }
    gap(now);

    const bars = [
      ['named', words.namedChecks, words.namedTitle],
      ['whole', words.batchChecks, words.batchChecksTitle],
    ];
    bars.forEach(([kind, name, why], index) => {
      const y = barTop + index * lane + lane / 2 + 6;
      const checks = [...data.checks, ...data.running].filter((c) => c.kind === kind).sort((a, b) => a.asked - b.asked);
      names.push({ y, why });
      body += text(0, y + 4, name, 'start', 'label') + text(left - 12, y + 4, String(checks.length), 'end', 'val') + line(left, y, right, y);
      // The machine runs one check at a time: each is a bar while it ran, and its wait is said on the detail line.
      const runs = checks.map((c) => {
        const active = data.running.includes(c);
        const begin = c.asked + c.waited;
        const end = active ? Math.max(now, begin) : begin + c.ran;
        const a = x(begin);
        return { c, active, ran: end - begin, a, to: Math.max(a + 3, x(end)) };
      }).filter((run) => !run.active || run.ran > 0).sort((a, b) => a.a - b.a);
      let clear = left;
      function above(a: number, to: number, said: string) {
        const middle = Math.min(Math.max((a + to) / 2, left + 12), right - 12);
        if (middle - said.length * 3.5 < clear) return;
        body += text(middle, y - 11, said, 'middle', 'axis');
        clear = middle + said.length * 3.5 + 4;
      }
      for (let i = 0; i < runs.length;) {
        // Short checks that failed one after another are counted, since each alone is a sliver.
        let next = i + 1;
        const short = (run: typeof runs[number] | undefined) => run && run.c.passed === false && run.to - run.a < 12;
        if (short(runs[i])) while (short(runs[next]) && runs[next].a - runs[next - 1].to < 4) next++;
        const group = runs.slice(i, next);
        if (group.length > 1) above(group[0].a, group[group.length - 1].to, group.length + words.failedInRow);
        else if (group[0].ran >= 60_000) above(group[0].a, group[0].to, Math.round(group[0].ran / 60_000) + words.wholeMinutes);
        i = next;
      }
      for (const { c, active, ran, a, to } of runs) {
        const color = c.passed === null ? muted : c.passed ? passed : failed;
        const verdict = active ? '' : word(c.passed === null ? words.noVerdict : c.passed ? words.checkPassed : words.checkFailed);
        body += rect(a, y - 6, Math.max(2, to - a - 1), 12, color);
        hits.push({
          left: a, right: to, y,
          detail: word(name) + work(c.work) + verdict +
            word(seconds(ran) + (active ? words.runningFor : words.ranFor), 'num') +
            (c.waited < 1000 ? '' : word(seconds(c.waited) + words.waitedFor, 'num')),
        });
      }
    });
    const bottom = barTop + bars.length * lane;
    const ticks = Math.max(1, Math.min(6, Math.floor((right - left) / 68)));
    for (let i = 0; i <= ticks; i++) {
      const at = start + hour * i / ticks;
      body += text(x(at), bottom + 14, clock(at).slice(0, 5), i === 0 ? 'start' : i === ticks ? 'end' : 'middle', 'axis');
    }
    svg.setAttribute('height', String(bottom + 20));
    svg.innerHTML = body + words.cursor + words.markLineClassSolidY1Y2 + bottom + '"/>' +
      words.markPathClassGripMarkDMH5V5 + words.markRectClassGripXYWidthHeight + bottom +
      '" fill="transparent"><title>' + words.liveGuide + '</title></rect></g></g>';
    const cursor = svg.querySelector('.fixed')!;
    function inspect() {
      const at = pointed ? clamp(pointed.at, start, now) : now;
      const px = x(at);
      let hit: Hit | undefined;
      let distance = 7;
      if (pointed) {
        for (const h of hits) {
          const d = Math.hypot(px - clamp(px, h.left, h.right), pointed.y - h.y);
          if (d < distance) {
            hit = h;
            distance = d;
          }
        }
      }
      cursor.setAttribute('transform', 'translate(' + x(at) + ' 0)');
      let lo = 0, hi = samples.length;
      while (lo < hi) {
        const mid = (lo + hi) >>> 1;
        if (samples[mid].at < at) lo = mid + 1;
        else hi = mid;
      }
      const before = samples[lo - 1], after = samples[lo];
      const s = before && (!after || at - before.at < after.at - at) ? before : after;
      const values = s && (Math.abs(at - s.at) <= cadence * 0.75 || (s === recent && at >= s.at))
        ? word(words.cpu + ' ' + percent(s.cpu), 'num') + word(words.loadAverage + s.load.toFixed(2), 'num') +
          word(words.memory + ' ' + gb(s.used) + ' / ' + gb(s.total), 'num') +
          (s.stalled ? word(words.stalled) : '') + word(words.diskWait + ' ' + percent(s.wait), 'num') +
          word(rate(s.read) + words.readRate, 'num') + word(rate(s.written) + words.writeRate, 'num')
        : word(words.noReading);
      const content = word(clock(at), 'num') + (hit ? hit.detail : values);
      if (content !== lastRead) {
        read.innerHTML = content;
        lastRead = content;
      }
    }
    svg.onpointermove = svg.onpointerdown = (event) => {
      if (event.type === 'pointermove' && pinned && !event.buttons) return;
      const box = svg.getBoundingClientRect();
      if (event.type === 'pointerdown' && event.target instanceof Element && event.target.closest('.grip')) {
        svg.setPointerCapture(event.pointerId);
      }
      const pos = event.clientX - box.left;
      if (pos < left - reach) {
        const y = event.clientY - box.top;
        const name = names.reduce((near, n) => Math.abs(n.y - y) < Math.abs(near.y - y) ? n : near);
        lastRead = word(name.why);
        read.innerHTML = lastRead;
        explained = true;
        return;
      }
      explained = false;
      if (pos > right + reach) return;
      pointed = { at: start + hour * (pos - left) / (right - left), y: event.clientY - box.top };
      inspect();
      if (event.type === 'pointerdown') pinned = !!read.querySelector('a');
    };
    svg.onpointerleave = () => { pinned = explained = false; };
    graph.onkeydown = (event) => {
      if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
      event.preventDefault();
      pointed = { at: clamp((pointed ? pointed.at : now) + (event.key === 'ArrowLeft' ? -cadence : cadence), start, now), y: 0 };
      inspect();
    };
    // An explanation being read stays as the chart is drawn again.
    if (!explained) inspect();
  };
}

export function machineBand(host: HTMLElement, drawing: Drawing) {
  return (connect: () => EventSource) => {
    let visible = false;
    let disposed = false;
    let retry: number | undefined;
    let events: EventSource | undefined;
    let timer: number | undefined;
    let offset = 0;
    const machines = new Map<string, { data: Hour; draw: ReturnType<typeof chart> }>();
    function refresh() {
      if (!events || disposed) return;
      const now = Date.now() + offset;
      for (const machine of machines.values()) machine.draw(machine.data, now);
    }
    function update(change: Change) {
      if ('machines' in change) {
        offset = change.now - Date.now();
        machines.clear();
        host.replaceChildren();
        host.classList.toggle('chart-group', Object.keys(change.machines).length > 0);
        if (!host.classList.contains('chart-group')) return close();
        host.innerHTML = words.liveBand;
        for (const [name, data] of Object.entries(change.machines)) {
          const section = host.appendChild(document.createElement('section'));
          machines.set(name, { data, draw: chart(section, name, drawing) });
        }
        refresh();
        return;
      }
      const machine = machines.get(change.name);
      if (!machine) return;
      const { data } = machine;
      if ('sample' in change) {
        data.samples.push(change.sample);
        if (data.samples.length > 1800) data.samples.shift();
      } else if ('check' in change) data.checks.push(change.check);
      else if (change.active) data.running.push(change.span);
      else data.running = data.running.filter((c) => c.work !== change.span.work || c.asked !== change.span.asked);
      machine.draw(data, Date.now() + offset);
    }
    function close() {
      events?.close();
      events = undefined;
      window.clearTimeout(retry);
      window.clearInterval(timer);
    }
    function follow() {
      if (disposed || !visible || !pageSeen()) return close();
      if (events) return;
      const stream = connect();
      events = stream;
      stream.onmessage = (event) => {
        if (events === stream) update(JSON.parse(event.data) as Change);
      };
      stream.onerror = () => {
        if (events !== stream) return;
        if (stream.readyState === EventSource.CLOSED) {
          close();
          retry = window.setTimeout(follow, REOPEN_MS);
        }
        const notice = host.querySelector('.group-bar') || host;
        if (!notice.querySelector('[role="status"]')) {
          const message = notice.appendChild(document.createElement('span'));
          message.role = 'status';
          message.textContent = words.streamLost;
        }
      };
      timer = window.setInterval(() => {
        const now = Date.now() + offset;
        for (const { data, draw } of machines.values()) {
          const last = data.samples.at(-1);
          if (!last || now - last.at > cadence * 1.5) draw(data, now);
        }
      }, cadence);
    }
    const seen = watchSeen(follow);
    const observer = new IntersectionObserver((entries) => {
      visible = entries[entries.length - 1].isIntersecting;
      follow();
    });
    observer.observe(host);
    const resize = new ResizeObserver(refresh);
    resize.observe(host);
    return () => {
      disposed = true;
      seen();
      observer.disconnect();
      resize.disconnect();
      close();
    };
  };
}
