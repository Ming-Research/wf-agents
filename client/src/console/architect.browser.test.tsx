// The window of a project's root, its architect's item, in a real browser (Chromium), where the page's styles lay it
// out: each act of a batch the architect asked for stands on a line of its own; what it did keeps the run under the
// owner's eye where it stood as a run comes in above, and as a press reads the runs before the oldest under it, and
// stands the line of what the owner read between the runs new to them, on the ground of what is new, and those read;
// each change of an item's record says who made it and when on one line, what it did under it; and P1's words, read a
// page at a time, draw the page before the oldest above it with the message the owner read standing where it stood, and
// bring a reply `m` reads back to into view.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { flushSync } from 'react-dom';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { page as browserPage } from 'vitest/browser';

import { ItemTitlesProvider } from '../itemNumbers';
import { stateKeyOf } from '../testing';
import {
  type Act,
  type DidBlock,
  type DidPart,
  type HaltPage,
  type Item,
  TALK_PAGE,
  type TalkPage,
  type VersionPage,
  type WorkPage,
} from '../works-api';
import { runPageOf } from '../works/pages';
import { INTERFACE, type Source, SourceContext, readerOf } from '../works/source';
import { StepTab } from '../works/StepPanel';
import { DID_WORDS, PART_WORDS, WINDOW_SECTIONS } from '../works/words';
import {
  BATCH_ANSWER,
  CONTENTS,
  architectDid,
  architectOf,
  architectPage,
  didPartOf,
  letOnItem,
  longWords,
  manyRuns,
  pagesOf,
} from './architect.fixtures';
import { ItemPanel } from './ItemWindow';
import { talkOf } from './talk';
import type { Step } from '../works-api';
import { type Recorded, recordPartOf } from '../works/record';

let root: Root | undefined;
let host: HTMLElement | undefined;
afterEach(() => {
  root?.unmount();
  host?.remove();
  root = undefined;
  host = undefined;
  localStorage.clear();
});

/// A read that never ends: what the Step tab reads of a round is not looked at here.
const never = <T,>(): Promise<T> => new Promise<T>(() => undefined);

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
  // The record of the item a test drew, read a page at a time as the engine gives it.
  loadRecord: (work, asked) => {
    const record = RECORDS.get(work);
    return record === undefined
      ? Promise.reject(new Error(`no record of ${work}`))
      : Promise.resolve(recordPartOf(record.recorded, record.steps, asked));
  },
};

/// The item each work's record is of and its work's steps, by the work's number, as a test sets them.
const RECORDS = new Map<number, { recorded: Recorded; steps: Step[] }>();

const TALK = (item: number): Promise<TalkPage> => Promise.resolve(talkOf(item, '', null, []));

/// Draws the window of this item, as wide as the console's window stands, in the look of the console.
function draw(
  item: Item,
  page: WorkPage,
  contents: Record<string, string> = CONTENTS,
  loadTalk = TALK,
  act: (work: number, what: Act) => Promise<unknown> = () => Promise.resolve(null),
): HTMLElement {
  host = document.createElement('div');
  host.className = 'console';
  host.style.width = '640px';
  document.body.append(host);
  const r = createRoot(host);
  root = r;
  show(r, item, page, contents, loadTalk, act);
  return host;
}

function show(
  r: Root,
  item: Item,
  page: WorkPage,
  contents: Record<string, string>,
  loadTalk: (item: number) => Promise<TalkPage>,
  act: (work: number, what: Act) => Promise<unknown>,
) {
  flushSync(() =>
    r.render(
      <SourceContext.Provider
        value={{
          ...SOURCE,
          loadVersion: (_work, block, number) =>
            Promise.resolve({ block, number, content: contents[`${block}/${number}`] ?? '' }),
          ...pagesOf(page, contents),
        }}
      >
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={act}
            loadVersion={(_work, block, number) =>
              Promise.resolve({ block, number, content: contents[`${block}/${number}`] ?? '' })
            }
            loadTalk={loadTalk}
            sayInTalk={() => Promise.resolve({ n: 1 })}
            onTitle={() => undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
}

describe('the authors of an item talk in the browser', () => {
  it('names each recorded author and says when none was kept', async () => {
    const now = Date.now();
    const { item, page } = architectPage(now);
    const talk: TalkPage = {
      item: item.number,
      title: item.title,
      project: item.project,
      latest: 4,
      answered: { owner: 1, architect: 0 },
      messages: [
        { n: 1, at: now - 4000, from: 'owner', actor: 'Owner', after: 0, text: 'What happened?', answered: true },
        { n: 2, at: now - 3000, from: 'architect', actor: { Session: 'architect' }, after: 1, text: 'I read it.', answered: false },
        {
          n: 3, at: now - 2000, from: 'architect',
          actor: { Architect: { project: 'wf-agents', work: 1, run: 7, call: 2 } },
          after: 1, text: 'I checked it.', answered: false,
        },
        { n: 4, at: now - 1000, from: 'architect', actor: null, after: 1, text: 'It passed.', answered: false },
      ],
    };
    const el = draw(item, page, CONTENTS, async () => talk);
    await expect.poll(() => el.querySelectorAll('[data-talk]').length).toBe(4);
    expect([...el.querySelectorAll('[data-talk] .status-word')].map((word) => word.textContent)).toEqual([
      'the owner', 'the session architect', 'the architect of wf-agents', 'someone who was not kept',
    ]);
  });
});

describe('a delivery paused for the owner in the browser', () => {
  const pause = 17;
  function pausedDelivery(
    act: (work: number, what: Act) => Promise<unknown> = () => Promise.resolve(null),
  ) {
    const now = Date.now();
    const { item: rootItem, page: rootPage } = architectPage(now);
    const { item: base } = letOnItem(rootItem, now);
    const why = 'The research is complete. Decide whether the delivery is ready.';
    const standing: Item['work']['now'] = { kind: 'paused', at: 'V1', by: 'owner', ran: false, why };
    const waits: NonNullable<Item['work']['waits']> = [
      { key: 'owner-decides', why, ends: { kind: 'ownerPause', pause, canDeliver: true } },
    ];
    const item: Item = {
      ...base,
      work: {
        ...base.work,
        item: base.number,
        flow: 'deliver',
        delivers: true,
        paused: 'owner',
        now: standing,
        cells: [],
        waits,
        state: stateKeyOf({ now: standing, cells: [], waits }),
      },
    };
    const page: WorkPage = {
      ...rootPage,
      summary: item.work,
      outline: { ...rootPage.outline, card: [] },
      cells: [],
      blocks: [],
      steps: [{ kind: 'paused', at: pause, time: now, by: 'owner', why, actor: 'Owner' }],
    };
    const el = draw(item, page, CONTENTS, TALK, act);
    const afterResume = () => {
      if (root === undefined) throw new Error('The delivery window was not drawn.');
      const delivered: Item['work']['now'] = { kind: 'merged', time: now + 1 };
      const work: Item['work'] = {
        ...item.work,
        now: delivered,
        paused: null,
        waits: [],
        state: stateKeyOf({ now: delivered, cells: [], waits: [] }),
      };
      show(root, { ...item, work }, {
        ...page,
        summary: work,
        steps: [{ kind: 'resumed', at: pause + 1, time: now + 1, why: null, actor: 'Owner' }, ...page.steps],
      }, CONTENTS, TALK, act);
    };
    return { host: el, why, work: item.work.number, afterResume };
  }

  it('shows what resuming can deliver beside the decision and its button', async () => {
    const { host, why } = pausedDelivery();
    const card = host.querySelector('[data-wait="owner-decides"]');
    expect([...(card?.querySelectorAll('button') ?? [])].map((button) => button.textContent)).toContain('Resume work');
    expect(card?.textContent).toContain(why);
    expect(card?.textContent).toMatch(/mark this item as delivered/i);
    await expect.element(browserPage.getByText(/mark this item as delivered/i)).toBeVisible();
  });

  it('offers deferral and cancellation at the existing wait and sends deferral in one press', async () => {
    const sent: [number, Act][] = [];
    const { host, work } = pausedDelivery(async (number, what) => {
      sent.push([number, what]);
      return null;
    });
    const choices = [...host.querySelectorAll<HTMLButtonElement>('[data-wait="owner-decides"] button')];
    const defer = choices.find((button) => button.textContent === 'Keep paused');
    expect(defer, 'the owner can defer at the wait').toBeDefined();
    expect(choices.map((button) => button.textContent)).toContain('Cancel item');
    await browserPage.getByRole('button', { name: 'Keep paused', exact: true }).click();
    expect(sent).toEqual([[work, { kind: 'deferOwnerWait', pause }]]);
  });

  it('resumes the displayed pause once and clears its card when the item refreshes', async () => {
    const sent: [number, Act][] = [];
    const { host, work, afterResume } = pausedDelivery(async (number, what) => {
      sent.push([number, what]);
      return null;
    });
    const card = '[data-wait="owner-decides"]';
    const resume = [...host.querySelectorAll<HTMLButtonElement>(`${card} button`)].find(
      (button) => /^Resume(?: work)?$/.test(button.textContent ?? ''),
    );
    expect(resume).toBeDefined();
    resume?.click();
    await expect.poll(() => sent.length).toBe(1);
    expect(sent).toEqual([[work, { kind: 'resume', ownerWait: pause }]]);
    afterResume();
    expect(host.querySelector(card)).toBeNull();
  });
});

const box = (el: Element) => el.getBoundingClientRect();

describe("the root's window, as the browser lays it out", () => {
  it('stands each act of a batch on a line of its own, under the run that asked for it', async () => {
    const { item, page } = architectPage(Date.now());
    const el = draw(item, page);
    await expect.poll(() => el.querySelectorAll('[data-did-run="7"] .cw-did li').length).toBe(3);
    const acts = [...el.querySelectorAll('[data-did-run="7"] .cw-did li')].map(box);
    expect(acts[1].top).toBeGreaterThanOrEqual(acts[0].bottom - 1);
    expect(acts[2].top).toBeGreaterThanOrEqual(acts[1].bottom - 1);
    const head = el.querySelector('[data-did-run="7"] > .status-line') as HTMLElement;
    expect(acts[0].top).toBeGreaterThanOrEqual(box(head).bottom - 1);
  });

  it("says on one line who made each change of an item's record and when, and what it did under it", async () => {
    const { item: rootItem, page: rootPage } = architectPage(Date.now());
    const { item, recorded, steps } = letOnItem(rootItem, Date.now());
    const now = Date.now();
    recorded.history.changes.push(
      {
        time: now - 10_000,
        why: 'The session changed the title.',
        by: { Session: 'reviewer' },
        what: { kind: 'title', title: 'A session title' },
      },
      {
        time: now - 5_000,
        why: 'The maker was not kept.',
        by: null,
        what: { kind: 'title', title: 'An unrecorded title' },
      },
    );
    const record = recordPartOf(recorded, steps).entries;
    const page = { ...rootPage, outline: { ...rootPage.outline, card: ['notes'] }, record, steps };
    RECORDS.set(item.work.number, { recorded, steps });
    const el = draw(item, page);
    const changesHead = () =>
      [...el.querySelectorAll<HTMLButtonElement>('.cw-fold-head')].find((h) =>
        h.textContent?.startsWith(WINDOW_SECTIONS.changes),
      );
    await expect.poll(() => changesHead() !== undefined).toBe(true);
    flushSync(() => changesHead()?.click());
    await expect.poll(() => el.querySelectorAll('.cw-change').length).toBe(6);
    const first = el.querySelector('.cw-change') as HTMLElement;
    expect(
      [...el.querySelectorAll('.cw-change')].map((row) => row.querySelector('.status-line > :first-child')?.textContent?.trim()),
    ).toEqual([
      'someone who was not kept',
      'the session reviewer',
      'the architect of wf-agents',
      'the architect of wf-agents',
      'the owner',
      'the owner',
    ]);
    const who = box(first.querySelector('.status-line > :first-child') as HTMLElement);
    const when = box(first.querySelector('.status-line > :last-child') as HTMLElement);
    const what = box(first.querySelector('p.cw-round-line') as HTMLElement);
    expect(Math.abs(who.top - when.top)).toBeLessThan(who.height);
    expect(what.top).toBeGreaterThanOrEqual(who.bottom - 1);
  });

  it("shows an architect's session request on the paused item's record", async () => {
    const now = Date.now();
    const { item: rootItem, page: rootPage } = architectPage(now);
    const { item: base, recorded, steps } = letOnItem(rootItem, now);
    const why = 'Read the updated rules in the next round.';
    steps.push({
      kind: 'session',
      at: 82,
      time: now - 500,
      line: 'engineer',
      why: { kind: 'architect' },
      actor: architectOf(7),
      reason: why,
    } as Step);
    const item: Item = { ...base, work: { ...base.work, paused: 'owner' } };
    const page = { ...rootPage, outline: { ...rootPage.outline, card: ['notes'] }, steps };
    RECORDS.set(item.work.number, { recorded, steps });
    const el = draw(item, page);
    const record = browserPage.getByRole('button', { name: new RegExp(WINDOW_SECTIONS.changes) });
    await record.click();
    const row = () => [...el.querySelectorAll('.cw-change')].find((line) => line.textContent?.includes(why));
    await expect.poll(() => row()?.textContent).toContain('Requested a new session for engineer');
    expect(row()?.textContent).toMatch(/architect/i);
  });

  it("retains the historical owner wording in the Step tab", async () => {
    const now = Date.now();
    const { page } = architectPage(now);
    const step = page.steps.find((entry) => entry.kind === 'run');
    if (step?.kind !== 'run') throw new Error('The fixture needs a run');
    const reader = readerOf({
      ...SOURCE,
      loadRun: async (_work, run) => ({
        ...runPageOf(page, run),
        sessions: [{ kind: 'session', at: step.at - 1, time: now, line: 'engineer', why: { kind: 'owner' } }],
      }),
    }, page.summary.number);
    host = document.createElement('div');
    document.body.append(host);
    const view = createRoot(host);
    root = view;
    flushSync(() => view.render(<StepTab page={page} row={undefined} reader={reader} run={step.run} shown />));
    await expect.element(browserPage.getByText(/a new one, as the owner asked/)).toBeVisible();
  });
});

/// The root's window with a question of P1 waiting and P1's words thirty messages long, in a panel of a fixed height
/// that scrolls it, as the console draws it; the owner follows the root and has not read P1's replies `unread`, by their
/// numbers, and `m` asks for the first of them where `walk`.
function drawWords(unread: number[] = [], walk = false): HTMLElement {
  const { item, page: asked } = architectPage(Date.now(), true);
  const { page, contents } = longWords(asked, 30, Date.now());
  const at = (n: number) => page.blocks.find((b) => b.name === 'p1_words')?.versions[n - 1]?.at ?? 0;
  const work = {
    ...page.summary,
    followed: true,
    unreadMessages: unread.map((n) => ({ kind: 'reply' as const, block: 'p1_words', at: at(n), version: n })),
  };
  host = document.createElement('div');
  host.className = 'console';
  host.style.width = '640px';
  host.style.height = '600px';
  host.style.overflowY = 'auto';
  document.body.append(host);
  const r = createRoot(host);
  root = r;
  flushSync(() =>
    r.render(
      <SourceContext.Provider value={{ ...SOURCE, ...pagesOf(page, contents) }}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={{ ...item, work }}
            page={{ page: { ...page, summary: work } }}
            act={() => Promise.resolve(null)}
            loadVersion={SOURCE.loadVersion}
            loadTalk={TALK}
            sayInTalk={() => Promise.resolve({ n: 1 })}
            onTitle={() => undefined}
            area={walk ? { way: 1, begin: true, seq: 1 } : undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  return host;
}

/// The message of P1's words of this number, where it is drawn.
const said = (el: HTMLElement, n: number) => el.querySelector<HTMLElement>(`[data-message="message p1_words/${n}"]`);

/// Whether the element stands whole in what scrolls it, the nearest ancestor whose content is taller than it.
function inView(el: HTMLElement): boolean {
  let up = el.parentElement;
  while (up !== null) {
    const flow = getComputedStyle(up).overflowY;
    if ((flow === 'auto' || flow === 'scroll') && up.scrollHeight > up.clientHeight) break;
    up = up.parentElement;
  }
  const at = el.getBoundingClientRect();
  const view = up === null ? { top: 0, bottom: window.innerHeight } : up.getBoundingClientRect();
  return at.top >= view.top - 1 && at.bottom <= view.bottom + 1;
}

/// The root's window in a panel of a fixed height that scrolls it, as the console draws it, what the work did being the
/// runs `runs.now` holds as each read comes, the owner following the item and having read it `read` ago where any run is
/// new; with the way to draw it again as the engine says what the work did changed, at the place given.
function drawDid(runs: { now: DidBlock[] }, changed: number): { el: HTMLElement; again: (changed: number) => void } {
  const { item, page } = architectPage(Date.now());
  const read = Date.now() - 3 * 60 * 60_000;
  const source: Source = {
    ...SOURCE,
    ...pagesOf(page),
    loadDid: (_work, asked) => Promise.resolve(didPartOf(runs.now, asked, runs.now.some((b) => b.new) ? read : null)),
  };
  host = document.createElement('div');
  host.className = 'console';
  host.style.width = '640px';
  host.style.height = '600px';
  host.style.overflowY = 'auto';
  document.body.append(host);
  const r = createRoot(host);
  root = r;
  const at = (didChanged: number) => {
    // The engine counts the part new where a run of it is, as it says each run.
    const news = runs.now.some((b) => b.new) ? [{ kind: 'part' as const, part: 'did' }] : [];
    const summary = { ...page.summary, followed: true, didChanged, news };
    flushSync(() =>
      r.render(
        <SourceContext.Provider value={source}>
          <ItemTitlesProvider items={null}>
            <ItemPanel
              item={{ ...item, work: summary }}
              page={{ page: { ...page, summary } }}
              act={() => Promise.resolve(null)}
              loadVersion={SOURCE.loadVersion}
              loadTalk={TALK}
              sayInTalk={() => Promise.resolve({ n: 1 })}
              onTitle={() => undefined}
            />
          </ItemTitlesProvider>
        </SourceContext.Provider>,
      ),
    );
  };
  at(changed);
  return { el: host, again: at };
}

/// The block of the run of this number in what the work did, where it is drawn.
const didRun = (el: HTMLElement, run: number) => el.querySelector<HTMLElement>(`[data-did-run="${run}"]`);

/// The colour the browser gives the ground of what is new.
function newGround(): string {
  const probe = document.createElement('div');
  probe.style.background = getComputedStyle(document.documentElement).getPropertyValue('--new-ground').trim();
  document.body.append(probe);
  const ground = getComputedStyle(probe).backgroundColor;
  probe.remove();
  return ground;
}

describe('what the work did, as the browser lays it out', () => {
  it('shows account pins, merge holds and the requested session line', async () => {
    const { page } = architectPage(Date.now());
    const runs = architectDid(page);
    const batch = runs.find((run) => run.run === 7)?.batches[0];
    if (batch === undefined) throw new Error('the run needs a batch');
    const cut = (text: string) => ({ text, cut: false });
    const setting = (key: string, value: string | null) => ({
      key,
      text: value === null ? null : cut(value),
      items: [],
      more: 0,
    });
    batch.acts = [
      {
        act: cut('change'), names: cut('#45'), item: 45, own: null,
        sets: [setting('account', 'comparison'), setting('hold_before_merge', 'true')],
      },
      {
        act: cut('change'), names: cut('#46'), item: 46, own: null,
        sets: [setting('account', null), setting('hold_before_merge', 'false')],
      },
      {
        act: cut('new_session'), names: cut('#45'), item: 45, own: null,
        sets: [setting('line', 'engineer')],
      },
    ];
    const { el } = drawDid({ now: runs }, 1290);
    await expect.poll(() => [...el.querySelectorAll('[data-did-run="7"] .cw-did li')].map((li) => li.textContent)).toEqual([
      'Changed #45, pinned to account comparison, set a merge hold',
      'Changed #46, cleared the account pin, cleared the merge hold',
      'Requested a new session for #45, on line engineer',
    ]);
  });

  // The owner scrolled into what the work did and reads a run half way down the panel; a run comes in above, read as
  // the engine says what the work did changed: the run under the owner's eye stands where it stood (principle
  // owner-keeps-their-place). Fails where the runs read come in above and push what the owner reads down.
  it("keeps the run under the owner's eye where it stood as a run comes in above", async () => {
    const all = manyRuns(30, Date.now(), 1050);
    const runs = { now: all };
    const { el, again } = drawDid(runs, 1290);
    await expect.poll(() => didRun(el, 115)).not.toBeNull();
    const read = didRun(el, 115) as HTMLElement;
    read.scrollIntoView({ block: 'center' });
    const top = read.getBoundingClientRect().top;
    expect(box(didRun(el, 129) as HTMLElement).bottom).toBeLessThan(box(el).top);
    const came = { ...all[29], run: 200, at: 1300, time: Date.now(), new: true };
    runs.now = [...all, came];
    again(1300);
    await expect.poll(() => didRun(el, 200)).not.toBeNull();
    expect(didRun(el, 115)).toBe(read);
    await expect.poll(() => Math.abs(read.getBoundingClientRect().top - top)).toBeLessThanOrEqual(1);
  });

  // The owner reads the newest runs, at the top of what the work did, and a run comes in above them: the newest run
  // they read stands where it stood, the run that came above it. Fails where every run in view moves down as a run
  // comes in at the top.
  it('keeps the newest run where it stood as a run comes in above while the owner reads the top', async () => {
    const all = manyRuns(30, Date.now(), 1050);
    const runs = { now: all };
    const { el, again } = drawDid(runs, 1290);
    await expect.poll(() => didRun(el, 129)).not.toBeNull();
    const newest = didRun(el, 129) as HTMLElement;
    newest.scrollIntoView({ block: 'center' });
    const top = newest.getBoundingClientRect().top;
    runs.now = [...all, { ...all[29], run: 200, at: 1300, time: Date.now(), new: true }];
    again(1300);
    await expect.poll(() => didRun(el, 200)).not.toBeNull();
    await expect.poll(() => Math.abs(newest.getBoundingClientRect().top - top)).toBeLessThanOrEqual(1);
  });

  // The runs new to the owner stand on the ground of what is new, and those read on none; the line of what the owner
  // read stands between them, under the last new run and over the first read one. Fails where the line stands among the
  // new runs, or a new run cannot be told from a read one.
  it('stands the line of what the owner read between the new runs, on the ground of what is new, and those read', async () => {
    const { el } = drawDid({ now: manyRuns(30, Date.now(), 1250) }, 1290);
    await expect.poll(() => el.querySelector('.cw-did-read')).not.toBeNull();
    const line = box(el.querySelector('.cw-did-read') as HTMLElement);
    const [lastNew, firstRead] = [didRun(el, 126) as HTMLElement, didRun(el, 125) as HTMLElement];
    expect(line.top).toBeGreaterThanOrEqual(box(lastNew).bottom - 1);
    expect(line.bottom).toBeLessThanOrEqual(box(firstRead).top + 1);
    expect(getComputedStyle(lastNew).backgroundColor).toBe(newGround());
    expect(getComputedStyle(firstRead).backgroundColor).toBe('rgba(0, 0, 0, 0)');
  });

  // A press of the button under the oldest run reads the ten before it, which come in under it: nothing in view
  // moves. Fails where the runs read are drawn above the oldest, or the page jumps.
  it('reads the ten runs before the oldest under it at a press, nothing in view moving', async () => {
    const { el } = drawDid({ now: manyRuns(30, Date.now()) }, 1290);
    await expect.poll(() => didRun(el, 127)).not.toBeNull();
    const oldest = didRun(el, 127) as HTMLElement;
    oldest.scrollIntoView({ block: 'center' });
    const top = oldest.getBoundingClientRect().top;
    const more = [...el.querySelectorAll('button')].find((b) => b.textContent === PART_WORDS.earlier(10));
    if (more === undefined) throw new Error('no button reads the runs before the oldest');
    more.click();
    await expect.poll(() => didRun(el, 117)).not.toBeNull();
    expect(Math.abs(oldest.getBoundingClientRect().top - top)).toBeLessThanOrEqual(1);
    expect(box(didRun(el, 126) as HTMLElement).top).toBeGreaterThanOrEqual(box(oldest).bottom - 1);
  });
});

describe('the window said drawn, as the browser draws it', () => {
  // The window says it is drawn, which brings back the place the owner had scrolled to, only once what the work did is
  // read too: said before, the place would be brought back over a part that then grows. Fails where the window is said
  // drawn while what the work did is still being read.
  it('is said drawn only once the first page of what the work did is read', async () => {
    const { item, page } = architectPage(Date.now());
    let give: (part: DidPart) => void = () => undefined;
    const reading = new Promise<DidPart>((resolve) => {
      give = resolve;
    });
    const told: (number | null)[] = [];
    host = document.createElement('div');
    host.className = 'console';
    host.style.width = '640px';
    document.body.append(host);
    const r = createRoot(host);
    root = r;
    flushSync(() =>
      r.render(
        <SourceContext.Provider value={{ ...SOURCE, ...pagesOf(page), loadDid: () => reading }}>
          <ItemTitlesProvider items={null}>
            <ItemPanel
              item={item}
              page={{ page }}
              act={() => Promise.resolve(null)}
              loadVersion={SOURCE.loadVersion}
              loadTalk={TALK}
              sayInTalk={() => Promise.resolve({ n: 1 })}
              onTitle={() => undefined}
              onDrawn={(n) => told.push(n)}
            />
          </ItemTitlesProvider>
        </SourceContext.Provider>,
      ),
    );
    const el = host;
    // The body and the talk are read: the policy stands, and the talk says it holds nothing.
    await expect.poll(() => el.querySelector('.cw-version-line')).not.toBeNull();
    await expect.poll(() => el.textContent?.includes(DID_WORDS.reading)).toBe(true);
    expect(told).toEqual([]);
    give(didPartOf(architectDid(page)));
    await expect.poll(() => told).toEqual([item.number]);
    expect(didRun(el, 7)).not.toBeNull();
  });
});

describe("the section Policy, as the browser lays it out", () => {
  // The draft that waits for the owner stands in a frame inside Policy, and the line of it that is not in the policy in
  // force stands on the ground of what is new, inside the frame and as wide as the frame's text with its margin, as a
  // changed passage of a new section is. Fails where the lit line runs out of the frame, or stands on no ground.
  it('lights the line of the draft that is not in the policy on the ground of what is new, inside its frame', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const el = draw({ ...item, work: page.summary }, page);
    await expect.poll(() => el.querySelector('.cw-section-frame .cw-md [data-edit]')).not.toBeNull();
    const frame = el.querySelector('.cw-section-frame') as HTMLElement;
    const lit = frame.querySelector('.cw-md [data-edit]') as HTMLElement;
    expect(lit.textContent).toBe('The flow chart comes next.');
    const ground = getComputedStyle(document.documentElement).getPropertyValue('--new-ground').trim();
    const probe = document.createElement('div');
    probe.style.background = ground;
    document.body.append(probe);
    const expected = getComputedStyle(probe).backgroundColor;
    probe.remove();
    expect(getComputedStyle(lit).backgroundColor).toBe(expected);
    const [outer, inner] = [box(frame), box(lit)];
    expect(inner.left).toBeGreaterThanOrEqual(outer.left);
    expect(inner.right).toBeLessThanOrEqual(outer.right);
    // The lines the policy holds are not lit.
    expect(frame.querySelectorAll('.cw-md [data-edit]')).toHaveLength(1);
  });
});

describe("the section Policy new to the owner, as the browser lays it out", () => {
  // The owner follows the root and the draft is new to them, as it is while a draft waits: only what changed is lit.
  // The section's body stands on the window's own ground, the frame of the draft too, and the draft's line that is not
  // in the policy stands on the ground of what is new; the policy in force, which the owner read, stands on none. Fails
  // where the whole section is drawn on the ground of what is new, so that the changed line cannot be told apart.
  it('lights only the line of the new draft that is not in the policy, not the whole section', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const summary = {
      ...page.summary,
      followed: true,
      news: [{ kind: 'section' as const, block: 'policy_draft', read: null }],
    };
    const el = draw({ ...item, work: summary }, { ...page, summary });
    await expect.poll(() => el.querySelector('.cw-section-frame .cw-md [data-edit]')).not.toBeNull();
    const probe = document.createElement('div');
    probe.style.background = getComputedStyle(document.documentElement).getPropertyValue('--new-ground').trim();
    document.body.append(probe);
    const ground = getComputedStyle(probe).backgroundColor;
    probe.remove();
    const none = 'rgba(0, 0, 0, 0)';
    const frame = el.querySelector('.cw-section-frame') as HTMLElement;
    const body = frame.closest('.cw-fold-body') as HTMLElement;
    expect(getComputedStyle(body).backgroundColor).toBe(none);
    expect(getComputedStyle(frame).backgroundColor).toBe(none);
    const lit = [...frame.querySelectorAll<HTMLElement>('.cw-md [data-edit]')];
    expect(lit.map((l) => l.textContent)).toEqual(['The flow chart comes next.']);
    expect(getComputedStyle(lit[0]).backgroundColor).toBe(ground);
    expect(body.querySelectorAll('.cw-md [data-edit]')).toHaveLength(1);
  });
});

describe('what is new as a whole, as the browser lays it out', () => {
  afterEach(() => document.documentElement.removeAttribute('data-theme'));
  const none = 'rgba(0, 0, 0, 0)';
  for (const theme of ['light', 'dark']) {
    // A draft that waits for the owner, new to them and sharing no line with the policy in force, stands in its frame
    // with the word New in the frame's head, on the head's own row, and nothing in the frame on the ground of what is
    // new, in either theme. Fails where the draft stands on a ground, the word stands outside the frame or below the
    // head, or no word says it is new.
    it(`marks a new draft by the word New in its frame's head and lays no ground under it, in ${theme}`, async () => {
      document.documentElement.setAttribute('data-theme', theme);
      const { item, page } = architectPage(Date.now(), true);
      const other: Record<string, string> = { ...CONTENTS, 'policy_draft/3': 'Start with the tree.\n\nThe console can wait.' };
      // Another work's number: what the window read of a version of the work drawn before stays read, by its number.
      const summary = {
        ...page.summary,
        number: 9830 + (theme === 'light' ? 0 : 1),
        followed: true,
        news: [{ kind: 'section' as const, block: 'policy_draft', read: null }],
      };
      const el = draw({ ...item, work: summary }, { ...page, summary }, other);
      await expect.poll(() => el.querySelector('.cw-section-frame .cw-md')).not.toBeNull();
      const frame = el.querySelector('.cw-section-frame') as HTMLElement;
      expect(frame.textContent).toContain('Start with the tree.');
      const head = frame.querySelector('.cw-version-line') as HTMLElement;
      const mark = head.querySelector('.new-mark') as HTMLElement;
      expect(mark.textContent).toBe('New');
      const [inner, row, outer, text] = [box(mark), box(head), box(frame), box(frame.querySelector('.cw-md') as Element)];
      expect(inner.top).toBeGreaterThanOrEqual(row.top - 1);
      expect(inner.bottom).toBeLessThanOrEqual(row.bottom + 1);
      expect(inner.left).toBeGreaterThanOrEqual(outer.left);
      expect(inner.right).toBeLessThanOrEqual(outer.right);
      expect(inner.bottom).toBeLessThanOrEqual(text.top + 1);
      const ground = newGround();
      for (const part of [frame, ...frame.querySelectorAll('*')]) {
        expect(getComputedStyle(part).backgroundColor, part.className).not.toBe(ground);
      }
    });

    // The notes, new as a whole and opened, stand on no ground: the word New in the section's head is the only mark.
    // Fails where the body of a new section stands on the ground of what is new.
    it(`lays no ground under a section new as a whole, and says New in its head, in ${theme}`, async () => {
      document.documentElement.setAttribute('data-theme', theme);
      const { item, page } = architectPage(Date.now());
      const summary = { ...page.summary, followed: true, news: [{ kind: 'section' as const, block: 'notes', read: null }] };
      const el = draw({ ...item, work: summary }, { ...page, summary });
      await expect.poll(() => el.querySelector('.cw-fold-new .cw-fold-head')).not.toBeNull();
      const notes = el.querySelector('.cw-fold-new') as HTMLElement;
      (notes.querySelector('.cw-fold-head') as HTMLButtonElement).click();
      await expect.poll(() => notes.querySelector('.cw-md')).not.toBeNull();
      expect(notes.querySelector('.cw-fold-head .new-mark')?.textContent).toBe('New');
      const ground = newGround();
      for (const part of [notes, ...notes.querySelectorAll('*')]) {
        expect(getComputedStyle(part).backgroundColor, part.className).not.toBe(ground);
      }
      expect(getComputedStyle(notes.querySelector('.cw-fold-body') as Element).backgroundColor).toBe(none);
    });
  }
});

describe("P1's words read a page at a time, as the browser lays them out", () => {
  it('draws the page before the oldest message above it at a press, the message the owner read standing where it stood', async () => {
    const el = drawWords();
    await expect.poll(() => said(el, 23)).not.toBeNull();
    expect(said(el, 22)).toBeNull();
    // The owner reads the oldest message drawn, half way down the panel.
    const oldest = said(el, 23) as HTMLElement;
    oldest.scrollIntoView({ block: 'center' });
    const top = oldest.getBoundingClientRect().top;
    const section = oldest.closest('.cw-fold') as HTMLElement;
    const earlier = [...section.querySelectorAll('button')].find((b) => b.textContent === PART_WORDS.earlier(TALK_PAGE));
    if (earlier === undefined) throw new Error('no button reads the page before');
    earlier.click();
    await expect.poll(() => said(el, 15)).not.toBeNull();
    // The same message, kept by its version, stands where it stood, but for less than a pixel the scroll cannot take;
    // the page before stands above it.
    expect(said(el, 23)).toBe(oldest);
    await expect.poll(() => Math.abs(oldest.getBoundingClientRect().top - top)).toBeLessThanOrEqual(1);
    expect((said(el, 22) as HTMLElement).getBoundingClientRect().bottom).toBeLessThanOrEqual(
      oldest.getBoundingClientRect().top + 1,
    );
  });

  it('brings a reply of P1 the owner has not read into view as m reads back to it', async () => {
    const el = drawWords([6], true);
    await expect.poll(() => said(el, 6)).not.toBeNull();
    await expect.poll(() => inView(said(el, 6) as HTMLElement)).toBe(true);
    // The pages before the latest were read down to it, and no further.
    expect(said(el, 5)).toBeNull();
  });
});
