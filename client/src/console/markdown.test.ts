// What of a passage changed since an earlier version of it (`changedSince`, decision
// what-is-new-stands-on-a-ground-of-its-own): the blocks of the new text that the old text does not have, found one block
// at a time (a paragraph, a heading, a list item, a row of a table, a block of code), so that a block that is the same
// is not lit, one changed or added is, and one removed is nowhere. Each case would give another set were its rule broken.
import { describe, expect, it } from 'vitest';

import { changedSince } from './markdown';

const changed = (before: string, text: string) => {
  const set = changedSince(before, text);
  return set === null ? null : [...set].sort((a, b) => a - b);
};

describe('what changed in a passage since an earlier version', () => {
  it('is nothing where the text is the same, however its blocks were written', () => {
    const text = 'One.\n\nTwo.\n\n- a\n- b\n\n| h |\n| - |\n| r |\n\n```text\ncode\n```';
    expect(changed(text, text)).toEqual([]);
    // A list marker and blank lines between blocks are no change in what is drawn.
    expect(changed('One.\n\n- a\n- b', 'One.\n\n\n\n1. a\n2. b')).toEqual([]);
  });

  it('is the paragraph that changed and no other', () => {
    expect(changed('One.\n\nTwo.\n\nThree.', 'One.\n\nTwo, changed.\n\nThree.')).toEqual([1]);
  });

  it('is a block added, wherever it stands, and not the blocks after it', () => {
    // Compared by position, each block after the new first one would have changed.
    expect(changed('One.\n\nTwo.', 'New first.\n\nOne.\n\nTwo.')).toEqual([0]);
    expect(changed('One.\n\nTwo.', 'One.\n\nIn between.\n\nTwo.')).toEqual([1]);
    expect(changed('One.\n\nTwo.', 'One.\n\nTwo.\n\nLast.')).toEqual([2]);
  });

  it('is nothing for a block removed, as what is removed is not shown', () => {
    expect(changed('One.\n\nTwo.\n\nThree.', 'One.\n\nThree.')).toEqual([]);
    expect(changed('One.\n\nTwo.', 'One.')).toEqual([]);
  });

  it('takes each item of a list and each row of a table as a block of its own', () => {
    expect(changed('- a\n- b\n- c', '- a\n- B\n- c\n- d')).toEqual([1, 3]);
    const table = (rows: string[]) => ['| h | k |', '| - | - |', ...rows].join('\n');
    // The head is the first block of the table and each row the next: the second row changed and a third was added.
    expect(changed(table(['| a | 1 |', '| b | 2 |']), table(['| a | 1 |', '| b | 9 |', '| c | 3 |']))).toEqual([2, 3]);
    expect(changed(table(['| a | 1 |']), ['| h | K |', '| - | - |', '| a | 1 |'].join('\n'))).toEqual([0]);
  });

  it('takes the blocks in a quote and in an item of a list as blocks of the passage', () => {
    expect(changed('> a\n>\n> b', '> a\n>\n> B')).toEqual([1]);
    expect(changed('- a\n\n  more\n- b', '- a\n\n  more, changed\n- b')).toEqual([1]);
  });

  // A block that is the only one of its text and changed is the whole of it that changed, which is none (see the last
  // case), so each of these has a block that stays.
  it('is a block of code that changed, whole', () => {
    expect(changed('Stays.\n\n```text\none\ntwo\n```', 'Stays.\n\n```text\none\nTWO\n```')).toEqual([1]);
    // The same text in another language is another block.
    expect(changed('Stays.\n\n```text\none\n```', 'Stays.\n\n```rust\none\n```')).toEqual([1]);
  });

  it('tells a block by its kind and its marks as well as its words', () => {
    expect(changed('Stays.\n\nWords', 'Stays.\n\n# Words')).toEqual([1]);
    expect(changed('Stays.\n\nSome words', 'Stays.\n\nSome **words**')).toEqual([1]);
    expect(changed('Stays.\n\nA [link](https://a.example)', 'Stays.\n\nA [link](https://b.example)')).toEqual([1]);
    // A pointer to a question is the block's words as written, and the same pointer changes nothing.
    expect(changed('Stays.\n\nBefore {{q}} after.', 'Stays.\n\nBefore {{q}} after.')).toEqual([]);
    expect(changed('Stays.\n\nBefore {{q}} after.', 'Stays.\n\nBefore {{other}} after.')).toEqual([1]);
  });

  // Reference: CommonMark 0.31 section 6.8 (a line ending inside a paragraph that is not a hard break is a soft line
  // break) and the CSS `white-space: normal` the page draws a paragraph with: a line ending and a run of blanks are
  // drawn as one space, so a paragraph wrapped at other places, or spaced otherwise, is drawn as it was.
  it('is nothing where a paragraph was wrapped at other places, and a hard break is still a change', () => {
    expect(changed('Stays.\n\nOne two\nthree four.', 'Stays.\n\nOne two three\nfour.')).toEqual([]);
    expect(changed('Stays.\n\nOne two three four.', 'Stays.\n\nOne two\nthree four.')).toEqual([]);
    expect(changed('- one two\n  three', '- one\n  two three')).toEqual([]);
    expect(changed('Stays.\n\nOne \ntwo.', 'Stays.\n\nOne\ntwo.')).toEqual([]);
    // A hard break is drawn as a break.
    expect(changed('Stays.\n\nOne two.', 'Stays.\n\nOne  \ntwo.')).toEqual([1]);
  });

  it('is nothing where a paragraph has a run of blanks for a blank', () => {
    expect(changed('Stays.\n\nOne two.', 'Stays.\n\nOne   two.')).toEqual([]);
    expect(changed('Stays.\n\nA **bold  word** here.', 'Stays.\n\nA **bold word** here.')).toEqual([]);
  });

  // A quote is drawn with its lines kept (`.cw-quote` is `white-space: pre-line`), so a line ending in it is drawn.
  it('keeps a line ending in a quote, where it is drawn, and drops the blanks round it', () => {
    expect(changed('Stays.\n\n> one\n> two', 'Stays.\n\n> one two')).toEqual([1]);
    expect(changed('Stays.\n\n> one\n> two', 'Stays.\n\n> one\n>   two')).toEqual([]);
    expect(changed('Stays.\n\n> one  two', 'Stays.\n\n> one two')).toEqual([]);
  });

  it('counts a block that moved as changed in its new place, and the ones that stayed as not', () => {
    expect(changed('A.\n\nB.\n\nC.', 'B.\n\nC.\n\nA.')).toEqual([2]);
  });

  it('finds the edited blocks of a long passage, and none where two long ones have nothing in common', () => {
    const paragraphs = (n: number, word: string) => Array.from({ length: n }, (_, i) => `The ${word} paragraph ${i}.`);
    const before = paragraphs(500, 'old');
    const now = [...before];
    const edited: number[] = [];
    for (let i = 12; i < now.length; i += 25) {
      now[i] = `Edited paragraph ${i}.`;
      edited.push(i);
    }
    expect(changed(before.join('\n\n'), now.join('\n\n'))).toEqual(edited);
    // Nothing in common is the longest comparison there is: each block of the one against each of the other.
    expect(changedSince(before.join('\n\n'), paragraphs(500, 'new').join('\n\n'))).toBeNull();
  });

  it('is none where every block changed or the text has none, so that the whole of it stands as new', () => {
    expect(changedSince('One.\n\nTwo.', 'Three.\n\nFour.')).toBeNull();
    expect(changedSince('One.', 'Two.')).toBeNull();
    expect(changedSince('One.', '')).toBeNull();
    expect(changedSince('', 'Two.')).toBeNull();
    // A rule shows nothing to light, so a text of nothing else is none.
    expect(changedSince('One.', '---')).toBeNull();
    // Not every block: one stays, and the set is the rest.
    expect(changed('One.\n\nTwo.', 'One.\n\nThree.')).toEqual([1]);
  });
});
