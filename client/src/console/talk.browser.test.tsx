// The talk with the architect read a page at a time, in a real browser (Chromium): a press on the button above the
// oldest message drawn draws the page before it above it, and the message the owner was reading stays where it stood
// on the screen (principle owner-keeps-their-place); and a message of the architect `m` reads back to is brought into
// view after that. Where things stand on the screen is a browser's to say: a stand-in for the browser lays nothing out.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { page as browserPage } from 'vitest/browser';

import { ItemTitlesProvider } from '../itemNumbers';
import { outlineOf } from '../testing';
import { FIXTURES, SourceContext } from '../works/source';
import { PART_WORDS, TALK_WORDS } from '../works/words';
import {
  TALK_MOST, TALK_PAGE, type Act, type Item, type NewTalkMessage, type TalkAsked, type TalkMessage, type WorkPage,
} from '../works-api';
import { FLOW, fixtureItems } from './fixtures';
import { ItemPanel, forgetQuotesOfPage } from './ItemWindow';
import { talkOf, talkPageOf } from './talk';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
  forgetQuotesOfPage();
});

/// A talk of this many messages, the owner's odd and the architect's even, each of a few lines, each having read the one
/// before it.
const long = (count: number): TalkMessage[] =>
  Array.from({ length: count }, (_, i) => ({
    n: i + 1,
    at: Date.now() - (count - i) * 60_000,
    from: i % 2 === 0 ? ('owner' as const) : ('architect' as const),
    after: i,
    text: `Message ${i + 1}.\n\nA second paragraph, so that each message takes some room on the screen.`,
    answered: false,
  }));

/// The window of an item with a talk of `count` messages, drawn as the console draws it in a panel of a fixed height that
/// scrolls it; the owner follows the item and has not read the architect's messages `unread`, and `m` asks for the
/// first of the item's unread messages where `walk`.
/// The owner may write to `recipients`; `send` takes what the owner says, the second message then the engineer's to the
/// owner; `question` gives the messages, waits and acts of a talk that holds the architect's questions.
function draw(
  count: number,
  unread: number[] = [],
  walk = false,
  recipients = ['architect'],
  send?: (message: NewTalkMessage) => Promise<{ n: number }>,
  question?: {
    messages: () => TalkMessage[];
    waits: Item['work']['waits'];
    wait: string;
    read?: (asked?: TalkAsked) => void;
    act: (work: number, action: Act) => void;
    say: (message: NewTalkMessage) => void;
  },
) {
  const i = fixtureItems().items.find((x) => x.number === 2) as Item;
  const item: Item = {
    ...i,
    work: {
      ...i.work,
      talked: count,
      followed: true,
      news: [],
      unreadMessages: unread.map((n) => ({ kind: 'talk' as const, n })),
      ...(question === undefined ? {} : { waits: question.waits }),
    },
  };
  const page: WorkPage = {
    summary: item.work,
    title: item.title,
    level: item.level,
    project: item.project,
    record: 1,
    dependencies: { on: [], by: [] },
    outline: { ...outlineOf(FLOW), card: [] },
    flow: FLOW,
    cells: [],
    blocks: [],
    steps: [],
    speaking: [],
  };
  const host = document.createElement('div');
  host.className = 'console';
  host.style.height = '600px';
  host.style.overflowY = 'auto';
  document.body.append(host);
  const root = createRoot(host);
  const messages = long(count);
  if (send && messages.length > 1) messages[1] = { ...messages[1], from: 'engineer', to: 'owner' };
  const loadTalk = async (_: number, asked?: TalkAsked) => {
    question?.read?.(asked);
    const said = question?.messages() ?? messages;
    return talkPageOf({ ...talkOf(item.number, item.title, item.project, said), recipients }, asked);
  };
  let saidCount = 0;
  const show = (talked = count, waits = item.work.waits, seen = item.work.seen) => flushSync(() =>
    root.render(
      <SourceContext.Provider value={FIXTURES}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={{ ...item, work: { ...item.work, talked, waits, seen } }}
            page={{ page }}
            act={async (work, action) => question?.act(work, action)}
            loadTalk={loadTalk}
            sayInTalk={async (_, said) => {
              if (send) return send(said);
              question?.say(said);
              return question === undefined ? null : { n: count + ++saidCount };
            }}
            onTitle={() => undefined}
            wait={question?.wait}
            area={walk ? { way: 1, begin: true, seq: 1 } : undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  unmount = () => flushSync(() => root.unmount());
  show();
  return { host, show };
}

/// The message of the talk of this number, where it is drawn.
const message = (host: HTMLElement, n: number) => host.querySelector<HTMLElement>(`[data-talk="${n}"]`);

function writeInTalk(box: HTMLTextAreaElement, text: string) {
  flushSync(() => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(box, text);
    box.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

/// Presses Enter in the box, as the keyboard does.
function pressEnter(box: HTMLTextAreaElement) {
  flushSync(() => {
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
  });
}

/// The Send button of the item's draft for this recipient, where it is drawn.
const sendTo = (host: HTMLElement, role: string) =>
  [...host.querySelectorAll<HTMLButtonElement>('.cw-compose .write-line button')]
    .find((b) => b.textContent === TALK_WORDS.sendTo(role));

/// Whether the element stands whole in what scrolls it, the nearest ancestor whose content is taller than it.
function inView(el: HTMLElement): boolean {
  let up = el.parentElement;
  while (up !== null) {
    const flow = getComputedStyle(up).overflowY;
    if ((flow === 'auto' || flow === 'scroll') && up.scrollHeight > up.clientHeight) break;
    up = up.parentElement;
  }
  const at = el.getBoundingClientRect();
  const view = up === null ? { top: 0, bottom: window.innerHeight } : up.getBoundingClientRect();
  return at.top >= view.top - 1 && at.bottom <= view.bottom + 1;
}

describe('the talk with the architect read a page at a time', () => {
  it('draws the page before the oldest message above it at a press, the message the owner read standing where it stood', async () => {
    const { host } = draw(30);
    await expect.poll(() => message(host, 23)).not.toBeNull();
    expect(message(host, 22)).toBeNull();
    // The owner reads the oldest message drawn, half way down the panel.
    const oldest = message(host, 23) as HTMLElement;
    oldest.scrollIntoView({ block: 'center' });
    const top = oldest.getBoundingClientRect().top;
    const earlier = [...host.querySelectorAll('button')].find((b) => b.textContent === PART_WORDS.earlier(TALK_PAGE));
    if (earlier === undefined) throw new Error('no button reads the page before');
    earlier.click();
    await expect.poll(() => message(host, 15)).not.toBeNull();
    // The page before is drawn above it, and pushed nothing the owner was reading down the screen, but for less than a
    // pixel the scroll cannot take.
    await expect.poll(() => Math.abs(oldest.getBoundingClientRect().top - top)).toBeLessThanOrEqual(1);
    expect((message(host, 22) as HTMLElement).getBoundingClientRect().bottom).toBeLessThanOrEqual(
      oldest.getBoundingClientRect().top + 1,
    );
  });

  it('brings a message of the architect the owner has not read into view as m reads back to it, after the place is kept', async () => {
    const { host } = draw(30, [4], true);
    await expect.poll(() => message(host, 4)).not.toBeNull();
    await expect.poll(() => inView(message(host, 4) as HTMLElement)).toBe(true);
    // The pages before the latest were read down to it, and no further.
    expect(message(host, 3)).toBeNull();
  });
});

it('keeps an unavailable line with the old draft and quote, Enter sending nothing, until a Send button is pressed', async () => {
  const work = fixtureItems().items.find((i) => i.number === 2)!.work.number;
  localStorage.setItem(`wf-agents.console-message.${work}.tester_spoken_to`, 'Check this case');
  localStorage.setItem('wf-agents.console-quote.2', JSON.stringify({ text: 'From the plan', to: { to: 'agents' } }));
  const calls: NewTalkMessage[] = [];
  const { host } = draw(0, [], false, ['architect'], async (message) => {
    calls.push(message);
    return { n: 1 };
  });
  const field = () => host.querySelector<HTMLTextAreaElement>('.cw-compose textarea');
  await expect.poll(() => field()?.value).toBe('Check this case');
  // The recipients come with the conversation: until it is read the page cannot tell that tester is unavailable.
  await expect.poll(() => sendTo(host, 'architect')).toBeDefined();
  expect(host.querySelectorAll('.cw-compose textarea')).toHaveLength(1);
  expect(host.querySelector('.cw-quoted')?.textContent).toContain('From the plan');
  await expect.poll(() => host.querySelector('.cw-compose [role="alert"]')?.textContent).toContain('tester');
  // The words were meant for tester: Enter does not send them to the architect unasked, and the box says why.
  expect(sendTo(host, 'architect')?.dataset.keys).toBeUndefined();
  expect(field()?.title).toBe(TALK_WORDS.pressSend);
  pressEnter(field()!);
  expect(calls).toEqual([]);
  expect(field()?.value).toBe('Check this case');
  expect(host.querySelector('.cw-quoted')?.textContent).toContain('From the plan');
  expect(sendTo(host, 'architect')?.disabled).toBe(false);
  sendTo(host, 'architect')!.click();
  await expect.poll(() => calls.map((c) => [c.to, c.text])).toEqual([['architect', '> From the plan\n\nCheck this case']]);
});

it('prepares a reply and preserves a refused draft through reopening until an explicit successful send', async () => {
  const calls: NewTalkMessage[] = [];
  const send = async (message: NewTalkMessage) => {
    calls.push(message);
    if (calls.length === 1) throw new Error('Merge under way');
    return { n: 3 };
  };
  const work = fixtureItems().items.find((i) => i.number === 2)!.work.number;
  localStorage.setItem(`wf-agents.console-message.${work}.engineer_spoken_to`, 'Check both');
  localStorage.setItem('wf-agents.console-talk.2', 'Keep separately');
  localStorage.setItem('wf-agents.console-quote.2', JSON.stringify({ text: 'Two cases', to: { to: 'agents' } }));
  let { host } = draw(2, [2], false, ['architect', 'engineer'], send);
  const box = () => host.querySelector<HTMLTextAreaElement>('.cw-compose textarea');
  await expect.poll(() => message(host, 2)?.textContent, { interval: 10 }).toContain('engineer → owner');
  message(host, 2)!.querySelector<HTMLButtonElement>('button')!.click();
  // Reply marks the engineer's Send button as the one Enter presses, and sends nothing.
  await expect.poll(() => sendTo(host, 'engineer')?.dataset.keys, { interval: 10 }).toBe('Enter');
  expect(sendTo(host, 'architect')?.dataset.keys).toBeUndefined();
  expect(calls).toEqual([]);
  pressEnter(box()!);
  await expect.poll(() => host.querySelector('.cw-compose [role="alert"]')?.textContent, { interval: 10 }).toContain('Merge under way');
  expect(calls).toEqual([{ to: 'engineer', after: 2, text: '> Two cases\n\nCheck both' }]);
  unmount?.();
  host.remove();
  forgetQuotesOfPage();
  ({ host } = draw(2, [2], false, ['architect'], send));
  await expect.poll(() => box()?.value, { interval: 10 }).toBe('Check both');
  // The Send buttons are drawn only once the conversation, which names the recipients, is read.
  await expect.poll(() => sendTo(host, 'architect'), { interval: 10 }).toBeDefined();
  expect(sendTo(host, 'engineer')).toBeUndefined();
  // The refusal stops Enter: the words go to the architect only at a press of its button.
  expect(sendTo(host, 'architect')?.dataset.keys).toBeUndefined();
  pressEnter(box()!);
  expect(calls).toHaveLength(1);
  expect(host.querySelector('.cw-quoted')?.textContent).toContain('Two cases');
  sendTo(host, 'architect')!.click();
  await expect.poll(() => box()?.value, { interval: 10 }).toBe('');
  expect(host.querySelector('.cw-quoted')).toBeNull();
  expect(calls[1]).toEqual({ ...calls[0], to: 'architect' });
  expect(localStorage.getItem('wf-agents.console-talk.2')).toBe('Keep separately');
});

// Fails where the only recipient must still be chosen before a message can be sent to it.
it('asks for no choice where only the architect can receive: Enter presses its one Send button, after reopening too', async () => {
  const calls: NewTalkMessage[] = [];
  const say = async (message: NewTalkMessage) => {
    calls.push(message);
    return { n: 1 };
  };
  let { host } = draw(0, [], false, ['architect'], say);
  const field = () => host.querySelector<HTMLTextAreaElement>('.cw-compose textarea');
  await expect.poll(() => sendTo(host, 'architect')?.dataset.keys).toBe('Enter');
  expect(host.querySelectorAll('.cw-compose .write-line button')).toHaveLength(1);
  expect(host.querySelector('.cw-compose select')).toBeNull();
  writeInTalk(field()!, 'Who needs this?');
  await expect.poll(() => field()?.value).toBe('Who needs this?');
  unmount?.();
  host.remove();
  forgetQuotesOfPage();
  ({ host } = draw(0, [], false, ['architect'], say));
  await expect.poll(() => sendTo(host, 'architect')?.dataset.keys).toBe('Enter');
  expect(field()?.value).toBe('Who needs this?');
  expect(field()?.title).toBe('');
  pressEnter(field()!);
  await expect.poll(() => calls.map((c) => [c.to, c.text])).toEqual([['architect', 'Who needs this?']]);
  await expect.poll(() => field()?.value).toBe('');
});

describe('an item question in the architect’s talk', () => {
  it('opens an older question, keeps it open after a follow-up and answers only that question in place', async () => {
    const first = 'Choose the scope of the follow-up.';
    const second = 'Choose which case to study.';
    const why = 'This case was left open by the study.';
    const options = [
      { does: 'Study the smaller case', follows: 'The next item covers one case.' },
      { does: 'Study both cases', follows: 'The next item covers both cases.' },
    ];
    const payload = (ask: string, answer: number | null) => ({ version: 1, ask, options, recommends: 1, why, answer });
    const sent: Array<[number, Act]> = [];
    const spoken: NewTalkMessage[] = [];
    let answer: number | null = null;
    const count = TALK_MOST + 5;
    const shown = long(count);
    const wishes: NonNullable<Item['work']['waits']> = [
      { key: 'item-question-1', why: first, ends: { kind: 'itemAnswer', message: 1 } },
      { key: 'item-question-2', why: second, ends: { kind: 'itemAnswer', message: 2 } },
    ];
    const { host, show } = draw(count, [], false, ['architect'], undefined, {
      messages: () => shown.map((m) => m.n <= 2 ? {
        ...m, from: 'architect' as const, text: '', question: payload(m.n === 1 ? first : second, m.n === 2 ? answer : null),
      } : m),
      waits: wishes,
      wait: 'item-question-2',
      act: (work, action) => {
        sent.push([work, action]);
        answer = 1;
      },
      say: (said) => {
        spoken.push(said);
        shown.push({ ...said, n: count + 1, from: 'owner', at: Date.now(), answered: false });
      },
    });
    const question = () => message(host, 2)?.querySelector('[data-wait="item-question-2"]');
    await expect.poll(() => question()?.textContent ?? '').toContain(second);
    expect(question()?.textContent).toContain(why);
    expect(question()?.textContent).toContain(options[0].follows);
    expect(question()?.textContent).toContain(options[1].follows);
    const discuss = [...(question()?.querySelectorAll('button') ?? [])].find((b) => b.textContent === 'Discuss');
    expect(discuss).toBeDefined();
    discuss?.click();
    // Discussing the architect's question leaves Enter on the architect's Send button.
    await expect.poll(() => sendTo(host, 'architect')?.dataset.keys).toBe('Enter');
    const box = browserPage.getByRole('textbox', { name: TALK_WORDS.box }).element() as HTMLTextAreaElement;
    writeInTalk(box, 'Does this cover the missing case?');
    const send = box.closest('.cw-compose')?.querySelector<HTMLButtonElement>('.write-line button');
    expect(send?.disabled).toBe(false);
    send?.click();
    await expect.poll(() => spoken.length).toBe(1);
    show(count + 1);
    expect(spoken[0]?.text).toContain(second);
    expect(question()?.textContent).toContain(second);
    expect(sent).toEqual([]);

    const controls = question()?.querySelectorAll<HTMLButtonElement>('[role="radio"]');
    expect(controls?.[0]?.textContent).toContain('Recommended');
    controls?.[0]?.click();
    await expect.poll(() => message(host, 2)?.querySelector('.cw-settled-taken')?.textContent).toContain(options[0].does);
    expect(sent).toEqual([[fixtureItems().items.find((i) => i.number === 2)?.work.number, {
      kind: 'answerItemQuestion', message: 2, version: 1, option: 1,
    }]]);
    expect(message(host, 1)?.querySelector('[data-wait="item-question-1"]')).not.toBeNull();
    expect(message(host, 2)?.querySelector('[data-wait="item-question-2"]')).toBeNull();
    expect(host.querySelectorAll('[role="radio"]')).toHaveLength(options.length);
    const latest = [...host.querySelectorAll('button')].find((b) => b.textContent === TALK_WORDS.latest);
    expect(latest).toBeDefined();
    latest?.click();
    // The just-sent reply can be visible before the page loads. Wait for a message only the latest page has.
    await expect.poll(() => message(host, count)).not.toBeNull();
    expect(message(host, count + 1)).not.toBeNull();
    expect(message(host, 2)).toBeNull();
  });

  it('keeps the read position across two replies from an old question', async () => {
    const ask = 'Which case should we study?';
    const shown = long(30);
    const spoken: NewTalkMessage[] = [];
    const wait = { key: 'item-question-2', why: ask, ends: { kind: 'itemAnswer' as const, message: 2 } };
    const question = {
      version: 1, ask, options: [{ does: 'One case', follows: 'Cover one.' }, { does: 'Both', follows: 'Cover both.' }],
      recommends: 1, why: 'Start small.', answer: null,
    };
    const { host } = draw(30, [], false, ['architect'], undefined, {
      messages: () => shown.map((m) => m.n === 2 ? { ...m, text: '', question } : m),
      waits: [wait],
      wait: wait.key,
      act: () => { throw new Error('no option was picked'); },
      say: (m) => {
        spoken.push(m);
        shown.push({ ...m, n: shown.length + 1, from: 'owner', at: Date.now(), answered: false });
      },
    });
    await expect.poll(() => message(host, 2)?.querySelector('[data-wait]')?.textContent, { interval: 10 }).toContain(ask);
    // The architect is the only recipient: its Send button is drawn once the conversation is read.
    await expect.poll(() => sendTo(host, 'architect'), { interval: 10 }).toBeDefined();
    const box = browserPage.getByRole('textbox', { name: TALK_WORDS.box }).element() as HTMLTextAreaElement;
    const send = box.closest('.cw-compose')?.querySelector<HTMLButtonElement>('.write-line button');
    writeInTalk(box, 'Does this include the older results?');
    send?.click();
    await expect.poll(() => message(host, 31), { interval: 10 }).not.toBeNull();
    writeInTalk(box, 'Who will check them?');
    send?.click();
    await expect.poll(() => message(host, 32), { interval: 10 }).not.toBeNull();
    expect(spoken.map((m) => m.after)).toEqual([2, 2]);
    expect(message(host, 30)).toBeNull();
  });

  it('retries a failed read of an answer from another window and shows it in the old question', async () => {
    const ask = 'Which case should we study?';
    const options = [
      { does: 'Study one case', follows: 'The next item covers one case.' },
      { does: 'Study both cases', follows: 'The next item covers both cases.' },
    ];
    let answer: number | null = null;
    const shown = long(30);
    const wait = { key: 'item-question-2', why: ask, ends: { kind: 'itemAnswer' as const, message: 2 } };
    let reads = 0;
    const unavailable = 'The talk could not be read.';
    const { host, show } = draw(30, [], false, ['architect'], undefined, {
      messages: () => shown.map((m) => m.n === 2 ? {
        ...m, text: '', question: { version: 1, ask, options, recommends: 1, why: 'Start small.', answer },
      } : m),
      waits: [wait],
      wait: wait.key,
      read: (asked) => {
        if (asked?.before === 3 && asked.count === 1 && ++reads === 1) throw new Error(unavailable);
      },
      act: () => { throw new Error('the answer was sent from another window'); },
      say: () => { throw new Error('no message was sent'); },
    });
    await expect.poll(() => message(host, 2)?.querySelector('[data-wait]')?.textContent, { interval: 10 }).toContain(ask);
    answer = 2;
    show(30, [], 10);
    await expect.poll(() => host.textContent, { interval: 10 }).toContain(unavailable);
    expect(reads).toBe(1);
    show(30, [], 11);
    await expect.poll(() => message(host, 2)?.querySelector('.cw-settled-taken')?.textContent, { interval: 10 })
      .toContain(options[1].does);
    expect(message(host, 2)?.querySelector('[data-wait]')).toBeNull();
    show(30, [], 12);
    expect(reads).toBe(2);
    expect(host.textContent).not.toContain(unavailable);
  });
});
