import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { page as browserPage, userEvent } from 'vitest/browser';

import { ItemTitlesProvider } from '../itemNumbers';
import { outlineOf } from '../testing';
import { FIXTURES, type Source, SourceContext } from '../works/source';
import { ASK_CANCEL, CANCEL_DOES, CANCEL_WORK, HOLD_WORDS, MESSAGE_BOX, TALK_WORDS } from '../works/words';
import type { Item, WorkPage } from '../works-api';
import { DraftScope, Drafts, storedDraft } from './drafts';
import { FLOW, fixtureItems } from './fixtures';
import { ItemPanel, type ItemPanelProps } from './ItemWindow';
import { talkOf } from './talk';

let host: HTMLElement | undefined;
let root: Root | undefined;
let drafts = new Drafts();
const TALK_KEY = 'wf-agents.console-talk.2';
const CANCEL_KEY = 'wf-agents.console-cancel.2';
const TALK_REVISION = `wf-agents.draft.revision.${JSON.stringify(TALK_KEY)}.`;

function closePanel() {
  flushSync(() => root?.unmount());
  host?.remove();
  root = undefined;
  host = undefined;
}

afterEach(() => {
  closePanel();
  localStorage.clear();
  drafts = new Drafts();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

type Handlers = Partial<Pick<ItemPanelProps, 'act' | 'sayInTalk'>>;

function panel(number: number, handlers: Handlers, store: Drafts, source: Source, over: Partial<Item> = {}) {
  const given = fixtureItems().items.find((item) => item.number === number);
  if (given === undefined) throw new Error(`No fixture item ${number}`);
  const item: Item = {
    ...given,
    work: {
      ...given.work,
      now: { kind: 'paused', at: 'implement', by: 'owner', ran: true, why: null },
      followed: true,
      news: [],
      unreadMessages: [],
    },
    ...over,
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
  };
  return (
    <DraftScope.Provider value={store}>
      <SourceContext.Provider value={source}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={async () => null}
            loadTalk={async (n) => talkOf(n, item.title, item.project, [])}
            sayInTalk={async () => ({ n: 1 })}
            onTitle={() => undefined}
            {...handlers}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>
    </DraftScope.Provider>
  );
}

function draw(number: number, handlers: Handlers = {}, source: Source = FIXTURES, over: Partial<Item> = {}) {
  if (root === undefined) {
    host = document.createElement('div');
    host.className = 'console';
    document.body.append(host);
    root = createRoot(host);
  }
  const current = root;
  flushSync(() => current.render(panel(number, handlers, drafts, source, over)));
}

const cancel = () => browserPage.getByRole('button', { name: 'Cancel item', exact: true });
const reason = () => browserPage.getByRole('textbox', { name: 'Why it is cancelled' });
const talkBox = () => browserPage.getByRole('textbox', { name: TALK_WORDS.box });
const architectChoice = () =>
  [...document.querySelectorAll<HTMLButtonElement>('.cw-recipient .switch-choice')].find((b) => b.textContent === 'architect');
const confirm = () => browserPage.getByRole('button', { name: 'Cancel the work', exact: true }).element() as HTMLButtonElement;

function click(button: HTMLElement) {
  flushSync(() => button.click());
}

function type(box: HTMLTextAreaElement, value: string) {
  flushSync(() => {
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(box), 'value')?.set?.call(box, value);
    box.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

function sendOf(box: HTMLElement): HTMLButtonElement {
  const button = box.closest('.cw-compose')?.querySelector<HTMLButtonElement>('.write-line button');
  if (button == null) throw new Error('No Send button for the message box');
  return button;
}

/// Addresses the item's draft to the architect with its button, once the conversation that names the recipients is
/// read.
async function choose() {
  await expect.poll(() => architectChoice()?.disabled, { interval: 10 }).toBe(false);
  const choice = architectChoice() as HTMLButtonElement;
  flushSync(() => choice.click());
  expect(choice.getAttribute('aria-pressed')).toBe('true');
}

describe('the item window drafts', () => {
  it('keeps the cancellation reason through dismissal, a different work and a fresh panel', async () => {
    draw(2);
    click(cancel().element() as HTMLElement);
    const field = reason().element() as HTMLTextAreaElement;
    expect(document.activeElement).toBe(field);
    type(field, 'Joined into #4');
    expect(storedDraft(localStorage, CANCEL_KEY).text).toBe('Joined into #4');
    type(talkBox().element() as HTMLTextAreaElement, 'Talk for item 2');
    expect(storedDraft(localStorage, TALK_KEY).text).toBe('Talk for item 2');
    await userEvent.keyboard('{Escape}');
    await expect.element(reason()).not.toBeInTheDocument();
    expect(document.activeElement).toBe(cancel().element());
    click(cancel().element() as HTMLElement);
    expect((reason().element() as HTMLTextAreaElement).value).toBe('Joined into #4');

    closePanel();
    drafts = new Drafts();
    draw(3);
    click(cancel().element() as HTMLElement);
    expect((reason().element() as HTMLTextAreaElement).value).toBe('');
    expect((talkBox().element() as HTMLTextAreaElement).value).toBe('');

    draw(2);
    click(cancel().element() as HTMLElement);
    expect((reason().element() as HTMLTextAreaElement).value).toBe('Joined into #4');
    expect((talkBox().element() as HTMLTextAreaElement).value).toBe('Talk for item 2');
  });

  // Decision an-items-acts-ask-in-a-framed-box-under-them: the box stands right under the acts row, which keeps its
  // buttons, and covers nothing.
  it('asks for the cancellation reason in a framed box under the work controls', () => {
    draw(2);
    click(cancel().element() as HTMLElement);
    const field = reason().element() as HTMLTextAreaElement;
    expect(document.querySelector('dialog:modal')).toBeNull();
    const row = field.closest('.cw-ask');
    if (row === null || host === undefined) throw new Error('No box under the work controls');
    expect(row.textContent).toContain(CANCEL_DOES);
    expect(row.contains(confirm())).toBe(true);
    expect(confirm().disabled).toBe(true);
    const acts = row.previousElementSibling;
    expect(acts?.classList.contains('cw-acts')).toBe(true);
    expect([...(acts?.querySelectorAll('button') ?? [])].map((b) => b.textContent)).toEqual(['Hold', 'Cancel item']);
    expect(getComputedStyle(row).borderTopStyle).toBe('solid');
    const status = acts?.previousElementSibling;
    expect(status?.classList.contains('status-line')).toBe(true);
    expect(status?.getBoundingClientRect().height).toBeGreaterThan(0);
    for (const width of [720, 320]) {
      host.style.width = `${width}px`;
      const bounds = row.getBoundingClientRect();
      for (const control of [field, confirm()]) {
        const rect = control.getBoundingClientRect();
        expect(rect.left).toBeGreaterThanOrEqual(bounds.left);
        expect(rect.right).toBeLessThanOrEqual(bounds.right + 1);
      }
    }
  });

  it('shows a sent cancellation until its receipt and returns focus on dismissal', async () => {
    let refuse = (): void => undefined;
    const promise = new Promise((_, fail) => {
      refuse = () => fail(new Error('Work is merging'));
    });
    const act = vi.fn<ItemPanelProps['act']>().mockReturnValue(promise);
    draw(2, { act });
    click(cancel().element() as HTMLElement);
    type(reason().element() as HTMLTextAreaElement, 'Joined into #4');
    const submit = confirm();
    submit.focus();
    click(submit);
    const pending = () => document.querySelector('.cw-ask [role="status"]');
    expect(pending()?.textContent).toBe(CANCEL_WORK.pending);
    const stay = browserPage.getByRole('button', { name: ASK_CANCEL.label, exact: true }).element() as HTMLButtonElement;
    expect(stay.disabled).toBe(true);
    click(stay);
    expect(document.activeElement).toBe(pending());
    await userEvent.keyboard('{Escape}');
    expect(pending()?.textContent).toBe(CANCEL_WORK.pending);
    expect(act).toHaveBeenCalledTimes(1);

    refuse();
    await expect.element(browserPage.getByText('Work is merging', { exact: true })).toBeVisible();
    expect(document.activeElement).toBe(reason().element());
    expect((reason().element() as HTMLTextAreaElement).value).toBe('Joined into #4');
    click(stay);
    expect(document.activeElement).toBe(cancel().element());
  });

  it('keeps a reopened cancellation available to edit after refusal', async () => {
    let refuse = (): void => undefined;
    const promise = new Promise((_, reject) => {
      refuse = () => reject(new Error('Work is merging'));
    });
    const act = vi.fn<ItemPanelProps['act']>().mockResolvedValue(null).mockReturnValueOnce(promise);
    draw(2, { act });
    click(cancel().element() as HTMLElement);
    type(reason().element() as HTMLTextAreaElement, 'Joined into #4');
    click(confirm());
    draw(3);
    draw(2, { act });
    expect(reason().element()).toHaveProperty('readOnly', true);

    refuse();
    await expect.element(browserPage.getByText('Work is merging', { exact: true })).toBeVisible();
    const reopened = reason().element() as HTMLTextAreaElement;
    expect(document.activeElement).toBe(reopened);
    expect(reopened.value).toBe('Joined into #4');
    type(reopened, 'Joined into #5');
    click(confirm());
    expect(act.mock.calls[1]).toEqual([2, { kind: 'cancel', why: 'Joined into #5' }]);
    await expect.element(reason()).not.toBeInTheDocument();
  });

  it('leaves focus in the message box when cancellation is refused', async () => {
    let refuse = (): void => undefined;
    const promise = new Promise((_, reject) => {
      refuse = () => reject(new Error('Work is merging'));
    });
    const act = vi.fn<ItemPanelProps['act']>().mockReturnValue(promise);
    draw(2, { act });
    click(cancel().element() as HTMLElement);
    type(reason().element() as HTMLTextAreaElement, 'Joined into #4');
    click(confirm());

    const box = talkBox().element() as HTMLTextAreaElement;
    box.focus();
    await userEvent.keyboard('a');
    refuse();
    await expect.element(browserPage.getByText('Work is merging', { exact: true })).toBeVisible();
    expect(document.activeElement).toBe(box);
    await userEvent.keyboard('b');
    expect(box.value).toBe('ab');
    expect(reason().element()).toHaveProperty('value', 'Joined into #4');
    expect(confirm().disabled).toBe(false);
  });

  it('returns focus on acceptance only while it belongs to the cancellation', async () => {
    let accept = (): void => undefined;
    const promise = new Promise((resolve) => {
      accept = () => resolve(null);
    });
    const act = vi.fn<ItemPanelProps['act']>().mockResolvedValue(null).mockReturnValueOnce(promise);
    draw(2, { act });
    click(cancel().element() as HTMLElement);
    type(reason().element() as HTMLTextAreaElement, 'Joined into #4');
    click(confirm());
    const box = talkBox().element() as HTMLTextAreaElement;
    box.focus();
    accept();
    await expect.element(reason()).not.toBeInTheDocument();
    expect(document.activeElement).toBe(box);

    click(cancel().element() as HTMLElement);
    type(reason().element() as HTMLTextAreaElement, 'Joined into #5');
    click(confirm());
    await expect.element(reason()).not.toBeInTheDocument();
    expect(document.activeElement).toBe(cancel().element());
  });

  // Reference: decision a-message-is-sent-by-send-or-command-enter. Fails where Enter alone sends, or where Control
  // and Enter does not.
  it('sends a message on Control and Enter and inserts a line break on Enter', async () => {
    const sayInTalk = vi.fn<ItemPanelProps['sayInTalk']>().mockResolvedValue({ n: 1 });
    draw(2, { sayInTalk });
    await choose();
    const box = talkBox().element() as HTMLTextAreaElement;
    box.focus();
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    expect(sayInTalk).not.toHaveBeenCalled();
    type(box, 'First line');
    const composing = new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, isComposing: true, bubbles: true, cancelable: true });
    expect(box.dispatchEvent(composing)).toBe(true);
    await userEvent.keyboard('{End}{Enter}');
    expect(box.value).toBe('First line\n');
    expect(sayInTalk).not.toHaveBeenCalled();
    type(box, 'First line\nSecond line');
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    expect(sayInTalk.mock.calls).toEqual([[2, { to: 'architect', after: 0, text: 'First line\nSecond line' }]]);
    await expect.poll(() => storedDraft(localStorage, TALK_KEY).text).toBe('');
  });

  it('keeps a newer message draft of the same words when an earlier send is accepted', async () => {
    let accept = (): void => undefined;
    const sending = new Promise<{ n: number }>((resolve) => {
      accept = () => resolve({ n: 1 });
    });
    const sayInTalk = vi.fn<ItemPanelProps['sayInTalk']>().mockReturnValue(sending);
    draw(2, { sayInTalk });
    await choose();
    const box = talkBox().element() as HTMLTextAreaElement;
    type(box, 'Earlier message');
    const send = sendOf(box);
    expect(send.disabled).toBe(false);
    box.focus();
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    expect(sayInTalk.mock.calls).toEqual([[2, { to: 'architect', after: 0, text: 'Earlier message' }]]);
    type(box, 'Next message');
    expect(send.disabled).toBe(true);
    expect(send.title).toBe('Waiting for the engine to confirm the previous send');
    // The same words now belong to a different edit from the one the engine accepted.
    type(box, 'Earlier message');
    accept();
    await expect.poll(() => host?.querySelector('.cw-message-owner .cw-md')?.textContent, { interval: 10 })
      .toBe('Earlier message');
    expect(sayInTalk).toHaveBeenCalledTimes(1);
    expect(box.value).toBe('Earlier message');
    expect(send.disabled).toBe(false);
    expect(send.title).toContain(MESSAGE_BOX.keyDoes);
    closePanel();
    drafts = new Drafts();
    draw(2);
    expect((talkBox().element() as HTMLTextAreaElement).value).toBe('Earlier message');
  });

  it('keeps a newer talk draft typed on returning before an earlier send is accepted', async () => {
    let accept = (): void => undefined;
    const sending = new Promise<{ n: number }>((resolve) => {
      accept = () => resolve({ n: 1 });
    });
    const sayInTalk = vi.fn<ItemPanelProps['sayInTalk']>().mockReturnValue(sending);
    draw(2, { sayInTalk });
    await choose();
    const box = talkBox().element() as HTMLTextAreaElement;
    type(box, 'Earlier message');
    click(sendOf(box));
    expect(sayInTalk.mock.calls).toEqual([[2, { to: 'architect', after: 0, text: 'Earlier message' }]]);
    closePanel();
    draw(2);
    type(talkBox().element() as HTMLTextAreaElement, 'Next message');
    accept();
    // Let the acceptance handler chained to the send run before reopening the panel.
    await sending.then(() => Promise.resolve());
    closePanel();
    draw(2);
    expect((talkBox().element() as HTMLTextAreaElement).value).toBe('Next message');
  });

  it('keeps a talk send pending when the panel is reopened', async () => {
    let accept = (): void => undefined;
    const sending = new Promise<{ n: number }>((resolve) => {
      accept = () => resolve({ n: 1 });
    });
    const sayInTalk = vi.fn<ItemPanelProps['sayInTalk']>()
      .mockResolvedValue({ n: 2 })
      .mockReturnValueOnce(sending);
    draw(2, { sayInTalk });
    await choose();
    const first = talkBox().element() as HTMLTextAreaElement;
    type(first, 'Earlier message');
    click(sendOf(first));
    expect(sayInTalk).toHaveBeenCalledTimes(1);

    closePanel();
    draw(2, { sayInTalk });
    const reopened = talkBox().element() as HTMLTextAreaElement;
    expect(reopened.value).toBe('Earlier message');
    reopened.focus();
    // A send under way holds the keys too.
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    expect(sayInTalk).toHaveBeenCalledTimes(1);

    type(reopened, 'Next message');
    expect(sendOf(reopened).disabled).toBe(true);
    expect(sendOf(reopened).title).toBe('Waiting for the engine to confirm the previous send');
    accept();
    await expect.poll(() => sendOf(reopened).disabled).toBe(false);
    expect(sendOf(reopened).title).toContain(MESSAGE_BOX.keyDoes);
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    expect(sayInTalk).toHaveBeenCalledTimes(2);
    expect(sayInTalk.mock.calls[1]?.[1].text).toBe('Next message');
  });

  it('keeps the same text edited in another document when the earlier send is accepted', async () => {
    let accept = (): void => undefined;
    const sending = new Promise<{ n: number }>((resolve) => {
      accept = () => resolve({ n: 1 });
    });
    draw(2, { sayInTalk: () => sending });
    await choose();
    const first = talkBox().element() as HTMLTextAreaElement;
    type(first, 'Same message');
    click(sendOf(first));
    const submitted = storedDraft(localStorage, TALK_KEY);

    const frame = document.createElement('iframe');
    document.body.append(frame);
    const tab = frame.contentWindow;
    if (tab === null) throw new Error('No second document');
    const other = createRoot(tab.document.body);
    try {
      const store = new Drafts(tab);
      flushSync(() => other.render(panel(2, {}, store, FIXTURES)));
      const box = tab.document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${TALK_WORDS.box}"]`);
      if (box === null) throw new Error('No message field in second document');
      expect(box.value).toBe('Same message');
      type(box, 'An edit');
      type(box, 'Same message');
      const later = storedDraft(tab.localStorage, TALK_KEY);
      expect(later.record).not.toBe(submitted.record);
      accept();
      await sending.then(() => Promise.resolve());
      expect(localStorage.getItem(later.record)).toBe('tSame message');
      closePanel();
      drafts = new Drafts();
      draw(2);
      expect((talkBox().element() as HTMLTextAreaElement).value).toBe('Same message');
    } finally {
      flushSync(() => other.unmount());
      frame.remove();
    }
  });

  it('keeps refused cancellation and message drafts and clears the accepted versions', async () => {
    const act = vi.fn<ItemPanelProps['act']>().mockResolvedValue(null).mockRejectedValueOnce(new Error('Work is merging'));
    const sayInTalk = vi.fn<ItemPanelProps['sayInTalk']>().mockResolvedValue({ n: 1 }).mockRejectedValueOnce(new Error('Talk refused'));
    localStorage.setItem(TALK_KEY, 'Saved by an earlier page');
    draw(2, { act, sayInTalk });
    await choose();
    click(cancel().element() as HTMLElement);
    type(reason().element() as HTMLTextAreaElement, 'Joined into #4');
    const talk = talkBox().element() as HTMLTextAreaElement;
    click(confirm());
    click(sendOf(talk));
    await expect.element(browserPage.getByText('Work is merging', { exact: true })).toBeVisible();
    await expect.element(browserPage.getByText(TALK_WORDS.refused('architect', 'Talk refused'), { exact: true })).toBeVisible();
    expect(storedDraft(localStorage, CANCEL_KEY).text).toBe('Joined into #4');
    expect(talk.value).toBe('Saved by an earlier page');
    expect(localStorage.getItem(TALK_KEY)).toBe(talk.value);
    // A refused send leaves the draft unaddressed until the owner chooses a recipient again.
    expect(sendOf(talk).disabled).toBe(true);
    click(confirm());
    await choose();
    click(sendOf(talk));
    await expect.element(reason()).not.toBeInTheDocument();
    expect(storedDraft(localStorage, CANCEL_KEY).text).toBe('');
    await expect.poll(() => localStorage.getItem(TALK_KEY), { interval: 10 }).toBeNull();
    expect(sayInTalk).toHaveBeenCalledTimes(2);
  });

  it('reclaims a displaced draft after both publishing documents close', () => {
    const first = document.createElement('iframe');
    const second = document.createElement('iframe');
    document.body.append(first, second);
    try {
      const tab = first.contentWindow;
      const otherTab = second.contentWindow;
      if (tab === null || otherTab === null) throw new Error('Missing publishing document');
      const firstStore = new Drafts(tab);
      const secondStore = new Drafts(otherTab);
      firstStore.type(TALK_KEY, 'Earlier text');
      const earlier = storedDraft(tab.localStorage, TALK_KEY);
      const prototype = Object.getPrototypeOf(tab.localStorage) as Storage;
      const setItem = prototype.setItem;
      const random = vi.spyOn(crypto, 'getRandomValues');
      for (const word of [1, 2]) {
        random.mockImplementationOnce((values) => {
          if (!(values instanceof Uint32Array)) throw new Error('Expected the revision suffix words');
          return values.fill(word);
        });
      }
      const overlap: Partial<Record<'newest' | 'displaced', { record: string; text: string }>> = {};
      vi.spyOn(prototype, 'setItem').mockImplementation(function (this: Storage, key, text) {
        if (key.startsWith(TALK_REVISION)) {
          // Both documents choose a revision while the same earlier draft is current.
          secondStore.type(TALK_KEY, 'Second edit');
          const secondEdit = storedDraft(otherTab.localStorage, TALK_KEY);
          second.remove();
          overlap.newest = secondEdit;
          overlap.displaced = { record: key, text };
        }
        setItem.call(this, key, text);
      });
      firstStore.type(TALK_KEY, 'First edit');
      first.remove();
      const { newest, displaced } = overlap;
      if (newest === undefined || displaced === undefined) throw new Error('The two publications did not overlap');
      expect(displaced.record < newest.record).toBe(true);
      expect(localStorage.getItem(earlier.record)).toBeNull();
      expect(localStorage.getItem(displaced.record)).toBe(displaced.text);
      expect(localStorage.getItem(newest.record)).toBe(`t${newest.text}`);
      draw(2);
      expect((talkBox().element() as HTMLTextAreaElement).value).toBe('Second edit');
      expect(localStorage.getItem(displaced.record)).toBeNull();
      expect(localStorage.getItem(newest.record)).toBe(`t${newest.text}`);
    } finally {
      first.remove();
      second.remove();
    }
  });

  it('does not restore an earlier edit published after a newer edit was accepted', async () => {
    const frame = document.createElement('iframe');
    document.body.append(frame);
    try {
      const tab = frame.contentWindow;
      if (tab === null) throw new Error('No second document');
      const prototype = Object.getPrototypeOf(tab.localStorage) as Storage;
      const setItem = prototype.setItem;
      const delayed: { publish?: () => void } = {};
      vi.spyOn(prototype, 'setItem').mockImplementation(function (this: Storage, key, text) {
        if (key.startsWith(TALK_REVISION)) delayed.publish = () => setItem.call(this, key, text);
        else setItem.call(this, key, text);
      });
      new Drafts(tab).type(TALK_KEY, 'Late publication of an earlier edit');
      const { publish } = delayed;
      if (publish === undefined) throw new Error('No pending publication');
      draw(2);
      await choose();
      const box = talkBox().element() as HTMLTextAreaElement;
      type(box, 'Seen by the second writer');
      type(box, 'Newer message');
      click(sendOf(box));
      await expect.poll(() => box.value).toBe('');

      publish();
      closePanel();
      drafts = new Drafts();
      draw(2);
      expect((talkBox().element() as HTMLTextAreaElement).value).toBe('');
    } finally {
      frame.remove();
    }
  });

  it('publishes each edit with one write and keeps the earlier draft if publication fails', async () => {
    draw(2);
    // The recipient is a record of its own, written when the owner chooses it.
    await choose();
    const box = talkBox().element() as HTMLTextAreaElement;
    const write = vi.spyOn(Storage.prototype, 'setItem');
    type(box, 'Saved message');
    expect(write).toHaveBeenCalledTimes(1);
    const record = storedDraft(localStorage, TALK_KEY);
    expect(record.text).toBe('Saved message');

    write.mockImplementationOnce(() => {
      throw new DOMException('Storage is full', 'QuotaExceededError');
    });
    type(box, 'Visible edit');
    expect(box.value).toBe('Visible edit');
    expect(storedDraft(localStorage, TALK_KEY)).toEqual(record);
    expect(box.parentElement?.querySelector('[role="status"]')?.textContent).toContain('could not save');
  });

  it('reads and writes the same records of a field however many other keys storage holds', () => {
    const unsentOf = (n: number) => `wf-agents.draft.revision.${JSON.stringify(`wf-agents.console-talk.other-${n}`)}.1.${'0'.repeat(32)}`;
    const counts = (others: number) => {
      localStorage.clear();
      for (let n = 0; n < others; n += 1) {
        localStorage.setItem(`unrelated.${n}`, 'value');
        localStorage.setItem(unsentOf(n), 'tAn unsent draft');
      }
      const store = new Drafts();
      // The first use of the store in a page sweeps once, reading one record for each field.
      store.watch('wf-agents.console-talk.warm', () => undefined);
      const reads = vi.spyOn(Storage.prototype, 'getItem');
      const writes = vi.spyOn(Storage.prototype, 'setItem');
      const removals = vi.spyOn(Storage.prototype, 'removeItem');
      store.view(TALK_KEY);
      store.watch(TALK_KEY, () => undefined);
      store.type(TALK_KEY, 'First');
      store.type(TALK_KEY, 'Second');
      const called = [reads.mock.calls.length, writes.mock.calls.length, removals.mock.calls.length];
      vi.restoreAllMocks();
      return called;
    };
    const small = counts(512);
    expect(small[1]).toBe(2);
    expect(counts(4096)).toEqual(small);
  });

  it('removes a field whose send was accepted over a day ago, with its older records, and keeps the rest', async () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    const start = Date.parse('2026-01-01T00:00:00Z');
    const hours = (n: number) => start + n * 60 * 60 * 1000;
    const old = 'wf-agents.console-talk.old';
    const recent = 'wf-agents.console-talk.recent';
    const unsent = 'wf-agents.console-talk.unsent';
    const revision = (key: string, generation: number) => `wf-agents.draft.revision.${JSON.stringify(key)}.${generation}.${'0'.repeat(32)}`;

    vi.setSystemTime(hours(0));
    const earlier = new Drafts();
    earlier.type(old, 'Sent long ago');
    await earlier.send(old, async () => 'accepted');
    vi.setSystemTime(hours(23));
    earlier.type(recent, 'Sent yesterday');
    await earlier.send(recent, async () => 'accepted');
    earlier.type(unsent, 'Never sent');
    // An older revision of the field and plaintext from an older page would read back as drafts if the marker alone went.
    localStorage.setItem(revision(old, 1), 'tSent long ago');
    localStorage.setItem(old, 'Plaintext of an older page');
    const marker = storedDraft(localStorage, old).record;
    expect(localStorage.getItem(marker)).toMatch(/^a\d+$/);

    vi.setSystemTime(hours(25));
    const fresh = new Drafts();
    fresh.watch(unsent, () => undefined);
    expect(localStorage.getItem(marker)).toBeNull();
    expect(localStorage.getItem(revision(old, 1))).toBeNull();
    expect(localStorage.getItem(old)).toBeNull();
    expect(fresh.view(old).revision.text).toBe('');
    expect(new Drafts().view(old).revision.text).toBe('');
    expect(localStorage.getItem(storedDraft(localStorage, recent).record)).toMatch(/^a\d+$/);
    expect(fresh.view(unsent).revision.text).toBe('Never sent');
    vi.setSystemTime(hours(2000));
    new Drafts().watch(unsent, () => undefined);
    expect(storedDraft(localStorage, unsent).text).toBe('Never sent');
  });

  it('does not show a record in no known form as a draft, and replaces it with the next edit', () => {
    const unknown = `${TALK_REVISION}1.${'0'.repeat(32)}`;
    localStorage.setItem(unknown, 'Written by something else');
    draw(2);
    const box = talkBox().element() as HTMLTextAreaElement;
    expect(box.value).toBe('');
    type(box, 'New words');
    expect(storedDraft(localStorage, TALK_KEY).text).toBe('New words');
    expect(localStorage.getItem(unknown)).toBeNull();
  });

  it('leaves a marker where the owner deletes all the text, and the sweep removes it after a day', () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    const start = Date.parse('2026-01-01T00:00:00Z');
    vi.setSystemTime(start);
    const store = new Drafts();
    store.type(TALK_KEY, 'Words about to be deleted');
    store.type(TALK_KEY, '');
    const latest = storedDraft(localStorage, TALK_KEY);
    expect(latest.text).toBe('');
    expect(localStorage.getItem(latest.record)).toBe(`a${start}`);
    expect(Object.keys(localStorage).filter((key) => key.startsWith(TALK_REVISION))).toEqual([latest.record]);

    vi.setSystemTime(start + 25 * 60 * 60 * 1000);
    new Drafts().watch(TALK_KEY, () => undefined);
    expect(Object.keys(localStorage).filter((key) => key.startsWith('wf-agents.draft.'))).toEqual([]);
  });

  it('removes the saved earlier version when the send of an edit the browser refused to save is accepted', async () => {
    draw(2);
    await choose();
    const box = talkBox().element() as HTMLTextAreaElement;
    type(box, 'Saved message');
    vi.spyOn(Storage.prototype, 'setItem').mockImplementationOnce(() => {
      throw new DOMException('Storage is full', 'QuotaExceededError');
    });
    type(box, 'Sent words');
    expect(box.parentElement?.querySelector('[role="status"]')?.textContent).toContain('could not save');
    click(sendOf(box));
    await expect.poll(() => box.value).toBe('');
    expect(box.parentElement?.querySelector('[role="status"]')?.textContent ?? '').not.toContain('could not save');
    expect(Object.keys(localStorage).filter((key) => localStorage.getItem(key) === 'tSaved message')).toEqual([]);

    closePanel();
    drafts = new Drafts();
    draw(2);
    expect((talkBox().element() as HTMLTextAreaElement).value).toBe('');
  });

  it('removes the saved earlier version when the browser refuses the marker as well', async () => {
    draw(2);
    await choose();
    const box = talkBox().element() as HTMLTextAreaElement;
    type(box, 'Saved message');
    const write = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('Storage is full', 'QuotaExceededError');
    });
    type(box, 'Sent words');
    click(sendOf(box));
    await expect.poll(() => box.value).toBe('');
    expect(box.parentElement?.querySelector('[role="status"]')?.textContent ?? '').not.toContain('could not save');
    write.mockRestore();
    // The recipient chosen stays, a record of its own, so that the next message goes where the last one went.
    expect(Object.keys(localStorage).filter((key) => key.startsWith(TALK_REVISION))).toEqual([]);

    closePanel();
    drafts = new Drafts();
    draw(2);
    expect((talkBox().element() as HTMLTextAreaElement).value).toBe('');
  });

  // Decision the-items-window-says-why-its-work-is-first-in-the-merge-queue: the line that says an item is first stands
  // above the acts row, in the window. Fails where it takes no room or stands under the acts.
  it('puts the line of an item put first above the acts row', () => {
    draw(2, {}, FIXTURES, { queueFirst: { reason: 'The fix is urgent', by: 'Owner', time: 0 } });
    const line = document.querySelector('.cw-reason');
    if (line === null) throw new Error('No line that says the item is first');
    expect(line.textContent).toContain('First in the merge queue: The fix is urgent');
    expect(line.getBoundingClientRect().height).toBeGreaterThan(0);
    const acts = document.querySelector('.cw-acts');
    expect(line.getBoundingClientRect().bottom).toBeLessThanOrEqual(acts?.getBoundingClientRect().top ?? 0);
  });

  // Principle a-control-says-what-it-does: a control that cannot be used now says why.
  it('says why Cancel item cannot be pressed while a hold waits for its receipt', () => {
    const changeItems = vi.fn<NonNullable<Source['changeItems']>>().mockReturnValue(new Promise(() => undefined));
    draw(2, {}, { ...FIXTURES, changeItems });
    click(browserPage.getByRole('button', { name: 'Hold', exact: true }).element() as HTMLElement);
    const why = browserPage.getByRole('textbox', { name: 'Why it is put on hold' }).element() as HTMLTextAreaElement;
    type(why, 'Not this week');
    click(browserPage.getByRole('button', { name: 'Put on hold', exact: true }).element() as HTMLElement);
    expect(changeItems).toHaveBeenCalledTimes(1);
    expect(document.querySelector('.cw-ask [role="status"]')?.textContent).toBe(HOLD_WORDS.hold.pending);
    const trigger = cancel().element() as HTMLButtonElement;
    expect(trigger.disabled).toBe(true);
    expect(trigger.title).toBe(HOLD_WORDS.hold.pending);
  });

  it('removes only the emptied field when another field key extends it or holds dots and quotes', async () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    const start = Date.parse('2026-01-01T00:00:00Z');
    vi.setSystemTime(start);
    const emptied = ['wf-agents.console-talk.7', 'say "hi".1'];
    const kept = ['wf-agents.console-talk.7.1', 'say "hi".1.2', 'say "hi".1.2.3'];
    const store = new Drafts();
    for (const key of emptied) {
      store.type(key, 'Sent words');
      await store.send(key, async () => 'accepted');
    }
    for (const key of kept) store.type(key, `Unsent ${key}`);
    vi.setSystemTime(start + 25 * 60 * 60 * 1000);
    new Drafts().watch(kept[0], () => undefined);
    for (const key of emptied) {
      const prefix = `wf-agents.draft.revision.${JSON.stringify(key)}.`;
      expect(Object.keys(localStorage).filter((name) => name.startsWith(prefix))).toEqual([]);
      expect(storedDraft(localStorage, key).text).toBe('');
    }
    for (const key of kept) expect(storedDraft(localStorage, key).text).toBe(`Unsent ${key}`);
  });

  it('keeps text that looks like the stored form of an emptied field or of a draft', () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    const start = Date.parse('2026-01-01T00:00:00Z');
    vi.setSystemTime(start);
    const words = ['a1767225600000', 'a', 't', 'tt', 'ta5', ' ', '\n', '0'];
    for (const [n, text] of words.entries()) {
      const key = `wf-agents.console-talk.look-${n}`;
      new Drafts().type(key, text);
      expect(new Drafts().view(key).revision.text).toBe(text);
    }
    vi.setSystemTime(start + 2000 * 60 * 60 * 1000);
    new Drafts().watch('wf-agents.console-talk.look-0', () => undefined);
    for (const [n, text] of words.entries()) {
      expect(new Drafts().view(`wf-agents.console-talk.look-${n}`).revision.text).toBe(text);
    }
  });
});
