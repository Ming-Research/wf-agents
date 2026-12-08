// The System view: how the whole system stands, in parts, each for what the owner does with it. Now says whether the
// owner needs to step in: the engine, the slots of each project, the wait every work shares, the copies of the
// database, the works by where they stand, and the rounds under way, each with what its calls have come to so far against the lines it is
// judged by, read again as the engine says it changed. Produced says what got done, Waited what the works stopped for and
// for how long, how long CI took them and how many slots they held, Spent where the money and the time went, by project
// too, Gone wrong what was wasted or failed, and Load how the engine itself ran, each over the span the owner picks in
// the view's line, as links: the week under way, the four weeks to its end, or all time. All time is read once, as the
// owner picks it, and again only as the owner picks it again, and the line says when it was read; meanwhile what the
// Now part needs is read of the week under way. Each part sums up first, in numbers that
// stand alone, over every project; a number that counts a list unfolds it under the numbers. Each thing is said once:
// the engine's pause and each project's slots in Now, and the rounds under way in their list, not among the numbers of
// the works.

import { Fragment, useCallback, useEffect, useMemo, useState } from 'react';

import { CHOICE_KEYS, write } from '../kept';
import { Coded, PanelPart, RoundLink, SpanLinks } from '../parts';
import { hashOf, type Period } from '../route';
import type { Copies, Engine, Item, Items, Spent } from '../works-api';
import { NowLine } from '../works/marks';
import { useChanges, useGoings, useItems, useReading, useSource } from '../works/source';
import { waitingCount } from '../works/waiting';
import {
  CANCELLED_WHY,
  allTokens,
  asOf,
  clock,
  costWords,
  dollars,
  duration,
  failureWords,
  fullTime,
  lineWords,
  outageWords,
  READ_ALL_TIME_AGAIN,
  tokens,
  tokensWords,
  waitCounted,
} from '../works/words';
import {
  type Counted,
  type Figure,
  type Going,
  LISTED,
  type RanOn,
  type Rest,
  type System,
  type UnderWay,
  useSystemSource,
} from './api';
import { copiesTone, copiesWords } from './copies';
import { LoadPart } from './LoadPart';
import { ItemName, ProjectName, Tile, Tiles, ViewTable, WorkLink } from './parts';
import {
  OUTSIDE_WORDS,
  byWords,
  cannotWords,
  commitRows,
  mergeRows,
  notByRows,
  outsideTotals,
  pullsWords,
  untoldWords,
} from './outside';
import { nightlyRedWords, nightlyReds, nightlyUnknownTone, nightlyUnknownWords } from './redMain';
import { mainEntries } from './unreadableMain';
import {
  crowdWords,
  endedWords,
  slotsWords,
  takingTitle,
  takingWords,
  took,
  WAIT_REASONS,
  WAIT_WORDS,
  WAITED_WORDS,
  waitedBy,
  weekCells,
  works,
} from './waited';
import {
  cacheShare,
  percent,
  STANDING_WORDS,
  STANDINGS,
  type Standing,
  standingOf,
  spentPerMerge,
  nextWeekStart,
  weekStarts,
} from './standing';
import { SPAN_EVERY_MS, useOnChange, usePaced } from './paced';

const SPANS: { value: Period; name: string; href: string; title: string }[] = [
  { value: 'week', name: 'This week', href: hashOf({ view: 'system', period: 'week' }), title: "From this week's Monday" },
  {
    value: '4w',
    name: '4 weeks',
    href: hashOf({ view: 'system', period: '4w' }),
    title: 'From the Monday three weeks before this one',
  },
  { value: 'all', name: 'All time', href: hashOf({ view: 'system', period: 'all' }), title: 'Everything the engine recorded' },
];

/// How many rows of a long list are drawn before the rest are counted: as many as the engine gives of one.
const ROWS = LISTED;

export function SystemView({ period, active = true }: { period: Period; active?: boolean }) {
  const works = useSource();
  const system = useSystemSource();
  const items = useItems();
  const loadEngine = useCallback(
    () => (works.loadEngine === undefined ? Promise.resolve(null) : works.loadEngine()),
    [works],
  );
  const engine = useReading(loadEngine);
  const loadCopies = useCallback(() => works.loadCopies(), [works]);
  const copies = useReading(loadCopies);
  // All time is counted from the week the earliest item was added in, once the items are read, and from the week under
  // way where there is no item. The earliest stays the same number as the items are read again, so that a read of them
  // does not read All time again. The weeks are cut anew from the time each read is made, so that a week begins at its
  // Monday's midnight however long the view is open, and the week and the four weeks are read again then.
  const all = period === 'all';
  const earliest = useMemo(
    () =>
      !all || items.value === null
        ? null
        : items.value.items.reduce<number | null>(
            (first, item) => (first === null || item.added < first ? item.added : first),
            null,
          ),
    [all, items.value],
  );
  const waiting = all && items.value === null;
  const loadSpan = useCallback(
    () =>
      waiting ? new Promise<System>(() => undefined) : system.loadSystem(weekStarts(period, Date.now(), earliest)),
    [system, period, earliest, waiting],
  );
  const span = useReading(loadSpan);
  // While All time is shown, what the Now part says is read of the week under way: what stands now does not depend on
  // the span, and a read of the week takes only what the week shows. For the other spans the span's reading serves the
  // Now part, and this reads nothing.
  const loadWeek = useCallback(
    () => (all ? system.loadSystem(weekStarts('week', Date.now())) : new Promise<System>(() => undefined)),
    [system, all],
  );
  const week = useReading(loadWeek);
  const forNow = all ? week : span;
  // What the calls of the rounds under way have come to, read again each time the engine says it changed while the view
  // is shown, and once more when it is shown again, having been told nothing while hidden.
  const loadGoing = useCallback(() => system.loadUnderWay(), [system]);
  const going = useReading(loadGoing);
  useGoings(going.read, active);
  // The span the view is over is the one the owner last picked, kept in the browser for an address that names none.
  useEffect(() => write(CHOICE_KEYS.systemPeriod, period), [period]);
  // The span, or the week under way while All time is shown, is read again at most once a minute as changes come
  // (paced.ts); at once as the view is shown again, the page is seen again or the stream of changes opens again, at a
  // week's start, and where what the Now part says may have changed: a nightly workflow was read, a main turned red or
  // could not be read or came right, a stop stands or ends, or a round began or ended. While the view or the page is
  // hidden it reads nothing, and reads once as both are shown where something changed meanwhile.
  const paced = usePaced(forNow.read, SPAN_EVERY_MS, active);
  useOnChange(
    // default: an engine read that says no stop has none.
    engine.value === null ? null : JSON.stringify(engine.value.stopping ?? null),
    () => paced.runNow(),
  );
  useOnChange(
    items.value === null
      ? null
      : items.value.items
          .filter((item) => item.work.now.kind === 'round')
          .map((item) => item.work.number)
          .sort((a, b) => a - b)
          .join(' '),
    () => paced.runNow(),
  );
  useEffect(() => {
    const now = Date.now();
    const timer = window.setTimeout(() => paced.runNow(), nextWeekStart(now) - now);
    return () => window.clearTimeout(timer);
  }, [paced, forNow.value]);
  const readAll = useCallback(() => {
    engine.read();
    copies.read();
    paced.runNow();
  }, [engine, copies, paced]);
  useChanges((changed) => {
    if (changed.copies) copies.read();
    // What the Now part says of the nightly workflows and the mains is read at once.
    const now = changed.nightly === true || changed.main === true;
    if (changed.items || changed.works.length > 0) {
      engine.read();
      if (now) paced.runNow();
      else paced.ask();
    } else if (now) {
      paced.runNow();
    }
  }, readAll);

  const byNumber = useMemo(
    // default: the titles are only for numbers of items, and a failed read of the items is said in the line above the
    // view.
    () => new Map((items.value?.items ?? []).map((item) => [item.number, item])),
    [items.value],
  );
  return (
    <>
      <div className="view-line">
        <span className="view-name">System</span>
        <span className="view-end">
          {all && span.value !== null && (
            <span className="muted small" title={fullTime(span.value.now)}>
              {asOf(span.value.now, Date.now())}
            </span>
          )}
          <SpanLinks<Period>
            label="The span the numbers count over"
            value={period}
            choices={all ? SPANS.map((c) => (c.value === 'all' ? { ...c, title: READ_ALL_TIME_AGAIN } : c)) : SPANS}
            again={all ? span.read : undefined}
          />
        </span>
      </div>
      {[items.failed, engine.failed, span.failed, all ? week.failed : null, going.failed].some((f) => f !== null) && (
        <p className="read-failed" role="alert">
          {[
            items.failed && `The works could not be read: ${items.failed}.`,
            engine.failed && `The engine could not be read: ${engine.failed}.`,
            span.failed && `The span could not be read: ${span.failed}.`,
            all && week.failed && `The week under way could not be read: ${week.failed}.`,
            going.failed && `What the rounds under way have come to could not be read: ${going.failed}.`,
          ]
            .filter(Boolean)
            .join(' ')}{' '}
          What is shown is from before.
        </p>
      )}
      <main className="view-page">
        {items.value === null ? (
          <p className="message muted">Reading the system</p>
        ) : (
          <NowPart
            items={items.value}
            engine={engine.value}
            copies={copies.value}
            copiesFailed={copies.failed}
            system={forNow.value}
            going={going.value}
          />
        )}
        {span.value === null ? (
          span.failed === null && <p className="message muted">Reading the span</p>
        ) : (
          <>
            <Produced s={span.value} items={byNumber} />
            <WaitedPart s={span.value} />
            <SpentPart s={span.value} items={byNumber} />
            <GoneWrong s={span.value} items={byNumber} />
            <LoadPart s={span.value} />
          </>
        )}
      </main>
    </>
  );
}

/// Whether the owner needs to step in: the engine, the wait every work shares, the copies; the works by where they
/// stand, each count unfolding its works; and the rounds under way. While a stop of the engine stands, the engine says
/// when it is expected to end, and each round under way how much longer it is expected to take, as the span read last
/// gives them, and what each agent's round's calls have come to so far as the engine last said it.
export function NowPart({ items, engine, copies, copiesFailed, system, going }: {
  items: Items;
  engine: Engine | null;
  copies: Copies | null;
  copiesFailed: string | null;
  system: System | null;
  going: Going[] | null;
}) {
  const [open, setOpen] = useState<Standing | null>(null);
  // The works whose round is under way are in the list of the rounds under way, not among the numbers.
  const by = STANDINGS.filter((standing) => standing !== 'running').map((standing) => ({
    standing,
    list: items.items.filter((item) => standingOf(item.work) === standing),
  }));
  const running = items.items.filter((item) => item.work.now.kind === 'round');
  // The wait every work shares, said only where it holds a work.
  const shared = items.outage ? outageWords(items.outage) : null;
  const opened = by.find((b) => b.standing === open);
  // default: no engine read yet, or one with no stop standing, has no stop.
  const stopping = engine?.stopping ?? null;
  const heads = ['Work', 'Item', 'Project', 'Cell', 'Since', ...(stopping === null ? [] : ['To go']), ...CALLS];
  // When the engine is expected to end: once the last of the rounds under way has.
  // default: no stop is none.
  const last = system?.stopping?.rest ?? null;
  const ends =
    last === null
      ? ''
      : last.kind === 'expected'
        ? `, expected in about ${duration(last.ms)}`
        : ', one of them having taken longer than any round of its cell before';
  return (
    <PanelPart label="Now">
      <dl className="pairs view-pairs">
        <dt>Engine</dt>
        <dd>
          {engine === null
            ? 'not given'
            : stopping !== null
              ? `Stopping since ${clock(stopping.since)}${stopping.atOnce ? ', at once' : ''}: no round begins, and the engine ends once the rounds under way have ended${ends}`
              : engine.pausedTogether.byOwner + engine.pausedTogether.byEngine === 0
                ? `${engine.going} ${engine.going === 1 ? 'work goes' : 'works go'} on`
                : `${engine.going} ${engine.going === 1 ? 'work goes' : 'works go'} on, ${engine.pausedTogether.byOwner + engine.pausedTogether.byEngine} paused together${engine.pausedTogether.byEngine > 0 ? `, ${engine.pausedTogether.byEngine} of them by the engine as it started again` : ''}${engine.pausedTogether.since === null ? '' : `, the earliest batch since ${clock(engine.pausedTogether.since)}`}: none of those begins a round but to answer a note`}
        </dd>
        {/* Each project's slots, which bound its works alone: how many are taken of how many, and how many are free. */}
        {engine === null || engine.slots.length === 0 ? (
          <>
            <dt title="Rounds of agents under way of each project's works, of how many may be at once: projects.<name>.slots">
              Slots
            </dt>
            <dd>{engine === null ? 'not given' : 'no project has slots'}</dd>
          </>
        ) : (
          engine.slots.map((s) => (
            <Fragment key={s.project}>
              <dt title={`Rounds of agents under way of the works of ${s.project}, of how many may be at once: projects.${s.project}.slots`}>
                Slots of {s.project}
              </dt>
              <dd>{`${s.taken} taken of ${s.slots}, ${Math.max(s.slots - s.taken, 0)} free`}</dd>
            </Fragment>
          ))
        )}
        <dt>The wait every work shares</dt>
        <dd className={shared === null ? undefined : 'failed'}>{shared === null ? 'none' : <Coded text={shared} />}</dd>
        {/* A project whose main fails a test or a check on its head, which its works wait on, and no change of theirs mends; and
            one whose head could not be read at the latest look: each project once, with what is true of it. */}
        {/* default: no system read yet has no main to name, and `Reading the system` is said until it is. */}
        {mainEntries(system?.redMain ?? [], system?.unreadableMain ?? []).map((main) => (
          <Fragment key={main.project}>
            <dt>Main of {main.project}</dt>
            <dd className="failed">{main.said}</dd>
          </Fragment>
        ))}
        {/* A nightly workflow that failed on main: no work waits for it, and the end of what each failed job's step
            printed is a click away. */}
        {/* default: no system read yet has no red main to name, and `Reading the system` is said until it is. */}
        {nightlyReds(system?.redMain ?? []).map(({ project, since, nightly }) => (
          <Fragment key={`${project}/${nightly.workflow}`}>
            <dt>
              Nightly {nightly.workflow} of {project}
            </dt>
            <dd className="failed">
              {nightlyRedWords(nightly, since)}{' '}
              <a className="link" href={nightly.url} target="_blank" rel="noreferrer">
                the run
              </a>
              {nightly.jobs
                .filter((job) => job.tail !== undefined)
                .map((job, at) => (
                  // A matrix runs jobs of one name, so the name alone is no key.
                  <details key={`${at}:${job.name}`}>
                    <summary>{job.name}</summary>
                    <pre className="content">{job.tail}</pre>
                  </details>
                ))}
            </dd>
          </Fragment>
        ))}
        {/* A nightly workflow the engine cannot say as it is: one that has not run as it usually does, one that ran once, and
            one GitHub could not be read for; orange, but for what GitHub refused. */}
        {/* default: an engine that does not say of its nightly workflows sends none it cannot say. */}
        {(system?.nightlyUnknown ?? []).map((unknown) => (
          <Fragment key={`${unknown.project}/${unknown.workflow}`}>
            <dt>
              Nightly {unknown.workflow} of {unknown.project}
            </dt>
            <dd className={nightlyUnknownTone(unknown) === 'failed' ? 'failed' : 'warn-text'}>
              {nightlyUnknownWords(unknown)}
            </dd>
          </Fragment>
        ))}
        {/* An engine that keeps no copies, one that runs a script, has none to show. */}
        {copies?.state.kind !== 'notKept' && (
          <>
            <dt>Copies of the database</dt>
            <dd>
              {copies === null ? (
                <span className={copiesFailed ? 'failed' : 'muted'}>
                  {copiesFailed ? `could not be read: ${copiesFailed}` : 'reading'}
                </span>
              ) : (
                <CopiesFacts copies={copies} />
              )}
            </dd>
          </>
        )}
      </dl>
      <Tiles>
        {by.map(({ standing, list }) => {
          // What waits for the owner is counted by the one count, the things that wait, not the works they wait in.
          const waiting = standing === 'owner' ? waitingCount(list.map((item) => item.work)) : null;
          return (
            <Tile
              key={standing}
              // default: only the tile of the owner counts things that wait, the others count their works.
              value={waiting ?? list.length}
              label={waiting === null ? STANDING_WORDS[standing].name : waitCounted(waiting)}
              title={STANDING_WORDS[standing].title}
              open={open === standing}
              onOpen={list.length > 0 ? () => setOpen(open === standing ? null : standing) : undefined}
            />
          );
        })}
      </Tiles>
      {opened !== undefined && opened.list.length > 0 && (
        <ViewTable heads={['Work', 'Item', 'Now', 'Last']} label={STANDING_WORDS[opened.standing].name}>
          {opened.list.map((item) => (
            <tr key={item.work.number}>
              <td>
                <WorkLink work={item.work.number} />
              </td>
              <td className="view-cell-wide">
                <ItemName item={item.number} title={item.title} />
              </td>
              <td className="view-cell-wide">
                <NowLine work={item.work} />
              </td>
              <td className="small muted" title={item.work.last === null ? undefined : fullTime(item.work.last)}>
                {item.work.last === null ? 'nothing yet' : clock(item.work.last)}
              </td>
            </tr>
          ))}
        </ViewTable>
      )}
      <h4 className="view-sub label">Rounds under way {running.length}</h4>
      {running.length === 0 ? (
        <p className="muted">No round is under way</p>
      ) : (
        <ViewTable heads={heads} numbers={CALLS.map((_, n) => heads.length - CALLS.length + n)}>
          {running.map((item) => (
            <RunningRow
              key={item.work.number}
              item={item}
              // default: no stop is none, and while a stop stands a round the span does not list says `not known` in
              // its row.
              rests={stopping === null ? null : (system?.underWay ?? [])}
              going={going?.find((g) => runsAs(item, g))}
            />
          ))}
        </ViewTable>
      )}
    </PanelPart>
  );
}

/// The columns of what a round's calls have come to so far.
const CALLS = ['Context', 'Added', 'Per call', 'Per 1k characters', 'Cost'];

/// Whether the figures are those of the round the item's work has under way.
function runsAs(item: Item, g: Going): boolean {
  const now = item.work.now;
  return now.kind === 'round' && g.work === item.work.number && g.run === now.run && g.round === now.round;
}

/// What the run guard stops a round on, said where a figure it is judged by is.
const GUARD =
  'The run guard stops a round only where its growth over the round, its growth for each call after the first and its growth for each thousand characters of the message it was given are all past their lines.';

/// A round under way, with how much longer it is expected to take where `rests` gives what is under way, and what its
/// calls have come to so far where `going` gives it.
function RunningRow({ item, rests, going }: { item: Item; rests: UnderWay[] | null; going: Going | undefined }) {
  const now = item.work.now;
  if (now.kind !== 'round') return null;
  const rest = rests?.find(
    (u) => u.kind === 'round' && u.work === item.work.number && u.run === now.run && u.round === now.round,
  );
  return (
    <tr>
      <td>
        <RoundLink work={item.work.number} run={now.run} round={now.round} />
      </td>
      <td className="view-cell-wide">
        <ItemName item={item.number} title={item.title} />
      </td>
      <td>
        <ProjectName project={item.project} />
      </td>
      <td className="mono">{now.cell}</td>
      <td title={fullTime(now.since)}>{clock(now.since)}</td>
      {rests !== null && (
        <td title="How much longer the round is expected to take: the median of what the rounds of its cell that took longer had left at this point">
          {rest?.kind === 'round' && rest.rest ? restWords(rest.rest) : 'not known'}
        </td>
      )}
      <td className="num">
        {going?.context == null ? (
          <NotYet />
        ) : (
          <span title="The whole prompt of the round's latest call, in tokens">{tokens(going.context)}</span>
        )}
      </td>
      <td className="num">
        <FigureCell
          figure={going?.added}
          unit={tokens}
          says={`The tokens the round's context has grown by since it began. ${GUARD}`}
        />
      </td>
      <td className="num">
        <FigureCell
          figure={going?.perCall}
          unit={tokens}
          says={`The tokens its context has grown by for each call after the first, told from the second call. ${GUARD}`}
        />
      </td>
      <td className="num">
        <FigureCell
          figure={going?.perThousandChars}
          unit={tokens}
          says={`The tokens its context has grown by since the round began, for each thousand characters of the message it was given: a round whose message is large is expected to grow more. ${GUARD}`}
        />
      </td>
      <td className="num">
        <FigureCell
          figure={going?.cost}
          unit={dollars}
          says="What the round's calls cost so far, priced from the calls at their model's prices."
        />
      </td>
    </tr>
  );
}

/// What a round has no figure of yet: it has made no call, or it is an engine's own act, which makes none.
function NotYet() {
  return (
    <span className="muted" title="Told once the round has made a call; an engine's own act makes none">
      none yet
    </span>
  );
}

/// A figure of a round under way, with the line it is judged by beside it where the history gives one, in the colour of
/// a warning where it is past it; the pointer's tip says what it is and what gave the line.
function FigureCell({ figure, unit, says }: {
  figure: Figure | null | undefined;
  unit: (n: number) => string;
  says: string;
}) {
  if (figure === null || figure === undefined) return <NotYet />;
  const line = figure.line;
  const title =
    line === null
      ? `${says} No line yet: too few rounds to give one.`
      : `${says} Its line is ${unit(line.value)}, which ${lineWords(line)}; it is ${figure.past ? 'past' : 'within'} it.`;
  return (
    <span className={figure.past ? 'warn-text' : undefined} title={title}>
      {unit(figure.value)}
      {line !== null && <span className={figure.past ? undefined : 'muted'}> of {unit(line.value)}</span>}
    </span>
  );
}

/// How much longer something under way is expected to take, in words.
function restWords(rest: Rest): string {
  return rest.kind === 'expected' ? `about ${duration(rest.ms)}` : 'longer than any before';
}

/// How the copies stand, and when the newest was taken and kept off the machine, and the last that failed.
function CopiesFacts({ copies }: { copies: Copies }) {
  const tone = copiesTone(copies);
  const at = (time: number | null) => (time === null ? 'never' : clock(time));
  return (
    <>
      <span className={tone === 'quiet' ? undefined : tone === 'failed' ? 'failed' : 'warn-text'}>{copiesWords(copies)}</span>
      <span className="muted">
        {' '}
        · newest taken {at(copies.lastTaken)} · newest kept off this machine {at(copies.lastUploaded)}
        {copies.pending > 0 && ` · ${copies.pending} not yet kept off it`}
        {copies.lastFailure !== null &&
          ` · last failed ${clock(copies.lastFailure.at)}, at ${copies.lastFailure.step}: ${copies.lastFailure.why}`}
      </span>
    </>
  );
}

/// What the span produced: the works merged and cancelled and the items added, each count unfolding its list; how
/// long a merge took from its first round, and what it cost; and the commits that came into main outside the flow, the
/// merges main does not hold and the commits of main not by the installation's identity, each count unfolding its list,
/// with the projects the engine cannot say them of.
function Produced({ s, items }: { s: System; items: Map<number, Item> }) {
  type Open = 'merged' | 'cancelled' | 'added' | 'outside' | 'unreachable' | 'notBy';
  const [open, setOpen] = useState<Open | null>(null);
  const toggle = (what: Open, n: number) => (n > 0 ? () => setOpen(open === what ? null : what) : undefined);
  // default: an engine that does not say reads no project's main.
  const mains = s.outsideMain ?? [];
  const outside = outsideTotals(mains);
  const commits = commitRows(mains);
  const unreachable = mergeRows(mains);
  const notBy = notByRows(mains);
  // How many rows the list unfolded holds, of those it draws at most `ROWS` of.
  const lists = {
    merged: s.whole.counts.merged,
    cancelled: s.whole.counts.cancelled,
    added: s.whole.counts.added,
    outside: commits.length,
    unreachable: unreachable.length,
    notBy: notBy.length,
  };
  const listed =
    open === null ? 0 : lists[open];
  const avg = s.whole.mergedAverage;
  const perMerge = spentPerMerge(s.spent, s.whole.counts.merged);
  return (
    <PanelPart label="Produced">
      <Tiles>
        <Tile value={lists.merged} label="Works merged" open={open === 'merged'} onOpen={toggle('merged', lists.merged)} />
        <Tile
          value={lists.cancelled}
          label="Works cancelled"
          open={open === 'cancelled'}
          onOpen={toggle('cancelled', lists.cancelled)}
        />
        <Tile value={lists.added} label="Items added" open={open === 'added'} onOpen={toggle('added', lists.added)} />
        {mains.length > 0 && (
          <>
            <Tile
              value={outside.commits}
              label={OUTSIDE_WORDS.commits}
              title={OUTSIDE_WORDS.commitsTitle}
              open={open === 'outside'}
              onOpen={toggle('outside', outside.commits)}
              more={
                outside.cannot.length > 0 ? (
                  <span title={OUTSIDE_WORDS.cannotTitle}>{outside.cannot.length} not said</span>
                ) : undefined
              }
            />
            <Tile
              value={outside.merges}
              label={OUTSIDE_WORDS.merges}
              title={OUTSIDE_WORDS.mergesTitle}
              open={open === 'unreachable'}
              onOpen={toggle('unreachable', outside.merges)}
            />
            <Tile
              value={outside.notBy}
              label={OUTSIDE_WORDS.notBy}
              title={OUTSIDE_WORDS.notByTitle}
              open={open === 'notBy'}
              onOpen={toggle('notBy', outside.notBy)}
            />
          </>
        )}
        <Tile
          value={avg?.tookMs == null ? 'none' : duration(avg.tookMs)}
          label="To merge, on average"
          title="From a merged work's first round to its merge"
        />
        <Tile
          value={perMerge === null ? 'none' : dollars(perMerge)}
          more={avg === null ? undefined : `the merged works' own: ${dollars(avg.usdMicros)}`}
          label="A merge's cost, on average"
          title="What the span spent in all, the rounds that ended in it and the keep-warm pings, for each work merged in it: what the works that did not merge and the rounds sent back or failed cost is in it. Beside it, what the merged works cost themselves on average, from their first round to the merge, some of which may be before the span."
        />
      </Tiles>
      {open === 'merged' && (
        <ViewTable heads={['Item', 'Work', 'Merged', 'Took', 'Under way', 'Cost']} numbers={[3, 4, 5]}>
          {s.merged.map((m) => (
            <tr key={m.work}>
              <td className="view-cell-wide">
                <ItemName item={m.item} title={items.get(m.item)?.title} />
              </td>
              <td>
                <WorkLink work={m.work} />
              </td>
              <td title={fullTime(m.at)}>{clock(m.at)}</td>
              <td className="num">{m.from === null ? 'none' : duration(m.at - m.from)}</td>
              <td className="num">{duration(m.spent.workingMs)}</td>
              <td className="num">{dollars(m.spent.usdMicros)}</td>
            </tr>
          ))}
        </ViewTable>
      )}
      {open === 'cancelled' && (
        <ViewTable heads={['Item', 'Work', 'Cancelled', 'Why']}>
          {s.cancelled.map((c) => (
            <tr key={c.work}>
              <td className="view-cell-wide">
                <ItemName item={c.item} title={items.get(c.item)?.title} />
              </td>
              <td>
                <WorkLink work={c.work} />
              </td>
              <td title={fullTime(c.at)}>{clock(c.at)}</td>
              {/* default: a cancel with no reason has no hint, and says so in words below. */}
              <td className="view-cell-wide" title={c.why ?? undefined}>
                {/* default: a cancel with no reason says that none was given, in words. */}
                {c.why ?? <span className="muted">{CANCELLED_WHY.none}</span>}
              </td>
            </tr>
          ))}
        </ViewTable>
      )}
      {open === 'added' && (
        <ViewTable heads={['Item', 'Work', 'Added']}>
          {s.added.slice(0, ROWS).map((a) => (
            <tr key={a.work}>
              <td className="view-cell-wide">
                <ItemName item={a.item} title={items.get(a.item)?.title} />
              </td>
              <td>
                <WorkLink work={a.work} />
              </td>
              <td title={fullTime(a.at)}>{clock(a.at)}</td>
            </tr>
          ))}
        </ViewTable>
      )}
      {open === 'outside' && (
        <ViewTable heads={['Project', 'Commit', 'Committed', 'Author', 'Subject', 'Pull request']}>
          {commits.slice(0, ROWS).map(({ project, commit }) => (
            <tr key={`${project}/${commit.sha}`}>
              <td>
                <ProjectName project={project} />
              </td>
              <td className="mono" title={commit.sha}>
                {commit.sha.slice(0, 9)}
              </td>
              <td title={fullTime(commit.time)}>{clock(commit.time)}</td>
              <td>{commit.author}</td>
              <td className="view-cell-wide" title={commit.subject}>
                {commit.subject}
              </td>
              <td>{pullsWords(commit)}</td>
            </tr>
          ))}
        </ViewTable>
      )}
      {open === 'unreachable' && (
        <ViewTable heads={['Project', 'Item', 'Work', 'Recorded', 'How', 'Pull request']} numbers={[5]}>
          {unreachable.slice(0, ROWS).map(({ project, merge }) => (
            <tr key={`${project}/${merge.work}/${merge.pull}`}>
              <td>
                <ProjectName project={project} />
              </td>
              <td className="view-cell-wide">
                <ItemName item={merge.item} title={items.get(merge.item)?.title} />
              </td>
              <td>
                <WorkLink work={merge.work} />
              </td>
              <td title={fullTime(merge.at)}>{clock(merge.at)}</td>
              <td title={merge.why}>{byWords(merge)}</td>
              <td className="num">{merge.pull}</td>
            </tr>
          ))}
        </ViewTable>
      )}
      {open === 'notBy' && (
        <ViewTable heads={['Project', 'Commit', 'On main', 'Author', 'Committer', 'Subject']}>
          {notBy.slice(0, ROWS).map(({ project, commit }) => (
            <tr key={`${project}/${commit.sha}`}>
              <td>
                <ProjectName project={project} />
              </td>
              <td className="mono" title={commit.sha}>
                {commit.sha.slice(0, 9)}
              </td>
              <td title={fullTime(commit.time)}>{clock(commit.time)}</td>
              <td>{commit.author}</td>
              <td>{commit.committer}</td>
              <td className="view-cell-wide" title={commit.subject}>
                {commit.subject}
              </td>
            </tr>
          ))}
        </ViewTable>
      )}
      <More shown={Math.min(ROWS, listed)} of={listed} />
      {mains.map((main) => (
        <Fragment key={main.project}>
          {main.cannot !== undefined && (
            <p className="small warn-text">
              {main.project}: {cannotWords(main.cannot)}
            </p>
          )}
          {untoldWords(main) !== null && (
            <p className="small muted">
              {main.project}: {untoldWords(main)}
            </p>
          )}
        </Fragment>
      ))}
    </PanelPart>
  );
}

/// What the works waited for over the span: for each cause how long they stopped, how often and for how long at a time;
/// how long the calls and rounds that waited for CI took, and how long its jobs waited for a runner; how many works held
/// a slot and how many ran, against how many slots there were; and, over more than one week, each week by itself. What
/// the engine does not know is said, never shown as nothing.
export function WaitedPart({ s }: { s: System }) {
  const waited = s.waited;
  if (waited === undefined) return null;
  const ci = waited.ci;
  const o = waited.occupancy;
  const stopsWords = (stops: number, what: string) => `${stops} ${stops === 1 ? what : `${what}s`}`;
  return (
    <PanelPart label="Waited">
      <Tiles>
        {waitedBy(waited).map((by) => (
          <Tile
            key={by.reason}
            value={took(by.totalMs)}
            more={[stopsWords(by.stops, 'stop'), endedWords(by)].filter(Boolean).join(' · ')}
            label={WAIT_WORDS[by.reason].name}
            title={`${WAIT_WORDS[by.reason].title}. ${
              by.longestMs === null ? '' : `The longest stop that ended: ${duration(by.longestMs)}. `
            }Counted where a stop ended; a stop still going on counts its time so far.`}
          />
        ))}
      </Tiles>
      <Tiles>
        <Tile
          value={took(ci.totalMs)}
          more={[stopsWords(ci.stops, 'call'), endedWords(ci)].filter(Boolean).join(' · ')}
          label={WAITED_WORDS.ci}
          title={WAITED_WORDS.ciTitle}
        />
        <Tile
          value={ci.queuedMedianMs === null ? 'not kept' : duration(ci.queuedMedianMs)}
          more={
            ci.queuedLongestMs === null
              ? undefined
              : `${WAITED_WORDS.longest} ${duration(ci.queuedLongestMs)} · ${stopsWords(ci.jobs, 'job')}`
          }
          label={WAITED_WORDS.queued}
          title={`${WAITED_WORDS.queuedTitle}. Jobs run before the engine kept it say none.`}
        />
        <Tile
          value={works(o.takingAvg)}
          more={`${o.takingPeak} at most, of ${slotsWords(o.slots, o.recorded)}`}
          label={WAITED_WORDS.taking}
          title={takingTitle(o)}
        />
        <Tile
          value={works(o.runningAvg)}
          more={`${o.runningPeak} at most`}
          label={WAITED_WORDS.running}
          title={WAITED_WORDS.runningTitle}
        />
      </Tiles>
      {s.weeks.length > 1 && (
        <>
          <h4 className="view-sub label">Week by week</h4>
          <ViewTable
            heads={[
              WAITED_WORDS.week,
              ...WAIT_REASONS.map((reason) => WAIT_WORDS[reason].name),
              WAITED_WORDS.ci,
              WAITED_WORDS.taking,
              WAITED_WORDS.running,
            ]}
            numbers={[1, 2, 3, 4, 5, 6, 7, 8]}
          >
            {s.weeks.map((w) => (
              <tr key={w.start}>
                <td title={fullTime(w.start)}>{clock(w.start).slice(0, 5)}</td>
                {weekCells(w).map((cell, i) => (
                  <td key={WAIT_REASONS[i]} className="num" title={WAIT_WORDS[WAIT_REASONS[i]].title}>
                    {cell}
                  </td>
                ))}
                <td className="num">{w.waited === undefined ? '' : took(w.waited.ciMs)}</td>
                <td className="num" title={w.waited === undefined ? undefined : takingTitle(w.waited.occupancy)}>
                  {w.waited === undefined ? '' : takingWords(w.waited.occupancy)}
                </td>
                <td className="num">
                  {w.waited === undefined
                    ? ''
                    : crowdWords(w.waited.occupancy.runningAvg, w.waited.occupancy.runningPeak)}
                </td>
              </tr>
            ))}
          </ViewTable>
        </>
      )}
      <p className="small muted">{WAITED_WORDS.beforeFirstRound}</p>
      {waited.unseparated.totalMs > 0 && (
        <p className="small muted">
          {took(waited.unseparated.totalMs)} {WAITED_WORDS.unseparated}
        </p>
      )}
      {waited.uncounted > 0 && (
        <p className="small muted">
          {waited.uncounted} {WAITED_WORDS.uncounted}
        </p>
      )}
    </PanelPart>
  );
}

/// What a round ran on, in the table by model.
function ranOnWords(on: RanOn) {
  switch (on.kind) {
    case 'model':
      return on.model;
    case 'act':
      return <span className="muted">none: the engine's own acts</span>;
    case 'notRecorded':
      return <span className="muted">not recorded: agents' rounds kept before their tries were</span>;
  }
}

/// What a list leaves out after the rows it draws, and which they are: the earliest, unless it says otherwise.
function More({ shown, of, which = 'the earliest' }: { shown: number; of: number; which?: string }) {
  return of > shown ? <p className="small muted">and {of - shown} more, {which}</p> : null;
}

/// The columns of the rounds sent back, by item.
const SENT_BACK_HEADS = ['Item', 'Work', 'Sent back', 'Reasons', 'Cells', 'Cost', 'Latest'];

/// A cost's share of the span's.
const shareOf = (spent: Spent, of: Spent) => (of.usdMicros === 0 ? 'none' : percent(spent.usdMicros / of.usdMicros));

/// Where the span's money and time went: in all, week by week over more than one week, by project, by cell, by model,
/// and by work, the costliest first. The projects together spent what the span did.
function SpentPart({ s, items }: { s: System; items: Map<number, Item> }) {
  const share = cacheShare(s.spent);
  return (
    <PanelPart label="Spent">
      <Tiles>
        <Tile value={costWords(s.spent)} label="Cost" />
        <Tile value={s.spent.rounds} label="Rounds" />
        <Tile value={duration(s.spent.workingMs)} label="Under way" title="How long the rounds were under way" />
        <Tile value={tokens(allTokens(s.spent))} label="Tokens" more={tokensWords(s.spent)} />
        <Tile
          value={share === null ? 'none' : percent(share)}
          label="Read from the cache"
          title="The share of the tokens sent that the prompt cache gave"
        />
        {s.pinged && s.pinged.rounds > 0 && (
          <Tile
            value={costWords(s.pinged)}
            label="Keep-warm pings"
            title={`${s.pinged.rounds} pings, which keep the sessions of lines that wait in the prompt cache`}
          />
        )}
      </Tiles>
      {s.weeks.length > 1 && (
        <>
          <h4 className="view-sub label">Week by week</h4>
          <ViewTable
            heads={[
              'Week of',
              'Cost',
              'Rounds',
              'Pings',
              'Merged',
              'Cancelled',
              'Added',
              'Sent back',
              'Failed',
              'Outside flow',
              'Not on main',
            ]}
            numbers={[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]}
          >
            {s.weeks.map((w) => (
              <tr key={w.start}>
                <td title={fullTime(w.start)}>{clock(w.start).slice(0, 5)}</td>
                <td className="num">{dollars(w.spent.usdMicros)}</td>
                <td className="num">{w.spent.rounds}</td>
                <td className="num" title={w.pinged ? `${w.pinged.rounds} keep-warm pings` : undefined}>
                  {/* default: `pinged` is absent from an engine that keeps no keep-warm pings, so a week without it
                     spent nothing on pings. */}
                  {dollars(w.pinged?.usdMicros ?? 0)}
                </td>
                <td className="num">{w.merged}</td>
                <td className="num">{w.cancelled}</td>
                <td className="num">{w.added}</td>
                <td className="num">{w.sentBack}</td>
                <td className="num">{w.failed}</td>
                <td className="num" title={OUTSIDE_WORDS.commitsTitle}>
                  {w.outsideMain}
                </td>
                <td className="num" title={OUTSIDE_WORDS.mergesTitle}>
                  {w.unreachable}
                </td>
              </tr>
            ))}
          </ViewTable>
        </>
      )}
      {s.byProject.length > 0 && (
        <>
          <h4 className="view-sub label">By project</h4>
          <ViewTable heads={['Project', 'Rounds', 'Under way', 'Cost', 'Share']} numbers={[1, 2, 3, 4]}>
            {s.byProject.map((p) => (
              <tr key={JSON.stringify(p.project)}>
                <td>
                  <ProjectName project={p.project} />
                </td>
                <td className="num">{p.spent.rounds}</td>
                <td className="num">{duration(p.spent.workingMs)}</td>
                <td className="num">{dollars(p.spent.usdMicros)}</td>
                <td className="num">{shareOf(p.spent, s.spent)}</td>
              </tr>
            ))}
          </ViewTable>
        </>
      )}
      <h4 className="view-sub label">By cell</h4>
      {s.byCell.length === 0 ? (
        <p className="muted">No round ended in the span</p>
      ) : (
        <ViewTable heads={['Cell', 'Flow', 'Rounds', 'Under way', 'Cost', 'Share']} numbers={[2, 3, 4, 5]}>
          {s.byCell.map((c) => (
            <tr key={`${c.flow}/${c.cell}`}>
              <td className="mono">{c.cell}</td>
              <td className="mono muted">{c.flow}</td>
              <td className="num">{c.spent.rounds}</td>
              <td className="num">{duration(c.spent.workingMs)}</td>
              <td className="num">{dollars(c.spent.usdMicros)}</td>
              <td className="num">{shareOf(c.spent, s.spent)}</td>
            </tr>
          ))}
        </ViewTable>
      )}
      {s.byModel.length > 0 && (
        <>
          <h4 className="view-sub label">By model</h4>
          <ViewTable heads={['Model', 'Rounds', 'Tokens', 'Cost', 'Share']} numbers={[1, 2, 3, 4]}>
            {s.byModel.map((m) => (
              <tr key={m.on.kind === 'model' ? m.on.model : m.on.kind}>
                <td className={m.on.kind === 'model' ? 'mono' : undefined}>{ranOnWords(m.on)}</td>
                <td className="num">{m.spent.rounds}</td>
                <td className="num" title={tokensWords(m.spent)}>
                  {tokens(allTokens(m.spent))}
                </td>
                <td className="num">{dollars(m.spent.usdMicros)}</td>
                <td className="num">{shareOf(m.spent, s.spent)}</td>
              </tr>
            ))}
          </ViewTable>
        </>
      )}
      {s.byWork.length > 0 && (
        <>
          <h4 className="view-sub label">The costliest works</h4>
          <ViewTable heads={['Work', 'Item', 'Rounds', 'Under way', 'Cost', 'Share']} numbers={[2, 3, 4, 5]}>
            {s.byWork.slice(0, 10).map((w) => (
              <tr key={w.work}>
                <td>
                  <WorkLink work={w.work} />
                </td>
                <td className="view-cell-wide">
                  <ItemName item={w.item} title={items.get(w.item)?.title} />
                </td>
                <td className="num">{w.spent.rounds}</td>
                <td className="num">{duration(w.spent.workingMs)}</td>
                <td className="num">{dollars(w.spent.usdMicros)}</td>
                <td className="num">{shareOf(w.spent, s.spent)}</td>
              </tr>
            ))}
          </ViewTable>
          {s.whole.counts.byWork > 10 && <p className="small muted">and {s.whole.counts.byWork - 10} more</p>}
        </>
      )}
    </PanelPart>
  );
}

/// Names each with how many rounds it holds of, on one line, the most first: a reason by its key in `[faults]` of
/// `agents/return/sent_back.toml` and the block or name it is about, in the monospace as the Step shows them, or a cell.
function CountedList({ list }: { list: Counted[] }) {
  return (
    <>
      {list.map((c, i) => (
        <Fragment key={c.name}>
          {i > 0 && ', '}
          <span className="mono">{c.name}</span>
          <span className="muted"> ×{c.rounds}</span>
        </Fragment>
      ))}
    </>
  );
}

/// The words of a counted list, whole, for the pointer's tip.
const countedWords = (list: Counted[]) => list.map((c) => `${c.name} ×${c.rounds}`).join(', ');

/// What the span wasted or saw go wrong: the rounds sent back and what they cost, the count unfolding them by item, the
/// items most sent back first, each with why, where and when; and the rounds that failed, the latest first, each with
/// its cause.
function GoneWrong({ s, items }: { s: System; items: Map<number, Item> }) {
  const [openSent, setOpenSent] = useState(false);
  const { counts, sentBackSpent: sentBack, failedSpent: failed, sentBackByItem: byItem } = s.whole;
  return (
    <PanelPart label="Gone wrong">
      <Tiles>
        <Tile
          value={counts.sentBack}
          label="Rounds sent back"
          more={counts.sentBack > 0 ? costWords(sentBack) : undefined}
          title="Rounds given back what the round before handed in, which did not meet what the flow requires; pressed, they are listed by item"
          open={openSent}
          onOpen={counts.sentBack > 0 ? () => setOpenSent(!openSent) : undefined}
        />
        <Tile
          value={counts.failed}
          label="Rounds failed"
          more={counts.failed > 0 ? costWords(failed) : undefined}
        />
      </Tiles>
      {openSent && (
        <ViewTable heads={SENT_BACK_HEADS} numbers={[2, 5]} label="Rounds sent back, by item">
          {byItem.slice(0, ROWS).map((b) => (
            <tr key={b.item}>
              <td className="view-cell-wide">
                <ItemName item={b.item} title={items.get(b.item)?.title} />
              </td>
              <td>
                <WorkLink work={b.work} />
              </td>
              <td className="num" title="How many of the item's rounds were given back what the round before handed in">
                {b.rounds}
              </td>
              <td
                className="view-cell-wide"
                title={`${countedWords(b.reasons)}: each reason by its key in [faults] of agents/return/sent_back.toml and the block or name it is about, with how many of these rounds were told it; the work's Step gives what was recorded of each`}
              >
                <CountedList list={b.reasons} />
              </td>
              <td title={`${countedWords(b.cells)}: each cell with how many of these rounds ran it`}>
                <CountedList list={b.cells} />
              </td>
              <td
                className="num"
                title={
                  b.underWay === 0
                    ? 'What these rounds took'
                    : `What these rounds took, but ${b.underWay} still under way, counted once it ends`
                }
              >
                {dollars(b.spent.usdMicros)}
              </td>
              <td title={fullTime(b.latest)}>{clock(b.latest)}</td>
            </tr>
          ))}
        </ViewTable>
      )}
      {openSent && (
        <More shown={Math.min(ROWS, byItem.length)} of={counts.sentBackItems} which="the items sent back least" />
      )}
      <h4 className="view-sub label">The latest rounds that failed</h4>
      {s.failed.length === 0 ? (
        <p className="muted">No round failed in the span</p>
      ) : (
        <>
          <ViewTable heads={['Ended', 'Work', 'Item', 'Cell', 'Cause', 'Why']}>
            {s.failed.slice(0, ROWS).map((f) => (
              <tr key={`${f.work}/${f.run}/${f.round}`}>
                <td title={fullTime(f.ended)}>{clock(f.ended)}</td>
                <td>
                  <RoundLink work={f.work} run={f.run} round={f.round} />
                </td>
                <td className="view-cell-wide">
                  <ItemName item={f.item} title={items.get(f.item)?.title} />
                </td>
                <td className="mono">{f.cell}</td>
                <td title={f.failure}>{failureWords(f.failure)}</td>
                <td className="view-cell-wide failed" title={f.why}>
                  {f.why}
                </td>
              </tr>
            ))}
          </ViewTable>
          <More shown={Math.min(ROWS, s.failed.length)} of={counts.failed} />
        </>
      )}
    </PanelPart>
  );
}
