// Two blocks of a section of the Settings view that stand side by side where the window is wide and one above the other
// where it is not: the sections that hold two things to be read together (a list and the part that says more of what is
// chosen in it) are drawn with it. Side by side, the edge between them is dragged to change how wide the first is, a double
// click on it sets it back to half of the room, and the width is kept in this browser under `widthKey`.

import { type CSSProperties, type ReactNode, useRef } from 'react';

import { Edge } from '../../parts';
import { useKeptWidth } from '../../sizes';
import { SETTINGS_CONTROL_WORDS } from '../../works/words';

/// The least and the most the first block is dragged to, in pixels.
const FIRST = { least: 320, most: 1200 };

export function SettingsTwo({ first, second, widthKey }: { first: ReactNode; second: ReactNode; widthKey: string }) {
  const [width, setWidth] = useKeptWidth(widthKey, FIRST.least, FIRST.most);
  const block = useRef<HTMLDivElement>(null);
  return (
    <div className="settings-two" style={width === null ? undefined : ({ '--settings-two-first': `${width}px` } as CSSProperties)}>
      <div ref={block} className="settings-two-first">
        {first}
        <Edge
          side="right"
          label={SETTINGS_CONTROL_WORDS.dragWidth}
          // default: a drag starts from the least width where the block is not mounted.
          start={() => block.current?.getBoundingClientRect().width ?? FIRST.least}
          onDrag={setWidth}
          onReset={() => setWidth(null)}
        />
      </div>
      <div className="settings-two-second">{second}</div>
    </div>
  );
}
