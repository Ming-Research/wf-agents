// The owner's words to a cell and the mark beside each, in a real browser (Chromium): the owner says two things to a cell
// one after the other, a run of the cell begins from the first, and the engine puts the second into the run's round. The
// cell has read both, so each shows the tick and none shows the clock, though the run's basis names only the first.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import { outlineOf } from '../testing';
import type { Step } from '../works-api';
import { fixtureItems, fixtureSource } from './fixtures';
import { ItemPanel } from './ItemWindow';
import { talkOf } from './talk';
import { SPOKEN } from './replies.fixtures';
import type { Source } from './source';

/// The fixture's item whose work the window reads, and the cell the owner's words are said to.
const ITEM = 1;
const WORDS = 'research_words';

/// A run of the research's cell that began from the first of the owner's words.
const RUN = {
  kind: 'run',
  run: 3,
  cell: 'research',
  at: 20,
  time: Date.now() - 1000,
  because: [],
  basis: [{ block: WORDS, version: 1 }],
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
} as unknown as Step;

/// The fixture's source, its work holding two sayings of the owner to the research's cell, as the engine gives them: the
/// run began from the first, and the engine says the second was put into its round, so that it says both taken.
function twoSaid(): Source {
  const base = fixtureSource();
  const said = (k: number) => ({
    at: 10 + k,
    number: k + 1,
    time: Date.now() - 5000 + 1000 * k,
    by: { kind: 'owner' } as const,
    meaning: k + 1,
    value: null,
    saidTo: null,
    chars: 20,
    empty: false,
    reply: false,
    read: true,
    taken: true,
  });
  return {
    ...base,
    loadWork: async (work) => {
      const page = await base.loadWork(work);
      return {
        ...page,
        flow: SPOKEN,
        outline: outlineOf(SPOKEN),
        blocks: [{ name: WORDS, versions: [said(0), said(1)] }],
        steps: [RUN],
      };
    },
    loadVersion: (_work, block, number) => Promise.resolve({ block, number, content: `Said ${number} to the cell.` }),
  };
}

describe("the owner's words to a cell, in the item's window", () => {
  let container: HTMLDivElement;
  let unmount: () => void;
  beforeEach(() => {
    localStorage.clear();
    window.location.hash = '';
    container = document.createElement('div');
    container.style.cssText = 'position: fixed; inset: 0; display: flex';
    document.body.append(container);
  });
  afterEach(() => {
    unmount();
    container.remove();
    localStorage.clear();
    window.location.hash = '';
  });

  const marks = () =>
    [...container.querySelectorAll<SVGElement>('.cw-message svg.cw-taken, .cw-message svg.cw-waiting')].map(
      (mark) => mark.getAttribute('aria-label') ?? '',
    );

  it('shows the tick on both of two sayings, the second put into the round of the run that began from the first', async () => {
    const source = twoSaid();
    // The window alone, with no tree beside it: what is drawn of the words is the window's.
    const item = fixtureItems().items.find((i) => i.number === ITEM);
    if (item === undefined) throw new Error(`the fixture has no item ${ITEM}`);
    const page = await source.loadWork(item.work.number);
    const root = createRoot(container);
    unmount = () => root.unmount();
    root.render(
      <ItemTitlesProvider items={null}>
        <ItemPanel
          item={item}
          page={{ page }}
          act={() => Promise.resolve(null)}
          loadVersion={source.loadVersion}
          loadTalk={(number) => Promise.resolve(talkOf(number, '', null, []))}
          sayInTalk={() => Promise.resolve(null)}
        />
      </ItemTitlesProvider>,
    );
    await expect.poll(() => container.querySelectorAll('.cw-message').length).toBeGreaterThanOrEqual(2);
    await expect.poll(() => marks().length).toBe(2);
    expect(marks().every((words) => words.startsWith('Taken by'))).toBe(true);
    expect(container.querySelectorAll('.cw-message svg.cw-waiting').length).toBe(0);
    // Nothing waits, so no message says why it does.
    expect(container.querySelectorAll('.cw-held').length).toBe(0);
  });
});
