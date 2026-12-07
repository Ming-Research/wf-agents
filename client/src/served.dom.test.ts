// @vitest-environment happy-dom
// The check that the engine serves the page running: the page is read again where the engine serves a page of another
// entry, once for each entry, and not where the entry is the same, where the page served cannot be read, or where the
// page's own entry is not known. Fails where a page left open across an install is not read again, or is read again and
// again.

import { afterEach, describe, expect, it } from 'vitest';

import { type Served, entryOf, reloadIfServedAnew } from './served';

/// The HTML of a page whose entry module is `entry`, as the build writes `index.html`.
const page = (entry: string) =>
  `<!doctype html><html><head><script type="module" crossorigin src="${entry}"></script>` +
  `<link rel="stylesheet" crossorigin href="/assets/index-a1.css"></head><body><div id="root"></div></body></html>`;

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

afterEach(() => sessionStorage.clear());

describe('the page the engine serves', () => {
  it('names the entry module of a page, and none of a page that loads none', () => {
    expect(entryOf(page('/assets/index-b2.js'))).toBe('/assets/index-b2.js');
    expect(entryOf('<html><head><script src="/plain.js"></script></head></html>')).toBeNull();
  });

  it('reads the page again where the engine serves another entry, once for each entry', async () => {
    const { at, reloads } = check('/assets/index-old.js', '/assets/index-new.js');
    expect(await reloadIfServedAnew(at)).toBe(true);
    expect(reloads).toHaveLength(1);
    // A page that still runs the old entry after it was read again, as one a cache gave, is not read again for it.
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
});
