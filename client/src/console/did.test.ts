import { describe, expect, it } from 'vitest';

import type { DidBlock } from '../works-api';
import { didPartOf, manyRuns } from './architect.fixtures';
import { DID_MOST, firstHeld, heldBefore, heldSince, readLineAt, sinceOf } from './did';

const NOW = Date.UTC(2026, 11, 8, 9);

/// The runs held, by their numbers, newest first.
const runs = (blocks: readonly DidBlock[]) => blocks.map((b) => b.run);

describe('what the window holds of what a work did, as the pages read join it', () => {
  // The first page holds the latest runs; a page before the oldest held joins under it, counting what comes before it
  // then. Fails where a page read at a press goes above what is held, or a run stands twice.
  it('joins a page before the oldest held under it', () => {
    const all = manyRuns(30, NOW);
    const first = firstHeld(didPartOf(all));
    expect(runs(first.blocks)).toEqual([129, 128, 127]);
    expect(first.earlier).toBe(27);
    const oldest = first.blocks.at(-1)?.at ?? 0;
    const held = heldBefore(first, didPartOf(all, { before: oldest, count: 10 }));
    expect(runs(held.blocks)).toEqual([129, 128, 127, 126, 125, 124, 123, 122, 121, 120, 119, 118, 117]);
    expect(held.earlier).toBe(17);
  });

  // A run held that was open is read again from its place: it did more since, and stands once, at the top, at its latest
  // doing, with the runs that came; the runs before the place stay as they were held, and what comes before them is
  // counted again. With no run open, the read begins after the newest held. Fails where a run under way that did more
  // stands twice, keeps its old place, or the runs below the place are read again.
  it('replaces a run under way that did more, read since its place, at the top', () => {
    const all = manyRuns(30, NOW);
    const open = { ...all[28], open: true };
    const first = firstHeld(didPartOf([...all.slice(0, 28), open, all[29]]));
    expect(sinceOf(first)).toBe(open.at);
    // Run 128 did more, and a new run came after it.
    const again = { ...open, at: 1400, open: false };
    const came = { ...all[29], run: 130, at: 1410 };
    const now = [...all.slice(0, 28), all[29], again, came];
    const since = didPartOf(now, { since: open.at, count: DID_MOST });
    const held = heldSince(first, open.at, DID_MOST, since);
    expect(held === null ? null : runs(held.blocks)).toEqual([130, 128, 129, 127]);
    expect(held?.earlier).toBe(27);
    // Nothing held is open: the next read begins after the newest held.
    expect(held === null ? null : sinceOf(held)).toBe(1411);
  });

  // A run held as new that is read again since its place is still new where it stands: the owner's look may have cleared
  // it in the engine since, and what is lit does not change under the owner's eyes. A run that came after is as the read
  // says. Fails where a run read again loses its mark, or where a run the owner had read gains one.
  it('keeps a run held as new new where it is read again, and takes the others as the read says them', () => {
    const all = manyRuns(30, NOW);
    const open = { ...all[28], open: true, new: true };
    const read = { ...all[27], new: false };
    const first = firstHeld(didPartOf([...all.slice(0, 27), read, open, all[29]]));
    const again = { ...open, at: 1400, open: false, new: false };
    const came = { ...all[29], run: 130, at: 1410, new: false };
    const since = didPartOf([...all.slice(0, 27), read, all[29], again, came], { since: open.at, count: DID_MOST });
    const held = heldSince(first, open.at, DID_MOST, since);
    expect(held?.blocks.slice(0, 4).map((b) => [b.run, b.new])).toEqual([
      [130, false],
      [128, true],
      [129, first.blocks.find((b) => b.run === 129)?.new],
      [127, false],
    ]);
  });

  // A read since a place that gives as many runs as it asked for may have left out runs between the place and the
  // oldest it gives: nothing is joined, and the first page is read again. Fails where a gap is left in what is held.
  it('joins nothing where a read since a place gave as many runs as it asked for', () => {
    const all = manyRuns(150, NOW);
    const first = firstHeld(didPartOf(all.slice(0, 10)));
    const since = didPartOf(all, { since: (first.blocks[0]?.at ?? 0) + 1, count: DID_MOST });
    expect(since.blocks).toHaveLength(DID_MOST);
    expect(heldSince(first, (first.blocks[0]?.at ?? 0) + 1, DID_MOST, since)).toBeNull();
  });

  // The line of what the owner read stands under the last run new to them, where they read the item; none where
  // nothing held is new, everything held is, or nothing was read. Fails where the line stands among the new runs or
  // above them.
  it('stands the line of what the owner read under the last new run', () => {
    const all = manyRuns(20, NOW, 1150);
    const page = didPartOf(all, {}, NOW - 600_000);
    expect(runs(page.blocks)).toEqual([119, 118, 117, 116, 115, 114, 113]);
    expect(page.fresh).toBe(4);
    expect(readLineAt(page)).toBe(4);
    expect(readLineAt({ ...page, read: null })).toBeNull();
    expect(readLineAt(didPartOf(manyRuns(5, NOW), {}, NOW))).toBeNull();
    expect(readLineAt(didPartOf(manyRuns(5, NOW, 0), {}, NOW))).toBeNull();
  });
});
