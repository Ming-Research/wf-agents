// What the page sends with every act on an item or a work: who makes it. The engine keeps who did each thing a person
// does, and refuses a request that names nobody, so the page names the owner on each POST. That the page says no side in
// the talk is held by the type of what `sayInTalk` takes, which has no side, and by the engine's refusal of a body that
// names one (`routes::actors::a_talk_message_that_names_a_side_is_refused`).

import { afterEach, describe, expect, it, vi } from 'vitest';

import { send } from './works-api';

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
    await send('/api/v1/works/1/acts', { kind: 'cancel', why: 'Joined into #2' });
    await send('/api/v1/items', { title: 'x' });
    expect(sent.map((request) => request.headers['x-wf-actor'])).toEqual(['owner', 'owner']);
  });
});
