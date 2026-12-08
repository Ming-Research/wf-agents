// A made-up architect of a project, for the tests of the item window: the project's root item, on a flow whose card is
// the real architect flow's (`@did`, `@talk`, the policy, its draft, P1's questions and words, the notes),
// with the runs of its work, each of the architect's cells once: one that learned the project, one that drafted the
// policy, the engine's adopting it, one that kept the items and asked for a batch of acts, and one under way; P1's
// question on the draft, answered, or asked again on a new draft and waiting; the owner's words to P1 and P1's reply;
// and an item of the project the architect let on in that batch, whose record of changes says so; and the root's work
// as it stands idle once K1's last run has ended. The contents of the versions and the engine's answer to the batch are
// kept here, as the interface would give them, and the pages of a block's versions, of a cell's words and of what the
// work did worked out of them (`pagesOf`), what it did as the engine would give it of these runs (`architectDid`).

import type {
  Actor,
  BlockPage,
  CellNow,
  DidAsked,
  DidBlock,
  DidPart,
  HaltRow,
  Item,
  Now,
  Outline,
  Question,
  Round,
  Run,
  Spent,
  Step,
  Summary,
  Version,
  Wait,
  WorkPage,
  Writer,
} from '../works-api';
import { type Recorded, recordPartOf } from '../works/record';
import type { CardShown, Watch } from '../api';
import { stateKeyOf } from '../testing';
import { runPageOf, versionsPartOf, wordsPartOf } from '../works/pages';
import type { Source } from '../works/source';

const MINUTE = 60_000;

/// The number of the project's root item, and of its work.
export const ROOT = 90;
/// The number of the item the architect let on, and of its work.
export const LET_ON = 43;
/// The item the architect's batch paused, and the item it added under.
export const PAUSED = 44;
export const UNDER = 40;

/// The card of the architect's flow, as the outline of its version gives it: the real flow's, as
/// `flow/architect/flow.toml` writes it, which a test of `card.test.ts` holds it to.
export const ARCHITECT_CARD: CardShown[] = [
  '@did',
  '@talk',
  { title: 'Policy', data: ['policy', 'policy_draft', 'p1_questions', 'p1_words'], folded: false },
  { title: 'Notes', data: ['notes'], folded: true },
];

/// What the owner's page says of the architect's blocks in place of the words it says of every block, as the outline of
/// its version gives it: the real flow's, as its block files write it, which a test of `card.test.ts` holds it to.
export const ARCHITECT_PAGE: Record<string, BlockPage> = {
  notes: { written: { words: 'Wrote its notes', big: false } },
  policy: {
    written: { words: 'Put the new policy in force', big: false },
    version: 'In force since {age}, when you followed it',
    earlier: 'Earlier policies ({n})',
    box: 'What to change in the policy',
  },
  policy_change: { written: { words: 'Asked for a change of the policy', big: false } },
  policy_draft: {
    written: { words: 'Proposed a new policy', big: true },
    version: 'A new draft waits for you · {age}',
    box: 'What to change in the draft',
  },
};

/// The line the engine's act `adopt` writes after the draft it makes the policy (`flow/agents/acts/adopt.toml`), so
/// that the made-up policy is never the draft itself, as the engine's never is.
const adopted = (draft: string, version: number): string =>
  `${draft}\n\nThis follows the owner's answer to the question \`follow\`, version ${version}: option 1, Follow.`;

/// What the architect's batch was given, as its call was asked for.
export const BATCH = JSON.stringify({
  why: `#41 merged, so #${LET_ON} can start, and #${PAUSED} waits for it.`,
  acts: [
    { resume: `#${LET_ON}` },
    { pause: `#${PAUSED}`, until: `#${LET_ON} merges.`, waits_for: [`#${LET_ON}`] },
    { add: 'Show the policy on the page', as: 'a', level: '2', flow: 'engineer', under: [`#${UNDER}`] },
  ],
});

/// The engine's answer to the batch, as the call's result.
export const BATCH_ANSWER = 'Every act was made.\n`a` is #45.';

/// What the owner said to P1 about the draft, and P1's reply, as the window draws them.
export const OWNER_TO_P1 = 'Say why the tree can wait.';
export const P1_REPLIED = 'The console is what the owner uses each day; the tree is not yet.';

/// The draft P1 wrote anew, on which its question waits.
export const NEW_DRAFT = 'Finish the console first.\n\nThe tree can wait.\n\nThe flow chart comes next.';

/// The contents of the versions of the root's work, by block and number; P1's words as the engine writes them, by the
/// texts of the datum's file (`flow/data/of_a_cell/words.toml`).
export const CONTENTS: Record<string, string> = {
  'notes/1': 'Look again at #44 once #43 merges.',
  'policy_draft/1': 'Finish the console first.',
  'policy_draft/2': 'Finish the console first.\n\nThe tree can wait.',
  'policy_draft/3': NEW_DRAFT,
  'policy/1': adopted('Finish the console first.', 1),
  'policy/2': adopted('Finish the console first.\n\nThe tree can wait.', 3),
  'p1_words/1': `The owner:\n\n${OWNER_TO_P1}`,
  'p1_words/2': `An agent:\n\n${P1_REPLIED}`,
};

/// The pages of a block's versions, of a cell's words, of one run of this work's page and of what the work did, as the
/// engine would give them, with the contents kept here or those given, each by its block and number as `CONTENTS` keeps
/// them, and the runs that did something given (`did`), by default what the architect's runs of the page did
/// (`architectDid`).
export function pagesOf(
  page: WorkPage,
  contents: Record<string, string> = CONTENTS,
  did?: DidBlock[],
): {
  loadVersions: NonNullable<Source['loadVersions']>;
  loadWords: NonNullable<Source['loadWords']>;
  loadRun: NonNullable<Source['loadRun']>;
  loadDid: NonNullable<Source['loadDid']>;
} {
  // default: a block the page does not hold has no version.
  const versions = (block: string) => page.blocks.find((b) => b.name === block)?.versions ?? [];
  return {
    loadVersions: (_work, block, before, count) => Promise.resolve(versionsPartOf(versions(block), before, count)),
    loadWords: (_work, block, asked) =>
      // default: a version the fixtures keep no content of holds nothing.
      Promise.resolve(wordsPartOf(versions(block), (n) => contents[`${block}/${n}`] ?? '', asked)),
    loadRun: (_work, run) => Promise.resolve(runPageOf(page, run)),
    loadDid: (_work, asked) => {
      // default: with no runs given, what the architect's runs of the page did, read only where the card names the part.
      const runs = did ?? architectDid(page);
      return Promise.resolve(didPartOf(runs, asked, readAt(page, runs)));
    },
  };
}

/// When the owner last read the item, as the engine says it with a page of what the work did: where they follow it and
/// some run is not new, the time of the newest run they read; else none.
const readAt = (page: WorkPage, did: DidBlock[]): number | null => {
  const read = did.filter((b) => !b.new).sort((a, b) => b.at - a.at)[0];
  return page.summary.followed === true && read !== undefined && did.some((b) => b.new) ? read.time : null;
};

/// The page of what a work did asked for of these runs that did something, as the engine gives it (`did::bounds`): the
/// first page back to the oldest new run, at most a hundred, and three read before them; or the latest `count`, ten
/// where none is given, before the place `before`, or at `since` and after; newest first.
export function didPartOf(all: readonly DidBlock[], asked: DidAsked = {}, read: number | null = null): DidPart {
  const list = [...all].sort((a, b) => a.at - b.at);
  const firstNew = list.findIndex((b) => b.new);
  const newFrom = firstNew < 0 ? list.length : firstNew;
  // default: a page asked for with no count holds ten runs, as the engine's does.
  const count = asked.count ?? 10;
  const below = (place: number) => list.filter((b) => b.at < place).length;
  let from = 0;
  let to = list.length;
  if (asked.before !== undefined) {
    to = below(asked.before);
    from = Math.max(0, to - count);
  } else if (asked.since !== undefined) {
    from = Math.max(below(asked.since), list.length - count);
  } else {
    const first = Math.max(newFrom, list.length - 100);
    from = first === newFrom ? Math.max(0, first - 3) : first;
  }
  return { blocks: list.slice(from, to).reverse(), fresh: list.length - newFrom, read, earlier: from };
}

/// What the architect's runs of its made-up work's page did, as the engine gives it, oldest first: L1 wrote its notes;
/// P1, woken by a change of the policy asked for, wrote the draft and its question; P2 made the draft the policy; and
/// K1, woken by what happened, asked for the batch the engine made. K1's run under way has done nothing yet. A run is
/// new where its latest doing stands after `newAfter`.
export function architectDid(page: WorkPage, newAfter: number | null = null): DidBlock[] {
  const run = (n: number) => {
    const step = page.steps.find((s) => s.kind === 'run' && s.run === n);
    if (step?.kind !== 'run') throw new Error(`the made-up page has no run ${n}`);
    return step;
  };
  const words = (block: string, version: number) => {
    const written = ARCHITECT_PAGE[block]?.written;
    // default: a block whose file gives no words for its write is said by its name, and is no big thing.
    return { block, version, words: written?.words ?? null, big: written?.big ?? false };
  };
  const cut = (text: string) => ({ text, cut: false });
  const block = (n: number, at: number, time: number, rest: Partial<DidBlock>): DidBlock => ({
    at,
    run: n,
    cell: run(n).cell,
    began: run(n).time,
    time,
    open: run(n).end === null,
    new: newAfter !== null && at > newAfter,
    woke: [],
    wokeMore: 0,
    batches: [],
    batchesMore: 0,
    wrote: [],
    ...rest,
  });
  const ended = (n: number) => {
    const end = run(n).end;
    if (end === null) throw new Error(`run ${n} has not ended`);
    return end;
  };
  const batch = JSON.parse(BATCH) as { why: string };
  return [
    block(1, ended(1).at, ended(1).time, { wrote: [words('notes', 1)] }),
    block(2, ended(2).at, ended(2).time, {
      woke: [{ block: 'policy_change', version: 1, said: { kind: 'datum', words: words('policy_change', 1).words } }],
      wrote: [words('policy_draft', 1), words('p1_questions', 1)],
    }),
    block(3, ended(3).at, ended(3).time, {
      woke: [{ block: 'policy_draft', version: 1, said: { kind: 'datum', words: words('policy_draft', 1).words } }],
      wrote: [words('policy', 1)],
    }),
    block(7, 81, run(7).halts[0].made, {
      woke: [{ block: 'happened', version: 1, said: { kind: 'entry', text: cut('#41 merged.') } }],
      batches: [
        {
          halt: 9,
          why: cut(batch.why),
          acts: [
            { act: cut('resume'), names: cut(`#${LET_ON}`), item: LET_ON, own: null, sets: [] },
            {
              act: cut('pause'),
              names: cut(`#${PAUSED}`),
              item: PAUSED,
              own: { key: 'until', text: cut(`#${LET_ON} merges.`) },
              sets: [{ key: 'waits_for', items: [LET_ON], more: 0, text: null }],
            },
            {
              act: cut('add'),
              names: cut('Show the policy on the page'),
              item: 45,
              own: null,
              sets: [{ key: 'under', items: [UNDER], more: 0, text: null }],
            },
          ],
          actsMore: 0,
          answer: cut(BATCH_ANSWER),
          made: true,
        },
      ],
    }),
  ];
}

/// `count` runs of K1 that each did something, after those of the architect's made-up page, each a minute after the
/// one before and the last a minute before `now`, at places ten apart from 1000; each new where it stands after
/// `newAfter`. The owner's words in the talk of item 7 woke each, and each asked for a batch that let item 43 on.
export function manyRuns(count: number, now: number, newAfter: number | null = null): DidBlock[] {
  return Array.from({ length: count }, (_, i): DidBlock => {
    const at = 1000 + 10 * i;
    const time = now - (count - i) * MINUTE;
    return {
      at,
      run: 100 + i,
      cell: 'K1',
      began: time - MINUTE / 2,
      time,
      open: false,
      new: newAfter !== null && at > newAfter,
      woke: [{ block: 'talks', version: i + 1, said: { kind: 'talk', item: 7, message: i + 1, text: null } }],
      wokeMore: 0,
      batches: [
        {
          halt: 2000 + i,
          why: { text: `Run ${100 + i} lets #43 on.`, cut: false },
          acts: [
            { act: { text: 'resume', cut: false }, names: { text: '#43', cut: false }, item: 43, own: null, sets: [] },
          ],
          actsMore: 0,
          answer: { text: 'Every act was made.', cut: false },
          made: true,
        },
      ],
      batchesMore: 0,
      wrote: [],
    };
  });
}

/// P1's words of the made-up architect's work drawn with a question waiting, `count` messages long: the owner's words
/// and P1's replies in turn, each a few lines, the first the owner's; with the contents of each version, by its block and
/// number as `CONTENTS` keeps them. The last message was written a minute ago, each before it a minute earlier.
export function longWords(
  page: WorkPage,
  count: number,
  now: number,
): { page: WorkPage; contents: Record<string, string> } {
  const contents: Record<string, string> = { ...CONTENTS };
  const versions = Array.from({ length: count }, (_, i): Version => {
    const number = i + 1;
    const owner = i % 2 === 0;
    const said = `Message ${number}.\n\nA second paragraph, so that each message takes some room on the screen.`;
    contents[`p1_words/${number}`] = owner ? `The owner:\n\n${said}` : `An agent:\n\n${said}`;
    const writer: Writer = owner ? { kind: 'owner' } : { kind: 'run', run: 4, cell: 'P1' };
    return version(number, 1000 + number, now - (count - i) * 60_000, writer, !owner);
  });
  const blocks = page.blocks.map((b) => (b.name === 'p1_words' ? { name: b.name, versions } : b));
  return { page: { ...page, blocks }, contents };
}

const NOTHING: Spent = {
  usdMicros: 0,
  inputTokens: 0,
  cacheWrittenTokens: 0,
  unsplitTokens: 0,
  cachedTokens: 0,
  outputTokens: 0,
  workingMs: 0,
  rounds: 0,
};

const watching = (...blocks: string[]): Watch[] => blocks.map((b) => ({ name: b, blocks: [b], do: null }));

/// The outline of the architect's flow: its cells in the order of the walk, P1's questions and words, its one line,
/// `project_architect`, and its card.
export const ARCHITECT_OUTLINE: Outline = {
  kept: true,
  cells: [
    {
      id: 'S1',
      title: 'Start',
      line: null,
      agent: false,
      given: [],
      watches: watching('start'),
      reads: [],
      words: null,
      questions: null,
    },
    {
      id: 'L1',
      title: 'Learn the project',
      line: 'project_architect',
      agent: true,
      given: [],
      watches: watching('start', 'session'),
      reads: [],
      words: null,
      questions: null,
    },
    {
      id: 'P1',
      title: 'Draft the policy',
      line: 'project_architect',
      agent: true,
      given: [],
      watches: watching('policy_change', 'p1_questions', 'p1_words'),
      reads: [],
      words: {
        block: 'p1_words',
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
      },
      questions: 'p1_questions',
    },
    {
      id: 'P2',
      title: 'The policy takes effect',
      line: null,
      agent: false,
      given: [],
      watches: watching('policy_draft'),
      reads: [],
      words: null,
      questions: null,
    },
    {
      id: 'K1',
      title: 'Keep the items',
      line: 'project_architect',
      agent: true,
      given: [],
      watches: watching('happened', 'talks', 'architects', 'policy'),
      reads: [],
      words: null,
      questions: null,
    },
  ],
  lines: [{ name: 'project_architect', cells: ['L1', 'P1', 'K1'] }],
  groups: [],
  card: ARCHITECT_CARD,
  page: ARCHITECT_PAGE,
};

/// The architect of the project, as the engine keeps it with what it did in the run of this number.
export const architectOf = (run: number): Actor => ({
  Architect: { project: 'wf-agents', work: ROOT, run, call: 9 },
});

/// A version of a block, written by this writer at this place and time; a reply to the owner where `reply`.
const version = (number: number, at: number, time: number, by: Writer, reply = false): Version => ({
  at,
  number,
  time,
  by,
  meaning: number,
  value: null,
  saidTo: null,
  chars: 40,
  empty: false,
  reply,
});

/// A round of a run, began and ended at these times, with what came back.
const round = (number: number, began: number, ended: number | null, back: Round['back']): Round => ({
  number,
  began,
  ended,
  given: number === 1 ? { kind: 'task' } : { kind: 'results', halts: [] },
  back,
  spent: null,
  context: null,
  compactions: 0,
  session: { line: 'project_architect', number: 1 },
  tries: [],
  missed: null,
  estimated: false,
  judged: { cost: null, time: null },
});

/// A run of a cell at this place and time, of these rounds and calls, ended at `ended` with these blocks written, or
/// open where none.
const run = (
  n: number,
  cell: string,
  at: number,
  time: number,
  because: Run['because'],
  rounds: Round[],
  halts: HaltRow[],
  ended: { at: number; time: number; writes: string[] } | null,
): Step => ({
  kind: 'run',
  run: n,
  cell,
  at,
  time,
  because,
  basis: [],
  rounds,
  halts,
  end:
    ended === null
      ? null
      : {
          kind: 'finished',
          at: ended.at,
          time: ended.time,
          writes: ended.writes.map((block) => ({ block, matters: true, value: null, chars: 40 })),
        },
  spent: NOTHING,
});

/// A call of a tool a run made.
const call = (halt: number, name: string, input: string, made: number): HaltRow => ({
  halt,
  what: { kind: 'tool', name, input },
  made,
  done: made + MINUTE,
  chars: 40,
  time: null,
  size: null,
});

/// The root's work's page as it stands at `start`: its runs, its blocks, the owner's words to P1 and its reply, and P1's
/// question on the draft: where `asking`, asked again on a new draft and waiting on the owner; otherwise answered
/// "follow", the draft being the policy.
export function architectPage(start: number, asking = false): { item: Item; page: WorkPage } {
  const t = (minutesAgo: number) => start - minutesAgo * MINUTE;
  const steps: Step[] = [
    run(
      1,
      'L1',
      10,
      t(300),
      [{ kind: 'noRecord' }],
      [
        round(1, t(300), t(299), { kind: 'asked', asks: [{ kind: 'tool', name: 'look', input: '{"items": {}}' }] }),
        round(2, t(298), t(297), {
          kind: 'handedIn',
          blocks: [{ block: 'notes', matters: true, value: null, chars: 40 }],
        }),
      ],
      [call(1, 'look', '{"items": {}}', t(299))],
      { at: 12, time: t(297), writes: ['notes'] },
    ),
    run(2, 'P1', 20, t(280), [{ kind: 'changed', block: 'policy_change', workedFrom: null, behind: false }], [], [], {
      at: 21,
      time: t(279),
      writes: ['policy_draft', 'p1_questions'],
    }),
    run(3, 'P2', 30, t(270), [{ kind: 'changed', block: 'policy_draft', workedFrom: null, behind: false }], [], [], {
      at: 31,
      time: t(270),
      writes: ['policy'],
    }),
    run(
      7,
      'K1',
      80,
      t(60),
      [{ kind: 'changed', block: 'happened', workedFrom: null, behind: false }],
      [
        round(1, t(60), t(59), { kind: 'asked', asks: [{ kind: 'tool', name: 'act', input: BATCH }] }),
        round(2, t(58), t(57), { kind: 'handedIn', blocks: [] }),
      ],
      [call(9, 'act', BATCH, t(59))],
      { at: 85, time: t(57), writes: [] },
    ),
    run(
      8,
      'K1',
      95,
      t(2),
      [{ kind: 'changed', block: 'talks', workedFrom: null, behind: false }],
      [round(1, t(2), null, null)],
      [],
      null,
    ),
  ];
  const by = (n: number, cell: string): Writer => ({ kind: 'run', run: n, cell });
  // P1's question on each draft, asked, then answered by the owner, each a version of P1's questions; where `asking`,
  // asked again on the draft P1 wrote anew.
  const asked = [
    version(1, 21, t(279), by(2, 'P1')),
    version(2, 25, t(275), { kind: 'owner' }),
    version(3, 61, t(100), by(4, 'P1')),
    version(4, 65, t(95), { kind: 'owner' }),
  ];
  const blocks = [
    { name: 'notes', lines: 1, versions: [version(1, 12, t(297), by(1, 'L1'))] },
    {
      name: 'policy_draft',
      versions: [
        version(1, 21, t(279), by(2, 'P1')),
        version(2, 61, t(100), by(4, 'P1')),
        ...(asking ? [version(3, 78, t(65), by(6, 'P1'))] : []),
      ],
    },
    { name: 'p1_questions', versions: asking ? [...asked, version(5, 78, t(65), by(6, 'P1'))] : asked },
    {
      name: 'p1_words',
      versions: [version(1, 55, t(110), { kind: 'owner' }), version(2, 61, t(100), by(4, 'P1'), true)],
    },
    { name: 'policy', versions: [version(1, 31, t(270), by(3, 'P2')), version(2, 71, t(90), by(5, 'P2'))] },
    { name: 'happened', versions: [version(1, 79, t(61), { kind: 'outside' })] },
    { name: 'talks', versions: [version(1, 94, t(3), { kind: 'outside' })] },
  ];
  const question: Question = {
    name: 'follow',
    cell: 'P1',
    version: asking ? 5 : 3,
    engine: false,
    waits: true,
    withdrawn: null,
    ask: 'Is the work to follow this draft of the policy?',
    options: [
      { does: 'follow', follows: 'The draft becomes the policy.' },
      { does: 'do not follow', follows: 'P1 changes the draft as you say.' },
    ],
    recommends: 1,
    answer: asking ? null : { option: 1, at: t(95), why: null, wrote: null },
  };
  const waits: Wait[] = asking
    ? [
        {
          key: 'answer-follow',
          why: 'P1 waits for your answer.',
          ends: { kind: 'answer', question: 'follow', version: 5 },
        },
      ]
    : [];
  const cells: CellNow[] = ['S1', 'L1', 'P1', 'P2', 'K1'].map((cell): CellNow => ({
    cell,
    state: cell === 'K1' ? 'running' : 'done',
    finished: 1,
    record: 1,
    open: cell === 'K1' ? 8 : null,
  }));
  const now: Summary['now'] = { kind: 'round', cell: 'K1', run: 8, round: 1, since: t(2) };
  const summary: Summary = {
    number: ROOT,
    item: ROOT,
    flow: 'architect',
    added: t(400),
    paused: null,
    now,
    state: stateKeyOf({ now, cells, waits }),
    cells,
    waits,
    spent: NOTHING,
    // None of its rounds was sent back, as the engine would count them.
    sentBack: 0,
    last: t(2),
  };
  const item: Item = {
    number: ROOT,
    title: 'Keep the items of wf-agents',
    level: '2',
    project: 'wf-agents',
    added: t(400),
    dependsOn: [UNDER],
    mainDependent: null,
    work: summary,
  };
  const history = { first: { title: 'Keep the items of wf-agents', level: '2', dependsOn: [], by: 'Owner' as const }, changes: [] };
  const page: WorkPage = {
    summary,
    title: item.title,
    level: item.level,
    project: item.project,
    record: recordPartOf({ added: item.added, history }, steps).entries,
    dependencies: { on: [{ item: UNDER, main: true }], by: [] },
    outline: ARCHITECT_OUTLINE,
    flow: null,
    cells: [],
    blocks,
    steps,
    speaking: [
      { to: { kind: 'line', line: 'project_architect' }, cell: 'P1', refused: null },
      { to: { kind: 'cell', cell: 'P1' }, cell: 'P1', refused: null },
    ],
    questions: [question],
  };
  return { item, page };
}

/// An item of the project the architect let on in its batch, after the owner had titled it, with its record as the
/// engine works it out of the item (`recorded`) and its work's steps: its adding by the owner, the owner's title, the
/// architect's dependency with its reason, and the work's letting on by the architect with the batch's reason.
export function letOnItem(base: Item, start: number): { item: Item; recorded: Recorded; steps: Step[] } {
  const t = (minutesAgo: number) => start - minutesAgo * MINUTE;
  const item: Item = { ...base, number: LET_ON, added: t(10 * 60) };
  const recorded: Recorded = {
    added: item.added,
    history: {
      first: { title: 'Draw the tree', level: '2', dependsOn: [], by: 'Owner' },
      changes: [
        { time: t(5 * 60), why: 'A clearer name.', by: 'Owner', what: { kind: 'title', title: 'Draw the tree again' } },
        {
          time: t(2 * 60),
          why: 'It needs the layout of #41.',
          by: architectOf(4),
          what: { kind: 'dependsOn', item: 41 },
        },
      ],
    },
  };
  const steps: Step[] = [
    {
      kind: 'resumed',
      at: 81,
      time: t(59),
      actor: architectOf(7),
      why: `#41 merged, so #${LET_ON} can start, and #${PAUSED} waits for it.`,
    },
    { kind: 'paused', at: 70, time: t(4 * 60), by: 'engine', why: 'The engine stopped.', actor: null },
  ];
  return { item, recorded, steps };
}

/// What the root's work does once K1's last run has ended and nothing new runs K1: it is idle at K1, and a new version
/// of any block K1 watches would run it, each written by its source outside the work, and `policy` by P2.
export const IDLE_AT_K1: Now = {
  kind: 'waits',
  at: 'K1',
  on: [
    { kind: 'new', block: 'happened', by: [{ kind: 'outside', source: 'happened' }] },
    { kind: 'new', block: 'talks', by: [{ kind: 'outside', source: 'talks' }] },
    { kind: 'new', block: 'architects', by: [{ kind: 'outside', source: 'architects' }] },
    { kind: 'new', block: 'policy', by: [{ kind: 'cell', cell: 'P2' }] },
  ],
};

/// The project's root item with its work idle at K1 ([`IDLE_AT_K1`]): K1's run under way at `start` has ended, and no
/// round is under way.
export function idleRoot(start: number): Item {
  const { item } = architectPage(start);
  const cells = item.work.cells.map(
    (c): CellNow => (c.cell === 'K1' ? { ...c, state: 'done', finished: 2, record: 8, open: null } : c),
  );
  const now = IDLE_AT_K1;
  return { ...item, work: { ...item.work, now, cells, state: stateKeyOf({ now, cells, waits: [] }) } };
}
