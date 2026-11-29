// @vitest-environment happy-dom
import '../dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { FlowPage } from '../App';
import { small } from '../testing';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  // The choice of the matrix or the flowchart is kept in the browser: each test opens the page as it is first shown.
  localStorage.clear();
});

function draw(): HTMLElement {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  act(() => root.render(<FlowPage definition={{ state: 'compiled', flow: small() }} />));
  unmount = () => act(() => root.unmount());
  return container;
}

function click(element: Element | null | undefined) {
  if (!element) throw new Error('nothing to click');
  act(() => (element as HTMLElement).click());
}

const button = (root: ParentNode, name: string) =>
  [...root.querySelectorAll('button')].find((b) => b.textContent === name);

/// Waits, letting the page go on, until `done` holds: the flowchart is read and laid out in its own time.
async function until(done: () => boolean) {
  for (let i = 0; i < 400 && !done(); i += 1) {
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 25));
    });
  }
  expect(done()).toBe(true);
}

/// Draws the page, which opens on the flowchart, once laid out.
async function flowchart(): Promise<HTMLElement> {
  const page = draw();
  await until(() => page.querySelector('.graph-cell') !== null);
  return page;
}

const texts = (root: ParentNode, selector: string) =>
  [...root.querySelectorAll(selector)].map((e) => e.textContent?.trim() ?? '');

describe('the switch between the matrix and the flowchart', () => {
  it('shows the flowchart first, the matrix once switched to, and the flowchart again as it was', async () => {
    const page = draw();
    const matrix = page.querySelector('.frame') as HTMLElement;
    expect(matrix.hidden).toBe(true);
    expect(button(page, 'Flowchart')?.getAttribute('aria-pressed')).toBe('true');
    await until(() => page.querySelector('.graph-cell') !== null);
    expect(texts(page, '.graph-cell .cell-id')).toEqual(['plan', 'judge', 'design', 'answer', 'check', 'merge']);
    expect(texts(page, '.legend li')).toContain('way back (1)');

    click(button(page, 'Matrix'));
    expect(matrix.hidden).toBe(false);
    expect(button(page, 'Matrix')?.getAttribute('aria-pressed')).toBe('true');
    expect((page.querySelector('.graph-place') as HTMLElement).hidden).toBe(true);
    expect(texts(page, 'thead .cell-head .cell-id')).toEqual(['plan', 'judge', 'design', 'answer', 'check', 'merge']);

    click(button(page, 'Flowchart'));
    expect(matrix.hidden).toBe(true);
    expect((page.querySelector('.graph-place') as HTMLElement).hidden).toBe(false);
  });

  it('opens on the one the owner last chose, kept in the browser', () => {
    click(button(draw(), 'Matrix'));
    unmount?.();
    const again = draw();
    expect((again.querySelector('.frame') as HTMLElement).hidden).toBe(false);
    expect(button(again, 'Matrix')?.getAttribute('aria-pressed')).toBe('true');
  });

  it("lays its line out in two rows: the flow's name, its facts and the switches, and under them the legend alone", async () => {
    const page = await flowchart();
    const rows = () =>
      [...page.querySelectorAll('.view-lines > .view-row')].map((r) =>
        [...r.children].map((c) => c.className.split(' ')[0]),
      );
    // The flow's name stands in the title, which holds the way back too where the flow is opened from the list.
    expect(rows()).toEqual([['view-title', 'view-facts', 'view-end'], ['legend']]);
    expect(page.querySelector('.view-row > .view-title > .view-name')).not.toBeNull();
    // The same two, in the same order, on both charts, the switch last at the right end.
    expect(texts(page, '.view-row .view-end > *')).toEqual(['Data arrows', 'MatrixFlowchart']);
    click(button(page, 'Matrix'));
    expect(rows()).toEqual([['view-title', 'view-facts', 'view-end'], ['legend']]);
    expect(texts(page, '.view-row .view-end > *')).toEqual(['Data arrows', 'MatrixFlowchart']);
  });
});

describe('choosing on the flowchart', () => {
  it('opens the panel of the cell chosen, what it is given beside it and the cells that write that lit', async () => {
    const page = await flowchart();
    click(page.querySelector('.graph-cell[data-node="c:design"]'));
    expect(page.querySelector('section[aria-label="Cell design"]')).not.toBeNull();
    expect(page.querySelector('.graph-cell[data-node="c:design"]')?.getAttribute('aria-pressed')).toBe('true');
    expect(texts(page, '.graph-context .graph-context-name')).toEqual(['plan']);
    // design watches plan: the matrix's watches ring, not the reads ring with a kind.
    expect(page.querySelector('.graph-context .part.watch')).not.toBeNull();
    expect(page.querySelector('.graph-context .part.read')).toBeNull();
    expect([...page.querySelectorAll('.graph-cell.lit')].map((e) => e.getAttribute('data-node'))).toEqual(['c:plan']);
    // Chosen again, it is let go of, as on the matrix.
    click(page.querySelector('.graph-cell[data-node="c:design"]'));
    expect(page.querySelector('section[aria-label="Cell design"]')).toBeNull();
    expect(page.querySelector('.graph-context')).toBeNull();
  });

  it('opens the panel of a block an arrow carries, of a key of the way into a cell, and of a tag', async () => {
    const page = await flowchart();
    const name = [...page.querySelectorAll('.graph-label .graph-name')].find((b) => b.textContent === 'opinions');
    click(name);
    expect(page.querySelector('section[aria-label="Block opinions"]')).not.toBeNull();
    const row = (key: string) =>
      [...page.querySelectorAll('.graph-way-in .graph-row')].find(
        (b) => b.querySelector('.graph-row-key')?.textContent === key,
      );
    // A fork on one block says the block, its values on its branches.
    click(page.querySelector('.graph-fork button[aria-label="fork on needs_design"]'));
    expect(page.querySelector('section[aria-label="Block needs_design"]')).not.toBeNull();
    expect(row('needs_design = yes')).toBeUndefined();
    // A fork on a named test lists its key.
    expect(row('test = has_comment')).toBeDefined();
    // A requires, after the matrix's square.
    expect(row('test = plan_confirmed')?.querySelector('.part.precondition')).not.toBeNull();
    click(row('test = plan_confirmed'));
    expect(page.querySelector('section[aria-label="Test plan_confirmed"]')).not.toBeNull();
    const tag = [...page.querySelectorAll('.graph-tag')].find(
      (b) => b.querySelector('.graph-tag-name')?.textContent === 'request',
    );
    expect(tag?.querySelector('.sign')?.getAttribute('aria-label')).toBe('people write it');
    click(tag);
    expect(page.querySelector('section[aria-label="Block request"]')).not.toBeNull();
  });
});

describe('the lines of the flowchart', () => {
  /// How many lines of a kind are drawn, and the words on the labels of that kind.
  const lines = (page: HTMLElement, line: string) => page.querySelectorAll(`.graph-lines g[data-line="${line}"]`).length;
  const labels = (page: HTMLElement, line: string) => texts(page, `.graph-label.${line}`);
  const toggle = (page: HTMLElement) => page.querySelector('.view-toggle input') as HTMLInputElement;
  const chooseCell = (page: HTMLElement, id: string) => click(page.querySelector(`.graph-cell[data-node="c:${id}"]`));
  /// Points at the first line of a kind that takes the pointer, and gives the line drawn for it then.
  const point = (page: HTMLElement, line: string) => {
    const id = page.querySelector(`.graph-lines g[data-line="${line}"][data-edge]`)?.getAttribute('data-edge');
    const hit = page.querySelector(`.graph-lines g[data-edge="${id}"] .graph-hit`);
    act(() => void hit?.dispatchEvent(new PointerEvent('pointerover', { bubbles: true })));
    return page.querySelector(`.graph-lines g[data-edge="${id}"] .graph-edge`);
  };

  it('draws the main path through one fork for each decision, a branch for each value, and the ways back, which stay as they are under the pointer', async () => {
    const page = await flowchart();
    // Nine steps, two of them out of the fork on needs_design and two out of the fork on has_comment, and the ways
    // through the two gates.
    expect(lines(page, 'main')).toBe(11);
    // A branch on a test is marked by the matrix's tick or cross, drawn, which says in its title whether the test
    // holds.
    expect(labels(page, 'main')).toEqual(
      expect.arrayContaining(['plan', 'yes', 'no', 'holds', 'does not hold design']),
    );
    const marks = [...page.querySelectorAll('.graph-label.main .graph-holds')].map((m) => m.getAttribute('aria-label'));
    expect(marks).toEqual(expect.arrayContaining(['holds', 'does not hold']));
    // plan's write runs judge, the next cell on the path: its name is on the step, with no second line.
    const onPath = [...page.querySelectorAll('.graph-label.main .graph-name')].find((b) => b.textContent === 'plan');
    expect(onPath?.getAttribute('aria-label')).toBe('Block plan, plan to judge');
    expect(lines(page, 'back')).toBe(1);
    expect(texts(page, '.legend li')).toEqual(expect.arrayContaining(['main path', 'watches', 'way back (1)', 'reads']));
    // Under the pointer a step of the main path takes the head of a line pointed at; a way back, in the accent
    // already, keeps its own (decision the-way-back-is-in-the-accent).
    expect(point(page, 'main')?.getAttribute('marker-end')).toBe('url(#graph-head-pointed-main)');
    expect(point(page, 'back')?.getAttribute('marker-end')).toBe('url(#graph-head-back)');
  });

  it('draws the arrows a write runs only for the cell chosen, its trunk named once, and all of them when switched on', async () => {
    const page = await flowchart();
    expect(page.querySelector('.view-toggle')?.textContent).toBe('Data arrows');
    expect(toggle(page).checked).toBe(false);
    // Nothing chosen: the main path and the ways back alone.
    expect(lines(page, 'data')).toBe(0);
    // plan writes what design and answer run: one trunk, drawn as two since design and answer stand on either side of
    // the main path, its name beside each.
    chooseCell(page, 'plan');
    expect(lines(page, 'data')).toBe(2);
    expect(labels(page, 'data')).toEqual(['plan', 'plan']);
    // design is run by plan's write: that arrow alone.
    chooseCell(page, 'design');
    expect(lines(page, 'data')).toBe(1);
    // judge writes nothing a cell after it runs but along the main path, and its way back is drawn anyway.
    chooseCell(page, 'judge');
    expect(lines(page, 'data')).toBe(0);
    expect(lines(page, 'back')).toBe(1);
    // Switched on, every one, the cells where they were.
    const before = (page.querySelector('.graph-cell[data-node="c:judge"]') as HTMLElement).style.cssText;
    click(toggle(page));
    expect(toggle(page).checked).toBe(true);
    expect(lines(page, 'data')).toBe(2);
    expect((page.querySelector('.graph-cell[data-node="c:judge"]') as HTMLElement).style.cssText).toBe(before);
    click(toggle(page));
    expect(lines(page, 'data')).toBe(0);
  });

  it('keeps the toggle in the view line while the matrix is shown, off, with its reason', () => {
    const page = draw();
    expect(toggle(page).disabled).toBe(false);
    click(button(page, 'Matrix'));
    expect(page.querySelector('.view-toggle')).not.toBeNull();
    expect(toggle(page).disabled).toBe(true);
    expect(page.querySelector('.view-toggle')?.getAttribute('title')).toContain('flowchart only');
  });
});
