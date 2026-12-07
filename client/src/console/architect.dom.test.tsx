// @vitest-environment happy-dom
import '../dom-setup';

import { act } from 'react';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import type { Act, HaltPage, Item, Question, TalkPage, VersionPage, Wait, WordsAsked, WorkPage } from '../works-api';
import { INTERFACE, type Source, SourceContext } from '../works/source';
import { ACTOR_WORDS, PART_WORDS, VERSION_WORDS, WINDOW_SECTIONS } from '../works/words';
import {
  BATCH_ANSWER,
  CONTENTS,
  LET_ON,
  NEW_DRAFT,
  OWNER_TO_P1,
  P1_REPLIED,
  PAUSED,
  ROOT,
  architectPage,
  letOnItem,
  longWords,
  pagesOf,
} from './architect.fixtures';
import { ItemPanel } from './ItemWindow';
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
      { n: 1, at: Date.now() - 600_000, from: 'owner', after: 0, text: 'Why is #44 paused?' },
      { n: 2, at: Date.now() - 500_000, from: 'architect', after: 1, text: 'It waits for #43.' },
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
): Promise<HTMLElement> {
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
  it('draws its Item tab in the order its card names: what it does now, its rounds, the sections Policy and Notes, then its talk', async () => {
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    expect(heads(el)).toEqual([
      WINDOW_SECTIONS.now,
      WINDOW_SECTIONS.rounds,
      'Policy',
      'Notes',
      WINDOW_SECTIONS.talk,
      WINDOW_SECTIONS.changes,
    ]);
    // The answered question, the draft and P1's words are shown nowhere.
    expect(el.querySelector('.cw-choice')).toBeNull();
    expect(el.querySelector('.cw-section-frame')).toBeNull();
    expect(el.textContent).not.toContain('Is the work to follow this draft of the policy?');
    expect(el.textContent).not.toContain(P1_REPLIED);
    // The talk's answers are the architect's.
    expect([...section(el, WINDOW_SECTIONS.talk).querySelectorAll('.cw-message .status-word')].map(words)).toEqual([
      'You',
      'Architect',
    ]);
  });

  it('says what it does now: the round under way, its cell, and what woke its run', async () => {
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    const now = el.querySelector('.cw-now') as HTMLElement;
    expect(words(now.querySelector('.cell-id'))).toBe('K1');
    expect(words(now.querySelector('.cell-title'))).toBe('Keep the items');
    expect(words(now)).toContain(PART_WORDS.round(1));
    expect([...now.querySelectorAll('.cw-woken .mono')].map(words)).toEqual(['talks']);
    // Nothing waits on the owner, so it counts nothing.
    expect(now.querySelector('.cw-now-waits')).toBeNull();
  });

  // While P1's question on a new draft waits, the draft stands in a frame inside the section Policy, under the words
  // its block's file gives it, its new lines lit against the policy in force, with the question on it and the owner's
  // words to P1, under the title the draft's file gives the box; the question is answered where it stands (principle
  // asked-where-it-arises). Fails where the draft stands apart from the policy, the question stands in another section,
  // or the box loses its title or what is typed.
  it('counts what it waits on the owner for, and draws the draft, the question on it and the words to P1 in a frame inside Policy', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const sent: Act[] = [];
    const el = await draw({ ...item, work: page.summary }, page, (what) => sent.push(what));
    expect(words(el.querySelector('.cw-now-waits'))).toBe(PART_WORDS.waitsOnYou(1));
    expect(heads(el)).toEqual([
      WINDOW_SECTIONS.now,
      WINDOW_SECTIONS.rounds,
      'Policy',
      'Notes',
      WINDOW_SECTIONS.talk,
      WINDOW_SECTIONS.changes,
    ]);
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
  // stands to show them again. What is typed in the box is kept, so that it stands when the window is drawn again
  // (principle typed-words-are-kept), and Discuss on P1's question quotes it into that box. Fails where the words stand
  // twice, where the box is not P1's, or where what was typed is lost.
  it("draws the owner's words to P1 with the box that writes to P1, which keeps what is typed", async () => {
    const { item, page } = architectPage(Date.now(), true);
    const sent: Act[] = [];
    const el = await draw({ ...item, work: page.summary }, page, (what) => sent.push(what));
    const frame = (at: HTMLElement) => section(at, 'Policy').querySelector('.cw-section-frame') as HTMLElement;
    expect(said(frame(el))).toEqual([
      ['You', OWNER_TO_P1],
      ['Draft the policy', P1_REPLIED],
    ]);
    expect(section(el, WINDOW_SECTIONS.agents)).toBeUndefined();
    const box = frame(el).querySelector('textarea') as HTMLTextAreaElement;
    expect(box.getAttribute('aria-label')).toBe('What to say to Draft the policy');
    type(box, 'Half a thought');
    // Drawn again, the box holds what was typed.
    act(() => root?.unmount());
    const again = await draw({ ...item, work: page.summary }, page, (what) => sent.push(what));
    const kept = frame(again).querySelector('textarea') as HTMLTextAreaElement;
    expect(kept.value).toBe('Half a thought');
    expect(again.querySelectorAll('textarea')).toHaveLength(2);
    // Sent, the words go to P1 itself.
    type(kept, 'The tree can wait.');
    const send = [...frame(again).querySelectorAll('button')].find((b) => words(b) === 'Send');
    await act(async () => send?.click());
    expect(sent).toEqual([{ kind: 'say', to: { kind: 'cell', cell: 'P1' }, words: 'The tree can wait.' }]);
    // Discuss on P1's question quotes it into P1's box.
    const discuss = [...frame(again).querySelectorAll('button')].find((b) => words(b) === 'Discuss');
    await act(async () => discuss?.click());
    expect(words(frame(again).querySelector('.cw-quoted'))).toContain('Is the work to follow this draft of the policy?');
  });

  // The owner answered "Do not follow" and said nothing of what to change: the draft was not adopted, so it stands in
  // its frame with P1's words and the box, where P1 asks what to change; the question answered is gone. Fails where the
  // draft and the box go with the answer, leaving P1's question nowhere.
  it('keeps the draft, P1\'s words and the box once the owner answered not to follow it', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const answered = (page.questions ?? []).map((q) => ({ ...q, answer: { option: 2, at: Date.now(), why: null } }));
    const declined = { ...page, questions: answered, summary: { ...page.summary, waits: [] } };
    const el = await draw({ ...item, work: declined.summary }, declined);
    const frame = section(el, 'Policy').querySelector('.cw-section-frame') as HTMLElement;
    expect(words(frame.querySelector('.cw-md'))).toContain('The flow chart comes next.');
    expect(frame.querySelector('[data-wait="answer-follow"]')).toBeNull();
    expect(said(frame)).toEqual([
      ['You', OWNER_TO_P1],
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
      ['You', OWNER_TO_P1],
      ['Draft the policy', P1_REPLIED],
    ]);
    expect(policy.querySelector('[data-unread]')).not.toBeNull();
    expect(words(policy.querySelector('.cw-box-title'))).toBe('What to change in the policy');
  });

  it('lists its runs newest first, each act with the item it reaches as a link, the reason and the engine’s answer', async () => {
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    const rows = [...el.querySelectorAll<HTMLElement>('.cw-round')];
    expect(rows.map((r) => r.dataset.run)).toEqual(['8', '7', '3', '2', '1']);
    expect(words(rows[0].querySelector('.status-line .mono'))).toBe(PART_WORDS.underWay);
    const kept = rows[1];
    expect([...kept.querySelectorAll('.cw-did li')].map(words)).toEqual([
      `resume #${LET_ON}`,
      `pause #${PAUSED} waits_for · Waits for #${LET_ON}.`,
      'add Show the policy on the page as level flow under',
    ]);
    expect([...kept.querySelectorAll('.cw-did li a.link')].map((a) => a.getAttribute('href'))).toEqual([
      `#/console/items/${LET_ON}`,
      `#/console/items/${PAUSED}`,
    ]);
    expect(words(kept.querySelector('.cw-batch .cw-round-line'))).toBe(
      `${PART_WORDS.why} #41 merged, so #${LET_ON} can start, and #${PAUSED} waits for it.`,
    );
    expect(words(kept)).toContain(`${PART_WORDS.answer}Every act was made.`);
    expect([...kept.querySelectorAll('code.mono')].map(words)).toEqual(['a']);
    // What the run that learned the project wrote, and the tool it asked for.
    expect([...rows[4].querySelectorAll('.cw-round-line')].map(words)).toEqual([
      `${PART_WORDS.wrote} notes`,
      `${PART_WORDS.asked} look`,
    ]);
  });

  it('opens a run on the Step tab, as the history shows it, at a press of its cell', async () => {
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    const open = el.querySelector('[data-run="7"] .status-line button.link') as HTMLButtonElement;
    expect(open.title).toBe(PART_WORDS.open);
    await act(async () => open.click());
    // The run is read whole from the engine as the Step tab shows it.
    for (let i = 0; i < 4; i += 1) await act(async () => undefined);
    expect(words(el.querySelector('[role="tab"][aria-selected="true"]'))).toBe('Step');
    expect(el.querySelector('.cw-body')).toBeNull();
    // The run that ended, not the one under way the Step tab shows by itself.
    expect(words(el.querySelector('.drawer-body'))).toContain('took');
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

  // A text new as a whole, of which the owner read no version, stands whole on the ground of what is new; of a text
  // the owner read an earlier version of, only what changed is lit. Fails where a text new as a whole is not marked so,
  // or a text of which the owner read the rest stands whole as new.
  it('stands a text new as a whole on the ground of what is new, and lights only what changed in one read before', async () => {
    const { item, page } = architectPage(Date.now());
    const news = [
      { kind: 'section' as const, block: 'notes', read: null },
      { kind: 'section' as const, block: 'policy', read: 31 },
    ];
    const summary = { ...page.summary, followed: true, news };
    const el = await draw({ ...item, work: summary }, { ...page, summary });
    const notes = section(el, 'Notes');
    await act(async () => (notes.querySelector('.cw-fold-head') as HTMLButtonElement).click());
    expect(words(notes.querySelector('.cw-section-whole-new .cw-md'))).toBe(CONTENTS['notes/1']);
    const policy = section(el, 'Policy');
    expect(policy.querySelector('.cw-section-whole-new')).toBeNull();
    const lit = [...policy.querySelectorAll('.cw-md [data-edit]')].map(words);
    expect(lit).toContain('The tree can wait.');
    expect(lit).not.toContain('Finish the console first.');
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
    const body = el.querySelector('.cw-body') as HTMLElement;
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
    expect(el.querySelector('.cw-now')).toBeNull();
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
      ACTOR_WORDS.projectArchitect,
      ACTOR_WORDS.projectArchitect,
      ACTOR_WORDS.owner,
      ACTOR_WORDS.owner,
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
