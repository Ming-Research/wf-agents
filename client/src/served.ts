// The page the engine serves now, against the one running in this tab: a page left open across an install of the engine
// would read answers its code does not know, such as a state it has no words for or a history given by part, so it is
// read again where the engine serves another (decision a-page-left-open-across-an-install-reloads-itself). The engine
// names the page's code by the entry module `index.html` loads, a file named by its content, which changes exactly when
// the code does: a page whose code is the same knows every answer the one served would. What the owner typed and where
// the item's window stands are kept as the page keeps them at any reload: each box writes what it holds at each change
// (principle typed-words-are-kept), and the window writes its place in the history record as the page is left
// (decision the-windows-place-is-kept-in-the-history-record).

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

/// What a check of the page served needs: the entry of the page running, the HTML of the page the engine serves now,
/// and the reading of the page again.
export interface Served {
  running: string | null;
  read: () => Promise<string>;
  reload: () => void;
}

/// The page running in this document, the page the engine serves at its root, and the browser's reload.
export function servedHere(): Served {
  return {
    // A page drawn with no document, as in a test run in Node, runs no entry known.
    running: typeof document === 'undefined' ? null : entryIn(document),
    read: async () => {
      const answer = await fetch('/', { cache: 'no-store' });
      if (!answer.ok) throw new Error(`the page was not served: ${answer.status}`);
      return answer.text();
    },
    reload: () => window.location.reload(),
  };
}

function readKept(): string | null {
  try {
    return sessionStorage.getItem(RELOADED_FOR);
  } catch { // default: a tab that keeps nothing reads again for every entry served, as for the first
    return null;
  }
}

function keep(entry: string) {
  try {
    sessionStorage.setItem(RELOADED_FOR, entry);
  } catch { // default: a tab that keeps nothing reads again for the entry once more at the next check
    // Not kept.
  }
}

/// Reads the page the engine serves now and reads this one again where the entry it loads is another than the one
/// running, once for each entry served: a page that still runs another entry after it was read again for this one, as
/// one a cache gave, is not read again and again. A page whose entry is not known is not read again. Gives whether it
/// asked for the reload.
export async function reloadIfServedAnew(served: Served = servedHere()): Promise<boolean> {
  if (served.running === null) return false;
  let html: string;
  try {
    html = await served.read();
  } catch { // default: a page that cannot be read now is checked again at the next opening of the stream of changes
    return false;
  }
  const entry = entryOf(html);
  if (entry === null || entry === served.running || readKept() === entry) return false;
  keep(entry);
  served.reload();
  return true;
}
