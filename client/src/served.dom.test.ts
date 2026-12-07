// @vitest-environment happy-dom
// The check that the engine serves the page running: the page is read again where the engine serves a page of another
// entry, once for each entry, and only once the owner is not typing; not where the entry is the same, where the page
// served cannot be read, where the page's own entry is not known, or where the tab cannot keep the mark of its reload;
// and a tab still on the old page after its one reload says so. Fails where a page left open across an install is not
// read again, is read again and again, or is read again under the owner's typing.

import { afterEach, describe, expect, it, vi } from 'vitest';

import { type Served, entryOf, forgetServed, reloadIfServedAnew, reloadWhenQuiet, servedHere } from './served';

/// The HTML of a page whose entry module is `entry`, as the build writes `index.html`.
const page = (entry: string) =>
  `<!doctype html><html><head><script type="module" crossorigin src="${entry}"></script></head>` +
  `<body><div id="root"></div></body></html>`;

/// A check of a page running `running`, the engine serving `served` (or failing to), and how often it was read again.
function check(running: string | null, served: string | Error) {
  const reloads: number[] = [];
  const at: Served = {
    running,
    read: () => (served instanceof Error ? Promise.reject(served) : Promise.resolve(page(served))),
    reload: () => reloads.push(1),
  };
  return { at, reloads };
}

/// The task after this one, where what waits for the focus to come to rest runs.
const nextTask = () => new Promise<void>((done) => setTimeout(done, 0));

afterEach(() => {
  vi.unstubAllGlobals();
  sessionStorage.clear();
  forgetServed();
  document.body.innerHTML = '';
  document.head.innerHTML = '';
});

describe('the page the engine serves', () => {
  it('names the entry module of a page, and none of a page that loads none', () => {
    expect(entryOf(page('/assets/index-b2.js'))).toBe('/assets/index-b2.js');
    expect(entryOf('<html><head><script src="/plain.js"></script></head></html>')).toBeNull();
  });

  it('reads the page again where the engine serves another entry, once for each entry, and says a tab still on the old page after it', async () => {
    const { at, reloads } = check('/assets/index-old.js', '/assets/index-new.js');
    expect(await reloadIfServedAnew(at)).toBe(true);
    expect(reloads).toHaveLength(1);
    // Checked again while the reload waits for the owner: no other is asked.
    expect(await reloadIfServedAnew(at)).toBe(false);
    expect(reloads).toHaveLength(1);
    // The page read anew still runs the old entry, as one a cache gave: it is not read again for it, and is old.
    forgetServed();
    expect(await reloadIfServedAnew(at)).toBe(false);
    expect(reloads).toHaveLength(1);
    // Another install, another entry: read again once more.
    const next = check('/assets/index-old.js', '/assets/index-next.js');
    expect(await reloadIfServedAnew(next.at)).toBe(true);
    expect(next.reloads).toHaveLength(1);
  });

  it('does not read the page again where the entry is the same, the page served cannot be read, or its own is not known', async () => {
    const same = check('/assets/index-old.js', '/assets/index-old.js');
    expect(await reloadIfServedAnew(same.at)).toBe(false);
    const failing = check('/assets/index-old.js', new Error('the engine is starting'));
    expect(await reloadIfServedAnew(failing.at)).toBe(false);
    const unknown = check(null, '/assets/index-new.js');
    expect(await reloadIfServedAnew(unknown.at)).toBe(false);
    expect([...same.reloads, ...failing.reloads, ...unknown.reloads]).toHaveLength(0);
  });

  // A tab that cannot keep the mark of its reload could not tell its next check that it was read again, and a cache
  // that gives the old page would have it read again and again.
  it('does not read the page again where the tab cannot keep the mark of its reload', async () => {
    vi.stubGlobal('sessionStorage', {
      getItem: () => null,
      setItem: () => {
        throw new Error('the storage is full');
      },
    });
    const { at, reloads } = check('/assets/index-old.js', '/assets/index-new.js');
    expect(await reloadIfServedAnew(at)).toBe(false);
    expect(reloads).toHaveLength(0);
  });

  it('reads the page served at the root with the cache bypassed, and the entry of the page running', async () => {
    const script = document.createElement('script');
    script.type = 'module';
    script.src = '/assets/index-here.js';
    document.head.append(script);
    const asked: [string, RequestInit | undefined][] = [];
    let status = 200;
    vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
      asked.push([url, init]);
      return Promise.resolve(new Response(page('/assets/index-there.js'), { status }));
    });
    const here = servedHere();
    expect(here.running).toBe('/assets/index-here.js');
    expect(await here.read()).toBe(page('/assets/index-there.js'));
    expect(asked).toEqual([['/', { cache: 'no-store' }]]);
    status = 503;
    await expect(here.read()).rejects.toThrow('503');
  });
});

describe('the reload of a page served anew', () => {
  /// A box the owner types in, in the page.
  const box = () => {
    const b = document.createElement('textarea');
    document.body.append(b);
    return b;
  };

  it('reads the page again at once where no box the owner types in has the focus', () => {
    const button = document.createElement('button');
    document.body.append(button);
    button.focus();
    const reload = vi.fn();
    reloadWhenQuiet(reload);
    expect(reload).toHaveBeenCalledTimes(1);
  });

  it('waits while the owner types, as the focus goes from box to box, and reads the page again once it leaves them', async () => {
    const [one, two] = [box(), box()];
    one.focus();
    const reload = vi.fn();
    reloadWhenQuiet(reload);
    expect(reload).not.toHaveBeenCalled();
    two.focus();
    await nextTask();
    expect(reload).not.toHaveBeenCalled();
    two.blur();
    await nextTask();
    expect(reload).toHaveBeenCalledTimes(1);
    // Once read again, it is not asked for again.
    one.focus();
    one.blur();
    await nextTask();
    expect(reload).toHaveBeenCalledTimes(1);
  });

  it('reads the page again in a tab the owner does not see, at once or as it is hidden', async () => {
    const typed = box();
    const told = new Map<string, () => void>();
    let seen: DocumentVisibilityState = 'hidden';
    const tab = {
      get visibilityState() {
        return seen;
      },
      activeElement: typed,
      addEventListener: (kind: string, on: () => void) => told.set(kind, on),
      removeEventListener: (kind: string) => told.delete(kind),
    } as unknown as Document;
    const atOnce = vi.fn();
    reloadWhenQuiet(atOnce, tab);
    expect(atOnce).toHaveBeenCalledTimes(1);
    seen = 'visible';
    const later = vi.fn();
    reloadWhenQuiet(later, tab);
    expect(later).not.toHaveBeenCalled();
    seen = 'hidden';
    told.get('visibilitychange')?.();
    await nextTask();
    expect(later).toHaveBeenCalledTimes(1);
  });
});
