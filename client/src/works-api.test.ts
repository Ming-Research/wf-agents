// What the page sends with every act on an item or a work: who makes it. The engine keeps who did each thing a person
// does, and refuses a request that names nobody, so the page names the owner on each POST, and says no side in the talk
// (the side follows from who makes the request).

import { afterEach, describe, expect, it, vi } from 'vitest';

import { send, sayInTalk } from './works-api';

describe('a request the page makes to act on an item or a work', () => {
  afterEach(() => vi.unstubAllGlobals());

  const stubbed = () => {
    const sent: { path: string; headers: Record<string, string>; body: unknown }[] = [];
    vi.stubGlobal(
      'fetch',
      vi.fn(async (path: string, init: RequestInit) => {
        sent.push({
          path,
          headers: init.headers as Record<string, string>,
          body: JSON.parse(init.body as string),
        });
        return new Response(JSON.stringify({ n: 3 }), { status: 200 });
      }),
    );
    return sent;
  };

  it('names the owner in the header, whatever it sends', async () => {
    const sent = stubbed();
    await send('/api/v1/works/1/acts', { kind: 'pause' });
    await send('/api/v1/items', { title: 'x' });
    expect(sent.map((request) => request.headers['x-wf-actor'])).toEqual(['owner', 'owner']);
  });

  it('says no side in what is said in a talk: the side follows from who says it', async () => {
    const sent = stubbed();
    await sayInTalk(7, { after: 2, text: 'Merge it after the review.' });
    expect(sent).toEqual([
      {
        path: '/api/v1/items/7/talk',
        headers: expect.objectContaining({ 'x-wf-actor': 'owner' }),
        body: { after: 2, text: 'Merge it after the review.' },
      },
    ]);
  });
});
