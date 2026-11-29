// @vitest-environment happy-dom
// The blocks of a passage that are lit as what changed (decision what-is-new-stands-on-a-ground-of-its-own): each is
// marked on the element it is drawn as, a list item that is one block alone on the item, a block of code on a wrapper,
// and the card of a question a paragraph is cut by is none of them. Which blocks are lit is `changedSince`
// (`markdown.test.ts`); here the drawing is held to the blocks it was given.
import '../dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import { changedSince, type Pointers, Markdown } from './markdown';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
});

/// A passage drawn with the blocks of this text that differ from `before` lit, as the window draws a new section.
function drawn(before: string, text: string, pointers?: Pointers): HTMLElement {
  const container = document.body.appendChild(document.createElement('div'));
  const root = createRoot(container);
  unmount = () => act(() => root.unmount());
  const lit = changedSince(before, text) ?? undefined;
  act(() =>
    root.render(
      <ItemTitlesProvider items={null}>
        <Markdown text={text} pointers={pointers} lit={lit} />
      </ItemTitlesProvider>,
    ),
  );
  return container;
}

const litOf = (el: HTMLElement) =>
  [...el.querySelectorAll('.cw-md-edit')].map((e) => [e.tagName, e.textContent, e.hasAttribute('data-edit')]);

describe('a passage drawn with the blocks that changed lit', () => {
  it('marks the element of each block that changed, and no other, and no block as a new area', () => {
    const el = drawn(
      'Stays.\n\nOld heading\n\n- one\n- two\n\n> quoted',
      'Stays.\n\n# New heading\n\n- one\n- two, changed\n\n> quoted, changed',
    );
    expect(litOf(el)).toEqual([
      ['P', 'New heading', true],
      ['LI', 'two, changed', true],
      ['P', 'quoted, changed', true],
    ]);
    // What the owner is walked to is the section, never a block of it.
    expect(el.querySelectorAll('[data-new]')).toHaveLength(0);
    // Nothing is lit where nothing is given.
    const none = drawn('Stays.', 'Stays.');
    expect(litOf(none)).toEqual([]);
  });

  it('lights a list item that is one block alone as the item, and each block of an item of several', () => {
    const el = drawn('- a\n- b\n\n  more', '- A\n- b\n\n  MORE');
    expect(litOf(el)).toEqual([
      ['LI', 'A', true],
      ['P', 'MORE', true],
    ]);
  });

  // Reference: acceptance 6 of #589, the card of a question is on no ground; a card stands as well in a list or a quote
  // that is all an item holds (`pointersIn` finds the pointers of both). Fails where such an item is lit as the item.
  it('does not light the card of a question in a list or a quote that is all a list item holds', () => {
    const pointers: Pointers = {
      hold: (name) => (name === 'ask' ? <div className="card">the card</div> : null),
      link: () => null,
    };
    for (const marker of ['- ', '> ']) {
      const el = drawn(
        `- Before.\n- ${marker}Words {{ask}} more.`,
        `- Before.\n- ${marker}Words changed {{ask}} more changed.`,
        pointers,
      );
      expect(el.querySelector('.card')?.closest('.cw-md-edit')).toBeNull();
      expect(litOf(el)).toEqual([
        ['P', 'Words changed ', true],
        ['P', ' more changed.', true],
      ]);
    }
  });

  // A pointer that draws no card (a link, or the words as written) leaves nothing to stand outside the ground.
  it('lights a list item that is one block alone as the item where its pointer draws no card', () => {
    const pointers: Pointers = { hold: () => null, link: () => <a className="question-link">the question</a> };
    const el = drawn('- Before.\n- Words {{ask}} more.', '- Before.\n- Words changed {{ask}} more.', pointers);
    expect(litOf(el).map(([tag]) => tag)).toEqual(['LI']);
  });

  it('lights the row of a table that changed, and the head where it did', () => {
    const table = (head: string, row: string) => `${head}\n| - |\n${row}\n| same |`;
    const el = drawn(table('| h |', '| a |'), table('| H |', '| b |'));
    expect(litOf(el)).toEqual([
      ['TR', 'H', true],
      ['TR', 'b', true],
    ]);
  });

  it('lights a block of code on a wrapper round it', () => {
    const el = drawn('Stays.\n\n```text\none\n```', 'Stays.\n\n```text\ntwo\n```');
    expect(litOf(el)).toEqual([['DIV', 'two', true]]);
    expect(el.querySelector('.cw-md-edit')?.children).toHaveLength(1);
  });

  // Reference: #589, a paragraph a question's card cuts is drawn as several paragraphs. Fails where only the first of them
  // is lit, where the card is, or where the paragraph next to it that did not change is.
  it('lights every part of a paragraph a question card cuts, and not the card nor the paragraphs beside it', () => {
    const pointers: Pointers = {
      hold: (name) => (name === 'ask' ? <div className="card">the card</div> : null),
      link: () => null,
    };
    const el = drawn(
      'Before.\n\nWords {{ask}} more words.\n\nAfter.',
      'Before.\n\nWords changed {{ask}} more words changed.\n\nAfter.',
      pointers,
    );
    expect(litOf(el)).toEqual([
      ['P', 'Words changed ', true],
      ['P', ' more words changed.', true],
    ]);
    expect(el.querySelector('.card')?.hasAttribute('data-edit')).toBe(false);
    expect(el.querySelector('.card')?.closest('.cw-md-edit')).toBeNull();
    expect([...el.querySelectorAll('.cw-md > p:not(.cw-md-edit)')].map((p) => p.textContent)).toEqual(['Before.', 'After.']);
  });

  // Reference: acceptance 6 of #589 and the plan's step 6, the card a lit paragraph is cut by is not lit; a list item
  // is a place a card can stand (`pointersIn` holds those of its paragraphs). Fails where the item that is one block
  // alone is lit as the item, so that the card stands inside the ground.
  it('does not light the card of a question that stands in a list item that changed', () => {
    const pointers: Pointers = {
      hold: (name) => (name === 'ask' ? <div className="card">the card</div> : null),
      link: () => null,
    };
    const el = drawn('- Before.\n- Words {{ask}} more.', '- Before.\n- Words changed {{ask}} more changed.', pointers);
    expect(el.querySelector('.card')?.closest('.cw-md-edit')).toBeNull();
    expect(el.querySelector('.card')?.hasAttribute('data-edit')).toBe(false);
    const lit = (text: string) =>
      [...el.querySelectorAll('.cw-md p')].find((p) => p.textContent === text)?.closest('.cw-md-edit') ?? null;
    expect(lit('Words changed ')).not.toBeNull();
    expect(lit(' more changed.')).not.toBeNull();
    expect(lit('Before.')).toBeNull();
  });
});
