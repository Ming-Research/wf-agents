// How a run ended or stands, drawn as a mark: one set of looks, which a work's history draws for its runs and the strip
// of a work's cells draws for each cell, a cell standing as its run does. Said once for the places that draw it: the
// page's part (`StateMark` in `marks.tsx`), as elements styled from it, and the console's cards (`console/snap.ts`),
// on a canvas that reads the same tokens. Each measure and colour is the name of a token of the page
// (styles/tokens.css), so that every place follows light and dark. A mark is a square of `side` with `corner` corners,
// its ring drawn inside that side (the page's boxes are `border-box`), filled or only ringed; a dash is the square's
// width, `dash` high, in its middle.

import type { CellState } from '../works-api';

/// The measures of a mark and of a strip of them: the square's side and corners, the room between two marks, the width
/// of a ring and of a hairline ring, and the height of the dash.
export const MARK = {
  side: '--space-8',
  corner: '--space-2',
  gap: '--space-2',
  ring: '--focus',
  hairline: '--hairline',
  dash: '--focus',
} as const;

/// A state's mark: a square ringed in `edge`, filled in `fill` or left open, its ring a ring or a hairline wide; or a
/// dash filled in `fill`. Colours are tokens' names.
export type MarkLook =
  | { shape: 'square'; fill: string | null; edge: string; width: 'ring' | 'hairline' }
  | { shape: 'dash'; fill: string };

/// How a cell stands in its work, and how a run of it ended or stands, in one set, the console's strip's: a round of it
/// runs; the engine carries out a call or an act for it, which it waits for; it waits its turn, for a slot, a machine
/// or the host, and nothing is carried out for it yet; it is at rest between two rounds; its last
/// round failed, or what it handed in last was sent back, and it is given its round again; the work is stopped at it,
/// for the owner or by the engine; it finished; it runs again, done before, or abandoned, and to be run anew; it has
/// not run yet; it is skipped; of a work that ended, it did not run. Whether a finished run changed anything is not its
/// state: the runs it woke show it.
export type RunState =
  | 'running'
  | 'waiting'
  | 'queued'
  | 'atRest'
  | 'failed'
  | 'stopped'
  | 'handedIn'
  | 'again'
  | 'notYet'
  | 'skipped'
  | 'notRun';

/// Filled is a run that ran or runs, hollow one still to run, each in the colour a card takes for the same: what the
/// system moves in blue, what waits its turn in yellow, what needs the owner in red, what is done in green. Handed in
/// is filled in a light step of green; a run under way in the running colour's deep step, a round of it running or at
/// rest, or a call carried out for it; what waits its turn in yellow; failed a hollow ring in red, stopped
/// filled in red. Runs again is a hollow ring of handed in's light step; not run yet a hairline ring; skipped a muted
/// dash, and did not run the same dash, which says only that no run of it finished.
export const RUN_STATES: Record<RunState, MarkLook> = {
  running: { shape: 'square', fill: '--mark-running', edge: '--mark-running', width: 'ring' },
  waiting: { shape: 'square', fill: '--mark-running', edge: '--mark-running', width: 'ring' },
  queued: { shape: 'square', fill: '--yellow', edge: '--yellow', width: 'ring' },
  atRest: { shape: 'square', fill: '--mark-running', edge: '--mark-running', width: 'ring' },
  failed: { shape: 'square', fill: null, edge: '--red', width: 'ring' },
  stopped: { shape: 'square', fill: '--red', edge: '--red', width: 'ring' },
  handedIn: { shape: 'square', fill: '--mark-handed-in', edge: '--mark-handed-in', width: 'ring' },
  again: { shape: 'square', fill: null, edge: '--mark-handed-in', width: 'ring' },
  notYet: { shape: 'square', fill: null, edge: '--muted', width: 'hairline' },
  skipped: { shape: 'dash', fill: '--muted' },
  notRun: { shape: 'dash', fill: '--muted' },
};

/// How a cell stands, as the state of its run: done is handed in, a call under way waiting.
export const STATE_OF_CELL: Record<CellState, RunState> = {
  running: 'running',
  calling: 'waiting',
  resting: 'atRest',
  failed: 'failed',
  done: 'handedIn',
  again: 'again',
  notYet: 'notYet',
  skipped: 'skipped',
  notRun: 'notRun',
};

/// How a cell's run stands in a work's strip: as the cell stands, but the cell the work is `stopped` at stands as
/// stopped, whatever its state, and, the work waiting its turn (`queued`), a cell at rest or waiting for a call waits
/// its turn, nothing being carried out for it.
export function cellRunState(state: CellState, stopped: boolean, queued: boolean): RunState {
  if (stopped) return 'stopped';
  const run = STATE_OF_CELL[state];
  return queued && (run === 'waiting' || run === 'atRest') ? 'queued' : run;
}

/// The look of each cell's state, for the console's cards. The cell a work is stopped at is drawn as `stopped`,
/// whatever its state, so that where the work stands shows in its strip as on its card.
export const CELL_LOOKS = Object.fromEntries(
  Object.entries(STATE_OF_CELL).map(([cell, run]) => [cell, RUN_STATES[run]]),
) as Record<CellState, MarkLook>;

/// The colour a state is drawn in, as a value for CSS: a square's fill, or its ring where it is hollow; a dash's.
export const colourOf = (state: RunState): string => {
  const look = RUN_STATES[state];
  // default: a hollow square has no fill and is drawn in its ring's colour, as the comment says.
  return `var(${look.shape === 'square' ? (look.fill ?? look.edge) : look.fill})`;
};

/// Whether a run's mark pulses: running and waiting, the bright marks, wherever they are drawn.
export const pulses = (state: RunState): boolean => state === 'running' || state === 'waiting';

/// Whether a cell's mark pulses, as its run's does.
export const pulsing = (state: CellState): boolean => pulses(STATE_OF_CELL[state]);

const v = (token: string) => `var(${token})`;

/// The style of a mark of this look as an element.
export function lookStyle(look: MarkLook): Record<string, string> {
  if (look.shape === 'dash')
    return {
      width: v(MARK.side),
      height: v(MARK.dash),
      margin: `calc((${v(MARK.side)} - ${v(MARK.dash)}) / 2) 0`,
      background: v(look.fill),
    };
  return {
    width: v(MARK.side),
    height: v(MARK.side),
    border: `${v(look.width === 'ring' ? MARK.ring : MARK.hairline)} solid ${v(look.edge)}`,
    borderRadius: v(MARK.corner),
    background: look.fill === null ? 'transparent' : v(look.fill),
  };
}

/// The style of a strip of marks as an element: the room between its marks.
export const stripStyle = (): Record<string, string> => ({ gap: v(MARK.gap) });
