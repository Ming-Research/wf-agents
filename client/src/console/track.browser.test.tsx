// A work's time track in a real browser (Chromium): each wait on the outside is drawn in the yellow of waiting its turn,
// which only the browser works out from the tokens and the page's own styles, each says what it is on pointing at it,
// and a stretch nothing says at the start of the bar is drawn as a block, which a track of bare ends would not.

import '../styles/tokens.css';
import '../styles/parts.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { barSpans, TimeTrack, TRACK_KINDS } from './track';

let root: Root | null = null;
let host: HTMLElement | null = null;

/// The track of this bar, drawn on the page.
function draw(bar: string): HTMLElement {
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root?.render(<TimeTrack spans={barSpans(bar)} />));
  return host;
}

afterEach(() => {
  root?.unmount();
  host?.remove();
  root = null;
  host = null;
});

/// A block of this kind, put in the track.
function swatch(track: HTMLElement, kind: string): HTMLElement {
  const block = document.createElement('span');
  block.className = `us-block us-${kind}`;
  return track.appendChild(block);
}

const blocks = (track: HTMLElement) => [...track.querySelectorAll<HTMLElement>('.us-block')];
const colour = (block: HTMLElement) => getComputedStyle(block).backgroundColor;

describe("a work's time track, drawn", () => {
  it('draws each wait on the outside in the yellow of waiting its turn, and says which on pointing at it', () => {
    const track = draw('mlmnmumgmfmrmbmqmsmom');
    const drawn = blocks(track);
    const of = (kind: string) => drawn.find((b) => b.classList.contains(`us-${kind}`)) as HTMLElement;
    const yellow = colour(of('turn'));
    const outside = ['usage-limit', 'offline', 'unavailable', 'host-limit', 'host-fault', 'no-runner', 'behind', 'slot'];
    for (const kind of outside) expect(colour(of(kind)), kind).toBe(yellow);
    // Of the colours of the legend, the turn's alone is this yellow.
    for (const kind of TRACK_KINDS.filter((k) => k !== 'turn')) expect(colour(swatch(track, kind)), kind).not.toBe(yellow);
    // Each says on pointing at it what held the work back: no two say the same.
    const titles = outside.map((kind) => of(kind).title);
    expect(new Set(titles).size).toBe(outside.length);
    expect(of('usage-limit').title).toBe("Waiting on the outside: the account's usage limit was reached");
    expect(of('host-limit').title).toBe("Waiting on the outside: GitHub's limit on its requests");
  });

  it('draws what nothing says at the start of the bar as a block', () => {
    const drawn = blocks(draw('..mm'));
    expect(drawn.map((b) => b.classList.contains('us-gap'))).toEqual([true, false]);
    expect(drawn[0].getBoundingClientRect().width).toBeGreaterThan(0);
  });
});
