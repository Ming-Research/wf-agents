// @vitest-environment happy-dom
import './dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  AGAIN_MS,
  heldByWork,
  mergedByWork,
  newlyDone,
  newlyHeld,
  openingOf,
  useNotifications,
  waitList,
} from './notify';
import { keyed } from './testing';
import type { InstallationWait, Item, Items, Now, Runout, Wait } from './works-api';
import { fixtureItems } from './works/fixtures';
import { NOTIFY, waitCount } from './works/words';

/// The browser's notifications, as a test sees them: each one made, and the leave the page was given.
class Told {
  static permission: NotificationPermission = 'granted';
  static made: Told[] = [];
  static asked = 0;
  static requestPermission = async () => {
    Told.asked += 1;
    return Told.permission;
  };
  onclick: (() => void) | null = null;
  closed = false;
  constructor(
    readonly title: string,
    readonly options: NotificationOptions & { renotify?: boolean } = {},
  ) {
    Told.made.push(this);
  }
  close() {
    this.closed = true;
  }
}

let looking = false;
let unmounts: (() => void)[] = [];

beforeEach(() => {
  Told.permission = 'granted';
  Told.made = [];
  Told.asked = 0;
  looking = false;
  vi.stubGlobal('Notification', Told);
  vi.spyOn(document, 'hasFocus').mockImplementation(() => looking);
});

afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
  localStorage.clear();
  window.location.hash = '';
});

function Notifying({ items, on }: { items: Items | null; on: boolean }) {
  useNotifications(items, on);
  return null;
}

/// Draws the hook with these items, and gives the way to draw it again with others.
function drawn(items: Items | null, on = true) {
  const container = document.createElement('div');
  const root = createRoot(container);
  act(() => root.render(<Notifying items={items} on={on} />));
  unmounts.push(() => act(() => root.unmount()));
  return (next: Items | null) => act(() => root.render(<Notifying items={next} on={on} />));
}

/// Where the browser keeps the cycles of usage windows it told of, and the reset of the cycle the tests tell of, far
/// from now, and the length of a week.
const TOLD = 'wf-agents.runouts-told';
const CYCLE = 4_000_600_000_000;
const WEEK = 7 * 24 * 3_600_000;

/// A cycle of an account's seven-day window that runs out before it resets, at this reset.
const runout = (resets: number, account = 'work'): Runout => ({
  account,
  window: 'seven_day',
  usedPercent: 52,
  runsOut: CYCLE - 300_000_000,
  resets,
});

/// A wait in the engine's list.
const wait = (key: string, why: string, ends: Wait['ends'] = { kind: 'resume' }): Wait => ({ key, why, ends });

/// The engine's wait for the answer to a question of the work's own, which a number names here.
const question = (n: number, words = `Question ${n}?`): Wait =>
  wait(`answer-q${n}`, words, { kind: 'answer', question: `q${n}`, version: 4 });

/// The fixtures' items, with the work of this item waiting on the owner for these, as the engine's list says.
function withWaits(item: number, waits: Wait[]): Items {
  const items = fixtureItems().items.map((i): Item => (i.number === item ? { ...i, work: keyed({ ...i.work, waits }) } : i));
  return { items, outage: null };
}

/// Each kind the engine's list names, as it gives it.
const KINDS: Wait[] = [
  wait('answer-scope', 'What of scope?', { kind: 'answer', question: 'scope', version: 4 }),
  wait('limit', "The cell's run had 2 returns sent back, which is its limit.", { kind: 'goOn', halt: 4 }),
  wait('limit', 'The cell ran 3 times in a row asking for calls, which is its limit.', { kind: 'letGo', cell: 'implement' }),
  wait('pause', 'The engine paused the work. A round failed.'),
  wait('write-content', '`content` keeps `test = may_merge` from holding.', {
    kind: 'write',
    block: 'content',
    value: 'yes',
  }),
  wait('agents', "The agents' command line cannot run. Not logged in.", { kind: 'outside', what: 'Sign it in again.' }),
];

describe('what waits for the owner in a work', () => {
  it("is counted as the engine's list says, whatever its kind, and nothing it leaves out", () => {
    const work = (fixtureItems().items.find((i) => i.number === 142) as Item).work.number;
    const n = (waits: Wait[]) => heldByWork(withWaits(142, waits).items).get(work) ?? 0;
    for (const w of KINDS) expect(n([w])).toBe(1);
    expect(n(KINDS)).toBe(KINDS.length);
    expect(n([])).toBe(0);
  });

  it('are new where a work holds more of them than before, not where one of several was answered', () => {
    const items = fixtureItems().items;
    expect(newlyHeld(null, items)).toEqual([]);
    const before = heldByWork(items);
    expect(newlyHeld(before, items)).toEqual([]);
    const two = withWaits(142, [question(3), question(4)]).items;
    expect(newlyHeld(before, two).map((i) => i.number)).toEqual([142]);
    // Call 3 answered, call 4 left: nothing new.
    expect(newlyHeld(heldByWork(two), withWaits(142, [question(4)]).items)).toEqual([]);
  });
});

describe("the browser's notifications", () => {
  it('tell of each work that comes to wait for something new once, by its item and what to do, and open that card', () => {
    const draw = drawn(fixtureItems());
    expect(Told.made).toEqual([]);
    draw(withWaits(142, [question(9, 'Keep the width per view?')]));
    expect(Told.made.map((n) => [n.title, n.options.body, n.options.tag, n.options.renotify])).toEqual([
      ['#142: pick an answer', "Keep the panel's width", 'wf-agents-item-142', true],
    ]);
    draw(withWaits(142, [question(9, 'Keep the width per view?')]));
    expect(Told.made).toHaveLength(1);
    act(() => Told.made[0].onclick?.());
    expect(window.location.hash).toBe('#/console/items/142/waits/answer-q9');
    expect(Told.made[0].closed).toBe(true);
  });

  it('tell of each kind by what the owner does to end it, the item as the body, never the cell or the reason, and open its card', () => {
    const draw = drawn(fixtureItems());
    for (const w of KINDS) {
      draw(withWaits(142, [w]));
      draw(withWaits(142, []));
    }
    const ask = wait('answer-long', 'Which way?\n\nThe details.', { kind: 'answer', question: 'long', version: 2 });
    draw(withWaits(142, [ask]));
    expect(Told.made.map((n) => n.title)).toEqual([
      '#142: pick an answer',
      '#142: let it go on past its limit',
      '#142: let it go on past its limit',
      "#142: lift the engine's pause",
      '#142: write content',
      "#142: mend the agents' command line",
      '#142: pick an answer',
    ]);
    for (const n of Told.made) expect(n.options.body).toBe("Keep the panel's width");
    const opens = (w: Wait) => openingOf(withWaits(142, [w]).items.find((i) => i.number === 142) as Item)?.opens;
    for (const w of KINDS) expect(opens(w)).toBe(`#/console/items/142/waits/${w.key}`);
  });

  it('tell of a question the merge waits for by the item, whatever the cell the work waits at or the words of the question', () => {
    const draw = drawn(fixtureItems());
    const merge: Now = {
      kind: 'waits',
      at: 'M1',
      on: [{ kind: 'precondition', test: 'asked = answered', words: 'asked = answered', by: [{ kind: 'owner' }] }],
    };
    const asks = wait('answer-scope', '选哪一种？这件工作改了什么，背景是……', { kind: 'answer', question: 'scope', version: 4 });
    const items = fixtureItems().items.map((i): Item =>
      i.number === 142 ? { ...i, work: keyed({ ...i.work, now: merge, waits: [asks] }) } : i,
    );
    draw({ items, outage: null });
    expect(Told.made.map((n) => [n.title, n.options.body])).toEqual([['#142: pick an answer', "Keep the panel's width"]]);
  });

  it('tell nothing where the list holds nothing, whatever the work does', () => {
    const draw = drawn(fixtureItems());
    const at = (now: Now): Items => {
      const items = fixtureItems().items.map((i): Item => (i.number === 142 ? { ...i, work: keyed({ ...i.work, now, waits: [] }) } : i));
      return { items, outage: null };
    };
    draw(at({ kind: 'stalled', at: 'M2', on: [], by: [], why: 'Nothing new runs `M2`.' }));
    draw(at({ kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null }));
    draw(at({ kind: 'fault', words: 'Two entries at 3' }));
    draw(at({ kind: 'waits', at: 'M1', on: [{ kind: 'outside', source: 'main', cell: 'M1', why: 'w' }] }));
    expect(Told.made).toEqual([]);
  });

  it('tell nothing while the owner looks at the page, or where the browser was given no leave', () => {
    const draw = drawn(fixtureItems());
    // The page is in sight, and has the focus.
    expect(document.visibilityState).toBe('visible');
    looking = true;
    draw(withWaits(142, [question(9)]));
    looking = false;
    Told.permission = 'denied';
    draw(withWaits(142, [question(9), question(10)]));
    expect(Told.made).toEqual([]);
  });

  it("tell once of the engine's batch of pauses each time it begins, which no work waits on the owner for, and open the console", () => {
    const engineStopped = (since: number): InstallationWait => ({
      key: 'batch',
      why: 'The engine paused 2 works when it started, and waits for the owner to let them go on.',
      ends: { kind: 'resume' },
      since,
    });
    const draw = drawn({ items: [], outage: null });
    // What is there at the first reading is old, and the same pause read again is no new one.
    draw({ items: [], outage: null, waits: [engineStopped(5000)] });
    expect(Told.made.map((n) => [n.title, n.options.body, n.options.tag, n.options.renotify])).toEqual([
      [
        'Let the paused works go on',
        'The engine paused 2 works when it started, and waits for the owner to let them go on.',
        'wf-agents-batch',
        true,
      ],
    ]);
    draw({ items: [], outage: null, waits: [engineStopped(5000)] });
    expect(Told.made).toHaveLength(1);
    act(() => Told.made[0].onclick?.());
    expect(window.location.hash).toBe('#/console');
    expect(Told.made[0].closed).toBe(true);
    // The owner let them on, and the engine paused works again as it started again: a new batch, told again.
    draw({ items: [], outage: null, waits: [] });
    draw({ items: [], outage: null, waits: [engineStopped(9000)] });
    expect(Told.made).toHaveLength(2);
  });

  it("count the engine's batch of pauses among what is left in the reminder each hour, and tell nothing of one the page found at its first reading", () => {
    vi.useFakeTimers();
    const waits: InstallationWait[] = [{ key: 'batch', why: 'The engine paused 2 works.', ends: { kind: 'resume' }, since: 5000 }];
    drawn({ items: [], outage: null, waits });
    expect(Told.made).toEqual([]);
    act(() => {
      vi.advanceTimersByTime(AGAIN_MS);
    });
    expect(Told.made.map((n) => [n.title, n.options.body, n.options.tag])).toEqual([
      [waitCount(1), 'Let the paused works go on', 'wf-agents-waits'],
    ]);
    act(() => Told.made[0].onclick?.());
    expect(window.location.hash).toBe('#/console');
  });

  it('tell again each hour how many things are left, while any is, listing the first three by item and what to do', () => {
    vi.useFakeTimers();
    const left = [...heldByWork(fixtureItems().items).values()].reduce((a, b) => a + b, 0);
    expect(left).toBeGreaterThan(0);
    drawn(fixtureItems());
    act(() => {
      vi.advanceTimersByTime(AGAIN_MS);
    });
    // In the words of the bar's count, and the body lists what waits in the order the bar counts it.
    const listed = waitList(fixtureItems().items, []);
    expect(listed).toHaveLength(left);
    expect(Told.made.map((n) => [n.title, n.options.tag, n.options.renotify])).toEqual([
      [waitCount(left), 'wf-agents-waits', true],
    ]);
    const lines = (Told.made[0].options.body ?? '').split('\n');
    expect(lines).toEqual(listed.slice(0, 3).map((l) => l.line));
    for (const l of lines) expect(l).toMatch(/^#\d+ · [a-z]/);
    // A click opens the first of them, at its card.
    expect(listed[0].opens).toMatch(/^#\/console\/items\/\d+\/waits\//);
    act(() => Told.made[0].onclick?.());
    expect(window.location.hash).toBe(listed[0].opens);
  });

  it('list no more than three in the hourly notification, which still counts them all', () => {
    vi.useFakeTimers();
    const items = fixtureItems().items.map((i): Item =>
      i.number === 142 ? { ...i, work: keyed({ ...i.work, waits: [question(1), question(2), question(3), question(4), question(5)] }) } : { ...i, work: keyed({ ...i.work, waits: [] }) },
    );
    drawn({ items, outage: null });
    act(() => {
      vi.advanceTimersByTime(AGAIN_MS);
    });
    expect(Told.made.map((n) => n.title)).toEqual([waitCount(5)]);
    expect(Told.made[0].options.body).toBe(['#142 · pick an answer', '#142 · pick an answer', '#142 · pick an answer'].join('\n'));
  });

  it('name each wait of the installation in the hourly list by what to do, without a number, after the works', () => {
    const waits: InstallationWait[] = [{ key: 'batch', why: 'The engine paused 2 works.', ends: { kind: 'resume' }, since: 5000 }];
    const items = withWaits(142, [question(9), wait('pause', 'The engine paused the work.')]).items.map(
      (i): Item => (i.number === 142 ? i : { ...i, work: keyed({ ...i.work, waits: [] }) }),
    );
    const listed = waitList(items, waits);
    expect(listed.map((l) => l.line)).toEqual(['#142 · pick an answer', "#142 · lift the engine's pause", NOTIFY.installation]);
    expect(listed[listed.length - 1].opens).toBe('#/console');
  });

  it('tell once of an item the owner follows as its work merges, by its item, opening it in the console, and of none not followed, of no cancel and of nothing at the first reading', () => {
    const now = (n: number, to: Now, followed: boolean): Items => {
      const items = fixtureItems().items.map((i): Item =>
        i.number === n ? { ...i, work: keyed({ ...i.work, now: to, followed, waits: [] }) } : i,
      );
      return { items, outage: null };
    };
    const going: Now = { kind: 'next', cell: 'implement' };
    // What has merged at the first reading is old.
    const draw = drawn(now(142, { kind: 'merged', time: 5000 }, true));
    expect(Told.made).toEqual([]);
    draw(now(142, going, true));
    draw(now(142, { kind: 'merged', time: 5000 }, true));
    expect(Told.made.map((n) => [n.title, n.options.body, n.options.tag, n.options.renotify])).toEqual([
      ['#142 merged', "Keep the panel's width", 'wf-agents-done-142', true],
    ]);
    // Read again merged, it is told of no more.
    draw(now(142, { kind: 'merged', time: 5000 }, true));
    expect(Told.made).toHaveLength(1);
    act(() => Told.made[0].onclick?.());
    expect(window.location.hash).toBe('#/console/items/142');
    // An item not followed that merges, and one followed that is cancelled, are told of not at all.
    draw(now(142, going, false));
    draw(now(142, { kind: 'merged', time: 5000 }, false));
    draw(now(142, going, true));
    draw(now(142, { kind: 'cancelled', time: 5000 }, true));
    expect(Told.made).toHaveLength(1);
  });

  it('count no item that is done among what is left in the reminder each hour, which counts only what waits', () => {
    vi.useFakeTimers();
    const none = (to: Now, followed: boolean): Items => ({
      items: fixtureItems().items.map((i): Item => ({
        ...i,
        work: keyed({ ...i.work, waits: [], ...(i.number === 142 ? { now: to, followed } : {}) }),
      })),
      outage: null,
    });
    const draw = drawn(none({ kind: 'next', cell: 'implement' }, true));
    draw(none({ kind: 'merged', time: 5000 }, true));
    expect(Told.made).toHaveLength(1);
    act(() => {
      vi.advanceTimersByTime(AGAIN_MS);
    });
    expect(Told.made).toHaveLength(1);
  });

  it('take an item as done once its work merged since the items were read before, and as no other', () => {
    const items = fixtureItems().items.map((i): Item => ({ ...i, work: { ...i.work, followed: true } }));
    expect(newlyDone(null, items)).toEqual([]);
    const before = mergedByWork(items);
    expect(newlyDone(before, items)).toEqual([]);
    const work = (items.find((i) => i.number === 142) as Item).work.number;
    const merged = items.map((i): Item => (i.number === 142 ? { ...i, work: keyed({ ...i.work, now: { kind: 'merged', time: 5000 } }) } : i));
    expect(newlyDone(before, merged).map((i) => i.number)).toEqual([142]);
    // A work the page did not read before is not taken as having merged since.
    expect(newlyDone(new Map([...before].filter(([n]) => n !== work)), merged)).toEqual([]);
  });

  // The cycles of an account's usage window that run out are told of once each in a browser, by one notification each, at
  // the first reading too, and are kept as told only once shown. Fails where a cycle is told of twice (after it left the
  // list and came back, or after the page was loaded again), not told of at the first reading, or told of with the wrong
  // words or a click that does not open the Settings view.
  it('tell once of each cycle of an account\'s window that comes to run out before it resets, at the first reading too, opening the Settings view, and of no cycle told of before, whether it left the list and came back or the page was loaded again', () => {
    const week = (...runouts: Runout[]): Items => ({ ...fixtureItems(), runouts });
    const draw = drawn(week(runout(CYCLE)));
    expect(Told.made.map((n) => [n.title, n.options.tag, n.options.renotify])).toEqual([
      ['Account work is on pace to use up its seven_day window', `wf-agents-runout-work/seven_day@${CYCLE}`, true],
    ]);
    expect(Told.made[0].options.body).toMatch(/^52% used; at this pace it runs out about \d\d-\d\d \d\d:\d\d, and resets \d\d-\d\d \d\d:\d\d$/);
    act(() => Told.made[0].onclick?.());
    expect(window.location.hash).toBe('#/settings');
    draw(week());
    draw(week(runout(CYCLE)));
    expect(Told.made, 'a cycle that left the list and came back is told of no more').toHaveLength(1);
    draw(week(runout(CYCLE), runout(CYCLE, 'home')));
    expect(Told.made.map((n) => n.title)).toEqual([
      'Account work is on pace to use up its seven_day window',
      'Account home is on pace to use up its seven_day window',
    ]);
    drawn(week(runout(CYCLE), runout(CYCLE, 'home')));
    expect(Told.made, 'a page loaded again tells of no cycle told of before').toHaveLength(2);
    draw(week(runout(CYCLE + WEEK)));
    expect(Told.made, 'the next cycle of the same window is another').toHaveLength(3);
  });

  // What the owner could not see is told of when they leave the page, once, and a cycle is kept as told only then.
  // Fails where a cycle read while the owner looks is lost, told while they look, or told of again when they leave twice.
  it('hold a cycle back while the owner looks at the page, and tell it once when they leave, by the page hidden or by its losing focus', () => {
    const week = (...runouts: Runout[]): Items => ({ ...fixtureItems(), runouts });
    looking = true;
    const draw = drawn(week(runout(CYCLE)));
    expect(Told.made).toEqual([]);
    looking = false;
    act(() => {
      document.dispatchEvent(new Event('visibilitychange'));
    });
    expect(Told.made).toHaveLength(1);
    act(() => {
      window.dispatchEvent(new Event('blur'));
    });
    expect(Told.made, 'told of once').toHaveLength(1);
    looking = true;
    draw(week(runout(CYCLE), runout(CYCLE, 'home')));
    expect(Told.made).toHaveLength(1);
    looking = false;
    act(() => {
      window.dispatchEvent(new Event('blur'));
    });
    expect(Told.made.map((n) => n.title.split(' ')[1])).toEqual(['work', 'home']);
  });

  // Where the browser gives no leave nothing is told and nothing is kept as told, so a cycle is told of once leave is
  // given; a list without it tells nothing. Fails where a cycle is kept as told that was not shown.
  it('keep no cycle as told that was not shown, as where leave to notify is not given, and tell nothing of a list without it', () => {
    const week = (...runouts: Runout[]): Items => ({ ...fixtureItems(), runouts });
    Told.permission = 'denied';
    const draw = drawn(week(runout(CYCLE)));
    expect(Told.made).toEqual([]);
    expect(localStorage.getItem(TOLD)).toBeNull();
    draw(week());
    Told.permission = 'granted';
    draw(week());
    expect(Told.made, 'a list without the cycle').toEqual([]);
    draw(week(runout(CYCLE)));
    expect(Told.made).toHaveLength(1);
  });

  // A browser that keeps nothing cannot keep which cycles it told of, so the page holds them for as long as it is open.
  // Fails where a cycle is told of again at each reading of the items.
  it('tell a cycle once in a page whose browser keeps nothing', () => {
    const refuse = () => {
      throw new Error('the browser keeps nothing here');
    };
    vi.stubGlobal('localStorage', { getItem: refuse, setItem: refuse, removeItem: refuse, clear: refuse, key: refuse, length: 0 });
    const week = (...runouts: Runout[]): Items => ({ ...fixtureItems(), runouts });
    const draw = drawn(week(runout(CYCLE)));
    expect(Told.made).toHaveLength(1);
    draw(week(runout(CYCLE)));
    expect(Told.made, 'the same cycle at the next reading').toHaveLength(1);
    draw(week(runout(CYCLE), runout(CYCLE, 'home')));
    expect(Told.made.map((n) => n.title.split(' ')[1])).toEqual(['work', 'home']);
  });

  // The cycles kept as told are let go of once their reset has passed, so that what is kept does not grow. Fails where an
  // ended cycle stays among them.
  it('let go of the cycles told of whose reset has passed', () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime(CYCLE - WEEK);
    const week = (...runouts: Runout[]): Items => ({ ...fixtureItems(), runouts });
    const draw = drawn(week(runout(CYCLE)));
    expect(JSON.parse(localStorage.getItem(TOLD) ?? 'null')).toEqual([`work/seven_day@${CYCLE}`]);
    vi.setSystemTime(CYCLE + 1000);
    draw(week(runout(CYCLE + WEEK)));
    expect(JSON.parse(localStorage.getItem(TOLD) ?? 'null')).toEqual([`work/seven_day@${CYCLE + WEEK}`]);
    expect(Told.made).toHaveLength(2);
  });

  it('count no window that runs out among what is left in the reminder each hour, which counts only what waits', () => {
    vi.useFakeTimers();
    const none = (runouts: Runout[]): Items => ({
      items: fixtureItems().items.map((i): Item => ({ ...i, work: keyed({ ...i.work, waits: [] }) })),
      outage: null,
      runouts,
    });
    const draw = drawn(none([]));
    draw(none([{ account: 'work', window: 'seven_day', usedPercent: 52, runsOut: 2, resets: 3 }]));
    expect(Told.made).toHaveLength(1);
    act(() => {
      vi.advanceTimersByTime(AGAIN_MS);
    });
    expect(Told.made, 'only the notice of the window, no reminder of what waits').toHaveLength(1);
  });

  it('ask the browser for leave once, at the first click on the page', () => {
    Told.permission = 'default';
    drawn(null);
    expect(Told.asked).toBe(0);
    act(() => {
      window.dispatchEvent(new Event('pointerdown'));
      window.dispatchEvent(new Event('pointerdown'));
    });
    expect(Told.asked).toBe(1);
  });

  it('neither tell nor ask on a page that is not the engine\'s own', () => {
    vi.useFakeTimers();
    Told.permission = 'default';
    const draw = drawn(fixtureItems(), false);
    act(() => {
      window.dispatchEvent(new Event('pointerdown'));
    });
    Told.permission = 'granted';
    draw(withWaits(142, [question(9)]));
    act(() => {
      vi.advanceTimersByTime(AGAIN_MS);
    });
    expect([Told.asked, Told.made.length]).toEqual([0, 0]);
  });
});
