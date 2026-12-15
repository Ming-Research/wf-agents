// The owner's words to a cell and the cell's reply, in a real browser (Chromium): a reply stands under the words it
// answers, though the owner spoke again before the cell replied; and the owner's latest words that the cell has not
// taken say, once, why.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import { outlineOf } from '../testing';
import type { Summary, Version } from '../works-api';
import { fixtureItems, fixtureSource } from './fixtures';
import { ItemPanel } from './ItemWindow';
import { talkOf } from './talk';
import { SPOKEN } from './replies.fixtures';
import type { Source } from './source';

/// The fixture's item whose work the window reads, and the cell's own words the owner says things in.
const ITEM = 1;
const WORDS = 'research_words';

/// One version of the cell's words, written `k` seconds after the first: the owner's words, or the cell's reply.
function version(number: number, as: Partial<Version>): Version {
  return {
    at: 10 + number,
    number,
    time: Date.now() - 10_000 + 1000 * number,
    by: { kind: 'owner' },
    meaning: number,
    value: null,
    saidTo: null,
    chars: 20,
    empty: false,
    reply: false,
    read: true,
    taken: true,
    ...as,
  };
}

/// The cell's reply, written by a run of it.
const REPLY: Partial<Version> = { by: { kind: 'run', run: 3, cell: 'research' }, reply: true };

/// The fixture's source, its work holding these versions of the research's words.
function said(versions: Version[]): Source {
  const base = fixtureSource();
  return {
    ...base,
    loadWork: async (work) => {
      const page = await base.loadWork(work);
      return {
        ...page,
        flow: SPOKEN,
        outline: outlineOf(SPOKEN),
        blocks: [{ name: WORDS, versions }],
        steps: [],
      };
    },
    loadVersion: (_work, block, number) => Promise.resolve({ block, number, content: `Version ${number}.` }),
  };
}

describe("the owner's words and the replies to them, in the item's window", () => {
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

  /// Draws the item's window on the source, its work as the fixture has it but for what `work` says, until it holds this
  /// many messages: gives what draws it again on another source, as the engine gives the work's page once it changes.
  async function draw(source: Source, messages: number, work: Partial<Summary> = {}) {
    const item = fixtureItems().items.find((i) => i.number === ITEM);
    if (item === undefined) throw new Error(`the fixture has no item ${ITEM}`);
    const root = createRoot(container);
    unmount = () => root.unmount();
    const show = async (on: Source) => {
      const page = await on.loadWork(item.work.number);
      root.render(
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={{ ...item, work: { ...item.work, ...work } }}
            page={{ page }}
            act={() => Promise.resolve(null)}
            loadVersion={on.loadVersion}
            loadTalk={(number) => Promise.resolve(talkOf(number, '', null, []))}
            sayInTalk={() => Promise.resolve(null)}
          />
        </ItemTitlesProvider>,
      );
    };
    await show(source);
    await expect.poll(() => container.querySelectorAll('.cw-message').length).toBe(messages);
    return show;
  }

  const order = () => [...container.querySelectorAll('.cw-message')].map((m) => m.getAttribute('data-message'));
  const held = () => [...container.querySelectorAll('.cw-message')].filter((m) => m.querySelector('.cw-held') !== null);

  it('draws a reply under the words it answers, and the words said while its round ran after it', async () => {
    // The owner's first words, more words said while the run that began from them ran, and the run's reply, which
    // answers the first alone: the second saying waits for the next run, and was said before the reply was written.
    await draw(said([version(1, {}), version(2, { taken: false }), version(3, { ...REPLY, repliesTo: 1 })]), 3);
    expect(order()).toEqual([`message ${WORDS}/1`, `message ${WORDS}/3`, `message ${WORDS}/2`]);
    // The words not taken say why, under them: the first, the reply answered, and the reply say nothing of the kind.
    expect(held().map((m) => m.getAttribute('data-message'))).toEqual([`message ${WORDS}/2`]);
    expect(held()[0].querySelector('.cw-held')?.textContent).toMatch(/^Not taken yet: .+ takes it as it next runs/);
  });

  it('keeps a reply that answers none, and one whose words are not among the messages, where the time puts it', async () => {
    await draw(said([version(1, {}), version(2, { ...REPLY }), version(3, { ...REPLY, repliesTo: 9 })]), 3);
    expect(order()).toEqual([`message ${WORDS}/1`, `message ${WORDS}/2`, `message ${WORDS}/3`]);
    expect(held()).toEqual([]);
  });

  it("says why under the owner's latest words to a cell that it has not taken, and under no earlier one", async () => {
    await draw(said([version(1, { taken: false }), version(2, { taken: false })]), 2);
    expect(held().map((m) => m.getAttribute('data-message'))).toEqual([`message ${WORDS}/2`]);
    expect(container.querySelectorAll('.cw-held').length).toBe(1);
    // Both still show the clock: the mark says on pointing that the cell has not taken them.
    expect(container.querySelectorAll('.cw-message svg.cw-waiting').length).toBe(2);
  });

  const note = () => container.querySelector('.cw-held')?.textContent;

  // Fails where the note says nothing of what the work does, or the same of a work not let on as of any other: the owner
  // sees a clock and no reason.
  it('says under words a work not let on has not taken that it is not started, and who takes them', async () => {
    const now = { kind: 'paused', at: 'research', by: 'owner', ran: false, why: null } as const;
    await draw(said([version(1, { taken: false })]), 1, { state: 'notStarted', now, waits: [] });
    expect(note()).toMatch(/^Not taken yet: .+ takes it as it next runs · Not started · research$/);
  });

  // Fails where words to a cell whose round is under way are said to wait for its next run.
  it('says under words to a cell whose round is under way that the round takes them after its next use of a tool', async () => {
    const now = { kind: 'round', cell: 'research', run: 3, round: 1, since: Date.now() } as const;
    await draw(said([version(1, { taken: false })]), 1, { state: 'running', now });
    expect(note()).toMatch(/^Not taken yet: the round of .+ under way takes it after its next use of a tool$/);
  });

  // Fails where the line stays under words the cell has taken since: the page read the work again, and the line is the
  // page's reading of words not taken.
  it('takes the note away once the cell has taken the words', async () => {
    const again = await draw(said([version(1, { taken: false })]), 1);
    expect(note()).toMatch(/^Not taken yet: /);
    await again(said([version(1, { taken: true })]));
    await expect.poll(() => container.querySelectorAll('.cw-held').length).toBe(0);
    expect(container.querySelectorAll('.cw-message svg.cw-waiting').length).toBe(0);
  });
});
