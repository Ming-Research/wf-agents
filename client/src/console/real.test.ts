import { describe, expect, it, vi } from 'vitest';

import type { Block as FlowBlock, Flow } from '../api';
import { outlineOf } from '../testing';
import type { Region, Step, Version, VersionPage, Wait, WorkPage } from '../works-api';
import { FLOW, fixtureItems } from './fixtures';
import { readBody, readRulings } from './real';

/// The words of a cell's own, which the engine's source of the owner's words writes and the cell writes too, in the
/// texts of their file.
const wordsOf = (cell: string): FlowBlock => ({
  name: `${cell}_words`,
  values: null,
  default: null,
  what: null,
  writtenBy: { cells: [cell], people: false, note: false, outside: 'words' },
  readBy: { cells: [cell], conditions: [], tests: [], shown: false },
  writes: [
    [
      'owner',
      [
        { piece: 'text', text: 'The owner:\n\n' },
        { piece: 'slot', name: 'words' },
      ],
    ],
    [
      'reply',
      [
        { piece: 'text', text: 'An agent:\n\n' },
        { piece: 'slot', name: 'reply' },
      ],
    ],
  ],
});

/// The made-up flow with words of their own of the research and of the implementation, which each writes and watches.
const SPOKEN: Flow = {
  ...FLOW,
  cells: FLOW.cells.map((c) =>
    c.id === 'implement' || c.id === 'research' ? { ...c, outputs: [...c.outputs, `${c.id}_words`] } : c,
  ),
  blocks: [...FLOW.blocks, wordsOf('research'), wordsOf('implement')],
};

/// A version written at this place, the one of this number among its block's versions, which its content is read by.
const version = (
  at: number,
  number: number,
  by: Version['by'],
  chars: number,
  saidTo: string | null = null,
  said: { reply?: boolean; read?: boolean; taken?: boolean } = {},
  engine: { empty?: boolean; value?: string } = {},
): Version => ({
  at,
  number,
  time: at * 1000,
  by,
  meaning: number,
  value: engine.value ?? null,
  saidTo,
  chars,
  // What the engine says of whether it holds nothing: by default, no content and no value.
  empty: engine.empty ?? (chars === 0 && engine.value === undefined),
  // What the engine says of the version as a reply and as read: a run's version in a words block is a reply unless told.
  reply: said.reply ?? by.kind === 'run',
  read: said.read ?? false,
  // What the engine says of whether the cell the words are said to was told them.
  taken: said.taken ?? false,
});

describe("the item's body, read from the data the flow's card names", () => {
  it('is a section for each datum the card names, in its order and by its name, with its current version, whatever the flow is called', async () => {
    const item = fixtureItems().items[0];
    const plain = (name: string): FlowBlock => ({
      name,
      values: null,
      default: null,
      what: null,
      writtenBy: { cells: ['research'], people: false, note: false, outside: null },
      readBy: { cells: [], conditions: [], tests: [], shown: true },
    });
    // The card names `how` before `why`, and a datum nothing has written yet; `background` and `plan_owner` stand in
    // the flow and are on no card.
    const flow: Flow = {
      ...FLOW,
      name: 'any',
      card: ['how', 'why', 'later'],
      blocks: [...FLOW.blocks, plain('why'), plain('how'), plain('later'), plain('background'), plain('plan_owner')],
    };
    const by = { kind: 'run', run: 1, cell: 'research' } as const;
    const contents: Record<string, string> = {
      'background/1': 'Not on the card.',
      'why/1': 'Because it was asked.',
      'how/1': 'By hand, first.',
      'how/2': 'By hand.',
      'plan_owner/1': 'Not on the card either.',
    };
    const page: WorkPage = {
      summary: { ...item.work, flow: 'any' },
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(flow),
      flow,
      cells: [],
      blocks: [
        { name: 'background', versions: [version(1, 1, { kind: 'owner' }, 16)] },
        { name: 'why', versions: [version(2, 1, by, 21)] },
        { name: 'how', versions: [version(3, 1, by, 15), version(4, 2, by, 8)] },
        { name: 'plan_owner', versions: [version(5, 1, by, 23)] },
      ],
      steps: [],
    };
    const load = (_: number, block: string, number: number): Promise<VersionPage> =>
      Promise.resolve({ block, number, content: contents[`${block}/${number}`] ?? '' });
    const body = await readBody(page, load);
    expect(body.sections).toEqual([
      { title: 'how', parts: [{ kind: 'text', text: 'By hand.' }] },
      { title: 'why', parts: [{ kind: 'text', text: 'Because it was asked.' }] },
      { title: 'later', parts: [] },
    ]);
  });
});

describe("the item's body, where the engine says a latest version holds nothing or something", () => {
  const by = { kind: 'run', run: 1, cell: 'research' } as const;
  const pageOf = (blocks: WorkPage['blocks']): WorkPage => {
    const item = fixtureItems().items[0];
    const flow: Flow = { ...FLOW, card: ['how', 'why'] };
    return {
      summary: item.work,
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(flow),
      flow,
      cells: [],
      blocks,
      steps: [],
    };
  };
  const load =
    (contents: Record<string, string>) =>
    (_: number, block: string, number: number): Promise<VersionPage> =>
      Promise.resolve({ block, number, content: contents[`${block}/${number}`] ?? '' });

  it('shows the earlier version where the latest holds only whitespace, as the engine says it holds nothing', async () => {
    const page = pageOf([
      // Whitespace has length, so a count of characters would list it; the engine says it holds nothing.
      { name: 'how', versions: [version(3, 1, by, 12), version(6, 2, by, 3, null, {}, { empty: true })] },
    ]);
    const body = await readBody(page, load({ 'how/1': 'First words.', 'how/2': ' \n ' }));
    expect(body.sections).toEqual([
      { title: 'how', parts: [{ kind: 'text', text: 'First words.' }] },
      { title: 'why', parts: [] },
    ]);
  });

  it('shows no words where the latest holds a value and none, as the engine says it holds something', async () => {
    const page = pageOf([
      // No characters, so a count of them would drop it and show the first version's words under it.
      { name: 'why', versions: [version(4, 1, by, 8), version(7, 2, by, 0, null, {}, { value: 'yes' })] },
    ]);
    const body = await readBody(page, load({ 'why/1': 'Because.' }));
    expect(body.sections).toEqual([
      { title: 'how', parts: [] },
      { title: 'why', parts: [] },
    ]);
  });
});

describe("the item's body, with what is read of each section that is new", () => {
  const by = { kind: 'run', run: 1, cell: 'research' } as const;
  const plain = (name: string): FlowBlock => ({
    name,
    values: null,
    default: null,
    what: null,
    writtenBy: { cells: ['research'], people: false, note: false, outside: null },
    readBy: { cells: [], conditions: [], tests: [], shown: true },
  });
  const flow: Flow = {
    ...FLOW,
    name: 'any',
    card: ['how', 'why'],
    blocks: [...FLOW.blocks, plain('how'), plain('why')],
  };
  const contents: Record<string, string> = {
    'how/1': 'By hand, first.',
    'how/2': 'By hand, then by tool.',
    'how/3': 'By tool.',
    'why/1': 'Because it was asked.',
  };
  const load = (_: number, block: string, number: number): Promise<VersionPage> =>
    Promise.resolve({ block, number, content: contents[`${block}/${number}`] ?? '' });
  const pageWith = (news: Region[]): WorkPage => {
    const item = fixtureItems().items[0];
    return {
      summary: { ...item.work, flow: 'any', news },
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(flow),
      flow,
      cells: [],
      blocks: [
        { name: 'how', versions: [version(3, 1, by, 15), version(6, 2, by, 22), version(9, 3, by, 8)] },
        { name: 'why', versions: [version(4, 1, by, 21)] },
      ],
      steps: [],
    };
  };
  const waits: Wait[] = [
    {
      key: 'write-how',
      why: 'The work requires an approach.',
      ends: { kind: 'write', block: 'how', value: null },
    },
  ];

  it('shares a version across concurrent and later reads from one source', async () => {
    const page = pageWith([]);
    const source = vi.fn(load);

    const [body, rulings] = await Promise.all([readBody(page, source), readRulings(page, waits, source)]);
    expect(body.sections[0].parts).toEqual([{ kind: 'text', text: 'By tool.' }]);
    expect(rulings[0].text).toBe('By tool.');
    expect((await readRulings(page, waits, source))[0].text).toBe('By tool.');
    expect(source).toHaveBeenCalledWith(page.summary.number, 'how', 3);
    expect(source).toHaveBeenCalledWith(page.summary.number, 'why', 1);
    expect(source).toHaveBeenCalledTimes(2);
  });

  it("retries a failed read without replacing another source's text", async () => {
    const page = pageWith([]);
    const first = vi.fn(load);
    const second = vi
      .fn(load)
      .mockRejectedValueOnce(new Error('Read failed.'))
      .mockResolvedValueOnce({ block: 'how', number: 3, content: 'By hand.' });

    expect((await readRulings(page, waits, first))[0].text).toBe('By tool.');
    await expect(readRulings(page, waits, second)).rejects.toThrow('Read failed.');
    expect((await readRulings(page, waits, second))[0].text).toBe('By hand.');
    expect((await readRulings(page, waits, second))[0].text).toBe('By hand.');
    expect((await readRulings(page, waits, first))[0].text).toBe('By tool.');
    expect(first).toHaveBeenCalledTimes(1);
    expect(second).toHaveBeenCalledTimes(2);
  });

  it('keeps concurrent version reads separate when one source fails', async () => {
    const page = pageWith([]);
    const failure = new Error('Read failed.');
    let finishReads!: () => void;
    const pending = new Promise<void>((resolve) => {
      finishReads = resolve;
    });
    const first = vi.fn(load).mockImplementationOnce(async (...args) => {
      await pending;
      return load(...args);
    });
    const second = vi
      .fn(load)
      .mockImplementationOnce(async () => {
        await pending;
        throw failure;
      })
      .mockResolvedValueOnce({ block: 'how', number: 3, content: 'By hand.' });

    const reads = Promise.allSettled([readRulings(page, waits, first), readRulings(page, waits, second)]);
    const callsWhilePending = [first.mock.calls.slice(), second.mock.calls.slice()];
    finishReads();
    const [succeeded, failed] = await reads;

    const versionKey = [page.summary.number, 'how', 3];
    expect(callsWhilePending).toEqual([[versionKey], [versionKey]]);
    expect(succeeded).toMatchObject({ status: 'fulfilled', value: [{ text: 'By tool.' }] });
    expect(failed).toEqual({ status: 'rejected', reason: failure });
    expect((await readRulings(page, waits, second))[0].text).toBe('By hand.');
    expect((await readRulings(page, waits, first))[0].text).toBe('By tool.');
    expect(first).toHaveBeenCalledTimes(1);
    expect(second).toHaveBeenCalledTimes(2);
  });

  it("gives a section that is new the text of the version the engine says is read, and no other section", async () => {
    // The version at 6, the second of `how`, is the one read, and the third came after.
    const body = await readBody(pageWith([{ kind: 'section', block: 'how', read: 6 }]), load);
    expect(body.sections).toEqual([
      { title: 'how', parts: [{ kind: 'text', text: 'By tool.' }], before: 'By hand, then by tool.' },
      { title: 'why', parts: [{ kind: 'text', text: 'Because it was asked.' }] },
    ]);
  });

  it('reads the same earlier version separately from each source', async () => {
    const page = pageWith([{ kind: 'section', block: 'how', read: 6 }]);
    const otherLoad = async (work: number, block: string, number: number): Promise<VersionPage> => {
      if (block === 'how' && number === 2) return { block, number, content: 'By tool from the start.' };
      return load(work, block, number);
    };

    expect((await readBody(page, load)).sections[0].before).toBe('By hand, then by tool.');
    expect((await readBody(page, otherLoad)).sections[0].before).toBe('By tool from the start.');
  });

  it('gives none where the section is new whole, is not new, or where the engine says nothing of what is read', async () => {
    for (const news of [[{ kind: 'section', block: 'how', read: null } as const], [], undefined]) {
      const page = pageWith(news ?? []);
      if (news === undefined) delete page.summary.news;
      const body = await readBody(page, load);
      expect(body.sections.map((s) => 'before' in s)).toEqual([false, false]);
    }
  });

  it('refuses a version the engine says is read that the work does not have', async () => {
    await expect(readBody(pageWith([{ kind: 'section', block: 'how', read: 7 }]), load)).rejects.toThrow(
      'how has no version at place 7',
    );
  });
});

describe("the messages of a work, read from each cell's own words", () => {
  it("are the owner's versions, each to the cell whose words they are, and the cells' answers, with the words alone", async () => {
    const item = fixtureItems().items[0];
    const contents: Record<string, string> = {
      'implement_words/1': 'The owner:\n\n> Greet them.\n\nBy the first name.',
      'implement_words/2': 'An agent:\n\nDone.',
    };
    const page: WorkPage = {
      summary: item.work,
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(SPOKEN),
      flow: SPOKEN,
      cells: [],
      blocks: [
        {
          name: 'implement_words',
          versions: [version(5, 1, { kind: 'owner' }, 60), version(9, 2, { kind: 'run', run: 3, cell: 'implement' }, 30)],
        },
      ],
      steps: [],
    };
    const load = (_: number, block: string, number: number): Promise<VersionPage> =>
      Promise.resolve({ block, number, content: contents[`${block}/${number}`] ?? '' });
    const body = await readBody(page, load);
    expect(body.messages).toEqual([
      {
        who: 'owner',
        at: 5000,
        to: ['implement'],
        quote: 'Greet them.',
        text: 'By the first name.',
        taken: false,
        of: { block: 'implement_words', version: 1 },
      },
      {
        who: 'implement',
        at: 9000,
        to: ['owner'],
        quote: null,
        text: 'Done.',
        reply: { block: 'implement_words', version: 2, at: 9 },
        of: { block: 'implement_words', version: 2 },
      },
    ]);
    // A work that ended is given no flow: its card and its talk are read from its outline alone, as a work going on's.
    const ended = await readBody({ ...page, flow: null }, load);
    expect(ended).toEqual(body);
  });

  it("say of the owner's words whether the engine says their cell was told them, whatever the basis of its runs", async () => {
    const item = fixtureItems().items[0];
    // A run that began with the first version only: the second was put into its round, which its basis does not say.
    const ran = (run: number, version: number): Step =>
      ({
        kind: 'run',
        run,
        cell: 'implement',
        at: run,
        time: run * 1000,
        because: [],
        basis: [{ block: 'implement_words', version }],
        rounds: [],
        halts: [],
        end: null,
        spent: {
          usdMicros: 0,
          inputTokens: 0,
          cacheWrittenTokens: 0,
          unsplitTokens: 0,
          cachedTokens: 0,
          outputTokens: 0,
          workingMs: 0,
          rounds: 0,
        },
      }) as Step;
    const page = (taken: [boolean, boolean, boolean]): WorkPage => ({
      summary: item.work,
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(SPOKEN),
      flow: SPOKEN,
      cells: [],
      blocks: [
        {
          name: 'implement_words',
          versions: [
            version(5, 1, { kind: 'owner' }, 25, null, { taken: taken[0] }),
            version(8, 2, { kind: 'owner' }, 25, null, { taken: taken[1] }),
            version(11, 3, { kind: 'owner' }, 25, null, { taken: taken[2] }),
          ],
        },
      ],
      steps: [ran(6, 1)],
    });
    const load = (_: number, block: string, number: number): Promise<VersionPage> =>
      Promise.resolve({ block, number, content: `The owner:\n\nSaid ${number}.` });
    // The second version was put into the round of the run, so the engine says it taken though the run's basis is the
    // first; the third was told to no run.
    expect((await readBody(page([true, true, false]), load)).messages.map((m) => [m.text, m.taken])).toEqual([
      ['Said 1.', true],
      ['Said 2.', true],
      ['Said 3.', false],
    ]);
    // The page keeps no reading of the basis of its own: with none taken by the engine's word, none is shown taken.
    expect((await readBody(page([false, false, false]), load)).messages.map((m) => m.taken)).toEqual([
      false,
      false,
      false,
    ]);
  });

  it('leave out a cell reply the engine says holds nothing, though it has length', async () => {
    const item = fixtureItems().items[0];
    const run = { kind: 'run', run: 3, cell: 'implement' } as const;
    const page: WorkPage = {
      summary: item.work,
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(SPOKEN),
      flow: SPOKEN,
      cells: [],
      blocks: [
        {
          name: 'implement_words',
          versions: [
            version(5, 1, { kind: 'owner' }, 25),
            version(8, 2, run, 17),
            version(11, 3, run, 3, null, {}, { empty: true }),
          ],
        },
      ],
      steps: [],
    };
    const load = (_: number, block: string, number: number): Promise<VersionPage> =>
      Promise.resolve({
        block,
        number,
        content: ['', 'The owner:\n\nOne table.', 'An agent:\n\nDone.', ' \n '][number],
      });
    const body = await readBody(page, load);
    expect(body.messages.map((m) => [m.who, m.text])).toEqual([
      ['owner', 'One table.'],
      ['implement', 'Done.'],
    ]);
  });

  it("read each of the owner's versions as to the cell whose words they are, which its words do not name", async () => {
    const item = fixtureItems().items[0];
    const page: WorkPage = {
      summary: item.work,
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(SPOKEN),
      flow: SPOKEN,
      cells: [],
      blocks: [
        { name: 'implement_words', versions: [version(12, 1, { kind: 'owner' }, 25)] },
        { name: 'research_words', versions: [version(14, 1, { kind: 'owner' }, 25)] },
      ],
      steps: [],
    };
    const load = (_: number, block: string, number: number): Promise<VersionPage> =>
      Promise.resolve({ block, number, content: 'The owner:\n\nOne table.' });
    const body = await readBody(page, load);
    expect(body.messages).toEqual([
      {
        who: 'owner',
        at: 12000,
        to: ['implement'],
        quote: null,
        text: 'One table.',
        taken: false,
        of: { block: 'implement_words', version: 1 },
      },
      {
        who: 'owner',
        at: 14000,
        to: ['research'],
        quote: null,
        text: 'One table.',
        taken: false,
        of: { block: 'research_words', version: 1 },
      },
    ]);
  });
});

describe('the replies and the sections of a work, read as the engine says them', () => {
  const run = { kind: 'run', run: 3, cell: 'implement' } as const;
  const pageOf = (blocks: WorkPage['blocks'], card: string[]): WorkPage => {
    const item = fixtureItems().items[0];
    const flow: Flow = { ...SPOKEN, card };
    return {
      summary: item.work,
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(flow),
      flow,
      cells: [],
      blocks,
      steps: [],
    };
  };
  const loading =
    (contents: Record<string, string>) =>
    (_: number, block: string, number: number): Promise<VersionPage> =>
      Promise.resolve({ block, number, content: contents[`${block}/${number}`] ?? '' });

  it("draws a cell's words as a reply only where the engine counts it one, named by its block, number and place", async () => {
    const page = pageOf(
      [
        {
          name: 'implement_words',
          versions: [
            // Written before the owner spoke: no reply, and left out.
            version(2, 1, run, 20, null, { reply: false }),
            version(5, 2, { kind: 'owner' }, 40),
            version(9, 3, run, 30, null, { read: true }),
            version(12, 4, run, 30),
          ],
        },
      ],
      [],
    );
    const body = await readBody(
      page,
      loading({
        'implement_words/1': 'An agent:\n\nBefore.',
        'implement_words/2': 'The owner:\n\nHello.',
        'implement_words/3': 'An agent:\n\nOne.',
        'implement_words/4': 'An agent:\n\nTwo.',
      }),
    );
    expect(body.messages.map((m) => [m.who, m.text, m.reply])).toEqual([
      ['owner', 'Hello.', undefined],
      ['implement', 'One.', { block: 'implement_words', version: 3, at: 9 }],
      ['implement', 'Two.', { block: 'implement_words', version: 4, at: 12 }],
    ]);
  });

  it("draws each section as its latest version whole, read or not: what is new in it is the engine's word", async () => {
    const by = { kind: 'run', run: 1, cell: 'research' } as const;
    const contents = {
      'how/1': 'First.\n\nSecond.',
      'how/2': 'First.\n\nSecond, as it is now.\n\nThird.',
      'why/1': 'Because.',
    };
    const page = pageOf(
      [
        { name: 'how', versions: [version(3, 1, by, 16, null, { read: true }), version(6, 2, by, 40)] },
        { name: 'why', versions: [version(4, 1, by, 8)] },
      ],
      ['how', 'why'],
    );
    const body = await readBody(page, loading(contents));
    expect(body.sections).toEqual([
      { title: 'how', parts: [{ kind: 'text', text: 'First.\n\nSecond, as it is now.\n\nThird.' }] },
      { title: 'why', parts: [{ kind: 'text', text: 'Because.' }] },
    ]);
  });
});

describe('what the owner may rule of a precondition the work waits for', () => {
  it("is each block the engine's list says the owner may write, with what its latest version says, and no other", async () => {
    const item = fixtureItems().items[0];
    const people = (name: string, values: string[] | null): FlowBlock => ({
      name,
      values,
      default: null,
      what: null,
      writtenBy: { cells: ['research'], people: true, note: false, outside: null },
      readBy: { cells: [], conditions: [], tests: ['changes'], shown: false },
    });
    const words = 'The plan changes the design tree';
    const flow: Flow = {
      ...FLOW,
      tests: [{ name: 'changes', words, file: 'tests/changes.toml', kind: 'anyContent', reads: ['edits', 'more'], is: null }],
      blocks: [...FLOW.blocks, people('edits', null), people('more', ['yes', 'no'])],
    };
    const by = { kind: 'run', run: 1, cell: 'research' } as const;
    // The engine found which blocks keep the test from holding, by what it recorded of each: only `edits`, which holds
    // nothing but whitespace; `more`, a choice with no words beside it, holds its value.
    const why = 'research requires test = changes, which edits keeps from holding.';
    const waits: Wait[] = [{ key: 'write-edits', why, ends: { kind: 'write', block: 'edits', value: null } }];
    const page: WorkPage = {
      summary: {
        ...item.work,
        now: { kind: 'waits', at: 'research', on: [{ kind: 'precondition', test: 'changes', words, by: [{ kind: 'owner' }] }] },
        waits,
      },
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(flow),
      flow,
      cells: [],
      blocks: [
        { name: 'edits', versions: [{ ...version(4, 1, by, 3), empty: true }] },
        { name: 'more', versions: [{ ...version(5, 1, by, 0), value: 'yes', empty: false }] },
      ],
      steps: [],
    };
    const read: string[] = [];
    const load = (_: number, block: string, number: number): Promise<VersionPage> => {
      read.push(`${block}/${number}`);
      return Promise.resolve({ block, number, content: ' \n ' });
    };
    // `edits` has length but the engine says it holds nothing, so it is not read and says nothing.
    expect(await readRulings(page, waits, load)).toEqual([
      { key: 'write-edits', why, block: 'edits', at: 4, values: [], now: null, holding: null, text: '' },
    ]);
    expect(read).toEqual([]);
  });

  it('reads the latest version of a block the engine says holds something, though it has no characters', async () => {
    const item = fixtureItems().items[0];
    const flow: Flow = {
      ...FLOW,
      blocks: [
        ...FLOW.blocks,
        {
          name: 'verdict',
          values: ['yes', 'no'],
          default: null,
          what: null,
          writtenBy: { cells: ['research'], people: true, note: false, outside: null },
          readBy: { cells: [], conditions: [], tests: [], shown: false },
        },
      ],
    };
    const by = { kind: 'run', run: 1, cell: 'research' } as const;
    const why = 'research requires a verdict.';
    const waits: Wait[] = [{ key: 'write-verdict', why, ends: { kind: 'write', block: 'verdict', value: null } }];
    const page: WorkPage = {
      summary: { ...item.work, waits },
      title: item.title,
      level: item.level,
      project: item.project,
      record: 1,
      dependencies: { on: [], by: [] },
      outline: outlineOf(flow),
      flow,
      cells: [],
      blocks: [{ name: 'verdict', versions: [version(5, 1, by, 0, null, {}, { value: 'yes' })] }],
      steps: [],
    };
    const read: [number, string, number][] = [];
    const load = (work: number, block: string, number: number): Promise<VersionPage> => {
      read.push([work, block, number]);
      return Promise.resolve({ block, number, content: '' });
    };
    expect(await readRulings(page, waits, load)).toEqual([
      { key: 'write-verdict', why, block: 'verdict', at: 5, values: ['yes', 'no'], now: 'yes', holding: null, text: '' },
    ]);
    expect(read).toEqual([[page.summary.number, 'verdict', 1]]);
  });
});
