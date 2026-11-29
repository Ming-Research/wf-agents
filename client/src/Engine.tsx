// The engine's part of the bar, at its right: how the engine stands, in a dot and a few words, stopping among them while
// a stop it was asked for on the command line stands, and how many works are let through the pause of everything, the
// works named on pointing at it; the switch of every work, "Pause all" while works go on and "Start all" while they are
// paused, both side by side while works are let through, Pause all then clearing them; the switch that keeps waiting
// sessions warm; and the slots in use. All of them are the engine's own, and with the mocks shown (`mock-data.ts`) the
// made-up ones of engine-mock.ts stand in for them. What it reads of the pause of everything it tells the page
// (`everything.tsx`), so that no other part reads the engine for it.

import { useCallback, useEffect, useMemo, useState } from 'react';

import { type Everything, letThroughNames } from './everything';
import { useMockEngine } from './engine-mock';
import { mocksShown } from './mock-data';
import { Button, Switch } from './parts';
import type { EngineAct, Items, LetThrough } from './works-api';
import { useStreamLost } from './changes';
import { useChanges, useItems, useReading, useSource } from './works/source';

/// The items read for the bar, and read again whenever something happened.
export type BarItems = { items: Items | null; failed: string | null };

/// The items the list of works reads too: read once for both (works/source.ts).
export function useBarItems(): BarItems {
  const { value, failed } = useItems();
  return { items: value, failed };
}

/// No work let through, the same list each time, so that what is worked out from it is not worked out again.
const NONE: LetThrough[] = [];

export function Engine({
  items,
  failed,
  onEverything,
}: {
  items: Items | null;
  failed: string | null;
  /// Told the pause of everything as the engine says it, each time it changes.
  onEverything?: (everything: Everything) => void;
}) {
  const [mock, change] = useMockEngine();
  const mocks = mocksShown();
  const source = useSource();
  const loadEngine = useCallback(
    () => (source.loadEngine === undefined ? Promise.resolve(null) : source.loadEngine()),
    [source],
  );
  const { value: real, read: readEngine } = useReading(loadEngine);
  useChanges(readEngine, readEngine);
  const [sending, setSending] = useState(false);
  const lost = useStreamLost();
  // The engine's own pause of everything and its keep-warm; with the mocks, the made-up ones.
  const paused = mocks ? mock.paused : real !== null && real.paused !== null;
  const warm = mocks ? mock.keepWarm : real !== null && real.keepWarm;
  // The works let through the pause, as the engine lists them; the mocks let none through.
  const listedKey = JSON.stringify((!mocks && real?.paused?.letThrough) || NONE);
  const letThrough = useMemo(() => JSON.parse(listedKey) as LetThrough[], [listedKey]);
  const everything = useMemo<Everything>(() => ({ paused, letThrough }), [paused, letThrough]);
  useEffect(() => {
    onEverything?.(everything);
  }, [everything, onEverything]);
  const setWarm = (on: boolean) => {
    if (mocks) {
      change({ keepWarm: on });
      return;
    }
    if (sending || source.actOnEngine === undefined) return;
    setSending(true);
    void source
      .actOnEngine({ kind: 'keepWarm', on })
      .then(readEngine, readEngine)
      .finally(() => setSending(false));
  };
  // Pauses everything, or lifts the pause; a pause set while one holds is set again and lets no work through.
  const setPaused = (to: boolean) => {
    if (mocks) {
      change({ paused: to });
      return;
    }
    if (sending || source.actOnEngine === undefined) return;
    setSending(true);
    const act: EngineAct = { kind: to ? 'pause' : 'resume' };
    void source
      .actOnEngine(act)
      .then(readEngine, readEngine)
      .finally(() => setSending(false));
  };
  if (items === null || lost) {
    return (
      <div className="engine">
        <span
          className="engine-state"
          title="The page cannot reach the engine; it reconnects by itself. What it shows is from before."
        >
          <span className={failed === null && !lost ? 'engine-dot engine-dot-paused' : 'engine-dot engine-dot-off'} />
          <span className="engine-words">{failed === null && !lost ? 'Reading' : 'Offline'}</span>
        </span>
      </div>
    );
  }
  const running = items.items.filter((i) => i.work.now.kind === 'round').length;
  // Who holds every work is said here, where the pause of everything is: the engine's own, taken as it starts again on
  // works that were going on, is told apart from the owner's.
  const byEngine = !mocks && real?.paused?.by === 'engine';
  // A stop holds every work as a pause does, until the engine ends: it is drawn as a pause that rounds finish under.
  const stopping = !mocks && real?.stopping != null;
  const rounds = `${running} ${running === 1 ? 'round' : 'rounds'}`;
  // The pause holds every work but those let through it, whose rounds go on: it is not pausing while they run, and says
  // how many are let through.
  const letting = paused && letThrough.length > 0;
  const heldWords = byEngine ? 'Paused by the engine' : 'Paused by you';
  const [dot, words] = stopping
    ? ['pausing', running > 0 ? `Stopping: ${rounds} finishing` : 'Stopping']
    : !paused
      ? ['run', running === 0 ? 'Running' : `Running: ${rounds}`]
      : letting
        ? [byEngine ? 'held' : 'paused', `${heldWords}, ${letThrough.length} let through${running > 0 ? `: ${rounds}` : ''}`]
        : running > 0
          ? ['pausing', `Pausing: ${rounds} finishing`]
          : [byEngine ? 'held' : 'paused', heldWords];
  return (
    <div className="engine">
      <span
        className="engine-state"
        title={
          stopping
            ? 'The engine was asked to stop: no round begins, and it ends once the rounds under way have finished. The System view says how long that is expected to take.'
            : !paused
            ? undefined
            : `${
                byEngine
                  ? 'The engine paused every work as it started again on works that were going on: no work goes on by itself until you start them.'
                  : 'Every work is paused: no work goes on by itself and no new work starts.'
              }${letting ? ` Let through it: ${letThroughNames(letThrough)}.` : ''}`
        }
      >
        <span className={`engine-dot engine-dot-${dot}`} />
        <span className="engine-words">{words}</span>
      </span>
      {(mocks || real !== null) && (
        <>
          <Button
            title={
              paused
                ? 'Every work goes on again but those paused by themselves.'
                : 'No work begins a round, except to answer a note, until every work is started again; a round under way finishes.'
            }
            onClick={() => setPaused(!paused)}
          >
            {paused ? 'Start all' : 'Pause all'}
          </Button>
          {letting && (
            <Button
              title="Every work is held again, those let through it too, until you start them or let some through again; a round under way finishes."
              onClick={() => setPaused(true)}
            >
              Pause all
            </Button>
          )}
          {(mocks || real !== null) && (
            <span className="engine-warm">
              <span className="muted">Keep warm</span>
              <Switch<'on' | 'off'>
                label="Keep warm"
                value={warm ? 'on' : 'off'}
                onChange={(v) => setWarm(v === 'on')}
                choices={[
                  {
                    value: 'on',
                    name: 'On',
                    title: 'A waiting session gets a keep-warm ping before its cache runs out, so that its next round reads the cache.',
                  },
                  {
                    value: 'off',
                    name: 'Off',
                    title: 'No keep-warm ping goes out, and a round after an hour writes its cache again whole.',
                  },
                ]}
              />
            </span>
          )}
          <span className="muted" title="Rounds of agents under way / how many may go on at once.">
            Slots {mocks || real === null ? `${running}/${mock.slots}` : `${real.taken}/${real.slots}`}
          </span>
        </>
      )}
    </div>
  );
}
