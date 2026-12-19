// The Restart of the Settings view, in the line at the top of it, so that it can be pressed with nothing waiting to be
// saved, as it is after the file was changed by hand. Pressed, it asks what stays open after the restart, in place of its
// own button, and restarts the engine on the owner's choice; what the file gives is what the engine then runs with.

import { useState } from 'react';

import { Button } from '../../parts';
import { SETTINGS_RESTART_WORDS as words } from '../../works/words';
import type { OnRestart } from '../api';

export function Restart({ restarting, onRestart }: {
  /// Whether a restart is on its way, which holds a second one back.
  restarting: boolean;
  onRestart: (works: OnRestart) => void;
}) {
  const [asking, setAsking] = useState(false);
  const [works, setWorks] = useState<OnRestart>('GoOn');
  // A question stands only while a restart can be asked for: it is taken back while one is on its way.
  if (asking && restarting) setAsking(false);
  if (!asking) {
    return (
      <Button disabled={restarting} title={restarting ? words.restarting : words.hint} onClick={() => setAsking(true)}>
        {words.restart}
      </Button>
    );
  }
  return (
    <span className="restart-asking">
      <span className="small">{words.worksAfter}</span>
      <label className="small">
        <input type="radio" name="after-restart" checked={works === 'GoOn'} onChange={() => setWorks('GoOn')} /> {words.goOn}
      </label>
      <label className="small">
        <input type="radio" name="after-restart" checked={works === 'Held'} onChange={() => setWorks('Held')} /> {words.wait}
      </label>
      <Button onClick={() => setAsking(false)}>{words.cancel}</Button>
      <Button
        title={words.hint}
        onClick={() => {
          setAsking(false);
          onRestart(works);
        }}
      >
        {words.restart}
      </Button>
    </span>
  );
}
