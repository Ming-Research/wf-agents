// In Chromium, selection and Discuss place one passage in the item's draft.
// Quoting keeps the intended recipient. A refused send or a disappearing line
// leaves the quote and draft intact. A completed send clears only its own quote.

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
import { QUOTE_WORDS, TALK_WORDS, WINDOW_SECTIONS } from '../works/words';
import type { Item, Speaking, WorkPage } from '../works-api';
import { architectPage, pagesOf } from './architect.fixtures';
import { storedDraft } from './drafts';
import { FLOW, fixtureItems } from './fixtures';
import { forgetQuotesOfPage, ItemPanel, type PageState } from './ItemWindow';
import { talkOf } from './talk';

/// The key where the console keeps which sections start folded (`parts.tsx`).
const FOLDED = 'console-window-folded';
/// The section of the owner's words to the cells that the conversation replaced: no window draws it, nor a box in it.
const AGENTS = 'Agents';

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

/// Hold an item send open while the owner changes the draft, opens another window or leaves the item.
function draw(
  item: Item,
  page: Given,
  source = FIXTURES,
  said: { text: string }[] = [],
  hold: Promise<void> = Promise.resolve(),
  acted: unknown[] = [],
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
                return null;
              }}
              loadTalk={async (n) => {
                const root = shown.work.flow === 'architect';
                const lines = shownPage && 'summary' in shownPage ? shownPage.speaking ?? [] : [];
                return {
                  ...talkOf(n, '', null, []), root, seen: shown.work.seen ?? 0, total: 0, earlier: 0,
                  recipients: ['architect', ...lines.flatMap((s) =>
                    !root && s.to.kind === 'line' && s.cell !== null ? [s.to.line] : [])],
                };
              }}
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

/// The Send button of a section's box for this recipient, where it is drawn.
const sendOf = (section: HTMLElement, role: string): HTMLButtonElement | undefined =>
  [...section.querySelectorAll<HTMLButtonElement>('.cw-compose .write-line button')]
    .find((b) => b.textContent === TALK_WORDS.sendTo(role));

/// The recipient whose Send button Enter presses, or '' where Enter sends nowhere.
function enterGoesTo(host: HTMLElement): string {
  const marked = host.querySelector<HTMLButtonElement>('.cw-compose .write-line button[data-keys]');
  return marked === null ? '' : (marked.textContent ?? '').replace(TALK_WORDS.sendTo(''), '');
}

/// The recipient the item's draft keeps as chosen last, or '' where it keeps none.
function keptRecipient(item: number): string {
  const kept = storedDraft(localStorage, `wf-agents.console-recipient.${item}`).text;
  return kept === '' ? '' : (JSON.parse(kept) as { role: string }).role;
}

/// Keeps `role` as the recipient of the item's draft chosen last, as a press of its Send button does, before the window
/// is drawn.
function chosenBefore(item: number, role: string) {
  localStorage.setItem(`wf-agents.console-recipient.${item}`, JSON.stringify({ key: `wf-agents.console-talk.${item}`, role }));
}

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
    expect(sectionNamed(host, AGENTS)).toBeUndefined();

    expect(sectionNamed(host, WINDOW_SECTIONS.talk)?.querySelector('textarea')).not.toBeNull();
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
  });

  it('keeps the chosen line when Quote prepares the item draft', async () => {
    const { item, page } = agentsItem(SPEAKING);
    chosenBefore(item.number, 'builder');
    const { host } = draw(item, page);
    await expect.poll(() => enterGoesTo(host)).toBe('builder');
    const text = await quoteBody(host);
    expect(text).not.toBe('');
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(enterGoesTo(host)).toBe('builder');
    expect(host.querySelectorAll('.cw-quoted')).toHaveLength(1);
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
    expect(sectionNamed(host, AGENTS)?.querySelector('textarea') ?? null).toBeNull();
  });

  it('keeps a line unavailable after it disappears and returns until the owner presses a Send button', async () => {
    const { item, page } = agentsItem(SPEAKING);
    chosenBefore(item.number, 'builder');
    const said: { text: string }[] = [];
    const { host, redraw } = draw(item, page, FIXTURES, said);
    await expect.poll(() => enterGoesTo(host)).toBe('builder');
    const text = await quoteBody(host);
    const section = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    await expect.poll(() => quotedIn(section())).toBe(text);
    const field = section()?.querySelector('textarea');
    await expect.poll(() => document.activeElement).toBe(field);
    const later = (seen: number, speaking: Speaking[]) => {
      const work = { ...item.work, seen };
      redraw({ ...item, work }, { ...page, speaking, summary: work });
    };
    const seen = item.work.seen ?? 0;
    later(seen + 1, []);
    await expect.poll(() => sendOf(section() as HTMLElement, 'builder')).toBeUndefined();
    expect(enterGoesTo(host)).toBe('');
    expect(section()?.querySelector('[role="alert"]')?.textContent).toContain('builder');
    expect(quotedIn(section())).toBe(text);
    expect(document.activeElement).toBe(field);
    later(seen + 2, SPEAKING);
    await expect.poll(() => sendOf(section() as HTMLElement, 'builder')).toBeDefined();
    // The line is back, and still Enter waits for a press: the words go to it only once the owner says so.
    expect(enterGoesTo(host)).toBe('');
    expect(quotedIn(section())).toBe(text);
    type(field as HTMLTextAreaElement, 'Check it');
    await expect.poll(() => sendOf(section() as HTMLElement, 'builder')?.disabled).toBe(false);
    sendOf(section() as HTMLElement, 'builder')!.click();
    await expect.poll(() => said[0]).toMatchObject({ to: 'builder', text: quoted(text, 'Check it') });
    expect(section()?.querySelector('[role="alert"]')).toBeNull();
  });

  it('updates the quote in another view without taking focus from the reader', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const visible = draw(item, page);
    const hidden = draw(item, page);
    hidden.redraw(item, page, false);
    const text = await quoteBody(visible.host);
    const talk = () => sectionNamed(visible.host, WINDOW_SECTIONS.talk);
    await expect.poll(() => quotedIn(talk())).toBe(text);
    await expect.poll(() => quotedIn(sectionNamed(hidden.host, WINDOW_SECTIONS.talk))).toBe(text);
    const head = talk()?.querySelector<HTMLButtonElement>('.cw-fold-head');
    head?.focus();
    hidden.redraw(item, { ...page, speaking: [] }, false);
    expect(quotedIn(talk())).toBe(text);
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

  it('keeps the current choice and focus when a view restores an old cell quote', async () => {
    const { item, page } = agentsItem(SPEAKING);
    chosenBefore(item.number, 'builder');
    const { host } = draw(item, page);
    await expect.poll(() => enterGoesTo(host)).toBe('builder');
    await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    const field = talk()?.querySelector('textarea');
    await expect.poll(() => document.activeElement).toBe(field);
    const kept = { text: 'A passage kept for another cell', to: { to: 'words', block: 'deep_research_words' } };
    localStorage.setItem('wf-agents.console-quote.' + item.number, JSON.stringify(kept));
    draw(item, page);
    await expect.poll(() => quotedIn(talk())).toBe(kept.text);
    expect(enterGoesTo(host)).toBe('builder');
    expect(document.activeElement).toBe(field);
  });

  it('keeps a different saved quote when the recipient disappears', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const { host, redraw } = draw(item, page);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    const key = `wf-agents.console-quote.${item.number}`;
    const kept = { text: 'A passage another tab kept', to: { to: 'talk' } };
    localStorage.setItem(key, JSON.stringify(kept));
    redraw(item, { ...page, speaking: [] });
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual(kept);
  });

  it('retains the item quote after a refused read and a reload', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const { host, redraw } = draw(item, page);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    const key = `wf-agents.console-quote.${item.number}`;

    refuseQuoteStore({ read: true, write: false });
    redraw(item, { ...page, speaking: [] });
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    vi.restoreAllMocks();
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual({ text, to: { to: 'item' } });

    unmountWindow();
    const reopened = draw(item, page);
    await expect.poll(() => quotedIn(sectionNamed(reopened.host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual({ text, to: { to: 'item' } });

    unmountWindow();
    forgetQuotesOfPage();
    const reloaded = draw(item, page);
    await expect.poll(() => quotedIn(sectionNamed(reloaded.host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(quotedIn(sectionNamed(reloaded.host, AGENTS))).toBe('');
  });

  it('restores a different saved quote when the item reopens after a refused read', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const { host, redraw } = draw(item, page);
    const text = await quoteBody(host);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);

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
    expect(JSON.parse(localStorage.getItem(`wf-agents.console-quote.${item.number}`) ?? 'null')).toEqual({ text, to: { to: 'item' } });
    unmountWindow();
    const second = draw(item, page, source);
    await expect.poll(() => quotedIn(sectionNamed(second.host, WINDOW_SECTIONS.talk))).toBe(text);
  });

  it('says on the Quote button, when pointed at, the box the quote goes into', async () => {
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    await select(host);
    expect(offerOf(host)?.title).toBe('Quote this passage in the item draft and keep its recipient');
  });

  it('tells the owner that Quote keeps the recipient even with multiple choices', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const { host } = draw(item, page);
    await select(host);
    expect(offerOf(host)?.title).toBe('Quote this passage in the item draft and keep its recipient');
  });

  it('sends the quote with the words typed under it, and takes the quote once it is sent', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    const { host } = draw(item, page, source, said);
    const text = await quoteBody(host);
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(talk())).toBe(text);
    type(talk().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    expect(sectionNamed(host, AGENTS)?.querySelector('textarea') ?? null).toBeNull();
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
    expect(sectionNamed(host, AGENTS)).toBeUndefined();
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    // The page cannot be read: the box is not known to be gone, so the quote is not moved.
    redraw(reading.item, { failed: 'the engine did not answer' });
    redraw(reading.item, reading.page);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(host.querySelectorAll('.cw-quoted')).toHaveLength(1);
  });

  it('keeps the architect selected for its question when the old cell stops accepting words', async () => {
    const { item, page, source } = architect();
    const { host, redraw } = draw(item, page, source);

    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    discuss()?.click();
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    await expect.poll(() => quotedIn(talk())).toContain('Is the work to follow this draft of the policy?');
    const text = quotedIn(talk());
    expect(enterGoesTo(host)).toBe('architect');
    redraw(item, { ...page, speaking: [] });
    await expect.poll(() => quotedIn(talk())).toBe(text);
    expect(quotedIn(sectionNamed(host, 'Policy'))).toBe('');
    expect(enterGoesTo(host)).toBe('architect');
  });

  it('keeps the whole question in one draft when its cell cannot accept words', async () => {
    const { item, page } = agentsItemWithRefusedWords();
    const { host } = draw(item, page);
    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    await expect.poll(() => sectionNamed(host, WINDOW_SECTIONS.talk) !== undefined).toBe(true);
    discuss()?.click();
    // Discuss quotes the question as a message does: its sentence, then each option's label (`quoteOf`).
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('What of holds?\nKeep it\nDrop it');
    expect(host.querySelectorAll('.cw-quoted')).toHaveLength(1);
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

    const plain = agentsItem([]);
    const a = draw(plain.item, plain.page);
    await expect.poll(() => discussOf(a.host)?.title ?? '').toBe(QUOTE_WORDS.discuss);
    unmountWindow();
    const withAgents = agentsItem(SPEAKING);
    const b = draw(withAgents.item, withAgents.page);
    await expect.poll(() => discussOf(b.host)?.title ?? '').toBe(QUOTE_WORDS.discuss);
    unmountWindow();

    const { item, page, source } = architect();
    const c = draw(item, page, source);
    await expect.poll(() => discussOf(c.host)?.title ?? '').toBe(QUOTE_WORDS.discuss);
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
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

  it('clears an accepted line message quote after navigating away and back', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const said: { text: string }[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const { host, redraw } = draw(item, page, FIXTURES, said, hold);
    const text = await quoteBody(host);
    const agents = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(agents())).toBe(text);
    type(agents().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(agents(), 'builder')?.disabled).toBe(false);
    sendOf(agents(), 'builder')!.click();
    await expect.poll(() => said[0]).toMatchObject({ to: 'builder', text: quoted(text, 'Keep this') });
    const other = architect();
    redraw(other.item, other.page);
    await expect.poll(() => host.querySelector('.cw-body')?.textContent?.trim() ?? '').not.toBe('');
    redraw(item, page);
    await expect.poll(() => quotedIn(agents())).toBe(text);
    release();
    await expect.poll(() => localStorage.getItem(`wf-agents.console-quote.${item.number}`)).toBeNull();
    expect(quotedIn(agents())).toBe('');
  });

  it('takes the quote if the send succeeds while its recipient disappears', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const said: { text: string }[] = [];
    let release = (): void => undefined;
    const hold = new Promise<void>((resolve) => {
      release = () => resolve();
    });
    const { host, redraw } = draw(item, page, FIXTURES, said, hold);
    const text = await quoteBody(host);
    const agents = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    const talk = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    await expect.poll(() => quotedIn(agents())).toBe(text);
    type(agents().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(agents(), 'builder')?.disabled).toBe(false);
    sendOf(agents(), 'builder')!.click();
    await expect.poll(() => said[0]).toMatchObject({ to: 'builder', text: quoted(text, 'Keep this') });
    const work = { ...item.work, seen: (item.work.seen ?? 0) + 1 };
    const without = { ...page, summary: work, speaking: [] };
    redraw({ ...item, work }, without);
    await expect.poll(() => sendOf(agents(), 'builder')).toBeUndefined();
    expect(enterGoesTo(host)).toBe('');
    expect(quotedIn(talk())).toBe(text);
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
    await expect.poll(() => sendOf(talk(), 'architect')?.disabled).toBe(false);
    sendOf(talk(), 'architect')!.click();
    await expect.poll(() => said.length).toBe(1);
    expect(said[0].text).toBe(quoted(second, 'Keep this'));
  });

  // Decision an-item-holds-one-quote applies when both boxes stay available after the new quote.
  it('replaces a quoted question with the next passage and keeps its recipient', async () => {
    const { item, page, source } = architect();
    const { host } = draw(item, page, source);
    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    const policy = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    discuss()?.click();
    await expect.poll(() => quotedIn(policy())).toContain('Is the work to follow this draft of the policy?');
    const first = quotedIn(policy());
    const next = await quoteBody(host);
    expect(next).not.toBe(first);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe(next);
    expect(enterGoesTo(host)).toBe('architect');
    expect(host.querySelectorAll('.cw-quoted')).toHaveLength(1);
    expect(JSON.parse(localStorage.getItem(`wf-agents.console-quote.${item.number}`) ?? 'null')).toEqual({
      text: next,
      to: { to: 'item' },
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
    expect(JSON.parse(saved ?? 'null')).toEqual({ text: first, to: { to: 'item' } });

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

  it('restores the quote on an item with an available line', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const first = draw(item, page);
    const text = await quoteBody(first.host);
    await expect.poll(() => quotedIn(sectionNamed(first.host, WINDOW_SECTIONS.talk))).toBe(text);
    unmountWindow();
    const second = draw(item, page);
    await expect.poll(() => quotedIn(sectionNamed(second.host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(second.host.querySelectorAll('.cw-quoted')).toHaveLength(1);
  });

  it('opens a folded conversation and focuses its draft when the item has a line', async () => {
    localStorage.setItem(FOLDED, JSON.stringify([WINDOW_SECTIONS.talk]));
    const { item, page } = agentsItem(SPEAKING);
    const { host } = draw(item, page);
    const text = await quoteBody(host);
    const agents = () => sectionNamed(host, WINDOW_SECTIONS.talk);
    await expect.poll(() => quotedIn(agents())).toBe(text);
    expect(isOpen(agents())).toBe(true);
    expect(agents()?.querySelector('textarea')).toBe(document.activeElement);
  });

  it('keeps a quote held for Agents where the page is not yet read, and shows it once the page is read', async () => {
    const { item, page } = agentsItem(SPEAKING);
    const key = `wf-agents.console-quote.${item.number}`;
    localStorage.setItem(key, JSON.stringify({ text: 'A passage kept from before', to: { to: 'agents' } }));
    // Restoring a quote from the old Agents box never infers a recipient.
    const { host, redraw } = draw(item, null);
    await nextFrame();
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual({ text: 'A passage kept from before', to: { to: 'agents' } });
    expect(keptRecipient(item.number)).toBe('');
    redraw(item, page);
    await expect.poll(() => quotedIn(sectionNamed(host, WINDOW_SECTIONS.talk))).toBe('A passage kept from before');
    expect(host.querySelectorAll('.cw-quoted')).toHaveLength(1);
    expect(keptRecipient(item.number)).toBe('');
  });

  it('keeps a quoted policy question with the draft when the item is drawn again', async () => {
    const { item, page, source } = architect();
    const first = draw(item, page, source);
    const discuss = () => [...first.host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    discuss()?.click();
    await expect.poll(() => quotedIn(sectionNamed(first.host, WINDOW_SECTIONS.talk))).toContain('Is the work to follow this draft of the policy?');
    const text = quotedIn(sectionNamed(first.host, WINDOW_SECTIONS.talk));
    unmountWindow();
    const second = draw(item, page, source);
    await expect.poll(() => quotedIn(sectionNamed(second.host, WINDOW_SECTIONS.talk))).toBe(text);
    expect(quotedIn(sectionNamed(second.host, 'Policy'))).toBe('');
  });

  it('sends a quoted policy question to the architect without answering the question', async () => {
    const { item, page, source } = architect();
    const said: { text: string }[] = [];
    const acted: unknown[] = [];
    const { host } = draw(item, page, source, said, Promise.resolve(), acted);
    const discuss = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Discuss');
    await expect.poll(() => discuss() ?? null).not.toBeNull();
    discuss()?.click();
    const policy = () => sectionNamed(host, WINDOW_SECTIONS.talk) as HTMLElement;
    await expect.poll(() => quotedIn(policy())).toContain('Is the work to follow this draft of the policy?');
    const text = quotedIn(policy());
    type(policy().querySelector('textarea') as HTMLTextAreaElement, 'Keep this');
    await expect.poll(() => sendOf(policy(), 'architect')?.disabled).toBe(false);
    sendOf(policy(), 'architect')!.click();
    await expect.poll(() => said[0]).toMatchObject({ to: 'architect', text: quoted(text, 'Keep this') });
    expect(acted).toEqual([]);
    await expect.poll(() => policy().querySelector('.cw-quoted')).toBeNull();
    expect(localStorage.getItem(`wf-agents.console-quote.${item.number}`)).toBeNull();
  });
});
