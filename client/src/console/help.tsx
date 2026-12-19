// What the console's marks and keys mean: a small mark at the tree's bottom left corner, the plainest question mark
// drawn as the page's signs are, which shows, while the pointer is over it or over what it shows, or the keys are on
// it, a panel with the legend of every mark the console draws (`MARKS` in marks.tsx), the tree's and the colours of
// the time track in an item's window, and the keys the console takes (principle every-mark-is-explained).

import { HoverPanel, Label } from '../parts';
import { Legend, type MarkKey, TRACK_MARKS } from '../marks';
import { CONSOLE_KEYS, HELP_SAYS } from '../works/words';
import { TRACK_KINDS } from './track';

/// The marks the console draws, in the order its legend lists them: a card by how its work stands, then a card's tags
/// and rows, then what joins the cards, and the map; then each colour of the time track an item's window draws.
export const CONSOLE_MARKS: MarkKey[] = [
  'cardStopped',
  'cardRunning',
  'cardWaiting',
  'cardPaused',
  'cardAbove',
  'cardGlows',
  'pointedAt',
  'chosen',
  'cardMerged',
  'cardCancelled',
  'cardElsewhere',
  'followed',
  'heldHere',
  'forYou',
  'answerAhead',
  'unreadReplies',
  'level',
  'cells',
  'lines',
  'notTakenIn',
  'takenIn',
  'age',
  'spentLately',
  'guardAbandoned',
  'ended',
  'funnel',
  'folded',
  'litWay',
  'stillWay',
  'map',
  ...TRACK_KINDS.map((kind) => TRACK_MARKS[kind]),
];

export function ConsoleHelp() {
  return (
    <HoverPanel
      className="console-help"
      label={HELP_SAYS.name}
      role="note"
      mark={(
        <svg
          viewBox="0 0 12 12"
          width="12"
          height="12"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.25"
          aria-hidden="true"
        >
          <circle cx="6" cy="6" r="4.75" />
          <path d="M4.6 4.7a1.45 1.45 0 1 1 2.1 1.3c-.45.25-.7.55-.7 1.1v.3" />
          <path d="M6 8.75v.01" strokeLinecap="round" />
        </svg>
      )}
    >
      <Label>{HELP_SAYS.marks}</Label>
      <Legend marks={CONSOLE_MARKS} label={HELP_SAYS.marksLabel} />
      <Label>{HELP_SAYS.keys}</Label>
      <ul className="legend" aria-label={HELP_SAYS.keysLabel}>
        {CONSOLE_KEYS.map(([key, does]) => (
          <li key={key}>
            <span className="mono console-help-key">{key}</span> {does}
          </li>
        ))}
      </ul>
    </HoverPanel>
  );
}
