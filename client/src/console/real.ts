// What the console shows of an item from the engine's own data, in the shapes of the made-up data (`mock.ts`), so
// that the drawing code only chooses where it takes them from: the mocks when the page shows them (`mocksShown`), and
// otherwise what the engine gives, with nothing where it gives nothing.
//
// From the engine, with the mocks off:
// - The body, from the work's blocks: a section for each text the flow's card names, in its order and by its name,
//   with its current version; a part of every work and a cell's questions the card names are the window's to draw
//   (`card.ts`). The questions put to the owner are not read from each cell's questions: the panel
//   draws each from the work's page, once, where the card names its cell's questions, else where a text points to it,
//   else at the end of the last section.
// - The item's messages are its conversation's, the words its cells wrote before it had one among them too, which the
//   window reads a page at a time (`talk.ts`), apart from the body.
// - A ruling: for each block the engine's list of what waits on the owner says the owner may write, its latest version's
//   content (`readRulings`).
// Whether a version holds anything is the engine's word (`Version.empty`); the page judges none of its own.
// Nothing, with the mocks off: an item's open questions, tier and verdicts; a work's tier. Whether the owner follows an
// item and what is new in it are the engine's, with the mocks too (`Summary.followed`, `Summary.news`).

import { mocksShown } from '../mock-data';
import type { Item, Region, Version, VersionPage, Wait, WorkPage } from '../works-api';
import { textsOf } from './card';
import { bodyMock, type ItemMock, itemMock, workTierMock } from './mock';
import type { Body, Part } from './window';
import { REAL_WORDS } from '../works/words';

/// Reads the content of a version of a block, by its number among the block's versions.
export type LoadVersion = (work: number, block: string, number: number) => Promise<VersionPage>;

/// What a card and the window show of an item beyond its work's summary: whether the owner follows it, the sections of its
/// card that are new to the owner, which its window lights while it is open (`news`), and the messages of its
/// conversation the owner has not read (`unreadMessages`), which the card counts (`unread`), as the engine says them; and
/// its tier and its judges' verdicts, made up with the mocks and none without.
export type ItemShown = ItemMock & {
  followed: boolean;
  news: Region[];
  unreadMessages: Region[];
  unread: number;
};

export function itemOf(item: Item): ItemShown {
  // default: `news` is an optional wire field: none when absent.
  const news = item.work.news ?? [];
  // default: `unreadMessages` is an optional wire field: none when absent.
  const unreadMessages = item.work.unreadMessages ?? [];
  return {
    ...(mocksShown() ? itemMock(item) : { tier: null, verdicts: [] }),
    followed: item.work.followed === true,
    news,
    unreadMessages,
    unread: unreadMessages.length,
  };
}

/// The work's tier: made up with the mocks, none without.
export const workTierOf = (): string | null => (mocksShown() ? workTierMock() : null);

/// A body with nothing in it.
const EMPTY: Body = { sections: [] };

/// The body the window shows before the work is read: the made-up one with the mocks, an empty one without, which
/// `readBody` fills.
export const firstBody = (item: Item): Body => (mocksShown() ? bodyMock(item) : EMPTY);

/// Each loader keeps the versions read from its source, by work, block and number: a version never changes there.
const readByLoader = new WeakMap<LoadVersion, Map<string, Promise<string>>>();

function contentOf(load: LoadVersion, work: number, block: string, number: number): Promise<string> {
  let read = readByLoader.get(load);
  if (read === undefined) {
    read = new Map();
    readByLoader.set(load, read);
  }
  const key = `${work}:${block}/${number}`;
  let kept = read.get(key);
  if (kept === undefined) {
    kept = load(work, block, number).then((p) => p.content);
    // A read that failed is tried again the next time.
    // default: the read is forgotten so that it is tried again, and the rejected read itself reaches the caller, which
    // draws the failure.
    void kept.catch(() => read.delete(key));
    read.set(key, kept);
  }
  return kept;
}

/// The versions of a block that hold something, as the engine says (`Version.empty`), in the order they were written.
const versionsOf = (page: WorkPage, block: string): Version[] =>
  // default: a block with no version is not among the blocks the page holds, so it has none.
  (page.blocks.find((b) => b.name === block)?.versions ?? []).filter((v) => !v.empty).sort((a, b) => a.at - b.at);

/// The item's body, from its work's blocks as the page read them.
export async function readBody(
  page: WorkPage,
  load: LoadVersion,
  // default: what the engine says is new in the page read.
  news: readonly Region[] = page.summary.news ?? [],
): Promise<Body> {
  const work = page.summary.number;
  // The current version of a block that holds something, as one passage; none where it has none, or where it holds a
  // value and no words. Whether it is new to the owner is the engine's word (`Summary.news`), and whether it is read (`Summary.unreadMessages`).
  const current = async (block: string): Promise<Part[]> => {
    const last = versionsOf(page, block).at(-1);
    if (last === undefined) return [];
    const text = await contentOf(load, work, block, last.number);
    return text === '' ? [] : [{ kind: 'text', text }];
  };
  // The text of the version of a block the engine counts as read, where it says the block is new in a section that had
  // a version then: what the section is compared with to light what changed in it.
  const before = async (block: string): Promise<{ before: string } | Record<string, never>> => {
    const area = news.find((r) => r.kind === 'section' && r.block === block);
    if (area?.kind !== 'section' || area.read === null) return {};
    const read = versionsOf(page, block).find((v) => v.at === area.read);
    if (read === undefined) {
      throw new Error(REAL_WORDS.noVersionAtPlace(block, area.read));
    }
    return { before: await contentOf(load, work, block, read.number) };
  };
  // A section for each text the card of the version the work runs on names, in its order and by its name; a part the
  // page shows of every work and a cell's questions are drawn by the window where the card puts them, and are no
  // sections of text.
  const sections = await Promise.all(
    textsOf(page).map(async (title) => {
      const [parts, earlier] = await Promise.all([current(title), before(title)]);
      return { title, parts, ...earlier };
    }),
  );
  return { sections };
}

/// A block the owner may write that keeps a precondition the work waits for from holding, as the engine's list of what
/// waits on the owner names it: its key in that list and why, the block, its values and the one it has now, the value
/// that makes the precondition hold where the engine says one, and what its latest version says.
export interface Ruling {
  key: string;
  why: string;
  architect?: string;
  block: string;
  /// The place of its latest version; none where it has none.
  at: number | null;
  values: string[];
  now: string | null;
  holding: string | null;
  text: string;
}

/// What the owner may rule of the preconditions the work waits for, as the engine's list names them: each block it says
/// the owner may write, with what its latest version says.
export async function readRulings(page: WorkPage, waits: Wait[], load: LoadVersion): Promise<Ruling[]> {
  const work = page.summary.number;
  return Promise.all(
    waits.flatMap((w) => {
      const ends = w.ends;
      if (ends.kind !== 'write') return [];
      // default: a block with no version has no latest one.
      const v = (page.blocks.find((b) => b.name === ends.block)?.versions ?? []).reduce<Version | undefined>(
        (last, x) => (last === undefined || x.at > last.at ? x : last),
        undefined,
      );
      // default: a flow that has ended has no values to list.
      const values = page.flow?.blocks.find((b) => b.name === ends.block)?.values ?? [];
      const read = async (): Promise<Ruling> => ({
        key: w.key,
        why: w.why,
        ...(w.architect === undefined ? {} : { architect: w.architect }),
        block: ends.block,
        // default: a block with no version has no latest one, so no time of it.
        at: v?.at ?? null,
        values,
        // default: a block with no version has no latest one, so no value of it.
        now: v?.value ?? null,
        holding: ends.value,
        text: v !== undefined && !v.empty ? await contentOf(load, work, ends.block, v.number) : '',
      });
      return [read()];
    }),
  );
}
