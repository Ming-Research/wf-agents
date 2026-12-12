import { describe, expect, it } from 'vitest';

import type { Region } from '../works-api';
import {
  afterWords,
  heldAt,
  type Message,
  type Pointing,
  holdNews,
  replyIsUnread,
  sectionIsNew,
  shutAtFirst,
  talkIsUnread,
  turned,
} from './window';

describe('what the window draws as new to the owner, and as unread', () => {
  const news: Region[] = [{ kind: 'section', block: 'plan', read: null }];
  const unread: Region[] = [
    { kind: 'reply', block: 'research_words', at: 12, version: 1 },
    { kind: 'talk', n: 2 },
  ];

  it('is a section of the card the engine names among the new ones, by its block, and no other', () => {
    expect(sectionIsNew(news, 'plan')).toBe(true);
    expect(sectionIsNew(news, 'background')).toBe(false);
    // A reply in a block of the same name is no section.
    expect(sectionIsNew([{ kind: 'reply', block: 'plan', at: 3, version: 1 }], 'plan')).toBe(false);
    expect(sectionIsNew([], 'plan')).toBe(false);
  });

  // What the window held as new stays among what it shows, as it was first shown, where the engine stops naming it; what
  // the engine names that the window did not hold is added; and where nothing is added, what was held is given as it is.
  // Fails where an area the engine stopped naming goes, where one already held takes the place the engine now says, or
  // where nothing added gives a new list.
  it('holds the areas new it was given, and adds those it was not given yet', () => {
    const held: Region[] = [
      { kind: 'section', block: 'plan', read: 4 },
      { kind: 'part', part: 'did' },
    ];
    expect(holdNews(held, [])).toBe(held);
    expect(holdNews(held, [{ kind: 'section', block: 'plan', read: 9 }, { kind: 'part', part: 'did' }])).toBe(held);
    expect(holdNews(held, [{ kind: 'section', block: 'request', read: null }])).toEqual([
      ...held,
      { kind: 'section', block: 'request', read: null },
    ]);
    // A section and a part of the same name are two areas.
    expect(holdNews([], [{ kind: 'section', block: 'did', read: null }, { kind: 'part', part: 'did' }])).toHaveLength(2);
  });

  it('is a reply the engine names among the unread messages, by its block and the place that wrote it, and no other', () => {
    expect(replyIsUnread(unread, { block: 'research_words', at: 12 })).toBe(true);
    // Another reply of the same block, written at another place, is not unread.
    expect(replyIsUnread(unread, { block: 'research_words', at: 15 })).toBe(false);
    expect(replyIsUnread(unread, { block: 'implement_words', at: 12 })).toBe(false);
    // A section of the same name is no reply.
    expect(
      replyIsUnread([{ kind: 'section', block: 'research_words', read: null }], { block: 'research_words', at: 12 }),
    ).toBe(false);
  });

  it('is a message of the architect the engine names among the unread messages, by its number in the talk, and no other', () => {
    expect(talkIsUnread(unread, 2)).toBe(true);
    expect(talkIsUnread(unread, 1)).toBe(false);
    expect(talkIsUnread([unread[0]], 2)).toBe(false);
  });
});

describe('what the owner turns', () => {
  const reply: Region = { kind: 'reply', block: 'research_words', at: 12, version: 1 };
  const talk: Region = { kind: 'talk', n: 2 };

  it('takes a message out of the unread ones as it is read, and puts it at their end as it is made unread', () => {
    expect(turned([reply, talk], { kind: 'talk', n: 2 }, talk, true)).toEqual([reply]);
    expect(turned([reply], { kind: 'talk', n: 2 }, talk, false)).toEqual([reply, talk]);
    expect(turned([reply, talk], { kind: 'reply', block: 'research_words', at: 12 }, reply, true)).toEqual([talk]);
    // Made unread twice, it stands once; a message read that was not unread changes nothing.
    expect(turned([reply, talk], { kind: 'talk', n: 2 }, talk, false)).toEqual([reply, talk]);
    expect(turned([reply], { kind: 'talk', n: 2 }, talk, true)).toEqual([reply]);
  });

  const said = (who: string, block?: string, at?: number): Message => ({
    who,
    at: 0,
    to: ['owner'],
    quote: null,
    text: '',
    ...(block === undefined ? {} : { reply: { block, version: 1, at: at ?? 0 } }),
  });

  it("reads the architect's messages as words are said to the architect, and a cell's replies as words are said to that cell, and no others", () => {
    const other: Region = { kind: 'reply', block: 'implement_words', at: 20, version: 1 };
    const messages = [said('research', 'research_words', 12), said('implement', 'implement_words', 20)];
    const unread = [reply, other, talk];
    expect(afterWords(unread, messages, { architect: true, cells: [] })).toEqual([reply, other]);
    expect(afterWords(unread, messages, { architect: false, cells: ['research'] })).toEqual([other, talk]);
    expect(afterWords(unread, messages, { architect: false, cells: ['research', 'implement'] })).toEqual([talk]);
    expect(afterWords(unread, messages, { architect: false, cells: [] })).toEqual(unread);
    // A reply not drawn is of no cell the words are to.
    expect(afterWords([reply], [], { architect: false, cells: ['research'] })).toEqual([reply]);
  });
});

describe('what the window folds as it opens an item', () => {
  it('folds each section that holds nothing new or unread where something is, and nothing waits on the owner', () => {
    const shut = shutAtFirst([], [{ kind: 'talk', n: 3 }], false);
    expect([shut.section('plan'), shut.section('background'), shut.talk, shut.agents]).toEqual([true, true, false, true]);
    const reply = shutAtFirst(
      [{ kind: 'section', block: 'plan', read: null }],
      [{ kind: 'reply', block: 'research_words', at: 12, version: 1 }],
      false,
    );
    expect([reply.section('plan'), reply.section('background'), reply.talk, reply.agents]).toEqual([
      false,
      true,
      true,
      false,
    ]);
  });

  it('folds nothing where nothing is new or unread, nor where something waits on the owner, whose questions are not folded away', () => {
    for (const shut of [shutAtFirst([], [], false), shutAtFirst([], [{ kind: 'talk', n: 3 }], true)]) {
      expect([shut.section('plan'), shut.talk, shut.agents]).toEqual([false, false, false]);
    }
  });
});

describe('where the window draws a question a text points to', () => {
  const names = new Set(['follow']);
  const texts = (pairs: [string, string][]): Pointing[] => pairs.map(([key, text]) => ({ key, text }));
  const pick = ['message p1_words/9', 'Pick one: {{follow}}.'] as [string, string];
  const earlier = ['message p1_words/3', 'Asked before: {{follow}}.'] as [string, string];

  it('is at the first pointer to it, the texts read in the order given', () => {
    expect(heldAt(texts([earlier, pick]), names).get('follow')).toBe('message p1_words/3');
    expect(heldAt(texts([earlier, pick]), new Set()).size).toBe(0);
  });

  // A page of messages read above the message that holds a question does not move the question while that message is
  // drawn and points to it; where it is no longer drawn, or no longer points to it, the first pointer holds it. Fails
  // where a question jumps into a message read above the one the owner saw it in.
  it('stays where it was drawn while that text is drawn and points to it', () => {
    const was = heldAt(texts([pick]), names);
    expect(heldAt(texts([earlier, pick]), names, was).get('follow')).toBe('message p1_words/9');
    const unpointed = texts([earlier, ['message p1_words/9', 'Nothing more.']]);
    expect(heldAt(unpointed, names, was).get('follow')).toBe('message p1_words/3');
    expect(heldAt(texts([earlier]), names, was).get('follow')).toBe('message p1_words/3');
    expect(heldAt(texts([earlier, pick]), new Set(), was).size).toBe(0);
  });
});
