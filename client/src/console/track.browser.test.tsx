// A work's time track in a real browser (Chromium): each wait on the outside is drawn in the yellow of waiting its turn,
// which only the browser works out from the tokens and the page's own styles, each says what it is on pointing at it,
// a stretch nothing says at the start of the bar is drawn as a block, which a track of bare ends would not, and what
// is said of the span of a work that never ends is said where the pointer is, though the blocks cover the track.

import '../styles/tokens.css';
import '../styles/parts.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import type { BarLot } from '../works-api';
import { LOT_WORDS } from '../works/words';
import { barSpans, TimeTrack, TRACK_KINDS, TRACK_WORDS } from './track';

let root: Root | null = null;
let host: HTMLElement | null = null;

/// The track of this bar, drawn on the page, saying `note` of it where one is given.
function draw(bar: string, note?: string, lots?: BarLot[]): HTMLElement {
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root?.render(<TimeTrack spans={barSpans(bar, lots)} note={note} />));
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
    const track = draw('mlmnmumgmfmrmqmsmom');
    const drawn = blocks(track);
    const of = (kind: string) => drawn.find((b) => b.classList.contains(`us-${kind}`)) as HTMLElement;
    const yellow = colour(of('turn'));
    const outside = ['usage-limit', 'offline', 'unavailable', 'host-limit', 'host-fault', 'no-runner', 'slot'];
    for (const kind of outside) expect(colour(of(kind)), kind).toBe(yellow);
    // Of the colours of the legend, the turn's alone is this yellow.
    for (const kind of TRACK_KINDS.filter((k) => k !== 'turn')) expect(colour(swatch(track, kind)), kind).not.toBe(yellow);
    // Each says on pointing at it what held the work back: no two say the same.
    const titles = outside.map((kind) => of(kind).title);
    expect(new Set(titles).size).toBe(outside.length);
    expect(of('usage-limit').title).toBe("Waiting on the outside: the account's usage limit was reached");
    expect(of('host-limit').title).toBe("Waiting on the outside: GitHub's limit on its requests");
  });

  it('draws a hold and a stretch out of the running scope each in a look of its own, apart from a pause', () => {
    const drawn = blocks(draw('mhmpmxm'));
    const of = (kind: string) => drawn.find((b) => b.classList.contains(`us-${kind}`)) as HTMLElement;
    const look = (block: HTMLElement) => {
      const style = getComputedStyle(block);
      return [style.backgroundColor, style.backgroundImage, style.boxShadow].join(' | ');
    };
    const looks = ['onHold', 'paused', 'outOfScope', 'model'].map((kind) => look(of(kind)));
    expect(new Set(looks).size).toBe(4);
    // A hold is drawn in the orange of a hold (decision a-hold-has-an-orange-of-its-own).
    const probe = document.createElement('span');
    probe.style.color = 'var(--on-hold)';
    document.body.append(probe);
    const hold = getComputedStyle(probe).color;
    probe.remove();
    expect(getComputedStyle(of('onHold')).backgroundImage).toContain(hold);
  });

  it('draws what nothing says at the start of the bar as a block', () => {
    const drawn = blocks(draw('..mm'));
    expect(drawn.map((b) => b.classList.contains('us-gap'))).toEqual([true, false]);
    expect(drawn[0].getBoundingClientRect().width).toBeGreaterThan(0);
  });

  it('says when the records cannot tell what the work waited for', () => {
    const track = draw('mmm???mmm');
    expect(track.querySelector<HTMLElement>('.us-unknown')?.title).toBe(
      'Nothing ran; the records do not show what the work waited for',
    );
  });

  // The blocks lie over the track, so what the track says of its span is said by the element under the pointer at any
  // point of it: a block's words, then the span's. Fails where only the track holds the words, which the browser never
  // shows under a block.
  it("says the span of a work that never ends where the pointer is, on whatever block lies there", () => {
    const note = 'The latest 7 days, from 7d ago to 1m ago';
    const track = draw('mmmmoooottttmmmm', note).querySelector('.us-track') as HTMLElement;
    const box = track.getBoundingClientRect();
    for (const x of [0.1, 0.4, 0.6, 0.9]) {
      const under = document.elementFromPoint(box.left + box.width * x, box.top + box.height / 2) as HTMLElement;
      expect(under.classList.contains('us-block'), `at ${x}`).toBe(true);
      expect(under.title.endsWith(`\n${note}`), `at ${x}: ${under.title}`).toBe(true);
    }
  });

  // The words of a lot are said on the block under the pointer, after what the block is: a block that lay in a lot says
  // it, one outside every lot says only what it is. Fails where the lot's words are held by a block the pointer is not on.
  it('says the lot a block lay in on pointing at it, after what the block is', () => {
    const lot: BarLot = { from: 4, to: 7, works: [5, 6, 7], result: { kind: 'failed', red: 6 }, steps: 2 };
    const track = draw('mmmmqqqqmmmm', undefined, [lot]).querySelector('.us-track') as HTMLElement;
    const box = track.getBoundingClientRect();
    const under = (x: number) =>
      document.elementFromPoint(box.left + box.width * x, box.top + box.height / 2) as HTMLElement;
    expect(under(0.1).title).toBe(TRACK_WORDS.model);
    expect(under(0.5).title).toBe(`${TRACK_WORDS.turn}\n${LOT_WORDS.onBar(lot)}`);
  });
});
