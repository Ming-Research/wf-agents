// The engine's part of the bar, at its right: how the engine stands, in a dot and a few words, stopping among them while
// a stop it was asked for on the command line stands, and how many works stand paused together; "Pause all" while works
// go on and "Start all" while works stand paused together, each as its own condition says, so that both show where
// some work was let on from a batch; the switch that keeps waiting sessions warm; the switch that has the architects
// answer the questions put to the owner, saying so while it is on; and the slots in use, of every project
// together, each project's said on pointing at them. All of them are
// the engine's own, and with the mocks shown (`mock-data.ts`) the made-up ones of engine-mock.ts stand in for them.

import { useState } from 'react';

import { useMockEngine } from './engine-mock';
import { mocksShown } from './mock-data';
import { Button, Switch } from './parts';
import type { Engine as EngineState, EngineAct, Items } from './works-api';
import { useStreamLost } from './changes';
import { useStillOld } from './served';
import { ARCHITECT_ANSWERS_WORDS, ENGINE_BAR_WORDS, PERSON_KINDS, READ_WORDS, SERVED_WORDS, clock } from './works/words';
import { useEngine, useItems, useSource } from './works/source';

/// The sum of these numbers.
const sum = (numbers: number[]) => numbers.reduce((all, n) => all + n, 0);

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
  // How many works go on and how many stand paused together, by who pressed; with the mocks, made-up ones.
  // default: no items read yet counts no works, and the line says `Reading` or `Offline` in its place.
  const everyone = items?.items.length ?? 0;
  // default: an engine not read yet, or whose source gives none, has no works going of its own.
  const going = mocks ? (mock.paused ? 0 : everyone) : (real?.going ?? 0);
  // default: an engine not read yet, or whose source gives none, has no works paused by the owner.
  const byOwner = mocks ? (mock.paused ? everyone : 0) : (real?.pausedTogether.byOwner ?? 0);
  // default: an engine not read yet, or whose source gives none, has no works paused by the engine.
  const byEngine = mocks ? 0 : (real?.pausedTogether.byEngine ?? 0);
  const together = byOwner + byEngine;
  // default: an engine not read yet, or whose source gives none, has no earliest batch.
  const since = mocks ? null : (real?.pausedTogether.since ?? null);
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
  const act = (kind: 'pause' | 'resume') => {
    if (mocks) {
      change({ paused: kind === 'pause' });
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
  // A stop holds every work as a pause does, until the engine ends: it is drawn as a pause that rounds finish under.
  const stopping = !mocks && real?.stopping != null;
  const rounds = ENGINE_BAR_WORDS.rounds(running);
  // The works paused together are said after how the engine stands, and the dot is the red of the engine's own pause
  // while any work it paused as it started again stands paused, though a later batch was the owner's, as the one line
  // that waits for the owner is.
  const [dot, base] = stopping
    ? ['pausing', running > 0 ? ENGINE_BAR_WORDS.stoppingRounds(rounds) : ENGINE_BAR_WORDS.stopping]
    : [byEngine > 0 ? 'held' : byOwner > 0 ? 'paused' : 'run', running === 0 ? ENGINE_BAR_WORDS.running : ENGINE_BAR_WORDS.runningRounds(rounds)];
  const words = together > 0 ? ENGINE_BAR_WORDS.pausedTogether(base, together) : base;
  const mine = byOwner > 0 ? ENGINE_BAR_WORDS.byOwner(byOwner, PERSON_KINDS) : null;
  const engines = byEngine > 0 ? ENGINE_BAR_WORDS.byEngine(byEngine) : null;
  const togetherTitle = ENGINE_BAR_WORDS.togetherTitle(
    together,
    [mine, engines].filter((part) => part !== null).join(' and '),
    since === null ? null : clock(since),
  );
  return (
    <div className="engine">
      <span
        className="engine-state"
        title={
          stopping
            ? ENGINE_BAR_WORDS.stoppingTitle
            : together > 0
              ? togetherTitle
              : undefined
        }
      >
        <span className={`engine-dot engine-dot-${dot}`} />
        <span className="engine-words">{words}</span>
      </span>
      {old}
      {(mocks || real !== null) && (
        <>
          {going > 0 && (
            <Button
              title={ENGINE_BAR_WORDS.pauseAllTitle}
              onClick={() => act('pause')}
            >
              {ENGINE_BAR_WORDS.pauseAll}
            </Button>
          )}
          {together > 0 && (
            <Button
              title={ENGINE_BAR_WORDS.startAllTitle}
              onClick={() => act('resume')}
            >
              {ENGINE_BAR_WORDS.startAll}
            </Button>
          )}
          {(mocks || real !== null) && (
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
          )}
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
          <span className="muted" title={slotsTitle(mocks ? null : real)}>
            {ENGINE_BAR_WORDS.slots}{' '}
            {mocks || real === null
              ? `${running}/${mock.slots}`
              : `${sum(real.slots.map((s) => s.taken))}/${sum(real.slots.map((s) => s.slots))}`}
          </span>
          {refused !== null && <span className="failed small">{refused}</span>}
        </>
      )}
    </div>
  );
}
