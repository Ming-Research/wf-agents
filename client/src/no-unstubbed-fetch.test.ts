// A request a test sends that it did not stub is refused and fails the test, naming the address
// (`no-unstubbed-fetch.ts`, in the unit project's `setupFiles`); a request the test stubbed is the test's own.

import { describe, expect, it, vi } from 'vitest';

import { takeUnstubbed } from './no-unstubbed-fetch';

describe('a request in a test of the page', () => {
  it('is refused where the test did not stub it, and said with its method and address', async () => {
    await expect(fetch('/api/v1/projects', { method: 'HEAD' })).rejects.toThrow('the test sent a request it did not stub');
    await expect(fetch('/api/v1/items')).rejects.toThrow('/api/v1/items');
    // Taking them is what the check after each test does: nothing is left for it, or this test would fail.
    expect(takeUnstubbed()).toEqual(['HEAD /api/v1/projects', 'GET /api/v1/items']);
    expect(takeUnstubbed()).toEqual([]);
  });

  it('is the test’s own where it stubbed fetch, and is not said', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => new Response('', { status: 404 })),
    );
    try {
      expect((await fetch('/api/v1/projects', { method: 'HEAD' })).status).toBe(404);
      expect(takeUnstubbed()).toEqual([]);
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
