// @vitest-environment happy-dom
import '../dom-setup';

import { act } from 'react';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import type {
  Act,
  DidAsked,
  DidBlock,
  HaltPage,
  Item,
  Items,
  Region,
  Question,
  TalkPage,
  VersionPage,
  Wait,
  WordsAsked,
  WorkPage,
} from '../works-api';
import { INTERFACE, type Source, SourceContext } from '../works/source';
import { DID_WORDS, NEW_WORD, PART_WORDS, VERSION_WORDS, WINDOW_SECTIONS } from '../works/words';
import {
  BATCH_ANSWER,
  CONTENTS,
  LET_ON,
  NEW_DRAFT,
  OWNER_TO_P1,
  P1_REPLIED,
  PAUSED,
  ROOT,
  UNDER,
  architectDid,
  architectPage,
  didPartOf,
  letOnItem,
  longWords,
  manyRuns,
  pagesOf,
} from './architect.fixtures';
import { ItemPanel, draftKey } from './ItemWindow';
import { storedDraft } from './drafts';
import { talkOf } from './talk';
import type { Step } from '../works-api';
import { type Recorded, recordPartOf } from '../works/record';

let root: Root | undefined;
let container: HTMLElement;
afterEach(() => {
  if (root !== undefined) act(() => root?.unmount());
  root = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
  vi.restoreAllMocks();
});

/// A read that never ends: what the Step tab reads of a round is not looked at here.
const never = <T,>(): Promise<T> => new Promise<T>(() => undefined);

/// What the window reads of the architect's work: the contents of its versions and the engine's answer to its batch,
/// as the interface would give them, and nothing of its rounds.
const SOURCE: Source = {
  ...INTERFACE,
  loadVersion: (_work, block, number): Promise<VersionPage> =>
    // default: a version the fixtures keep no content of holds nothing.
    Promise.resolve({ block, number, content: CONTENTS[`${block}/${number}`] ?? '' }),
  loadHalt: (_work, halt): Promise<HaltPage> =>
    Promise.resolve({ halt, what: { kind: 'tool', name: 'act', input: '' }, result: BATCH_ANSWER }),
  loadRound: () => never(),
  loadTold: () => never(),
  loadDoing: () => never(),
  followDoing: () => () => undefined,
  loadSystem: () => never(),
  loadChanges: () => never(),
  loadDiff: () => never(),
  // The record of the item a test drew, read a page at a time as the engine gives it, each read counted.
  loadRecord: (work, asked) => {
    recordsRead.push(work);
    const record = RECORDS.get(work);
    return record === undefined
      ? Promise.reject(new Error(`no record of ${work}`))
      : Promise.resolve(recordPartOf(record.recorded, record.steps, asked));
  },
};

/// The item each work's record is of and its work's steps, by the work's number, as a test sets them; and the works
/// whose record was read, a read at a time.
const RECORDS = new Map<number, { recorded: Recorded; steps: Step[] }>();
const recordsRead: number[] = [];

/// The root's talk: the owner asked, and the architect answered.
const TALK = (item: number): Promise<TalkPage> =>
  Promise.resolve(
    talkOf(item, '', 'wf-agents', [
      { n: 1, at: Date.now() - 600_000, from: 'owner', actor: 'Owner', after: 0, text: 'Why is #44 paused?' },
      {
        n: 2, at: Date.now() - 500_000, from: 'architect',
        actor: { Architect: { project: 'wf-agents', work: 1, run: 2, call: 3 } },
        after: 1, text: 'It waits for #43.',
      },
    ]),
  );

/// Draws the window of this item with its work's page, as the console does, and lets what it reads come in from
/// `source`, which gives the pages of the page drawn where none is given; what the owner does in it is told to `acted`,
/// and the engine answers that it took it, giving the words to P1.
async function draw(
  item: Item,
  page: WorkPage,
  acted: (what: Act) => void = () => undefined,
  source: Source = { ...SOURCE, ...pagesOf(page) },
  area?: { way: 1 | -1; begin: boolean; seq: number },
  items: Items | null = null,
): Promise<HTMLElement> {
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
  const r = root;
  act(() =>
    r.render(
      <SourceContext.Provider value={source}>
        <ItemTitlesProvider items={items}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={(_work, what) => {
              acted(what);
              return Promise.resolve({ reached: 'P1' });
            }}
            loadVersion={source.loadVersion}
            loadTalk={TALK}
            sayInTalk={() => Promise.resolve({ n: 3 })}
            onTitle={() => undefined}
            area={area}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  for (let i = 0; i < 4; i += 1) await act(async () => undefined);
  return container;
}

/// Draws the same window again on the root `draw` made, as the console does when what it is given changes: here, the
/// walk of `m` asked for.
async function again(item: Item, page: WorkPage, area: { way: 1 | -1; begin: boolean; seq: number }) {
  const source: Source = { ...SOURCE, ...pagesOf(page) };
  const r = root;
  if (r === undefined) throw new Error('nothing was drawn');
  act(() =>
    r.render(
      <SourceContext.Provider value={source}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={() => Promise.resolve({ reached: 'P1' })}
            loadVersion={source.loadVersion}
            loadTalk={TALK}
            sayInTalk={() => Promise.resolve({ n: 3 })}
            onTitle={() => undefined}
            area={area}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  for (let i = 0; i < 4; i += 1) await act(async () => undefined);
}

/// Draws the same window again on the root `draw` made, with this item and page and what it reads coming from `source`,
/// as the console does when the engine says the work changed.
async function redraw(item: Item, page: WorkPage, source: Source) {
  const r = root;
  if (r === undefined) throw new Error('nothing was drawn');
  act(() =>
    r.render(
      <SourceContext.Provider value={source}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={() => Promise.resolve({ reached: 'P1' })}
            loadVersion={source.loadVersion}
            loadTalk={TALK}
            sayInTalk={() => Promise.resolve({ n: 3 })}
            onTitle={() => undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  for (let i = 0; i < 4; i += 1) await act(async () => undefined);
}

const words = (el: Element | null) => el?.textContent?.replace(/\s+/g, ' ').trim() ?? '';

/// The names of the window's sections, in the order it draws them.
const heads = (el: HTMLElement) =>
  [...el.querySelectorAll('.cw-fold-head > span:nth-child(2)')].map((s) => s.textContent);

/// The section of the window of exactly this name.
const section = (el: HTMLElement, name: string) =>
  [...el.querySelectorAll<HTMLElement>('.cw-fold')].find(
    (f) => f.querySelector('.cw-fold-head > span:nth-child(2)')?.textContent === name,
  ) as HTMLElement;

/// What each message of a section says, by who wrote it and what it says.
const said = (el: HTMLElement) =>
  [...el.querySelectorAll('.cw-message')].map((m) => [
    words(m.querySelector('.status-word')),
    words(m.querySelector('.cw-md')),
  ]);

/// Types into a box as the browser would, so that React hears it.
function type(box: HTMLTextAreaElement, text: string) {
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(box, text);
    box.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

describe("the window of a project's root, whose card names the parts of every work", () => {
  // P1's question on the draft is answered and P2 wrote the policy from it: what is P1's on the card is settled, so its
  // draft, its question and its words are not drawn; the card names every cell's words that takes the owner's words,
  // so no Agents stands. The policy and the notes stand in sections the card titles, never under a block's name.
  // Fails where an answered question, or a draft the owner has decided on, is shown on the Item tab, or a block's name
  // heads a section.
  it('draws its Item tab in the order its card names: what it did, its talk, then the sections Policy and Notes', async () => {
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    expect(heads(el)).toEqual([
      WINDOW_SECTIONS.did,
      WINDOW_SECTIONS.talk,
      'Policy',
      'Notes',
      WINDOW_SECTIONS.changes,
    ]);
    // The answered question, the draft and P1's words are shown nowhere.
    expect(el.querySelector('.cw-choice')).toBeNull();
    expect(el.querySelector('.cw-section-frame')).toBeNull();
    expect(el.textContent).not.toContain('Is the work to follow this draft of the policy?');
    expect(el.textContent).not.toContain(P1_REPLIED);
    // The talk's answers are the architect's.
    expect([...section(el, WINDOW_SECTIONS.talk).querySelectorAll('.cw-message .status-word')].map(words)).toEqual([
      'the owner',
      'the architect of wf-agents',
    ]);
  });

  // While P1's question on a new draft waits, the draft stands in a frame inside the section Policy, under the words
  // its block's file gives it, its new lines lit against the policy in force, with the question on it and the owner's
  // words to P1, under the title the draft's file gives the box; the question is answered where it stands (principle
  // asked-where-it-arises). Fails where the draft stands apart from the policy, the question stands in another section,
  // or the box loses its title or what is typed.
  it('draws the draft, the question on it and the words to P1 in a frame inside Policy', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const sent: Act[] = [];
    const el = await draw({ ...item, work: page.summary }, page, (what) => sent.push(what));
    const frame = section(el, 'Policy').querySelector('.cw-section-frame') as HTMLElement;
    expect(words(frame.querySelector('.cw-version-line'))).toMatch(/^A new draft waits for you · \S+ ago$/);
    // The draft shown is the one the question waits on, its line that is not in the policy lit.
    expect(NEW_DRAFT).toContain('The flow chart comes next.');
    expect(words(frame.querySelector('.cw-md'))).toContain('The flow chart comes next.');
    expect([...frame.querySelectorAll('.cw-md [data-edit]')].map(words)).toEqual(['The flow chart comes next.']);
    const card = el.querySelector('[data-wait="answer-follow"]') as HTMLElement;
    expect(words(card)).toContain('Is the work to follow this draft of the policy?');
    expect(card.closest('.cw-section-frame')).toBe(frame);
    expect(el.querySelectorAll('.cw-choice')).toHaveLength(1);
    expect(words(frame.querySelector('.cw-box-title'))).toBe('What to change in the draft');
    // The option picked is sent from where the question stands, to the version that waits.
    await act(async () => (card.querySelector('.cw-option') as HTMLButtonElement).click());
    const send = [...card.querySelectorAll('button')].find((b) => words(b).startsWith('Send'));
    await act(async () => send?.click());
    expect(sent).toEqual([{ kind: 'answer', question: 'follow', version: 5, option: 1 }]);
  });

  // The owner's words to P1 and its replies stand in the draft's frame, with the box that writes to P1; no Agents
  // stands to show them again. What is typed in the box is kept under P1's own words, not under the key of the box the
  // Agents would draw, so that it stands when the window is drawn again (principle typed-words-are-kept; that the box
  // keeps what is kept for it across a redraw is the test of the panel's box that keeps what is typed for a block).
  // Sent, the words go to P1, and Discuss on P1's question quotes it into that box. Fails where the words stand twice,
  // where the box is not P1's, or where what was typed is kept under another key or not at all.
  it("draws the owner's words to P1 with the box that writes to P1, which keeps what is typed", async () => {
    const { item, page } = architectPage(Date.now(), true);
    const sent: Act[] = [];
    const el = await draw({ ...item, work: page.summary }, page, (what) => sent.push(what));
    const frame = (at: HTMLElement) => section(at, 'Policy').querySelector('.cw-section-frame') as HTMLElement;
    expect(said(frame(el))).toEqual([
      ['the owner', OWNER_TO_P1],
      ['Draft the policy', P1_REPLIED],
    ]);
    expect(section(el, WINDOW_SECTIONS.agents)).toBeUndefined();
    const box = frame(el).querySelector('textarea') as HTMLTextAreaElement;
    expect(box.getAttribute('aria-label')).toBe('What to say to Draft the policy');
    type(box, 'Half a thought');
    // Kept under P1's own words, and under no other key: not the one the Agents' box for the architect's line keeps.
    const work = page.summary.number;
    const draft = storedDraft(localStorage, draftKey(work, 'p1_words'));
    expect(draft.text).toBe('Half a thought');
    expect(storedDraft(localStorage, draftKey(work, 'project_architect_spoken_to')).text).toBe('');
    const holding = Object.keys(localStorage).filter((key) => localStorage.getItem(key)?.includes('Half a thought'));
    expect(holding).toEqual([draft.record]);
    expect(el.querySelectorAll('textarea')).toHaveLength(2);
    // Sent, the words go to P1 itself.
    type(box, 'The tree can wait.');
    const send = [...frame(el).querySelectorAll('button')].find((b) => words(b) === 'Send');
    await act(async () => send?.click());
    expect(sent).toEqual([{ kind: 'say', to: { kind: 'cell', cell: 'P1' }, words: 'The tree can wait.' }]);
    // Discuss on P1's question quotes it into P1's box.
    const discuss = [...frame(el).querySelectorAll('button')].find((b) => words(b) === 'Discuss');
    await act(async () => discuss?.click());
    expect(words(frame(el).querySelector('.cw-quoted'))).toContain('Is the work to follow this draft of the policy?');
  });

  // The owner answered "Do not follow" and said nothing of what to change: the draft was not adopted, so it stands in
  // its frame with P1's words and the box, where P1 asks what to change; the question answered is gone. Fails where the
  // draft and the box go with the answer, leaving P1's question nowhere.
  it('keeps the draft, P1\'s words and the box once the owner answered not to follow it', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const answered = (page.questions ?? []).map((q) => ({ ...q, answer: { option: 2, at: Date.now(), why: null, wrote: null } }));
    const declined = { ...page, questions: answered, summary: { ...page.summary, waits: [] } };
    const el = await draw({ ...item, work: declined.summary }, declined);
    const frame = section(el, 'Policy').querySelector('.cw-section-frame') as HTMLElement;
    expect(words(frame.querySelector('.cw-md'))).toContain('The flow chart comes next.');
    expect(frame.querySelector('[data-wait="answer-follow"]')).toBeNull();
    expect(said(frame)).toEqual([
      ['the owner', OWNER_TO_P1],
      ['Draft the policy', P1_REPLIED],
    ]);
    expect(frame.querySelector('textarea')).not.toBeNull();
  });

  // The owner wrote to P1 and then followed the draft: P1 replied with no new draft, and P2 wrote the policy from the
  // one followed. The reply stands under the policy while the owner has not read it, as the blue number counts it, and
  // the draft's frame is gone. Fails where the reply the count says is unread stands nowhere.
  it("draws P1's reply under the policy while it is unread, though the policy was written from the draft", async () => {
    const { item, page } = architectPage(Date.now());
    const reply = page.blocks.find((b) => b.name === 'p1_words')?.versions.find((v) => v.reply === true);
    // default: the made-up reply is there.
    const at = reply?.at ?? 0;
    const unread = { ...page.summary, followed: true, unreadMessages: [{ kind: 'reply' as const, block: 'p1_words', at, version: 2 }] };
    const el = await draw({ ...item, work: unread }, { ...page, summary: unread });
    const policy = section(el, 'Policy');
    expect(policy.querySelector('.cw-section-frame')).toBeNull();
    expect(said(policy)).toEqual([
      ['the owner', OWNER_TO_P1],
      ['Draft the policy', P1_REPLIED],
    ]);
    expect(policy.querySelector('[data-unread]')).not.toBeNull();
    expect(words(policy.querySelector('.cw-box-title'))).toBe('What to change in the policy');
  });

  // What it did is a block for each run that did something, newest first, a run under way that did nothing yet in none:
  // when it did its latest thing, its cell and title; what woke it, an entry as the engine wrote it, or a new version
  // of a datum by its name; each act of its batch by its verb in the page's words, the big ones semibold, the item it
  // reaches as a link, the add with the title it gave its item; the batch's reason, and no answer of a batch made; and
  // each version it wrote in the words its block's file gives, the big write semibold whole, else as a write of the
  // block. Fails where a run that did nothing is drawn, an act is drawn by its key, a big thing is not told apart, or a
  // write loses its block's words.
  it('draws a block for each run that did something, newest first, with what woke it, its acts and what it wrote', async () => {
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    const part = section(el, WINDOW_SECTIONS.did);
    // With nothing new, the first page holds the latest three runs, and the one before them is a press away.
    const runs = () => [...part.querySelectorAll<HTMLElement>('[data-did-run]')];
    expect(runs().map((r) => r.dataset.didRun)).toEqual(['7', '3', '2']);
    const more = [...part.querySelectorAll('button')].find((b) => words(b) === PART_WORDS.earlier(1)) as HTMLButtonElement;
    await act(async () => more.click());
    expect(runs().map((r) => r.dataset.didRun)).toEqual(['7', '3', '2', '1']);
    const [kept, adopted, drafted, learned] = runs();
    // The head says when the run did its latest thing, and no cell.
    expect(kept.querySelector('.cell-id')).toBeNull();
    expect(words(kept.querySelector('.cw-did-woke'))).toBe('#41 merged.');
    expect([...kept.querySelectorAll('.cw-did li')].map(words)).toEqual([
      `Let on #${LET_ON}`,
      `Paused #${PAUSED}, waiting for #${LET_ON}, until #${LET_ON} merges.`,
      `Added #45 Show the policy on the page, under #${UNDER}`,
    ]);
    expect([...kept.querySelectorAll('.cw-did li .cw-did-big')].map(words)).toEqual(['Paused', 'Added']);
    expect([...kept.querySelectorAll('.cw-did li a.link')].map((a) => a.getAttribute('href'))).toEqual([
      `#/console/items/${LET_ON}`,
      `#/console/items/${PAUSED}`,
      `#/console/items/${LET_ON}`,
      '#/console/items/45',
      `#/console/items/${UNDER}`,
    ]);
    expect(words(kept.querySelector('.cw-batch p.cw-round-line'))).toBe(
      `${PART_WORDS.why} #41 merged, so #${LET_ON} can start, and #${PAUSED} waits for it.`,
    );
    expect(kept.textContent).not.toContain('Every act was made.');
    expect(words(drafted.querySelector('.cw-did-woke'))).toBe('Asked for a change of the policy');
    expect([...drafted.querySelectorAll('.cw-did-wrote')].map(words)).toEqual([
      'Proposed a new policy',
      `${DID_WORDS.wrote} p1_questions`,
    ]);
    expect(words(drafted.querySelector('.cw-did-wrote .cw-did-big'))).toBe('Proposed a new policy');
    expect(words(adopted.querySelector('.cw-did-wrote'))).toBe('Put the new policy in force');
    expect(adopted.querySelector('.cw-did-big')).toBeNull();
    expect(words(learned.querySelector('.cw-did-wrote'))).toBe('Wrote its notes');
    // Nothing is new of an item the owner does not follow, and no line of what was read stands.
    expect(el.querySelector('.cw-did-new')).toBeNull();
    expect(el.querySelector('.cw-did-read')).toBeNull();
  });

  // A write's words are a link to the section of the card that draws its datum, which opens it where it is folded and
  // brings it into view. Fails where the owner cannot go from what the architect wrote to where it stands.
  it("opens the section of the card a run's write stands in at a press of the write's words", async () => {
    const scrolled: string[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      scrolled.push(words(this.querySelector('.cw-fold-head > span:nth-child(2)')));
    });
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    const part = section(el, WINDOW_SECTIONS.did);
    const more = [...part.querySelectorAll('button')].find((b) => words(b) === PART_WORDS.earlier(1)) as HTMLButtonElement;
    await act(async () => more.click());
    const notes = part.querySelector('[data-did-run="1"] .cw-did-wrote button') as HTMLButtonElement;
    expect(notes.title).toBe(DID_WORDS.showSection('Notes'));
    expect(section(el, 'Notes').querySelector('.cw-fold-head')?.getAttribute('aria-expanded')).toBe('false');
    await act(async () => notes.click());
    expect(section(el, 'Notes').querySelector('.cw-fold-head')?.getAttribute('aria-expanded')).toBe('true');
    expect(scrolled).toEqual(['Notes']);
    const policy = section(el, WINDOW_SECTIONS.did).querySelector('[data-did-run="3"] .cw-did-wrote button');
    expect((policy as HTMLButtonElement).title).toBe(DID_WORDS.showSection('Policy'));
  });

  // A press of a run's time opens it on the Step tab: the run the page's history holds by its row, and a run older than
  // the page's steps by its number, read whole from the engine. Fails where a run the page's history does not hold
  // cannot be opened.
  it("opens a run on the Step tab at a press of its time, a run older than the page's steps included", async () => {
    const { item, page } = architectPage(Date.now());
    const recent = { ...page, steps: page.steps.filter((s) => !(s.kind === 'run' && s.run === 2)) };
    const el = await draw(item, recent, () => undefined, { ...SOURCE, ...pagesOf(page) });
    const open = el.querySelector('[data-did-run="2"] .status-line button.link') as HTMLButtonElement;
    expect(open.title).toBe(PART_WORDS.open);
    await act(async () => open.click());
    for (let i = 0; i < 4; i += 1) await act(async () => undefined);
    expect(words(el.querySelector('[role="tab"][aria-selected="true"]'))).toBe('Step');
    expect(el.querySelector('.cw-body')).toBeNull();
    expect(words(el.querySelector('.drawer-body'))).toContain('took');
  });

  // What woke a run is said: the owner's words in an item's talk after the item, as the talks give them, here another
  // item's talk, whose words reach the root's architect; another architect's words as the engine wrote them; and how
  // many more there were. A batch refused says the engine's refusal. Fails where the owner's words are not said, or a
  // refusal is drawn as if the batch were made.
  it("says the owner's words in a talk that woke a run, and the refusal of a batch refused", async () => {
    const { item, page } = architectPage(Date.now());
    const asked: DidBlock = {
      ...manyRuns(1, Date.now())[0],
      at: 96,
      run: 8,
      woke: [
        { block: 'talks', version: 1, said: { kind: 'talk', item: LET_ON, message: 2, text: { text: 'Why is #44 paused?', cut: false } } },
        { block: 'architects', version: 1, said: { kind: 'entry', text: { text: "wf-carry's architect: the API changed.", cut: true } } },
      ],
      wokeMore: 2,
      batches: [
        {
          halt: 12,
          why: { text: 'Answer the owner.', cut: false },
          acts: [
            {
              act: { text: 'talk', cut: false },
              names: { text: `#${LET_ON}`, cut: false },
              item: LET_ON,
              own: { key: 'text', text: { text: 'It waits for #43.', cut: false } },
              sets: [],
            },
          ],
          actsMore: 0,
          answer: { text: 'Nothing was done, as the batch was refused:\nThe talk of #43 has no message 9.', cut: false },
          made: false,
        },
      ],
    };
    const el = await draw(item, page, () => undefined, { ...SOURCE, ...pagesOf(page, CONTENTS, [...architectDid(page), asked]) });
    const run = section(el, WINDOW_SECTIONS.did).querySelector('[data-did-run="8"]') as HTMLElement;
    expect([...run.querySelectorAll('.cw-did-woke')].map(words)).toEqual([
      `${DID_WORDS.youSaid} #${LET_ON}: Why is #44 paused?`,
      `wf-carry's architect: the API changed.${DID_WORDS.cut}`,
    ]);
    expect(run.textContent).toContain(DID_WORDS.more(2));
    expect(words(run.querySelector('.cw-did li'))).toBe(`Said in #${LET_ON}: It waits for #43.`);
    expect(words(run.querySelector('.failed'))).toBe('Nothing was done, as the batch was refused:The talk of #43 has no message 9.');
  });

  // A past round that answered with the act the engine no longer takes, `answer_split`, is drawn by that act's words, as the
  // act that took its place is by its own, and an act the page knows by neither is drawn by its name. Fails where a past
  // round's act is drawn by its key.
  it('draws an act the engine no longer takes by its words, and the act that replaced it by its own', async () => {
    const { item, page } = architectPage(Date.now());
    const act = (name: string) => ({
      act: { text: name, cut: false },
      names: { text: `#${LET_ON}`, cut: false },
      item: LET_ON,
      own: null,
      sets: [],
    });
    const past: DidBlock = {
      ...manyRuns(1, Date.now())[0],
      at: 96,
      run: 8,
      batches: [
        {
          halt: 12,
          why: { text: 'Answer for the owner.', cut: false },
          acts: [act('answer_split'), act('answer'), act('no_such_act')],
          actsMore: 0,
          answer: { text: 'Every act was made.', cut: false },
          made: true,
        },
      ],
    };
    const el = await draw(item, page, () => undefined, { ...SOURCE, ...pagesOf(page, CONTENTS, [...architectDid(page), past]) });
    const run = section(el, WINDOW_SECTIONS.did).querySelector('[data-did-run="8"]') as HTMLElement;
    expect([...run.querySelectorAll('.cw-did li')].map(words)).toEqual([
      `Answered how to split #${LET_ON}`,
      `Answered #${LET_ON}`,
      `no_such_act #${LET_ON}`,
    ]);
  });

  // A block draws every batch of its run, the latest first: K1 added #9 and paused #8 in its first round, both made, and
  // asked for a talk the engine refused in its second; the block says the refusal and both acts made, each act's item
  // with its title as the page holds it. Fails where a run whose last batch was refused reads as having done nothing,
  // or an item is named by its number alone where the page holds its title.
  it("draws every batch of a run, the latest first, each act's item with its title", async () => {
    const { item, page } = architectPage(Date.now());
    const cut = (text: string) => ({ text, cut: false });
    const run: DidBlock = {
      ...manyRuns(1, Date.now())[0],
      at: 96,
      run: 8,
      batches: [
        {
          halt: 13,
          why: cut('Answer the owner.'),
          acts: [{ act: cut('talk'), names: cut('#1'), item: 1, own: { key: 'text', text: cut('Done.') }, sets: [] }],
          actsMore: 0,
          answer: cut('Nothing was done, as the batch was refused:\nThe talk of #1 has no message 9.'),
          made: false,
        },
        {
          halt: 12,
          why: cut('#8 is only looks.'),
          acts: [
            { act: cut('add'), names: cut('Give beta a counting entry'), item: 9, own: null, sets: [] },
            { act: cut('pause'), names: cut('#8'), item: 8, own: null, sets: [] },
          ],
          actsMore: 0,
          answer: cut('Every act was made.'),
          made: true,
        },
      ],
    };
    const titles = { items: [{ ...item, number: 8, title: 'Colour the output' }] } as Items;
    const el = await draw(item, page, () => undefined, { ...SOURCE, ...pagesOf(page, CONTENTS, [...architectDid(page), run]) }, undefined, titles);
    const block = section(el, WINDOW_SECTIONS.did).querySelector('[data-did-run="8"]') as HTMLElement;
    expect([...block.querySelectorAll('.cw-did li')].map(words)).toEqual([
      'Said in #1: Done.',
      'Added #9 Give beta a counting entry',
      'Paused #8 Colour the output',
    ]);
    // Pointing at a title says whose it is: the item's today, or the one the add gave it.
    const said = [...block.querySelectorAll('.cw-did li span[title]')].map((t) => [words(t), t.getAttribute('title')]);
    expect(said).toEqual([
      ['Give beta a counting entry', DID_WORDS.titleGiven],
      ['Colour the output', DID_WORDS.titleToday],
    ]);
    expect([...block.querySelectorAll('.failed')].map(words)).toEqual([
      'Nothing was done, as the batch was refused:The talk of #1 has no message 9.',
    ]);
    expect(block.textContent).not.toContain('Every act was made.');
  });

  // An act reads as the owner's design writes it: a change that gave a title says the title it gave, not today's title
  // beside it; a pause says what it waits for after "until"; words told another project's architect follow its name in
  // the page's font, as an observation's title does, and words told the overseer follow "the overseer"; and an add of a
  // batch whose being made is not known says nothing of its number. Fails where a title is said twice, words are set as
  // a name in the monospace, or an add the engine may have refused is said to have made an item.
  it('reads each act as the design writes it: a title given once, until, the architect told, and no number of an add not known', async () => {
    const { item, page } = architectPage(Date.now());
    const cut = (text: string) => ({ text, cut: false });
    const run: DidBlock = {
      ...manyRuns(1, Date.now())[0],
      at: 96,
      run: 8,
      batches: [
        {
          halt: 13,
          why: cut('Narrow #3.'),
          acts: [
            {
              act: cut('change'),
              names: cut('#3'),
              item: 3,
              own: null,
              sets: [{ key: 'title', items: [], more: 0, text: cut('Count the sentences') }],
            },
            { act: cut('tell'), names: cut('beta'), item: null, own: { key: 'text', text: cut('Yes, it does.') }, sets: [] },
            {
              act: cut('tell'),
              names: cut('overseer'),
              item: null,
              own: { key: 'text', text: cut('Install the linker.') },
              sets: [],
            },
            { act: cut('add'), names: cut('Give beta an entry'), item: null, own: null, sets: [] },
            { act: cut('observe'), names: cut('The count misses empty lines'), item: null, own: null, sets: [] },
          ],
          actsMore: 0,
          answer: cut('Nothing was done, as the batch was refused:'),
          made: null,
        },
      ],
    };
    const titles = { items: [{ ...item, number: 3, title: 'Count the sentences' }] } as Items;
    const source = { ...SOURCE, ...pagesOf(page, CONTENTS, [...architectDid(page), run]) };
    const el = await draw(item, page, () => undefined, source, undefined, titles);
    const block = section(el, WINDOW_SECTIONS.did).querySelector('[data-did-run="8"]') as HTMLElement;
    expect([...block.querySelectorAll('.cw-did li')].map(words)).toEqual([
      'Changed #3, titled Count the sentences',
      "Told beta's architect: Yes, it does.",
      'Told the overseer: Install the linker.',
      'Added Give beta an entry',
      'Reported The count misses empty lines',
    ]);
    // The architect told, the overseer told and the observation reported are words, in the page's font; no title is
    // said twice.
    expect(block.querySelector('.cw-did li:nth-child(2) .mono')).toBeNull();
    expect(block.querySelector('.cw-did li:nth-child(3) .mono')).toBeNull();
    expect(block.querySelector('.cw-did li:nth-child(5) .mono')).toBeNull();
  });

  // The owner's clear while the window is open leaves nothing of what it holds new: what the work did is read from its
  // first page again, and nothing in it stands lit. Fails where runs the owner read stay lit until the window is opened
  // again.
  it('reads what the work did from its first page again once the owner cleared what is new while the window is open', async () => {
    const { item, page } = architectPage(Date.now());
    const now = { runs: manyRuns(5, Date.now(), 1020) };
    const asked: DidAsked[] = [];
    const source: Source = {
      ...SOURCE,
      ...pagesOf(page),
      loadDid: (_work, a) => {
        asked.push(a ?? {});
        return Promise.resolve(didPartOf(now.runs, a));
      },
    };
    const summary = (news: Region[]) => ({ ...page.summary, followed: true, news });
    const fresh = summary([{ kind: 'part', part: 'did' }]);
    const el = await draw({ ...item, work: fresh }, { ...page, summary: fresh }, () => undefined, source);
    expect(el.querySelectorAll('.cw-did-new')).toHaveLength(2);
    // The owner cleared: the engine says nothing is new, and no run.
    now.runs = manyRuns(5, Date.now());
    const cleared = summary([]);
    await redraw({ ...item, work: cleared }, { ...page, summary: cleared }, source);
    expect(asked).toEqual([{}, {}]);
    expect(el.querySelectorAll('.cw-did-new')).toHaveLength(0);
  });

  // Of an item the owner follows, the runs new to them stand on the ground of what is new, saying so on pointing at
  // them, the head counts them, the line of what the owner read stands under them with how long ago, and the three runs
  // read before them come after it; a press reads the ten before the oldest, which join under it. Fails where a new run
  // is not lit, the line stands elsewhere, or a press reads anything but the page before the oldest.
  it('lights the new runs, stands the line of what was read under them, and reads the ten before the oldest at a press', async () => {
    const { item, page } = architectPage(Date.now());
    const summary = { ...page.summary, followed: true, news: [{ kind: 'part' as const, part: 'did' }] };
    const all = manyRuns(30, Date.now(), 1250);
    const asked: DidAsked[] = [];
    const pages = pagesOf({ ...page, summary }, CONTENTS, all);
    const source: Source = {
      ...SOURCE,
      ...pages,
      loadDid: (work, a) => {
        asked.push(a ?? {});
        return pages.loadDid(work, a);
      },
    };
    const el = await draw({ ...item, work: summary }, { ...page, summary }, () => undefined, source);
    const part = section(el, WINDOW_SECTIONS.did);
    expect(words(part.querySelector('.cw-fold-note'))).toBe(DID_WORDS.fresh(4));
    const runs = () => [...part.querySelectorAll<HTMLElement>('[data-did-run]')];
    expect(runs().map((r) => r.dataset.didRun)).toEqual(['129', '128', '127', '126', '125', '124', '123']);
    expect(runs().map((r) => r.classList.contains('cw-did-new'))).toEqual([true, true, true, true, false, false, false]);
    expect(runs()[0].title).toBe(DID_WORDS.newTitle);
    const line = part.querySelector('.cw-did-read') as HTMLElement;
    expect(words(line)).toMatch(/^Read up to here, \S+ ago$/);
    expect(line.nextElementSibling?.getAttribute('data-did-run')).toBe('125');
    const more = [...part.querySelectorAll('button')].find((b) => words(b) === PART_WORDS.earlier(10)) as HTMLButtonElement;
    await act(async () => more.click());
    expect(runs()).toHaveLength(17);
    expect(runs().at(-1)?.dataset.didRun).toBe('113');
    expect(asked).toEqual([{}, { before: 1230, count: 10 }]);
  });

  // A run under way that did more is read again from its place as the engine says what the work did changed: it stands
  // once, at the top, at its latest doing, with its latest batch and the earlier counted; once it ends, having done
  // nothing more, it is read again and drawn ended. Fails where the run stands twice, keeps its old place, or is drawn
  // under way after it ended.
  it('reads a run under way again as what the work did changes, standing once at the top, and drawn ended once it ends', async () => {
    const { item, page } = architectPage(Date.now());
    const [first, second] = manyRuns(2, Date.now());
    const now = { runs: [first, { ...second, open: true }] };
    const asked: DidAsked[] = [];
    const source: Source = {
      ...SOURCE,
      ...pagesOf(page),
      loadDid: (_work, a) => {
        asked.push(a ?? {});
        return Promise.resolve(didPartOf(now.runs, a));
      },
    };
    const summary = (didChanged: number) => ({ ...page.summary, didChanged });
    const el = await draw({ ...item, work: summary(second.at) }, { ...page, summary: summary(second.at) }, () => undefined, source);
    const runs = () => [...section(el, WINDOW_SECTIONS.did).querySelectorAll<HTMLElement>('[data-did-run]')];
    expect(runs().map((r) => [r.dataset.didRun, words(r.querySelector('.status-line'))])).toEqual([
      ['101', expect.stringContaining(PART_WORDS.underWay) as string],
      ['100', expect.not.stringContaining(PART_WORDS.underWay) as string],
    ]);
    // Run 101 asked for a second batch, and a new run came after it.
    const again = { ...second, at: 2000, open: true, batchesMore: 1 };
    const came = { ...manyRuns(3, Date.now())[2], run: 102, at: 2010 };
    now.runs = [first, again, came];
    await redraw({ ...item, work: summary(2010) }, { ...page, summary: summary(2010) }, source);
    expect(runs().map((r) => r.dataset.didRun)).toEqual(['102', '101', '100']);
    expect(words(runs()[1])).toContain(DID_WORDS.earlierBatches(1));
    // Run 101 ended having done nothing more: its block is read again, and drawn ended.
    now.runs = [first, { ...again, open: false }, came];
    await redraw({ ...item, work: summary(2020) }, { ...page, summary: summary(2020) }, source);
    expect(words(runs()[1].querySelector('.status-line'))).not.toContain(PART_WORDS.underWay);
    expect(asked).toEqual([{}, { since: second.at, count: 100 }, { since: 2000, count: 100 }]);
  });

  // The owner folded Policy, then wrote to P1 and followed the draft: P1's reply, which the blue number counts, stands
  // folded away under the policy, and `m` opens the fold it stands in and brings it into view, as it opens Agents and
  // the talk (decision m-and-m-walk-the-messages-not-read). Fails where the walk passes a reply in a folded section.
  it("opens the folded section Policy as m walks to P1's reply there", async () => {
    const { item, page } = architectPage(Date.now());
    const reply = page.blocks.find((b) => b.name === 'p1_words')?.versions.find((v) => v.reply === true);
    // default: the made-up reply is there.
    const at = reply?.at ?? 0;
    const summary = {
      ...page.summary,
      followed: true,
      unreadMessages: [{ kind: 'reply' as const, block: 'p1_words', at, version: 2 }],
    };
    const el = await draw({ ...item, work: summary }, { ...page, summary });
    const head = section(el, 'Policy').querySelector('.cw-fold-head') as HTMLButtonElement;
    await act(async () => head.click());
    expect(head.getAttribute('aria-expanded')).toBe('false');
    expect(el.querySelector('[data-unread]')).toBeNull();
    await again({ ...item, work: summary }, { ...page, summary }, { way: 1, begin: true, seq: 1 });
    expect(head.getAttribute('aria-expanded')).toBe('true');
    expect(words(section(el, 'Policy').querySelector('[data-unread] .cw-md'))).toContain(P1_REPLIED);
  });

  // Where something in the item is new and nothing waits on the owner, Policy starts folded where none of its data is
  // new and no reply of P1 is unread, and open where the draft is new; Notes, which its card folds, starts folded
  // either way. Fails where a section of the card is folded or opened against what it holds.
  it('starts Policy folded where nothing in it is new while something else is, and open where its draft is new', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const drawnWith = async (news: { kind: 'section'; block: string; read: null }[]) => {
      const summary = { ...page.summary, followed: true, news, waits: [], ahead: 0 };
      const el = await draw({ ...item, work: summary }, { ...page, summary });
      const open = (name: string) => section(el, name).querySelector('.cw-fold-head')?.getAttribute('aria-expanded');
      const shown = [open('Policy'), open('Notes')];
      act(() => root?.unmount());
      root = undefined;
      return shown;
    };
    expect(await drawnWith([{ kind: 'section', block: 'notes', read: null }])).toEqual(['false', 'false']);
    expect(await drawnWith([{ kind: 'section', block: 'policy_draft', read: null }])).toEqual(['true', 'false']);
  });

  // The section Policy says the policy's version and its earlier versions in the words its block's file gives, the
  // earlier versions a press away; the section Notes starts folded, saying in its head how many lines the notes hold
  // and when they were written. Fails where a block's words for the page are left out, or Notes opens at first.
  it('says the policy in force and its earlier policies in its file\'s words, and folds Notes with its lines and when', async () => {
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    const policy = section(el, 'Policy');
    expect(words(policy.querySelector('.cw-md'))).toContain('The tree can wait.');
    expect(words(policy.querySelector('.cw-version-line'))).toMatch(/^In force since \S+ ago, when you followed it$/);
    const more = policy.querySelector('.cw-earlier button') as HTMLButtonElement;
    expect(words(more)).toBe('Earlier policies (1)');
    await act(async () => more.click());
    for (let i = 0; i < 3; i += 1) await act(async () => undefined);
    const earlier = [...policy.querySelectorAll('.cw-version')];
    expect(earlier.map((v) => words(v.querySelector('.status-line .mono')))).toEqual([VERSION_WORDS.version(1)]);
    expect(words(earlier[0].querySelector('.cw-md'))).toContain('Finish the console first.');
    expect(words(more)).toBe(VERSION_WORDS.hide);
    const notes = section(el, 'Notes');
    expect(notes.querySelector('.cw-fold-head')?.getAttribute('aria-expanded')).toBe('false');
    expect(words(notes.querySelector('.cw-fold-note'))).toMatch(/^1 line · written \S+ ago$/);
  });

  // A new architect has not written its notes yet: Notes says nothing of them in its head, and opened it says that
  // nothing is written yet. Fails where an unwritten text opens to a blank section.
  it('opens Notes not yet written to say that nothing is written yet', async () => {
    const { item, page } = architectPage(Date.now());
    const unwritten = { ...page, blocks: page.blocks.filter((b) => b.name !== 'notes') };
    const el = await draw(item, unwritten);
    const notes = section(el, 'Notes');
    expect(notes.querySelector('.cw-fold-note')).toBeNull();
    await act(async () => (notes.querySelector('.cw-fold-head') as HTMLButtonElement).click());
    expect(words(notes.querySelector('.cw-fold-body'))).toBe('Nothing is written yet');
  });

  // A text new as a whole, of which the owner read no version, is told by the word New in its section's head and has no
  // ground under it; of a text the owner read an earlier version of, only what changed is lit. Fails where a text new
  // as a whole stands on a ground, is not told new in its head, or a text of which the owner read the rest stands whole
  // as new.
  it('tells a text new as a whole by the word New in its head, and lights only what changed in one read before', async () => {
    const { item, page } = architectPage(Date.now());
    const news = [
      { kind: 'section' as const, block: 'notes', read: null },
      { kind: 'section' as const, block: 'policy', read: 31 },
    ];
    const summary = { ...page.summary, followed: true, news };
    const el = await draw({ ...item, work: summary }, { ...page, summary });
    const notes = section(el, 'Notes');
    await act(async () => (notes.querySelector('.cw-fold-head') as HTMLButtonElement).click());
    expect(words(notes.querySelector('.cw-fold-head .new-mark'))).toBe(NEW_WORD);
    expect(words(notes.querySelector('.cw-md'))).toBe(CONTENTS['notes/1']);
    expect(el.querySelector('.cw-section-whole-new')).toBeNull();
    expect(notes.querySelector('.cw-md-edit')).toBeNull();
    const policy = section(el, 'Policy');
    const lit = [...policy.querySelectorAll('.cw-md [data-edit]')].map(words);
    expect(lit).toContain('The tree can wait.');
    expect(lit).not.toContain('Finish the console first.');
  });

  // A draft that waits for the owner and shares no line with the policy in force stands in its frame with no ground under
  // it and no line lit, new or not; where the engine says the draft is new, the word New stands in the line of its
  // version, the frame's head, and where it does not, no word does. Fails where the draft stands on a ground that does
  // not follow what the engine says is new, or its head says New when the engine does not.
  it('stands a draft that shares no line with the policy on no ground, and says New in its head only while it is new', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const other: Record<string, string> = { ...CONTENTS, 'policy_draft/3': 'Start with the tree.\n\nThe console can wait.' };
    const source: Source = {
      ...SOURCE,
      loadVersion: (_work, block, number) =>
        Promise.resolve({ block, number, content: other[`${block}/${number}`] ?? '' }),
      ...pagesOf(page, other),
    };
    const drawn = async (news: { kind: 'section'; block: string; read: null }[]) => {
      // Another work's number: what the window read of a version of the work drawn before stays read, by its number.
      const summary = { ...page.summary, number: 9831, followed: true, news };
      const el = await draw({ ...item, work: summary }, { ...page, summary }, undefined, source);
      const frame = section(el, 'Policy').querySelector('.cw-section-frame') as HTMLElement;
      expect(words(frame.querySelector('.cw-md'))).toContain('Start with the tree.');
      expect(frame.querySelector('.cw-section-whole-new')).toBeNull();
      expect(frame.querySelector('.cw-md-edit')).toBeNull();
      const mark = frame.querySelector('.cw-version-line .new-mark');
      act(() => root?.unmount());
      root = undefined;
      return mark === null ? null : words(mark);
    };
    expect(await drawn([])).toBeNull();
    expect(await drawn([{ kind: 'section', block: 'policy_draft', read: null }])).toBe(NEW_WORD);
  });

  // The last text drawn, the notes, stands in Notes, which the card folds: a question no text and no part of the card
  // places, and a ruling the work waits for, stand in view at the end of the body, out of every fold, and not folded
  // away with the notes. Fails where what waits on the owner is drawn in a section the owner does not see.
  it('draws a question the card does not place and a ruling at the end of the body, out of the folded Notes', async () => {
    const { item, page } = architectPage(Date.now());
    const limit: Question = {
      name: 'go_on',
      cell: 'K1',
      version: 1,
      engine: true,
      waits: true,
      withdrawn: null,
      ask: 'Is K1 to run past its limit?',
      options: [
        { does: 'go on', follows: 'K1 runs again.' },
        { does: 'stop', follows: 'K1 waits for you.' },
      ],
      recommends: 1,
      answer: null,
    };
    const waits: Wait[] = [
      { key: 'answer-go_on', why: 'K1 waits for your answer.', ends: { kind: 'answer', question: 'go_on', version: 1 } },
      { key: 'write-merge', why: 'K1 waits for you to say whether it may merge.', ends: { kind: 'write', block: 'merge', value: 'yes' } },
    ];
    const summary = { ...page.summary, waits };
    const el = await draw({ ...item, work: summary }, { ...page, summary, questions: [...(page.questions ?? []), limit] });
    expect(section(el, 'Notes').querySelector('.cw-fold-head')?.getAttribute('aria-expanded')).toBe('false');
    const body = [...el.querySelectorAll<HTMLElement>('.cw-body')].at(-1) as HTMLElement;
    expect(body.lastElementChild?.contains(body.querySelector('[data-wait="write-merge"]'))).toBe(true);
    const asked = body.querySelector('[data-wait="answer-go_on"]') as HTMLElement;
    expect(words(asked)).toContain('Is K1 to run past its limit?');
    expect(asked.closest('.cw-fold')).toBeNull();
    const ruling = body.querySelector('[data-wait="write-merge"]') as HTMLElement;
    expect(ruling).not.toBeNull();
    expect(ruling.closest('.cw-fold')).toBeNull();
  });
});

describe("P1's words, read a page at a time as the talk is", () => {
  /// The window of the root with a question of P1 waiting and P1's words `count` messages long, with the reads of P1's
  /// words and of versions alone it makes, by what each asked; the owner follows it, and has not read the replies `unread`
  /// by their numbers, the first of which `m` asks for where `walk`.
  async function drawWords(count: number, unread: number[] = [], walk = false) {
    const { item, page: asked } = architectPage(Date.now(), true);
    const { page, contents } = longWords(asked, count, Date.now());
    const pages = pagesOf(page, contents);
    const words: WordsAsked[] = [];
    const versions: string[] = [];
    const source: Source = {
      ...SOURCE,
      ...pages,
      loadVersion: (work, block, number) => {
        versions.push(`${block}/${number}`);
        return SOURCE.loadVersion(work, block, number);
      },
      loadWords: (work, block, wanted) => {
        words.push(wanted ?? {});
        return pages.loadWords(work, block, wanted);
      },
    };
    // default: a version the long words do not hold is not unread.
    const at = (n: number) => page.blocks.find((b) => b.name === 'p1_words')?.versions[n - 1]?.at ?? 0;
    const work = {
      ...page.summary,
      followed: true,
      unreadMessages: unread.map((n) => ({ kind: 'reply' as const, block: 'p1_words', at: at(n), version: n })),
    };
    const area = walk ? { way: 1 as const, begin: true, seq: 1 } : undefined;
    const el = await draw({ ...item, work }, { ...page, summary: work }, () => undefined, source, area);
    for (let i = 0; i < 4; i += 1) await act(async () => undefined);
    return { el, asked: words, versions };
  }

  /// The number each message of P1's words drawn says it is, in the order drawn.
  const numbers = (el: HTMLElement) =>
    said(section(el, 'Policy')).map(([, text]) => Number(/Message (\d+)\./.exec(text)?.[1]));

  // The latest eight are drawn as the window opens the item, and a press above the oldest draws the eight before it,
  // saying how many it reads; no version of the words is read alone, and each page is read once. Fails where the
  // window reads every message as it opens the item, or reads a message one at a time.
  it('draws the latest eight of twenty, and draws the eight before at a press', async () => {
    const { el, asked, versions } = await drawWords(20);
    expect(numbers(el)).toEqual([13, 14, 15, 16, 17, 18, 19, 20]);
    const more = [...section(el, 'Policy').querySelectorAll('button')].find(
      (b) => words(b) === PART_WORDS.earlier(8),
    ) as HTMLButtonElement;
    await act(async () => more.click());
    for (let i = 0; i < 3; i += 1) await act(async () => undefined);
    expect(numbers(el)).toEqual([5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]);
    const left = [...section(el, 'Policy').querySelectorAll('button')].map((b) => words(b));
    expect(left).toContain(PART_WORDS.earlier(4));
    expect(asked).toEqual([{ before: 21, count: 8 }, { before: 13, count: 8 }]);
    expect(versions.filter((v) => v.startsWith('p1_words/'))).toEqual([]);
  });

  // `m` reaches a reply the owner has not read that is older than the latest page: the pages before are read back to it,
  // and no further. Fails where the walk stops at what the first page holds, leaving a reply the count says is unread
  // out of reach.
  it('reads back to a reply the owner has not read as m walks to it', async () => {
    const { el, asked } = await drawWords(20, [6], true);
    expect(numbers(el)).toEqual([6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]);
    expect(asked).toEqual([{ before: 21, count: 8 }, { before: 13, count: 7 }]);
    const reply = section(el, 'Policy').querySelector('[data-unread]') as HTMLElement;
    expect(words(reply.querySelector('.cw-md'))).toContain('Message 6.');
  });
});

describe("the window of another item, whose record of changes the engine keeps", () => {
  it('shows each change newest first with who made it and why, the architect’s opening its run; and keeps a card of data alone as it was', async () => {
    const { item: rootItem, page: rootPage } = architectPage(Date.now());
    const { item, recorded, steps } = letOnItem(rootItem, Date.now());
    const page: WorkPage = {
      ...rootPage,
      outline: { ...rootPage.outline, card: ['notes'] },
      record: recordPartOf(recorded, steps).entries,
      steps,
      questions: [],
    };
    RECORDS.set(item.work.number, { recorded, steps });
    recordsRead.length = 0;
    const el = await draw(item, page);
    // A card of data alone draws its sections, then the talk, then Agents, as it always did; the record comes last.
    expect(heads(el)).toEqual(['notes', WINDOW_SECTIONS.talk, WINDOW_SECTIONS.agents, WINDOW_SECTIONS.changes]);
    expect(section(el, WINDOW_SECTIONS.did)).toBeUndefined();
    // The record starts folded, read now and then.
    const changes = section(el, WINDOW_SECTIONS.changes);
    const head = changes.querySelector('.cw-fold-head') as HTMLButtonElement;
    expect(head.getAttribute('aria-expanded')).toBe('false');
    // Folded, it says how many entries the record holds, and reads none of them.
    expect(words(changes.querySelector('.cw-fold-count'))).toBe('4');
    expect(recordsRead).toEqual([]);
    await act(async () => head.click());
    for (let i = 0; i < 3; i += 1) await act(async () => undefined);
    expect(recordsRead).toEqual([item.work.number]);
    const rows = [...changes.querySelectorAll<HTMLElement>('.cw-change')];
    expect(rows.map((r) => words(r.querySelector('.status-line > :first-child')))).toEqual([
      'the architect of wf-agents',
      'the architect of wf-agents',
      'the owner',
      'the owner',
    ]);
    expect(rows.map((r) => words(r.querySelector('p.cw-round-line')))).toEqual([
      'Let it on',
      'Made it depend on #41',
      'Titled it Draw the tree again',
      'Added it',
    ]);
    const by = rows[0].querySelector('a.status-word') as HTMLAnchorElement;
    expect(by.getAttribute('href')).toBe(`#/works/${ROOT}/runs/7`);
    expect(words(rows[0].querySelector('p.small'))).toBe(
      `${PART_WORDS.why} #41 merged, so #${LET_ON} can start, and #${PAUSED} waits for it.`,
    );
    // What the engine did to the work is the work's history, not the item's record.
    expect(words(changes)).not.toContain('The engine stopped');
  });
});
