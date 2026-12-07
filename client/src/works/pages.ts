// The pages of what grows with a work that the engine gives a page at a time, worked out of the whole as the engine
// works them out: a block's versions that hold something, and a cell's words. Made-up data and the tests answer by
// these as the engine does. Pure.

import {
  TALK_PAGE,
  type Version,
  type VersionsPart,
  type WordsAsked,
  type WordsPart,
} from '../works-api';

/// How many versions holding something a page of a block's earlier versions holds, as the engine gives them.
export const VERSIONS = 10;

/// The page of a block's versions that hold something, out of its versions in the order written: the latest `count`
/// numbered below `before`, or the latest of all, and how many that hold something come before them.
export function versionsPartOf(versions: Version[], before?: number, count = VERSIONS): VersionsPart {
  const holding = versions.filter((v) => !v.empty && (before === undefined || v.number < before));
  const from = Math.max(0, holding.length - count);
  return { versions: holding.slice(from), earlier: from };
}

/// Whether a version of a cell's words is a message of the item's conversation: the owner's words that say something,
/// or the cell's reply, as the engine's one definition of a reply says.
export const isMessage = (v: Version): boolean => v.reply === true || (!v.empty && v.by.kind === 'owner');

/// The page of a cell's words, out of the block's versions in the order written and what each holds: its latest
/// messages among the versions numbered below `before`, at most `count` of them, how many messages the words hold, and
/// how many come before those given.
export function wordsPartOf(versions: Version[], content: (number: number) => string, asked: WordsAsked = {}): WordsPart {
  const all = versions.filter(isMessage);
  const below = all.filter((v) => asked.before === undefined || v.number < asked.before);
  // default: a page with no count asked for holds as many messages as a page of a talk.
  const count = asked.count ?? TALK_PAGE;
  const first = Math.max(0, below.length - count);
  return {
    versions: below.slice(first).map((version) => ({ version, content: content(version.number) })),
    messages: all.length,
    earlier: first,
  };
}
