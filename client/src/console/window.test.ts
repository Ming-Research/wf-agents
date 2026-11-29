import { describe, expect, it } from 'vitest';

import type { Region } from '../works-api';
import { replyIsNew, sectionIsNew, shutAtFirst, talkIsNew } from './window';

describe('what the window draws as new to the owner', () => {
  const news: Region[] = [
    { kind: 'section', block: 'plan', read: null },
    { kind: 'reply', block: 'research_words', at: 12, version: 1 },
  ];

  it('is a section of the card the engine names among the areas new, by its block, and no other', () => {
    expect(sectionIsNew(news, 'plan')).toBe(true);
    expect(sectionIsNew(news, 'background')).toBe(false);
    // A reply in a block of the same name is no section.
    expect(sectionIsNew([{ kind: 'reply', block: 'plan', at: 3, version: 1 }], 'plan')).toBe(false);
    expect(sectionIsNew([], 'plan')).toBe(false);
  });

  it('is a reply the engine names among the areas new, by its block and the place that wrote it, and no other', () => {
    expect(replyIsNew(news, { block: 'research_words', at: 12 })).toBe(true);
    // Another reply of the same block, written at another place, is not new.
    expect(replyIsNew(news, { block: 'research_words', at: 15 })).toBe(false);
    expect(replyIsNew(news, { block: 'implement_words', at: 12 })).toBe(false);
    // A section of the same name is no reply.
    expect(
      replyIsNew([{ kind: 'section', block: 'research_words', read: null }], { block: 'research_words', at: 12 }),
    ).toBe(false);
  });

  it('is a message of the architect the engine names among the areas new, by its number in the talk, and no other', () => {
    const talk: Region[] = [...news, { kind: 'talk', n: 2 }];
    expect(talkIsNew(talk, 2)).toBe(true);
    expect(talkIsNew(talk, 1)).toBe(false);
    expect(talkIsNew(news, 2)).toBe(false);
  });
});

// Reference: decision what-holds-nothing-new-starts-folded (design/decisions/frontend/item-window.md).
describe('what the window folds as it opens an item', () => {
  it('folds each section that holds nothing new where something is new and nothing waits on the owner', () => {
    const shut = shutAtFirst([{ kind: 'talk', n: 3 }], false);
    expect([shut.section('plan'), shut.section('background'), shut.talk, shut.agents]).toEqual([true, true, false, true]);
    const reply = shutAtFirst(
      [
        { kind: 'section', block: 'plan', read: null },
        { kind: 'reply', block: 'research_words', at: 12, version: 1 },
      ],
      false,
    );
    expect([reply.section('plan'), reply.section('background'), reply.talk, reply.agents]).toEqual([
      false,
      true,
      true,
      false,
    ]);
  });

  it('folds nothing where nothing is new, nor where something waits on the owner, whose questions are not folded away', () => {
    for (const shut of [shutAtFirst([], false), shutAtFirst([{ kind: 'talk', n: 3 }], true)]) {
      expect([shut.section('plan'), shut.talk, shut.agents]).toEqual([false, false, false]);
    }
  });
});
