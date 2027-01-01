import { SYSTEM_TIMELINE as words } from '../works/words';
import { reader, type Drawing, type Frame, type Hit } from './checks';
import type { Builder, ChartData } from './series';

const minute = 60_000;
const blue = 'var(--measure)';
const second = 'var(--flow-line-3)';
const muted = 'var(--muted)';
const passed = 'var(--green)';
const failed = 'var(--red)';
const row = 40;
const lane = 36;
const plotTop = 12;
const barTop = plotTop + 4 * row + 6;
const seconds = (ms: number) => {
  if (ms < 60_000) return Math.round(ms / 100) / 10 + words.seconds;
  const whole = Math.round(ms / 1000);
  return Math.floor(whole / 60) + words.minutes + (whole % 60) + words.seconds;
};
const gb = (bytes: number) => (bytes / 1e9).toFixed(1) + words.gb;
const rate = (bytes: number) => (bytes / 1e6).toFixed(1) + words.rate;
const percent = (value: number) => value.toFixed(1) + '%';

// Split at missing minutes before grouping by pixel. A short peak survives even
// when its whole minute shares a column with many quiet ones.
function segments(samples: Builder['minutes'], x: (at: number) => number) {
  const groups: Column[][] = [];
  let last: Column | undefined;
  for (const s of samples) {
    const { start, end, cpu, peakCpu, used, total, wait, peakWait, read, written, count } = s;
    const pixel = Math.floor(x(start));
    if (!last || start > last.end) {
      groups.push([]);
      last = undefined;
    }
    if (!last || last.pixel !== pixel) {
      last = { pixel, start, end, count: 0, sums: [0, 0, 0, 0, 0], peaks: [0, 0, 0, 0, 0] };
      groups[groups.length - 1].push(last);
    }
    last.end = end;
    last.count += count;
    const means = [cpu / 100, used / total, wait / 100, read, written];
    const peaks = [peakCpu / 100, used / total, peakWait / 100, read, written];
    for (let i = 0; i < means.length; i++) {
      last.sums[i] += means[i] * count;
      last.peaks[i] = Math.max(last.peaks[i], peaks[i]);
    }
  }
  return groups;
}

interface Column {
  pixel: number;
  start: number;
  end: number;
  count: number;
  sums: number[];
  peaks: number[];
}

function chart(section: HTMLElement, name: string, draw: Drawing, step: (e: KeyboardEvent) => void) {
  const { text, line, rect, path, word, work, esc, stamp, timeAxis } = draw;
  section.className = 'builder';
  section.innerHTML = words.builder;
  const graph = section.querySelector<HTMLElement>('.graph')!;
  graph.onkeydown = step;
  const title = section.querySelector<HTMLElement>('.mono')!;
  const reading = reader(graph, section.querySelector<HTMLElement>('.read')!);
  return {
    section,
    moved: reading.moved,
    draw(data: Builder, frame: Frame, cursor: () => number) {
      const { left, right, start, finish } = frame;
      const x = (at: number) => left + (right - left) * Math.max(0, Math.min(1, (at - start) / (finish - start)));
      const samples = data.minutes.filter((s) => s.end > start && s.start < finish);
      const last = samples.at(-1);
      const recent = last && finish - last.end < minute ? last : undefined;
      title.textContent = last ? name + ' · ' + words.threads(last.threads) : name;
      title.title = title.textContent;
      const groups = segments(samples, x);
      const hits: Hit[] = [];
      const explain = (y: number, why: string) =>
        hits.push({ x0: 0, x1: left - 10, y0: y - 14, y1: y + 14, detail: word(why) });
      let body = '';
      if (data.since !== null && data.since > start) {
        body += text(0, 10, words.sinceReading + stamp(data.since), 'start', 'axis');
      }
      // An idle disk's own small writes stay flat: the scale's top is never under 100 MB/s.
      const speed = Math.max(100, Math.ceil(samples.reduce((n, s) => Math.max(n, s.read, s.written), 0) / 1e6));
      const rows: [string, string, string | undefined, string | undefined][] = [
        [words.cpu, words.cpuTitle, recent && percent(recent.cpu), '100%'],
        [words.memory, words.memoryTitle, recent && (recent.used / 1e9).toFixed(1) + ' / ' + gb(recent.total), last && gb(last.total)],
        [words.diskWait, words.diskWaitTitle, recent && percent(recent.wait), '100%'],
        [words.io, words.ioTitle, recent && (recent.free / 1e9).toFixed(1) + words.free, speed + words.rate],
      ];
      rows.forEach(([name, why, value, peak], i) => {
        const y = plotTop + row * (i + 1) - 6;
        explain(y - 12, why);
        const amount = value === undefined ? words.noReading : value;
        if (left < 212) {
          body += text(0, y - 19, name, 'start', 'label') + text(0, y - 3, amount, 'start', 'val');
        } else {
          body += text(0, y - 10, name, 'start', 'label') + text(left - 12, y - 10, amount, 'end', 'val');
        }
        body += line(left, y, right, y);
        if (peak && samples.length && !frame.narrow) {
          // The unit stands below its value: on one line, "100 MB/s" passes the chart's edge.
          peak.split(' ').forEach((part, n) => {
            body += text(right + 4, y - row + 15 + n * 11, part, 'start', 'axis');
          });
        }
        function curve(index: number, color: string, dash = '') {
          const scale = (row - 12) / (index >= 3 ? speed * 1e6 : 1);
          for (const group of groups) {
            const a = x(group[0].start);
            let mean = '', high = '';
            for (const column of group) {
              const prefix = mean ? 'V' : 'M' + a + ',';
              const end = 'H' + x(column.end);
              mean += prefix + (y - scale * column.sums[index] / column.count) + end;
              high += prefix + (y - scale * column.peaks[index]) + end;
            }
            body += path(high + 'V' + y + 'H' + a + 'Z', 'none', 0, '', color, 0.14);
            body += path(mean, color, 1.5, dash);
          }
        }
        curve(i, blue);
        if (i === 1) {
          const stalls = new Set(samples.filter((s) => s.stalled).map((s) => Math.round(x(s.end))));
          for (const px of stalls) body += '<g><title>' + esc(words.stalled) + '</title>' + line(px, y, px, y - 9, muted, 2) + '</g>';
        }
        if (i === 3) curve(4, second, '5 3');
      });

      const bars = [
        ['named', words.namedChecks, words.namedTitle],
        ['whole', words.batchChecks, words.batchChecksTitle],
      ];
      bars.forEach(([kind, name, why], index) => {
        const y = barTop + index * lane + lane / 2 + 6;
        const checks = data.checks.filter((c) => {
          const begin = c.asked + c.waited;
          return c.kind === kind && begin < finish && (c.ran === null || begin + c.ran >= start);
        });
        explain(y, why);
        body += text(0, y + 4, name, 'start', 'label') + text(left - 12, y + 4, String(checks.length), 'end', 'val') + line(left, y, right, y);
        // Draw only the run. The detail line gives the wait.
        const runs = checks.map((c) => {
          const active = c.ran === null;
          const begin = c.asked + c.waited;
          const end = c.ran === null ? 0 : begin + c.ran;
          const a = Math.min(right - 1, x(begin));
          return { c, active, ran: end - begin, a, to: Math.max(a + 1, x(end)) };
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
          body += rect(a, y - 6, Math.max(1, to - a - 1), 12, color);
          hits.push({
            x0: a, x1: to, y0: y - 6, y1: y + 6,
            detail: word(name) + work(c.work) + verdict +
              word(seconds(ran) + (active ? words.runningFor : words.ranFor), 'num') +
              (!c.waited ? '' : word(seconds(c.waited) + words.waitedFor, 'num')),
          });
        }
      });
      const bottom = barTop + bars.length * lane;
      function detail(at: number) {
        const time = word(stamp(at), 'num');
        let lo = 0, hi = samples.length;
        while (lo < hi) {
          const mid = (lo + hi) >>> 1;
          if (samples[mid].end <= at) lo = mid + 1;
          else hi = mid;
        }
        const sample = samples[lo];
        if (!sample || sample.start > at) return time + word(words.noReading);
        const { cpu, load, used, total, stalled, wait, read, written, free, count } = sample;
        return time + word(words.cpu + ' ' + percent(cpu), 'num') + word(words.loadAverage + load.toFixed(2), 'num') +
          word(words.memory + ' ' + gb(used) + ' / ' + gb(total), 'num') +
          (stalled ? word(words.stalled) : '') + word(words.diskWait + ' ' + percent(wait), 'num') +
          word(rate(read) + words.readRate, 'num') + word(rate(written) + words.writeRate, 'num') +
          word((free / 1e9).toFixed(1) + words.free, 'num') + word(words.readings(count));
      }
      reading.draw(body + timeAxis(left, right, bottom + 14, start, finish), bottom + 20, hits,
        () => detail(cursor()), (px) => detail(start + (px - left) / (right - left) * (finish - start)));
    },
  };
}

export function machineCharts(before: HTMLElement, drawing: Drawing, step: (e: KeyboardEvent) => void) {
  const charts = new Map<string, ReturnType<typeof chart>>();
  return {
    draw(data: ChartData, frame: Frame, cursor: () => number) {
      for (const [name, machine] of data.machines) {
        let plot = charts.get(name);
        if (!plot) {
          const section = document.createElement('section');
          before.before(section);
          plot = chart(section, name, drawing, step);
          charts.set(name, plot);
        }
        plot.draw(machine, frame, cursor);
      }
      for (const [name, plot] of charts) {
        if (!data.machines.has(name)) {
          plot.section.remove();
          charts.delete(name);
        }
      }
    },
    moved() {
      for (const plot of charts.values()) plot.moved();
    },
  };
}
