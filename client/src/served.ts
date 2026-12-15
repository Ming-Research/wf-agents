// The page the engine serves now, against the one running in this tab: a page left open across an install of the engine
// would read answers its code does not know, such as a state it has no words for or a history given by part, so it is
// read again where the engine serves another (decision a-page-left-open-across-an-install-reloads-itself). The engine
// names the page's code by the entry module `index.html` loads, a file named by its content, which changes exactly when
// the code does: a page whose code is the same knows every answer the one served would.
//
// The page is read again at once only where that cuts nothing the owner is doing: in a tab they do not see, or where no
// box they type in has the focus; else once the focus leaves the box or the tab is hidden. A reload keeps what any
// reload keeps: what each box holds, which it writes at each change (principle typed-words-are-kept), and where the
// item's window stands, which it writes in the history record as the page is left (decision
// the-windows-place-is-kept-in-the-history-record). A confirmation asked, an option picked and the map's view are not
// kept, as at any reload.

import { useSyncExternalStore } from 'react';

import { SERVED_FAULT } from './words';

/// The key under which the tab keeps the entry it was read again for last.
const RELOADED_FOR = 'wf-agents.reloaded-for';

/// The entry module of a page: the `src` of its first module script; none where it names none.
function entryIn(page: ParentNode): string | null {
  // default: a page that loads no module script names no entry, which no check reads the page again for.
  return page.querySelector('script[type="module"][src]')?.getAttribute('src') ?? null;
}

/// The entry module of a page as its HTML names it ([`entryIn`]).
export function entryOf(html: string): string | null {
  return entryIn(new DOMParser().parseFromString(html, 'text/html'));
}

/// The kinds of `input` the owner types words in; a check box, a button or a slider takes no words.
const TYPED = new Set(['text', 'search', 'email', 'url', 'tel', 'password', 'number']);

/// Whether a reload now would cut what the owner is typing: in a tab they see, a box they type in has the focus. A
/// composition of an input method goes on only in such a box, and ends as the focus leaves it.
export function typing(doc: Document): boolean {
  if (doc.visibilityState === 'hidden') return false;
  const el = doc.activeElement;
  if (!(el instanceof HTMLElement)) return false;
  if (el.isContentEditable) return true;
  if (el instanceof HTMLTextAreaElement) return !el.readOnly && !el.disabled;
  if (el instanceof HTMLInputElement) return TYPED.has(el.type) && !el.readOnly && !el.disabled;
  return false;
}

/// Runs `reload` at once where the owner is not typing ([`typing`]), else once they are not: as the focus leaves the
/// box, read in the task after, where the focus has come to rest, or as the tab is hidden. It runs once.
export function reloadWhenQuiet(reload: () => void, doc: Document = document): void {
  if (!typing(doc)) {
    reload();
    return;
  }
  let done = false;
  const again = () =>
    setTimeout(() => {
      if (done || typing(doc)) return;
      done = true;
      doc.removeEventListener('focusout', again, true);
      doc.removeEventListener('visibilitychange', again);
      reload();
    }, 0);
  doc.addEventListener('focusout', again, true);
  doc.addEventListener('visibilitychange', again);
}

/// What a check of the page served needs: the entry of the page running, the HTML of the page the engine serves now,
/// and the reading of the page again.
export interface Served {
  running: string | null;
  read: () => Promise<string>;
  reload: () => void;
}

/// The page running in this document, the page the engine serves at its root, and the browser's reload once the owner
/// is not typing.
export function servedHere(): Served {
  return {
    // A page drawn with no document, as in a test run in Node, runs no entry known.
    running: typeof document === 'undefined' ? null : entryIn(document),
    read: async () => {
      const answer = await fetch('/', { cache: 'no-store' });
      if (!answer.ok) throw new Error(SERVED_FAULT.notServed(answer.status));
      return answer.text();
    },
    reload: () => reloadWhenQuiet(() => window.location.reload()),
  };
}

function readKept(): string | null {
  try {
    return sessionStorage.getItem(RELOADED_FOR);
  } catch { // default: a tab that cannot read what it keeps has no mark; keeping one fails too: no reload
    return null;
  }
}

/// Keeps the mark of the entry the tab is read again for; says whether it is kept.
function keep(entry: string): boolean {
  try {
    sessionStorage.setItem(RELOADED_FOR, entry);
    return sessionStorage.getItem(RELOADED_FOR) === entry;
  } catch { // default: a tab that keeps nothing could not tell its next check of its reload: no reload
    return false;
  }
}

/// The entry a reload was asked for in this document and waits for the owner, so that a check meanwhile asks no other.
let asked: string | null = null;
/// Whether the tab runs a page older than the one the engine serves and was not brought to it: read again for it once
/// already, or not read again because it could not keep the mark that stops a reload from coming again and again.
let old = false;
const watching = new Set<() => void>();

function setOld(now: boolean) {
  if (old === now) return;
  old = now;
  [...watching].forEach((tell) => tell());
}

/// Reads the page the engine serves now and reads this one again where the entry it loads is another than the one
/// running, once for each entry served: a page that still runs another entry after it was read again for this one, as
/// one a cache gave, is not read again, and says so ([`useStillOld`]); nor is one whose tab cannot keep the mark that
/// says it was. A page whose entry is not known is not read again. Gives whether it asked for the reload.
export async function reloadIfServedAnew(served: Served = servedHere()): Promise<boolean> {
  if (served.running === null) return false;
  let html: string;
  try {
    html = await served.read();
  } catch { // default: a page that cannot be read now is checked again at the next opening of the stream of changes
    return false;
  }
  const entry = entryOf(html);
  if (entry === null || entry === served.running) {
    setOld(false);
    return false;
  }
  if (asked === entry) return false;
  if (readKept() === entry || !keep(entry)) {
    setOld(true);
    return false;
  }
  asked = entry;
  served.reload();
  return true;
}

/// Whether this tab runs a page older than the one the engine serves, which reading it again did not bring.
export function useStillOld(): boolean {
  return useSyncExternalStore(
    (tell) => {
      watching.add(tell);
      return () => watching.delete(tell);
    },
    () => old,
  );
}

/// Forgets what this document asked and found, as a page read anew holds nothing of it: for the tests.
export function forgetServed() {
  asked = null;
  setOld(false);
}
