// The bar at the foot of the Settings view, there only while something is not saved: how many changes wait and how many of
// them the engine takes only as it starts again, the list of them (each with its Undo), Undo all, Save, and Save and
// restart, which asks what the works going on do after the restart in place of its own buttons, beside them. What stops a
// save is said in red, or on pointing at the button that cannot be pressed.

import { useState } from 'react';

import { Button } from '../../parts';
import type { OnRestart } from '../api';
import type { Pending } from './model';

/// How much of the list's width each of its columns takes, in percent: the name, the value as it was and is to be, when it takes
/// effect, and the Undo.
const LIST_SHARES = [28, 46, 16, 10];

/// How the bar says how many changes wait, and how many of them take effect only after a restart.
export function saysOf(pendings: Pending[]): { count: string; restart: string } {
  const n = pendings.length;
  const later = pendings.filter((p) => p.when === 'restart').length;
  return {
    count: `${n} ${n === 1 ? 'change' : 'changes'} not saved`,
    restart:
      later === 0
        ? 'all take effect when saved'
        : later === 1
          ? '1 takes effect only after a restart'
          : `${later} take effect only after a restart`,
  };
}

export function Dock({ pendings, why, saving, refused, onUndo, onUndoAll, onSave, onSaveAndRestart }: {
  pendings: Pending[];
  /// Why Save cannot be pressed, in words; none where it can.
  why: string | undefined;
  /// Whether a save is on its way, which holds both saves back without a word of why.
  saving: boolean;
  /// What the engine or the page refused of the last save, in its words.
  refused: string | null;
  onUndo: (key: string) => void;
  onUndoAll: () => void;
  onSave: () => void;
  onSaveAndRestart: (works: OnRestart) => void;
}) {
  const [open, setOpen] = useState(false);
  const [asking, setAsking] = useState(false);
  const [works, setWorks] = useState<OnRestart>('GoOn');
  const says = saysOf(pendings);
  const later = pendings.some((p) => p.when === 'restart');
  const lacking = pendings.filter((p) => p.missing !== undefined);
  // default: where Save may be pressed, Save and restart is held back only where nothing waits for a restart.
  const restartWhy = why ?? (later ? (saving ? 'Saving' : undefined) : 'Nothing changed waits for a restart');
  // A question for the restart stands only while the restart can be asked for: it is taken back where what held it back comes.
  if (asking && restartWhy !== undefined) setAsking(false);
  // default: a button nothing holds back says on pointing what it does.
  const saveHint = why ?? 'Write what changed into the file';
  // default: a button nothing holds back says on pointing what it does.
  const restartHint = restartWhy ?? 'Write what changed into the file, then restart the engine';
  return (
    <section className="dock" aria-label="Changes not saved">
      {open && (
        <div className="dock-list">
          <table className="dock-table">
            <colgroup>
              {LIST_SHARES.map((share, i) => (
                <col key={i} style={{ width: `${share}%` }} />
              ))}
            </colgroup>
            <tbody>
            {pendings.map((p) => (
              <tr key={p.key}>
                <td title={p.key}>{p.label}</td>
                <td className="mono">
                  {/* default: a project added was none before, so it has no value as it was to say. */}
                  {p.from === null ? (
                    p.to
                  ) : (
                    <>
                      <span className="muted">{p.from}</span> → {p.to}
                    </>
                  )}
                </td>
                <td className="small muted">{p.when === 'saved' ? 'when saved' : 'after a restart'}</td>
                <td>
                  <button type="button" className="link" onClick={() => onUndo(p.key)}>
                    Undo
                  </button>
                </td>
              </tr>
            ))}
            </tbody>
          </table>
        </div>
      )}
      <div className="dock-line">
        <span className="dock-says">
          {says.count}
          <span className="muted"> · {says.restart}</span>
        </span>
        <Button onClick={() => setOpen(!open)}>{open ? 'Hide changes' : 'Show changes'}</Button>
        {lacking.map((p) => (
          <span key={p.key} className="failed small" role="alert">
            {p.missing}
          </span>
        ))}
        {why !== undefined && lacking.length === 0 && (
          <span className="warn-text small" title={why}>
            {why}
          </span>
        )}
        {refused !== null && (
          <span className="failed small" role="alert">
            Refused: {refused}
          </span>
        )}
        <span className="dock-end">
          {asking ? (
            <>
              <span className="small">The works running now, after the restart:</span>
              <label className="small">
                <input type="radio" name="after-restart" checked={works === 'GoOn'} onChange={() => setWorks('GoOn')} /> go on
              </label>
              <label className="small">
                <input type="radio" name="after-restart" checked={works === 'Held'} onChange={() => setWorks('Held')} /> wait for the
                owner to let them on
              </label>
              <Button onClick={() => setAsking(false)}>Cancel</Button>
              <Button
                disabled={restartWhy !== undefined}
                title={restartHint}
                onClick={() => {
                  setAsking(false);
                  onSaveAndRestart(works);
                }}
              >
                Save and restart
              </Button>
            </>
          ) : (
            <>
              <Button onClick={onUndoAll}>Undo all</Button>
              <Button disabled={why !== undefined || saving} title={saving ? 'Saving' : saveHint} onClick={onSave}>
                Save
              </Button>
              <Button
                disabled={restartWhy !== undefined}
                title={restartHint}
                onClick={() => setAsking(true)}
              >
                Save and restart
              </Button>
            </>
          )}
        </span>
      </div>
    </section>
  );
}
