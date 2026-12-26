// The architect's remark on a question's card, in a real browser (Chromium), in light and in dark: a line above it and
// one below it, in the colour of the card's own frame, whether the question holds the work, may be answered ahead or is
// answered, with the remark between the options and the buttons; and the text of one on an earlier version muted. The
// colours come from a property the card's class sets, which a stand-in for the browser does not work out.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import { outlineOf } from '../testing';
import { FIXTURES, SourceContext } from '../works/source';
import { TALK_WORDS } from '../works/words';
import type { Item, Question, TalkMessage, WorkPage } from '../works-api';
import { FLOW, fixtureItems } from './fixtures';
import { ItemPanel } from './ItemWindow';
import { talkOf } from './talk';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  document.documentElement.removeAttribute('data-theme');
  localStorage.clear();
});

const question = (name: string, o: Partial<Question> = {}): Question => ({
  name,
  cell: 'research',
  version: 2,
  engine: false,
  waits: false,
  withdrawn: null,
  ask: `What of ${name}?`,
  options: [
    { does: 'Keep it', follows: 'Nothing changes' },
    { does: 'Drop it', follows: 'The plan is shorter' },
  ],
  recommends: 1,
  answer: null,
  remark: { version: 2, at: Date.now(), text: 'Take 1: it changes less.' },
  ...o,
});

/// The window of an item whose work waits for the answer to the question `holds`, drawn as the console draws it, its
/// work having these questions.
function draw(questions: Question[], said: Omit<TalkMessage, 'answered'>[] = []): HTMLElement {
  const i = fixtureItems().items.find((x) => x.number === 12) as Item;
  const item: Item = {
    ...i,
    work: {
      ...i.work,
      talked: said.length,
      now: { kind: 'waits', at: 'research', on: [{ kind: 'answer', question: 'holds' }] },
      waits: [{ key: 'answer-holds', why: 'What of holds?', ends: { kind: 'answer', question: 'holds', version: 2 } }],
    },
  };
  const page: WorkPage = {
    summary: item.work,
    title: item.title,
    level: item.level,
    project: item.project,
    record: 1,
    dependencies: { on: [], by: [] },
    outline: outlineOf(FLOW),
    flow: FLOW,
    cells: [],
    blocks: [],
    steps: [],
    questions,
    speaking: [],
  };
  const host = document.createElement('div');
  host.className = 'console';
  document.body.append(host);
  const root = createRoot(host);
  flushSync(() =>
    root.render(
      <SourceContext.Provider value={FIXTURES}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={async () => null}
            loadTalk={async (n) => talkOf(n, '', null, said)}
            sayInTalk={async () => null}
            onTitle={() => undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  unmount = () => flushSync(() => root.unmount());
  return host;
}

/// The card of the question of this name, once it is drawn, which it is once the texts that may point to it are read.
async function cardOf(host: HTMLElement, name: string): Promise<HTMLElement> {
  const found = () => host.querySelector<HTMLElement>(`.cw-choice[data-wait="answer-${name}"]`);
  await expect.poll(found).not.toBeNull();
  return found() as HTMLElement;
}

describe("the architect's remark on a question's card", () => {
  for (const theme of ['light', 'dark']) {
    it(`has a line above and one below in the colour of the card's frame, on every card, in ${theme}`, async () => {
      document.documentElement.setAttribute('data-theme', theme);
      const host = draw([
        question('holds', { waits: true }),
        question('ahead'),
        question('old', { answer: { option: 1, at: 40, why: null, wrote: null } }),
      ]);
      const frames: string[] = [];
      for (const name of ['holds', 'ahead', 'old']) {
        const card = await cardOf(host, name);
        // One answered opens folded.
        if (name === 'old') flushSync(() => card.querySelector<HTMLButtonElement>('.fold-line')?.click());
        const remark = card.querySelector('.cw-remark') as HTMLElement;
        const look = getComputedStyle(remark);
        const frame = getComputedStyle(card).borderTopColor;
        frames.push(frame);
        expect.soft([look.borderTopColor, look.borderBottomColor], name).toEqual([frame, frame]);
        expect.soft([look.borderTopStyle, look.borderBottomStyle], name).toEqual(['solid', 'solid']);
        expect.soft(Number.parseFloat(look.borderTopWidth), name).toBeGreaterThan(0);
        expect.soft(look.borderBottomWidth, name).toBe(look.borderTopWidth);
        expect.soft([look.borderLeftWidth, look.borderRightWidth], name).toEqual(['0px', '0px']);
        // It stands under the options, and inside the card, once a card unfolded has grown to its height.
        const at = remark.getBoundingClientRect();
        expect.soft(at.height, name).toBeGreaterThan(0);
        const options = (card.querySelector('.cw-options') as HTMLElement).getBoundingClientRect();
        expect.soft(at.top, name).toBeGreaterThanOrEqual(options.bottom);
        const below = () => card.getBoundingClientRect().bottom - remark.getBoundingClientRect().bottom;
        await expect.poll(below, { message: name }).toBeGreaterThan(0);
      }
      // The three frames are of three colours: each line takes its own card's, not one that all share.
      expect(new Set(frames).size).toBe(3);
    });
  }

  it('shows the reservation and later advice on the original answerable question', async () => {
    const at = Date.now();
    const host = draw([
      question('holds', {
        waits: true,
        reservation: { version: 2, at, text: 'Project policy reserves this decision.' },
        remark: { version: 2, at, text: 'I recommend keeping it.' },
      }),
    ]);
    const card = await cardOf(host, 'holds');
    expect(Array.from(card.querySelectorAll('.cw-remark p'), (node) => node.textContent)).toEqual([
      'Project policy reserves this decision.',
      'I recommend keeping it.',
    ]);
    expect(card.querySelector('.cw-options')).not.toBeNull();
  });

  it('says under the remark what the architect waits for before it answers', async () => {
    const host = draw([
      question('holds', { waits: true, awaits: 'overseer' }),
      question('ahead', { awaits: '#41' }),
      question('other', { awaits: 'two' }),
    ]);
    const said = async (name: string) => (await cardOf(host, name)).querySelector('.cw-awaits')?.textContent;
    expect(await said('holds')).toBe('The architect waits for the overseer.');
    expect(await said('ahead')).toBe('The architect waits for #41.');
    expect(await said('other')).toBe('The architect waits for the architect of two.');
  });

  it('is muted where the question was asked anew since it was written, its text with it', async () => {
    const at = Date.now();
    const host = draw([
      question('holds', { waits: true }),
      question('ahead', { remark: { version: 1, at, text: 'Take 2.' } }),
    ]);
    const inkOf = async (name: string) => {
      const card = await cardOf(host, name);
      return getComputedStyle(card.querySelector('.cw-remark p') as HTMLElement).color;
    };
    const probe = host.appendChild(document.createElement('span'));
    probe.style.color = 'var(--muted)';
    const muted = getComputedStyle(probe).color;
    expect(await inkOf('ahead')).toBe(muted);
    expect(await inkOf('holds')).not.toBe(muted);
  });
});

describe("a cell's question that was withdrawn", () => {
  // Fails where the window drops the card, lets an option be picked, leaves out why, or counts it among what is sent.
  it('stays at the text that points to it, unpickable, with the reason, and Send does not count it', async () => {
    const reason = 'The work no longer needs it.';
    const host = draw(
      [question('holds', { waits: true }), question('gone', { withdrawn: reason, remark: undefined })],
      [{ n: 1, at: Date.now(), from: 'engineer', to: 'owner', after: 0, text: 'Before.\n\n{{gone}}\n\nAfter.' }],
    );
    const gone = await cardOf(host, 'gone');
    expect(gone.closest('[data-talk="1"]')).not.toBeNull();
    expect(gone.textContent).toContain('What of gone?');
    expect(gone.querySelector('.cw-remark')?.textContent).toBe(`${TALK_WORDS.cellWithdrawn}${reason}`);
    const options = [...gone.querySelectorAll<HTMLButtonElement>('[role="radio"]')];
    expect(options.map((o) => o.disabled)).toEqual([true, true]);
    const holds = await cardOf(host, 'holds');
    flushSync(() => holds.querySelector<HTMLButtonElement>('.cw-option')?.click());
    const send = [...holds.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Send ('));
    expect(send?.textContent).toBe('Send (1/1)');
  });
});
