// @vitest-environment happy-dom
import '../dom-setup';

import { StrictMode, act } from 'react';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import { levelWords } from '../marks';
import { hashOf } from '../route';
import { keyed, outlineOf } from '../testing';
import { fixtureDoing, fixtureWork } from '../works/fixtures';
import { cellNowWords } from '../works/marks';
import { runPageOf } from '../works/pages';
import { INTERFACE, type Source, SourceContext } from '../works/source';
import { cellRunState, pulses } from '../works/state-marks';
import {
  ASK_CANCEL,
  BAR_WORDS,
  CANCELLED_WHY,
  ENDS_WORDS,
  HOLD_WORDS,
  LOT_WORDS,
  MESSAGE_BOX,
  NEW_WORD,
  PART_WORDS,
  NO_LEVEL,
  REMARK_WORDS,
  REPLY_READ,
  TALK_WORDS,
  UNREAD_WORD,
  WINDOW_SECTIONS,
  clock,
  roundName,
  stateOf,
  stoppedAt,
  waitsItsTurn,
} from '../works/words';
import type {
  Act,
  CellNow,
  Item,
  ItemChanges,
  ItemHold,
  Items,
  NewTalkMessage,
  Now,
  Question,
  Region,
  Speaking,
  Step,
  TalkAdded,
  TalkAsked,
  TalkMessage,
  TalkPage,
  Version,
  VersionPage,
  Wait,
  WorkPage,
} from '../works-api';
import type { Block, Flow } from '../api';
import { canTake, FLOW, fixtureItems } from './fixtures';
import { age } from './items';
import { ItemPanel, type ItemPanelProps, type PageState } from './ItemWindow';
import { talkOf, talkPageOf } from './talk';

let root: Root | undefined;
let container: HTMLElement;
afterEach(() => {
  if (root !== undefined) act(() => root?.unmount());
  root = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
  vi.restoreAllMocks();
  changed.length = 0;
});

/// The changes of items the panels drawn by `draw` sent, each answered as made.
const changed: ItemChanges[] = [];

/// The interface, but for the changes of items, which are kept in `changed`.
const CHANGING: Source = {
  ...INTERFACE,
  changeItems: (changes) => {
    changed.push(changes);
    return Promise.resolve({ changed: changes.changes.map(() => true) });
  },
};

const ITEMS = fixtureItems();

/// A block of a cell's own that this source of the engine's writes, the cell writing it too.
const own = (cell: string, name: string, outside: string): Block => ({
  name,
  values: null,
  default: null,
  what: null,
  writtenBy: { cells: [cell], people: false, note: false, outside },
  readBy: { cells: [cell], conditions: [], tests: [], shown: false },
});

/// The made-up flow where the research's cell and the deep research's may ask the owner, as the definition says by
/// questions and words of their own among their outputs, and the review's cells may not.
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
const itemOf = (n: number) => ITEMS.items.find((i) => i.number === n) as Item;
const pageOf = (i: Item, speaking: Speaking[] = SPEAKING): PageState => ({
  page: {
    summary: i.work,
    title: i.title,
    level: i.level,
    project: i.project,
    record: 1,
    dependencies: { on: [], by: [] },
    outline: outlineOf(ASKING),
    flow: ASKING,
    cells: [],
    blocks: [],
    steps: [],
    speaking,
  } satisfies WorkPage,
});

/// The same, with the engineer's flow's own cell ids (R1, D1, I1) in place of the made-up ones.
const ENGINEER: Record<string, string> = { research: 'R1', deep_research: 'D1', implement: 'I1' };
const engineer = <T,>(x: T): T =>
  JSON.parse(JSON.stringify(x).replace(/"(research|deep_research|implement)"/g, (_, id: string) => `"${ENGINEER[id]}"`)) as T;

/// Where the engine says the owner's words go: what is said to the builder's line reaches the implementation, and
/// no cell of the deep research's line can take any.
const SPEAKING: Speaking[] = [
  { to: { kind: 'line', line: 'builder' }, cell: 'implement', refused: null },
  {
    to: { kind: 'line', line: 'deep_research' },
    cell: null,
    refused: 'no cell of the line deep_research has run yet, and the work stands at none of them',
  },
];

/// What the panel sent, each answered at once, with this where it is given.
type Sent = [number, Act][];
const answered =
  (sent: Sent, answer: unknown = null) =>
  (work: number, what: Act) => {
    sent.push([work, what]);
    return Promise.resolve(answer);
  };

/// An item's talk with the architect that holds these messages, a page of it read as the engine gives it; what the owner
/// says in it is kept in `said`, each answered with the number after the last, or held until the test lets it go where
/// `held`.
function talking(messages: TalkMessage[] = [], held = false) {
  const said: [number, NewTalkMessage][] = [];
  const answers: { yes: () => void; no: (why: string) => void }[] = [];
  return {
    said,
    answers,
    loadTalk: (item: number, asked?: TalkAsked): Promise<TalkPage> =>
      Promise.resolve(talkPageOf(talkOf(item, '', null, messages), asked)),
    sayInTalk: (item: number, m: NewTalkMessage): Promise<TalkAdded> => {
      said.push([item, m]);
      const n = { n: messages.length + said.length };
      if (!held) return Promise.resolve(n);
      return new Promise((yes, no) => answers.push({ yes: () => yes(n), no: (why) => no(new Error(why)) }));
    },
  };
}

/// A talk in which nothing was said, for the panels whose talk the test does not look at.
const SILENT = talking();

/// Draws the panel of item `n`, or of this item, as the console does, in the same root as the panel drawn before it, if
/// any; `asEngineer` draws item `n` with the engineer's flow's cell ids, `read` is the items the page has read, which
/// give the numbers of items in its texts their titles, and `talk` is the item's conversation.
function draw(
  n: number | Item,
  send: (work: number, what: Act) => Promise<unknown>,
  page?: PageState,
  asEngineer = false,
  read: Items | null = null,
  talk: Pick<ReturnType<typeof talking>, 'loadTalk' | 'sayInTalk'> = SILENT,
) {
  const item = typeof n !== 'number' ? n : asEngineer ? engineer(itemOf(n)) : itemOf(n);
  if (root === undefined) {
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  }
  const r = root;
  act(() =>
    r.render(
      <SourceContext.Provider value={CHANGING}>
        <ItemTitlesProvider items={read}>
          <ItemPanel
            item={item}
            page={page === undefined ? (asEngineer ? engineer(pageOf(item)) : pageOf(item)) : page}
            act={send}
            loadTalk={talk.loadTalk}
            sayInTalk={talk.sayInTalk}
            onTitle={() => undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  return container;
}

/// The buttons of the recipients of the item's draft, one for each role offered, in their order.
const recipientChoices = (el: HTMLElement) => [...el.querySelectorAll<HTMLButtonElement>('.cw-recipient .switch-choice')];

/// Chooses the recipient of the item's draft among its buttons, as the owner does.
function choose(el: HTMLElement, role: string) {
  const choice = recipientChoices(el).find((b) => b.textContent === role);
  if (choice === undefined) throw new Error(`the draft offers no ${role}`);
  act(() => choice.click());
}

/// The recipient lit among the buttons, or '' where none is chosen.
const chosen = (el: HTMLElement) =>
  recipientChoices(el).find((b) => b.getAttribute('aria-pressed') === 'true')?.textContent ?? '';

/// The box of the item's draft, in the conversation.
const draftBox = (el: HTMLElement) => el.querySelector('.cw-compose textarea') as HTMLTextAreaElement;

const text = (el: HTMLElement, selector: string) =>
  [...el.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, ' ').trim() ?? '');

/// The words of each status line of the window's head, part by part: the item's, then the work's.
const lines = (el: HTMLElement) =>
  [...el.querySelectorAll('.cw-item > .status-line')].map((l) =>
    [...l.children]
      .map((c) => c.textContent?.trim() ?? '')
      .filter((t) => t !== '')
      .join(' '),
  );

/// The work's state line has no row of keys under it: what it says is one line.
const noKeys = (el: HTMLElement) => el.querySelector('.cw-item > .status-line .cw-keys, .cw-item > .status-line .keys') === null;

/// The engine's wait for the owner's answer to this question of the work's, at this version: said by what it asks.
const answering = (name: string, version: number | null = 30): Wait => ({
  key: `answer-${name}`,
  why: `What of ${name}?`,
  ends: { kind: 'answer', question: name, version },
});

const button = (el: HTMLElement, words: string) =>
  [...el.querySelectorAll('button')].find((b) => b.textContent === words) as HTMLButtonElement;

/// Types into a box as the browser would, so that React hears it.
function type(box: HTMLTextAreaElement, words: string) {
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(box, words);
    box.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

/// The section of the window of this name.
const sectionNamed = (el: HTMLElement, name: string) =>
  [...el.querySelectorAll<HTMLElement>('.cw-fold')].find((f) =>
    f.querySelector('.cw-fold-head')?.textContent?.startsWith(name),
  ) as HTMLElement;
/// The item's conversation, which holds the draft's box.
const architect = (el: HTMLElement) => sectionNamed(el, WINDOW_SECTIONS.talk);

/// Sends the test answers when it likes.
function held() {
  const sent: Sent = [];
  const answers: { yes: () => void; no: (why: string) => void }[] = [];
  const send = (work: number, what: Act) => {
    sent.push([work, what]);
    return new Promise((yes, no) => answers.push({ yes: () => yes(null), no: (why) => no(new Error(why)) }));
  };
  return { sent, answers, send };
}

describe('the panel of the item selected', () => {
  it('heads with the number, the title and the project, and says where the item stands and what its work does', () => {
    const el = draw(12, answered([]));
    expect(text(el, '.drawer-id')).toEqual(['#12']);
    expect(text(el, '.drawer-title')).toEqual(['Show the cost of a work']);
    expect(text(el, '.drawer-belongs')).toEqual(['wf-agents']);
    const [itemLine, workLine] = lines(el);
    // The item's line says where it stands, then the level its work's cell runs at, a dash where the engine gives none,
    // then when it was added, and at its right the cell the work stands at, by its id, before the strip; what it waits
    // for is its work's line's to say.
    expect(itemLine).toBe('Open – Added 1.1d ago review_plan');
    expect(workLine).toContain('Waiting for the owner review_plan Review the plan');
    expect(noKeys(el)).toBe(true);
    // What it waits for is its card, under the line, in the look of every stop: why, and the button that ends it.
    const card = el.querySelector('[data-wait="limit"]') as HTMLElement;
    expect(card.className).toBe('cw-choice cw-choice-holds');
    expect(text(card, '.cw-choice-q')).toEqual(['judge sent the cell back, 3 in a row, which is its limit. Waiting for the owner.']);
    // It belongs to no cell, so its frame names none and is unbroken.
    expect(card.querySelector('.cw-choice-by')).toBe(null);
    expect(card.querySelector('button')?.title).toBe('Run the cell again past its limit');
    expect(el.querySelector('.cw-item > .status-line a.link.mono')?.getAttribute('href')).toBe('#/works/12');
    // The work is named as the engine names one, by its link's words and its title.
    const link = el.querySelector('.cw-item > .status-line a.link.mono') as HTMLElement;
    expect(link.textContent).toBe('W12');
    expect(link.title).toBe('Open W12');
  });

  it("writes the number of the work's pull request as PR12, never with a #, which writes an item's", () => {
    const item = itemOf(12);
    const kept = { ...item, work: { ...item.work, pull: { number: 12, url: 'https://host.example/pull/12' } } };
    const el = draw(kept, answered([]));
    const link = [...el.querySelectorAll('.cw-item > .status-line a.link.mono')].find((a) =>
      a.getAttribute('href')?.startsWith('https://host.example/'),
    ) as HTMLElement;
    expect(link.textContent).toBe('PR12');
    expect(link.title).toBe("Open pull request 12 on the host of the work's repository");
  });

  it('says the items a work waits for once, on its line, as the engine gives them', () => {
    const now: Now = { kind: 'waits', at: 'S1', on: [{ kind: 'items', items: [5, 7] }] };
    const el = drawQuestions(now, [], answered([]));
    const [itemLine, workLine] = lines(el);
    expect(itemLine).not.toContain('#5');
    expect(workLine).toContain('Waiting for the items it depends on');
    expect(workLine).toContain('#5 and #7');
    expect(el.textContent?.split('Waiting for the items it depends on').length).toBe(2);
  });

  it("names the item's project by its name alone, and nothing for an item added before items had projects", () => {
    const el = draw(8, answered([]));
    expect(text(el, '.drawer-belongs')).toEqual(['Whitefoot']);
    expect(el.querySelector('.drawer-belongs')?.className).toBe('drawer-belongs mono');
    draw(21, answered([]));
    expect(text(el, '.drawer-title')).toEqual(['Store the versions of each block']);
    expect(el.querySelector('.drawer-belongs')).toBeNull();
  });

  it('names the account an item is pinned to with its program, and says it holds before its merge, and nothing of an item that does neither', () => {
    const item = itemOf(12);
    const el = draw({ ...item, account: { account: 'codex-2', program: 'codex' }, holdsBeforeMerge: true }, answered([]));
    expect(text(el, '.drawer-belongs')).toEqual(['wf-agents', 'codex-2 (codex)', 'Holds before merge']);
    draw({ ...item, account: null, holdsBeforeMerge: false }, answered([]));
    expect(text(el, '.drawer-belongs')).toEqual(['wf-agents']);
  });

  it("says a work the engine paused as waiting for the owner, its reason on its card, which alone lets it on", () => {
    const sent: Sent = [];
    const el = draw(4, answered(sent));
    const [, workLine] = lines(el);
    expect(workLine).toContain('Waiting for the owner');
    expect(noKeys(el)).toBe(true);
    const card = el.querySelector('[data-wait="pause"]') as HTMLElement;
    expect(text(card, '.cw-choice-q')).toEqual([
      "The engine paused the work. The agent's program exited with an error: the session could not be resumed. Waiting for the owner.",
    ]);
    // The cell it is stopped at is filled in the stop's red in its strip, as on its card.
    const marks = [...el.querySelectorAll<HTMLElement>('.cw-item > .status-line .strip .state-mark')];
    expect(marks.filter((m) => m.style.background === 'var(--red)')).toHaveLength(1);
    // No control of the window but the card lets the pause off.
    expect(text(el, '.cw-acts [aria-pressed="true"]')).toEqual([]);
    act(() => (card.querySelector('button') as HTMLButtonElement).click());
    expect(sent).toEqual([[4, { kind: 'resume' }]]);
    expect(card.querySelector('button')?.textContent).toBe('Resume');
  });

  it("says on the card of the engine's pause of a work that only delivers that letting it on can mark its item delivered, and nothing of it for another work", () => {
    const i = itemOf(4);
    const delivers = (w: Wait): Wait => (w.ends.kind === 'resume' ? { ...w, ends: { kind: 'resume', canDeliver: true } } : w);
    const el = draw({ ...i, work: keyed({ ...i.work, waits: i.work.waits?.map(delivers) }) }, answered([]));
    const card = () => el.querySelector('[data-wait="pause"]') as HTMLElement;
    expect(text(card(), '.cw-stop-do')).toEqual([ENDS_WORDS.resume.delivery]);
    draw(4, answered([]));
    expect(text(card(), '.cw-stop-do')).toEqual([]);
  });

  it("shows the work's cells in the works page's strip, one mark per cell in the flow's order, each by its state", () => {
    for (const n of [12, 6, 4, 9, 2]) {
      const el = draw(n, answered([]));
      const work = itemOf(n).work;
      const cells = work.cells;
      const strip = el.querySelectorAll('.cw-item > .status-line .cw-progress .strip');
      expect(strip).toHaveLength(1);
      const marks = [...strip[0].querySelectorAll<HTMLElement>('.state-mark')];
      // The cell the work is stopped at, for the owner or by the engine, filled in red as on its card; no other. The
      // cell of a work that waits its turn waits its turn.
      const stopped = stoppedAt(work);
      const states = cells.map((c) => cellRunState(c.state, c.cell === stopped, waitsItsTurn(work)));
      const said = cells.map((c, k) => cellNowWords(c, states[k]));
      expect(marks.map((m) => m.title)).toEqual(said);
      expect(marks.filter((m) => m.style.background === 'var(--red)').map((m) => cells[marks.indexOf(m)].cell)).toEqual(
        stopped === null ? [] : [stopped],
      );
      // The level its cell runs at, written on the item's line after its standing, as its card writes it under its
      // number; a dash where the engine gives none.
      const level = el.querySelector('.cw-item > .status-line > .status-word + .mono');
      expect(level?.textContent).toBe(work.level == null ? NO_LEVEL.shown : levelWords(work.level, work.raise ?? 0));
      // The cell it stands at, by its id, just before the strip; none where it stands at none.
      const at = el.querySelector('.cw-item > .status-line .cw-progress .cw-at > .mono');
      expect(at?.textContent ?? null).toBe(stateOf(work).cell);
      // The bright marks pulse, as on the card.
      expect(marks.map((m) => m.classList.contains('pulses'))).toEqual(states.map(pulses));
      // The strip's own words, cell by cell.
      expect(strip[0].getAttribute('aria-label')).toBe(said.join('; '));
    }
  });

  it("says on the work's line what the work waits for and who gives it, and a run at its limit as a card under the state line", () => {
    const el = draw(20, answered([]));
    const [, workLine] = lines(el);
    expect(workLine).toContain('Waiting for the owner implement Implement');
    expect(noKeys(el)).toBe(true);
    const card = el.querySelector('[data-wait="limit"]') as HTMLElement;
    expect(text(card, '.cw-choice-q')).toEqual(["The cell's run had 2 returns sent back, which is its limit. Waiting for the owner."]);
    // It holds the work: on the red tint, with no line to say so, and it is no question: it has no frame of a cell.
    expect(card.className).toBe('cw-choice cw-choice-holds');
    expect(card.tagName).toBe('DIV');
    expect(card.querySelector('.cw-choice-by')).toBeNull();
  });

  it('offers no name as `@` is typed: the words go to the recipient chosen, and a name typed reaches no one', () => {
    const el = draw(12, answered([]));
    type(draftBox(el), 'Look at @');
    expect(el.querySelector('.cw-names')).toBeNull();
    expect(text(el, 'button').filter((words) => words.startsWith('@'))).toEqual([]);
  });

  it("draws a section for each datum the flow's card names, in its order and by its name, saying where one has nothing yet", async () => {
    const i = itemOf(12);
    const page = pageOf(i);
    if (page === null || !('page' in page)) throw new Error('no page');
    const flow: Flow = { ...ASKING, card: ['outline', 'request'] };
    const el = draw(i, answered([]), { page: { ...page.page, flow, outline: outlineOf(flow) } });
    await act(async () => undefined);
    expect(text(el, '.cw-body > .cw-fold > .cw-fold-head > span:last-child')).toEqual(['outline', 'request']);
    expect(text(el, '.cw-body > .cw-fold > .cw-fold-body > p.muted')).toEqual([
      'Nothing is written yet',
      'Nothing is written yet',
    ]);
  });

  // Reference: decision a-quote-goes-into-the-item-draft. Fails where Discuss leaves the recipient to the owner though
  // the line that asked can receive, or sends the question without its quote.
  it("takes a question a cell asked into the item's draft, quoted, its recipient the line of the cell that asked it", async () => {
    const speaking: Speaking[] = [{ to: { kind: 'line', line: 'builder' }, cell: 'research', refused: null }];
    // The work waits at the research for the owner's answer to its question, which its card at the plan's end shows.
    const stale = question('stale-runs', {
      waits: true,
      ask: 'Should a stale run be abandoned at once or kept a day?',
      options: [{ does: 'Abandon it at once', follows: 'Its round is stopped and its cell runs again' }],
    });
    const page = pageOf(itemOf(1), speaking);
    if (page === null || !('page' in page)) throw new Error('no page');
    const asking = engineer({ page: { ...page.page, questions: [stale] } });
    const t = talking();
    const talk = {
      ...t,
      loadTalk: (item: number, asked?: TalkAsked) =>
        t.loadTalk(item, asked).then((read) => ({ ...read, recipients: canTake('architect', 'builder') })),
    };
    const el = draw(1, answered([]), asking, true, null, talk);
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    await act(async () => button(el, 'Discuss').click());
    // Discuss lights the line's button and sends nothing.
    expect(chosen(el)).toBe('builder');
    expect(t.said).toEqual([]);
    type(draftBox(el), 'Kept a day: say why not.');
    await act(async () => button(el.querySelector('.cw-compose') as HTMLElement, 'Send').click());
    expect(t.said).toEqual([
      [
        1,
        {
          to: 'builder',
          after: 0,
          text: '> Should a stale run be abandoned at once or kept a day?\n> Abandon it at once\n\nKept a day: say why not.',
        },
      ],
    ]);
  });

  it('cancels a work once the owner confirms and says why', async () => {
    const sent: Sent = [];
    const el = draw(3, answered(sent));
    // Cancel item asks first, with the page's own question: once let go, and once confirmed.
    await act(async () => button(el, 'Cancel item').click());
    expect(el.querySelector('.cw-ask')?.getAttribute('aria-label')).toBe('Cancel this work?');
    await act(async () => button(el, 'Cancel').click());
    expect(el.querySelector('.cw-ask')).toBeNull();
    await act(async () => button(el, 'Cancel item').click());
    // A cancel says why: until it does, it is not made.
    expect(button(el, 'Cancel the work').disabled).toBe(true);
    type(el.querySelector('.cw-ask textarea') as HTMLTextAreaElement, ' Joined into #3 ');
    await act(async () => button(el, 'Cancel the work').click());
    expect(sent).toEqual([[3, { kind: 'cancel', why: 'Joined into #3' }]]);
  });

  // Reference: decisions a-hold-is-kept-on-its-item-and-inherited-when-all-dependents-are-on-hold,
  // a-hold-is-set-and-shown-in-the-items-window and the-reason-of-a-works-state-stands-on-a-line-of-its-own. The owner
  // puts an item on hold, and takes its own hold off, from its window, each for a reason kept with the change. While the
  // hold keeps the work back, the work's line says On hold first, then the items it still waits for, and the hold's
  // reason, who put it on and when stand on a line of their own under it. An item held by the holds of every item that
  // depends on it says On hold with that item, a link to it, and offers Hold, which puts on a hold of its own and says
  // so, and no Unhold; a project's root offers Hold as any item. Fails where a hold is sent without a reason, the reason
  // stands on the work's line, an inherited hold offers Unhold or no Hold, or names no item.
  it('puts an item on hold and takes its own hold off, each for a reason, and names the item a hold it shares is on', async () => {
    const i = itemOf(2);
    const el = draw(i, answered([]));
    expect(button(el, 'Unhold')).toBeUndefined();
    expect(el.querySelector('.cw-reason')).toBeNull();
    await act(async () => button(el, 'Hold').click());
    expect(el.querySelector('.cw-ask')?.getAttribute('aria-label')).toBe('Put this item on hold?');
    // Before it is made, the hold says it reaches the items only held items depend on, more than its name says.
    expect(el.querySelector('.cw-ask')?.textContent).toContain('only held items depend on are put on hold with it');
    expect(button(el, 'Put on hold').disabled).toBe(true);
    type(el.querySelector('.cw-ask textarea') as HTMLTextAreaElement, ' Wait for the review ');
    await act(async () => button(el, 'Put on hold').click());
    expect(changed).toEqual([{ why: 'Wait for the review', changes: [{ kind: 'hold', item: 2, why: 'Wait for the review' }] }]);

    const time = new Date(2026, 11, 18, 22, 57).getTime();
    const ownHold: ItemHold = { from: 2, reason: 'Wait for the review', by: 'Owner', time };
    const on: Now = { kind: 'onHold', at: 'implement', ran: true, hold: ownHold, on: [{ kind: 'items', items: [1440] }] };
    const own: Item = { ...i, hold: ownHold, work: keyed({ ...i.work, now: on, waits: [] }) };
    draw(own, answered([]));
    expect(lines(el)[1]).toMatch(/^On hold implement .*#1440/);
    expect(lines(el)[1]).not.toContain('Wait for the review');
    expect(el.querySelector('.cw-reason')?.textContent).toBe('Wait for the review — the owner, 12-18 22:57');
    expect(el.querySelector(`.cw-reason [title="${HOLD_WORDS.reasonTitle}"]`)?.textContent).toBe('Wait for the review');
    expect(button(el, 'Hold')).toBeUndefined();
    await act(async () => button(el, 'Unhold').click());
    expect(el.querySelector('.cw-ask')?.getAttribute('aria-label')).toBe('Take this item off hold?');
    type(el.querySelector('.cw-ask textarea') as HTMLTextAreaElement, 'The review is done');
    await act(async () => button(el, 'Take off hold').click());
    expect(changed.slice(1)).toEqual([{ why: 'The review is done', changes: [{ kind: 'unhold', item: 2 }] }]);

    const shared: ItemHold = { from: 7, reason: 'Not this week', by: { Session: 'overseer' }, time };
    draw(
      { ...own, hold: shared, work: keyed({ ...own.work, now: { ...on, hold: shared, on: [] } }) },
      answered([]),
    );
    expect(lines(el)[1]).toMatch(/^On hold with #7 implement/);
    expect(el.querySelector('.cw-item > .status-line .status-word a.link')?.textContent).toBe('#7');
    expect(el.querySelector('.cw-reason')?.textContent).toBe('Not this week — the session overseer, 12-18 22:57');
    expect(el.querySelector(`.cw-reason [title="${HOLD_WORDS.reasonWithTitle(7)}"]`)).not.toBeNull();
    expect(button(el, 'Unhold')).toBeUndefined();
    expect(button(el, 'Hold')?.title).toBe(HOLD_WORDS.holdWithTitle(7));
    await act(async () => button(el, 'Hold').click());
    type(el.querySelector('.cw-ask textarea') as HTMLTextAreaElement, 'Keep it back after #7 too');
    await act(async () => button(el, 'Put on hold').click());
    expect(changed.slice(2)).toEqual([
      { why: 'Keep it back after #7 too', changes: [{ kind: 'hold', item: 2, why: 'Keep it back after #7 too' }] },
    ]);

    draw({ ...i, work: { ...i.work, root: true } }, answered([]));
    expect(button(el, 'Hold')).toBeDefined();
    expect(button(el, 'Cancel item')).toBeDefined();
  });

  // Reference: decision an-items-acts-ask-in-a-framed-box-under-them. An act that asks why opens its box under the acts
  // row, which stays whole: pressing the other act puts that act's box in place of the open one, each keeping its own
  // reason. While an act is sent its box says so, and neither button opens another box until the engine answers. Fails
  // where a button of the acts row is hidden, two boxes show, or a box stands anywhere but right under the acts row.
  it('asks in one framed box under the acts row, hiding no act, the other act putting its box in its place', async () => {
    const acts = (el: HTMLElement) => text(el, '.cw-acts button');
    const boxes = (el: HTMLElement) => [...el.querySelectorAll('.cw-ask')];
    const reason = (el: HTMLElement) => el.querySelector('.cw-ask textarea') as HTMLTextAreaElement;
    const { answers, send } = held();
    const el = draw(itemOf(2), send);
    expect(acts(el)).toEqual(['Hold', 'Cancel item']);
    expect(boxes(el)).toEqual([]);
    await act(async () => button(el, 'Hold').click());
    expect(acts(el)).toEqual(['Hold', 'Cancel item']);
    expect(boxes(el).map((b) => b.getAttribute('aria-label'))).toEqual(['Put this item on hold?']);
    expect(boxes(el)[0].previousElementSibling?.classList.contains('cw-acts')).toBe(true);
    expect(text(el, '.cw-ask button')).toEqual(['Put on hold', 'Cancel']);
    type(reason(el), 'Not this week');
    await act(async () => button(el, 'Cancel item').click());
    expect(acts(el)).toEqual(['Hold', 'Cancel item']);
    expect(boxes(el).map((b) => b.getAttribute('aria-label'))).toEqual(['Cancel this work?']);
    expect(text(el, '.cw-ask button')).toEqual(['Cancel the work', 'Cancel']);
    expect(reason(el).value).toBe('');
    expect(document.activeElement).toBe(reason(el));
    type(reason(el), 'Joined into #3');
    await act(async () => button(el, 'Hold').click());
    expect(reason(el).value).toBe('Not this week');
    expect(document.activeElement).toBe(reason(el));
    await act(async () => button(el, 'Cancel item').click());
    expect(reason(el).value).toBe('Joined into #3');
    // Escape closes it as Cancel does.
    act(() => {
      reason(el).dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    });
    expect(boxes(el)).toEqual([]);
    // While the cancel waits for the engine, its box says so with its buttons disabled, and neither act opens a box;
    // once the engine takes it, the box goes.
    await act(async () => button(el, 'Cancel item').click());
    await act(async () => button(el, 'Cancel the work').click());
    expect(text(el, '.cw-ask [role="status"]')).toEqual(['Waiting for the engine to cancel the work']);
    expect([...el.querySelectorAll<HTMLButtonElement>('.cw-ask button, .cw-acts button')].map((b) => b.disabled)).toEqual([
      true,
      true,
      true,
      true,
    ]);
    expect(button(el, 'Hold').title).toBe('Waiting for the engine to cancel the work');
    await act(async () => answers[0].yes());
    expect(boxes(el)).toEqual([]);
    expect(button(el, 'Hold').disabled).toBe(false);
  });

  // Reference: decision an-items-acts-ask-in-a-framed-box-under-them. Cancel in the box closes it, sends nothing and
  // keeps the reason typed, and says so on pointing at it. Fails where it sends the act or its opposite, or loses the
  // reason.
  it("closes an act's box by Cancel, which changes nothing and keeps the reason typed", async () => {
    const i = itemOf(2);
    const time = new Date(2026, 11, 18, 22, 57).getTime();
    const ownHold: ItemHold = { from: 2, reason: 'Wait for the review', by: 'Owner', time };
    const sent: Sent = [];
    const el = draw({ ...i, hold: ownHold }, answered(sent));
    await act(async () => button(el, 'Unhold').click());
    expect(button(el, 'Cancel').title).toBe(ASK_CANCEL.title);
    type(el.querySelector('.cw-ask textarea') as HTMLTextAreaElement, 'The review is done');
    await act(async () => button(el, 'Cancel').click());
    expect(el.querySelector('.cw-ask')).toBeNull();
    expect(changed).toEqual([]);
    expect(sent).toEqual([]);
    await act(async () => button(el, 'Unhold').click());
    expect((el.querySelector('.cw-ask textarea') as HTMLTextAreaElement).value).toBe('The review is done');
  });

  // Reference: principle typed-words-are-kept: why a work is to be cancelled is kept as it is typed, by the work, so
  // that it stands when the panel shows the item again or the page is read again, and is given up once the cancel is
  // sent. Fails where the box holds its words only while it is drawn.
  it('keeps why a work is to be cancelled as it is typed, until the cancel is sent', async () => {
    const sent: Sent = [];
    const el = draw(3, answered(sent));
    await act(async () => button(el, 'Cancel item').click());
    type(el.querySelector('.cw-ask textarea') as HTMLTextAreaElement, 'Joined into #4');
    draw(2, answered(sent));
    draw(3, answered(sent));
    await act(async () => button(el, 'Cancel item').click());
    expect((el.querySelector('.cw-ask textarea') as HTMLTextAreaElement).value).toBe('Joined into #4');
    await act(async () => button(el, 'Cancel the work').click());
    expect(sent).toEqual([[3, { kind: 'cancel', why: 'Joined into #4' }]]);
    await act(async () => button(el, 'Cancel item').click());
    expect((el.querySelector('.cw-ask textarea') as HTMLTextAreaElement).value).toBe('');
  });

  it('sends what the owner does once: its buttons wait while it is under way', async () => {
    const { sent, answers, send } = held();
    const el = draw(2, send);
    act(() => button(el, 'Cancel item').click());
    type(el.querySelector('.cw-ask textarea') as HTMLTextAreaElement, 'Joined into #3');
    act(() => button(el, 'Cancel the work').click());
    act(() => button(el, 'Cancel the work').click());
    expect(sent).toEqual([[2, { kind: 'cancel', why: 'Joined into #3' }]]);
    expect(button(el, 'Cancel the work').disabled).toBe(true);
    await act(async () => answers[0].yes());
    expect(el.querySelector('.cw-ask')).toBeNull();
  });

  it('says why what the owner did was refused, under the item it was for and only there', async () => {
    const { answers, send } = held();
    const el = draw(2, send);
    act(() => button(el, 'Cancel item').click());
    type(el.querySelector('.cw-ask textarea') as HTMLTextAreaElement, 'Joined into #3');
    act(() => button(el, 'Cancel the work').click());
    await act(async () => answers[0].no('The work has ended'));
    expect(text(el, '.cw-ask .failed')).toEqual(['The work has ended']);
    expect(button(el, 'Cancel the work').disabled).toBe(false);
    // Another item: nothing refused there.
    draw(5, send);
    expect(text(el, '.failed')).toEqual([]);
  });

  it('offers nothing to do to a work that has ended', () => {
    const el = draw(18, answered([]));
    expect(el.querySelector('.cw-acts')).toBeNull();
    expect(lines(el)[1]).toContain('Merged');
  });

  it('says in its second tab what of the work the lines do not say', () => {
    const el = draw(2, answered([]));
    act(() => button(el, 'Work').click());
    expect(text(el, '.pairs dt')).toEqual(['Rounds', 'Cost', 'Started', 'Sent back', 'Flow']);
    // Started at its first round.
    expect(text(el, '.pairs dd')).toEqual(['61', '$7.31', '1.1d ago', '0', 'building']);
  });

  // Fails where a look at git that failed leaves the window with no word of it, as a work git has nothing to say of.
  it("says why git's account of the work cannot be read, in the look of a refusal, where the engine's look failed, and nothing where it did not", () => {
    const i = itemOf(2);
    const looked = (lookFailed: string | null): Item => ({ ...i, work: { ...i.work, changed: null, lookFailed } });
    const failed = draw(looked('git is not there'), answered([]));
    act(() => button(failed, 'Work').click());
    expect(text(failed, '.failed.small')).toEqual(["git's account of this work cannot be read: git is not there"]);
    act(() => root?.unmount());
    root = undefined;
    const well = draw(looked(null), answered([]));
    act(() => button(well, 'Work').click());
    expect(text(well, '.failed.small')).toEqual([]);
  });

  it("says a work's facts as worked out where only its state could not be, and as a dash where its records could not be read", () => {
    const i = itemOf(2);
    const broken = (work: Partial<Item['work']>): Item => ({
      ...i,
      work: keyed({ ...i.work, now: { kind: 'broken', words: 'the driver names no turn' }, waits: [], ...work }),
    });
    // Only its state could not be worked out: the rest of it is as it was.
    const el = draw(broken({}), answered([]));
    act(() => button(el, 'Work').click());
    expect(text(el, '.pairs dd')).toEqual(['61', '$7.31', '1.1d ago', '0', 'building']);
    // Its records could not be read: no figure is made up of what was not read.
    act(() => root?.unmount());
    root = undefined;
    const unreadable = draw(broken({ unreadable: true, cells: [] }), answered([]));
    act(() => button(unreadable, 'Work').click());
    expect(text(unreadable, '.pairs dd')).toEqual(['–', '–', '–', '–', 'building']);
  });

  it('draws a state the engine could not work out as the red stop card with the engine\'s words, and says it in the state line', () => {
    const i = itemOf(2);
    const item: Item = {
      ...i,
      work: keyed({ ...i.work, now: { kind: 'broken', words: 'the driver names no turn' }, waits: [] }),
    };
    const el = draw(item, answered([]));
    expect(lines(el)[1]).toContain('Broken');
    const card = el.querySelector('.cw-waits .cw-choice-holds');
    expect(card?.textContent).toBe('the driver names no turn');
    expect(card?.querySelector('button')).toBeNull();
  });

  it('names the cell its work waits at as a cell is shown, its id and its title, and leaves the question to the plan', async () => {
    const el = drawAsking({ kind: 'waits', at: 'research', on: [{ kind: 'answer', question: 'scope' }] }, ['scope'], [
      question('scope', { waits: true }),
    ]);
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    const [, workLine] = lines(el);
    expect(workLine).toContain('Waiting for the owner research Initial research W25');
    expect(workLine).not.toContain('scope');
    expect(text(el, '.cw-item > .status-line .cell-id')).toEqual(['research']);
    expect(text(el, '.cw-item > .status-line .cell-title')).toEqual(['Initial research']);
  });
});

/// A question put to the owner, as the work's page gives it, asked by the research.
const question = (name: string, o: Partial<Question> = {}): Question => ({
  name,
  cell: 'research',
  version: 30,
  engine: false,
  waits: false,
  withdrawn: null,
  ask: `What of ${name}?`,
  options: [
    { does: 'Keep it', follows: 'Nothing changes' },
    { does: 'Drop it', follows: 'The plan is shorter' },
  ],
  recommends: 1,
  answer: null,
  ...o,
});

/// Draws the panel of item 25, its work doing `now` and waiting on the owner for the answers to the questions
/// `holding`, as the engine's list says, its page giving `questions`; paused by the owner where `paused`.
function drawAsking(
  now: Now,
  holding: string[],
  questions: Question[],
  send = answered([]),
  cells?: CellNow[],
  paused = false,
) {
  const i = itemOf(25);
  const versions = new Map(questions.map((q) => [q.name, q.version]));
  const waits = holding.map((name) => answering(name, versions.get(name)));
  const work = keyed({ ...i.work, now, waits, cells: cells ?? i.work.cells, paused: paused ? ('owner' as const) : null });
  const item: Item = { ...i, work };
  const page = pageOf(item);
  if (page === null || !('page' in page)) throw new Error('no page');
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
  const r = root;
  act(() =>
    r.render(
      <ItemPanel
        item={item}
        page={{ page: { ...page.page, questions } }}
        act={send}
        loadTalk={SILENT.loadTalk}
        sayInTalk={SILENT.sayInTalk}
        onTitle={() => undefined}
      />,
    ),
  );
  return container;
}

describe("the work's state line, one part for every state", () => {
  // The bar in the item's line is the engine's alone: of a work whose flow never ends it lays out the latest seven days,
  // which the track says on pointing at it; and none is worked out of the work's page where the engine gives none.
  // Fails where the track of a work that never ends does not say it shows only its latest days, or where the page draws
  // a bar of its own.
  it('draws the bar the engine gives, saying on each block where a work that never ends has it begin and end', () => {
    const i = itemOf(2);
    const until = Date.now() - 60_000;
    const since = until - 7 * 24 * 3_600_000;
    const el = draw({ ...i, work: { ...i.work, bar: 'mm..tt', barSpan: { since, until } } }, answered([]));
    const said = BAR_WORDS.span(7, age(Date.now() - since).label, age(Date.now() - until).label);
    const blocks = [...el.querySelectorAll<HTMLElement>('.cw-track .us-block')];
    expect(blocks.length).toBeGreaterThan(0);
    for (const block of blocks) expect(block.title.endsWith(`\n${said}`)).toBe(true);
    const bare = draw({ ...i, work: { ...i.work, bar: undefined, barSpan: undefined } }, answered([]));
    expect(bare.querySelector('.cw-track .us-track')?.getAttribute('title')).toBeNull();
    expect(bare.querySelectorAll('.cw-track .us-block')).toHaveLength(0);
  });

  const MIN = 60_000;
  /// Each cell of the fixture's flow, at rest but this one, which stands so.
  const cellsAt = (cell: string, state: CellNow['state']): CellNow[] =>
    FLOW.cells.map((c) => ({
      cell: c.id,
      state: c.id === cell ? state : 'done',
      finished: 1,
      record: null,
      open: c.id === cell ? 9 : null,
    }));
  const since = Date.now() - 13 * MIN;
  const at = (now: Now, cells: CellNow[], paused = false) => drawAsking(now, [], [], answered([]), cells, paused);

  it('names the cell as a cell is shown everywhere, its id and its title, an engine cell as an agent cell, whatever the state', () => {
    const states: [Now, CellNow[], string][] = [
      [{ kind: 'round', cell: 'implement', run: 9, round: 2, since, at: null }, cellsAt('implement', 'running'), 'implement'],
      [{ kind: 'round', cell: 'merge', run: 9, round: 1, since, at: null }, cellsAt('merge', 'calling'), 'merge'],
      [
        { kind: 'waits', at: 'check', on: [{ kind: 'turn', holder: 7, lot: [7], since }] },
        cellsAt('check', 'resting'),
        'check',
      ],
    ];
    for (const [now, cells, cell] of states) {
      const el = at(now, cells);
      expect(text(el, '.cw-item > .status-line .cell-id')).toEqual([cell]);
      expect(text(el, '.cw-item > .status-line .cell-title')).toEqual([FLOW.cells.find((c) => c.id === cell)?.title]);
      act(() => root?.unmount());
      root = undefined;
    }
  });

  it("says a round under way as running, in one line, with the work's pause named beside it", () => {
    const el = at({ kind: 'round', cell: 'implement', run: 9, round: 2, since, at: null }, cellsAt('implement', 'running'), true);
    expect(lines(el)[1]).toBe('Running · Paused by someone who was not kept implement Implement W25');
    expect(noKeys(el)).toBe(true);
  });

  it("says a call of a tool its agent asked for as waiting for that tool where it runs and how long, in the yellow of a call, and no raw input", () => {
    const link = 'https://github.example/actions/runs/316';
    const el = at(
      {
        kind: 'waits',
        at: 'implement',
        on: [
          {
            kind: 'halt',
            halt: 8,
            who: null,
            what: { kind: 'tool', name: 'run_tests', input: '{"tests": [], "checks": ["lint"]}' },
            made: since,
            at: link,
          },
        ],
      },
      cellsAt('implement', 'calling'),
    );
    // It waits for the tool, neither running nor done, in the yellow of a call, linked to the run of CI it runs as,
    // with how long it has waited, then the cell.
    expect(el.querySelector('.cw-item > .status-line:nth-of-type(2) .dot')?.className).toBe('dot dot-calling');
    expect(lines(el)[1]).toMatch(/^Waiting for run_tests in CI 13m \d+s implement Implement /);
    expect(el.querySelector('.cw-item > .status-line:nth-of-type(2) .status-word a')?.getAttribute('href')).toBe(link);
    expect(noKeys(el)).toBe(true);
    expect(el.querySelector('.cw-item')?.textContent).not.toContain('{"tests"');
    // The cell's mark in the strip pulses in the blue of what the system does, the engine carrying the call out.
    const marks = [...el.querySelectorAll<HTMLElement>('.cw-item > .status-line .strip .state-mark.pulses')];
    expect(marks.map((m) => m.style.background)).toEqual(['var(--mark-running)']);
  });

  it("says an engine cell's act under way as waiting for it where it runs, as a call", () => {
    const link = 'https://github.example/actions/runs/250';
    const el = at({ kind: 'round', cell: 'check', run: 9, round: 1, since, at: link }, cellsAt('check', 'calling'));
    expect(lines(el)[1]).toContain('Waiting for CI');
    expect(lines(el)[1]).toContain('check Check with the latest main');
    expect(lines(el)[1]).not.toContain('Running');
    expect(noKeys(el)).toBe(true);
  });

  it('says an act that waits for the turn as waiting for the work that holds it, in the line', () => {
    const el = at({ kind: 'waits', at: 'check', on: [{ kind: 'turn', holder: 7, lot: [7], since }] }, cellsAt('check', 'resting'));
    expect(el.querySelector('.cw-item > .status-line:nth-of-type(2) .dot')?.className).toBe('dot');
    expect(lines(el)[1]).toContain('Waiting for W7 check Check with the latest main');
    expect(noKeys(el)).toBe(true);
  });

  it('names the cell a paused or held work would go on at, as the engine names it, and none for a faulted work', () => {
    const states: [Now, CellNow[], string | null][] = [
      [{ kind: 'paused', ran: true, at: 'implement', by: 'owner', why: null }, cellsAt('implement', 'resting'), 'implement'],
      [{ kind: 'paused', ran: true, at: 'check', by: 'engine', why: 'It failed.' }, cellsAt('check', 'failed'), 'check'],
      [{ kind: 'fault', words: 'Two entries at 3' }, cellsAt('implement', 'resting'), null],
    ];
    for (const [now, cells, cell] of states) {
      const el = at(now, cells);
      expect(el.querySelector('.cw-item > .status-line .cell-id')?.textContent ?? null).toBe(cell);
      act(() => root?.unmount());
      root = undefined;
    }
  });

  it('names no cell once the work has ended', () => {
    const el = at({ kind: 'merged', time: 5000 }, cellsAt('merge', 'done'));
    expect(lines(el)[1]).toContain('Merged W25');
    expect(el.querySelector('.cw-item > .status-line .cell-id')).toBeNull();
  });
});

/// The options of the questions drawn, by question, each as its label and whether it is picked.
const options = (el: HTMLElement) =>
  [...el.querySelectorAll('.cw-choice')].map((c) =>
    [...c.querySelectorAll('.cw-option, .cw-settled')].map(
      (o) =>
        `${o.querySelector('.cw-option-label')?.textContent ?? ''}${o.classList.contains('on') || o.classList.contains('cw-settled-taken') ? ' *' : ''}`,
    ),
  );

/// Each line of the diffs in the questions' words, its pieces kept as they are, removed as `-[…]`, added as `+[…]`.
const diffLines = (root: ParentNode) =>
  [...root.querySelectorAll('.cw-choice-q .cw-diff-text')].map((line) =>
    [...line.children]
      .map((p) => (p.tagName === 'DEL' ? `-[${p.textContent}]` : p.tagName === 'INS' ? `+[${p.textContent}]` : p.textContent))
      .join(''),
  );

/// Opens each diff in the questions' words, which is drawn folded away under a row until the owner opens it.
const openDiffs = (root: ParentNode) => {
  for (const row of root.querySelectorAll('.cw-choice-q .cw-file')) act(() => (row as HTMLButtonElement).click());
};

describe('the questions put to the owner, in the panel of the item selected', () => {
  it('shows a question the work waits for at its cell where it arises, with its options, and sends the answer picked', async () => {
    const sent: Sent = [];
    const el = drawAsking(
      { kind: 'waits', at: 'research', on: [{ kind: 'answer', question: 'scope' }] },
      ['scope'],
      [question('scope', { waits: true })],
      answered(sent),
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    expect(text(el, '.cw-choice-q')).toEqual(['What of scope?Waiting for the owner.']);
    // It holds the work: on the red tint, edged in red, with no line to say so.
    expect(el.querySelector('.cw-choice')?.className).toBe('cw-choice cw-choice-holds');
    expect(options(el)).toEqual([['Keep itRecommended', 'Drop it']]);
    expect(text(el, '.cw-option-detail')).toEqual(['Nothing changes', 'The plan is shorter']);
    // The one question of the work: no other to go to, and Send waits for a pick.
    expect(button(el, 'Next').disabled).toBe(true);
    expect(button(el, 'Send (0/1)').disabled).toBe(true);
    act(() => (el.querySelectorAll('.cw-option')[1] as HTMLButtonElement).click());
    expect(options(el)).toEqual([['Keep itRecommended', 'Drop it *']]);
    await act(async () => button(el, 'Send (1/1)').click());
    expect(sent).toEqual([[25, { kind: 'answer', question: 'scope', version: 30, option: 2 }]]);
  });

  it('ends each question to answer with Next, Send and Discuss: Send sends the answers picked, from any card, and leaves the others, and Next goes to the next and round', async () => {
    const sent: Sent = [];
    const el = drawAsking(
      { kind: 'waits', at: 'research', on: [{ kind: 'answer', question: 'scope' }] },
      ['scope'],
      [question('scope', { waits: true }), question('late')],
      answered(sent),
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    const cards = () => [...el.querySelectorAll<HTMLElement>('.cw-choice[data-wait]')];
    const feet = cards().map((c) => [...c.querySelectorAll('.cw-choice-foot button.button')].map((b) => b.textContent));
    expect(feet).toEqual([
      ['Next', 'Send (0/2)', 'Discuss'],
      ['Next', 'Send (0/2)', 'Discuss'],
    ]);
    act(() => button(cards()[0], 'Next').click());
    expect(el.querySelector('.cw-stop-chosen')?.getAttribute('data-wait')).toBe(cards()[1].dataset.wait);
    act(() => button(cards()[1], 'Next').click());
    expect(el.querySelector('.cw-stop-chosen')?.getAttribute('data-wait')).toBe(cards()[0].dataset.wait);
    // Only the second is picked, and the Send of the first sends it alone.
    act(() => (cards()[1].querySelectorAll('.cw-option')[0] as HTMLButtonElement).click());
    await act(async () => button(cards()[0], 'Send (1/2)').click());
    expect(sent).toEqual([[25, { kind: 'answer', question: 'late', version: 30, option: 1 }]]);
  });

  it('shows the questions the merge waits for, each answerable, and an answered one with its answer', async () => {
    const sent: Sent = [];
    const merge: Now = {
      kind: 'waits',
      at: 'merge',
      on: [{ kind: 'precondition', test: 'asked = answered', words: 'asked = answered', by: [{ kind: 'owner' }] }],
    };
    const el = drawAsking(
      merge,
      ['measure', 'read-time'],
      [
        question('measure'),
        question('old', { answer: { option: 1, at: 40, why: null, wrote: null } }),
        question('read-time', { cell: 'review_plan', version: 48 }),
        question('gone', { withdrawn: 'Settled in the plan', ask: null, options: [] }),
      ],
      answered(sent),
      // At the merge, every cell before it has run.
      FLOW.cells.map((c) => ({
        cell: c.id,
        state: c.id === 'merge' ? 'notYet' : 'done',
        finished: c.id === 'merge' ? 0 : 1,
        record: null,
        open: null,
      })),
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    const [, workLine] = lines(el);
    expect(workLine).toBe('Waiting for the owner merge Merge W25');
    expect(text(el, '.cw-choice-q')).toEqual([
      'What of measure?Waiting for the owner.', 'What of old?', 'What of read-time?Waiting for the owner.',
    ]);
    // The red cards name who can answer, and the work's line names the cell the waits hold.
    expect(el.textContent).not.toContain('The merge waits for this answer');
    // Those the merge waits for hold the work, on the red tint; the one answered stands with its answer, and is not
    // asked again.
    expect([...el.querySelectorAll('.cw-choice')].map((c) => c.className)).toEqual([
      'cw-choice cw-choice-holds',
      'cw-choice cw-choice-done',
      'cw-choice cw-choice-holds',
    ]);
    // A question answered opens folded, down to the first lines of what it asks; the two the merge waits for open
    // whole, each with the button that folds it away.
    const turns = [...el.querySelectorAll('.cw-choice')].map((c) => c.querySelector('.fold-line')?.getAttribute('title'));
    expect(turns).toEqual(['Fold it', 'Show it all', 'Fold it']);
    expect(el.querySelectorAll('.cw-choice-few').length).toBe(1);
    expect(options(el)[1]).toEqual([]);
    // Unfolded, it stands with its answer.
    act(() => (el.querySelectorAll('.cw-choice')[1].querySelector('.fold-line') as HTMLButtonElement).click());
    expect(options(el)[1]).toEqual(['Keep itRecommended *', 'Drop it']);
    expect(el.querySelectorAll('.cw-choice-few').length).toBe(0);
    act(() => (el.querySelectorAll('.cw-choice')[0].querySelectorAll('.cw-option')[0] as HTMLButtonElement).click());
    // One of the two picked is enough to send.
    expect(button(el, 'Send (1/2)').disabled).toBe(false);
    act(() => (el.querySelectorAll('.cw-choice')[2].querySelectorAll('.cw-option')[1] as HTMLButtonElement).click());
    await act(async () => button(el, 'Send (2/2)').click());
    expect(sent).toEqual([
      [25, { kind: 'answer', question: 'measure', version: 30, option: 1 }],
      [25, { kind: 'answer', question: 'read-time', version: 48, option: 2 }],
    ]);
  });

  it('shows what a question asks as it was written, a change it is about as code', async () => {
    const ask = 'Whether the change may merge.\n\n- `flow/agents/tools/run_tests.toml`: changed\n\n```diff\n-a = 1\n+a = 2\n```';
    const el = drawAsking({ kind: 'waits', at: 'implement', on: [{ kind: 'answer', question: 'protected_files' }] }, [
      'protected_files',
    ], [question('protected_files', { cell: 'implement', engine: true, waits: true, ask })]);
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    // A list is drawn as every list is, each item a paragraph; a diff as the text it changes.
    expect(text(el, '.cw-choice-q p')).toEqual(['Whether the change may merge.', 'flow/agents/tools/run_tests.toml: changed', 'Waiting for the owner.']);
    // The diff stands folded under a row that says it is the diff, the words above naming its file.
    expect(text(el, '.cw-choice-q .cw-file')).toEqual(['The diff']);
    expect(diffLines(el)).toEqual([]);
    openDiffs(el);
    expect(diffLines(el)).toEqual(['a = -[1] +[2]']);
  });

  it('shows a question the work has gone on past in the look of a choice of the plan, which stops nothing yet, with no words of its own', async () => {
    const el = drawAsking({ kind: 'next', cell: 'implement' }, [], [question('later')]);
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    expect(text(el, '.cw-choice-q')).toEqual(['What of later?']);
    expect(el.querySelector('.cw-choice')?.className).toBe('cw-choice');
    expect(el.textContent).not.toContain('Still to confirm');
    expect(button(el, 'Send (0/1)').disabled).toBe(true);
  });

  it("draws each option as a choice, apart from the question by a hairline: a radio mark, filled once picked", async () => {
    const el = drawAsking({ kind: 'waits', at: 'research', on: [{ kind: 'answer', question: 'scope' }] }, ['scope'], [
      question('scope', { waits: true }),
    ]);
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    const card = el.querySelector('[data-wait="answer-scope"]') as HTMLElement;
    const group = card.querySelector('.cw-options') as HTMLElement;
    expect(group.getAttribute('role')).toBe('radiogroup');
    // The options stand after what the question asks, in a part of their own.
    expect(group.previousElementSibling?.className).toBe('cw-choice-q');
    const marks = [...group.querySelectorAll('.cw-option')].map((o) => o.firstElementChild?.className);
    expect(marks).toEqual(['cw-radio', 'cw-radio']);
    const checked = () => [...group.querySelectorAll('.cw-option')].map((o) => o.getAttribute('aria-checked'));
    expect(checked()).toEqual(['false', 'false']);
    act(() => (group.querySelectorAll('.cw-option')[1] as HTMLButtonElement).click());
    expect(checked()).toEqual(['false', 'true']);
    expect(group.querySelectorAll('.cw-option.on')).toHaveLength(1);
  });
});

/// Draws the panel of item 12, its work doing `now` and waiting on the owner for `waits`, as the engine's list says, its
/// page giving `questions`.
function drawQuestions(
  now: Now,
  questions: Question[],
  send: (work: number, what: Act) => Promise<unknown>,
  waits: Wait[] = [],
  read: Items | null = null,
) {
  const i = itemOf(12);
  const item: Item = { ...i, work: keyed({ ...i.work, now, waits }) };
  const p = pageOf(item);
  if (p === null || !('page' in p)) throw new Error('no page');
  return draw(item, send, { page: { ...p.page, questions } }, false, read);
}

/// Picks the option at this place of the question at that place.
const pick = (el: HTMLElement, choice: number, option: number) => {
  const button = el.querySelectorAll('.cw-choice')[choice].querySelectorAll('.cw-option')[option] as HTMLButtonElement;
  act(() => button.click());
};

describe("the questions put to the owner, at the plan's end of the panel", () => {
  it('shows a question the work waits for whole, in its one card, and sends the option picked as the answer to its version', async () => {
    const sent: Sent = [];
    const el = drawQuestions(
      { kind: 'waits', at: 'research', on: [{ kind: 'answer', question: 'scope' }] },
      [question('scope', { waits: true })],
      answered(sent),
      [{ ...answering('scope'), architect: 'wf-agents' }],
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    // One card, which the address of what the work waits for names, and none under the status line.
    expect(el.querySelectorAll('[data-wait="answer-scope"]')).toHaveLength(1);
    expect(el.querySelector('.cw-waits')).toBeNull();
    expect(text(el, '.cw-choice-q')).toEqual(['What of scope?Waiting for the owner or the architect of wf-agents.']);
    // It holds the work: on the red tint, edged in red, with no line to say so.
    expect(el.querySelector('.cw-choice')?.className).toBe('cw-choice cw-choice-holds');
    expect(options(el)).toEqual([['Keep itRecommended', 'Drop it']]);
    expect(text(el, '.cw-option-detail')).toEqual(['Nothing changes', 'The plan is shorter']);
    expect(button(el, 'Send (0/1)').disabled).toBe(true);
    pick(el, 0, 1);
    expect(options(el)).toEqual([['Keep itRecommended', 'Drop it *']]);
    await act(async () => button(el, 'Send (1/1)').click());
    expect(sent).toEqual([[12, { kind: 'answer', question: 'scope', version: 30, option: 2 }]]);
  });

  it('shows a question the merge waits for as holding the work, which waits for the owner, and sends its answer', async () => {
    const sent: Sent = [];
    const merge: Now = {
      kind: 'waits',
      at: 'merge',
      on: [{ kind: 'precondition', test: 'asked', words: 'asked = answered', by: [{ kind: 'owner' }] }],
    };
    const old = question('old', { answer: { option: 1, at: 40, why: null, wrote: null } });
    const el = drawQuestions(merge, [question('measure'), old], answered(sent), [answering('measure')]);
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    // It waits for the owner at the merge's check, in one line.
    expect(lines(el)[1]).toContain('Waiting for the owner merge Merge');
    expect(noKeys(el)).toBe(true);
    // The card the address of the engine's wait for its answer opens, which says what it asks; the one answered asks
    // nothing.
    expect(el.querySelectorAll('[data-wait="answer-measure"]')).toHaveLength(1);
    expect(el.textContent).not.toContain('The merge waits for this answer');
    // The one the merge waits for holds the work, on the red tint; the one answered stands with its answer.
    expect([...el.querySelectorAll('.cw-choice')].map((c) => c.className)).toEqual([
      'cw-choice cw-choice-holds',
      'cw-choice cw-choice-done',
    ]);
    pick(el, 0, 1);
    await act(async () => button(el, 'Send (1/1)').click());
    expect(sent).toEqual([[12, { kind: 'answer', question: 'measure', version: 30, option: 2 }]]);
  });

  it("says why the cell of a question does not run, in the stall's words, on a question that holds nothing, and says nothing on one that runs", async () => {
    const why = '`design` does not run, because it is skipped, `deep = yes` not holding.';
    const el = drawAsking(
      { kind: 'next', cell: 'implement' },
      [],
      [question('folded', { skipped: why }), question('plain')],
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    const cards = [...el.querySelectorAll('.cw-choice')];
    expect(cards.map((c) => c.querySelector('.cw-choice-skipped')?.textContent ?? null)).toEqual([why, null]);
    // It holds nothing: the card is plain, as one the work has gone on past.
    expect(cards.map((c) => c.className)).toEqual(['cw-choice', 'cw-choice']);
  });

  it('shows a question the work goes on past by the option it recommends, not counted while no merge waits on it, and sends its answer', async () => {
    const sent: Sent = [];
    const later = question('later', { recommends: 2 });
    const el = drawQuestions({ kind: 'next', cell: 'implement' }, [later], answered(sent));
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    expect(el.querySelector('[data-wait]')?.getAttribute('data-wait')).toBe('answer-later');
    expect(text(el, '.cw-choice-q')).toEqual(['What of later?']);
    // It keeps the look of a choice of the plan, with no words of its own.
    expect(el.querySelector('.cw-choice')?.className).toBe('cw-choice');
    expect(el.textContent).not.toContain('Still to confirm');
    expect(options(el)).toEqual([['Keep it', 'Drop itRecommended']]);
    pick(el, 0, 0);
    await act(async () => button(el, 'Send (1/1)').click());
    expect(sent).toEqual([[12, { kind: 'answer', question: 'later', version: 30, option: 1 }]]);
  });

  it("shows the engine's question of a protected change with each file, the reason given for it and its change", async () => {
    const sent: Sent = [];
    // As the engine fills its words of the question (`flow/agents/asks.toml`): each file by its path, how many words
    // its change adds and removes, and why, and its diff.
    const ask = [
      'This work changes files the project protects.',
      '`flow/agents/tools/run_tests.toml` (+2 −2 words): The tool needs a longer timeout.',
      '```diff\n-ms = 1000\n+ms = 2000\n```',
      '`wf-agents.toml` (+2 −0 words): it gives none.',
      '```diff\n+name = "x"\n```',
    ].join('\n\n');
    const protectedFiles = question('protected_files', {
      cell: 'implement',
      engine: true,
      waits: true,
      ask,
      options: [
        { does: 'Let it merge', follows: 'the change merges with the work as it stands.' },
        {
          does: 'Take it back',
          follows:
            'the work takes the change back. It does not merge while it changes these files, unless you let a change to them merge.',
        },
      ],
      recommends: 1,
      version: 44,
    });
    const el = drawQuestions(
      { kind: 'waits', at: 'implement', on: [{ kind: 'answer', question: 'protected_files' }] },
      [protectedFiles],
      answered(sent),
      [answering('protected_files', 44)],
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    const card = el.querySelector('[data-wait="answer-protected_files"]') as HTMLElement;
    expect(card.className).toBe('cw-choice cw-choice-holds');
    expect(text(card, '.cw-choice-q p code')).toEqual(['flow/agents/tools/run_tests.toml', 'wf-agents.toml']);
    expect(text(card, '.cw-choice-q p').slice(1)).toEqual([
      'flow/agents/tools/run_tests.toml (+2 −2 words): The tool needs a longer timeout.',
      'wf-agents.toml (+2 −0 words): it gives none.',
      'Waiting for the owner.',
    ]);
    openDiffs(card);
    expect(diffLines(card)).toEqual(['ms = -[1000] +[2000]', '+[name = "x"]']);
    expect(options(el)).toEqual([['Let it mergeRecommended', 'Take it back']]);
    pick(el, 0, 0);
    await act(async () => button(el, 'Send (1/1)').click());
    expect(sent).toEqual([[12, { kind: 'answer', question: 'protected_files', version: 44, option: 1 }]]);
  });

  /// Each question's card: the classes of its remark, and the words of each part of it; null where the card has none.
  const remarks = (el: HTMLElement) =>
    [...el.querySelectorAll('.cw-choice')].map((card) => {
      const remark = card.querySelector('.cw-remark');
      if (remark === null) return null;
      const line = [...(remark.querySelector('.status-line')?.children ?? [])].map((part) => part.textContent);
      return [remark.className, line, remark.querySelector('.cw-md')?.innerHTML];
    });

  it("shows the architect's remark under a question's options, and nothing at all where there is none", async () => {
    const at = Date.now() - 12 * 60_000;
    const actor = { Architect: { project: 'trial', work: 1, run: 2, call: 3 } };
    const el = drawQuestions(
      { kind: 'waits', at: 'research', on: [{ kind: 'answer', question: 'scope' }] },
      [
        question('scope', { waits: true, remark: { version: 30, at, text: 'Take **1**.\n\nIt is short.', ...{ actor } } }),
        question('none', { remark: null }),
        // As an engine before remarks gives it.
        question('unsaid'),
      ],
      answered([]),
      [answering('scope')],
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    // It is Markdown, as a message in the item's talk is, under who wrote it and how long ago.
    expect(remarks(el)).toEqual([
      ['cw-remark', ['the architect of trial', '12m ago'], '<p>Take <strong>1</strong>.</p><p>It is short.</p>'],
      null,
      null,
    ]);
    // Between the options and the buttons.
    const remark = el.querySelector('.cw-remark') as HTMLElement;
    expect(remark.previousElementSibling?.className).toBe('cw-options');
    expect(remark.nextElementSibling?.className).toBe('cw-choice-foot');
    // The card folded, down to what it asks, says nothing of it.
    act(() => (el.querySelector('.cw-choice .fold-line') as HTMLButtonElement).click());
    expect(el.querySelector('.cw-remark')).toBeNull();
  });

  it('mutes a remark on a version before the latest, and says what it is on', async () => {
    const at = Date.now() - 3 * 3_600_000;
    const el = drawQuestions(
      { kind: 'next', cell: 'implement' },
      [
        question('earlier', { remark: { version: 29, at, text: 'Take 1.', ...{ actor: { Session: 'architect' } } } }),
        // On a version of another cell's questions, which has no number among this cell's.
        question('elsewhere', { remark: { version: null, at, text: 'Take 2.' } }),
        question('latest', { remark: { version: 30, at, text: 'Take 1.', ...{ actor: 'Owner' as const } } }),
      ],
      answered([]),
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    expect(remarks(el).map((remark) => remark?.slice(0, 2))).toEqual([
      ['cw-remark muted', ['the session architect', REMARK_WORDS.before, '3h ago']],
      ['cw-remark muted', ['someone who was not kept', REMARK_WORDS.before, '3h ago']],
      ['cw-remark', ['the owner', '3h ago']],
    ]);
  });

  it('shows the remark of a question answered once its card is unfolded, under the options it was answered by', async () => {
    const remark = { version: 30, at: Date.now() - 60_000, text: 'Take 2.' };
    const el = drawQuestions(
      { kind: 'next', cell: 'implement' },
      [question('old', { answer: { option: 2, at: 40, why: null, wrote: null }, remark })],
      answered([]),
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    // Answered, it opens folded.
    expect(remarks(el)).toEqual([null]);
    act(() => (el.querySelector('.fold-line') as HTMLButtonElement).click());
    expect(remarks(el).map((r) => r?.slice(0, 2))).toEqual([['cw-remark', ['someone who was not kept', '1m ago']]]);
    expect(el.querySelector('.cw-remark')?.previousElementSibling?.className).toBe('cw-options');
  });

  it('shows a question answered with its answer and asks nothing of it, and a question withdrawn not at all', async () => {
    const el = drawQuestions(
      { kind: 'next', cell: 'implement' },
      [
        question('old', { answer: { option: 2, at: 40, why: null, wrote: null } }),
        question('gone', { withdrawn: 'Settled in the plan', ask: null, options: [] }),
      ],
      answered([]),
    );
    // A question is drawn once the texts that may point to it are read.
    await act(async () => undefined);
    expect(text(el, '.cw-choice-q')).toEqual(['What of old?']);
    expect(el.querySelector('.cw-choice')?.className).toBe('cw-choice cw-choice-done');
    // Answered, it opens folded, down to the first lines of what it asks.
    expect(el.querySelector('.fold-line')?.getAttribute('title')).toBe('Show it all');
    act(() => (el.querySelector('.fold-line') as HTMLButtonElement).click());
    // Settled: its options words alone, with no radio mark to press, the one taken marked by a tick that says so.
    expect(options(el)).toEqual([['Keep itRecommended', 'Drop it *']]);
    expect(el.querySelector('.cw-option, .cw-radio')).toBeNull();
    expect(el.querySelector('.cw-settled-taken svg')?.getAttribute('aria-label')).toBe('Option taken by someone who was not kept');
    expect([...el.querySelectorAll('button')].filter((b) => b.textContent?.startsWith('Send ('))).toEqual([]);
  });

  // A question the architect answered for the owner says so on its tick and under its options, with the reason it gave, and
  // never that the owner took the option; one the owner answered says what it did. Fails where the architect's answer
  // reads as the owner's, or its reason is not shown.
  it('names the recorded answerer on the option and its reason', async () => {
    const architect = { Architect: { project: 'wf', work: 3, run: 5, call: 9 } };
    const time = Date.now() - 60_000;
    const el = drawQuestions(
      { kind: 'next', cell: 'implement' },
      [
        question('theirs', { answer: { option: 1, at: 39, time, why: 'It is what the asker recommends.', wrote: null, actor: architect } }),
        question('mine', { answer: { option: 2, at: 40, why: null, wrote: null, actor: 'Owner' } }),
        question('session', { answer: { option: 1, at: 41, why: null, wrote: null, actor: { Session: 'architect' } } }),
      ],
      answered([]),
    );
    await act(async () => undefined);
    for (const fold of el.querySelectorAll('.fold-line')) act(() => (fold as HTMLButtonElement).click());
    const [theirs, mine, session] = [...el.querySelectorAll<HTMLElement>('.cw-choice')];
    expect(theirs.querySelector('.cw-settled-taken svg')?.getAttribute('aria-label')).toBe('Option taken by the architect of wf');
    expect(text(theirs, '.cw-remark .status-line > span')).toEqual(['the architect of wf', 'answered', '1m ago']);
    expect(theirs.querySelector('.cw-remark .cw-md')?.textContent).toContain('It is what the asker recommends.');
    expect(mine.querySelector('.cw-settled-taken svg')?.getAttribute('aria-label')).toBe('Option taken by the owner');
    expect(mine.querySelector('.cw-remark')).toBeNull();
    expect(session.querySelector('.cw-settled-taken svg')?.getAttribute('aria-label')).toBe('Option taken by the session architect');
  });

  it('draws the number of an item in the options of a question answered as a link, and in those still to pick as plain words, which stand in buttons', async () => {
    const worded = [
      { does: 'Link item 46 as written', follows: 'Only #46 and the words after item' },
      { does: 'Drop it', follows: 'Nothing changes' },
    ];
    const el = drawQuestions(
      { kind: 'next', cell: 'implement' },
      [question('old', { options: worded, answer: { option: 2, at: 40, why: null, wrote: null } }), question('new', { options: worded })],
      answered([]),
      [],
      { items: [{ number: 46, title: 'Link the numbers' } as Item] },
    );
    await act(async () => undefined);
    // The answered question opens folded; its options are read once it is shown whole.
    act(() => (el.querySelector('.fold-line') as HTMLButtonElement).click());
    const links = [...el.querySelectorAll('.cw-settled a')];
    expect(links.map((a) => [a.getAttribute('href'), a.getAttribute('title'), a.textContent])).toEqual([
      ['#/console/items/46', '#46 Link the numbers', '46'],
      ['#/console/items/46', '#46 Link the numbers', '#46'],
    ]);
    // The words are as they were written, in both questions.
    expect(text(el, '.cw-settled .cw-option-label')).toEqual(['Link item 46 as writtenRecommended', 'Drop it']);
    expect(text(el, '.cw-option .cw-option-label')).toEqual(['Link item 46 as writtenRecommended', 'Drop it']);
    // The options still to pick are buttons, and no link stands in a button.
    expect(el.querySelectorAll('.cw-option')).toHaveLength(2);
    expect(el.querySelectorAll('.cw-option a')).toHaveLength(0);
  });
});

describe('what is new to the owner, and what the owner has not read, in the window', () => {
  const run = { kind: 'run', run: 3, cell: 'research' } as const;
  /// A version of a block, as the engine says it: a reply of a run in the research's words unless told.
  const said = (at: number, number: number, by: Version['by'], extra: Partial<Version> = {}): Version => ({
    at,
    number,
    time: at * 1000,
    by,
    meaning: number,
    value: null,
    saidTo: null,
    chars: 12,
    empty: false,
    reply: by.kind === 'run',
    read: false,
    ...extra,
  });
  /// The latest place the made-up work has, which the page clears up to.
  const SEEN = 41;
  /// The solution as the engine counts it read, and as it stands now: a paragraph, a list item, a table row and a block
  /// of code changed, a list item added; a paragraph at each end and the first row of the table unchanged.
  const BEFORE =
    'Intro stays.\n\nThe old way.\n\n1. one\n2. two\n\n| a | b |\n| - | - |\n| x | 1 |\n| y | 2 |\n\n```text\ncode\n```\n\nEnd stays.';
  const NOW =
    'Intro stays.\n\nThe new way.\n\n1. one\n2. two changed\n3. three added\n\n| a | b |\n| - | - |\n| x | 1 |\n| y | 9 |\n\n```text\ncode2\n```\n\nEnd stays.';
  const CONTENTS: Record<string, string> = {
    'research_words/1': 'Please check.',
    'research_words/2': 'First reply.',
    'research_words/3': 'Second reply.',
    'research_words/4': 'Third reply.',
    'request/1': 'What the owner asked for.',
    'solution/1': 'Intro stays.\n\nHow it is done.\n\nEnd stays.',
    'solution/2': BEFORE,
    'solution/3': NOW,
    'solution/4': 'Nothing here is as it was.\n\n| c |\n| - |\n| z |',
  };
  const load = (_: number, block: string, number: number): Promise<VersionPage> =>
    Promise.resolve({ block, number, content: CONTENTS[`${block}/${number}`] ?? '' });
  /// The research's words: the owner's, then three replies, at the places 9, 12 and 15.
  const VERSIONS = [said(5, 1, { kind: 'owner' }), said(9, 2, run), said(12, 3, run), said(15, 4, run)];
  /// The sections of the card the engine says are new: the solution.
  const NEWS: Region[] = [{ kind: 'section', block: 'solution', read: null }];
  /// The messages the engine says the owner has not read: the last two replies.
  const UNREAD: Region[] = [
    { kind: 'reply', block: 'research_words', at: 12, version: 3 },
    { kind: 'reply', block: 'research_words', at: 15, version: 4 },
  ];
  /// The research's words as the item's conversation gives them, each at its place: the owner's to the builder's line,
  /// then the line's three replies to the owner.
  const WORDS: TalkMessage[] = VERSIONS.map((v) => {
    const owner = v.by.kind === 'owner';
    return {
      n: 0,
      at: v.time,
      place: v.at,
      from: owner ? 'owner' : 'builder',
      to: owner ? 'builder' : 'owner',
      actor: owner ? 'Owner' : { Line: { line: 'builder', work: 12, run: 3, call: null } },
      after: 0,
      text: CONTENTS[`research_words/${v.number}`],
      answered: true,
      words: { block: 'research_words', original: 'research_words', cell: 'research', version: v.number, carried: null },
    };
  });
  const REPLIES = {
    ...talking(WORDS),
    // As the engine's conversation route does, a page says how many messages stand before it.
    loadTalk: (item: number, asked?: TalkAsked): Promise<TalkPage> =>
      Promise.resolve(talkPageOf({ ...talkOf(item, '', null, WORDS), seen: SEEN }, asked)),
  };
  /// The research's words of this version as the window draws them: the conversation identifies a message of old
  /// words by its place, as minus that place.
  const reply = (el: HTMLElement, version: number) =>
    el.querySelector<HTMLElement>(`.cw-message[data-talk="${-VERSIONS[version - 1].at}"]`) as HTMLElement;
  /// The block and version of the research's words a message of the window draws, by the place it is identified by.
  const wordsOf = (e: Element) => {
    const v = VERSIONS.find((x) => String(-x.at) === e.getAttribute('data-talk'));
    return v === undefined ? '' : `research_words/${v.number}`;
  };
  /// The replies the window draws: the research's words to the owner.
  const replies = (el: HTMLElement) =>
    [...el.querySelectorAll<HTMLElement>('.cw-message[data-talk]')].filter((m) => !m.classList.contains('cw-message-owner'));
  /// Item 12, followed as `followed` says, its card the request and the solution, its research's words these versions,
  /// what the engine says is new in its card these sections, and the messages not read these.
  const spoken = (
    news: Region[],
    followed = true,
    solution?: Version[],
    unreadMessages: Region[] = [],
  ): { item: Item; page: PageState } => {
    const i = itemOf(12);
    const item = { ...i, work: { ...i.work, followed, seen: SEEN, news, unreadMessages } };
    const base = pageOf(item);
    if (base === null || !('page' in base)) throw new Error('no page');
    const by = { kind: 'run', run: 1, cell: 'research' } as const;
    return {
      item,
      page: {
        page: {
          ...base.page,
          outline: { ...base.page.outline, card: ['request', 'solution'] },
          blocks: [
            { name: 'research_words', versions: VERSIONS },
            { name: 'request', versions: [said(2, 1, by, { reply: false })] },
            { name: 'solution', versions: solution ?? [said(7, 1, by, { reply: false })] },
          ],
        },
      },
    };
  };
  type Ask = { way: 1 | -1; begin: boolean; seq: number };

  /// Draws the panel of item 12 with these sections new and these messages not read, and gives how to draw it again as
  /// another message is asked for, or the item is read again; `unreads` takes what it tells the console of the messages
  /// not read, and `open` is whether the window is out.
  async function panel(
    sent: Sent,
    news = NEWS,
    told: boolean[] = [],
    followed = true,
    follows: boolean[] = [],
    solution?: Version[],
    unread = UNREAD,
    unreads: (Region[] | null)[] = [],
    open = true,
    actWith: (work: number, what: Act, keepalive?: boolean) => Promise<unknown> = answered(sent),
  ) {
    const { item, page } = spoken(news, followed, solution, unread);
    if (root !== undefined) act(() => root?.unmount());
    document.body.innerHTML = '';
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    const r = root;
    const render = (area?: Ask, shown = item, out = open, shownPage = page) =>
      act(() =>
        r.render(
          <ItemTitlesProvider items={null}>
            <ItemPanel
              item={shown}
              page={shownPage}
              act={actWith}
              loadVersion={load}
              loadTalk={REPLIES.loadTalk}
              sayInTalk={REPLIES.sayInTalk}
              open={out}
              area={area}
              onArea={(found) => told.push(found)}
              onFollow={(on) => follows.push(on)}
              onUnread={(now) => unreads.push(now)}
            />
          </ItemTitlesProvider>,
        ),
      );
    render();
    await act(async () => undefined);
    return { el: container, render, item, page };
  }
  const key = (k: string, init: KeyboardEventInit = {}, on: EventTarget = window) =>
    act(() => {
      on.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true, ...init }));
    });
  /// Each section of the item tab by its name, with whether it stands as new and its head's words.
  const sections = (el: HTMLElement) =>
    [...el.querySelectorAll<HTMLElement>('.cw-body .cw-fold')].map((f) => [
      f.querySelector('.cw-fold-head')?.textContent,
      f.classList.contains('cw-fold-new'),
      f.hasAttribute('data-new'),
    ]);

  it('draws each section the engine says is new across the window with the word New by its name, and no other', async () => {
    const { el } = await panel([]);
    expect(sections(el)).toEqual([
      ['request', false, false],
      ['solution New', true, true],
    ]);
    expect(text(el, '.cw-fold-new .new-mark')).toEqual([NEW_WORD]);
    // Nothing is new where the engine says nothing is: no section stands as new.
    const none = await panel([], []);
    expect(sections(none.el)).toEqual([
      ['request', false, false],
      ['solution', false, false],
    ]);
  });

  // Reference: #589 as the owner settled it: a new section holds on the ground only the blocks that changed since what the
  // engine counts as read, and is told new by the word New in its head. Fails where an unchanged block stands on the
  // ground, where a changed one is left out, or where a lit block counts as an area of its own.
  it('lights only the blocks of a new section that changed since what the engine counts as read, and counts the section once', async () => {
    const by = { kind: 'run', run: 1, cell: 'research' } as const;
    const solution = [
      said(7, 1, by, { reply: false }),
      said(10, 2, by, { reply: false }),
      said(30, 3, by, { reply: false }),
    ];
    const news: Region[] = [{ kind: 'section', block: 'solution', read: 10 }];
    const { el } = await panel([], news, [], true, [], solution);
    const fold = el.querySelector('.cw-body .cw-fold-new') as HTMLElement;
    expect(fold.hasAttribute('data-new')).toBe(true);
    expect(el.querySelectorAll('[data-new]')).toHaveLength(1);
    const lit = [...fold.querySelectorAll('.cw-md-edit')];
    expect(lit.map((e) => [e.tagName, e.textContent, e.hasAttribute('data-edit')])).toEqual([
      ['P', 'The new way.', true],
      ['LI', 'two changed', true],
      ['LI', 'three added', true],
      ['TR', 'y9', true],
      ['DIV', 'code2', true],
    ]);
    // What did not change stands as it did: the paragraphs at each end, the first item and the table's head and first row.
    const unlit = (selector: string) => [...fold.querySelectorAll(selector)].map((e) => e.textContent);
    expect(unlit('.cw-md > p:not(.cw-md-edit)')).toEqual(['Intro stays.', 'End stays.']);
    expect(unlit('.cw-md li:not(.cw-md-edit)')).toEqual(['one']);
    expect(unlit('.cw-md tr:not(.cw-md-edit)')).toEqual(['ab', 'x1']);
    // The section the owner has no earlier version of has no block lit by itself. The first version of the solution has
    // the paragraphs at each end of the latest, so that a section compared with the first version, in place of standing
    // as new in its head alone, would have some blocks lit and not all.
    const whole = await panel([], [{ kind: 'section', block: 'solution', read: null }], [], true, [], solution);
    const wholeFold = whole.el.querySelector('.cw-body .cw-fold-new') as HTMLElement;
    expect(wholeFold.querySelectorAll('.cw-md-edit')).toHaveLength(0);
    // So does one that changed in every block.
    const every = [said(7, 1, by, { reply: false }), said(10, 2, by, { reply: false }), said(40, 4, by, { reply: false })];
    const all = await panel([], news, [], true, [], every);
    const allFold = all.el.querySelector('.cw-body .cw-fold-new') as HTMLElement;
    expect(allFold.querySelectorAll('.cw-md-edit')).toHaveLength(0);
  });

  it("draws each reply the engine says the owner has not read across the window with the word Unread and a clock, the others with a tick, and the owner's words with neither", async () => {
    const { el } = await panel([]);
    const drawn = replies(el);
    expect(
      drawn.map((m) => [
        wordsOf(m),
        m.hasAttribute('data-unread'),
        m.classList.contains('cw-message-unread'),
        m.querySelector('.new-mark')?.textContent ?? null,
      ]),
    ).toEqual([
      ['research_words/2', false, false, null],
      ['research_words/3', true, true, UNREAD_WORD],
      ['research_words/4', true, true, UNREAD_WORD],
    ]);
    // A reply itself is what a click turns, saying so on pointing at it, and pressed where it is read; it holds no mark
    // of its own to press.
    expect(drawn.map((m) => m.title)).toEqual([REPLY_READ.read, REPLY_READ.unread, REPLY_READ.unread]);
    expect(drawn.map((m) => [m.getAttribute('role'), m.getAttribute('aria-pressed')])).toEqual([
      ['button', 'true'],
      ['button', 'false'],
      ['button', 'false'],
    ]);
    expect(drawn.map((m) => m.querySelector('button'))).toEqual([null, null, null]);
    const mine = el.querySelector('.cw-message-owner') as HTMLElement;
    expect(wordsOf(mine)).toBe('research_words/1');
    expect(mine.hasAttribute('data-unread')).toBe(false);
    expect(mine.hasAttribute('data-turns')).toBe(false);
    expect(mine.querySelector('button')).toBeNull();
    expect(mine.querySelector('svg')?.getAttribute('aria-label')).toBe(TALK_WORDS.answered);
  });

  it('draws as new each section the engine names, as unread each message it names, none where none is, and no strip over the body that counts them', async () => {
    const { el } = await panel([]);
    expect(el.querySelectorAll('[data-new]')).toHaveLength(NEWS.length);
    expect(el.querySelectorAll('[data-unread]')).toHaveLength(UNREAD.length);
    expect(el.querySelector('.cw-fresh')).toBeNull();
    const one = await panel([], [], [], true, [], undefined, [UNREAD[1]]);
    expect(one.el.querySelectorAll('[data-new]')).toHaveLength(0);
    expect(one.el.querySelectorAll('[data-unread]')).toHaveLength(1);
    const none = await panel([], [], [], true, [], undefined, []);
    expect(none.el.querySelectorAll('[data-new], [data-unread]')).toHaveLength(0);
  });

  // The owner's reading of the conversation is by each message: a press marks it read and a second press unread, in
  // either order. The window tells the console the messages unread at once, and the engine each mark; it is the console
  // that draws the item again with what it was told.
  it('marks a reply read with a click on it, telling the console and the engine, and unread again with a second click', async () => {
    const sent: Sent = [];
    const unreads: (Region[] | null)[] = [];
    const { el, render, item } = await panel(sent, NEWS, [], true, [], undefined, UNREAD, unreads);
    act(() => reply(el, 3).click());
    await act(async () => {});
    expect(sent).toEqual([[12, { kind: 'mark', of: { kind: 'reply', block: 'research_words', at: 12 }, read: true }]]);
    expect(unreads).toEqual([[UNREAD[1]]]);
    // The console draws the item again with what the window told; the reply stands read, the other still unread.
    render(undefined, { ...item, work: { ...item.work, unreadMessages: [UNREAD[1]] } });
    expect([...el.querySelectorAll('[data-unread]')].map(wordsOf)).toEqual(['research_words/4']);
    expect(reply(el, 3).title).toBe(REPLY_READ.read);
    // A second press on the read reply marks it unread again, put after the one still unread.
    act(() => reply(el, 3).click());
    await act(async () => {});
    expect(sent.at(-1)).toEqual([12, { kind: 'mark', of: { kind: 'reply', block: 'research_words', at: 12 }, read: false }]);
    expect(unreads.at(-1)).toEqual([UNREAD[1], UNREAD[0]]);
  });

  it('takes back what it told the console where the engine refuses a mark, saying why', async () => {
    const sent: Sent = [];
    const unreads: (Region[] | null)[] = [];
    const refuse = (work: number, what: Act) => {
      sent.push([work, what]);
      return Promise.reject(new Error('The item is not followed'));
    };
    const { el } = await panel(sent, NEWS, [], true, [], undefined, UNREAD, unreads, true, refuse);
    act(() => reply(el, 4).click());
    await act(async () => {});
    expect(unreads).toEqual([[UNREAD[0]], null]);
    expect(text(el, '.failed')).toContain('The item is not followed');
  });

  it('turns nothing with a click on a message of an item not followed, which says why on pointing at it', async () => {
    const sent: Sent = [];
    const { el } = await panel(sent, [], [], false, [], undefined, []);
    const drawn = replies(el);
    expect(drawn).toHaveLength(3);
    expect(drawn.map((m) => [m.hasAttribute('data-turns'), m.title])).toEqual(Array(3).fill([false, REPLY_READ.notFollowed]));
    act(() => drawn[0].click());
    expect(sent).toEqual([]);
  });

  it('turns nothing where the click is on a link or a diff inside a message, or ends a selection of its words', async () => {
    const sent: Sent = [];
    const { el } = await panel(sent, NEWS, [], true, [], undefined, UNREAD);
    const third = reply(el, 3);
    const link = document.createElement('a');
    link.href = '#';
    third.appendChild(link);
    act(() => link.click());
    const diff = document.createElement('div');
    diff.className = 'cw-folded-diff';
    third.appendChild(diff);
    act(() => diff.click());
    const words = third.querySelector('.status-word') as HTMLElement;
    window.getSelection()?.selectAllChildren(words);
    act(() => words.click());
    window.getSelection()?.removeAllRanges();
    await act(async () => {});
    expect(sent).toEqual([]);
  });

  it('does nothing with r: marking what is new as read is no key but the owner leaving the item', async () => {
    const sent: Sent = [];
    await panel(sent);
    key('r');
    await act(async () => {});
    expect(sent).toEqual([]);
  });

  // Reference: the owner's choice, that the sections new in the card stay lit while the item is open and are read as the
  // owner switches to another item. Fails where the clear is sent at once, when the window opens, where it is not sent as
  // the window goes, or where one is sent for a window that showed nothing.
  describe('as the owner leaves the item', () => {
    /// Lets the timer the window leaves its clear to fire.
    const later = () => act(async () => void (await new Promise((done) => setTimeout(done, 0))));

    it('clears what is new in the card up to the place the page saw, once, as the window goes, and not while it stands', async () => {
      const sent: Sent = [];
      await panel(sent);
      await later();
      expect(sent).toEqual([]);
      act(() => root?.unmount());
      root = undefined;
      await later();
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
    });

    it('clears once as the window is shut, and not again up to the same place as the owner then leaves the item', async () => {
      const sent: Sent = [];
      const { render, item } = await panel(sent);
      render(undefined, item, false);
      await later();
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
      act(() => root?.unmount());
      root = undefined;
      await later();
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
    });

    /// The item and its page as read again once the work has this latest place.
    const readAt = (item: Item, page: PageState, seen: number) => {
      if (page === null || !('page' in page)) throw new Error('no page');
      return {
        item: { ...item, work: { ...item.work, seen } },
        page: { page: { ...page.page, summary: { ...page.page.summary, seen } } },
      };
    };

    it('clears up to the place the window showed last: what arrives while it is out is cleared, and what arrives once it is shut is not', async () => {
      const sent: Sent = [];
      const { render, item, page } = await panel(sent);
      // While the window is out, the item is read again at a later place: leaving clears up to it.
      const out = readAt(item, page, SEEN + 2);
      render(undefined, out.item, true, out.page);
      act(() => root?.unmount());
      root = undefined;
      await later();
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN + 2 }]]);
      // Shut, the window clears what it showed; read again at a later place with a section new, leaving clears nothing.
      const shut: Sent = [];
      const again = await panel(shut);
      again.render(undefined, again.item, false);
      await later();
      expect(shut).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
      const after = readAt(again.item, again.page, SEEN + 2);
      again.render(undefined, after.item, false, after.page);
      act(() => root?.unmount());
      root = undefined;
      await later();
      expect(shut).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
    });

    // Reference: the owner's choice that what is new in a card is read as the owner goes to another item. The window is
    // one part of the page and another item takes it: the item left is cleared by its own work and up to the place its
    // window showed, and the item gone to is not cleared by it. Fails where the item's number is not the window's key,
    // so that one window is kept for both, and where the clear goes to the work gone to.
    it('clears the item the owner leaves when another item takes the window, by that item\'s work and place, and clears nothing of the item it goes to', async () => {
      const sent: Sent = [];
      const a = spoken(NEWS, true, undefined, UNREAD);
      const second = itemOf(2);
      const b: Item = { ...second, work: { ...second.work, followed: true, seen: 30, news: NEWS, unreadMessages: [] } };
      const base = pageOf(b);
      if (base === null || !('page' in base)) throw new Error('no page');
      const bPage: PageState = { page: { ...base.page, outline: { ...base.page.outline, card: ['solution'] } } };
      container = document.createElement('div');
      document.body.append(container);
      root = createRoot(container);
      const r = root;
      const draw = (item: Item, page: PageState) =>
        act(() =>
          r.render(
            <ItemTitlesProvider items={null}>
              <ItemPanel
                item={item}
                page={page}
                act={answered(sent)}
                loadVersion={load}
                loadTalk={SILENT.loadTalk}
                sayInTalk={SILENT.sayInTalk}
              />
            </ItemTitlesProvider>,
          ),
        );
      draw(a.item, a.page);
      await act(async () => undefined);
      await later();
      expect(sent).toEqual([]);
      // Another item takes the window: the first is cleared, as its window showed it, and the second is not.
      draw(b, bPage);
      await act(async () => undefined);
      await later();
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
      // And back: the second is cleared by its own work and place.
      draw(a.item, a.page);
      await act(async () => undefined);
      await later();
      expect(sent).toEqual([
        [12, { kind: 'clear', upto: SEEN }],
        [2, { kind: 'clear', upto: 30 }],
      ]);
    });

    it('does not clear where nothing is new in the card, nor where the window was never out, however many messages are unread', async () => {
      const none: Sent = [];
      await panel(none, []);
      act(() => root?.unmount());
      root = undefined;
      await later();
      expect(none).toEqual([]);
      const shut: Sent = [];
      await panel(shut, NEWS, [], true, [], undefined, UNREAD, [], false);
      act(() => root?.unmount());
      root = undefined;
      await later();
      expect(shut).toEqual([]);
    });

    it('clears once the window was out, though it is shut when the owner leaves, and not where it is drawn again at once, as strict mode does', async () => {
      const first: Sent = [];
      const { render, item } = await panel(first);
      // The window drawn again with the item read again does not leave it.
      render(undefined, item);
      await later();
      expect(first).toEqual([]);
      // Strict mode mounts it, goes, and mounts it again before anything else happens.
      const sent: Sent = [];
      act(() => root?.unmount());
      container.innerHTML = '';
      const strict = createRoot(container);
      root = strict;
      const { page } = spoken(NEWS, true, undefined, UNREAD);
      act(() =>
        strict.render(
          <StrictMode>
            <ItemTitlesProvider items={null}>
              <ItemPanel item={item} page={page} act={answered(sent)} loadVersion={load} loadTalk={SILENT.loadTalk} sayInTalk={SILENT.sayInTalk} />
            </ItemTitlesProvider>
          </StrictMode>,
        ),
      );
      await later();
      expect(sent).toEqual([]);
      // Gone for good, it clears.
      act(() => strict.unmount());
      root = undefined;
      await later();
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
    });
  });

  // Reference: the owner's choice that what is new in an item is cleared once the owner has looked at its window for 3
  // seconds, the tab shown and in front, and as the tab is hidden or the page left, and that what was lit stays lit as
  // the window held it until the window goes. Fails where nothing is cleared while the window stands, where the look
  // begins with the tab hidden or not in front or goes on after it was lost, where it is not begun again when
  // something new arrives, where it clears past the place the window had when it began, where the lit sections go out
  // as the engine counts them cleared, or where a clear is sent for the page left that the browser may cut off.
  describe('as the owner looks at the item', () => {
    let focused = true;
    beforeEach(() => {
      focused = true;
      vi.spyOn(document, 'hasFocus').mockImplementation(() => focused);
      vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    });
    afterEach(() => {
      vi.useRealTimers();
      Reflect.deleteProperty(document, 'visibilityState');
    });
    const pass = (ms: number) => act(async () => void vi.advanceTimersByTime(ms));
    /// The window told that the tab was shown or hidden, or gained or lost the focus.
    const hide = (hidden: boolean) =>
      act(() => {
        Object.defineProperty(document, 'visibilityState', { configurable: true, value: hidden ? 'hidden' : 'visible' });
        document.dispatchEvent(new Event('visibilitychange'));
      });
    const focus = (on: boolean) =>
      act(() => {
        focused = on;
        window.dispatchEvent(new Event(on ? 'focus' : 'blur'));
      });
    /// The item and its page as read again with these areas new and the work at this latest place.
    const readWith = (item: Item, page: PageState, news: Region[], seen: number) => {
      if (page === null || !('page' in page)) throw new Error('no page');
      return {
        item: { ...item, work: { ...item.work, seen, news } },
        page: { page: { ...page.page, summary: { ...page.page.summary, seen, news } } },
      };
    };

    it('clears what is new after 3 seconds, once, and keeps it lit as it was until the window goes', async () => {
      const sent: Sent = [];
      const { el, render, item, page } = await panel(sent);
      await pass(2900);
      expect(sent).toEqual([]);
      await pass(100);
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
      // The engine now says nothing is new: the window lights what it lit before, and sends nothing more.
      const cleared = readWith(item, page, [], SEEN);
      render(undefined, cleared.item, true, cleared.page);
      await act(async () => undefined);
      await pass(10_000);
      expect(el.querySelectorAll('.cw-fold-new .new-mark')).toHaveLength(1);
      expect(sent).toHaveLength(1);
      act(() => root?.unmount());
      root = undefined;
      await pass(10);
      expect(sent).toHaveLength(1);
    });

    it('keeps the blocks that changed lit after the clear, and stops lighting them once the window is shut', async () => {
      const by = { kind: 'run', run: 1, cell: 'research' } as const;
      const solution = [said(7, 1, by, { reply: false }), said(10, 2, by, { reply: false }), said(30, 3, by, { reply: false })];
      const news: Region[] = [{ kind: 'section', block: 'solution', read: 10 }];
      const sent: Sent = [];
      const { el, render, item, page } = await panel(sent, news, [], true, [], solution);
      const lit = () => [...el.querySelectorAll('.cw-md-edit')].map((e) => e.textContent);
      const before = lit();
      expect(before.length).toBeGreaterThan(0);
      await pass(3000);
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
      const cleared = readWith(item, page, [], SEEN);
      render(undefined, cleared.item, true, cleared.page);
      await act(async () => undefined);
      await act(async () => undefined);
      expect(lit()).toEqual(before);
      render(undefined, cleared.item, false, cleared.page);
      await act(async () => undefined);
      expect(el.querySelectorAll('.cw-fold-new')).toHaveLength(0);
    });

    it('does not begin the look with the window not in front, begins it once it is, and stops it where it is lost', async () => {
      focused = false;
      const sent: Sent = [];
      await panel(sent);
      await pass(5000);
      expect(sent).toEqual([]);
      await focus(true);
      await pass(3000);
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
      const lost: Sent = [];
      focused = true;
      await panel(lost);
      await pass(2000);
      await focus(false);
      await pass(5000);
      expect(lost).toEqual([]);
    });

    it('clears at once as the tab is hidden, by a request that finishes after the page, and does not begin the look while it is hidden', async () => {
      const calls: [number, Act, boolean | undefined][] = [];
      const record = (work: number, what: Act, keepalive?: boolean) => {
        calls.push([work, what, keepalive]);
        return Promise.resolve(null);
      };
      await panel([], NEWS, [], true, [], undefined, UNREAD, [], true, record);
      await pass(1000);
      await hide(true);
      expect(calls).toEqual([[12, { kind: 'clear', upto: SEEN }, true]]);
      // Closing the tab hides it and then leaves the page: the clear sent as it was hidden is the one that finishes, and
      // none is sent again up to the same place.
      act(() => void window.dispatchEvent(new Event('pagehide')));
      expect(calls).toHaveLength(1);
      const apart: Sent = [];
      await panel(apart);
      await pass(5000);
      expect(apart).toEqual([]);
      await hide(false);
      await pass(3000);
      expect(apart).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
    });

    it('begins the look again where another area is new, and clears up to the place the window had when the look began', async () => {
      const sent: Sent = [];
      const { render, item, page } = await panel(sent);
      await pass(2000);
      // The item read again at a later place, nothing more new: the look goes on, and clears up to where it began.
      const later = readWith(item, page, NEWS, SEEN + 2);
      render(undefined, later.item, true, later.page);
      await pass(1000);
      expect(sent).toEqual([[12, { kind: 'clear', upto: SEEN }]]);
      // Another area new at a later place begins it again: it clears 3 seconds after, up to that place.
      const more = readWith(item, page, [...NEWS, { kind: 'section', block: 'request', read: null }], SEEN + 5);
      render(undefined, more.item, true, more.page);
      await pass(2900);
      expect(sent).toHaveLength(1);
      await pass(100);
      expect(sent).toEqual([
        [12, { kind: 'clear', upto: SEEN }],
        [12, { kind: 'clear', upto: SEEN + 5 }],
      ]);
    });

    it('sends the clear for the page left by a request that finishes after it, once, and not up to a place already cleared', async () => {
      focused = false;
      const calls: [number, Act, boolean | undefined][] = [];
      await panel([], NEWS, [], true, [], undefined, UNREAD, [], true, (work, what, keepalive) => {
        calls.push([work, what, keepalive]);
        return Promise.resolve(null);
      });
      act(() => void window.dispatchEvent(new Event('pagehide')));
      expect(calls).toEqual([[12, { kind: 'clear', upto: SEEN }, true]]);
      act(() => void window.dispatchEvent(new Event('pagehide')));
      expect(calls).toHaveLength(1);
    });
  });

  it('follows the item with f, and stops following it with f again, telling the console at once, but not while a box has the keys nor with Ctrl, Alt or Meta held', async () => {
    const sent: Sent = [];
    const follows: boolean[] = [];
    const { el } = await panel(sent, [], [], false, follows);
    key('f', { ctrlKey: true });
    key('f', { metaKey: true });
    key('f', { altKey: true });
    key('f', {}, draftBox(el));
    expect([sent, follows]).toEqual([[], []]);
    key('f');
    await act(async () => undefined);
    // The item read again still says it is not followed: the window goes by what the owner asked, and f lets it go.
    key('f');
    await act(async () => undefined);
    expect(sent).toEqual([
      [12, { kind: 'follow' }],
      [12, { kind: 'unfollow' }],
    ]);
    expect(follows).toEqual([true, false]);
  });

  it('stops following an item followed with f, and takes back what it told the console where the engine refuses it, saying why', async () => {
    const sent: Sent = [];
    const follows: boolean[] = [];
    const { item, page } = spoken([], true);
    const refuse = (work: number, what: Act) => {
      sent.push([work, what]);
      return Promise.reject(new Error('The engine could not keep it'));
    };
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    const r = root;
    act(() =>
      r.render(
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={page}
            act={refuse}
            loadVersion={load}
            loadTalk={SILENT.loadTalk}
            sayInTalk={SILENT.sayInTalk}
            onFollow={(on) => follows.push(on)}
          />
        </ItemTitlesProvider>,
      ),
    );
    await act(async () => undefined);
    key('f');
    await act(async () => undefined);
    expect(sent).toEqual([[12, { kind: 'unfollow' }]]);
    expect(follows).toEqual([false, true]);
    expect(text(container, '.failed')).toContain('The engine could not keep it');
  });

  it('brings the first message not read into view where it is asked, the replies in the order they stand, then the next after it, and says it has none after the last', async () => {
    const scrolled: string[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      scrolled.push(wordsOf(this) || (this.querySelector('.cw-fold-head')?.textContent ?? ''));
    });
    const told: boolean[] = [];
    const { render } = await panel([], NEWS, told);
    render({ way: 1, begin: true, seq: 1 });
    expect(scrolled).toEqual(['research_words/3']);
    render({ way: 1, begin: false, seq: 2 });
    expect(scrolled).toEqual(['research_words/3', 'research_words/4']);
    render({ way: 1, begin: false, seq: 3 });
    expect(scrolled).toHaveLength(2);
    expect(told).toEqual([true, true, false]);
    // Backwards, from the last: the last message not read, then the one before it.
    render({ way: -1, begin: true, seq: 4 });
    render({ way: -1, begin: false, seq: 5 });
    expect(scrolled.slice(2)).toEqual(['research_words/4', 'research_words/3']);
    // The same ask drawn again goes nowhere.
    render({ way: -1, begin: false, seq: 5 });
    expect(scrolled).toHaveLength(4);
  });

  it('walks no section of the card that is new, only the messages not read, and has none to bring where none is unread', async () => {
    const scrolled: string[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      scrolled.push(wordsOf(this) || (this.querySelector('.cw-fold-head')?.textContent ?? ''));
    });
    const told: boolean[] = [];
    const { render } = await panel([], NEWS, told, true, [], undefined, []);
    render({ way: 1, begin: true, seq: 1 });
    expect(scrolled).toEqual([]);
    expect(told).toEqual([false]);
  });

  it('goes on to the message after the one it brought last where that one was marked read since, and not back to the first', async () => {
    const scrolled: string[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      scrolled.push(wordsOf(this));
    });
    const { render, item } = await panel([], NEWS, []);
    render({ way: 1, begin: true, seq: 1 });
    // The owner marked the first read: it stands drawn, no longer unread, and the walk goes on after it.
    render({ way: 1, begin: false, seq: 2 }, { ...item, work: { ...item.work, unreadMessages: [UNREAD[1]] } });
    expect(scrolled).toEqual(['research_words/3', 'research_words/4']);
  });
});

// Reference: decision an-items-conversation-holds-every-message-of-its-participants and decision
// an-item-has-one-draft-with-one-chosen-recipient: the item's conversation is one section, an unread message to the owner
// drawn as an unread reply is; the owner's words go at once to the recipient chosen, follow the item, and the draft keeps
// what was not taken.
describe('the talk with the architect in the window', () => {
  const MIN = 60_000;
  /// The talk of an item: the owner asked, the architect answered, and the owner's last words wait for an answer.
  const TALK: TalkMessage[] = [
    { n: 1, at: Date.now() - 50 * MIN, from: 'owner', actor: 'Owner', after: 0, text: 'Why is it back at the implementation?', answered: true },
    {
      n: 2, at: Date.now() - 30 * MIN, from: 'architect',
      actor: { Architect: { project: 'wf-agents', work: 1, run: 2, call: 3 } },
      after: 1, text: 'The review asked for the old counts too.', answered: true,
    },
    { n: 3, at: Date.now() - 10 * MIN, from: 'owner', actor: 'Owner', after: 2, text: 'Then merge it today.', answered: false },
  ];
  type Talking = Pick<ReturnType<typeof talking>, 'loadTalk' | 'sayInTalk'>;
  type Ask = { way: 1 | -1; begin: boolean; seq: number };

  /// Draws, in a root of its own, the window of item `item` (2, whose work runs and waits on the owner for nothing),
  /// followed as `followed` says, with these sections new and these messages not read, this talk and the card `card`;
  /// gives what it told the console of following the item and of the messages not read, and how to draw it again, as the
  /// item read again or another message asked for.
  async function talkPanel(
    o: {
      news?: Region[];
      unread?: Region[];
      followed?: boolean;
      talk?: Talking;
      item?: number;
      card?: string[];
      told?: boolean[];
    } = {},
  ) {
    const i = itemOf(o.item ?? 2);
    const item: Item = {
      ...i,
      work: { ...i.work, followed: o.followed ?? true, seen: 30, news: o.news ?? [], unreadMessages: o.unread ?? [] },
    };
    const base = pageOf(item);
    if (base === null || !('page' in base)) throw new Error('no page');
    const page: PageState = { page: { ...base.page, outline: { ...base.page.outline, card: o.card ?? [] } } };
    const t = o.talk ?? talking(TALK);
    const follows: boolean[] = [];
    const unreads: (Region[] | null)[] = [];
    const sent: Sent = [];
    if (root !== undefined) act(() => root?.unmount());
    document.body.innerHTML = '';
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    const r = root;
    const render = (shown: Item = item, area?: Ask) =>
      act(() =>
        r.render(
          <ItemTitlesProvider items={null}>
            <ItemPanel
              item={shown}
              page={page}
              act={answered(sent)}
              loadTalk={t.loadTalk}
              sayInTalk={t.sayInTalk}
              area={area}
              onArea={(found) => o.told?.push(found)}
              onFollow={(on) => follows.push(on)}
              onUnread={(now) => unreads.push(now)}
            />
          </ItemTitlesProvider>,
        ),
      );
    render();
    await act(async () => undefined);
    return { el: container, follows, unreads, sent, render, item };
  }
  /// The messages of the talk as the window draws them.
  const talkMessages = (el: HTMLElement) => [...architect(el).querySelectorAll<HTMLElement>('.cw-message')];
  /// What pointing at the mark of each message of the talk says.
  // What each message says on pointing at it: the owner's own, its mark of whether the architect answered; the
  // architect's, whether it is read and what a click on it does.
  const marks = (el: HTMLElement) =>
    talkMessages(el).map((m) => (m.classList.contains('cw-message-owner') ? m.querySelector('svg')?.getAttribute('aria-label') : m.title));

  it('stands as one section named Conversation and holds the talk in order, each heading naming its two roles and who wrote it', async () => {
    const { el, item } = await talkPanel();
    // The window ends with the item's record of changes, which holds the item's adding alone.
    expect(text(el, '.drawer-body > .cw-fold > .cw-fold-head')).toEqual([`${WINDOW_SECTIONS.talk} 3`, 'Changes 1']);
    expect(
      talkMessages(el).map((m) => [
        m.className,
        m.querySelector('.status-word')?.textContent,
        m.querySelector('.status-word + span')?.textContent,
        m.querySelector('.cw-md')?.textContent,
        m.getAttribute('data-talk'),
      ]),
    ).toEqual([
      ['cw-message cw-message-owner', 'owner → architect', 'the owner', TALK[0].text, '1'],
      ['cw-message', 'architect → owner', `the architect of ${item.project}`, TALK[1].text, '2'],
      ['cw-message cw-message-owner', 'owner → architect', 'the owner', TALK[2].text, '3'],
    ]);
    // Each mark says whether the one the message is for has taken it in: the architect answered the owner's first words
    // and not the last, and the owner has read the architect's.
    expect(marks(el)).toEqual([TALK_WORDS.answered, REPLY_READ.read, TALK_WORDS.waiting]);
    // Only the owner's own words carry a drawn mark; the architect's is told by its words and its ground alone.
    expect(talkMessages(el).map((m) => m.querySelector('svg')?.getAttribute('class'))).toEqual([
      'cw-taken',
      undefined,
      'cw-waiting',
    ]);
  });

  it('draws a message of the architect the owner has not read as an unread reply is', async () => {
    const { el } = await talkPanel({ unread: [{ kind: 'talk', n: 2 }] });
    expect(
      talkMessages(el).map((m) => [
        m.classList.contains('cw-message-unread'),
        m.hasAttribute('data-unread'),
        m.querySelector('.new-mark')?.textContent ?? null,
      ]),
    ).toEqual([
      [false, false, null],
      [true, true, UNREAD_WORD],
      [false, false, null],
    ]);
    expect(marks(el)[1]).toBe(REPLY_READ.unread);
    // The section itself is not drawn as new: its head stands as every section's does.
    expect(architect(el).classList.contains('cw-fold-new')).toBe(false);
  });

  it("marks a message of the architect read with a click on it, and unread again with a second, telling the console and the engine, and turns nothing on the owner's own words", async () => {
    const { el, sent, unreads, render, item } = await talkPanel({ unread: [{ kind: 'talk', n: 2 }] });
    expect(talkMessages(el).map((m) => m.hasAttribute('data-turns'))).toEqual([false, true, false]);
    act(() => talkMessages(el)[1].click());
    await act(async () => {});
    expect(sent).toEqual([[2, { kind: 'mark', of: { kind: 'talk', n: 2 }, read: true }]]);
    expect(unreads).toEqual([[]]);
    render({ ...item, work: { ...item.work, unreadMessages: [] } });
    expect(marks(el)[1]).toBe(REPLY_READ.read);
    act(() => talkMessages(el)[1].click());
    await act(async () => {});
    expect(sent.at(-1)).toEqual([2, { kind: 'mark', of: { kind: 'talk', n: 2 }, read: false }]);
    expect(unreads.at(-1)).toEqual([{ kind: 'talk', n: 2 }]);
  });

  it("turns nothing with a click on the architect's messages of an item not followed, which say why", async () => {
    const { el, sent } = await talkPanel({ followed: false });
    const message = talkMessages(el)[1];
    expect([message.hasAttribute('data-turns'), message.title]).toEqual([false, REPLY_READ.notFollowed]);
    act(() => message.click());
    expect(sent).toEqual([]);
  });

  it("reads the architect's messages as the owner says something to the architect, and tells the console nothing where none is unread", async () => {
    const t = talking(TALK);
    const unread = await talkPanel({ unread: [{ kind: 'talk', n: 2 }], talk: t });
    choose(unread.el, 'architect');
    type(architect(unread.el).querySelector('textarea') as HTMLTextAreaElement, 'Then merge it today.');
    await act(async () => button(architect(unread.el), 'Send').click());
    expect(unread.unreads).toEqual([[]]);
    const read = await talkPanel({ talk: talking(TALK) });
    choose(read.el, 'architect');
    type(architect(read.el).querySelector('textarea') as HTMLTextAreaElement, 'And the tests?');
    await act(async () => button(architect(read.el), 'Send').click());
    expect(read.unreads).toEqual([]);
  });

  // Fails where a message to a line reads the messages of another role, or an old reply, whose mark is the owner's own.
  it("reads, as the engine takes the owner's words, only the unread messages of the recipient chosen, and no old reply of that line", async () => {
    const old: TalkMessage = {
      n: 0, at: Date.now() - 60 * MIN, place: 1, from: 'engineer', to: 'owner', actor: null, after: 0,
      text: 'An earlier reply.', answered: true,
      words: { block: 'implement_words', original: 'implement_words', cell: 'implement', version: 2, carried: null },
    };
    const line: TalkMessage = {
      n: 4, at: Date.now() - 5 * MIN, from: 'engineer', to: 'owner', actor: null, after: 0, text: 'The counts are in.',
      answered: false,
    };
    const t = talking([old, ...TALK, line]);
    const talk: Talking = {
      ...t,
      loadTalk: (item: number, asked?: TalkAsked) =>
        t.loadTalk(item, asked).then((read) => ({ ...read, recipients: canTake('architect', 'engineer') })),
    };
    const unread: Region[] = [
      { kind: 'talk', n: 2 },
      { kind: 'talk', n: 4 },
      { kind: 'reply', block: 'implement_words', at: 1, version: 2 },
    ];
    const { el, unreads } = await talkPanel({ unread, talk });
    choose(el, 'engineer');
    type(draftBox(el), 'Then merge it.');
    await act(async () => button(architect(el), 'Send').click());
    expect(t.said.map(([, m]) => m.to)).toEqual(['engineer']);
    expect(unreads).toEqual([[unread[0], unread[2]]]);
  });

  it('sends what the owner types to the architect once, as having read the talk to its last message, shows it at once and follows the item, telling the console and sending no act', async () => {
    const t = talking(TALK, true);
    const { el, follows, sent } = await talkPanel({ followed: false, talk: t });
    const box = architect(el).querySelector('textarea') as HTMLTextAreaElement;
    expect(box.getAttribute('aria-label')).toBe(TALK_WORDS.box);
    // Whom the words go to is the recipient chosen, and no line under the box says it again.
    expect(text(architect(el), '.write-readers')).toEqual([]);
    expect(button(architect(el), 'Send').disabled).toBe(true);
    choose(el, 'architect');
    type(box, '  Merge it after the review.  ');
    act(() => button(architect(el), 'Send').click());
    act(() => button(architect(el), 'Send').click());
    expect(t.said).toEqual([[2, { to: 'architect', after: 3, text: 'Merge it after the review.' }]]);
    expect(button(architect(el), 'Send').disabled).toBe(true);
    await act(async () => t.answers[0].yes());
    const last = talkMessages(el).at(-1) as HTMLElement;
    expect([last.className, last.getAttribute('data-talk'), last.querySelector('.cw-md')?.textContent]).toEqual([
      'cw-message cw-message-owner',
      '4',
      'Merge it after the review.',
    ]);
    expect(marks(el).at(-1)).toBe(TALK_WORDS.waiting);
    expect(box.value).toBe('');
    expect(follows).toEqual([true]);
    expect(sent).toEqual([]);
    // In an item followed already, the console is told nothing.
    const followed = await talkPanel({ talk: talking(TALK) });
    choose(followed.el, 'architect');
    type(architect(followed.el).querySelector('textarea') as HTMLTextAreaElement, 'And the tests?');
    await act(async () => button(architect(followed.el), 'Send').click());
    expect(followed.follows).toEqual([]);
  });

  // Reference: decision a-message-is-sent-by-send-or-command-enter. Fails where Enter alone sends, or where Command and
  // Enter does not.
  it('sends from the box on Command and Enter, or Control and Enter, as Send does, names those keys in Send, and leaves Enter alone to start a new line', async () => {
    const t = talking(TALK);
    const { el } = await talkPanel({ talk: t });
    const box = architect(el).querySelector('textarea') as HTMLTextAreaElement;
    // Whether the box's own handling of the key went on: false where the page took the key for itself.
    const press = (keys: KeyboardEventInit) => {
      let went = true;
      act(() => {
        went = box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true, ...keys }));
      });
      return went;
    };
    expect(button(architect(el), 'Send').dataset.keys).toBe(MESSAGE_BOX.key);
    press({ metaKey: true });
    expect(t.said).toEqual([]);
    type(box, 'Merge it after the review.');
    // Enter alone and Shift and Enter are the box's own: they start a new line and send nothing.
    expect([press({}), press({ shiftKey: true })]).toEqual([true, true]);
    press({ metaKey: true, isComposing: true });
    expect(t.said).toEqual([]);
    expect(press({ metaKey: true })).toBe(false);
    await act(async () => {});
    expect(t.said).toEqual([[2, { to: 'architect', after: 3, text: 'Merge it after the review.' }]]);
    type(box, 'And the tests?');
    press({ ctrlKey: true });
    await act(async () => {});
    expect(t.said.map(([, m]) => m.text)).toEqual(['Merge it after the review.', 'And the tests?']);
  });

  // Reference: decision an-item-has-one-draft-with-one-chosen-recipient. The lines offered are those that may ask the
  // owner (principle who-asks-can-be-spoken-to): a line that has not started is greyed. Fails where a fresh draft has
  // no recipient chosen, where pressing a recipient sends, or where a line that cannot take a message can be chosen or
  // says nothing of why.
  it('offers the architect chosen and the lines after it, greys a line that cannot take a message and says why, and chooses without sending', async () => {
    const line: TalkMessage = {
      n: 4, at: Date.now() - 5 * MIN, from: 'engineer', to: 'owner', actor: null, after: 0, text: 'The counts are in.',
      answered: false,
    };
    const t = talking([...TALK, line]);
    const why = 'the line `deep_researcher` has not started or no longer has a task that can take messages';
    const talk: Talking = {
      ...t,
      loadTalk: (item: number, asked?: TalkAsked) => t.loadTalk(item, asked).then((read) => ({
        ...read, recipients: [...canTake('architect', 'engineer'), { role: 'deep_researcher', refused: why }],
      })),
    };
    const { el } = await talkPanel({ talk });
    expect(recipientChoices(el).map((b) => [b.textContent, b.disabled, b.title])).toEqual([
      ['architect', false, TALK_WORDS.writeTo('architect')],
      ['engineer', false, TALK_WORDS.writeTo('engineer')],
      ['deep_researcher', true, TALK_WORDS.cannot('deep_researcher', why)],
    ]);
    // A fresh draft goes to the architect, lit with no other mark.
    expect(chosen(el)).toBe('architect');
    expect(recipientChoices(el).map((b) => b.textContent)).toEqual(['architect', 'engineer', 'deep_researcher']);
    type(draftBox(el), 'Which counts?');
    choose(el, 'engineer');
    expect(chosen(el)).toBe('engineer');
    expect(t.said).toEqual([]);
    // Reply chooses the role it answers, and sends nothing either.
    choose(el, 'architect');
    act(() => button(el, TALK_WORDS.reply('engineer')).click());
    expect(chosen(el)).toBe('engineer');
    expect(t.said).toEqual([]);
    await act(async () => button(architect(el), 'Send').click());
    expect(t.said.map(([, m]) => [m.to, m.text])).toEqual([['engineer', 'Which counts?']]);
  });

  it("keeps what is typed in the talk's box by the item, and gives it up only once the engine has taken it, saying why where it did not", async () => {
    const refusing: Talking = { ...talking(TALK), sayInTalk: () => Promise.reject(new Error('The engine keeps no talks')) };
    const box = (el: HTMLElement) => architect(el).querySelector('textarea') as HTMLTextAreaElement;
    const first = await talkPanel({ talk: refusing });
    type(box(first.el), 'Half a question');
    // Another item's box is its own.
    const other = await talkPanel({ talk: refusing, item: 3 });
    expect(box(other.el).value).toBe('');
    const again = await talkPanel({ talk: refusing });
    expect(box(again.el).value).toBe('Half a question');
    choose(again.el, 'architect');
    await act(async () => button(architect(again.el), 'Send').click());
    expect(box(again.el).value).toBe('Half a question');
    expect(text(architect(again.el), '.failed')).toEqual([TALK_WORDS.refused('architect', 'The engine keeps no talks')]);
    const later = await talkPanel({ talk: refusing });
    expect(box(later.el).value).toBe('Half a question');
  });

  it('says while the talk is read and where it could not be, and takes what the owner says all the same', async () => {
    const reading = await talkPanel({ talk: { ...talking(), loadTalk: () => new Promise<TalkPage>(() => undefined) } });
    expect(text(architect(reading.el), 'p')).toEqual([TALK_WORDS.reading]);
    const why = '/api/v1/items/2/talk answered 500';
    const failed = await talkPanel({ talk: { ...talking(), loadTalk: () => Promise.reject(new Error(why)) } });
    expect(text(architect(failed.el), 'p.failed')).toEqual([TALK_WORDS.unreadable(why)]);
    expect(architect(failed.el).querySelector('textarea')).not.toBeNull();
  });

  it('reads the talk again only when the number of its latest message changes, and not for any other entry of the work', async () => {
    let reads = 0;
    const counting: Talking = {
      ...talking(TALK),
      loadTalk: (item, asked) => {
        reads += 1;
        return talking(reads === 1 ? TALK.slice(0, 2) : TALK).loadTalk(item, asked);
      },
    };
    const { el, render, item } = await talkPanel({ talk: counting });
    expect(talkMessages(el)).toHaveLength(2);
    render(item);
    await act(async () => undefined);
    // A new entry of the work that is no message of the talk reads nothing.
    render({ ...item, work: { ...item.work, seen: 31 } });
    await act(async () => undefined);
    expect(reads).toBe(1);
    render({ ...item, work: { ...item.work, seen: 32, talked: 3 } });
    await act(async () => undefined);
    expect(reads).toBe(2);
    expect(talkMessages(el)).toHaveLength(3);
  });

  /// A talk of this many messages, the owner's odd and the architect's even, each said a minute after the one before
  /// and having read it.
  const long = (count: number): TalkMessage[] =>
    Array.from({ length: count }, (_, i) => ({
      n: i + 1,
      at: Date.now() - (count - i) * MIN,
      from: i % 2 === 0 ? ('owner' as const) : ('architect' as const),
      after: i,
      text: `message ${i + 1}`,
      answered: false,
    }));
  /// The numbers of the messages of the talk the window draws, in order.
  const drawnNumbers = (el: HTMLElement) => talkMessages(el).map((m) => Number(m.getAttribute('data-talk')));
  const numbers = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => from + i);

  it('draws the latest page of a long talk, counts every message, and reads the page before the oldest drawn at a press', async () => {
    const asked: (TalkAsked | undefined)[] = [];
    const t: Talking = {
      ...talking(long(30)),
      loadTalk: (item, a) => {
        asked.push(a);
        return talking(long(30)).loadTalk(item, a);
      },
    };
    const { el } = await talkPanel({ talk: t });
    expect(drawnNumbers(el)).toEqual(numbers(23, 30));
    expect(text(el, '.drawer-body > .cw-fold > .cw-fold-head')[0]).toBe(`${WINDOW_SECTIONS.talk} 30`);
    await act(async () => button(architect(el), PART_WORDS.earlier(8)).click());
    expect(drawnNumbers(el)).toEqual(numbers(15, 30));
    expect(asked).toEqual([{ count: 8 }, { before: 23, count: 8 }]);
    // The last page before the first holds what is left, and then no button stands.
    await act(async () => button(architect(el), PART_WORDS.earlier(8)).click());
    await act(async () => button(architect(el), PART_WORDS.earlier(6)).click());
    expect(drawnNumbers(el)).toEqual(numbers(1, 30));
    expect(button(architect(el), PART_WORDS.earlier(8))).toBeUndefined();
    // Each message is marked answered as the latest read says: the architect read up to 29, the owner up to 28.
    expect(marks(el).slice(-3)).toEqual([REPLY_READ.read, TALK_WORDS.answered, REPLY_READ.read]);
  });

  it('adds what is said after the newest drawn, so that what is in view stays, the latest page again only where more than a page holds came', async () => {
    let talk = long(10);
    const asked: (TalkAsked | undefined)[] = [];
    const t: Talking = {
      ...talking(),
      loadTalk: (item, a) => {
        asked.push(a);
        return talking(talk).loadTalk(item, a);
      },
    };
    const { el, render, item } = await talkPanel({ talk: t });
    expect(drawnNumbers(el)).toEqual(numbers(3, 10));
    // Twenty more came between two reads: they are added after the newest drawn, and nothing drawn goes.
    talk = long(30);
    render({ ...item, work: { ...item.work, talked: 30 } });
    await act(async () => undefined);
    expect(drawnNumbers(el)).toEqual(numbers(3, 30));
    // More than a page holds came: the latest page is drawn again, rather than a gap left.
    talk = long(200);
    render({ ...item, work: { ...item.work, talked: 200 } });
    await act(async () => undefined);
    expect(drawnNumbers(el)).toEqual(numbers(193, 200));
    expect(asked).toEqual([{ count: 8 }, { before: 31, count: 20 }, { count: 8 }]);
  });

  it('reads the talk again at the next change of the work where a read failed, and not before', async () => {
    let fails = true;
    let reads = 0;
    const t: Talking = {
      ...talking(),
      loadTalk: (item, a) => {
        reads += 1;
        return fails ? Promise.reject(new Error('the engine is down')) : talking(long(10)).loadTalk(item, a);
      },
    };
    const { el, render, item } = await talkPanel({ talk: t });
    expect(text(architect(el), 'p.failed')).toEqual([TALK_WORDS.unreadable('the engine is down')]);
    render(item);
    await act(async () => undefined);
    expect(reads).toBe(1);
    fails = false;
    render({ ...item, work: { ...item.work, seen: 31 } });
    await act(async () => undefined);
    expect(reads).toBe(2);
    expect(drawnNumbers(el)).toEqual(numbers(3, 10));
    expect(text(architect(el), 'p.failed')).toEqual([]);
  });

  it('reads the pages before the oldest drawn until m reaches a message of the architect the owner has not read', async () => {
    const scrolled: string[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      scrolled.push(this.getAttribute('data-talk') ?? '');
    });
    const told: boolean[] = [];
    const { el, render, item } = await talkPanel({ unread: [{ kind: 'talk', n: 4 }], talk: talking(long(30)), told });
    expect(drawnNumbers(el)).toEqual(numbers(23, 30));
    render(item, { way: 1, begin: true, seq: 1 });
    for (let i = 0; i < 4; i++) await act(async () => undefined);
    expect(drawnNumbers(el)).toEqual(numbers(4, 30));
    expect(scrolled).toEqual(['4']);
    expect(told).toEqual([true]);
  });

  // A page before the oldest drawn that could not be read as m walked back is read again as m walks once the work has
  // changed since, though nothing new was said in the talk, which reads nothing again by itself: m then reaches the
  // message the blue number counts, and the line that said the page could not be read goes. Fails where the failure
  // stands until someone speaks, m passing the message by at every press.
  it('reads a page before the oldest again as m walks once the work changed since it could not be read', async () => {
    const scrolled: string[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      scrolled.push(this.getAttribute('data-talk') ?? '');
    });
    let fails = true;
    const t: Talking = {
      ...talking(long(30)),
      loadTalk: (item, a) =>
        a?.before !== undefined && fails
          ? Promise.reject(new Error('the engine is down'))
          : talking(long(30)).loadTalk(item, a),
    };
    const told: boolean[] = [];
    const { el, render, item } = await talkPanel({ unread: [{ kind: 'talk', n: 10 }], talk: t, told });
    render(item, { way: 1, begin: true, seq: 1 });
    for (let i = 0; i < 4; i++) await act(async () => undefined);
    expect(drawnNumbers(el)).toEqual(numbers(23, 30));
    expect(text(architect(el), 'p.failed')).toHaveLength(1);
    // The engine is up again and the work changed, nothing being said in the talk; the owner presses m again.
    fails = false;
    render({ ...item, work: { ...item.work, seen: 31 } }, { way: 1, begin: true, seq: 2 });
    for (let i = 0; i < 4; i++) await act(async () => undefined);
    expect(drawnNumbers(el)).toEqual(numbers(10, 30));
    expect(scrolled).toEqual(['10']);
    expect(told.at(-1)).toBe(true);
    expect(text(architect(el), 'p.failed')).toEqual([]);
  });

  it('brings a message of the architect not read into view as m walks, opening the section where the owner folded it', async () => {
    localStorage.setItem('console-window-folded', JSON.stringify([WINDOW_SECTIONS.talk]));
    const scrolled: string[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      scrolled.push(this.getAttribute('data-talk') ?? '');
    });
    const told: boolean[] = [];
    const { el, render, item } = await talkPanel({ unread: [{ kind: 'talk', n: 2 }], told });
    expect(architect(el).querySelector('.cw-fold-head')?.getAttribute('aria-expanded')).toBe('false');
    render(item, { way: 1, begin: true, seq: 1 });
    await act(async () => undefined);
    expect(architect(el).querySelector('.cw-fold-head')?.getAttribute('aria-expanded')).toBe('true');
    expect(scrolled).toEqual(['2']);
    expect(told).toEqual([true]);
  });
});

describe('what the window folds as it opens an item', () => {
  /// Each section of the Item tab by its head's words, with whether it is open.
  const heads = (el: HTMLElement) =>
    [...el.querySelectorAll<HTMLElement>('.cw-fold-head')].map((h) => [
      h.textContent?.replace(/\s+/g, ' ').trim(),
      h.getAttribute('aria-expanded'),
    ]);
  /// Draws item `n` with the card's request and solution, followed, these sections new and these messages not read, and
  /// nothing said in its talk.
  function opened(n: number, news: Region[], unreadMessages: Region[] = []) {
    const i = itemOf(n);
    const item: Item = { ...i, work: { ...i.work, followed: true, seen: 30, news, unreadMessages } };
    const base = pageOf(item);
    if (base === null || !('page' in base)) throw new Error('no page');
    const page: PageState = { page: { ...base.page, outline: { ...base.page.outline, card: ['request', 'solution'] } } };
    return draw(item, answered([]), page);
  }

  it('folds each section that holds nothing new or unread where something is, and nothing waits on the owner, and keeps open what the owner opens from tab to tab', async () => {
    const el = opened(
      2,
      [{ kind: 'section', block: 'solution', read: null }],
      [{ kind: 'reply', block: 'implement_words', at: 9, version: 1 }],
    );
    await act(async () => undefined);
    // The item's record of changes, its adding alone, starts folded whatever is new: it is read now and then. The reply
    // not read is the conversation's, which stands open for it.
    expect(heads(el)).toEqual([
      ['request', 'false'],
      ['solution New', 'true'],
      [`${WINDOW_SECTIONS.talk} 0`, 'true'],
      ['Changes 1', 'false'],
    ]);
    act(() => (el.querySelector('.cw-fold-head') as HTMLButtonElement).click());
    act(() => button(el, 'Work').click());
    act(() => button(el, 'Item').click());
    expect(heads(el).slice(0, 3)).toEqual([
      ['request', 'true'],
      ['solution New', 'true'],
      [`${WINDOW_SECTIONS.talk} 0`, 'true'],
    ]);
    // What starts folded is not kept as the owner's own fold: the next item opens as its own news say, its record of
    // changes folded as every item's is.
    const next = opened(3, []);
    expect(heads(next).map(([, open]) => open)).toEqual(['true', 'true', 'true', 'false']);
  });

  it('folds nothing where something waits on the owner, whose questions are not folded away, nor where nothing is new', () => {
    // Item 12 waits on the owner, for the cell at its limit. In either case the item's record of changes, last, starts
    // folded, as it does for every item.
    const waiting = opened(12, [], [{ kind: 'talk', n: 1 }]);
    expect(heads(waiting).map(([, open]) => open)).toEqual(['true', 'true', 'true', 'false']);
    expect(heads(waiting).at(-1)?.[0]).toBe('Changes 1');
    const quiet = opened(2, []);
    expect(heads(quiet).map(([, open]) => open)).toEqual(['true', 'true', 'true', 'false']);
    expect(heads(quiet).at(-1)?.[0]).toBe('Changes 1');
  });

  it('opens the conversation where it is folded when a question is taken to it, with the question quoted in its draft', async () => {
    localStorage.setItem('console-window-folded', JSON.stringify([WINDOW_SECTIONS.talk]));
    const speaking: Speaking[] = [
      { to: { kind: 'line', line: 'builder' }, cell: 'research', refused: null },
      { to: { kind: 'cell', cell: 'research' }, cell: 'research', refused: null },
    ];
    const stale = question('stale-runs', {
      waits: true,
      ask: 'Should a stale run be abandoned at once or kept a day?',
      options: [{ does: 'Abandon it at once', follows: 'Its round is stopped and its cell runs again' }],
    });
    const page = pageOf(itemOf(1), speaking);
    if (page === null || !('page' in page)) throw new Error('no page');
    const el = draw(1, answered([], { reached: 'R1' }), engineer({ page: { ...page.page, questions: [stale] } }), true);
    await act(async () => undefined);
    expect(architect(el).querySelector('textarea')).toBeNull();
    await act(async () => button(el, 'Discuss').click());
    await act(async () => undefined);
    expect(architect(el).querySelector('.cw-fold-head')?.getAttribute('aria-expanded')).toBe('true');
    expect(text(architect(el), '.cw-quoted .cw-quote')).toEqual([
      'Should a stale run be abandoned at once or kept a day? Abandon it at once',
    ]);
  });
});

describe('the window of a cancelled item', () => {
  // Item 16 of the made-up items was cancelled; item 1 is open.
  const cancelled = itemOf(16);
  /// The page of item 16 as the engine gives it, its records holding these steps, read when its work was as `summary`.
  const read = (steps: Step[], summary = cancelled.work): PageState => {
    const p = pageOf(cancelled);
    if (p === null || !('page' in p)) throw new Error('no page');
    return { page: { ...p.page, summary, steps } };
  };
  const cancel = (at: number, why: string | null): Step => ({ kind: 'cancelled', at, time: 1000 * at, why });
  /// The reason the line of the reason of the work's state says, as the engine gave it.
  const reason = (el: HTMLElement) => el.querySelector<HTMLElement>(`.cw-reason [title="${CANCELLED_WHY.title}"]`);

  it("writes the item's title grey and struck through, as its card in the tree does, and an open item's title as it is", () => {
    const el = draw(16, answered([]), read([cancel(9, null)]));
    expect(text(el, '.drawer-title .title-cancelled')).toEqual([cancelled.title]);
    const open = draw(1, answered([]));
    expect(open.querySelector('.drawer-title .title-cancelled')).toBeNull();
    expect(text(open, '.drawer-title')).toEqual([itemOf(1).title]);
  });

  // Reference: decision the-reason-of-a-works-state-stands-on-a-line-of-its-own. Fails where the reason stands on the
  // work's line, an earlier cancel's reason is said, or who cancelled and when are left out.
  it('says on a line of its own why its latest cancel was made, its names in the monospace, by whom and when, and no earlier reason', () => {
    const el = draw(
      16,
      answered([]),
      read([
        cancel(9, 'An older reason'),
        { kind: 'reopened', at: 10, time: 10_000, why: 'Needed after all' },
        { ...cancel(11, 'Joined into `#33`, which lists them apart.'), actor: 'Owner' } as Step,
      ]),
    );
    expect(reason(el)?.textContent).toBe('Joined into #33, which lists them apart.');
    expect(reason(el)?.querySelector('code.mono')?.textContent).toBe('#33');
    expect(reason(el)?.classList.contains('muted')).toBe(false);
    expect(el.querySelector('.cw-reason')?.textContent).toBe(
      `Joined into #33, which lists them apart. — the owner, ${clock(11_000)}`,
    );
    expect(lines(el)[1]).not.toContain('Joined into');
    expect(el.textContent).not.toContain('An older reason');
  });

  // A state with no reason has no line: the page says nothing in its place. Fails where a line stands with no reason, or
  // the work's line says that none was given.
  it('has no line of a reason where the cancel gave none', () => {
    const el = draw(16, answered([]), read([cancel(9, null)]));
    expect(el.querySelector('.cw-reason')).toBeNull();
    expect(lines(el)[1]).not.toContain(CANCELLED_WHY.none);
    // A reason of nothing but spaces is none.
    draw(16, answered([]), read([cancel(9, '  ')]));
    expect(el.querySelector('.cw-reason')).toBeNull();
  });

  it('says nothing of why before the work is read, nor where it was read before the cancel', () => {
    const el = draw(16, answered([]), null);
    expect(el.querySelector('.cw-reason')).toBeNull();
    const before = { ...cancelled.work, now: { kind: 'paused', ran: true, at: 'implement', by: 'owner', why: null } as Now };
    draw(16, answered([]), read([cancel(9, 'Joined')], before));
    expect(el.querySelector('.cw-reason')).toBeNull();
  });
});

describe('a round asked for from outside the window', () => {
  // A round asked for from outside, as a click on a root card's mark of runs abandoned for the run guard asks, opens
  // Step on that round's run, read by its number though the part of the work's history the window holds has no row of
  // it, and names the round above it as a link that can be selected and copied. Fails where the window looks for the run
  // among the rows it read, or names the round only where it cannot be copied.
  it('opens Step on the run read by its number, and names the round as a link', async () => {
    const whole = fixtureWork(42);
    const run = whole.steps.find((s) => s.kind === 'run');
    if (run?.kind !== 'run') throw new Error('the work has no run');
    const asked: number[] = [];
    const source: Source = {
      ...INTERFACE,
      loadRun: async (_work, n) => {
        asked.push(n);
        return runPageOf(whole, n);
      },
      // The round asked for is drawn open, and what its agent did read or followed.
      loadDoing: async (n, run, round) => fixtureDoing(n, run, round),
      followDoing: () => () => undefined,
    };
    const item = ITEMS.items.find((i) => i.work != null);
    if (item?.work == null) throw new Error('no item has a work');
    // The history the window holds has no row of any run.
    const page = pageOf(item);
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    const r = root;
    act(() =>
      r.render(
        <SourceContext.Provider value={source}>
          <ItemTitlesProvider items={null}>
            <ItemPanel
              item={item}
              page={page}
              act={answered([])}
              loadTalk={SILENT.loadTalk}
              sayInTalk={SILENT.sayInTalk}
              round={{ run: run.run, round: 1, seq: 1 }}
            />
          </ItemTitlesProvider>
        </SourceContext.Provider>,
      ),
    );
    for (let i = 0; i < 3; i += 1) await act(async () => undefined);
    expect(container.querySelector('[role="tab"][aria-selected="true"]')?.textContent).toBe('Step');
    // Read by its number alone: once, or again where it may still change as the page draws again.
    expect([...new Set(asked)]).toEqual([run.run]);
    const number = item.work.number;
    const link = container.querySelector<HTMLAnchorElement>(
      `a[href="${hashOf({ view: 'work', work: number, run: run.run, round: 1 })}"]`,
    );
    expect(link?.textContent).toBe(roundName(number, run.run, 1));
    expect(link?.className).toBe('link mono');
    expect(container.textContent).not.toContain('Nothing has run yet');
  });

  // An ask the window took is not taken again by the window drawn anew for its item, as one is when another item is
  // selected and then this one again, since the page keeps the asks taken: the round asked opens Step once, and the
  // window drawn anew stays on the tab the owner chose since, naming no round on Step; the stop asked is brought into
  // view once, and not again. Fails where the window keeps the asks it took for itself, so that one drawn anew takes
  // the same ask again.
  it('takes each ask once, though the window is drawn anew for another item and then this one again', async () => {
    const whole = fixtureWork(42);
    const run = whole.steps.find((s) => s.kind === 'run');
    if (run?.kind !== 'run') throw new Error('the work has no run');
    const source: Source = {
      ...INTERFACE,
      loadRun: async (_work, n) => runPageOf(whole, n),
      loadDoing: async (n, run, round) => fixtureDoing(n, run, round),
      followDoing: () => () => undefined,
    };
    // Item 12, waiting for the owner's answer to its question, whose card is its one stop; and item 2, another.
    const i = itemOf(12);
    const asking: Item = { ...i, work: keyed({ ...i.work, waits: [answering('scope')] }) };
    const p = pageOf(asking);
    if (p === null || !('page' in p)) throw new Error('no page');
    const asksPage: PageState = { page: { ...p.page, questions: [question('scope', { waits: true })] } };
    const other = itemOf(2);
    const taken = { current: { stop: 0, round: 0, area: 0 } };
    const scrolled = vi.fn();
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      scrolled(this);
    });
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    const r = root;
    const show = async (item: Item, page: PageState, asks: Pick<ItemPanelProps, 'round' | 'stop'>) => {
      act(() =>
        r.render(
          <SourceContext.Provider value={source}>
            <ItemTitlesProvider items={null}>
              <ItemPanel
                item={item}
                page={page}
                act={answered([])}
                loadTalk={SILENT.loadTalk}
                sayInTalk={SILENT.sayInTalk}
                taken={taken}
                {...asks}
              />
            </ItemTitlesProvider>
          </SourceContext.Provider>,
        ),
      );
      for (let k = 0; k < 3; k += 1) await act(async () => undefined);
    };
    const tab = () => container.querySelector('[role="tab"][aria-selected="true"]')?.textContent;
    const choose = async (name: string) => {
      const chosen = [...container.querySelectorAll<HTMLElement>('[role="tab"]')].find((t) => t.textContent === name);
      if (chosen === undefined) throw new Error(`no tab ${name}`);
      act(() => chosen.click());
      for (let k = 0; k < 3; k += 1) await act(async () => undefined);
    };
    const named = () => container.querySelector('a.link.mono[href*="/runs/"]');
    const round = { run: run.run, round: 1, seq: 1 };
    await show(asking, asksPage, { round });
    expect(tab()).toBe('Step');
    expect(named()).not.toBeNull();
    await show(other, pageOf(other), {});
    await choose('Item');
    await show(asking, asksPage, { round });
    expect(tab()).toBe('Item');
    await choose('Step');
    expect(named()).toBeNull();
    await choose('Item');
    // The stop asked, beside the round taken before.
    const stop = { at: 0, seq: 1 };
    const atCard = () => scrolled.mock.calls.filter(([el]) => (el as Element).matches('[data-wait="answer-scope"]'));
    await show(asking, asksPage, { round, stop });
    expect(atCard()).toHaveLength(1);
    await show(other, pageOf(other), {});
    await show(asking, asksPage, { round, stop });
    expect(atCard()).toHaveLength(1);
    expect(tab()).toBe('Item');
  });
});

describe("the lots on a work's bar in the item's window", () => {
  // A block of the work's bar that lay in a lot says it on pointing at it. Fails where the window gives the page's lots
  // of the bar no way into the track.
  it("says the lot a block of the work's bar lay in, on pointing at it", () => {
    const barLot = { from: 2, to: 3, works: [5, 16], result: { kind: 'passed' as const }, steps: 0 };
    const i = itemOf(2);
    const el = draw({ ...i, work: { ...i.work, bar: 'mmttmm', barLots: [barLot] } }, answered([]));
    const titles = [...el.querySelectorAll<HTMLElement>('.cw-track .us-block')].map((b) => b.title);
    expect(titles.filter((t) => t.includes(LOT_WORDS.onBar(barLot)))).toHaveLength(1);
  });
});
