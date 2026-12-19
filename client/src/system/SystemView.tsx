// The reports behind the System charts: how the whole system stands, in parts, each for what the owner does with it. Now says whether the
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

import { Fragment, type ReactNode, useCallback, useEffect, useMemo, useState } from 'react';

import { CHOICE_KEYS, write } from '../kept';
import { AsOf, Coded, PanelPart, ReadFailed, RoundLink, SpanLinks, Switch } from '../parts';
import { hashOf, type Period } from '../route';
import type { Copies, Engine, Item, Items, RunningScope, Spent } from '../works-api';
import { NowLine } from '../works/marks';
import { useChanges, useEngine, useGoings, useItems, useReading, useSource } from '../works/source';
import { waitingCount } from '../works/waiting';
import {
  allTokens,
  andMoreWords,
  atMostWords,
  CANCELLED_WHY,
  clock,
  COPIES_WORDS,
  copiesFailedWords,
  costWords,
  crowdWords,
  dollars,
  duration,
  failureWords,
  fullTime,
  GONE_WRONG_WORDS,
  lineWords,
  moreWords,
  NONE_WORD,
  NOW_WORDS,
  outageWords,
  OUTSIDE_WORDS,
  PRODUCED_WORDS,
  queuedMoreWords,
  queuedTitleWords,
  RAN_ON_WORDS,
  READ_ALL_TIME_AGAIN,
  runGuardSays,
  SPAN_WORDS,
  SPENT_WORDS,
  SYSTEM_SHARED_WORDS,
  SYSTEM_CHARTS,
  SYSTEM_TIMELINE,
  SYSTEM_WORDS,
  systemReadFailedWords,
  STANDING_WORDS,
  takingMoreWords,
  tokens,
  tokensWords,
  waitCounted,
  waitedCountWords,
  waitTitleWords,
  WAIT_WORDS,
  WAITED_WORDS,
  worksAverage,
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
import { copiesTone, copiesWords, isShown, type ShownCopies } from './copies';
import { Charts } from './Charts';
import { Overview } from './Overview';
import { LoadPart } from './LoadPart';
import { ItemName, ProjectName, ShareBar, Tile, Tiles, ViewTable, WorkLink } from './parts';
import { byWords, cannotWords, commitRows, mergeRows, notByRows, outsideTotals, pullsWords, untoldWords } from './outside';
import { nightlyRedWords, nightlyReds, nightlyUnknownTone, nightlyUnknownWords } from './redMain';
import { mainEntries } from './unreadableMain';
import { endedWords, takingTitle, takingWords, took, waitedBy, weekCells, OUTSIDE_WAIT_REASONS, WAIT_REASONS } from './waited';
import {
  cacheShare,
  percent,
  type ShownStanding,
  STANDINGS,
  type Standing,
  standingOf,
  spentPerMerge,
  nextWeekStart,
  weekStarts,
} from './standing';
import { SPAN_EVERY_MS, useOnChange, usePaced } from './paced';

const SPANS: { value: Period; name: string; href: string; title: string }[] = [
  {
    value: 'week',
    name: SPAN_WORDS.week.name,
    href: hashOf({ view: 'system', period: 'week' }),
    title: SPAN_WORDS.week.title,
  },
  {
    value: '4w',
    name: SPAN_WORDS['4w'].name,
    href: hashOf({ view: 'system', period: '4w' }),
    title: SPAN_WORDS['4w'].title,
  },
  {
    value: 'all',
    name: SPAN_WORDS.all.name,
    href: hashOf({ view: 'system', period: 'all' }),
    title: SPAN_WORDS.all.title,
  },
];

/// How many rows of a long list are drawn before the rest are counted: as many as the engine gives of one.
const ROWS = LISTED;

/// The running scope with nothing open, as an engine too old to say its running scope is read.
const NO_SCOPE: RunningScope = { open: [], whole: false };

export function SystemView({ period, active = true }: { period: Period; active?: boolean }) {
  const { loadChartPage } = useSystemSource();
  const [details, showDetails] = useState(period !== 'week');
  const openDetails = useCallback(() => showDetails(true), []);
  if (!loadChartPage) return <SystemDetails period={period} active={active} />;
  return (
    <>
      <Charts read={loadChartPage} openDetails={openDetails} active={active && !details} hidden={details} />
      {details && <SystemDetails period={period} active={active} back={() => showDetails(false)} />}
    </>
  );
}

function SystemDetails({ period, active, back }: { period: Period; active: boolean; back?: () => void }) {
  const works = useSource();
  const system = useSystemSource();
  const items = useItems();
  const engine = useEngine();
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
  // A change of period must never label the previous period's figures with the new dates.
  const span = useReading(loadSpan, false);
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
  // The engine's state is read for every part that shows it (`useEngine`), as each change comes and as the stream opens again,
  // so that this view asks for it no more.
  const readAll = useCallback(() => {
    copies.read();
    paced.runNow();
  }, [copies, paced]);
  useChanges((changed) => {
    if (changed.copies) copies.read();
    // What the Now part says of the nightly workflows and the mains is read at once.
    const now = changed.nightly === true || changed.main === true;
    if (changed.items || changed.works.length > 0) {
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
  const [choice, show] = useState('overview');
  const sections = [
    { value: 'overview', name: SYSTEM_CHARTS.overview },
    { value: 'produced', name: SYSTEM_WORDS.partProduced },
    ...(span.value === null || span.value.waited ? [{ value: 'waited', name: SYSTEM_WORDS.partWaited }] : []),
    { value: 'spent', name: SYSTEM_WORDS.partSpent },
    { value: 'wrong', name: SYSTEM_WORDS.partGoneWrong },
    ...(span.value === null || span.value.load ? [{ value: 'load', name: SYSTEM_WORDS.partLoad }] : []),
  ];
  const part = sections.some((option) => option.value === choice) ? choice : 'overview';
  return (
    <>
      <div className="view-line">
        <span className="view-name">{SYSTEM_WORDS.name}</span>
        {back && <button title={SYSTEM_TIMELINE.backTitle} onClick={back}>{SYSTEM_TIMELINE.back}</button>}
        <span className="system-jumps">
          <Switch label={SYSTEM_CHARTS.sections} value={part} onChange={show}
            choices={sections.map((entry) => ({ ...entry, title: SYSTEM_CHARTS.jump(entry.name) }))} />
        </span>
        <span className="view-end">
          {all && span.value !== null && <AsOf at={span.value.now} now={Date.now()} />}
          <SpanLinks<Period>
            label={SYSTEM_WORDS.spanLabel}
            value={period}
            choices={all ? SPANS.map((c) => (c.value === 'all' ? { ...c, title: READ_ALL_TIME_AGAIN } : c)) : SPANS}
            again={all ? span.read : undefined}
          />
        </span>
      </div>
      {[items.failed, engine.failed, span.failed, all ? week.failed : null, going.failed].some((f) => f !== null) && (
        <ReadFailed>
          {systemReadFailedWords([
            ...(items.failed ? [{ read: 'works' as const, why: items.failed }] : []),
            ...(engine.failed ? [{ read: 'engine' as const, why: engine.failed }] : []),
            ...(span.failed ? [{ read: 'span' as const, why: span.failed }] : []),
            ...(all && week.failed ? [{ read: 'week' as const, why: week.failed }] : []),
            ...(going.failed ? [{ read: 'going' as const, why: going.failed }] : []),
          ])}
        </ReadFailed>
      )}
      <main className="system-page">
        {/* Keep the owner's choice of chart and each open list while another part is shown. */}
        <div className="view-page" hidden={part !== 'overview'}>
          {items.value === null ? (
            <p className="message muted">{SYSTEM_WORDS.readingSystem}</p>
          ) : (
            <NowPart
              items={items.value}
              engine={engine.value}
              copies={copies.value}
              copiesFailed={copies.failed}
              system={forNow.value}
              going={going.value}
            >
              {span.value ? <Overview s={span.value} items={byNumber} period={period} /> :
                span.failed === null && <p className="message muted">{SYSTEM_WORDS.readingSpan}</p>}
            </NowPart>
          )}
        </div>
        {span.value === null ? (
          span.failed === null && part !== 'overview' && <p className="message muted">{SYSTEM_WORDS.readingSpan}</p>
        ) : (
          <>
            <div className="view-page" hidden={part !== 'produced'}><Produced s={span.value} items={byNumber} /></div>
            <div className="view-page" hidden={part !== 'waited'}><WaitedPart s={span.value} /></div>
            <div className="view-page" hidden={part !== 'spent'}><SpentPart s={span.value} items={byNumber} /></div>
            <div className="view-page" hidden={part !== 'wrong'}><GoneWrong s={span.value} items={byNumber} /></div>
            <div className="view-page" hidden={part !== 'load'}><LoadPart s={span.value} /></div>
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
export function NowPart({ items, engine, copies, copiesFailed, system, going, children }: {
  children?: ReactNode;
  items: Items;
  engine: Engine | null;
  copies: Copies | null;
  copiesFailed: string | null;
  system: System | null;
  going: Going[] | null;
}) {
  const [open, setOpen] = useState<Standing | null>(null);
  // The works whose round is under way are in the list of the rounds under way, not among the numbers.
  const by = STANDINGS.filter((standing): standing is ShownStanding => standing !== 'running').map((standing) => ({
    standing,
    list: items.items.filter((item) => standingOf(item.work) === standing),
  }));
  const running = items.items.filter((item) => item.work.now.kind === 'round');
  // The wait every work shares, said only where it holds a work.
  const shared = items.outage ? outageWords(items.outage) : null;
  const opened = by.find((b) => b.standing === open);
  // default: no engine read yet, or one with no stop standing, has no stop.
  const stopping = engine?.stopping ?? null;
  const heads = [
    NOW_WORDS.heads.work,
    NOW_WORDS.heads.item,
    NOW_WORDS.heads.project,
    NOW_WORDS.heads.cell,
    NOW_WORDS.heads.since,
    ...(stopping === null ? [] : [NOW_WORDS.heads.toGo]),
    ...NOW_WORDS.calls,
  ];
  // The estimate covers current rounds. More checks or merges can still follow.
  // default: no stop is none.
  const last = system?.stopping?.rest ?? null;
  const ends =
    last === null
      ? ''
      : last.kind === 'expected'
        ? NOW_WORDS.endsExpected(last.ms)
        : NOW_WORDS.endsLonger;
  const copyIssue = copiesFailed !== null || (copies !== null && isShown(copies) && copiesTone(copies) !== 'quiet');
  const copyRow = (copies === null || isShown(copies)) && (
    <>
      <dt>{NOW_WORDS.copies}</dt>
      <dd>
        {copiesFailed !== null && <span className="failed">{copiesFailedWords(copiesFailed)}</span>}
        {copiesFailed !== null && copies !== null && ' '}
        {copies !== null ? <CopiesFacts copies={copies} /> :
          copiesFailed === null && <span className="muted">{NOW_WORDS.reading}</span>}
      </dd>
    </>
  );
  // Only the fact needing attention comes out of the fold. Keep the charts in place as other readings change.
  const routine = (
    <dl className="pairs view-pairs">
      {stopping === null && (
        <>
          <dt>{NOW_WORDS.engine}</dt>
          <dd>
            {/* default: an engine too old to say its running scope has nothing open. */}
            {engine === null ? NOW_WORDS.notGiven : NOW_WORDS.engineSaid(engine.scope ?? NO_SCOPE)}
          </dd>
        </>
      )}
      {/* Each project's slots, which bound its works alone: how many are taken of how many, and how many are free. */}
      {engine === null || engine.slots.length === 0 ? (
        <>
          <dt title={NOW_WORDS.slotsTitle}>{NOW_WORDS.slots}</dt>
          <dd>{engine === null ? NOW_WORDS.notGiven : NOW_WORDS.noProjectSlots}</dd>
        </>
      ) : (
        engine.slots.map((s) => (
          <Fragment key={s.project}>
            <dt title={NOW_WORDS.slotsOfTitle(s.project)}>{NOW_WORDS.slotsOf(s.project)}</dt>
            <dd>{NOW_WORDS.slotsHeld(s.taken, s.slots, Math.max(s.slots - s.taken, 0))}</dd>
          </Fragment>
        ))
      )}
      {shared === null && <><dt>{NOW_WORDS.shared}</dt><dd>{NONE_WORD}</dd></>}
      {!copyIssue && copyRow}
    </dl>
  );
  return (
    <PanelPart label={SYSTEM_WORDS.partNow}>
      <dl className="pairs system-alerts">
        {stopping !== null && (
          <>
            <dt>{NOW_WORDS.engine}</dt>
            <dd className="warn-text">{NOW_WORDS.stopping(stopping.since, stopping.atOnce, ends)}</dd>
          </>
        )}
        {shared !== null && <><dt>{NOW_WORDS.shared}</dt><dd className="failed"><Coded text={shared} /></dd></>}
        {/* A project whose main fails a test or a check on its head, which its works wait on, and no change of theirs mends; and
            one whose head could not be read at the latest look: each project once, with what is true of it. */}
        {/* default: no system read yet has no main to name, and `Reading the system` is said until it is. */}
        {mainEntries(system?.redMain ?? [], system?.unreadableMain ?? []).map((main) => (
          <Fragment key={main.project}>
            <dt>{NOW_WORDS.mainOf(main.project)}</dt>
            <dd className="failed">{main.said}</dd>
          </Fragment>
        ))}
        {/* A nightly workflow that failed on main: no work waits for it, and the end of what each failed job's step
            printed is a click away. */}
        {/* default: no system read yet has no red main to name, and `Reading the system` is said until it is. */}
        {nightlyReds(system?.redMain ?? []).map(({ project, since, nightly }) => (
          <Fragment key={`${project}/${nightly.workflow}`}>
            <dt>{NOW_WORDS.nightlyOf(nightly.workflow, project)}</dt>
            <dd className="failed">
              {nightlyRedWords(nightly, since)}{' '}
              <a className="link" href={nightly.url} target="_blank" rel="noreferrer">
                {NOW_WORDS.theRun}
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
            <dt>{NOW_WORDS.nightlyOf(unknown.workflow, unknown.project)}</dt>
            <dd className={nightlyUnknownTone(unknown) === 'failed' ? 'failed' : 'warn-text'}>
              {nightlyUnknownWords(unknown)}
            </dd>
          </Fragment>
        ))}
        {copyIssue && copyRow}
      </dl>
      {engine === null ? routine : (
        <details className="system-status">
          <summary title={SYSTEM_CHARTS.details}>
            {/* default: an engine too old to say its running scope has nothing open. */}
            <strong>{SYSTEM_CHARTS.scope(engine.scope ?? NO_SCOPE)}</strong>
            {engine.slots.length > 0 && <span className="label" title={NOW_WORDS.slotsTitle}>{NOW_WORDS.slots}</span>}
            {engine.slots.map(({ project, taken, slots }) => (
              <span key={project} className="system-slots" title={NOW_WORDS.slotsHeld(taken, slots, Math.max(slots - taken, 0))}>
                {project}
                <span className="system-track" aria-hidden="true">
                  {/* None taken is empty, of no slots too; any taken of none is full, as more taken than there are is. */}
                  <i style={{ width: taken === 0 ? 0 : `${100 * Math.min(taken / slots, 1)}%` }} />
                </span>
                <span className="mono">{SYSTEM_CHARTS.occupied(taken, slots)}</span>
              </span>
            ))}
          </summary>
          {routine}
        </details>
      )}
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
        <ViewTable
          heads={[NOW_WORDS.listHeads.work, NOW_WORDS.listHeads.item, NOW_WORDS.listHeads.now, NOW_WORDS.listHeads.last]}
          label={STANDING_WORDS[opened.standing].name}
        >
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
                {item.work.last === null ? NOW_WORDS.nothingYet : clock(item.work.last)}
              </td>
            </tr>
          ))}
        </ViewTable>
      )}
      {children}
      <h4 className="view-sub label system-rounds">
        {NOW_WORDS.roundsUnder} {running.length}
      </h4>
      {running.length === 0 ? (
        <p className="muted">{NOW_WORDS.noRoundUnder}</p>
      ) : (
        <ViewTable heads={heads} numbers={NOW_WORDS.calls.map((_, n) => heads.length - NOW_WORDS.calls.length + n)}>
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

/// Whether the figures are those of the round the item's work has under way.
function runsAs(item: Item, g: Going): boolean {
  const now = item.work.now;
  return now.kind === 'round' && g.work === item.work.number && g.run === now.run && g.round === now.round;
}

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
        <td title={NOW_WORDS.restTitle}>
          {rest?.kind === 'round' && rest.rest ? restWords(rest.rest) : NOW_WORDS.notKnown}
        </td>
      )}
      <td className="num">
        {going?.context == null ? (
          <NotYet />
        ) : (
          <span title={NOW_WORDS.contextTitle}>{tokens(going.context)}</span>
        )}
      </td>
      <td className="num">
        <FigureCell figure={going?.added} unit={tokens} says={runGuardSays(NOW_WORDS.says.added)} />
      </td>
      <td className="num">
        <FigureCell figure={going?.perCall} unit={tokens} says={runGuardSays(NOW_WORDS.says.perCall)} />
      </td>
      <td className="num">
        <FigureCell figure={going?.perThousandChars} unit={tokens} says={runGuardSays(NOW_WORDS.says.perThousand)} />
      </td>
      <td className="num">
        <FigureCell figure={going?.cost} unit={dollars} says={NOW_WORDS.says.cost} />
      </td>
    </tr>
  );
}

/// What a round has no figure of yet: it has made no call, or it is an engine's own act, which makes none.
function NotYet() {
  return (
    <span className="muted" title={NOW_WORDS.noneYetTitle}>
      {NOW_WORDS.noneYet}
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
      ? NOW_WORDS.noLine(says)
      : NOW_WORDS.lineSaid(says, unit(line.value), lineWords(line), figure.past);
  return (
    <span className={figure.past ? 'warn-text' : undefined} title={title}>
      {unit(figure.value)}
      {line !== null && <span className={figure.past ? undefined : 'muted'}>{NOW_WORDS.ofValue(unit(line.value))}</span>}
    </span>
  );
}

/// How much longer something under way is expected to take, in words.
function restWords(rest: Rest): string {
  return rest.kind === 'expected' ? NOW_WORDS.aboutWords(rest.ms) : NOW_WORDS.longerThanAny;
}

/// How the copies stand, and when the newest was taken and kept off the machine, and the last that failed.
function CopiesFacts({ copies }: { copies: ShownCopies }) {
  const tone = copiesTone(copies);
  return (
    <>
      <span className={tone === 'quiet' ? undefined : tone === 'failed' ? 'failed' : 'warn-text'}>{copiesWords(copies)}</span>
      <span className="muted">
        {COPIES_WORDS.factTaken(copies.lastTaken)}
        {COPIES_WORDS.factKept(copies.lastUploaded)}
        {copies.pending > 0 && COPIES_WORDS.factPending(copies.pending)}
        {copies.lastFailure !== null &&
          COPIES_WORDS.factLastFailed(copies.lastFailure.at, copies.lastFailure.step, copies.lastFailure.why)}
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
  // How many rows the list unfolded holds, of those it draws at most `ROWS`.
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
    <PanelPart label={SYSTEM_WORDS.partProduced}>
      <Tiles>
        <Tile
          value={lists.merged}
          label={PRODUCED_WORDS.merged}
          open={open === 'merged'}
          onOpen={toggle('merged', lists.merged)}
        />
        <Tile
          value={lists.cancelled}
          label={PRODUCED_WORDS.cancelled}
          open={open === 'cancelled'}
          onOpen={toggle('cancelled', lists.cancelled)}
        />
        <Tile
          value={lists.added}
          label={PRODUCED_WORDS.added}
          open={open === 'added'}
          onOpen={toggle('added', lists.added)}
        />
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
                  <span title={OUTSIDE_WORDS.cannotTitle}>{PRODUCED_WORDS.notSaid(outside.cannot.length)}</span>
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
          value={avg?.tookMs == null ? NONE_WORD : duration(avg.tookMs)}
          label={PRODUCED_WORDS.toMerge}
          title={PRODUCED_WORDS.toMergeTitle}
        />
        <Tile
          value={perMerge === null ? NONE_WORD : dollars(perMerge)}
          more={avg === null ? undefined : PRODUCED_WORDS.mergedOwn(dollars(avg.usdMicros))}
          label={PRODUCED_WORDS.mergeCost}
          title={PRODUCED_WORDS.mergeCostTitle}
        />
      </Tiles>
      {open === 'merged' && (
        <ViewTable heads={PRODUCED_WORDS.mergedHeads} numbers={[3, 4, 5]}>
          {s.merged.map((m) => (
            <tr key={m.work}>
              <td className="view-cell-wide">
                <ItemName item={m.item} title={items.get(m.item)?.title} />
              </td>
              <td>
                <WorkLink work={m.work} />
              </td>
              <td title={fullTime(m.at)}>{clock(m.at)}</td>
              <td className="num">{m.from === null ? NONE_WORD : duration(m.at - m.from)}</td>
              <td className="num">{duration(m.spent.workingMs)}</td>
              <td className="num">{dollars(m.spent.usdMicros)}</td>
            </tr>
          ))}
        </ViewTable>
      )}
      {open === 'cancelled' && (
        <ViewTable heads={PRODUCED_WORDS.cancelledHeads}>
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
        <ViewTable heads={PRODUCED_WORDS.addedHeads}>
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
        <ViewTable heads={PRODUCED_WORDS.outsideHeads}>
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
        <ViewTable heads={PRODUCED_WORDS.unreachableHeads} numbers={[5]}>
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
        <ViewTable heads={PRODUCED_WORDS.notByHeads}>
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
  return (
    <PanelPart label={SYSTEM_WORDS.partWaited}>
      {[WAIT_REASONS, OUTSIDE_WAIT_REASONS].map((reasons) => (
        <Tiles key={reasons[0]}>
          {waitedBy(waited, reasons).map((by) => (
            <Tile
              key={by.reason}
              value={took(by.totalMs)}
              more={[waitedCountWords(by.stops, 'stop'), endedWords(by)].filter(Boolean).join(' · ')}
              label={WAIT_WORDS[by.reason].name}
              title={waitTitleWords(WAIT_WORDS[by.reason].title, by.longestMs)}
            />
          ))}
        </Tiles>
      ))}
      <Tiles>
        <Tile
          value={took(ci.totalMs)}
          more={[waitedCountWords(ci.stops, 'call'), endedWords(ci)].filter(Boolean).join(' · ')}
          label={WAITED_WORDS.ci}
          title={WAITED_WORDS.ciTitle}
        />
        <Tile
          value={ci.queuedMedianMs === null ? SYSTEM_SHARED_WORDS.notKept : duration(ci.queuedMedianMs)}
          more={ci.queuedLongestMs === null ? undefined : queuedMoreWords(ci.queuedLongestMs, ci.jobs)}
          label={WAITED_WORDS.queued}
          title={queuedTitleWords()}
        />
        <Tile
          value={worksAverage(o.takingAvg)}
          more={takingMoreWords(o.takingPeak, o.slots, o.recorded)}
          label={SYSTEM_SHARED_WORDS.slotsHeld}
          title={takingTitle(o)}
        />
        <Tile
          value={worksAverage(o.runningAvg)}
          more={atMostWords(o.runningPeak)}
          label={SYSTEM_SHARED_WORDS.worksRunning}
          title={WAITED_WORDS.runningTitle}
        />
      </Tiles>
      {s.weeks.length > 1 && (
        <>
          <h4 className="view-sub label">{SYSTEM_WORDS.weekByWeek}</h4>
          <ViewTable
            heads={[
              WAITED_WORDS.week,
              ...WAIT_REASONS.map((reason) => WAIT_WORDS[reason].name),
              WAITED_WORDS.ci,
              SYSTEM_SHARED_WORDS.slotsHeld,
              SYSTEM_SHARED_WORDS.worksRunning,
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
          <ViewTable
            heads={[WAITED_WORDS.week, ...OUTSIDE_WAIT_REASONS.map((reason) => WAIT_WORDS[reason].name)]}
            numbers={[1, 2, 3, 4, 5, 6]}
          >
            {s.weeks.map((w) => (
              <tr key={w.start}>
                <td title={fullTime(w.start)}>{clock(w.start).slice(0, 5)}</td>
                {weekCells(w, OUTSIDE_WAIT_REASONS).map((cell, i) => (
                  <td key={OUTSIDE_WAIT_REASONS[i]} className="num" title={WAIT_WORDS[OUTSIDE_WAIT_REASONS[i]].title}>
                    {cell}
                  </td>
                ))}
              </tr>
            ))}
          </ViewTable>
        </>
      )}
      <p className="small muted">{WAITED_WORDS.whenWaitsBegin}</p>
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
      return <span className="muted">{RAN_ON_WORDS.act}</span>;
    case 'notRecorded':
      return <span className="muted">{RAN_ON_WORDS.notRecorded}</span>;
  }
}

/// What a list leaves out after the rows it draws, and which they are: the earliest, unless it says otherwise.
function More({ shown, of, which = SYSTEM_SHARED_WORDS.theEarliest }: { shown: number; of: number; which?: string }) {
  return of > shown ? <p className="small muted">{moreWords(of - shown, which)}</p> : null;
}

/// A cost's share of the span's.
const shareOf = (spent: Spent, of: Spent) => (of.usdMicros === 0 ? NONE_WORD : percent(spent.usdMicros / of.usdMicros));

/// Where the span's money and time went: in all, week by week over more than one week, by project, by cell, by model,
/// and by work, the costliest first. The projects together spent what the span did.
function SpentPart({ s, items }: { s: System; items: Map<number, Item> }) {
  const share = cacheShare(s.spent);
  return (
    <PanelPart label={SYSTEM_WORDS.partSpent}>
      <Tiles>
        <Tile value={costWords(s.spent)} label={SPENT_WORDS.cost} />
        <Tile value={s.spent.rounds} label={SPENT_WORDS.rounds} />
        <Tile value={duration(s.spent.workingMs)} label={SPENT_WORDS.underWay} title={SPENT_WORDS.underWayTitle} />
        <Tile value={tokens(allTokens(s.spent))} label={SPENT_WORDS.tokens} more={tokensWords(s.spent)} />
        <Tile
          value={share === null ? NONE_WORD : percent(share)}
          label={SPENT_WORDS.cache}
          title={SPENT_WORDS.cacheTitle}
        />
        {s.pinged && s.pinged.rounds > 0 && (
          <Tile
            value={costWords(s.pinged)}
            label={SPENT_WORDS.keepWarm}
            title={SPENT_WORDS.pingsTitle(s.pinged.rounds)}
          />
        )}
      </Tiles>
      {s.weeks.length > 1 && (
        <>
          <h4 className="view-sub label">{SYSTEM_WORDS.weekByWeek}</h4>
          <ViewTable heads={SPENT_WORDS.weekHeads} numbers={[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]}>
            {s.weeks.map((w) => (
              <tr key={w.start}>
                <td title={fullTime(w.start)}>{clock(w.start).slice(0, 5)}</td>
                <td className="num system-comparison">
                  <ShareBar value={w.spent.usdMicros} total={s.spent.usdMicros} title={SYSTEM_CHARTS.shareTitle} />
                  {costWords(w.spent)}
                </td>
                <td className="num">{w.spent.rounds}</td>
                <td className="num" title={w.pinged ? SPENT_WORDS.keepWarmTitle(w.pinged.rounds) : undefined}>
                  {/* default: `pinged` is absent from an engine that keeps no keep-warm pings, so a week without it
                     spent nothing on pings. */}
                  {dollars(w.pinged?.usdMicros ?? 0)}
                </td>
                <td className="num system-comparison">
                  <ShareBar value={w.merged} total={s.whole.counts.merged} title={SYSTEM_CHARTS.mergedShare} />
                  {w.merged}
                </td>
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
          <h4 className="view-sub label">{SPENT_WORDS.byProject}</h4>
          <ViewTable heads={SPENT_WORDS.projectHeads} numbers={[1, 2, 3, 4]}>
            {s.byProject.map((p) => (
              <tr key={JSON.stringify(p.project)}>
                <td>
                  <ProjectName project={p.project} />
                </td>
                <td className="num">{p.spent.rounds}</td>
                <td className="num">{duration(p.spent.workingMs)}</td>
                <td className="num">{dollars(p.spent.usdMicros)}</td>
                <td className="num system-comparison">
                  <ShareBar value={p.spent.usdMicros} total={s.spent.usdMicros} title={SYSTEM_CHARTS.shareTitle} />
                  {shareOf(p.spent, s.spent)}
                </td>
              </tr>
            ))}
          </ViewTable>
        </>
      )}
      <h4 className="view-sub label">{SPENT_WORDS.byCell}</h4>
      {s.byCell.length === 0 ? (
        <p className="muted">{SPENT_WORDS.noRoundEnded}</p>
      ) : (
        <ViewTable heads={SPENT_WORDS.cellHeads} numbers={[2, 3, 4, 5]}>
          {s.byCell.map((c) => (
            <tr key={`${c.flow}/${c.cell}`}>
              <td className="mono">{c.cell}</td>
              <td className="mono muted">{c.flow}</td>
              <td className="num">{c.spent.rounds}</td>
              <td className="num">{duration(c.spent.workingMs)}</td>
              <td className="num">{dollars(c.spent.usdMicros)}</td>
              <td className="num system-comparison">
                  <ShareBar value={c.spent.usdMicros} total={s.spent.usdMicros} title={SYSTEM_CHARTS.shareTitle} />
                  {shareOf(c.spent, s.spent)}
                </td>
            </tr>
          ))}
        </ViewTable>
      )}
      {s.byModel.length > 0 && (
        <>
          <h4 className="view-sub label">{SPENT_WORDS.byModel}</h4>
          <ViewTable heads={SPENT_WORDS.modelHeads} numbers={[1, 2, 3, 4]}>
            {s.byModel.map((m) => (
              <tr key={m.on.kind === 'model' ? m.on.model : m.on.kind}>
                <td className={m.on.kind === 'model' ? 'mono' : undefined}>{ranOnWords(m.on)}</td>
                <td className="num">{m.spent.rounds}</td>
                <td className="num" title={tokensWords(m.spent)}>
                  {tokens(allTokens(m.spent))}
                </td>
                <td className="num">{dollars(m.spent.usdMicros)}</td>
                <td className="num system-comparison">
                  <ShareBar value={m.spent.usdMicros} total={s.spent.usdMicros} title={SYSTEM_CHARTS.shareTitle} />
                  {shareOf(m.spent, s.spent)}
                </td>
              </tr>
            ))}
          </ViewTable>
        </>
      )}
      {s.byWork.length > 0 && (
        <>
          <h4 className="view-sub label">{SPENT_WORDS.costliest}</h4>
          <ViewTable heads={SPENT_WORDS.costliestHeads} numbers={[2, 3, 4, 5]}>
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
                <td className="num system-comparison">
                  <ShareBar value={w.spent.usdMicros} total={s.spent.usdMicros} title={SYSTEM_CHARTS.shareTitle} />
                  {shareOf(w.spent, s.spent)}
                </td>
              </tr>
            ))}
          </ViewTable>
          {s.whole.counts.byWork > 10 && <p className="small muted">{andMoreWords(s.whole.counts.byWork - 10)}</p>}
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
    <PanelPart label={SYSTEM_WORDS.partGoneWrong}>
      <Tiles>
        <Tile
          value={counts.sentBack}
          label={GONE_WRONG_WORDS.sentBack}
          more={counts.sentBack > 0 ? costWords(sentBack) : undefined}
          title={GONE_WRONG_WORDS.sentBackTitle}
          open={openSent}
          onOpen={counts.sentBack > 0 ? () => setOpenSent(!openSent) : undefined}
        />
        <Tile
          value={counts.failed}
          label={GONE_WRONG_WORDS.failed}
          more={counts.failed > 0 ? costWords(failed) : undefined}
        />
      </Tiles>
      {openSent && (
        <ViewTable heads={GONE_WRONG_WORDS.sentBackHeads} numbers={[2, 5]} label={GONE_WRONG_WORDS.sentBackByItem}>
          {byItem.slice(0, ROWS).map((b) => (
            <tr key={b.item}>
              <td className="view-cell-wide">
                <ItemName item={b.item} title={items.get(b.item)?.title} />
              </td>
              <td>
                <WorkLink work={b.work} />
              </td>
              <td className="num" title={GONE_WRONG_WORDS.countTitle}>
                {b.rounds}
              </td>
              <td
                className="view-cell-wide"
                title={GONE_WRONG_WORDS.reasonsTitle(countedWords(b.reasons))}
              >
                <CountedList list={b.reasons} />
              </td>
              <td title={GONE_WRONG_WORDS.cellsTitle(countedWords(b.cells))}>
                <CountedList list={b.cells} />
              </td>
              <td className="num" title={GONE_WRONG_WORDS.tookTitle(b.underWay)}>
                {dollars(b.spent.usdMicros)}
              </td>
              <td title={fullTime(b.latest)}>{clock(b.latest)}</td>
            </tr>
          ))}
        </ViewTable>
      )}
      {openSent && (
        <More shown={Math.min(ROWS, byItem.length)} of={counts.sentBackItems} which={GONE_WRONG_WORDS.leastSentBack} />
      )}
      <h4 className="view-sub label">{GONE_WRONG_WORDS.latestFailed}</h4>
      {s.failed.length === 0 ? (
        <p className="muted">{GONE_WRONG_WORDS.noRoundFailed}</p>
      ) : (
        <>
          <ViewTable heads={GONE_WRONG_WORDS.failedHeads}>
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
