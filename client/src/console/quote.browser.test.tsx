// A passage selected in an item's body and quoted by its Quote button goes into one box: the box of Agents where the
// item draws Agents with a line that reaches a cell, and the box of the talk with the architect otherwise. The box is
// chosen when Quote is pressed, a folded talk opens and takes the focus, a quote whose box goes moves to the talk, a
// quote is kept with its item, and its sending takes it once. In a real browser (Chromium): the selection, the pointer's
// release over the body, the fold's head and the focus are the browser's own, which a stand-in for it does not give.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Block, Flow } from '../api';
import { ItemTitlesProvider } from '../itemNumbers';
import { outlineOf } from '../testing';
import { FIXTURES, SourceContext } from '../works/source';
import { QUOTE_WORDS, WINDOW_SECTIONS } from '../works/words';
import type { Item, Speaking, WorkPage } from '../works-api';
import { architectPage, pagesOf } from './architect.fixtures';
import { FLOW, fixtureItems } from './fixtures';
import { forgetQuotesOfPage, ItemPanel, type PageState } from './ItemWindow';
import { talkOf } from './talk';

/// The key where the console keeps which sections start folded (`parts.tsx`).
const FOLDED = 'console-window-folded';

const unmounts: (() => void)[] = [];
afterEach(() => {
  while (unmounts.length > 0) unmountWindow();
  document.body.innerHTML = '';
  localStorage.clear();
  forgetQuotesOfPage();
  vi.restoreAllMocks();
});

/// Unmounts the window drawn last, so that the next one can be drawn.
function unmountWindow() {
  unmounts.pop()?.();
}

/// The page of a work as the window is given it: read, failed to read with the reason, or not yet read at all (`null`).
type Given = WorkPage | { failed: string } | null;
const stateOf = (given: Given): PageState => (given === null ? null : 'failed' in given ? given : { page: given });

/// A window drawn as the console draws it, and the same root drawn again with another item or page.
interface Drawn {
  host: HTMLElement;
  redraw: (item: Item, page: Given, open?: boolean) => void;
}

/// Draws the window of an item, its page read from `source`; what the owner sends to the talk is kept in `said`, and what
/// the window sends to the engine by its other boxes (the words of a card, and Agents' box) in `acted`, each held open
/// until `actHold` releases it.
function draw(
  item: Item,
  page: Given,
  source = FIXTURES,
  said: { text: string }[] = [],
  hold: Promise<void> = Promise.resolve(),
  acted: unknown[] = [],
  actHold: Promise<void> = Promise.resolve(),
): Drawn {
  const host = document.createElement('div');
  host.className = 'console';
  document.body.append(host);
  const root = createRoot(host);
  const render = (shown: Item, shownPage: Given, open = true) => {
    host.hidden = !open;
    flushSync(() =>
      root.render(
        <SourceContext.Provider value={source}>
          <ItemTitlesProvider items={null}>
            <ItemPanel
              item={shown}
              page={stateOf(shownPage)}
              open={open}
              act={async (_work, what) => {
                acted.push(what);
                await actHold;
                return null;
              }}
              loadTalk={async (n) => talkOf(n, '', null, [])}
              sayInTalk={async (_item, what) => {
                said.push(what);
                // A send that the test holds open until it releases it, as the engine's answer is late.
                await hold;
                return { n: 3 };
              }}
              onTitle={() => undefined}
            />
          </ItemTitlesProvider>
        </SourceContext.Provider>,
      ),
    );
  };
  render(item, page);
  unmounts.push(() => {
    flushSync(() => root.unmount());
    host.remove();
  });
  return { host, redraw: render };
}

/// The section of the window of this name, as it is drawn; undefined where the window does not draw it.
function sectionNamed(host: HTMLElement, name: string): HTMLElement | undefined {
  return [...host.querySelectorAll<HTMLElement>('.cw-fold')].find(
    (f) => f.querySelector('.cw-fold-head > span:nth-child(2)')?.textContent === name,
  );
}

/// The text of the passage quoted into the section's box, or '' where none is. The quote block of a box is its own; a
/// quote drawn in a message is not one.
const quotedIn = (section: HTMLElement | undefined): string =>
  section?.querySelector('.cw-quoted > .cw-quote')?.textContent ?? '';

/// Whether a section is open: its head says so.
const isOpen = (section: HTMLElement | undefined): boolean =>
  section?.querySelector('.cw-fold-head')?.getAttribute('aria-expanded') === 'true';

/// The Send button of a section's box.
const sendOf = (section: HTMLElement): HTMLButtonElement =>
  [...section.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Send') as HTMLButtonElement;

/// Types into a box as the browser does, so that the page hears it.
function type(box: HTMLTextAreaElement, text: string) {
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(box, text);
  box.dispatchEvent(new Event('input', { bubbles: true }));
}

/// The quote as a message sends it: each line marked, a blank line, then the words.
const quoted = (text: string, words: string) => `${text.replace(/^/gm, '> ')}\n\n${words}`;

/// Selects the words of the item's body and releases the pointer over the body as a press does; once the Quote button
/// the release shows is drawn, returns the words selected.
async function select(host: HTMLElement, from?: HTMLElement): Promise<string> {
  await expect.poll(() => host.querySelector('.cw-body')?.textContent?.trim() ?? '').not.toBe('');
  const body = host.querySelector<HTMLElement>('.cw-body') as HTMLElement;
  // The words selected are those of `from` (the body, where none is given), released over it as a press is.
  const part = from ?? body;
  const range = document.createRange();
  range.selectNodeContents(part);
  window.getSelection()?.removeAllRanges();
  window.getSelection()?.addRange(range);
  const text = window.getSelection()?.toString().trim() ?? '';
  part.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
  await expect.poll(() => host.querySelector('.cw-quote-offer')).not.toBeNull();
  return text;
}

/// The Quote button the selection drew.
const offerOf = (host: HTMLElement) => host.querySelector<HTMLButtonElement>('.cw-quote-offer');

/// Selects the body's words and presses the Quote button. Returns the words selected.
async function quoteBody(host: HTMLElement): Promise<string> {
  const text = await select(host);
  (offerOf(host) as HTMLButtonElement).click();
  return text;
}

/// Waits for the next frame of the page, so that what a change made has been drawn and its effects may have run.
const nextFrame = () => new Promise<void>((done) => requestAnimationFrame(() => done()));

/// The architect's item, drawn with its page read from the fixtures, as the console reads it.
function architect(): { item: Item; page: WorkPage; source: typeof FIXTURES } {
  const { item, page } = architectPage(Date.now(), true);
  return { item: { ...item, work: page.summary }, page, source: { ...FIXTURES, ...pagesOf(page) } };
}

/// The made-up flow of the Agents tests of the console: the research's cell and the deep research's may ask the owner
/// and take words of their own, so that their lines take the owner's words.
const own = (cell: string, name: string, outside: string): Block => ({
  name,
  values: null,
  default: null,
  what: null,
  writtenBy: { cells: [cell], people: false, note: false, outside },
  readBy: { cells: [cell], conditions: [], tests: [], shown: false },
});
const ASKING: Flow = {
  ...FLOW,
  cells: FLOW.cells.map((c) =>
    c.id === 'research' || c.id === 'deep_research'
      ? { ...c, outputs: [...c.outputs, `${c.id}_questions`, `${c.id}_words`] }
      : c,
  ),
  blocks: [
    ...FLOW.blocks,
    ...['research', 'deep_research'].flatMap((c) => [own(c, `${c}_questions`, 'answer'), own(c, `${c}_words`, 'words')]),
  ],
};

/// Where the engine says the owner's words go: what is said to the builder's line reaches the implementation, and no
/// cell of the deep research's line can take any.
const SPEAKING: Speaking[] = [
  { to: { kind: 'line', line: 'builder' }, cell: 'implement', refused: null },
  {
    to: { kind: 'line', line: 'deep_research' },
    cell: null,
    refused: 'no cell of the line deep_research has run yet, and the work stands at none of them',
  },
];

/// An ordinary item whose Agents box is drawn when a line reaches a cell (`speaking`). A question that waits gives the
/// body its words to select.
function agentsItem(speaking: Speaking[]): { item: Item; page: WorkPage } {
  const i0 = fixtureItems().items.find((x) => x.number === 12) as Item;
  const item: Item = {
    ...i0,
    work: {
      ...i0.work,
      now: { kind: 'waits', at: 'research', on: [{ kind: 'answer', question: 'holds' }] },
      waits: [{ key: 'answer-holds', why: 'What of holds?', ends: { kind: 'answer', question: 'holds', version: 2 } }],
    },
  };
  const page: WorkPage = {
    summary: item.work,
    title: item.title,
    level: item.level,
    project: item.project,
    record: 1,
    dependencies: { on: [], by: [] },
    outline: outlineOf(ASKING),
    flow: ASKING,
    cells: [],
    blocks: [],
    steps: [],
    speaking,
    questions: [
      {
        name: 'holds',
        cell: 'research',
        version: 2,
        engine: false,
        waits: true,
        withdrawn: null,
        ask: 'What of holds?',
        options: [
          { does: 'Keep it', follows: 'Nothing changes' },
          { does: 'Drop it', follows: 'The plan is shorter' },
        ],
        recommends: 1,
        answer: null,
        remark: null,
      },
    ],
  };
  return { item, page };
}

/// The box the Discuss of a question on the architect's card goes into: the words of P1, which the card draws.
const INTO_WORDS = 'Quote it in the box of words to the cell that asked it';

/// An item whose Agents box reaches a cell, by the builder line and by the deep research line, and whose research cell has
/// words of its own on the card, which the engine refuses to take: the words box of that cell is not drawn. The research
/// cell's words are named on the card, so the line of research is not a line Agents can reach by them.
function agentsItemWithRefusedWords(): { item: Item; page: WorkPage } {
  const base = agentsItem([
    SPEAKING[0],
    { to: { kind: 'line', line: 'deep_research' }, cell: 'deep_research', refused: null },
    { to: { kind: 'cell', cell: 'research' }, cell: null, refused: 'the research cell has not run yet' },
  ]);
  const { outline } = base.page;
  return {
    item: base.item,
    page: {
      ...base.page,
      outline: {
        ...outline,
        card: [...outline.card, 'research_words'],
        cells: outline.cells.map((c) => (c.id === 'research' ? { ...c, words: { block: 'research_words', writes: [] } } : c)),
      },
    },
  };
}

/// Makes the browser refuse to read and/or to write the quote of an item, as a store that cannot be used does. Other keys
/// are kept: the folds of the window read their own key on the same store.
function refuseQuoteStore(refused: { read: boolean; write: boolean }) {
  const isQuote = (key: unknown) => String(key).startsWith('wf-agents.console-quote.');
  const refuse = () => {
    throw new Error('the browser refuses the store');
  };
  if (refused.read) {
    const getItem = Storage.prototype.getItem;
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(function (this: Storage, key: string) {
      return isQuote(key) ? refuse() : getItem.call(this, key);
    });
  }
  if (refused.write) {
    const setItem = Storage.prototype.setItem;
    const removeItem = Storage.prototype.removeItem;
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(function (this: Storage, key: string, value: string) {
      return isQuote(key) ? refuse() : setItem.call(this, key, value);
    });
    vi.spyOn(Storage.prototype, 'removeItem').mockImplementation(function (this: Storage, key: string) {
      return isQuote(key) ? refuse() : removeItem.call(this, key);
    });
  }
}

describe('a passage quoted from an item', () => {
  it("goes into the box of the talk where the item draws no Agents, as on an architect's item", async () => {
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    const text = await quoteBody(host);
    expect(text).not.toBe('');
    expect(sectionNamed(host, WINDOW_SECTIONS.agents)).toBeUndefined();
    // The box of the talk is drawn, and holds no quote, where the quote should have gone.
    expect(sectionNamed(host, WINDOW_SECTIONS.talk)?.querySelector('textarea')).not.toBeNull();
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
  });

  it('goes into the box of Agents where the item draws Agents, and not into the talk', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const { host } = draw(item, page);
    const text = await quoteBody(host);
    expect(text).not.toBe('');
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe(text);
    expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('');
  });

  it('opens a talk folded at its start and puts the focus in its box when Quote is pressed', async () => {
    localStorage.setItem(FOLDED, JSON.stringify([WINDOW_SECTIONS.talk]));
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    expect(isOpen(talk())).toBe(false);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(talk())).toBe(text);
    await expect.poll(() => document.activeElement).toBe(talk()?.querySelector('textarea'));
    (talk()?.querySelector('.cw-unquote') as HTMLButtonElement).click();
    await expect.poll(() => quotedIn(talk())).toBe('');

    unmountWindow();
    forgetQuotesOfPage();
    const reopened = draw(item, page, source);
    const reopenedTalk = sectionNamed(reopened.host, WINDOW_SECTIONS.talk);
    expect(isOpen(reopenedTalk)).toBe(true);
    expect(quotedIn(reopenedTalk)).toBe('');
  });

  it('keeps a talk folded at its start shut, and the focus out of it, when no Quote is pressed', async () => {
    localStorage.setItem(FOLDED, JSON.stringify([WINDOW_SECTIONS.talk]));
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    await expect.poll(() => host.querySelector('.cw-body')?.textContent?.trim() ?? '').not.toBe('');
    const talk = sectionNamed(host, WINDOW_SECTIONS.talk);
    expect(isOpen(talk)).toBe(false);
    expect(talk?.contains(document.activeElement ?? null) ?? false).toBe(false);
  });

  it("keeps the owner's fold closed when returning from Step after Quote", async () => {
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    const head = () => talk()?.querySelector<HTMLButtonElement>('.cw-fold-head');
    const tab = (name: string) => [...host.querySelectorAll<HTMLButtonElement>('.cw-tabs button')]
      .find((button) => button.textContent?.trim() === name);
    await expect.poll(() => isOpen(talk())).toBe(true);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(talk())).toBe(text);
    await expect.poll(() => document.activeElement).toBe(talk()?.querySelector('textarea'));
    await nextFrame();
    head()?.click();
    await expect.poll(() => isOpen(talk())).toBe(false);
    tab('Step')?.click();
    await expect.poll(() => talk() ?? null).toBeNull();
    tab('Item')?.click();
    await expect.poll(() => head() ?? null).not.toBeNull();
    await nextFrame();
    expect(isOpen(talk())).toBe(false);
  });

  it("goes into the talk's box where the item draws Agents with no line reaching a cell", async () => {
    const { item, page } = agentsItem([]);
    const { host } = draw(item, page);
    const text = await quoteBody(host);
    expect(text).not.toBe('');
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(sectionNamed(host, WINDOW_SECTIONS.agents)?.querySelector('textarea') ?? null).toBeNull();
  });

  it("moves a quote held for Agents to the talk when Agents' box goes, and keeps it there when the box returns", async () => {
    const reading = agentsItem(SPEAKING);
    const { host, redraw } = draw(reading.item, reading.page);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe(text);
    const without = agentsItem([]);
    redraw(without.item, without.page);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(isOpen(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(true);
    // A move asks for no focus: no box takes it, and the Agents box the quote left is gone.
    await nextFrame();
    expect(document.activeElement?.tagName).not.toBe('TEXTAREA');
    expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe('');
    const back = agentsItem(SPEAKING);
    redraw(back.item, back.page);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe('');
  });

  it('opens the visible talk when another view moves the quote there, without taking focus', async () => {
    localStorage.setItem(FOLDED, JSON.stringify([WINDOW_SECTIONS.talk]));
    const { item, page } = agentsItem(SPEAKING);
    const visible = draw(item, page);
    const hidden = draw(item, page);
    hidden.redraw(item, page, false);
    const text = await quoteBody(visible.host);
    await expect.poll(() => quotedIn(sectionNamed(hidden.host, WINDOW_SECTIONS.agents))).toBe(text);
    const talk = () => sectionNamed(visible.host, WINDOW_SECTIONS.talk);
    expect(isOpen(talk())).toBe(false);
    const head = talk()?.querySelector<HTMLButtonElement>('.cw-fold-head');
    head?.focus();
    hidden.redraw(item, { ...page, speaking: [] }, false);
    await expect.poll(() => quotedIn(talk())).toBe(text);
    expect(document.activeElement).toBe(head);
  });

  it('updates an open window when another view restores a different saved quote', async () => {
    const { item, page, source } = architect();
    const first = draw(item, page, source);
    const talk = () => sectionNamed(first.host, WINDOW_SECTIONS.talk);
    const text = await quoteBody(first.host);
    await expect.poll(() => quotedIn(talk())).toBe(text);
    const field = talk()?.querySelector('textarea');
    await expect.poll(() => document.activeElement).toBe(field);

    const head = talk()?.querySelector<HTMLButtonElement>('.cw-fold-head');
    head?.click();
    await expect.poll(() => isOpen(talk())).toBe(false);
    head?.focus();
    const key = `wf-agents.console-quote.${item.number}`;
    const kept = { text: 'A passage another tab kept', to: { to: 'talk' } };
    localStorage.setItem(key, JSON.stringify(kept));
    const second = draw(item, page, source);
    const secondTalk = () => sectionNamed(second.host, WINDOW_SECTIONS.talk);
    await expect.poll(() => isOpen(secondTalk())).toBe(false);
    await nextFrame();
    expect(isOpen(talk())).toBe(false);
    expect(document.activeElement).toBe(head);

    head?.click();
    await expect.poll(() => quotedIn(talk())).toBe(kept.text);
    secondTalk()?.querySelector<HTMLButtonElement>('.cw-fold-head')?.click();
    await expect.poll(() => quotedIn(secondTalk())).toBe(kept.text);
    talk()?.querySelector<HTMLButtonElement>('.cw-unquote')?.click();
    await expect.poll(() => quotedIn(talk())).toBe('');
    expect(quotedIn(secondTalk())).toBe('');
    expect(localStorage.getItem(key)).toBeNull();
  });

  it('clears an open window when another view finds that the saved quote is gone', async () => {
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(talk())).toBe(text);
    const field = talk()?.querySelector('textarea');
    await expect.poll(() => document.activeElement).toBe(field);

    const key = `wf-agents.console-quote.${item.number}`;
    localStorage.removeItem(key);
    draw(item, page, source);
    await expect.poll(() => quotedIn(talk())).toBe('');
    expect(isOpen(talk())).toBe(true);
    expect(document.activeElement).toBe(field);
  });

  it('keeps a words box folded and the focus in place when another view restores a quote there', async () => {
    const asking = 'research_words';
    const restored = 'deep_research_words';
    const { item, page: base } = agentsItem([
      { to: { kind: 'cell', cell: 'research' }, cell: 'research', refused: null },
      { to: { kind: 'cell', cell: 'deep_research' }, cell: 'deep_research', refused: null },
    ]);
    const page = { ...base, outline: { ...base.outline, card: [...base.outline.card, asking, restored] } };
    localStorage.setItem(FOLDED, JSON.stringify([restored]));
    const { host } = draw(item, page);
    const first = () => sectionNamed(host, asking);
    const second = () => sectionNamed(host, restored);
    const head = second()?.querySelector<HTMLButtonElement>('.cw-fold-head');
    expect(head?.getAttribute('aria-expanded')).toBe('false');
    if (!isOpen(first())) first()?.querySelector<HTMLButtonElement>('.cw-fold-head')?.click();
    const discuss = () => host.querySelector<HTMLButtonElement>(`button[title="${INTO_WORDS}"]`);
    await expect.poll(discuss).not.toBeNull();
    await expect.poll(() => isOpen(first())).toBe(true);
    discuss()?.click();
    await expect.poll(() => quotedIn(first())).toContain('What of holds?');
    const field = first()?.querySelector('textarea');
    await expect.poll(() => document.activeElement).toBe(field);

    const kept = { text: 'A passage kept for another cell', to: { to: 'words', block: restored } };
    localStorage.setItem(`wf-agents.console-quote.${item.number}`, JSON.stringify(kept));
    draw(item, page);
    await expect.poll(() => quotedIn(first())).toBe('');
    await nextFrame();
    expect({ open: isOpen(second()), hasFocus: document.activeElement === field }).toEqual({ open: false, hasFocus: true });
    expect(JSON.parse(localStorage.getItem(FOLDED) ?? '[]')).toContain(restored);

    head?.click();
    await expect.poll(() => quotedIn(second())).toBe(kept.text);
  });

  it('keeps a different saved quote when the page moves its own quote to the talk', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const { host, redraw } = draw(item, page);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe(text);
    const key = `wf-agents.console-quote.${item.number}`;
    const kept = { text: 'A passage another tab kept', to: { to: 'talk' } };
    localStorage.setItem(key, JSON.stringify(kept));
    redraw(item, { ...page, speaking: [] });
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual(kept);
  });

  it('saves the moved box when the item is reopened after a refused read', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const { host, redraw } = draw(item, page);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe(text);
    const key = `wf-agents.console-quote.${item.number}`;

    refuseQuoteStore({ read: true, write: false });
    redraw(item, { ...page, speaking: [] });
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    vi.restoreAllMocks();
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual({ text, to: { to: 'agents' } });

    unmountWindow();
    const reopened = draw(item, page);
    await expect.poll(() => quotedIn(sectionNamed(reopened.host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual({ text, to: { to: 'talk' } });

    unmountWindow();
    forgetQuotesOfPage();
    const reloaded = draw(item, page);
    await expect.poll(() => quotedIn(sectionNamed(reloaded.host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(quotedIn(sectionNamed(reloaded.host, WINDOW_SECTIONS.agents))).toBe('');
  });

  it('keeps a different saved quote when the item is reopened after a refused read during a move', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const { host, redraw } = draw(item, page);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe(text);

    refuseQuoteStore({ read: true, write: false });
    redraw(item, { ...page, speaking: [] });
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    const key = `wf-agents.console-quote.${item.number}`;
    const kept = { text: 'A passage another tab kept', to: { to: 'talk' } };
    localStorage.setItem(key, JSON.stringify(kept));
    vi.restoreAllMocks();

    unmountWindow();
    const reopened = draw(item, page);
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual(kept);
    await expect.poll(() => quotedIn(sectionNamed(reopened.host, WINDOW_SECTIONS.talk))).toBe(kept.text);
  });

  it('keeps the quote in its box when the item is drawn again', async () => {
    const { item, page, source } = architect();
    const first = draw(item, page, source);
    const text = await quoteBody(first.host);
    await expect.poll(() => quotedIn(sectionNamed(first.host, WINDOW_SECTIONS.talk))).toBe(text);
    // What is kept is the text and the box alone: no number of a press is written with it.
    expect(JSON.parse(localStorage.getItem(`wf-agents.console-quote.${item.number}`) ?? 'null')).toEqual({ text, to: { to: 'talk' } });
    unmountWindow();
    const second = draw(item, page, source);
    await expect.poll(() => quotedIn(sectionNamed(second.host, WINDOW_SECTIONS.talk))).toBe(text);
  });

  it('says on the Quote button, when pointed at, the box the quote goes into', async () => {
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    await select(host);
    expect(offerOf(host)?.title).toBe('Quote it in the box to the architect');
  });

  it('says on the Quote button, when pointed at, that it goes into Agents where Agents draws its box', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const { host } = draw(item, page);
    await select(host);
    expect(offerOf(host)?.title).toBe('Quote it in the box of Agents');
  });

  it('sends the quote with the words typed under it, and takes the quote once it is sent', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    const { host } = draw(item, page, source, said);
    const text = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe(text);
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    expect(said[0].text).toBe(quoted(text, 'Keep this'));
    // Check the accepted message itself, whose number the send fixture returns.
    const echo = () => talk().querySelector('.cw-message-owner[data-talk="3"] .cw-md');
    await expect.poll(echo).not.toBeNull();
    const quote = echo()?.firstElementChild;
    expect(quote?.tagName).toBe('BLOCKQUOTE');
    expect(quote?.textContent?.replace(/\s+/g, ' ').trim()).toBe(text.replace(/\s+/g, ' ').trim());
    expect(quote?.nextElementSibling?.tagName).toBe('P');
    expect(quote?.nextElementSibling?.textContent).toBe('Keep this');
    await expect.poll(() => talk().querySelector('.cw-quoted')).toBeNull();
  });

  it('takes the quote off with its mark, and sends the words alone', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    const { host } = draw(item, page, source, said);
    const text = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe(text);
    (talk().querySelector('.cw-unquote') as HTMLButtonElement).click();
    await expect.poll(() => talk().querySelector('.cw-quoted')).toBeNull();
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Only these');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    expect(said[0].text).toBe('Only these');
  });

  // The answer on quote-form-in-message puts one marker before each line of a quoted passage.
  it('sends a restored quote with one marker per CRLF line', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    localStorage.setItem(`wf-agents.console-quote.${item.number}`, JSON.stringify({
      text: 'First line\r\nSecond line',
      to: { to: 'talk' },
    }));
    const { host } = draw(item, page, source, said);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe('First line\r\nSecond line');
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    expect(said[0].text.replace(/\r\n/g, '\n')).toBe('> First line\n> Second line\n\nKeep this');
  });

  it("keeps a quote pressed while the talk's send is under way, once that send is taken", async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    // The engine's answer to the send comes late: the send is under way until `release` is called.
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const { host } = draw(item, page, source, said, hold);
    const first = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe(first);
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    expect(said[0].text).toBe(quoted(first, 'Keep this'));
    // Another passage is quoted while that send waits; the quote it replaces was the one sent, not this one.
    const lastLeaf = [...host.querySelectorAll<HTMLElement>('.cw-body *')]
      .filter((e) => e.children.length === 0 && (e.textContent ?? '').trim() !== '')
      .at(-1);
    const second = await select(host, lastLeaf);
    expect(second).not.toBe(first);
    (offerOf(host) as HTMLButtonElement).click();
    await expect.poll(() => quotedIn(talk())).toBe(second);
    release();
    // The send is taken when its words leave the box, which happens in the same change as the take of the quote. The
    // box's own text is not used for this: a controlled textarea keeps what is typed as its text, so it reads the same
    // before the send is taken.
    const box = () => talk().querySelector('textarea') as HTMLTextAreaElement;
    await expect.poll(() => box().value).toBe('');
    expect(quotedIn(talk())).toBe(second);
    // The message sent is drawn in the talk with the quote it was sent with.
    await expect.poll(() => talk().textContent ?? '').toContain('Keep this');
    expect(talk().textContent ?? '').toContain(first.split('\n')[0]);
  });

  it("goes into the talk's box when Discuss takes a question on an item with no Agents box, where its cell has no box of words", async () => {
    const { item, page } = agentsItem([]);
    const { host } = draw(item, page);
    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    discuss()?.click();
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toContain('What of holds?');
    expect(sectionNamed(host, WINDOW_SECTIONS.agents)?.querySelector('textarea') ?? null).toBeNull();
  });

  // The answer on discuss-without-agents-box places the question in the talk and focuses its box.
  it('opens and focuses the talk for Discuss on an architect item where P1 cannot take words', async () => {
    const { item, page, source } = architect();
    localStorage.setItem(FOLDED, JSON.stringify([WINDOW_SECTIONS.talk]));
    const { host } = draw(item, { ...page, speaking: [] }, source);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    expect(isOpen(talk())).toBe(false);
    expect(sectionNamed(host, WINDOW_SECTIONS.agents)).toBeUndefined();
    expect(sectionNamed(host, 'Policy')?.querySelector('textarea') ?? null).toBeNull();
    discuss()?.click();
    await expect.poll(() => quotedIn(talk())).toContain('Is the work to follow this draft of the policy?');
    await expect.poll(() => document.activeElement).toBe(talk()?.querySelector('textarea'));
  });

  it('keeps a quote pressed during the send of a restored quote, once that send is taken', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    // The current record stores the text and box. The test sends that quote before pressing a replacement.
    const key = `wf-agents.console-quote.${item.number}`;
    const kept = { text: 'A passage kept from before', to: { to: 'talk' } };
    localStorage.setItem(key, JSON.stringify(kept));
    const { host } = draw(item, page, source, said, hold);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe(kept.text);
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    expect(said[0].text).toBe(quoted(kept.text, 'Keep this'));
    const replacement = await quoteBody(host);
    await expect.poll(() => quotedIn(talk())).toBe(replacement);
    release();
    await expect.poll(() => (talk().querySelector('textarea') as HTMLTextAreaElement).value).toBe('');
    expect(quotedIn(talk())).toBe(replacement);
  });

  it('keeps a quote pressed during the send of a quote an earlier page kept with a press number, once that send is taken', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    // A quote as an earlier build of the window kept it: its value holds the number of the press it was made by, as well as
    // the text and the box. The number is 1, the number the first press of a page gets. The window does not read it, so the
    // restored quote and a press made later in this page never share a number, and the send does not take the press.
    const key = `wf-agents.console-quote.${item.number}`;
    localStorage.setItem(key, JSON.stringify({ text: 'A passage kept from before', to: { to: 'talk' }, pressed: 1 }));
    const { host } = draw(item, page, source, said, hold);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe('A passage kept from before');
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    const third = await select(host);
    (offerOf(host) as HTMLButtonElement).click();
    await expect.poll(() => quotedIn(talk())).toBe(third);
    release();
    await expect.poll(() => (talk().querySelector('textarea') as HTMLTextAreaElement).value).toBe('');
    expect(quotedIn(talk())).toBe(third);
  });

  it('takes the quote once its send is taken, where the browser refuses to read and to keep the quote', async () => {
    refuseQuoteStore({ read: true, write: true });
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    const { host } = draw(item, page, source, said);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    const first = await quoteBody(host);
    await expect.poll(() => quotedIn(talk())).toBe(first);
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    expect(said[0].text).toBe(quoted(first, 'Keep this'));
    // The page's copy of the quote is the only one: the take clears it, and the box shows no quote afterwards.
    await expect.poll(() => quotedIn(talk())).toBe('');
    expect(talk().textContent ?? '').toContain('Keep this');
  });

  it("keeps another tab's quote when a send is taken and the store refuses to read it", async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const { host } = draw(item, page, source, said, hold);
    const sent = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    const box = () => talk().querySelector('textarea') as HTMLTextAreaElement;
    await expect.poll(() => quotedIn(talk())).toBe(sent);
    type(box(), 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said[0]?.text).toBe(quoted(sent, 'Keep this'));
    const key = `wf-agents.console-quote.${item.number}`;
    const kept = { text: 'A passage another tab kept', to: { to: 'talk' } };
    localStorage.setItem(key, JSON.stringify(kept));
    const getItem = Storage.prototype.getItem;
    refuseQuoteStore({ read: true, write: false });
    release();
    await expect.poll(() => box().value).toBe('');
    await expect.poll(() => quotedIn(talk())).toBe('');
    // Use the original read to check what stayed in storage while the page was refused a read.
    expect(JSON.parse(getItem.call(localStorage, key) ?? 'null')).toEqual(kept);
    vi.restoreAllMocks();
    unmountWindow();
    const reopened = draw(item, page, source);
    await expect.poll(() => quotedIn(sectionNamed(reopened.host, WINDOW_SECTIONS.talk))).toBe(kept.text);
  });

  it('does not restore a sent quote after the browser can read the store again', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const { host } = draw(item, page, source, said, hold);
    const text = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe(text);
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said[0]?.text).toBe(quoted(text, 'Keep this'));
    const key = `wf-agents.console-quote.${item.number}`;
    const stored = localStorage.getItem(key);
    expect(stored).not.toBeNull();
    const getItem = Storage.prototype.getItem;
    refuseQuoteStore({ read: true, write: false });
    release();
    await expect.poll(() => quotedIn(talk())).toBe('');
    expect(getItem.call(localStorage, key)).toBe(stored);
    vi.restoreAllMocks();
    unmountWindow();
    const reopened = draw(item, page, source);
    expect(quotedIn(sectionNamed(reopened.host, WINDOW_SECTIONS.talk))).toBe('');
    expect(localStorage.getItem(key)).toBeNull();
  });

  it('keeps a quote in its box while the page fails to read, and moves nothing', async () => {
    const reading = agentsItem(SPEAKING);
    const { host, redraw } = draw(reading.item, reading.page);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe(text);
    // The page cannot be read: the box is not known to be gone, so the quote is not moved.
    redraw(reading.item, { failed: 'the engine did not answer' });
    redraw(reading.item, reading.page);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe(text);
    expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('');
  });

  it("moves a quote held for the words of a card to the talk when their box goes", async () => {
    const { item, page, source } = architect();
    const { host, redraw } = draw(item, page, source);
    // Discuss on the architect's question quotes it into the box of P1's words, which the card draws in its Policy section.
    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    discuss()?.click();
    // On a failure, what Policy and the talk show is in the message, to say where the quote went.
    const shown = () =>
      `Policy: ${sectionNamed(host, 'Policy')?.textContent ?? 'none'} | talk: ${sectionNamed(host, WINDOW_SECTIONS.talk)?.textContent ?? 'none'}`;
    await expect.poll(() => shown()).toContain('Is the work to follow this draft of the policy?');
    const text = quotedIn(sectionNamed(host, 'Policy'));
    expect(text).toContain('Is the work to follow this draft of the policy?');
    // P1 is reached by no line now: the words box goes, and the quote goes with the owner's eye to the talk's box.
    redraw(item, { ...page, speaking: [] });
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(quotedIn(sectionNamed(host, 'Policy'))).toBe('');
    // A move asks for no focus: the words box it left was holding the focus, and no box takes it now.
    await nextFrame();
    expect(document.activeElement?.tagName).not.toBe('TEXTAREA');
  });

  it('goes into Agents, and not into the talk, when Discuss takes a question whose cell has its words refused while Agents draws its box', async () => {
    const { item, page } = agentsItemWithRefusedWords();
    const { host } = draw(item, page);
    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    await expect.poll(() => sectionNamed(host, WINDOW_SECTIONS.agents) !== undefined).toBe(true);
    discuss()?.click();
    // Discuss quotes the question as a message does: its sentence, then each option's label (`quoteOf`).
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe('What of holds?\nKeep it\nDrop it');
    expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('');
  });

  it('keeps a quote of an item in the page where the browser refuses to read the quote, once the item is drawn again', async () => {
    refuseQuoteStore({ read: true, write: true });
    const { item, page, source } = architect();
    const first = draw(item, page, source);
    const text = await quoteBody(first.host);
    await expect.poll(() => quotedIn(sectionNamed(first.host, WINDOW_SECTIONS.talk))).toBe(text);
    unmountWindow();
    const { host } = draw(item, page, source);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
  });

  it('keeps a quote of an item in the page where the browser refuses to save the quote, once the item is drawn again', async () => {
    refuseQuoteStore({ read: false, write: true });
    const { item, page, source } = architect();
    const first = draw(item, page, source);
    const text = await quoteBody(first.host);
    await expect.poll(() => quotedIn(sectionNamed(first.host, WINDOW_SECTIONS.talk))).toBe(text);
    unmountWindow();
    const { host } = draw(item, page, source);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
  });

  it('takes away a kept quote whose box is none the window draws, and shows no quote', async () => {
    const { item, page, source } = architect();
    const key = `wf-agents.console-quote.${item.number}`;
    localStorage.setItem(key, JSON.stringify({ text: 'A passage kept from before', to: { to: 'nowhere' } }));
    const { host } = draw(item, page, source);
    await expect.poll(() => localStorage.getItem(key)).toBeNull();
    expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('');
  });

  it('takes away a kept value that is no quote, and shows no quote, whatever it holds', async () => {
    // What a page of another version, or a hand, may have left under the key. Each value is taken away, and no quote shown.
    const kept = [
      'a passage kept as no JSON',
      'null',
      '7',
      '["a passage kept in a list"]',
      JSON.stringify({ text: 3, to: { to: 'talk' } }),
      JSON.stringify({ text: 'A passage kept from before', to: null }),
      JSON.stringify({ text: 'A passage kept from before', to: 'talk' }),
      JSON.stringify({ text: 'A passage kept from before', to: { to: 'words' } }),
      JSON.stringify({ text: 'A passage kept from before', to: { to: 'words', block: 4 } }),
    ];
    for (const value of kept) {
      const { item, page, source } = architect();
      const key = `wf-agents.console-quote.${item.number}`;
      forgetQuotesOfPage();
      localStorage.setItem(key, value);
      const { host } = draw(item, page, source);
      await expect.poll(() => localStorage.getItem(key)).toBeNull();
      expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('');
      unmountWindow();
    }
  });

  it('moves a kept quote held for a words block the card does not have to the talk', async () => {
    const { item, page, source } = architect();
    const key = `wf-agents.console-quote.${item.number}`;
    const held = { text: 'A passage kept from before', to: { to: 'words', block: 'no_such_block' } };
    localStorage.setItem(key, JSON.stringify(held));
    const { host } = draw(item, page, source);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('A passage kept from before');
    expect(quotedIn(sectionNamed(host, 'Policy'))).toBe('');
  });

  it('says on the Discuss button, when pointed at, the box the question goes into', async () => {
    const discussOf = (host: HTMLElement) =>
      [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    // An item with no Agents box: the question goes into the talk's box.
    const plain = agentsItem([]);
    const a = draw(plain.item, plain.page);
    await expect.poll(() => discussOf(a.host)?.title ?? '').toBe(QUOTE_WORDS.intoTalk);
    unmountWindow();
    // An item whose Agents box is drawn: the question goes into Agents.
    const withAgents = agentsItem(SPEAKING);
    const b = draw(withAgents.item, withAgents.page);
    await expect.poll(() => discussOf(b.host)?.title ?? '').toBe(QUOTE_WORDS.intoAgents);
    unmountWindow();
    // The architect's question: it goes into the box of the words of P1, which the card draws.
    const { item, page, source } = architect();
    const c = draw(item, page, source);
    await expect.poll(() => discussOf(c.host)?.title ?? '').toBe(INTO_WORDS);
  });

  it('clears the quote of a send the engine takes after the owner went to another item and came back', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const { host, redraw } = draw(item, page, source, said, hold);
    const text = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe(text);
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    // The owner sends, goes to another item, and comes back before the engine takes the message.
    const other = agentsItem(SPEAKING);
    redraw(other.item, other.page);
    await expect.poll(() => host.querySelector('.cw-body')?.textContent?.trim() ?? '').not.toBe('');
    redraw(item, page);
    await expect.poll(() => quotedIn(talk())).toBe(text);
    release();
    // The message is taken, so the quote it was sent with is taken off the item it was sent from, and not shown there.
    await expect.poll(() => localStorage.getItem(`wf-agents.console-quote.${item.number}`)).toBeNull();
    expect(quotedIn(talk())).toBe('');
  });

  it('keeps a quote another tab of the browser kept during a send, once that send is taken', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const { host } = draw(item, page, source, said, hold);
    const text = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe(text);
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    // Another tab of the browser keeps a quote of this item while the send waits. That tab writes the store only: this
    // page's copy holds the quote that was sent.
    const key = `wf-agents.console-quote.${item.number}`;
    const kept = { text: 'A passage another tab kept', to: { to: 'talk' } };
    localStorage.setItem(key, JSON.stringify(kept));
    release();
    const box = () => talk().querySelector('textarea') as HTMLTextAreaElement;
    await expect.poll(() => box().value).toBe('');
    await expect.poll(() => quotedIn(talk())).toBe('');
    // The send took the quote it was sent with from this page, and not the one the other tab kept.
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual(kept);
  });

  it("clears the quote from Agents' box once its send is taken, after the owner went to another item and came back", async () => {
    const { item, page } = agentsItem(SPEAKING);
    const acted: unknown[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const { host, redraw } = draw(item, page, FIXTURES, [], Promise.resolve(), acted, hold);
    const text = await quoteBody(host);
    const agents = () => sectionNamed(host, WINDOW_SECTIONS.agents) as HTMLElement;
    await expect.poll(() => quotedIn(agents())).toBe(text);
    type(agents().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(agents()).disabled).toBe(false);
    sendOf(agents()).click();
    await expect.poll(() => acted.length).toBe(1);
    // The owner sends to Agents, goes to another item, and comes back before the engine takes the message. The other item
    // has another number: a window drawn for an item with the same number is not replaced, so it would not go away.
    const other = architect();
    redraw(other.item, other.page);
    await expect.poll(() => host.querySelector('.cw-body')?.textContent?.trim() ?? '').not.toBe('');
    redraw(item, page);
    await expect.poll(() => quotedIn(agents())).toBe(text);
    release();
    // The message is taken, so the quote it was sent with is taken off and not shown in Agents' box.
    await expect.poll(() => localStorage.getItem(`wf-agents.console-quote.${item.number}`)).toBeNull();
    expect(quotedIn(agents())).toBe('');
  });

  it('takes a quote that moved to the talk while its send waited', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const acted: unknown[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const { host, redraw } = draw(item, page, FIXTURES, [], Promise.resolve(), acted, hold);
    const text = await quoteBody(host);
    const agents = () => sectionNamed(host, WINDOW_SECTIONS.agents) as HTMLElement;
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    await expect.poll(() => quotedIn(agents())).toBe(text);
    type(agents().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(agents()).disabled).toBe(false);
    sendOf(agents()).click();
    await expect.poll(() => acted.length).toBe(1);
    const without = { ...page, speaking: [] };
    redraw(item, without);
    await expect.poll(() => quotedIn(talk())).toBe(text);
    release();
    await expect.poll(() => quotedIn(talk())).toBe('');
    expect(localStorage.getItem(`wf-agents.console-quote.${item.number}`)).toBeNull();
    unmountWindow();
    const reopened = draw(item, without);
    expect(quotedIn(sectionNamed(reopened.host, WINDOW_SECTIONS.talk))).toBe('');
  });

  it('replaces the quote held for a box with the passage pressed next, and sends only that one', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    const { host } = draw(item, page, source, said);
    const first = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe(first);
    // Another passage is quoted with no send under way: it takes the place of the first, which is no longer in the box.
    const lastLeaf = [...host.querySelectorAll<HTMLElement>('.cw-body *')]
      .filter((e) => e.children.length === 0 && (e.textContent ?? '').trim() !== '')
      .at(-1);
    const second = await select(host, lastLeaf);
    expect(second).not.toBe(first);
    (offerOf(host) as HTMLButtonElement).click();
    await expect.poll(() => quotedIn(talk())).toBe(second);
    expect(talk().querySelectorAll('.cw-quoted')).toHaveLength(1);
    expect(talk().textContent ?? '').not.toContain(first.split('\n')[0]);
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk()).disabled).toBe(false);
    sendOf(talk()).click();
    await expect.poll(() => said.length).toBe(1);
    expect(said[0].text).toBe(quoted(second, 'Keep this'));
  });

  // Decision an-item-holds-one-quote applies when both boxes stay available after the new quote.
  it('replaces the quote in the card words box when Quote puts a new passage in the talk', async () => {
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    const policy = () => sectionNamed(host, 'Policy');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    discuss()?.click();
    await expect.poll(() => quotedIn(policy())).toContain('Is the work to follow this draft of the policy?');
    const first = quotedIn(policy());
    const next = await quoteBody(host);
    expect(next).not.toBe(first);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(next);
    expect(policy()?.querySelector('textarea')).toBeInstanceOf(HTMLTextAreaElement);
    expect(quotedIn(policy())).toBe('');
    expect(JSON.parse(localStorage.getItem(`wf-agents.console-quote.${item.number}`) ?? 'null')).toEqual({
      text: next,
      to: { to: 'talk' },
    });
  });

  it('does not restore a replaced quote after the browser refused to save its replacement', async () => {
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    const first = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    await expect.poll(() => quotedIn(talk())).toBe(first);
    const key = `wf-agents.console-quote.${item.number}`;
    const saved = localStorage.getItem(key);
    expect(JSON.parse(saved ?? 'null')).toEqual({ text: first, to: { to: 'talk' } });

    refuseQuoteStore({ read: false, write: true });
    const lastLeaf = [...host.querySelectorAll<HTMLElement>('.cw-body *')]
      .filter((e) => e.children.length === 0 && (e.textContent ?? '').trim() !== '')
      .at(-1);
    const replacement = await select(host, lastLeaf);
    expect(replacement).not.toBe(first);
    (offerOf(host) as HTMLButtonElement).click();
    await expect.poll(() => quotedIn(talk())).toBe(replacement);
    expect(localStorage.getItem(key)).toBe(saved);
    (talk()?.querySelector('.cw-unquote') as HTMLButtonElement).click();
    await expect.poll(() => quotedIn(talk())).toBe('');
    expect(localStorage.getItem(key)).toBe(saved);

    vi.restoreAllMocks();
    unmountWindow();
    const reopened = draw(item, page, source);
    expect(quotedIn(sectionNamed(reopened.host, WINDOW_SECTIONS.talk))).toBe('');
    expect(localStorage.getItem(key)).toBeNull();
  });

  it('keeps the quote in its box when the owner goes to another item and comes back', async () => {
    const { item, page, source } = architect();
    const { host, redraw } = draw(item, page, source);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    const other = agentsItem([]);
    redraw(other.item, other.page);
    await expect.poll(() => host.querySelector('.cw-body')?.textContent?.trim() ?? '').not.toBe('');
    expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('');
    redraw(item, page);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
  });

  it("keeps a quote held for Agents in Agents' box when the item is drawn again", async () => {
    const { item, page } = agentsItem(SPEAKING);
    const first = draw(item, page);
    const text = await quoteBody(first.host);
    await expect.poll(() => quotedIn(sectionNamed(first.host, WINDOW_SECTIONS.agents))).toBe(text);
    unmountWindow();
    const second = draw(item, page);
    await expect.poll(() => quotedIn(sectionNamed(second.host, WINDOW_SECTIONS.agents))).toBe(text);
    expect(quotedIn(sectionNamed(second.host, WINDOW_SECTIONS.talk))).toBe('');
  });

  it("opens an Agents section folded at its start, and puts the focus in its box, when Quote is pressed", async () => {
    localStorage.setItem(FOLDED, JSON.stringify([WINDOW_SECTIONS.agents]));
    const { item, page } = agentsItem(SPEAKING);
    const { host } = draw(item, page);
    const text = await quoteBody(host);
    const agents = () => sectionNamed(host, WINDOW_SECTIONS.agents);
    await expect.poll(() => quotedIn(agents())).toBe(text);
    expect(isOpen(agents())).toBe(true);
    expect(agents()?.querySelector('textarea')).toBe(document.activeElement);
  });

  it('keeps a quote held for Agents where the page is not yet read, and shows it once the page is read', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const key = `wf-agents.console-quote.${item.number}`;
    localStorage.setItem(key, JSON.stringify({ text: 'A passage kept from before', to: { to: 'agents' } }));
    // The page is still being read: no box is known to be gone, so the quote is neither moved nor shown in the talk.
    const { host, redraw } = draw(item, null);
    await nextFrame();
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual({ text: 'A passage kept from before', to: { to: 'agents' } });
    expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('');
    redraw(item, page);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.agents))).toBe('A passage kept from before');
    expect(quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('');
  });

  it('keeps a quote held for the words of a card in its box when the item is drawn again', async () => {
    const { item, page, source } = architect();
    const first = draw(item, page, source);
    const discuss = () => [...first.host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    discuss()?.click();
    await expect.poll(() => quotedIn(sectionNamed(first.host, 'Policy'))).toContain('Is the work to follow this draft of the policy?');
    const text = quotedIn(sectionNamed(first.host, 'Policy'));
    unmountWindow();
    const second = draw(item, page, source);
    await expect.poll(() => quotedIn(sectionNamed(second.host, 'Policy'))).toBe(text);
    expect(quotedIn(sectionNamed(second.host, WINDOW_SECTIONS.talk))).toBe('');
  });

  it('sends a quote held for the words of a card with the words typed under it, and takes the quote once it is sent', async () => {
    const { item, page, source } = architect();
    const acted: unknown[] = [];
    const { host } = draw(item, page, source, [], Promise.resolve(), acted);
    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    discuss()?.click();
    const policy = () => sectionNamed(host, 'Policy') as HTMLElement;
    await expect.poll(() => quotedIn(policy())).toContain('Is the work to follow this draft of the policy?');
    const text = quotedIn(policy());
    type(policy().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(policy()).disabled).toBe(false);
    sendOf(policy()).click();
    await expect.poll(() => acted.length).toBe(1);
    expect(acted[0]).toMatchObject({ kind: 'say', words: quoted(text, 'Keep this') });
    await expect.poll(() => policy().querySelector('.cw-quoted')).toBeNull();
    expect(localStorage.getItem(`wf-agents.console-quote.${item.number}`)).toBeNull();
  });
});
