import { parse } from 'smol-toml';
import { describe, expect, it } from 'vitest';

import architectFlow from '../../../flow/architect/flow.toml?raw';
import { placeSteps } from '../works/placing';
import { recordPartOf } from '../works/record';
import { changedPieces } from '../works/words';
import { ARCHITECT_CARD, BATCH, LET_ON, PAUSED, architectOf, architectPage, letOnItem } from './architect.fixtures';
import {
  batchOf,
  cardData,
  cardEntries,
  changesDone,
  dataOf,
  nowDoing,
  runsDone,
  textsOf,
  versionsShown,
} from './card';

const START = Date.UTC(2026, 11, 6, 9);

describe('the card of a flow, as the item window reads it', () => {
  // The tests of the architect's window draw the card the real flow names: one kept beside it would let the page be
  // tested on a card no flow has. Fails where `flow/architect/flow.toml` changes its card and the fixture does not.
  it("is, in the architect's made-up work, the card the real architect flow writes", () => {
    expect(ARCHITECT_CARD).toEqual(parse(architectFlow).card);
  });

  it('reads each name in the order of the card: a part by its mark, a datum otherwise, and a part it does not know as such', () => {
    expect(cardEntries([...ARCHITECT_CARD, '@later'])).toEqual([
      { kind: 'part', part: 'now' },
      { kind: 'part', part: 'rounds' },
      { kind: 'datum', block: 'policy' },
      { kind: 'datum', block: 'policy_draft' },
      { kind: 'datum', block: 'p1_questions' },
      { kind: 'datum', block: 'p1_words' },
      { kind: 'datum', block: 'notes' },
      { kind: 'part', part: 'talk' },
      { kind: 'unknown', name: '@later' },
    ]);
    // The data are those of the card alone, in its order; a card of data alone is read as it always was.
    expect(dataOf(ARCHITECT_CARD)).toEqual(['policy', 'policy_draft', 'p1_questions', 'p1_words', 'notes']);
    expect(cardEntries(['background', 'plan_owner'])).toEqual([
      { kind: 'datum', block: 'background' },
      { kind: 'datum', block: 'plan_owner' },
    ]);
  });
});

// What each datum of the card is, the version of the flow says: a cell's questions or words by the outline, never by
// the datum's name, and a text a cell's where runs of that cell alone wrote it. Where the card names a cell's
// questions, each datum of that cell stands only while one of its questions waits for an answer. Fails where a cell's
// questions or words are drawn as a text, where the draft P1 alone writes stands once its question is answered, or
// where a datum of another cell is taken away with it.
describe("the data of a card, each as the window draws it now", () => {
  const kinds = (asking: boolean) =>
    cardData(architectPage(START, asking).page).map((d) => [d.block, d.kind, d.cell, d.stands]);

  it("gives a cell's questions, its words and the texts it alone writes, standing while its question waits", () => {
    expect(kinds(true)).toEqual([
      ['policy', 'text', 'P2', true],
      ['policy_draft', 'text', 'P1', true],
      ['p1_questions', 'questions', 'P1', true],
      ['p1_words', 'words', 'P1', true],
      ['notes', 'text', 'L1', true],
    ]);
    // P1's question is answered: what is P1's is settled, and the rest stands as it did.
    expect(kinds(false)).toEqual([
      ['policy', 'text', 'P2', true],
      ['policy_draft', 'text', 'P1', false],
      ['p1_questions', 'questions', 'P1', false],
      ['p1_words', 'words', 'P1', false],
      ['notes', 'text', 'L1', true],
    ]);
    // The sections of text are the texts alone, whether they stand or not.
    expect(textsOf(architectPage(START).page)).toEqual(['policy', 'policy_draft', 'notes']);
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

describe('a batch of acts, as a round asked for it', () => {
  it('reads each act by the key that names it wherever it stands, the item it reaches by its number, and the rest of its keys', () => {
    const batch = batchOf(9, BATCH);
    expect(batch?.why).toBe(`#41 merged, so #${LET_ON} can start, and #${PAUSED} waits for it.`);
    expect(batch?.acts).toEqual([
      { act: 'resume', names: `#${LET_ON}`, item: LET_ON, keys: [], own: null },
      { act: 'pause', names: `#${PAUSED}`, item: PAUSED, keys: ['waits_for'], own: `Waits for #${LET_ON}.` },
      // An add names the title of the item it makes, which has no number until the engine answers.
      {
        act: 'add',
        names: 'Show the policy on the page',
        item: null,
        keys: ['as', 'level', 'flow', 'under'],
        own: null,
      },
    ]);
    // An act whose naming key does not come first is read by it all the same; one named by an earlier add's name has no
    // number.
    const later = batchOf(1, JSON.stringify({ why: 'w', acts: [{ until: 'x', pause: 'a' }] }));
    expect(later?.acts).toEqual([{ act: 'pause', names: 'a', item: null, keys: [], own: 'x' }]);
    // What an act says, and the words said on a pull request it closes, are its own words; an act the page does not
    // know is read by its first key and shown, not passed over.
    const acts = [
      { talk: '#43', after: 2, text: 'It waits.' },
      { close_pull: 12, comment: 'Replaced.' },
      { later: '#5' },
    ];
    const said = batchOf(2, JSON.stringify({ why: 'w', acts }));
    expect(said?.acts).toEqual([
      { act: 'talk', names: '#43', item: 43, keys: ['after'], own: 'It waits.' },
      { act: 'close_pull', names: '12', item: null, keys: [], own: 'Replaced.' },
      { act: 'later', names: '#5', item: 5, keys: [], own: null },
    ]);
  });

  it('reads nothing as a batch where the call was given none, which the engine answers itself', () => {
    expect(batchOf(1, 'not json')).toBeNull();
    expect(batchOf(1, JSON.stringify({ acts: [] }))).toBeNull();
    expect(batchOf(1, JSON.stringify(['why']))).toBeNull();
  });
});

describe('what the architect did and does now, as its work page gives it', () => {
  const { page } = architectPage(START);
  const rows = placeSteps(page);

  it('gives the runs newest first, each with the batch its round asked for, the blocks it wrote and the other tools', () => {
    const runs = runsDone(page, rows);
    expect(runs.map((r) => [r.run.run, r.run.cell])).toEqual([
      [8, 'K1'],
      [7, 'K1'],
      [3, 'P2'],
      [2, 'P1'],
      [1, 'L1'],
    ]);
    const [underWay, kept, , , learned] = runs;
    expect(underWay.ended).toBeNull();
    expect(kept.batches.map((b) => [b.halt, b.acts.map((a) => a.act)])).toEqual([[9, ['resume', 'pause', 'add']]]);
    expect(kept.wrote).toEqual([]);
    expect([learned.wrote, learned.asked, learned.batches]).toEqual([['notes'], ['look'], []]);
    // Each run's row of the history is the one the Step tab shows for it.
    expect(runs.every((r) => r.row !== undefined && r.row.step.kind === 'run' && r.row.step.run === r.run.run)).toBe(
      true,
    );
  });

  it('says the round under way with its run, and between rounds when the last one ended', () => {
    const doing = nowDoing(page, rows);
    expect(doing.kind === 'round' && [doing.cell, doing.run, doing.round]).toEqual(['K1', 8, 1]);
    const resting = { ...page, summary: { ...page.summary, now: { kind: 'waits' as const, at: 'K1', on: [] } } };
    const between = nowDoing(resting, rows);
    expect(between).toEqual({ kind: 'between', ended: START - 57 * 60_000 });
    expect(nowDoing({ ...resting, steps: [] }, [])).toEqual({ kind: 'between', ended: null });
  });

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
