// The browser's notifications of what waits on the owner, as the engine's one list of it says (principle
// one-count-of-what-waits), and apart from it, of each item the owner follows whose work merged since the items were
// read before. Each says what to do, or what happened, in its title, and which thing it is about in its body, since a
// system notification shows one line of title and a few of body, and the first words are the ones seen:
//
// - A work that waits for more than when the items were read before is told of once, by its item: the title is the
//   item's number and what the owner does that ends its latest wait (`actionOf`), the body the item's title, and a
//   click opens the console on the item at the card of that wait.
// - What the whole installation waits on the owner for, which no work does, is told of once each time it begins: the
//   title is what to do, the body the engine's sentence of why, and a click opens the console, where the bar holds the
//   control that ends it.
// - An item the owner follows whose work merged is told of once: the title is its number and that it merged, the body
//   its title, and a click opens it in the console. No other item's, and no cancel.
// - An account whose usage window runs out before it resets, at the pace the account has used it in this cycle, is told
//   of once for each cycle: the title names the account and the window, the body how much is used and when it runs out
//   and resets, and a click opens the Settings view, where the account's row is marked. It is no wait: the bar's count
//   and the hourly notification do not hold it. The cycles told of are kept in this browser, and a cycle is kept only
//   once a notification of it was shown: one the owner did not see because they were looking at the page, or because
//   leave was not given, is told of when the page is left, or when the list is read again, while the engine's list holds
//   it, and none is told of twice, whatever the page's reloading or the engine's restart.
// - While anything waits, the owner is told again each hour how many things wait, in the bar's words: the body lists
//   the first three, each by its item's number and what to do, and a click opens the first of them. It counts what
//   waits alone, which a merged item does not.
//
// A notification that takes the place of one before it alerts again. The page asks the browser for leave once, at the
// owner's first click on it as browsers want, and never again whatever the answer; it tells nothing while the owner
// looks at the page, and nothing at all, nor asks, on a page that is not the engine's own (`on`).

import { useEffect, useRef } from 'react';

import { read, write } from './kept';
import { hashOf } from './route';
import type { InstallationWait, Item, Items, Runout } from './works-api';
import { type Ends, type Wait, installationWaits, targetOf, waitsOf } from './works/waiting';
import { ENDS_WORDS, NOTIFY, clock, itemName, plain, waitCount } from './works/words';

/// What the owner does that ends a wait, as a notification says it.
export function actionOf(ends: Ends): string {
  switch (ends.kind) {
    case 'answer':
    case 'itemAnswer':
      return ENDS_WORDS.answer.action;
    case 'goOn':
      return ENDS_WORDS.goOn.action;
    case 'releaseExchange':
      return ENDS_WORDS.releaseExchange.action;
    case 'letGo':
      return ENDS_WORDS.letGo.action;
    case 'write':
      return ENDS_WORDS.write.action(ends.block);
    case 'resume':
      return ENDS_WORDS.resume.action;
    case 'ownerPause':
      return ENDS_WORDS.ownerPause.action;
    case 'outside':
      return ENDS_WORDS.outside.action;
  }
}

/// Where this browser keeps that the page asked for leave.
const ASKED = 'wf-agents.notifications-asked';

/// Where this browser keeps the cycles of usage windows it told of, as a list of their keys.
const RUNOUTS_TOLD = 'wf-agents.runouts-told';

/// How often the owner is told again of what is left, while anything is.
export const AGAIN_MS = 60 * 60 * 1000;

/// Whether the browser has notifications at all.
const can = (): boolean => typeof window !== 'undefined' && 'Notification' in window;

/// Asks the browser once for leave to notify, at the owner's first click on the page; nothing where it was asked before
/// in this browser, or answered. Gives what stops waiting for the click.
function askOnce(): (() => void) | undefined {
  if (!can() || Notification.permission !== 'default') return undefined;
  try {
    if (window.localStorage.getItem(ASKED) !== null) return undefined;
  } catch { // default: a browser that keeps nothing is asked each time the page opens, at most once
    // A browser that keeps nothing is asked each time the page opens, at most once.
  }
  const ask = () => {
    try {
      window.localStorage.setItem(ASKED, String(Date.now()));
    } catch { // default: a browser that refuses the mark keeps it only where it lets it be
      // Kept only where the browser lets it be.
    }
    // default: a permission refused, or not asked, leaves the page telling nothing, as the comment below says.
    Notification.requestPermission().catch(() => {
      // Refused or not asked: the page tells nothing.
    });
  };
  window.addEventListener('pointerdown', ask, { once: true });
  return () => window.removeEventListener('pointerdown', ask);
}

/// Whether the owner looks at the page now.
export const looking = (): boolean => document.visibilityState === 'visible' && document.hasFocus();

/// How many things wait for the owner in each work, by the work's number, for those that wait for any: the engine's
/// list, which the bar's count and the cards read.
export function heldByWork(items: Item[]): Map<number, number> {
  const out = new Map<number, number>();
  for (const i of items) {
    const n = waitsOf(i.work).length;
    if (n > 0) out.set(i.work.number, n);
  }
  return out;
}

/// The items whose works wait for the owner for more than they did before; none at the first reading (`before` none),
/// when everything is old. Something answered among others is no new one.
export function newlyHeld(before: Map<number, number> | null, items: Item[]): Item[] {
  if (before === null) return [];
  // default: an item not held before counts as 0 before, which is what makes it newly held.
  return items.filter((i) => waitsOf(i.work).length > (before.get(i.work.number) ?? 0));
}

/// What names a wait of the installation for as long as it stands: its key and since when it has stood, so that one that
/// ends and begins again is told of again.
export const waitId = (w: Pick<InstallationWait, 'key' | 'since'>): string => `${w.key}@${w.since}`;

/// The waits of the installation that are new since `known` was read; none at the first reading (`known` none), when
/// everything is old.
export function newInstallationWaits(known: ReadonlySet<string> | null, waits: InstallationWait[]): InstallationWait[] {
  if (known === null) return [];
  return waits.filter((w) => !known.has(waitId(w)));
}

/// What a notification of an item opens: the item in the console, at the card of its latest wait.
export function openingOf(item: Item): { wait: Wait; opens: string } | null {
  const waits = waitsOf(item.work);
  const wait = waits[waits.length - 1];
  return wait === undefined ? null : { wait, opens: hashOf(targetOf(item, wait)) };
}

/// A thing that waits on the owner as the hourly notification lists it: a line of words, and what a click on it opens.
export interface Listed {
  line: string;
  opens: string;
}

/// Everything that waits on the owner, in the order the bar counts it: each item's waits, items in the list's order,
/// then the installation's. The hourly notification counts them, lists the first three and opens the first.
export function waitList(items: Item[], installation: InstallationWait[]): Listed[] {
  const out: Listed[] = [];
  for (const i of items) {
    for (const w of waitsOf(i.work)) {
      out.push({ line: `${itemName(i.number)} · ${actionOf(w.ends)}`, opens: hashOf(targetOf(i, w)) });
    }
  }
  out.push(...installation.map((): Listed => ({ line: NOTIFY.installation, opens: '#/console' })));
  return out;
}

/// How many things the hourly notification lists in its body.
const LISTED = 3;

/// Whether each work had merged when the items were read, by the work's number.
export function mergedByWork(items: Item[]): Map<number, boolean> {
  return new Map(items.map((i) => [i.work.number, i.work.now.kind === 'merged']));
}

/// The items the owner follows whose works had not merged when the items were read before, `before`, and have now;
/// none at the first reading (`before` none), when everything is old, and none for an item not read before.
export function newlyDone(before: ReadonlyMap<number, boolean> | null, items: Item[]): Item[] {
  if (before === null) return [];
  return items.filter(
    (i) => i.work.followed === true && i.work.now.kind === 'merged' && before.get(i.work.number) === false,
  );
}

/// What a notification of an item the owner follows that is done says, and what it opens: the item in the console.
export function doneOf(item: Item): { title: string; body: string; opens: string } {
  return {
    title: NOTIFY.merged(item.number),
    body: item.title,
    opens: hashOf({ view: 'console', item: item.number }),
  };
}

/// What names a cycle of an account's window: the account, the window and the reset that names the cycle.
export const runoutId = (r: Pick<Runout, 'account' | 'window' | 'resets'>): string =>
  `${r.account}/${r.window}@${r.resets}`;

/// The keys of these cycles whose reset is after `now`: the cycles that ended are let go of, so that what is kept does
/// not grow.
const live = (keys: Iterable<unknown>, now: number): Set<string> =>
  new Set(
    [...keys].filter(
      (k): k is string => typeof k === 'string' && Number(k.slice(k.lastIndexOf('@') + 1)) > now,
    ),
  );

/// The keys of the cycles this browser told of, as it kept them, whose reset is after `now`.
export function toldRunouts(now: number): Set<string> {
  const kept = read(RUNOUTS_TOLD);
  if (kept === null) return new Set();
  try {
    const keys: unknown = JSON.parse(kept);
    return Array.isArray(keys) ? live(keys, now) : new Set();
  } catch { // default: what cannot be read is taken as nothing told, so that the owner is told once more, never none
    return new Set();
  }
}

/// The usage windows that run out and that `told` does not hold.
export function newRunouts(told: ReadonlySet<string>, runouts: Runout[]): Runout[] {
  return runouts.filter((r) => !told.has(runoutId(r)));
}

/// What a notification of a window that runs out says, and what it opens: the Settings view, where the account's row is.
export function runoutOf(r: Runout): { title: string; body: string; opens: string } {
  return {
    title: NOTIFY.runout(r.account, r.window),
    body: NOTIFY.runoutBody(r.usedPercent, clock(r.runsOut), clock(r.resets)),
    opens: hashOf({ view: 'settings' }),
  };
}

/// A notification that takes the place of one with its tag, and alerts again as it does.
function tell(title: string, body: string, tag: string, opens: string) {
  const options: NotificationOptions & { renotify: boolean } = { body, tag, renotify: true };
  const n = new Notification(title, options);
  n.onclick = () => {
    window.focus();
    window.location.hash = opens;
    n.close();
  };
}

/// Tells of each cycle of the usage windows that run out that this browser has not told of, by one notification each,
/// and keeps it as told, in the browser and in `here`, which holds them for this page where the browser keeps nothing;
/// nothing where the browser cannot notify, leave was not given, or the owner looks at the page, in which case nothing
/// is kept as told, so that it is told when the page is left or the list is read again.
function tellRunouts(runouts: Runout[], here: Set<string>): void {
  if (runouts.length === 0 || !can() || Notification.permission !== 'granted' || looking()) return;
  const now = Date.now();
  const told = new Set([...toldRunouts(now), ...live(here, now)]);
  const fresh = newRunouts(told, runouts);
  if (fresh.length === 0) return;
  for (const r of fresh) {
    const { title, body, opens } = runoutOf(r);
    tell(title, body, `wf-agents-runout-${runoutId(r)}`, opens);
    told.add(runoutId(r));
  }
  here.clear();
  for (const key of told) here.add(key);
  write(RUNOUTS_TOLD, JSON.stringify([...told]));
}

/// Tells the owner, by the browser's notifications, of each work that newly waits on them, as the items are read
/// again, and again each hour how many things are left, while any is; on a page that is not the engine's own (`on`
/// false), nothing.
export function useNotifications(items: Items | null, on: boolean): void {
  const before = useRef<Map<number, number> | null>(null);
  const merged = useRef<Map<number, boolean> | null>(null);
  const known = useRef<Set<string> | null>(null);
  const standing = useRef<Runout[]>([]);
  const toldHere = useRef(new Set<string>());
  const listed = useRef<Listed[]>([]);
  useEffect(() => (on ? askOnce() : undefined), [on]);
  useEffect(() => {
    if (!on || items === null) return;
    // default: a page's own made-up items may leave `runouts` out, as none.
    const runouts = items.runouts ?? [];
    standing.current = runouts;
    tellRunouts(runouts, toldHere.current);
    const fresh = newlyHeld(before.current, items.items);
    const done = newlyDone(merged.current, items.items);
    const installation = installationWaits(items);
    const freshInstallation = newInstallationWaits(known.current, installation);
    before.current = heldByWork(items.items);
    merged.current = mergedByWork(items.items);
    known.current = new Set(installation.map(waitId));
    listed.current = waitList(items.items, installation);
    if (
      (fresh.length === 0 && freshInstallation.length === 0 && done.length === 0) ||
      !can() ||
      Notification.permission !== 'granted' ||
      looking()
    )
      return;
    for (const w of freshInstallation) {
      tell(NOTIFY.installation, plain(w.why), `wf-agents-${w.key}`, '#/console');
    }
    for (const i of fresh) {
      const opening = openingOf(i);
      if (opening === null) continue;
      tell(
        NOTIFY.titled(i.number, actionOf(opening.wait.ends)),
        i.title,
        `wf-agents-item-${i.number}`,
        opening.opens,
      );
    }
    for (const i of done) {
      const { title, body, opens } = doneOf(i);
      tell(title, body, `wf-agents-done-${i.number}`, opens);
    }
  }, [items, on]);
  useEffect(() => {
    if (!on) return;
    // The owner leaves the page: what was held back while they looked is told now.
    const left = () => tellRunouts(standing.current, toldHere.current);
    document.addEventListener('visibilitychange', left);
    window.addEventListener('blur', left);
    return () => {
      document.removeEventListener('visibilitychange', left);
      window.removeEventListener('blur', left);
    };
  }, [on]);
  useEffect(() => {
    if (!on) return;
    const timer = setInterval(() => {
      const list = listed.current;
      if (list.length === 0 || !can() || Notification.permission !== 'granted' || looking()) return;
      const body = list.slice(0, LISTED).map((l) => l.line).join('\n');
      tell(waitCount(list.length), body, 'wf-agents-waits', list[0].opens);
    }, AGAIN_MS);
    return () => clearInterval(timer);
  }, [on]);
}
