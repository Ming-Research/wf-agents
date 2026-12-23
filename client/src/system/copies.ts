// How the copies of the database stand, in words, for the System view's part of what holds now. The owner needs it to
// know whether the records survive the loss of the machine's disk. It is plain when all is well (the newest copy is
// recent and kept off the machine), and says in words, in the colour of what it means, every other state: a failure
// red, the rest orange. The engine works the state out from its records and its clock (`crates/backup`), so the view
// reads it and works out none of its own. An engine that keeps no copies has no state to show here: the view draws no
// copies row for it, as `isShown` says.

import type { Copies, CopiesState } from '../works-api';
import { COPIES_WORDS } from '../works/words';

/// The states the view shows: all but the one of an engine that keeps no copies.
export type ShownState = Exclude<CopiesState, { kind: 'notKept' }>;

/// The copies of an engine whose state the view shows.
export type ShownCopies = Copies & { state: ShownState };

/// Whether the engine keeps copies the view shows: the one check the view makes before it draws their row.
export function isShown(copies: Copies): copies is ShownCopies {
  return copies.state.kind !== 'notKept';
}

/// The state in words for the owner, as the engine gives it at its time `now`.
export function copiesWords(copies: ShownCopies): string {
  const ago = (time: number | null) => COPIES_WORDS.ago(time, copies.now);
  const { state } = copies;
  switch (state.kind) {
    case 'ok':
      return COPIES_WORDS.takenAndKept(ago(copies.lastTaken));
    case 'localOnly':
      return COPIES_WORDS.localOnly;
    case 'pending':
      return COPIES_WORDS.pending(state.n);
    case 'stale':
      return state.since === null ? COPIES_WORDS.noneTaken : COPIES_WORDS.taken(ago(state.since));
    case 'clock':
      return COPIES_WORDS.clock;
    case 'failed':
      // Each part that failed is said for itself: a failed push of the works' branches keeps no copy of the database
      // from being kept, and the other way round.
      return state.failures
        .map(({ step, why }) => (step === 'works' ? COPIES_WORDS.worksFailed(why) : COPIES_WORDS.failed(step, why)))
        .join(' ');
  }
}

/// The tone of a state: none for all is well, red for a failure, orange for what the owner is to look at.
export function copiesTone(copies: ShownCopies): 'quiet' | 'warn' | 'failed' {
  switch (copies.state.kind) {
    case 'ok':
      return 'quiet';
    case 'failed':
      return 'failed';
    default:
      return 'warn';
  }
}
