// What the item's window holds of what a work did, read from the engine a page at a time (`GET /api/v1/works/{work}/did`),
// and how each read joins what it holds: the first page, which reaches back to the oldest run the owner has not read;
// each page before the oldest held, joined under it at a press; and each read since a place, made as the work's latest
// change of what it did moves, which gives again the runs from that place up, each standing at its latest doing, and
// replaces what was held of them, so that a run under way that did more stands once, at the top. Where such a read
// may have left runs out, the first page is read again in place of what is held. And where the line of what the owner
// read stands. Pure, so that the window and its tests read the same.

import type { DidPart } from '../works-api';

/// How many runs a press reads before the oldest held, as the engine gives where it is not told (`did::PAGE`).
export const DID_PAGE = 10;

/// The most runs one read gives (`did::MOST`): what a read since a place asks for.
export const DID_MOST = 100;

/// What the window holds of what the work did: the runs read, newest first, each once; how many runs that did something
/// come before the oldest held; and, as the latest read says them, how many runs are new to the owner and when the owner
/// last read the item.
export type DidHeld = DidPart;

/// What the first page holds.
export const firstHeld = (part: DidPart): DidHeld => ({ ...part });

/// What is held once the page before the oldest held came back: its runs under those held, any run held already left
/// out.
export function heldBefore(held: DidHeld, part: DidPart): DidHeld {
  const runs = new Set(held.blocks.map((b) => b.run));
  return {
    blocks: [...held.blocks, ...part.blocks.filter((b) => !runs.has(b.run))],
    earlier: part.earlier,
    fresh: part.fresh,
    read: part.read,
  };
}

/// Where the next read since a place begins: the place of the oldest run held that was open, which may have done more;
/// else just after the newest held; none where nothing is held, whose next read is the first page.
export function sinceOf(held: DidHeld): number | null {
  const open = held.blocks.findLast((b) => b.open);
  if (open !== undefined) return open.at;
  const newest = held.blocks.at(0);
  return newest === undefined ? null : newest.at + 1;
}

/// What is held once a read since `since`, of at most `count` runs, came back: its runs, newest first, then those held
/// from before the place that it did not give again. Where it gave as many as it was asked for, runs may have come
/// between the place and its oldest that it left out: none, and the first page is read again.
export function heldSince(held: DidHeld, since: number, count: number, part: DidPart): DidHeld | null {
  if (part.blocks.length >= count) return null;
  const runs = new Set(part.blocks.map((b) => b.run));
  const kept = held.blocks.filter((b) => b.at < since && !runs.has(b.run));
  // A run read again that was new where it was held stays so: the owner's look may have cleared it in the engine since,
  // and what is lit does not change under the owner's eyes (principle owner-keeps-their-place).
  const stayedNew = new Set(held.blocks.filter((b) => b.new).map((b) => b.run));
  const again = part.blocks.map((b) => (!b.new && stayedNew.has(b.run) ? { ...b, new: true } : b));
  // The runs before the place, as the read counts them, are those still held and those before the oldest held.
  return {
    blocks: [...again, ...kept],
    earlier: Math.max(0, part.earlier - kept.length),
    fresh: part.fresh,
    read: part.read,
  };
}

/// Where the line of what the owner read stands among the runs held, by the place of the first run under it: the first
/// run the owner read that comes after one they had not, where they read the item; none where nothing held is new, or
/// everything held is.
export function readLineAt(held: DidHeld): number | null {
  if (held.read === null) return null;
  const at = held.blocks.findIndex((b, i) => i > 0 && !b.new && held.blocks[i - 1].new);
  return at < 0 ? null : at;
}
