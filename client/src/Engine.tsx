// The engine's part of the bar, at its right: how the engine stands, in a dot and a few words. Running says the slots
// its started works hold of every project's slots together, each project's said on pointing at them, and "(part)"
// where only some items are open. After Stop the bar counts items still finishing against the same total until none
// remain. Start opens every project and Stop closes every item. The two switches keep waiting sessions warm
// and let architects answer questions put to the owner. With the mocks shown (`mock-data.ts`), engine-mock.ts
// supplies the state of the engine.

import { useState } from 'react';

import { useMockEngine } from './engine-mock';
import { mocksShown } from './mock-data';
import { Button, Switch } from './parts';
import type { Engine as EngineState, EngineAct, Items, RunningScope } from './works-api';
import { useStreamLost } from './changes';
import { useStillOld } from './served';
import { ARCHITECT_ANSWERS_WORDS, ENGINE_BAR_WORDS, READ_WORDS, SERVED_WORDS, engineToolCall } from './works/words';
import { useEngine, useItems, useSource } from './works/source';

/// The sum of these numbers.
const sum = (numbers: number[]) => numbers.reduce((all, n) => all + n, 0);

/// The running scope with nothing open, and with every project open.
const NOTHING_OPEN: RunningScope = { open: [], whole: false };
const EVERY_PROJECT: RunningScope = { open: [], whole: true };

/// What the slots of the bar say on pointing at them: of every project together, and each project's own, which bound
/// its works alone.
function slotsTitle(engine: EngineState | null): string {
  const together = ENGINE_BAR_WORDS.slotsTogether;
  if (engine === null || engine.slots.length === 0) return together;
  const each = engine.slots.map((s) => `${s.project} ${s.taken}/${s.slots}`).join(', ');
  return ENGINE_BAR_WORDS.slotsEach(together, each);
}

/// The items read for the bar, and read again whenever something happened.
export type BarItems = { items: Items | null; failed: string | null };

/// The items the list of works reads too: read once for both (works/source.ts).
export function useBarItems(): BarItems {
  const { value, failed } = useItems();
  return { items: value, failed };
}

export function Engine({ items, failed }: { items: Items | null; failed: string | null }) {
  const [mock, change] = useMockEngine();
  const mocks = mocksShown();
  const source = useSource();
  const { value: real, read: readEngine } = useEngine();
  const [sending, setSending] = useState(false);
  // Why the engine refused the act the owner sent last, or why it could not be sent; none once another is sent.
  const [refused, setRefused] = useState<string | null>(null);
  const lost = useStreamLost();
  // A tab that runs a page older than the engine's, which it could not bring by itself, says so beside how the engine
  // stands (principle nothing-passes-for-normal).
  const old = useStillOld()
    ? <span className="failed small" title={SERVED_WORDS.why}>{SERVED_WORDS.old}</span>
    : null;
  // Which items are open; with the mocks, every project or none. None is known of an engine not read yet, or of one too
  // old to say, which the bar says it does not know rather than passing it for stopped or running (principle
  // nothing-passes-for-normal), and offers neither Start nor Stop.
  // default: as above, an engine not read yet or too old to say gives no scope.
  const scope = mocks ? (mock.stopped ? NOTHING_OPEN : EVERY_PROJECT) : (real?.scope ?? null);
  const open = scope !== null && (scope.whole || scope.open.length > 0);
  const warm = mocks ? mock.keepWarm : real !== null && real.keepWarm;
  const answering = mocks ? mock.architectAnswers : real !== null && real.architectAnswers;
  // Sends an act on the engine, once at a time. The engine is read again whether it took the act or not, and a refusal is
  // said beside the buttons until the next act.
  const send = (act: EngineAct) => {
    if (sending || source.actOnEngine === undefined) return;
    setSending(true);
    setRefused(null);
    void source
      .actOnEngine(act)
      // default: the refusal is said beside the buttons by `setRefused`.
      .catch((e: unknown) => setRefused(e instanceof Error ? e.message : String(e)))
      .then(() => readEngine())
      .finally(() => setSending(false));
  };
  const setWarm = (on: boolean) => {
    if (mocks) {
      change({ keepWarm: on });
      return;
    }
    send({ kind: 'keepWarm', on });
  };
  const setAnswering = (on: boolean) => {
    if (mocks) {
      change({ architectAnswers: on });
      return;
    }
    send({ kind: 'architectAnswers', on });
  };
  const act = (kind: 'open' | 'close') => {
    if (mocks) {
      change({ stopped: kind === 'close' });
      return;
    }
    send({ kind });
  };
  if (items === null || lost) {
    return (
      <div className="engine">
        <span
          className="engine-state"
          title={ENGINE_BAR_WORDS.cannotReach}
        >
          <span className={failed === null && !lost ? 'engine-dot engine-dot-paused' : 'engine-dot engine-dot-off'} />
          <span className="engine-words">{failed === null && !lost ? READ_WORDS.reading : ENGINE_BAR_WORDS.offline}</span>
        </span>
        {old}
      </div>
    );
  }
  const running = items.items.filter((i) => i.work.now.kind === 'round').length;
  // A stop holds every work until the engine ends: it is drawn as a pause that rounds finish under, and the bar offers
  // neither Start nor Stop while it stands.
  const stopping = !mocks && real?.stopping != null;
  // The slots held of every project's together; with the mocks, the rounds under way of the made-up slots.
  const held = mocks || real === null ? running : sum(real.slots.map((s) => s.taken));
  const slots = mocks || real === null ? mock.slots : sum(real.slots.map((s) => s.slots));
  // A work can give up its slot while a tool still runs or it waits to merge. Count it once across all its calls.
  const finishing = open ? 0 : items.items.filter(({ work: { now } }) => {
    if (now.kind === 'round' || now.kind === 'next') return true;
    if (now.kind !== 'waits' && now.kind !== 'onHold') return false;
    return now.on.some((w) => w.kind === 'turn' || (engineToolCall(w) && !w.waitingForResume));
  }).length;
  const [dot, words, title] = stopping
    ? [
        'pausing',
        running > 0 ? ENGINE_BAR_WORDS.stoppingRounds(ENGINE_BAR_WORDS.rounds(running)) : ENGINE_BAR_WORDS.stopping,
        ENGINE_BAR_WORDS.stoppingTitle,
      ]
    : scope === null
      ? real === null
        ? ['paused', READ_WORDS.reading, ENGINE_BAR_WORDS.readingTitle]
        : ['off', ENGINE_BAR_WORDS.scopeUnknown, ENGINE_BAR_WORDS.scopeUnknownTitle]
      : !open
        ? finishing > 0
          ? ['pausing', ENGINE_BAR_WORDS.finishing(finishing, slots), ENGINE_BAR_WORDS.stoppedTitle]
          : ['paused', ENGINE_BAR_WORDS.stopped(slots), ENGINE_BAR_WORDS.stoppedTitle]
        : scope.whole
          ? ['run', ENGINE_BAR_WORDS.running(held, slots), slotsTitle(mocks ? null : real)]
          : [
              'run',
              ENGINE_BAR_WORDS.runningPart(held, slots),
              ENGINE_BAR_WORDS.partTitle(scope.open, slotsTitle(mocks ? null : real)),
            ];
  return (
    <div className="engine">
      <span className="engine-state" title={title}>
        <span className={`engine-dot engine-dot-${dot}`} />
        <span className="engine-words">{words}</span>
      </span>
      {old}
      {(mocks || real !== null) && (
        <>
          {!stopping && scope !== null && !scope.whole && (
            <Button title={ENGINE_BAR_WORDS.startTitle} onClick={() => act('open')}>
              {ENGINE_BAR_WORDS.start}
            </Button>
          )}
          {!stopping && open && (
            <Button title={ENGINE_BAR_WORDS.stopTitle} onClick={() => act('close')}>
              {ENGINE_BAR_WORDS.stop}
            </Button>
          )}
          <span className="engine-warm">
            <span className="muted">{ENGINE_BAR_WORDS.keepWarm}</span>
            <Switch<'on' | 'off'>
              label={ENGINE_BAR_WORDS.keepWarm}
              value={warm ? 'on' : 'off'}
              onChange={(v) => setWarm(v === 'on')}
              choices={[
                {
                  value: 'on',
                  name: ENGINE_BAR_WORDS.on,
                  title: ENGINE_BAR_WORDS.warmOnTitle,
                },
                {
                  value: 'off',
                  name: ENGINE_BAR_WORDS.off,
                  title: ENGINE_BAR_WORDS.warmOffTitle,
                },
              ]}
            />
          </span>
          <span className="engine-warm">
            <span className={answering ? undefined : 'muted'}>{ARCHITECT_ANSWERS_WORDS.name}</span>
            <Switch<'on' | 'off'>
              label={ARCHITECT_ANSWERS_WORDS.name}
              value={answering ? 'on' : 'off'}
              onChange={(v) => setAnswering(v === 'on')}
              choices={[
                { value: 'on', name: ENGINE_BAR_WORDS.on, title: ARCHITECT_ANSWERS_WORDS.onTitle },
                { value: 'off', name: ENGINE_BAR_WORDS.off, title: ARCHITECT_ANSWERS_WORDS.offTitle },
              ]}
            />
          </span>
          {refused !== null && <span className="failed small">{refused}</span>}
        </>
      )}
    </div>
  );
}
