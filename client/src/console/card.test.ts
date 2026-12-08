import { parse } from 'smol-toml';
import { describe, expect, it } from 'vitest';

import type { WorkPage } from '../works-api';

import notes from '../../../flow/architect/blocks/notes.toml?raw';
import policy from '../../../flow/architect/blocks/policy.toml?raw';
import policyChange from '../../../flow/architect/blocks/policy_change.toml?raw';
import policyDraft from '../../../flow/architect/blocks/policy_draft.toml?raw';
import architectFlow from '../../../flow/architect/flow.toml?raw';
import { recordPartOf } from '../works/record';
import { ACT_BIG, ACT_WORDS, OVERSEER, changedPieces } from '../works/words';
import actsJson from './acts.json?raw';
import overseerJson from './overseer.json?raw';
import { ARCHITECT_CARD, ARCHITECT_PAGE, LET_ON, PAUSED, architectOf, architectPage, letOnItem } from './architect.fixtures';
import { cardData, cardEntries, changesDone, dataOf, textsOf, versionsShown } from './card';

const START = Date.UTC(2026, 11, 6, 9);

describe('the card of a flow, as the item window reads it', () => {
  // The tests of the architect's window draw the card the real flow names: one kept beside it would let the page be
  // tested on a card no flow has. Fails where `flow/architect/flow.toml` changes its card and the fixture does not.
  it("is, in the architect's made-up work, the card the real architect flow writes", () => {
    // The engine gives a section's fold always, false where the flow leaves it out.
    const written = (parse(architectFlow).card as (string | { folded?: boolean })[]).map((e) =>
      typeof e === 'string' ? e : { folded: false, ...e },
    );
    expect(ARCHITECT_CARD).toEqual(written);
  });

  // The made-up words the page says of the architect's blocks are those the real blocks' files write, so that the tests
  // of the window draw the words the owner chose. Fails where a block's file changes its words and the fixture does not.
  it("gives, in the architect's made-up work, the words the real blocks' files give the page", () => {
    const files: Record<string, string> = { notes, policy, policy_change: policyChange, policy_draft: policyDraft };
    const written = Object.fromEntries(
      Object.entries(files).map(([block, text]) => {
        const page = parse(text).page as { written?: { words: string; big?: boolean } } & Record<string, unknown>;
        const shown = page.written === undefined ? page : { ...page, written: { big: false, ...page.written } };
        return [block, shown];
      }),
    );
    expect(ARCHITECT_PAGE).toEqual(written);
  });

  it('reads each entry in the order of the card: a part by its mark, a section by its table, a datum otherwise, and a part it does not know as such', () => {
    expect(cardEntries([...ARCHITECT_CARD, '@later'])).toEqual([
      { kind: 'part', part: 'did' },
      { kind: 'part', part: 'talk' },
      {
        kind: 'section',
        title: 'Policy',
        data: ['policy', 'policy_draft', 'p1_questions', 'p1_words'],
        folded: false,
      },
      { kind: 'section', title: 'Notes', data: ['notes'], folded: true },
      { kind: 'unknown', name: '@later' },
    ]);
    // The data are those of the card alone, its sections' included, in its order; a card of data alone is read as it
    // always was.
    expect(dataOf(ARCHITECT_CARD)).toEqual(['policy', 'policy_draft', 'p1_questions', 'p1_words', 'notes']);
    expect(cardEntries(['background', 'plan_owner'])).toEqual([
      { kind: 'datum', block: 'background' },
      { kind: 'datum', block: 'plan_owner' },
    ]);
    // The parts the page shows no more are no parts of it, and are said as parts it does not know.
    expect(cardEntries(['@now', '@rounds'])).toEqual([
      { kind: 'unknown', name: '@now' },
      { kind: 'unknown', name: '@rounds' },
    ]);
  });

  // The page words each act the engine takes, as the list kept beside it says them, which a test of the engine holds to
  // the engine's own list. Fails where an act the engine takes has no words on the page, which would then draw it by its
  // key.
  it('words each act the engine takes', () => {
    const acts = JSON.parse(actsJson) as string[];
    expect(acts.filter((a) => !ACT_WORDS.has(a))).toEqual([]);
    expect([...ACT_WORDS.keys()].filter((a) => !acts.includes(a))).toEqual([]);
    expect([...ACT_BIG].filter((a) => !acts.includes(a))).toEqual([]);
  });

  // A `tell` names the overseer by the name the engine gives it, which `overseer.json` holds to the engine's own, so
  // that the page tells words to the overseer from words to a project's architect. Fails where the two names differ.
  it('names the overseer as the engine does', () => {
    expect(OVERSEER).toBe(JSON.parse(overseerJson) as string);
  });
});

// What each datum of the card is, the version of the flow says: a cell's questions or words by the outline, never by
// the datum's name, and a text a cell's where runs of that cell alone wrote it. In a section, a later text stands while
// it was written after the first datum's latest version, or its cell's question waits, as the draft stands until the
// policy is written from it; the cell's questions stand while one waits, and its words while its text stands, its
// question waits or a reply of it is unread. Fails where the draft stands once the policy is written from it, falls
// once the owner answered not to follow it, or where P1's reply the blue number counts stands nowhere.
describe("the data of a card, each as the window draws it now", () => {
  const kinds = (page: WorkPage) => cardData(page).map((d) => [d.block, d.kind, d.cell, d.stands]);

  it("stands the draft and P1's questions and words while the draft waits for the owner, and none once the policy is written from it", () => {
    expect(kinds(architectPage(START, true).page)).toEqual([
      ['policy', 'text', 'P2', true],
      ['policy_draft', 'text', 'P1', true],
      ['p1_questions', 'questions', 'P1', true],
      ['p1_words', 'words', 'P1', true],
      ['notes', 'text', 'L1', true],
    ]);
    // The owner followed the draft, and P2 wrote the policy from it after it: what is P1's is settled.
    expect(kinds(architectPage(START, false).page)).toEqual([
      ['policy', 'text', 'P2', true],
      ['policy_draft', 'text', 'P1', false],
      ['p1_questions', 'questions', 'P1', false],
      ['p1_words', 'words', 'P1', false],
      ['notes', 'text', 'L1', true],
    ]);
    // Each datum says the section it stands in, and whether it is drawn inside the section's first.
    expect(cardData(architectPage(START).page).map((d) => [d.block, d.section, d.inside])).toEqual([
      ['policy', 'Policy', false],
      ['policy_draft', 'Policy', true],
      ['p1_questions', 'Policy', true],
      ['p1_words', 'Policy', true],
      ['notes', 'Notes', false],
    ]);
    // The sections of text are the texts alone, whether they stand or not.
    expect(textsOf(architectPage(START).page)).toEqual(['policy', 'policy_draft', 'notes']);
  });

  it("stands the draft, P1's question in its words and its box once the owner answered not to follow it", () => {
    // The owner answered the latest question "Do not follow": the draft was not written from, so it stands, and P1's
    // words with it, where P1 asks what to change.
    const { page } = architectPage(START, true);
    const answered = (page.questions ?? []).map((q) => ({ ...q, answer: { option: 2, at: START, why: null, wrote: null } }));
    expect(kinds({ ...page, questions: answered })).toEqual([
      ['policy', 'text', 'P2', true],
      ['policy_draft', 'text', 'P1', true],
      ['p1_questions', 'questions', 'P1', false],
      ['p1_words', 'words', 'P1', true],
      ['notes', 'text', 'L1', true],
    ]);
  });

  it("stands P1's words, under the policy, while a reply of P1 is unread, though the policy was written from the draft", () => {
    // The owner wrote to P1, then followed the draft: P1 replied with no new draft, and P2 wrote the policy from it.
    const { page } = architectPage(START, false);
    const reply = page.blocks.find((b) => b.name === 'p1_words')?.versions.find((v) => v.reply === true);
    expect(reply).toBeDefined();
    // default: the made-up reply is there, as the line above holds.
    const replied = { kind: 'reply' as const, block: 'p1_words', at: reply?.at ?? 0, version: reply?.number ?? 0 };
    const unread = { ...page, summary: { ...page.summary, unreadMessages: [replied] } };
    expect(kinds(unread)).toEqual([
      ['policy', 'text', 'P2', true],
      ['policy_draft', 'text', 'P1', false],
      ['p1_questions', 'questions', 'P1', false],
      ['p1_words', 'words', 'P1', true],
      ['notes', 'text', 'L1', true],
    ]);
  });

  it("takes a text more than one writer wrote for no cell's, and a cell's datum as standing where its questions are not on the card", () => {
    const { page } = architectPage(START);
    // The owner wrote the notes too; the card names P1's words, not its questions.
    const owners = { ...page.blocks[0].versions[0], at: 90, number: 2, by: { kind: 'owner' as const } };
    const shared = {
      ...page,
      blocks: page.blocks.map((b) => (b.name === 'notes' ? { ...b, versions: [...b.versions, owners] } : b)),
      outline: { ...page.outline, card: ['policy_draft', 'p1_words', 'notes'] },
    };
    expect(cardData(shared).map((d) => [d.block, d.cell, d.stands])).toEqual([
      ['policy_draft', 'P1', true],
      ['p1_words', 'P1', true],
      ['notes', null, true],
    ]);
  });
});

describe('the versions of a datum, as its work page gives them', () => {
  const { page } = architectPage(START);

  it('gives the versions of a datum that hold something, in the order they were written', () => {
    expect(versionsShown(page, 'policy').map((v) => v.number)).toEqual([1, 2]);
    expect(versionsShown(page, 'nothing')).toEqual([]);
    expect(versionsShown(null, 'policy')).toEqual([]);
  });
});

describe("an item's record of changes", () => {
  it('gives each change newest first with who made it and why, and leaves out what the engine did to the work', () => {
    const { item: root } = architectPage(START);
    const { item, recorded, steps } = letOnItem(root, START);
    const changes = changesDone(recordPartOf(recorded, steps));
    expect(changes.map((c) => [c.by, c.what, c.why])).toEqual([
      [architectOf(7), ['Let it on'], `#41 merged, so #${LET_ON} can start, and #${PAUSED} waits for it.`],
      [architectOf(4), changedPieces({ kind: 'dependsOn', item: 41 }), 'It needs the layout of #41.'],
      ['Owner', changedPieces({ kind: 'title', title: 'Draw the tree again' }), 'A clearer name.'],
      ['Owner', ['Added it'], null],
    ]);
    // An item whose record kept no one says so, and is still in the record.
    const kept = { time: 1, why: null, what: { kind: 'level' as const, level: '3' } };
    const first = { title: 'x', level: null, dependsOn: [] };
    const before = changesDone(recordPartOf({ added: item.added, history: { first, changes: [kept] } }, []));
    expect(before.map((c) => c.by)).toEqual([null, null]);
  });
});
