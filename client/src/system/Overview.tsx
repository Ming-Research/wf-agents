// The first screen of System. The figures use the totals the engine counted before it cut the lists.
// Only the chart of recent merges and the rankings use those lists. No chart asks the engine for another read.

import { useState, type ReactNode } from 'react';

import { Switch } from '../parts';
import type { Period } from '../route';
import type { Item } from '../works-api';
import {
  atLeast, costWords, dollars, duration, GONE_WRONG_WORDS, NONE_WORD, NOT_KNOWN, PRODUCED_WORDS, SHARED_PARTS_WORDS,
  SPAN_WORDS, SYSTEM_CHARTS as words, tokensWords, WAIT_WORDS, WAITED_WORDS,
  waitTitleWords, workName,
} from '../works/words';
import type { Stopped, System, TestTimes, Waited } from './api';
import { ProjectName, WorkLink } from './parts';
import { cacheShare, percent, spentPerMerge } from './standing';

function Fact({ name, value, more, title }: { name: string; value: string | number; more: string; title: string }) {
  return (
    <div className="system-fact" title={title}>
      <span className="label">{name}</span>
      <strong>{value}</strong>
      <span className="muted small">{more}</span>
    </div>
  );
}

function timed(ms: number | null) {
  return ms === null ? words.missing : duration(ms);
}

function Results({ s }: { s: System }) {
  const { counts, mergedAverage } = s.whole;
  const cost = spentPerMerge(s.spent, counts.merged);
  const cached = cacheShare(s.spent);
  const ci = s.waited?.ci;
  return (
    <div className="system-results">
      <div className="system-pair">
        <Fact name={words.merged} value={counts.merged} more={words.added(counts.added)} title={PRODUCED_WORDS.merged} />
        <Fact name={words.elapsed} value={mergedAverage === null ? NONE_WORD : timed(mergedAverage.tookMs)}
          more={words.mean} title={PRODUCED_WORDS.toMergeTitle} />
      </div>
      <div className="system-pair">
        <Fact name={words.perMerge} value={cost === null ? NONE_WORD : dollars(cost)}
          more={s.spent.unpriced ? words.incomplete : words.included} title={PRODUCED_WORDS.mergeCostTitle} />
        <Fact name={words.cost} value={dollars(s.spent.usdMicros)}
          more={s.spent.unpriced ? words.incomplete : words.rounds(s.spent.rounds)} title={costWords(s.spent)} />
      </div>
      <div className="system-pair">
        <Fact name={words.cache}
          value={s.spent.uncounted ? NOT_KNOWN : cached === null ? NONE_WORD : percent(cached)}
          more={atLeast(s.spent, words.fresh(s.spent.inputTokens + s.spent.cacheWrittenTokens + s.spent.unsplitTokens))}
          title={tokensWords(s.spent)} />
        {ci !== undefined && (
          <Fact name={words.waitCI} value={ci.stops === 0 ? NONE_WORD : timed(ci.medianMs)}
            more={words.queue(timed(ci.queuedMedianMs))} title={words.waitTitle} />
        )}
      </div>
      <div className="system-pair">
        <Fact name={words.sentBack} value={counts.sentBack} more={costWords(s.whole.sentBackSpent)}
          title={GONE_WRONG_WORDS.sentBackTitle} />
        <Fact name={words.failed} value={counts.failed} more={costWords(s.whole.failedSpent)}
          title={GONE_WRONG_WORDS.failed} />
      </div>
    </div>
  );
}

type Point = { work: number; values: (number | null)[]; note?: string };
type Series = 'time' | 'money' | 'job';

function longestJob(merge: TestTimes['merges'][number]): Point {
  const longest = merge.jobs.reduce<(typeof merge.jobs)[number] | undefined>(
    (job, next) => job === undefined || next.millis > job.millis ? next : job, undefined,
  );
  return { work: merge.work, values: [longest === undefined ? null : longest.millis], note: longest?.name };
}

function Legend({ names, values, unit }: { names: string[]; values: (number | null)[]; unit: (v: number) => string }) {
  return names.map((name, i) => (
    <span key={name} className="system-key">
      <i className={i === 0 ? 'system-first' : 'system-second'} />
      {name} <strong>{values[i] === null ? words.missing : unit(values[i])}</strong>
    </span>
  ));
}

// Position is merge order. Keep the points in their original slots where a time is missing, with a break in the line.
// Each hit area is a real link. Arrow keys move between links without making Tab stop once per merge.
function Plot({ points, names, unit, title }: {
  points: Point[]; names: string[]; unit: (v: number) => string; title: string;
}) {
  const [looking, look] = useState<number | null>(null);
  const picked = points.findIndex((p) => p.work === looking);
  const index = picked < 0 ? points.length - 1 : picked;
  const current = points[index];
  const values = points.flatMap((p) => p.values.filter((v) => v !== null));
  if (values.length === 0) return <p className="muted">{words.noTime}</p>;
  const max = Math.max(...values);
  const x = (i: number) => 100 * (i + 0.5) / points.length;
  const y = (v: number) => max === 0 ? 100 : 100 * (1 - v / max);
  return (
    <>
      <div className="system-plot" role="group" aria-label={title}>
        <div className="system-scale small muted">
          {max > 0 && <><span>{unit(max)}</span><span>{unit(max / 2)}</span></>}
          <span>{unit(0)}</span>
        </div>
        <div className="system-lines" onMouseLeave={(e) => {
          if (!e.currentTarget.contains(document.activeElement)) look(null);
        }}>
          <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
            {names.map((name, j) => {
              const path = points.map((p, i) => {
                const v = p.values[j];
                if (v === null) return '';
                const next = i === 0 || points[i - 1].values[j] === null ? 'M' : 'L';
                return `${next}${x(i)},${y(v)}`;
              }).join(' ');
              return <path key={name} className={j === 0 ? 'system-first' : 'system-second'}
                vectorEffect="non-scaling-stroke" d={path} />;
            })}
          </svg>
          {points.map((p, i) => {
            const label = [workName(p.work), ...names.map((name, j) =>
              `${name} ${p.values[j] === null ? words.missing : unit(p.values[j])}`), p.note].filter(Boolean).join(' · ');
            return (
              <a className="system-point" key={p.work} href={`#/works/${p.work}`} aria-label={label} title={label}
                tabIndex={i === index ? 0 : -1} onFocus={() => look(p.work)} onMouseEnter={() => look(p.work)}
                onKeyDown={(event) => {
                  const a = event.currentTarget;
                  const next = event.key === 'ArrowLeft' ? a.previousElementSibling
                    : event.key === 'ArrowRight' ? a.nextElementSibling : null;
                  if (next instanceof HTMLAnchorElement) {
                    event.preventDefault();
                    next.focus();
                  }
                }}>
                {p.values.map((v, j) => v === null ? null : (
                  <i className={j === 0 ? 'system-first' : 'system-second'} key={names[j]} style={{ top: `${y(v)}%` }} />
                ))}
              </a>
            );
          })}
        </div>
        <div className="system-axis small">
          <WorkLink work={points[0].work} />
          {points.length > 1 && <WorkLink work={points[points.length - 1].work} />}
        </div>
      </div>
      <div className="system-legend small">
        <WorkLink work={current.work} />
        <Legend names={names} values={current.values} unit={unit} />
        {current.note && <span className="system-note muted" title={current.note}>{current.note}</span>}
      </div>
    </>
  );
}

function Merges({ s }: { s: System }) {
  const [what, change] = useState<Series>('time');
  const [project, choose] = useState<string | null | undefined>();
  // default: an older engine with no timings offers no project.
  const projects = (s.tests ?? []).filter((t) => t.merges.length);
  // default: start with the project with the most checks in the available history.
  const selected = projects.find((t) => t.project === project) ?? projects.reduce<TestTimes | undefined>(
    (a, b) => a === undefined || b.checks > a.checks ? b : a, undefined,
  );
  const jobs = what === 'job';
  const time = what === 'time';
  const title = jobs ? words.ciTitle : time ? words.timeTitle : words.costTitle;
  const points: Point[] = jobs
    ? selected === undefined ? [] : selected.merges.map(longestJob)
    : s.merged.slice(0, 20).reverse().map((m) => ({
        work: m.work,
        values: time ? [m.from === null ? null : m.at - m.from, m.spent.workingMs] : [m.spent.usdMicros],
        note: !time && m.spent.unpriced ? words.incomplete : undefined,
      }));
  return (
    <div className="system-graphic">
      <div className="system-chart-head">
        <strong>{words.merges}</strong>
        <Switch<Series> label={words.series} value={what} onChange={change} choices={[
          { name: words.time, value: 'time', title: words.timeTitle },
          { name: words.money, value: 'money', title: words.costTitle },
          { name: words.ci, value: 'job', title: projects.length ? words.ciTitle : words.noChecks, disabled: !projects.length },
        ]} />
      </div>
      <div className="system-info small muted" title={title}>
        {jobs && selected !== undefined ? (
          <>
            <select className="select" aria-label={words.ciProject} title={words.ciProject}
              value={projects.indexOf(selected)} onChange={(e) => choose(projects[Number(e.target.value)].project)}>
              {projects.map((t, i) => (
                <option key={i} value={i}>{t.project === null ? SHARED_PARTS_WORDS.noProject : t.project}</option>
              ))}
            </select>
            {words.ciRange}
          </>
        ) : !jobs && points.length > 0 && words.history(points.length, s.whole.counts.merged)}
      </div>
      {points.length === 0 ? <p className="muted">{jobs ? words.noChecks : words.noMerges}</p> :
        <Plot points={points} names={jobs ? [words.longest] : time ? [words.totalTime, words.working] : [words.costOfWork]}
          unit={what === 'money' ? dollars : duration} title={title} />}
    </div>
  );
}

type Row = { name: ReactNode; value: number; label: string; title: string };

function Bars({ rows, empty }: { rows: Row[]; empty: string }) {
  if (!rows.length) return <p className="muted">{empty}</p>;
  const high = Math.max(...rows.map((r) => r.value));
  return (
    <ol className="system-bars">
      {rows.map((r, i) => (
        <li key={i} title={r.title}>
          <span className="system-note">{r.name}</span>
          <span className="system-track" aria-hidden="true">
            <i style={{ width: high === 0 ? 0 : `${r.value / high * 100}%` }} />
          </span>
          <span className="small">{r.label}</span>
        </li>
      ))}
    </ol>
  );
}

function Spending({ s, items }: { s: System; items: Map<number, Item> }) {
  const [group, change] = useState<'work' | 'project'>('work');
  const work = group === 'work';
  const rows = (work ? s.byWork : s.byProject).slice(0, 5).map((entry): Row => {
    const spent = entry.spent;
    const name = 'work' in entry ? <WorkLink work={entry.work} /> : <ProjectName project={entry.project} />;
    const title = 'item' in entry ? items.get(entry.item)?.title : entry.project;
    return {
      name, value: spent.usdMicros, label: dollars(spent.usdMicros),
      title: [title, costWords(spent), tokensWords(spent)].filter(Boolean).join(' · '),
    };
  });
  const part = rows.reduce((sum, r) => sum + r.value, 0);
  return (
    <div className="system-graphic">
      <div className="system-chart-head">
        <strong>{words.amount}</strong>
        <Switch<'work' | 'project'> label={words.grouped} value={group} onChange={change} choices={[
          { name: words.work, value: 'work', title: words.costWork },
          { name: words.project, value: 'project', title: words.costProject },
        ]} />
      </div>
      <div className="system-info small muted">
        {s.spent.usdMicros > 0 && rows.length > 0 && words.share(rows.length, percent(part / s.spent.usdMicros), !!s.spent.unpriced)}
        {s.spent.usdMicros === 0 && !!s.spent.unpriced && words.incomplete}
      </div>
      <Bars rows={rows} empty={words.costNone} />
    </div>
  );
}

function Waits({ waited }: { waited: Waited }) {
  const [measure, change] = useState<'median' | 'total'>('median');
  const median = measure === 'median';
  const rows: Row[] = [];
  function add(name: string, title: string, stopped: Stopped) {
    const value = median ? stopped.medianMs : stopped.totalMs;
    if (value !== null && (value > 0 || stopped.stops > 0)) {
      rows.push({ name, value, label: duration(value), title: waitTitleWords(title, stopped.longestMs) });
    }
  }
  const pause = waited.by.find((entry) => entry.reason === 'paused');
  for (const entry of waited.by) {
    if (median && entry.reason === 'paused') continue;
    const info = WAIT_WORDS[entry.reason];
    add(info.name, info.title, entry);
  }
  add(WAITED_WORDS.ci, WAITED_WORDS.ciTitle, waited.ci);
  add(words.unknown, WAITED_WORDS.unseparated, waited.unseparated);
  rows.sort((a, b) => b.value - a.value);
  return (
    <div className="system-graphic">
      <div className="system-chart-head">
        <strong>{words.waits}</strong>
        <Switch<'median' | 'total'> label={words.compare} value={measure} onChange={change} choices={[
          { name: words.median, value: 'median', title: words.typical },
          { name: words.total, value: 'total', title: words.allWaits },
        ]} />
      </div>
      <div className="system-info small muted" title={median ? words.typical : words.allWaits}>
        {median ? words.perStop : words.cumulative}
      </div>
      <Bars rows={rows.slice(0, 5)} empty={median ? words.noStops : words.waitNone} />
      <div className="system-legend muted small">
        {median && pause && pause.medianMs !== null && <span title={WAIT_WORDS.paused.title}>{words.pausedTime(duration(pause.medianMs))}</span>}
        {rows.length > 5 && <span>{words.otherWaits(rows.length - 5)}</span>}
        {waited.uncounted > 0 && <span className="warn-text">{words.coverage(waited.uncounted)}</span>}
      </div>
    </div>
  );
}

export function Overview({ s, items, period }: { s: System; items: Map<number, Item>; period: Period }) {
  return (
    <div className="system-overview">
      <h4 className="system-period">{words.span(SPAN_WORDS[period].name)}</h4>
      <Results s={s} />
      <div className="system-graphics">
        <Merges s={s} />
        <Spending s={s} items={items} />
        {s.waited && <Waits waited={s.waited} />}
      </div>
    </div>
  );
}
