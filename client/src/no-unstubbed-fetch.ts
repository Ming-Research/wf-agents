// Run before every test of the unit project (`setupFiles` in `vite.config.ts`), in Node and in happy-dom alike: a request
// a test sends that the test did not stub goes to a server that is not there. It is refused here, and the test fails
// naming the address, so that a page drawn in a test never reads from the network by chance: the read fails later, as
// a refused connection, where nothing says which test sent it. A test that needs a response stubs `fetch` itself
// (`vi.stubGlobal('fetch', ...)`), which replaces this one for the test. A request sent while no test is running is
// refused all the same, and is not said.

import { afterEach, beforeEach } from 'vitest';

let unstubbed: string[] = [];

/// The requests sent since the last call that the test did not stub, each as its method and address; and forgets them.
export function takeUnstubbed(): string[] {
  const sent = unstubbed;
  unstubbed = [];
  return sent;
}

function refuse(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
  const address = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
  // default: `fetch` sends a GET where the request names no method, so that is the method this request has.
  unstubbed.push(`${init?.method ?? 'GET'} ${address}`);
  return Promise.reject(new TypeError(`${address}: the test sent a request it did not stub`));
}

beforeEach(() => {
  unstubbed = [];
  globalThis.fetch = refuse;
});

afterEach(() => {
  const sent = takeUnstubbed();
  if (sent.length > 0) throw new Error(`the test sent requests it did not stub: ${sent.join(', ')}`);
});
