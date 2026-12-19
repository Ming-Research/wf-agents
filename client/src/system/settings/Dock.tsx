// The bar at the foot of the Settings view, there only while something is not saved: how many changes wait, the list of
// them (each with its Undo), Undo all and Save. What stops a save is said in red, or on pointing at the button that cannot
// be pressed. The restart of the engine is no part of it: it stands in the line at the top of the view, where it can be
// pressed with nothing waiting.

import { useState } from 'react';

import { Button } from '../../parts';
import { SETTINGS_BAR_WORDS as words } from '../../works/words';
import type { Pending } from './model';

/// How much of the list's width each of its columns takes, in percent: the name, the value as it was and is to be, and
/// the Undo.
const LIST_SHARES = [30, 60, 10];

export function Dock({ pendings, why, saving, refused, onUndo, onUndoAll, onSave }: {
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
}) {
  const [open, setOpen] = useState(false);
  const lacking = pendings.filter((p) => p.missing !== undefined);
  // default: a button nothing holds back says on pointing what it does.
  const saveHint = why ?? words.saveHint;
  return (
    <section className="dock" aria-label={words.label}>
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
                <td>
                  <button type="button" className="link" onClick={() => onUndo(p.key)}>
                    {words.undo}
                  </button>
                </td>
              </tr>
            ))}
            </tbody>
          </table>
        </div>
      )}
      <div className="dock-line">
        <span className="dock-says">{words.count(pendings.length)}</span>
        <Button onClick={() => setOpen(!open)}>{open ? words.hide : words.show}</Button>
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
            {words.refused(refused)}
          </span>
        )}
        <span className="dock-end">
          <Button onClick={onUndoAll}>{words.undoAll}</Button>
          <Button disabled={why !== undefined || saving} title={saving ? words.saving : saveHint} onClick={onSave}>
            {words.save}
          </Button>
        </span>
      </div>
    </section>
  );
}
