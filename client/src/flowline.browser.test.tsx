// The flow view's line and the titles of the matrix's groups of rows in a real browser (Chromium), where they are laid
// out: the switch between the matrix and the flowchart stays where it is as the chart changes and as the arrows' switch
// is turned, and a group's title stays at the left of the frame while the frame scrolls sideways.

import './styles/tokens.css';
import './styles/parts.css';
import './styles/chart.css';
import './styles/graph.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import { FlowPage } from './App';
import { CHOICE_KEYS } from './kept';
import { cell, everyAgent, flowOf, small } from './testing';

describe('the flow view', () => {
  let host: HTMLDivElement;
  let unmount: () => void;
  afterEach(() => {
    unmount();
    host.remove();
    localStorage.clear();
  });

  const draw = (width: number, chart: 'matrix' | 'flowchart', flow = small()) => {
    localStorage.setItem(CHOICE_KEYS.flowView, chart);
    host = document.createElement('div');
    host.style.width = `${width}px`;
    document.body.append(host);
    const root = createRoot(host);
    flushSync(() => root.render(<FlowPage definition={{ state: 'compiled', flow }} />));
    unmount = () => root.unmount();
  };

  const choice = (name: string) =>
    [...host.querySelectorAll<HTMLButtonElement>('.switch-choice')].find((b) => b.textContent === name) as HTMLElement;

  /// Where the switch between the charts is, as the browser lays it out.
  const switchBox = () => {
    const box = (host.querySelector('.view-end .switch') as HTMLElement).getBoundingClientRect();
    return { left: box.left, right: box.right, top: box.top };
  };

  it('keeps the switch between the charts where it is when the chart changes and when the arrows’ switch is turned', async () => {
    const flow = flowOf(
      [cell('a', { tools: ['query'], watches: ['a_questions'], outputs: ['a_questions'] })],
      { a_questions: { outside: 'answer' } },
      'small',
      {},
      everyAgent({ reads: [['{each}_questions', ['a_questions']]], kinds: { '{each}_questions': 'all' } }),
    );
    draw(1200, 'matrix', flow);
    await expect.poll(() => host.querySelector('.view-end .switch')).not.toBeNull();
    const first = switchBox();
    await userEvent.click(choice('Flowchart'));
    await expect.poll(() => choice('Flowchart').getAttribute('aria-pressed')).toBe('true');
    expect(switchBox()).toEqual(first);
    await userEvent.click(host.querySelector('.view-toggle input') as HTMLElement);
    expect(switchBox()).toEqual(first);
    await userEvent.click(choice('Matrix'));
    await expect.poll(() => choice('Matrix').getAttribute('aria-pressed')).toBe('true');
    expect(switchBox()).toEqual(first);
  });

  it('keeps a group’s title at the left of the frame while the frame is scrolled sideways', async () => {
    draw(480, 'matrix');
    const frame = host.querySelector('.frame') as HTMLElement;
    const title = host.querySelector('.band-title > th') as HTMLElement;
    await expect.poll(() => frame.scrollWidth).toBeGreaterThan(frame.clientWidth);
    const before = title.getBoundingClientRect().left - frame.getBoundingClientRect().left;
    frame.scrollLeft = 120;
    await expect.poll(() => frame.scrollLeft).toBe(120);
    expect(title.getBoundingClientRect().left - frame.getBoundingClientRect().left).toBeCloseTo(before, 0);
  });

  it('marks both cells that end the work and draws neither path beyond its ending', async () => {
    const engine = { kind: 'engine' as const, line: null, task: null };
    const flow = flowOf([
      cell('choose', { outputs: ['result'] }),
      cell('complete', {
        ...engine,
        act: 'complete_unchanged',
        endsWork: true,
        when: [{ on: 'block', block: 'result', value: 'complete' }],
      }),
      cell('merge', {
        ...engine,
        act: 'merge',
        endsWork: true,
        when: [{ on: 'block', block: 'result', value: 'merge' }],
      }),
    ], { result: { values: ['complete', 'merge'] } });
    draw(1200, 'flowchart', flow);

    await expect.poll(() =>
      [...host.querySelectorAll('[data-node] .graph-badge')]
        .filter((badge) => badge.textContent === 'Ends work')
        .map((badge) => badge.closest('[data-node]')?.getAttribute('data-node')),
    ).toEqual(['c:complete', 'c:merge']);
    expect(host.querySelector('[data-edge="m:f:complete>c:complete"]')).not.toBeNull();
    expect(host.querySelector('[data-edge="m:f:complete>c:merge"]')).not.toBeNull();
    expect(host.querySelector('[data-edge^="m:c:complete>"], [data-edge^="m:c:merge>"]')).toBeNull();
  });
});
