// @vitest-environment happy-dom
// The made-up items' talks with the architect, which the owner looks at on the console's test page: the made-up source
// serves each item's talk and takes what the owner says in it as the engine does, so that sending works there and
// follows the item, and a new message of the architect is counted as new and not as a wait.
import { describe, expect, it } from 'vitest';

import type { Item } from '../works-api';
import { areasNewCount, waitingCount } from '../works/waiting';
import { fixtureSource } from './fixtures';

/// The made-up source of every state a work can stand in, with the talks, and its items as it gives them.
async function stated() {
  const source = fixtureSource(Date.now(), 1, true);
  const items = await source.items.loadItems();
  const titled = (title: string) => items.items.find((i) => i.title === title) as Item;
  return { source, items, titled };
}

describe("the made-up items' talks with the architect", () => {
  it('give an item where the architect answered the owner and its answer is new, counted as new and not as a wait', async () => {
    const { source, titled } = await stated();
    const item = titled('架构师回答了你的问题');
    expect([item.work.followed, item.work.news]).toEqual([true, [{ kind: 'talk', n: 2 }]]);
    expect(areasNewCount([item.work])).toBe(1);
    expect(waitingCount([item.work])).toBe(0);
    const talk = await source.loadTalk(item.number);
    expect(talk.messages.map((m) => [m.n, m.from, m.after, m.answered])).toEqual([
      [1, 'owner', 0, true],
      [2, 'architect', 1, false],
    ]);
  });

  it("give an item where the owner's last words wait for the architect's answer, with nothing new, and items with no talk", async () => {
    const { source, titled } = await stated();
    const item = titled('你的话架构师还没回答');
    expect([item.work.followed, item.work.news]).toEqual([true, []]);
    const talk = await source.loadTalk(item.number);
    expect(talk.messages.map((m) => [m.n, m.from, m.answered])).toEqual([
      [1, 'architect', true],
      [2, 'owner', false],
    ]);
    expect((await source.loadTalk(titled('还没开始').number)).messages).toEqual([]);
    await expect(source.loadTalk(99_999)).rejects.toThrow('There is no item #99999.');
  });

  it('take what the owner says as the engine does: kept with its number, following the item from there on, the next read giving it', async () => {
    const { source, titled } = await stated();
    const item = titled('还没开始');
    expect(item.work.followed).not.toBe(true);
    expect(await source.sayInTalk(item.number, { from: 'owner', after: 0, text: 'Start it after the base.' })).toEqual({
      n: 1,
    });
    const read = (await source.items.loadItems()).items.find((i) => i.number === item.number) as Item;
    expect([read.work.followed, read.work.news]).toEqual([true, []]);
    expect((read.work.seen ?? 0) > (item.work.seen ?? 0)).toBe(true);
    expect((await source.loadTalk(item.number)).messages.map((m) => [m.n, m.from, m.text, m.answered])).toEqual([
      [1, 'owner', 'Start it after the base.', false],
    ]);
    // What says nothing, and what says it read more than the talk holds, are refused, as the engine refuses them.
    await expect(source.sayInTalk(item.number, { from: 'owner', after: 0, text: '  ' })).rejects.toThrow(
      'A message says something: give it words.',
    );
    await expect(source.sayInTalk(item.number, { from: 'owner', after: 5, text: 'More' })).rejects.toThrow(
      `The message says it read up to message 5, and the talk of item #${item.number} holds 1.`,
    );
  });
});
