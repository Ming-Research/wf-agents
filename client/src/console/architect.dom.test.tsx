// @vitest-environment happy-dom
import '../dom-setup';

import { act } from 'react';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import type { HaltPage, Item, TalkPage, VersionPage, WorkPage } from '../works-api';
import { INTERFACE, type Source, SourceContext } from '../works/source';
import { ACTOR_WORDS, PART_WORDS, VERSION_WORDS, WINDOW_SECTIONS } from '../works/words';
import { BATCH_ANSWER, CONTENTS, LET_ON, PAUSED, ROOT, architectPage, letOnItem } from './architect.fixtures';
import { ItemPanel } from './ItemWindow';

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
};

/// The root's talk: the owner asked, and the architect answered.
const TALK = (item: number): Promise<TalkPage> =>
  Promise.resolve({
    item,
    title: '',
    project: 'wf-agents',
    messages: [
      { n: 1, at: Date.now() - 600_000, from: 'owner', after: 0, text: 'Why is #44 paused?', answered: true },
      { n: 2, at: Date.now() - 500_000, from: 'architect', after: 1, text: 'It waits for #43.', answered: false },
    ],
  });

/// Draws the window of this item with its work's page, as the console does, and lets what it reads come in.
async function draw(item: Item, page: WorkPage): Promise<HTMLElement> {
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
  const r = root;
  act(() =>
    r.render(
      <SourceContext.Provider value={SOURCE}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={() => Promise.resolve(null)}
            loadVersion={SOURCE.loadVersion}
            loadTalk={TALK}
            sayInTalk={() => Promise.resolve({ n: 3 })}
            onTitle={() => undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  for (let i = 0; i < 4; i += 1) await act(async () => undefined);
  return container;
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

describe("the window of a project's root, whose card names the parts of every work", () => {
  it('draws its Item tab in the order its card names: what it does now, its rounds, the policy, its draft and the notes, then its talk', async () => {
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    expect(heads(el)).toEqual([
      WINDOW_SECTIONS.now,
      WINDOW_SECTIONS.rounds,
      'policy',
      'policy_draft',
      'notes',
      WINDOW_SECTIONS.talk,
      WINDOW_SECTIONS.agents,
      WINDOW_SECTIONS.changes,
    ]);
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

  it('counts what it waits on the owner for, and draws the question to answer on the item, as every question is', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const el = await draw({ ...item, work: page.summary }, page);
    expect(words(el.querySelector('.cw-now-waits'))).toBe(PART_WORDS.waitsOnYou(1));
    const card = el.querySelector('[data-wait="answer-follow"]') as HTMLElement;
    expect(words(card)).toContain('Is the work to follow this draft of the policy?');
    expect(card.closest('.cw-fold')).toBe(section(el, 'notes'));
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
    expect(words(el.querySelector('[role="tab"][aria-selected="true"]'))).toBe('Step');
    expect(el.querySelector('.cw-body')).toBeNull();
    // The run that ended, not the one under way the Step tab shows by itself.
    expect(words(el.querySelector('.drawer-body'))).toContain('took');
  });

  it('says who wrote a datum’s version and when, and shows its earlier versions a press away; one with none says nothing', async () => {
    const { item, page } = architectPage(Date.now());
    const el = await draw(item, page);
    const policy = section(el, 'policy');
    expect(words(policy.querySelector('.cw-md'))).toContain('The tree can wait.');
    const line = policy.querySelector('.cw-earlier') as HTMLElement;
    expect([...line.querySelectorAll(':scope > .status-line > span')].map(words).slice(0, 2)).toEqual([
      VERSION_WORDS.version(2),
      `${VERSION_WORDS.by} P2`,
    ]);
    const more = line.querySelector('button') as HTMLButtonElement;
    expect(words(more)).toBe(VERSION_WORDS.earlier(1));
    await act(async () => more.click());
    for (let i = 0; i < 3; i += 1) await act(async () => undefined);
    const earlier = [...line.querySelectorAll('.cw-version')];
    expect(earlier.map((v) => words(v.querySelector('.status-line .mono')))).toEqual([VERSION_WORDS.version(1)]);
    expect(words(earlier[0].querySelector('.cw-md'))).toBe('Finish the console first.');
    expect(words(more)).toBe(VERSION_WORDS.hide);
    expect(section(el, 'notes').querySelector('.cw-earlier')).toBeNull();
  });
});

describe("the window of another item, whose record of changes the engine keeps", () => {
  it('shows each change newest first with who made it and why, the architect’s opening its run; and keeps a card of data alone as it was', async () => {
    const { item: rootItem, page: rootPage } = architectPage(Date.now());
    const { item, steps } = letOnItem(rootItem, Date.now());
    const page: WorkPage = {
      ...rootPage,
      outline: { ...rootPage.outline, card: ['notes'] },
      history: item.history,
      steps,
      questions: [],
    };
    const el = await draw(item, page);
    // A card of data alone draws its sections, then the talk, then Agents, as it always did; the record comes last.
    expect(heads(el)).toEqual(['notes', WINDOW_SECTIONS.talk, WINDOW_SECTIONS.agents, WINDOW_SECTIONS.changes]);
    expect(el.querySelector('.cw-now')).toBeNull();
    // The record starts folded, read now and then.
    const changes = section(el, WINDOW_SECTIONS.changes);
    const head = changes.querySelector('.cw-fold-head') as HTMLButtonElement;
    expect(head.getAttribute('aria-expanded')).toBe('false');
    await act(async () => head.click());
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
