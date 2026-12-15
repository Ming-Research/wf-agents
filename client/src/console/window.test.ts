import { describe, expect, it } from 'vitest';

import type { Region, Summary } from '../works-api';
import {
  afterWords,
  heldAt,
  heldWords,
  inThreads,
  latestNotTaken,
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

const owner = (version: number, extra: Partial<Message> = {}): Message => ({
  who: 'owner',
  at: version,
  to: ['research'],
  quote: null,
  text: `Words ${version}`,
  taken: true,
  of: { block: 'research_words', version },
  ...extra,
});
const reply = (version: number, repliesTo?: number): Message => ({
  who: 'research',
  at: version,
  to: ['owner'],
  quote: null,
  text: `Reply ${version}`,
  reply: { block: 'research_words', version, at: 10 + version },
  of: { block: 'research_words', version },
  ...(repliesTo === undefined ? {} : { repliesTo: { block: 'research_words', version: repliesTo } }),
});
const ofThem = (messages: Message[]) => messages.map((m) => m.text);

describe('where each reply stands among the messages', () => {
  // Fails where a reply stays by the time it was written, so that the words said while its round ran come between it and
  // the words it answers.
  it('puts a reply under the words it answers, before words said after its run began', () => {
    expect(ofThem(inThreads([owner(1), owner(2), reply(3, 1)]))).toEqual(['Words 1', 'Reply 3', 'Words 2']);
  });

  it('puts the replies to the same words under them in the order they were written, and leaves the rest where they are', () => {
    expect(ofThem(inThreads([owner(1), owner(2), reply(3, 1), reply(4, 1), reply(5, 2), reply(6)]))).toEqual([
      'Words 1',
      'Reply 3',
      'Reply 4',
      'Words 2',
      'Reply 5',
      'Reply 6',
    ]);
  });

  // Fails where a reply whose words are not among the messages, as on a page not read yet, is lost or moved to the end.
  it('leaves a reply where it stands where the words it answers are not among the messages', () => {
    expect(ofThem(inThreads([owner(4), reply(5, 2), reply(6, 4)]))).toEqual(['Words 4', 'Reply 6', 'Reply 5']);
    expect(ofThem(inThreads([reply(5, 2), owner(4)]))).toEqual(['Reply 5', 'Words 4']);
  });

  it('gives back every message once, whatever the replies say', () => {
    const messages = [owner(1), reply(2, 1), owner(3), reply(4, 3), reply(5, 3), reply(6, 7)];
    expect(inThreads(messages)).toHaveLength(messages.length);
    expect(new Set(inThreads(messages).map((m) => m.text)).size).toBe(messages.length);
  });
});

describe('why the owner\'s words have not been taken', () => {
  const paused: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'> = {
    state: 'notStarted',
    now: { kind: 'paused', at: 'research', by: 'owner', ran: false, why: null },
    cells: [],
    waits: [],
  };

  // Fails where the note leaves the work's state out, so the owner sees a clock and not why the cell has not run.
  it("says which cell takes them and what the work does now, as the work's state says it", () => {
    expect(heldWords(paused, 'research', 'Research')).toBe(
      'Not taken yet: Research takes it as it next runs · Not started · research',
    );
  });

  // Fails where words to a cell whose round is under way are said to wait for its next run: the round is given them after
  // its next use of a tool.
  it('says a round under way of the cell takes them after its next use of a tool', () => {
    const now = { kind: 'round', cell: 'research', run: 3, round: 1, since: 1 } as const;
    expect(heldWords({ ...paused, state: 'running', now }, 'research', 'Research')).toBe(
      'Not taken yet: the round of Research under way takes it after its next use of a tool',
    );
    // A round of another cell under way is the work's state, said as it is.
    expect(heldWords({ ...paused, state: 'running', now }, 'review', 'Review')).toMatch(/^Not taken yet: Review takes it/);
  });

  // Fails where the note of a work that ended says its cell takes the words as it next runs, which no cell does again.
  it('says that a work which ended ran no cell on them', () => {
    for (const now of [{ kind: 'merged', time: 1 }, { kind: 'cancelled', time: 1 }] as const) {
      expect(heldWords({ ...paused, state: now.kind, now }, 'research', 'Research')).toBe(
        'Not taken: the work ended before Research ran on it',
      );
    }
  });

  it("is told of the owner's latest words to each cell that it has not taken, and of no earlier one", () => {
    const messages = [owner(1, { taken: false }), owner(2, { taken: false }), reply(3, 1), owner(4, { to: ['review'], taken: false }), owner(5, { taken: true })];
    expect([...latestNotTaken(messages)]).toEqual([
      ['research', 1],
      ['review', 3],
    ]);
    expect([...latestNotTaken([owner(1), reply(2, 1)])]).toEqual([]);
  });
});
