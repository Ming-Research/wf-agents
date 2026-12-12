// The restart the settings page asks of the engine: the engine answers a restart it takes with 204 and no body, which is
// done, and a refusal with its reason, as every other request of the page is.

import { afterEach, describe, expect, it, vi } from 'vitest';

import { INTERFACE } from './api';

afterEach(() => vi.unstubAllGlobals());

/// Stubs `fetch` with `answer`, and keeps what it was asked.
function stub(answer: () => Response) {
  const asked: { url: string; init: RequestInit | undefined }[] = [];
  vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
    asked.push({ url, init });
    return answer();
  });
  return asked;
}

describe('the restart the settings page asks for', () => {
  it('takes the answer of 204 with no body as done, and sends the choice for the works going on', async () => {
    const asked = stub(() => new Response(null, { status: 204 }));
    await expect(INTERFACE.restart('Held')).resolves.toBeUndefined();
    expect(asked.map((a) => [a.url, a.init?.method, JSON.parse(String(a.init?.body))])).toEqual([
      ['/api/v1/settings/restart', 'POST', { works: 'Held' }],
    ]);
  });

  it("says the engine's reason where it refuses", async () => {
    stub(() => new Response(JSON.stringify({ error: 'the engine is already stopping' }), { status: 409 }));
    await expect(INTERFACE.restart('GoOn')).rejects.toThrow('the engine is already stopping');
  });

  it('says the address and the status where the refusal gives no reason', async () => {
    stub(() => new Response('', { status: 500 }));
    await expect(INTERFACE.restart('GoOn')).rejects.toThrow('/api/v1/settings/restart answered 500');
  });
});
