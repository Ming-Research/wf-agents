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
import { canTake, FLOW, fixtureItems } from './fixtures';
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
    return talkPageOf({ ...talkOf(item.number, item.title, item.project, said), recipients: canTake(...recipients) }, asked);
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

/// The buttons of the recipients of the item's draft, one for each role offered, in their order.
const choices = (host: HTMLElement) => [...host.querySelectorAll<HTMLButtonElement>('.cw-recipient .switch-choice')];

/// The recipient lit among the buttons, or '' where none is chosen; undefined until they are drawn, once the
/// conversation that names the recipients is read.
function chosenIn(host: HTMLElement): string | undefined {
  const all = choices(host);
  if (all.length === 0) return undefined;
  return all.find((b) => b.getAttribute('aria-pressed') === 'true')?.textContent ?? '';
}

/// Presses the button of this recipient, as the owner does.
function pick(host: HTMLElement, role: string) {
  const choice = choices(host).find((b) => b.textContent === role);
  if (choice === undefined) throw new Error(`the draft offers no ${role}`);
  flushSync(() => choice.click());
}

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

it('keeps an unavailable line with the old draft and quote until a new recipient is chosen', async () => {
  const work = fixtureItems().items.find((i) => i.number === 2)!.work.number;
  localStorage.setItem(`wf-agents.console-message.${work}.tester_spoken_to`, 'Check this case');
  localStorage.setItem('wf-agents.console-quote.2', JSON.stringify({ text: 'From the plan', to: { to: 'agents' } }));
  const { host } = draw(0);
  await expect.poll(() => host.querySelector<HTMLTextAreaElement>('.cw-compose textarea')?.value).toBe('Check this case');
  // The recipients come with the conversation: until it is read the page cannot tell that tester is unavailable.
  await expect.poll(() => chosenIn(host)).toBeDefined();
  expect(host.querySelectorAll('.cw-compose textarea')).toHaveLength(1);
  expect(host.querySelector('.cw-quoted')?.textContent).toContain('From the plan');
  // The words were meant for tester: no recipient is lit, and the architect is not chosen for them unasked.
  expect(chosenIn(host)).toBe('');
  await expect.poll(() => host.querySelector('.cw-compose [role="alert"]')?.textContent).toContain('tester');
  const send = () => host.querySelector<HTMLButtonElement>('.cw-compose .write-line button');
  expect(send()?.disabled).toBe(true);
  pick(host, 'architect');
  await expect.poll(() => send()?.disabled).toBe(false);
  expect(chosenIn(host)).toBe('architect');
  expect(host.querySelector<HTMLTextAreaElement>('.cw-compose textarea')?.value).toBe('Check this case');
  expect(host.querySelector('.cw-quoted')?.textContent).toContain('From the plan');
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
  const submit = () => host.querySelector<HTMLButtonElement>('.cw-compose .write-line button');
  await expect.poll(() => message(host, 2)?.textContent, { interval: 10 }).toContain('engineer → owner');
  message(host, 2)!.querySelector<HTMLButtonElement>('button')!.click();
  // Reply lights the engineer's button and sends nothing.
  await expect.poll(() => chosenIn(host), { interval: 10 }).toBe('engineer');
  expect(calls).toEqual([]);
  submit()!.click();
  await expect.poll(() => host.querySelector('.cw-compose [role="alert"]')?.textContent, { interval: 10 }).toContain('Merge under way');
  expect(calls).toEqual([{ to: 'engineer', after: 2, text: '> Two cases\n\nCheck both' }]);
  unmount?.();
  host.remove();
  forgetQuotesOfPage();
  ({ host } = draw(2, [2], false, ['architect'], send));
  await expect.poll(() => box()?.value, { interval: 10 }).toBe('Check both');
  // A choice is offered only once the conversation, which names the recipients, is read; the refusal leaves none lit.
  await expect.poll(() => chosenIn(host), { interval: 10 }).toBe('');
  expect(submit()?.disabled).toBe(true);
  expect(host.querySelector('.cw-quoted')?.textContent).toContain('Two cases');
  pick(host, 'architect');
  await expect.poll(() => submit()?.disabled, { interval: 10 }).toBe(false);
  submit()!.click();
  await expect.poll(() => box()?.value, { interval: 10 }).toBe('');
  expect(host.querySelector('.cw-quoted')).toBeNull();
  expect(calls[1]).toEqual({ ...calls[0], to: 'architect' });
  expect(localStorage.getItem('wf-agents.console-talk.2')).toBe('Keep separately');
});

// Reference: decision an-item-has-one-draft-with-one-chosen-recipient. Fails where a fresh draft, or one reopened, has no
// recipient chosen, so that a single recipient must still be chosen.
it('chooses the architect for a fresh draft, and still after reopening, so that Send sends it at once', async () => {
  let { host } = draw(0);
  const field = () => host.querySelector<HTMLTextAreaElement>('.cw-compose textarea');
  const send = () => host.querySelector<HTMLButtonElement>('.cw-compose .write-line button');
  await expect.poll(() => chosenIn(host)).toBe('architect');
  expect(choices(host).map((b) => b.textContent)).toEqual(['architect']);
  writeInTalk(field()!, 'Who needs this?');
  await expect.poll(() => send()?.disabled).toBe(false);
  unmount?.();
  host.remove();
  forgetQuotesOfPage();
  ({ host } = draw(0));
  await expect.poll(() => chosenIn(host)).toBe('architect');
  expect(field()?.value).toBe('Who needs this?');
  expect(send()?.disabled).toBe(false);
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
    // Discussing the architect's question addresses the message to the architect.
    await expect.poll(() => chosenIn(host)).toBe('architect');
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
    // The press picks the option; Send, which counts both questions that wait, sends it.
    await expect.poll(() => controls?.[0]?.getAttribute('aria-checked')).toBe('true');
    expect(sent).toEqual([]);
    const sendAnswers = [...(question()?.querySelectorAll('button') ?? [])]
      .find((b) => b.textContent?.startsWith('Send ('));
    expect(sendAnswers?.textContent).toBe('Send (1/2)');
    sendAnswers?.click();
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

  // An option of the architect's question may let an item go or cancel it, so a press only picks it, as on a cell's
  // question, and nothing acts until the owner presses Send.
  it('picks an option at a press, sending nothing, changes the pick, and sends the one picked at Send', async () => {
    const ask = 'Should the item start?';
    const options = [
      { does: 'Unhold', follows: 'The item starts.' },
      { does: 'Cancel', follows: 'The item ends.' },
    ];
    const sent: Act[] = [];
    let answer: number | null = null;
    const shown = long(30);
    const wait = { key: 'item-question-2', why: ask, ends: { kind: 'itemAnswer' as const, message: 2 } };
    const { host } = draw(30, [], false, ['architect'], undefined, {
      messages: () => shown.map((m) => m.n === 2 ? {
        ...m, text: '', question: { version: 1, ask, options, recommends: 1, why: 'Its research is done.', answer },
      } : m),
      waits: [wait],
      wait: wait.key,
      act: (_, action) => {
        sent.push(action);
        if (action.kind === 'answerItemQuestion') answer = action.option;
      },
      say: () => { throw new Error('no message was sent'); },
    });
    const card = () => message(host, 2)?.querySelector<HTMLElement>('[data-wait="item-question-2"]');
    await expect.poll(() => card()?.textContent ?? '', { interval: 10 }).toContain(ask);
    const option = (i: number) => card()?.querySelectorAll<HTMLButtonElement>('[role="radio"]')[i];
    const send = () => [...(card()?.querySelectorAll('button') ?? [])].find((b) => b.textContent?.startsWith('Send ('));
    expect(send()?.textContent).toBe('Send (0/1)');
    expect(send()?.disabled).toBe(true);
    option(1)?.click();
    await expect.poll(() => option(1)?.getAttribute('aria-checked'), { interval: 10 }).toBe('true');
    expect(option(1)?.classList.contains('on')).toBe(true);
    expect(sent).toEqual([]);
    option(0)?.click();
    await expect.poll(() => option(0)?.getAttribute('aria-checked'), { interval: 10 }).toBe('true');
    expect(option(1)?.getAttribute('aria-checked')).toBe('false');
    option(0)?.click();
    await expect.poll(() => option(0)?.getAttribute('aria-checked'), { interval: 10 }).toBe('false');
    expect(send()?.disabled).toBe(true);
    option(1)?.click();
    await expect.poll(() => send()?.textContent, { interval: 10 }).toBe('Send (1/1)');
    expect(sent).toEqual([]);
    send()?.click();
    await expect.poll(() => message(host, 2)?.querySelector('.cw-settled-taken')?.textContent, { interval: 10 })
      .toContain(options[1].does);
    expect(sent).toEqual([{ kind: 'answerItemQuestion', message: 2, version: 1, option: 2 }]);
  });

  // The architect may withdraw its question while the owner reads it: the card stays where it is, says so with the
  // reason, and nothing of it can be pressed, so no answer is sent to a question that no longer stands. Fails where
  // the window keeps the options pressable, drops the card, or does not read the question again when its wait goes.
  it('keeps a withdrawn question in place, unpickable, with the reason, and sends nothing of it', async () => {
    const ask = 'Should the item start?';
    const reason = 'Your answer to the other question settled this.';
    const options = [
      { does: 'Unhold', follows: 'The item starts.' },
      { does: 'Cancel', follows: 'The item ends.' },
    ];
    const sent: Act[] = [];
    let withdrawn: string | undefined = undefined;
    const shown = long(30);
    const wait = { key: 'item-question-2', why: ask, ends: { kind: 'itemAnswer' as const, message: 2 } };
    const { host, show } = draw(30, [], false, ['architect'], undefined, {
      messages: () => shown.map((m) => m.n === 2 ? {
        ...m, text: '',
        question: { version: 1, ask, options, recommends: 1, why: 'Its research is done.', answer: null, withdrawn },
      } : m),
      waits: [wait],
      wait: wait.key,
      act: (_, action) => { sent.push(action); },
      say: () => { throw new Error('no message was sent'); },
    });
    const card = () => message(host, 2)?.querySelector<HTMLElement>('fieldset');
    const radios = () => [...(card()?.querySelectorAll<HTMLButtonElement>('[role="radio"]') ?? [])];
    await expect.poll(() => card()?.textContent ?? '', { interval: 10 }).toContain(ask);
    radios()[0]?.click();
    await expect.poll(() => radios()[0]?.getAttribute('aria-checked'), { interval: 10 }).toBe('true');
    expect(card()?.textContent).not.toContain(TALK_WORDS.withdrawn);
    withdrawn = reason;
    show(30, [], 10);
    await expect.poll(() => card()?.textContent ?? '', { interval: 10 }).toContain(TALK_WORDS.withdrawn);
    expect(card()?.textContent).toContain(reason);
    expect(card()?.textContent).toContain(ask);
    expect(radios()).toHaveLength(options.length);
    expect(radios().every((b) => b.disabled && b.getAttribute('aria-checked') === 'false')).toBe(true);
    expect([...(card()?.querySelectorAll('button') ?? [])].some((b) => b.textContent?.startsWith('Send ('))).toBe(false);
    expect(sent).toEqual([]);
  });

  // The talk and the work's waits reach the window on their own reads, so a question can be drawn before the wait for
  // it is: the window then reads it once more and finds it standing. Its withdrawal later must still be read. Fails
  // where that first read keeps the window from reading the question again when the wait goes.
  it('shows the withdrawal of a question it drew before the wait for it', async () => {
    const ask = 'Should the item start?';
    const reason = 'Your answer to the other question settled this.';
    const options = [
      { does: 'Unhold', follows: 'The item starts.' },
      { does: 'Cancel', follows: 'The item ends.' },
    ];
    let withdrawn: string | undefined = undefined;
    let readAlone = 0;
    const shown = long(30);
    const wait = { key: 'item-question-29', why: ask, ends: { kind: 'itemAnswer' as const, message: 29 } };
    const { host, show } = draw(30, [], false, ['architect'], undefined, {
      messages: () => shown.map((m) => m.n === 29 ? {
        ...m, text: '',
        question: { version: 1, ask, options, recommends: 1, why: 'Its research is done.', answer: null, withdrawn },
      } : m),
      waits: [],
      wait: wait.key,
      read: (asked) => { if (asked?.count === 1) readAlone += 1; },
      act: () => { throw new Error('nothing is answered'); },
      say: () => { throw new Error('no message was sent'); },
    });
    const card = () => message(host, 29)?.querySelector<HTMLElement>('fieldset');
    const radios = () => [...(card()?.querySelectorAll<HTMLButtonElement>('[role="radio"]') ?? [])];
    await expect.poll(() => readAlone, { interval: 10 }).toBe(1);
    show(30, [wait], 10);
    await expect.poll(() => radios()[0]?.disabled, { interval: 10 }).toBe(false);
    withdrawn = reason;
    show(30, [], 11);
    await expect.poll(() => card()?.textContent ?? '', { interval: 10 }).toContain(TALK_WORDS.withdrawn);
    expect(card()?.textContent).toContain(reason);
  });

  // A window opened after the withdrawal has no wait for the question and no earlier pick: it shows the same card,
  // with the reason and nothing to press. Fails where a question first read as withdrawn is drawn as standing.
  // A question the overseer answered for the owner says the overseer chose and why. Fails where the choice is shown as
  // the owner's or the reason is left out.
  it('says who chose the option of an answered question and why', async () => {
    const ask = 'Should the item start?';
    const options = [
      { does: 'Unhold', follows: 'The item starts.' },
      { does: 'Cancel', follows: 'The item ends.' },
    ];
    const why = 'The owner told me to in message 4.';
    const shown = long(30);
    const { host } = draw(30, [], false, ['architect'], undefined, {
      messages: () => shown.map((m) => m.n === 29 ? {
        ...m, text: '',
        question: {
          version: 1, ask, options, recommends: 1, why: 'Its research is done.', answer: 1,
          answeredBy: { Session: 'overseer' }, answeredWhy: why,
        },
      } : m),
      waits: [],
      wait: 'item-question-29',
      act: () => { throw new Error('nothing can be answered'); },
      say: () => { throw new Error('no message was sent'); },
    });
    const card = () => message(host, 29)?.querySelector<HTMLElement>('fieldset');
    await expect.poll(() => card()?.textContent ?? '', { interval: 10 }).toContain(ask);
    // An answered question opens folded.
    card()?.querySelector<HTMLButtonElement>('.fold-line')?.click();
    await expect.poll(() => card()?.textContent ?? '', { interval: 10 }).toContain(why);
    expect(card()?.querySelector('.cw-settled-taken svg')?.getAttribute('aria-label'))
      .toBe('Option taken by the session overseer');
  });

  it('shows a question already withdrawn with its reason and no option to pick', async () => {
    const ask = 'Should the item start?';
    const reason = 'Your answer to the other question settled this.';
    const options = [
      { does: 'Unhold', follows: 'The item starts.' },
      { does: 'Cancel', follows: 'The item ends.' },
    ];
    const shown = long(30);
    const { host } = draw(30, [], false, ['architect'], undefined, {
      messages: () => shown.map((m) => m.n === 29 ? {
        ...m, text: '',
        question: { version: 1, ask, options, recommends: 1, why: 'Its research is done.', answer: null, withdrawn: reason },
      } : m),
      waits: [],
      wait: 'item-question-29',
      act: () => { throw new Error('nothing can be answered'); },
      say: () => { throw new Error('no message was sent'); },
    });
    const card = () => message(host, 29)?.querySelector<HTMLElement>('fieldset');
    await expect.poll(() => card()?.textContent ?? '', { interval: 10 }).toContain(ask);
    expect(card()?.textContent).toContain(TALK_WORDS.withdrawn);
    expect(card()?.textContent).toContain(reason);
    const radios = [...(card()?.querySelectorAll<HTMLButtonElement>('[role="radio"]') ?? [])];
    expect(radios).toHaveLength(options.length);
    expect(radios.every((b) => b.disabled && b.getAttribute('aria-checked') === 'false')).toBe(true);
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
    // The replies go to the architect, chosen for a fresh draft.
    await expect.poll(() => chosenIn(host), { interval: 10 }).toBe('architect');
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
