// The Step of the item's window: everything about the row of the work's history it is given, the one the owner chose
// on the work's page, else the run the work stands at (`standingRun`). Of a run: how it ended or stands, where the
// work waits at it for the calls of tools in the words the work's state says that in everywhere, when it began and how
// long it took, what it took, what it ran on, with each new session it began and why; why it ran, in plain words; its
// inputs at the versions it began with, those new to it first; what it handed in, each version's content opened where
// it stands; and each time it ran, in order, a return sent back said where the next time begins: what came back (the
// calls it asked the engine for with their results, or what was sent back), what it took, and what its agent did, was
// told and returned, each time's own when only where there were several. No number the engine keeps a run, a round or a call by is shown. Of a write of the owner's that woke no cell: what it did, the block's version and value, whether it changed
// the block's meaning, and its content. Of another act: what was done, and when. With no row, that nothing has run yet.
// A run is read whole from the engine as it is shown, whatever its age, with the sessions it began and the versions it
// wrote (`RunPage`). A content is read only when the owner opens it.

import { Fragment, type ReactNode, useCallback, useContext, useEffect, useRef, useState } from 'react';

import { StateMark, markName } from '../marks';
import { Attr, Fold, ListRow, Sign, StatusLine } from '../parts';
import {
  type HaltRow,
  type Following,
  type Handed,
  type Now,
  type Round,
  type Run,
  type RunPage,
  type Step,
  type TryOf,
  type Unmet,
  type WorkPage,
} from '../works-api';
import { ChosenRound } from './chosen-round';
import { CallsTook, Opener, Parts, useNow } from './marks';
import { type HistoryRow, type SessionStep, runState } from './placing';
import { ContextKeys, DoneList, Keys, MissedKeys, SystemPrompt, TookKeys } from './Round';
import type { Reader } from './source';
import type { RunState } from './state-marks';
import { RoundTold } from './Told';
import {
  type Part,
  actorSaid,
  callState,
  callWaitParts,
  haltRowWords,
  callsWaited,
  causeRest,
  CHOSEN_SECTION,
  clock,
  duration,
  fullTime,
  givenAgain,
  isOpen,
  isWayRound,
  plain,
  RESULT_NOT_KEPT,
  RUN_WORDS,
  runTook,
  sentence,
  sessionWords,
  spentWords,
  writerSign,
  writerWords,
} from './words';

const chars = (n: number) => `${n.toLocaleString('en')} chars`;

/// A text with its first letter a capital, as a status line's word begins.
const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);

/// A line of pieces as a status line's word begins it.
const capitalised = (parts: Part[]): Part[] =>
  parts.map((p, i) => (i === 0 && typeof p === 'string' ? capital(p) : p));

/// A version of a block, named by its number among the block's versions: `plan v2`.
function VersionName({ block, number }: { block: string; number: number | null }) {
  return (
    <span className="mono">
      {block} <span className="muted">{number === null ? 'none' : `v${number}`}</span>
    </span>
  );
}

/// The version of the block written at this place, where there is one among these blocks.
const versionAt = (blocks: RunPage['blocks'], block: string, at: number) =>
  blocks.find((b) => b.name === block)?.versions.find((v) => v.at === at);

/// What a run said of a change it handed in: whether it matters to the cells that read the block, its word, which the
/// engine takes for prose and not for a choice.
export function saidWords(handed: Handed): string {
  return handed.matters ? 'it said this matters to the cells that read it' : 'it said this changes nothing they read';
}

/// A block handed in: its name, its value, whether the run said the change matters, its length, and its content; and,
/// for a block a finished run wrote, whether that version changed the block's meaning.
function HandedRow({ handed, load, meaning }: { handed: Handed; load: () => Promise<string>; meaning?: ReactNode }) {
  return (
    <ListRow>
      <span className="mono">{handed.block}</span>
      {handed.value !== null && <span className="mono">= {handed.value}</span>}
      <span className="muted">{saidWords(handed)}</span>
      {meaning}
      <span className="muted">{chars(handed.chars)}</span>
      <Opener label="content" load={load} />
    </ListRow>
  );
}

/// Of a call whose result the engine does not hold, as one of a tool whose results are not kept: the message of the
/// try of a round that gave the result, whole as it was sent, where a try was given it; else that no round was.
function ResultSent({ sent, reader }: { sent: TryOf | null | undefined; reader: Reader }) {
  if (sent === undefined || sent === null) return <span className="muted small">{RESULT_NOT_KEPT.none}</span>;
  return (
    <>
      <span className="muted small">{RESULT_NOT_KEPT.sent}</span>
      <Opener
        label={RESULT_NOT_KEPT.message}
        load={async () => {
          const told = await reader.told(sent.run, sent.round, false);
          const tried = told.tries[sent.attempt - 1];
          if (tried === undefined) throw new Error(`The round kept no try ${sent.attempt} of its message`);
          return tried.message;
        }}
      />
    </>
  );
}

/// A call: what it is, its input for a tool, when it was made and done, and its result; where the engine does not hold
/// its result, the message that gave it.
function HaltLine({ row, reader, abandoned }: { row: HaltRow; reader: Reader; abandoned: boolean }) {
  const what = row.what;
  return (
    <ListRow>
      <span>{haltRowWords(row)}</span>
      {what.kind === 'tool' && <span className="mono call-input">{what.input}</span>}
      {what.kind === 'question' && <span className="question">{what.question}</span>}
      <span className="muted small">
        {callState(row, abandoned)}
        {row.chars !== null ? `, ${chars(row.chars)}` : ''}
      </span>
      {row.done !== null && row.chars === null && <ResultSent sent={row.sentIn} reader={reader} />}
      {row.done !== null && row.chars !== null && (
        <Opener
          label="result"
          load={async () => {
            const result = await reader.halt(row.halt);
            if (result === null) throw new Error(`The work shows no result of halt ${row.halt}, which has ended`);
            return result;
          }}
        />
      )}
    </ListRow>
  );
}

/// Why a return was sent back, each reason as the key its words have in `[faults]` of `agents/return/sent_back.toml` and
/// the values recorded of it, each under the name of its field, with no sentence of the page's own.
export function Reasons({ unmet }: { unmet: Unmet[] }) {
  return (
    <ul className="reasons">
      {unmet.map((u, i) => (
        <ListRow key={i}>
          <span className="mono">{u.key}</span>
          {u.values.map((v, j) => (
            <Attr key={j} name={v.name} value={v.value} />
          ))}
        </ListRow>
      ))}
    </ul>
  );
}

/// The details of each time the cell was run within the run, when it was where there were several: where it is not the
/// first, why it ran again, its return sent back or its
/// last time having failed; what came back: the calls it asked the engine for, each with its result, or what it handed
/// in, listed where it was sent back, since what was kept is under Handed in; what it took, the context it ended with,
/// how it missed its session's cache, and what its agent did, followed or read only while the Step is `shown`; then the
/// system prompt of its session, and what it was told and what it returned, as its carrier kept them.
function RoundPart({ run, round, halts, first, timed, sentBack, failedBefore, reader, shown }: {
  run: Run;
  round: Round;
  /// The run ran its cell more than once, so that each time says when it was; once, the run's own time says it.
  timed: boolean;
  /// The halts its run made after it began and before the next round did.
  halts: HaltRow[];
  first: boolean;
  /// Why what it handed in was sent back, as the time after it was told; none where it was not.
  sentBack: Unmet[] | null;
  /// The time before it failed.
  failedBefore: boolean;
  reader: Reader;
  shown: boolean;
}) {
  const doing = useCallback(() => reader.doing(run.run, round.number), [reader, run.run, round.number]);
  const follow = useCallback(
    (following: Following) => reader.follow(run.run, round.number, following),
    [reader, run.run, round.number],
  );
  const session = round.session;
  const given = round.given;
  const back = round.back;
  // Where the address names this time, it is open and lit, and the Step is scrolled to it once, as the address came to
  // name it, not each time the Step is drawn or shown again, so that the owner's place stays where he left it.
  const named = useContext(ChosenRound);
  const chosen = named !== null && named.run === run.run && named.round === round.number ? named : null;
  const section = useRef<HTMLElement>(null);
  useEffect(() => {
    if (chosen === null || !shown || chosen.scrolled.current) return;
    chosen.scrolled.current = true;
    section.current?.scrollIntoView({ block: 'center' });
  }, [chosen, shown]);
  const when =
    round.ended === null
      ? `began ${clock(round.began)}, under way`
      : `${clock(round.began)} to ${clock(round.ended)}, ${duration(round.ended - round.began)}`;
  return (
    <Fold
      title={first ? 'Details' : 'Ran again'}
      note={timed ? when : undefined}
      chosen={chosen === null ? undefined : CHOSEN_SECTION}
      section={section}
    >
      <dl className="pairs round">
        {!first && (given.kind === 'sentBack' || failedBefore || given.kind === 'results') && (
          <>
            <dt>Why</dt>
            <dd>
              {given.kind === 'sentBack'
                ? 'what it handed in the time before was sent back'
                : failedBefore
                  ? 'the time before failed'
                  : 'the results of the calls it asked for came back'}
            </dd>
          </>
        )}
        <dt>Back</dt>
        <dd>
          {back === null && <span className="muted">{round.ended === null ? 'nothing yet' : 'nothing: the run was abandoned'}</span>}
          {back?.kind === 'failed' && <span className="failed">nothing; it failed: {back.why}</span>}
          {back?.kind === 'asked' && (
            <>
              asked the engine for{' '}
              {back.asks.length === 0 ? 'nothing' : back.asks.length === 1 ? '1 call' : `${back.asks.length} calls`}
              {halts.length > 0 && (
                <ul>
                  {halts.map((c) => (
                    <HaltLine key={c.halt} row={c} reader={reader} abandoned={run.end?.kind === 'abandoned'} />
                  ))}
                </ul>
              )}
            </>
          )}
          {back?.kind === 'handedIn' && (
            <>
              handed in {back.blocks.length === 0 ? 'nothing' : sentBack !== null ? 'this, which was sent back' : 'what is under Handed in'}
              {sentBack !== null && (
                <ul>
                  {back.blocks.map((h, i) => (
                    <HandedRow
                      key={i}
                      handed={h}
                      load={async () => {
                        const handed = (await reader.round(run.run, round.number, round.ended !== null)).handed[i];
                        if (handed === undefined) throw new Error(`The work shows no content of what the round handed in`);
                        return handed.content;
                      }}
                    />
                  ))}
                </ul>
              )}
            </>
          )}
        </dd>
        {sentBack !== null && (
          <>
            <dt>Sent back</dt>
            <dd>
              <Reasons unmet={sentBack} />
            </dd>
          </>
        )}
        {round.spent && (
          <>
            <dt>Took</dt>
            <dd>
              <TookKeys spent={round.spent} estimated={round.estimated} />
            </dd>
          </>
        )}
        {round.context !== null && (
          <>
            <dt>Context</dt>
            <dd>
              <ContextKeys context={round.context} compactions={round.compactions} />
            </dd>
          </>
        )}
        {round.missed && (
          <>
            <dt>Missed</dt>
            <dd>
              <MissedKeys missed={round.missed} />
            </dd>
          </>
        )}
        {session !== null && (
          <>
            <dt>{round.ended === null ? 'Doing' : 'Did'}</dt>
            <dd>
              <DoneList underWay={round.ended === null} follow={follow} load={doing} shown={shown} />
            </dd>
          </>
        )}
      </dl>
      {session !== null && <SystemPrompt load={() => reader.system(session.line, session.number)} />}
      <RoundTold load={() => reader.told(run.run, round.number, round.ended !== null)} ended={round.ended} />
    </Fold>
  );
}

/// What the engine made of a version a run wrote: whether it changed the block's meaning. A choice changes it when its
/// value does, whatever the run said; prose, when the run said the change matters. A first version handed in as
/// changing nothing has no meaning: the block has said nothing yet.
function MeaningWord({ blocks, block, at }: { blocks: RunPage['blocks']; block: string; at: number }) {
  const version = versionAt(blocks, block, at);
  if (!version) return null;
  if (version.meaning === null) return <span className="muted">said nothing yet</span>;
  return version.meaning === version.number ? (
    <span className="changed-word">changed its meaning</span>
  ) : (
    <span className="muted">kept the meaning of v{version.meaning}</span>
  );
}

/// How a run stands, as its Step's first line says it: its mark's name, and of a run that failed whether its last round
/// failed or what it handed in was sent back, and when it is given again: once the work is let on, or, where a pause
/// holds it, once the pause is lifted.
function standWords(run: Run, mark: RunState, now: Now): string {
  if (mark !== 'failed') return capital(markName(mark));
  const why = run.rounds.at(-1)?.back?.kind === 'handedIn' ? 'its return was sent back' : 'its last round failed';
  return `${capital(markName(mark))}: ${why}, ${givenAgain(now)}`;
}

/// A new session a run began, and why: begun anew, begun again under its id, or compacted.
function SessionLine({ step }: { step: SessionStep }) {
  const word = step.why.kind === 'compacted' ? 'Compacted' : 'New session';
  return (
    <StatusLine word={word} dot={false}>
      <span className="line-name">{step.line}</span>, {sessionWords(step.why)}
    </StatusLine>
  );
}

/// Everything about a run, as the engine gives it whole (`RunPage`).
function RunStep({ run, mark, began, blocks, page, reader, shown }: {
  run: Run;
  mark: RunState;
  /// The new sessions it began.
  began: SessionStep[];
  /// The blocks it wrote, with the versions of each it wrote.
  blocks: RunPage['blocks'];
  page: WorkPage;
  reader: Reader;
  shown: boolean;
}) {
  const cell = page.outline.cells.find((c) => c.id === run.cell);
  const now = Date.now();
  const end = run.end;
  const wayRound = isWayRound(run);
  // The calls of tools the work waits at this run for, where it does: the run then stands as the work does.
  const calls = mark === 'waiting' ? callsWaited(page.summary) : [];
  // How long a call has waited for its turn on a machine is kept current, as how long it has waited is beside it.
  const waited = useNow(calls.length > 0);
  // What its rounds ran on and the sessions they ran in, each once, in the order its rounds first did.
  const ranOn = [
    ...new Map(
      run.rounds.flatMap((r) => {
        const ran = r.tries[r.tries.length - 1]?.ran;
        // default: a model that ran with no effort has none to leave in its name.
        return ran ? [[`${ran.model} ${ran.level} ${ran.effort ?? ''}`, ran] as const] : [];
      }),
    ).values(),
  ];
  // Its inputs, the blocks it is given, watches or reads, at the versions it began with: those it was told the change
  // of first; none that had no version yet, nor what it may only write, which Handed in shows.
  const changed = new Set(run.because.flatMap((c) => (c.kind === 'changed' ? [c.block] : [])));
  const taken = new Set([
    // default: a run's cell is always in the outline, which says `not in this version` where the version has none; none
    // given is none.
    ...(cell?.given ?? []).map((g) => g.block),
    // default: a run's cell is always in the outline, which says `not in this version` where the version has none; none
    // watched is none.
    ...[...(cell?.watches ?? []), ...(cell?.reads ?? [])].flatMap((w) => w.blocks),
  ]);
  const inputs = run.basis
    .filter((b) => b.version !== null && taken.has(b.block))
    .sort((a, b) => Number(changed.has(b.block)) - Number(changed.has(a.block)));
  // What it wrote before it finished, as a question it asked, apart from what it handed in as it finished.
  const before = blocks.flatMap((b) =>
    b.versions.filter((v) => v.at !== end?.at).map((v) => ({ block: b.name, version: v })),
  );
  return (
    <>
      <div className="status-line">
        <StateMark state={mark} />
        <span className="status-word">
          {calls.length > 0 ? <Parts parts={callWaitParts(calls, waited)} /> : standWords(run, mark, page.summary.now)}
        </span>
        {calls.length > 0 && <CallsTook work={page.summary} />}
        <span className="mono">{run.cell}</span>
        {cell !== undefined && cell.title !== null && <span>{cell.title}</span>}
      </div>
      <StatusLine word="When" dot={false}>
        began {clock(run.time)}, {isOpen(run) ? 'open for' : 'took'} {duration(runTook(run, now))}
      </StatusLine>
      <StatusLine word="Took" dot={false}>
        {spentWords(run.spent)}
      </StatusLine>
      {ranOn.length > 0 && (
        <StatusLine word="Ran on" dot={false}>
          {ranOn.map((r, i) => (
            <Fragment key={i}>
              {i > 0 && '; '}
              <Keys keys={[['model', r.model], ['level', r.level], ...(r.effort ? [['effort', r.effort] as [string, string]] : [])]} />
            </Fragment>
          ))}
        </StatusLine>
      )}
      {began.map((s) => (
        <SessionLine key={s.at} step={s} />
      ))}
      <Fold title="Why it ran" count={run.because.length}>
        <ul>
          {run.because.map((c, i) => (
            <ListRow key={i}>
              {c.kind === 'changed' && <span className="mono">{c.block}</span>}
              <span className={c.kind === 'changed' && c.behind && wayRound ? 'way-back' : 'muted'}>
                {causeRest(c, wayRound)}
              </span>
            </ListRow>
          ))}
        </ul>
      </Fold>
      <Fold title="Inputs" count={inputs.length}>
        {inputs.length === 0 ? (
          <p className="muted">None had a version yet</p>
        ) : (
          <ul>
            {inputs.map((b) => (
              <ListRow key={b.block}>
                <VersionName block={b.block} number={b.version} />
                {changed.has(b.block) && <span className="changed-word">new to it</span>}
                <Opener label="content" load={() => reader.version(b.block, b.version as number)} />
              </ListRow>
            ))}
          </ul>
        )}
      </Fold>
      <Fold title="Handed in">
        {end === null && <p className="muted">Nothing yet</p>}
        {end?.kind === 'abandoned' && (
          <p>
            Abandoned {clock(end.time)}; it wrote nothing{end.why != null && <>. {end.why}</>}
          </p>
        )}
        {end?.kind === 'finished' && (
          <>
            <p>
              Finished {clock(end.time)}, and wrote{' '}
              {end.writes.length === 0 ? 'nothing' : `${end.writes.length} block${end.writes.length === 1 ? '' : 's'}`}
            </p>
            <ul>
              {end.writes.map((w) => {
                // The version the run wrote, read by its number among the block's versions.
                const number = versionAt(blocks, w.block, end.at)?.number;
                return (
                  <HandedRow
                    key={w.block}
                    handed={w}
                    load={() =>
                      number === undefined
                        ? Promise.reject(new Error(`The work shows no version of ${w.block} its run wrote`))
                        : reader.version(w.block, number)
                    }
                    meaning={<MeaningWord blocks={blocks} block={w.block} at={end.at} />}
                  />
                );
              })}
            </ul>
          </>
        )}
        {before.length > 0 && (
          <ul>
            {before.map(({ block, version }) => (
              <ListRow key={`${block} ${version.number}`}>
                <VersionName block={block} number={version.number} />
                {version.value !== null && <span className="mono">= {version.value}</span>}
                <span className="muted small">{clock(version.time)}</span>
                <span className="muted">{chars(version.chars)}</span>
                <Opener label="content" load={() => reader.version(block, version.number)} />
              </ListRow>
            ))}
          </ul>
        )}
      </Fold>
      {run.rounds.map((round, i) => (
        <RoundPart
          key={round.number}
          run={run}
          round={round}
          // default: the last round has no round after it, so its calls run to the end.
          halts={run.halts.filter((c) => c.made >= round.began && c.made < (run.rounds[i + 1]?.began ?? Infinity))}
          first={i === 0}
          timed={run.rounds.length > 1}
          sentBack={(() => {
            const next = run.rounds[i + 1]?.given;
            return next?.kind === 'sentBack' ? next.unmet : null;
          })()}
          failedBefore={run.rounds[i - 1]?.back?.kind === 'failed'}
          reader={reader}
          shown={shown}
        />
      ))}
    </>
  );
}

/// A write of the owner's that woke no cell: one that woke a cell is named by the run it woke.
function WriteStep({ step, row, page, reader }: {
  step: Step & { kind: 'wrote' };
  row: HistoryRow;
  page: WorkPage;
  reader: Reader;
}) {
  const version = versionAt(page.blocks, step.block, step.at);
  const who = writerWords(step.by);
  const sign = writerSign(step.by);
  return (
    <>
      <div className="status-line">
        {sign !== null && <Sign name={sign} words={who} />}
        <span className="status-word">
          <Parts parts={capitalised(row.did)} />
        </span>
        <span className="muted">by {who}</span>
      </div>
      <StatusLine word="Version" dot={false}>
        {/* default: a write whose version the page does not show has none, and `VersionName` says `none`. */}
        <VersionName block={step.block} number={version?.number ?? null} />
        {step.value !== null && <span className="mono"> = {step.value}</span>}
      </StatusLine>
      {version && version.meaning === null ? (
        <StatusLine word="Said nothing yet" />
      ) : (
        <StatusLine tone={step.changed ? 'changed' : 'quiet'} word={step.changed ? 'Changed its meaning' : 'Same meaning'}>
          {!step.changed && version && version.meaning !== null ? `as at v${version.meaning}` : undefined}
        </StatusLine>
      )}
      <StatusLine word="When" dot={false}>
        {fullTime(step.time)}, {chars(step.chars)}
      </StatusLine>
      <Fold title="Content">
        <Opener
          label="content"
          load={() =>
            version === undefined
              ? Promise.reject(new Error(`The work shows no version of ${step.block} written here`))
              : reader.version(step.block, version.number)
          }
        />
      </Fold>
    </>
  );
}

const ACT_WORDS = {
  letGo: 'Let go on',
  paused: 'Paused',
  resumed: 'Resumed',
  cancelled: 'Cancelled',
  mergedOutside: 'Merged outside the engine',
  reopened: 'Reopened',
} as const;

/// An act on the work: a let-go, a pause, a let-on, a cancel, an end as merged outside the engine or a reopening of the
/// owner's, or a pause of the engine's.
function ActStep({ step }: { step: Step & { kind: keyof typeof ACT_WORDS } }) {
  // Who did the act, as the step keeps it: a person's act names the person, and an act with no maker says so.
  const maker = 'actor' in step ? step.actor : undefined;
  const what = {
    letGo:
      step.kind === 'letGo'
        ? `${actorSaid(maker, true)} let ${step.cell} go on past its limit of send-backs, and its count started anew`
        : '',
    paused:
      step.kind === 'paused' && step.by === 'engine'
        // default: an engine that pauses with no reason says it gave none.
        ? `Only a note to a cell is answered until the pause is lifted. ${plain(sentence(step.why ?? 'No reason was given'))}`
        : 'Only a note to a cell is answered, and a round under way goes on.',
    resumed: 'Its rounds begin again.',
    cancelled: `The work's item was cancelled: its round under way was stopped, its calls withdrawn, and its runs abandoned. ${
      step.kind === 'cancelled' && step.why ? sentence(step.why) : ''
    }`,
    mergedOutside: `The work's item was ended as merged by a pull request outside the engine: its round under way was stopped, its calls withdrawn, and its runs abandoned. ${
      step.kind === 'mergedOutside' && step.why ? sentence(step.why) : ''
    }`,
    reopened:
      step.kind === 'reopened'
        ? `The work was reopened, paused until it is let on, when it makes its place again and goes on from its records. ${sentence(step.why)}`
        : '',
  }[step.kind];
  const word = step.kind === 'paused'
    ? `Paused by ${step.by === 'engine' ? 'the engine' : actorSaid(maker)}`
    : step.kind === 'resumed'
      ? `Let on by ${actorSaid(maker)}`
      : ACT_WORDS[step.kind];
  return (
    <>
      <StatusLine word={word}>
        {fullTime(step.time)}
      </StatusLine>
      <Fold title="What was done">
        <p>{what.trim()}</p>
      </Fold>
    </>
  );
}

/// Why a read was refused, in its own words.
const why = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/// A run as the Step holds it: read whole from the engine (`RunPage`), with the work's page it was read for, whose
/// summary the run's mark is drawn by, so that the run and the state it is drawn in are of one moment.
interface RunHeld {
  got: RunPage;
  page: WorkPage;
}

/// Whether a run may still change: it is open; or a round of it is under way, or a call of it has no result yet, as an
/// abandoned run's round under way ends later and its calls are withdrawn later.
const changing = (run: Run): boolean =>
  run.end === null || run.rounds.some((r) => r.ended === null) || run.halts.some((h) => h.done === null);

/// The run of this number, read whole from the engine (`RunPage`) while the Step is shown, whatever its age: as it is
/// chosen, and again at each read of the work's page while the run may still change, once more where the page was read
/// while the Step was not shown. The run drawn last stays drawn while another is read.
function RunRead({ run, page, reader, shown }: { run: number; page: WorkPage; reader: Reader; shown: boolean }) {
  const [held, setHeld] = useState<RunHeld | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const heldNow = useRef(held);
  useEffect(() => {
    heldNow.current = held;
  });
  useEffect(() => {
    if (!shown) return;
    const was = heldNow.current;
    // The run held is read again only where it may still change and the page was read again since.
    if (was !== null && was.got.run.run === run && (!changing(was.got.run) || was.page === page)) return;
    let alive = true;
    // default: the failure of the read is said where the run is drawn, and what was read stands.
    reader.run(run).then(
      (got) => {
        if (!alive) return;
        setHeld({ got, page });
        setFailed(null);
      },
      (e: unknown) => alive && setFailed(why(e)),
    );
    return () => {
      alive = false;
    };
  }, [reader, run, page, shown]);
  const failedLine = failed === null ? null : <p className="failed small">{RUN_WORDS.unreadable(failed)}</p>;
  if (held === null) return failed === null ? <p className="muted small">{RUN_WORDS.reading}</p> : failedLine;
  const { got } = held;
  return (
    <>
      {failedLine}
      {/* Drawn anew for another run, so that nothing opened or followed of one run's rounds stands for another's. */}
      <RunStep
        key={got.run.run}
        run={got.run}
        mark={runState(got.run, held.page.summary)}
        began={got.sessions}
        blocks={got.blocks}
        page={held.page}
        reader={reader}
        shown={shown}
      />
    </>
  );
}

/// The Step: the run asked for by its number (`run`), read whatever part of the history is read; else the row of the
/// work's history it is given, or, with none, that nothing has run yet. `shown` is whether the Step is in view, which
/// what a round's agent does is followed or read only while it is.
export function StepTab({ page, row, run, reader, shown }: {
  page: WorkPage;
  row: HistoryRow | undefined;
  run?: number;
  reader: Reader;
  shown: boolean;
}) {
  if (run !== undefined) return <RunRead run={run} page={page} reader={reader} shown={shown} />;
  if (row === undefined) return <p className="muted">Nothing has run yet</p>;
  const step = row.step;
  switch (step.kind) {
    case 'run':
      return <RunRead run={step.run} page={page} reader={reader} shown={shown} />;
    case 'wrote':
      return <WriteStep step={step} row={row} page={page} reader={reader} />;
    case 'session':
      return null;
    default:
      return <ActStep step={step} />;
  }
}
