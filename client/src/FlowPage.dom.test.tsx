// @vitest-environment happy-dom
import './dom-setup';

import { act } from 'react';
import { Look } from './system/settings/OthersSection';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { type Block, type Cell, type Definition, type Given, type SentPart, type SentPiece, load } from './api';
import { FlowPage, Shell } from './App';
import { cell, everyAgent, flowOf, small, test, tested } from './testing';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
});

/// Draws the page for this definition, with what an agent is sent where it is given, switched to the matrix, which
/// these tests are of, and gives its root.
function draw(definition: Definition, given?: Given): HTMLElement {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  act(() => root.render(<FlowPage definition={definition} given={given} />));
  unmount = () => act(() => root.unmount());
  const matrix = [...container.querySelectorAll('button')].find((b) => b.textContent === 'Matrix');
  if (matrix !== undefined) act(() => matrix.click());
  return container;
}

const texts = (root: HTMLElement, selector: string) =>
  [...root.querySelectorAll(selector)].map((e) => e.textContent?.trim() ?? '');

/// The words of each item of the lists in a part of a panel, each item's parts joined by one space.
const items = (root: HTMLElement) =>
  [...root.querySelectorAll('.uses li')].map((li) =>
    [...li.children]
      .map((c) => c.textContent?.trim())
      .join(' ')
      .replace(/\s+/g, ' '),
  );

function click(element: Element | null | undefined) {
  if (!element) throw new Error('nothing to click');
  act(() => (element as HTMLElement).click());
}

/// What the buttons of the cells' heads are called: each cell's id, title, line, and when it runs.
const headNames = (page: HTMLElement) =>
  [...page.querySelectorAll('thead .cell-head .head-button')].map((b) => b.getAttribute('aria-label'));

/// The rows of the data and of the groups a cell watches, in the band of the data, under its title.
const rows = (page: HTMLElement) => [...page.querySelectorAll('tbody.data tr:not(.band-title)')];

/// The row of a datum, or of a group, of this name.
const rowOf = (page: HTMLElement, name: string) =>
  rows(page).find((tr) => tr.querySelector('.block-name')?.textContent === name) as HTMLElement;

/// The row of a band over the blocks, by its kind (`line-row`, `condition-row`, `tool-row`, `every-row`) and its name.
const bandRow = (page: HTMLElement, kind: string, name: string) =>
  [...page.querySelectorAll(`tbody.band tr.${kind}`)].find(
    (tr) => tr.querySelector('.block-name')?.textContent === name,
  ) as HTMLElement;

describe('the chart', () => {
  it('shows one row for each datum, the cells across in the order of the walk, and what each cell does with each by its keys', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(texts(page, 'thead .cell-head .cell-id')).toEqual(['plan', 'judge', 'design', 'answer', 'check', 'merge']);
    expect(page.querySelector('tbody.triggers')).toBeNull();
    // The corner names the cells across and no kind of row: each group of rows has a title that says its own.
    expect(page.querySelector('thead th.corner')?.textContent?.trim()).toBe('Cells');
    // A datum a condition reads has its one row with the condition's, over the data's rows.
    expect(rows(page).map((tr) => tr.querySelector('.block-name')?.textContent)).toEqual([
      'request',
      'plan',
      'opinions',
      'design',
      'commented',
      'confirmed',
      'comments',
      'reply',
      'main',
      'ci',
    ]);
    // On a datum's row, the cells that write it, those it runs, with the kind each is given it in, and those that only
    // read it.
    expect(texts(rowOf(page, 'plan'), '.spot .visually-hidden')).toEqual([
      'plan outputs plan',
      'judge watches plan, last_and_latest',
      'design watches plan, last_and_latest',
      'answer watches plan, last_and_latest',
    ]);
    expect(texts(rowOf(page, 'ci'), '.spot .visually-hidden')).toEqual(['check outputs ci', 'merge watches ci']);
    // The datum its condition reads is on the condition's row, with the datum's tag, its values, and no other.
    expect(rowOf(page, 'needs_design')).toBeUndefined();
    const needs = bandRow(page, 'condition-row', 'needs_design');
    expect(texts(needs, '.spot .visually-hidden')).toEqual(['judge outputs needs_design', 'design when needs_design = yes']);
    expect(needs.querySelector('.block-values')?.textContent).toBe('yes|no');
    expect(texts(needs, '.row-label')).toEqual([]);
    // A head holds the id and, under it, the effort its rounds run at, as the cell's file writes it; its title, line,
    // when and requires are what its button is called, by their keys.
    expect(texts(page, 'thead .cell-head .head-button')).toEqual([
      'planhigh',
      'judgehigh',
      'designhigh',
      'answerhigh',
      'checkhigh',
      'mergehigh',
    ]);
    expect(texts(page, 'thead .cell-head .cell-effort')).toEqual(['high', 'high', 'high', 'high', 'high', 'high']);
    expect(headNames(page)[2]).toBe('design Design, builder, when needs_design = yes');
    expect(headNames(page)[3]).toBe(
      'answer Answer comments, builder, when test = has_comment, requires test = plan_confirmed',
    );
    // The one way back: judge writes the opinions plan watches, and the arrow is at plan's mark, on the opinions' row.
    expect(page.querySelector('.legend')?.textContent).toContain('way back (1)');
    const arrows = [...page.querySelectorAll('.arrow')];
    expect(arrows).toHaveLength(1);
    expect(arrows[0].closest('td')?.textContent).toBe('plan watches opinions, last_and_latest');
    // The legend names each mark by its key.
    expect(texts(page, '.legend li')).toEqual(expect.arrayContaining(['watches', 'reads', 'outputs', 'tools']));
    expect(texts(page, '.legend li').some((t) => t.includes('triggered_by') || t.includes('context'))).toBe(false);
  });

  it('draws each condition once, on its own row over the blocks: a block a when reads, or a named test', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(texts(page, 'tbody.band .condition-row .block-name')).toEqual([
      'needs_design',
      'has_comment',
      'plan_confirmed',
      'may_merge',
    ]);
    expect(texts(bandRow(page, 'condition-row', 'needs_design'), '.spot .visually-hidden')).toEqual([
      'judge outputs needs_design',
      'design when needs_design = yes',
    ]);
    expect(texts(bandRow(page, 'condition-row', 'has_comment'), '.spot .visually-hidden')).toEqual([
      'answer when test = has_comment',
    ]);
    expect(texts(bandRow(page, 'condition-row', 'may_merge'), '.spot .visually-hidden')).toEqual([
      'merge requires test = may_merge',
    ]);
    // What a test says is in the column of words, whether a cell's when names it or its requires.
    expect(bandRow(page, 'condition-row', 'has_comment').querySelector('.words')?.textContent).toBe(
      'The item has a comment',
    );
    expect(bandRow(page, 'condition-row', 'plan_confirmed').querySelector('.words')?.textContent).toBe(
      'The owner confirmed the plan',
    );
    // Nothing of the conditions stays on the blocks' rows.
    expect(texts(rowOf(page, 'commented'), '.spot .visually-hidden')).toEqual([]);
    expect(texts(rowOf(page, 'ci'), '.spot .visually-hidden')).toEqual(['check outputs ci', 'merge watches ci']);
    expect(page.querySelectorAll('tbody.data .part.condition')).toHaveLength(0);
    expect(page.querySelectorAll('tbody.data .part.precondition')).toHaveLength(0);
    expect(bandRow(page, 'condition-row', 'may_merge').querySelectorAll('.part.precondition')).toHaveLength(1);
    expect(bandRow(page, 'condition-row', 'needs_design').querySelectorAll('.part.holds')).toHaveLength(1);
    expect(page.querySelector('.legend')?.textContent).toContain('when no');
  });

  it('draws a datum a condition reads once, its marks beside the condition’s and its way back along it', () => {
    const flow = flowOf(
      [
        cell('r', { watches: ['ok'] }),
        cell('m', { requires: [{ on: 'block', block: 'ok', value: 'yes' }] }),
        cell('w', { outputs: ['ok'] }),
      ],
      { ok: { values: ['yes', 'no'] } },
    );
    const page = draw({ state: 'compiled', flow });
    expect(rowOf(page, 'ok')).toBeUndefined();
    const ok = bandRow(page, 'condition-row', 'ok');
    expect(texts(ok, '.spot .visually-hidden')).toEqual([
      'r watches ok, last_and_latest',
      'm requires ok = yes',
      'w outputs ok',
    ]);
    expect(page.querySelector('.legend')?.textContent).toContain('way back (1)');
    const spots = [...ok.querySelectorAll('td.spot')];
    expect(spots[0].querySelectorAll('.arrow')).toHaveLength(1);
    expect(spots.map((s) => s.querySelectorAll('.seg.back').length)).toEqual([1, 2, 1]);
    // Chosen, the datum's row says what the cell's file says of it beside the condition its cell names.
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    expect(ok.querySelector('.words')?.textContent).toBe('watches last_and_latest');
  });

  it('marks a when on a block by a tick for yes, a cross for no and the value itself for another', () => {
    const flow = flowOf(
      [
        cell('a', { outputs: ['x'] }),
        cell('b', { when: [{ on: 'block', block: 'x', value: 'yes' }] }),
        cell('c', { when: [{ on: 'block', block: 'x', value: 'no' }] }),
        cell('d', { when: [{ on: 'block', block: 'x', value: 'maybe' }] }),
        cell('e', { kind: 'engine', line: null, act: 'merge', task: null }),
      ],
      { x: { values: ['yes', 'no', 'maybe'], default: 'no' } },
    );
    const page = draw({ state: 'compiled', flow });
    const x = bandRow(page, 'condition-row', 'x');
    const spots = [...x.querySelectorAll('td.spot')];
    expect(spots[1].querySelector('.part.holds')?.getAttribute('d')).toBe('M5.5 12.5 L10 17 L18.5 7');
    expect(spots[2].querySelector('.part.holds')?.getAttribute('d')).toBe('M7 7 L17 17 M17 7 L7 17');
    expect(spots[3].querySelector('.spot-value')?.textContent).toBe('maybe');
    // What a block counts as before it is written is in the column of words, by its key.
    expect(x.querySelector('.words')?.textContent).toBe('default no');
    click(page.querySelectorAll('thead .cell-head .head-button')[2]);
    expect(x.querySelector('.words')?.textContent).toBe('when x = no');
  });

  it('opens a named test’s panel, with its file and its keys as written, from its row', () => {
    const page = draw({ state: 'compiled', flow: small() });
    click(bandRow(page, 'condition-row', 'has_comment').querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Test has_comment"]') as HTMLElement;
    expect(panel.querySelector('.drawer-belongs')?.textContent).toBe('tests/has_comment.toml');
    expect(texts(panel, '.status-line')).toEqual([
      'saysThe item has a comment',
      'kind any',
      'reads [commented]',
      'is yes',
    ]);
    expect(texts(panel, '.panel-part-label')).toEqual(['when 1']);
  });

  it('draws watches as a ring, reads as the ring with the kind inside, and says the kind of either on pointing at it', () => {
    const flow = flowOf(
      [
        cell('a', { outputs: ['x', 'y'] }),
        cell('b', { watches: ['x'], reads: ['y'], kinds: { x: 'all', y: 'latest' }, does: { x: 'Read x again.' } }),
        cell('e', { kind: 'engine', line: null, act: 'merge', task: null, watches: ['y'] }),
      ],
      { x: { what: 'The plan.' }, y: { what: 'The notes.' } },
    );
    const page = draw({ state: 'compiled', flow });
    const x = rowOf(page, 'x');
    const y = rowOf(page, 'y');
    expect(texts(x, '.spot .visually-hidden')).toEqual(['a outputs x', 'b watches x, all']);
    expect(texts(y, '.spot .visually-hidden')).toEqual(['a outputs y', 'b reads y, latest', 'e watches y']);
    const spots = (row: HTMLElement) => [...row.querySelectorAll('td.spot')];
    expect(spots(x)[1].querySelector('.part.watch')).not.toBeNull();
    expect(spots(x)[1].querySelector('.part.kind')).toBeNull();
    expect(spots(y)[1].querySelector('.part.read')).not.toBeNull();
    expect(spots(y)[1].querySelector('.part.kind')?.textContent).toBe('1');
    expect(spots(y)[2].querySelector('.part.watch')).not.toBeNull();
    expect(spots(x)[0].querySelector('.part.write')).not.toBeNull();
    // With b chosen, the words say what its file says of each row, and what it does when x is new.
    expect(x.querySelector('.words')?.textContent).toBe('The plan.');
    click(page.querySelectorAll('thead .cell-head .head-button')[1]);
    expect(x.querySelector('.words')?.textContent).toBe('watches all: Read x again.');
    expect(y.querySelector('.words')?.textContent).toBe('reads latest');
  });

  it('signs the source outside that writes a block on its row, and says it in its panel by its key', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(rowOf(page, 'main').querySelector('[title="from main"]')).not.toBeNull();
    expect(rowOf(page, 'plan').querySelector('[title^="from "]')).toBeNull();
    click(rowOf(page, 'main').querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Block main"]') as HTMLElement;
    expect(texts(panel, '.status-line')).toContain('written_byoutside main');
  });

  it('shows everything about a cell chosen by its column’s head, and about a block chosen from it', () => {
    const page = draw({ state: 'compiled', flow: small() });
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    const panel = page.querySelector('section[aria-label="Cell plan"]') as HTMLElement;
    expect(panel.textContent).toContain('line builder cells plan, design, answer');
    // What runs it, as its file's watches names it, each with its kind, who writes it and the ways back to it.
    expect(items(panel).slice(0, 3)).toEqual([
      '1 request kind last_and_latest written_by people',
      '2 opinions kind last_and_latest written_by judge, people way_back [judge]',
      'plan read_by cells judge, design, answer',
    ]);
    click([...panel.querySelectorAll('button.link')].find((b) => b.textContent === 'opinions'));
    const block = page.querySelector('section[aria-label="Block opinions"]') as HTMLElement;
    expect(items(block)).toEqual(['judge to plan watches [opinions]']);
  });

  it('shows an agent’s cell’s task with its line breaks, and the act that carries out an engine’s cell', () => {
    const page = draw({ state: 'compiled', flow: small() });
    const heads = page.querySelectorAll('thead .cell-head .head-button');
    click(heads[0]);
    const plan = page.querySelector('section[aria-label="Cell plan"]') as HTMLElement;
    expect(texts(plan, '.panel-part-label')).toEqual(['watches 2', 'outputs 1', 'task', 'line']);
    expect(plan.querySelector('.content')?.textContent).toBe('Write the plan from the request.\nSay what it leaves out.');
    click(heads[4]);
    const check = page.querySelector('section[aria-label="Cell check"]') as HTMLElement;
    expect(texts(check, '.panel-part-label')).toEqual(['watches 2', 'outputs 1', 'act']);
    const act = [...check.querySelectorAll('.panel-part')].find((p) => p.querySelector('.panel-part-label')?.textContent === 'act');
    expect(act?.querySelector('.mono')?.textContent).toBe('check');
  });

  it('marks among what a cell may write the blocks it writes every time, by their key', () => {
    const flow = flowOf([cell('plan', { watches: ['opinions'] }), cell('judge', { outputs: ['opinions', 'verdict'], mustWrite: ['verdict'] })], {
      opinions: {},
      verdict: { values: ['yes', 'no'], shown: true },
    });
    const page = draw({ state: 'compiled', flow });
    click(page.querySelectorAll('thead .cell-head .head-button')[1]);
    const panel = page.querySelector('section[aria-label="Cell judge"]') as HTMLElement;
    const outputs = [...panel.querySelectorAll('.panel-part')].find((p) =>
      p.querySelector('.panel-part-label')?.textContent?.startsWith('outputs'),
    ) as HTMLElement;
    expect(items(outputs)).toEqual(['opinions read_by cells plan way_back [plan]', 'verdict must_write true read_by shown true']);
  });

  it('shows everything about a block chosen by its row’s name', () => {
    const page = draw({ state: 'compiled', flow: small() });
    click(rowOf(page, 'ci').querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Block ci"]') as HTMLElement;
    expect(panel.textContent).toContain('values [green, red]');
    expect(texts(panel, '.status-line')).toContain('read_bycells merge tests may_merge');
    expect(panel.querySelector('[title="kind none, reads [ci], is red"]')?.textContent).toBe('may_merge');
    expect(rowOf(page, 'ci').className).toContain('chosen');
  });

  it('gives each cell’s column an edge to drag', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(page.querySelectorAll('thead .cell-head .edge')).toHaveLength(6);
  });
});

describe('the column of words', () => {
  const flow = () =>
    flowOf(
      [
        cell('a', { title: 'First', outputs: ['x', 'y'], mustWrite: ['x'] }),
        cell('b', {
          title: 'Second',
          when: [{ on: 'block', block: 'y', value: 'yes' }],
          watches: ['x', 'said'],
          kinds: { x: 'latest' },
          does: { x: 'Judge it again.' },
          outputs: ['said'],
        }),
      ],
      { x: { what: 'The plan.' }, y: { values: ['yes', 'no'] }, said: { people: true, what: 'What was said of it.' } },
    );
  /// The words of each datum's row, by its block.
  const words = (page: HTMLElement) =>
    Object.fromEntries(
      rows(page).map((tr) => [tr.querySelector('.block-name')?.textContent, tr.querySelector('.words')?.textContent]),
    );

  it('says what each block is, and of the cell chosen what its file says of each block it has to do with', () => {
    const page = draw({ state: 'compiled', flow: flow() });
    // y, which a condition reads, has its one row with the condition's, its words there.
    const y = () => bandRow(page, 'condition-row', 'y').querySelector('.words')?.textContent;
    expect(words(page)).toEqual({ x: 'The plan.', said: 'What was said of it.' });
    expect(y()).toBe('');
    expect(page.querySelector('.words-label')?.textContent).toBe('What each row is');
    expect(page.querySelector('.words-about')?.textContent).toBe('');

    const heads = page.querySelectorAll('thead .cell-head .head-button');
    click(heads[1]);
    expect(words(page)).toEqual({
      x: 'watches latest: Judge it again.',
      said: 'watches last_and_latest; outputs: What was said of it.',
    });
    // Its when is said on the condition's row, once.
    expect(y()).toBe('when y = yes');
    expect(page.querySelector('.words-label')?.textContent).toBe('What b says of each row');
    expect(page.querySelector('.words-about')?.textContent).toBe('b Second · builder · when y = yes');

    click(heads[0]);
    expect(words(page)).toEqual({ x: 'must_write: The plan.', said: 'What was said of it.' });
    expect(y()).toBe('outputs');
    expect(rowOf(page, 'said').querySelector('.words')?.className).toContain('beside');
  });

  it('says what a block is in the block’s panel too, by its key', () => {
    const page = draw({ state: 'compiled', flow: flow() });
    click(rowOf(page, 'x').querySelector('.head-button'));
    expect(texts(page.querySelector('section[aria-label="Block x"]') as HTMLElement, '.status-line')).toContain(
      'whatThe plan.',
    );
    click(bandRow(page, 'condition-row', 'y').querySelector('.head-button'));
    const y = page.querySelector('section[aria-label="Block y"]') as HTMLElement;
    expect(texts(y, '.status-line').some((line) => line.startsWith('what'))).toBe(false);
  });

  it('names over the words the cell under the pointer, and else the cell chosen', () => {
    const page = draw({ state: 'compiled', flow: flow() });
    const heads = page.querySelectorAll('thead .cell-head .head-button');
    const point = (at: Element | null) => act(() => void at?.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })));
    click(heads[1]);
    point(heads[0]);
    expect(page.querySelector('.words-about')?.textContent).toBe('a First · builder');
    // The rows still say what the chosen cell says.
    expect(page.querySelector('.words-label')?.textContent).toBe('What b says of each row');
    point(page.querySelector('.words-head'));
    expect(page.querySelector('.words-about')?.textContent).toBe('b Second · builder · when y = yes');
  });
});

describe('a test of what stands', () => {
  it('is named by its key in the head of the cell that waits on it, and in its panel with what it says', () => {
    const approved = test('approved', 'No judge refuses', 'noneStanding', ['verdict', 'deep_verdict'], 'no');
    const flow = flowOf(
      [
        cell('judge', { outputs: ['verdict', 'deeper'] }),
        cell('deep', { when: [{ on: 'block', block: 'deeper', value: 'yes' }], outputs: ['deep_verdict'] }),
        cell('merge', { kind: 'engine', line: null, effort: null, requires: tested(approved) }),
      ],
      { verdict: { values: ['yes', 'no'] }, deeper: { values: ['yes', 'no'] }, deep_verdict: { values: ['yes', 'no'] } },
    );
    const page = draw({ state: 'compiled', flow });
    expect(headNames(page)[2]).toBe('merge merge, engine, requires test = approved');
    click(page.querySelectorAll('thead .cell-head .head-button')[2]);
    expect(texts(page.querySelector('section[aria-label="Cell merge"]') as HTMLElement, '.status-line')).toContain(
      'requires test = approvedNo judge refuses',
    );
  });
});

describe('a when or a requires of several keys', () => {
  it('draws each key in its own row and says them all, a requires on a block by its value', () => {
    const flow = flowOf(
      [
        cell('a', { outputs: ['x', 'y'] }),
        cell('b', {
          when: [
            { on: 'block', block: 'x', value: 'yes' },
            { on: 'block', block: 'y', value: 'no' },
          ],
          requires: [{ on: 'block', block: 'deps', value: 'merged' }],
        }),
      ],
      {
        x: { values: ['yes', 'no'] },
        y: { values: ['yes', 'no'] },
        deps: { values: ['merged', 'open'], outside: 'items' },
      },
    );
    const page = draw({ state: 'compiled', flow });
    expect(texts(page, 'tbody.band .condition-row .block-name')).toEqual(['x', 'y', 'deps']);
    // Each datum's one row there carries a's write of it too.
    expect(texts(bandRow(page, 'condition-row', 'x'), '.spot .visually-hidden')).toEqual(['a outputs x', 'b when x = yes']);
    expect(texts(bandRow(page, 'condition-row', 'y'), '.spot .visually-hidden')).toEqual(['a outputs y', 'b when y = no']);
    expect(texts(bandRow(page, 'condition-row', 'deps'), '.spot .visually-hidden')).toEqual([
      'b requires deps = merged',
    ]);
    expect(bandRow(page, 'condition-row', 'deps').querySelectorAll('.part.precondition')).toHaveLength(1);
    expect(headNames(page)[1]).toBe('b b, builder, when x = yes, y = no, requires deps = merged');
    click(page.querySelectorAll('thead .cell-head .head-button')[1]);
    expect(bandRow(page, 'condition-row', 'deps').querySelector('.words')?.textContent).toBe('requires deps = merged');
    const panel = page.querySelector('section[aria-label="Cell b"]') as HTMLElement;
    expect(texts(panel, '.status-line')).toEqual(['when x = yes, y = no', 'requires deps = merged']);
  });
});

describe("a cell that takes the project's turn", () => {
  it('says in its panel that it takes the turn, and a cell that does not says nothing of it', () => {
    const panelOf = (takesTurn: boolean) => {
      const page = draw({ state: 'compiled', flow: flowOf([cell('check', { takesTurn })], {}) });
      click(page.querySelector('thead .cell-head .head-button'));
      return page.querySelector('section[aria-label="Cell check"]') as HTMLElement;
    };
    expect(texts(panelOf(true), '.status-line')).toEqual(['takes_turn true']);
    expect(texts(panelOf(false), '.status-line')).toEqual([]);
  });
});

describe('a cell that gathers what runs it', () => {
  it('says in its panel what it gathers as its file writes it, and a cell that gathers nothing says nothing of it', () => {
    const panelOf = (gathers: Cell['gathers']) => {
      const page = draw({ state: 'compiled', flow: flowOf([cell('keep', { watches: ['happened'], gathers })], {}) });
      click(page.querySelector('thead .cell-head .head-button'));
      return page.querySelector('section[aria-label="Cell keep"]') as HTMLElement;
    };
    const gathers = { data: ['happened', 'architects'], wait: '10m', versions: 20 };
    expect(texts(panelOf(gathers), '.status-line')).toEqual([
      'gathers { data = ["happened", "architects"], wait = "10m", versions = 20 }',
    ]);
    expect(texts(panelOf(undefined), '.status-line')).toEqual([]);
  });
});

describe('what an agent is sent', () => {
  const text = (t: string): SentPiece => ({ piece: 'text', text: t });
  const part = (fields: Partial<SentPart> & Pick<SentPart, 'what' | 'carried' | 'name' | 'source'>): SentPart => ({
    only: null,
    block: null,
    kind: null,
    pieces: [],
    held: [],
    heldNew: [],
    whole: [],
    items: [],
    after: [],
    ...fields,
  });
  /// The form of a return in its three parts: its kinds, one of which holds a field of the engine's and the blocks of
  /// the line; the flow's tools, which the other kind holds; and the blocks of the line.
  const FORM = JSON.stringify({
    type: 'object',
    properties: {
      tools: { type: 'object', properties: {} },
      outcome: {
        type: 'object',
        properties: { dealt_with: { type: 'array', items: { type: 'string' } }, outputs: { type: 'object' } },
        required: ['dealt_with'],
      },
    },
  });
  const TOOLS = JSON.stringify({
    type: 'object',
    properties: { query: { type: 'array', items: { type: 'object', properties: { sql: { type: 'string' } } } } },
  });
  const OUTPUTS = JSON.stringify({ type: 'object', properties: { plan: { type: 'string' } } });
  const given = (): Given => ({
    state: 'compiled',
    cells: {
      plan: [
        part({
          what: 'program',
          carried: 'program',
          name: 'program',
          source: 'agents/program.toml',
          pieces: [text('You run in a program.')],
        }),
        part({ what: 'form', carried: 'call', name: 'form', source: 'agents/return.toml', pieces: [text(FORM)] }),
        part({ what: 'form', carried: 'call', name: 'tools', source: 'flow.toml, agents/tools/', pieces: [text(TOOLS)] }),
        part({
          what: 'form',
          carried: 'call',
          name: 'outputs',
          source: 'cells/plan.toml, blocks/plan.toml',
          pieces: [text(OUTPUTS)],
        }),
        part({
          what: 'system',
          carried: 'system',
          name: 'general',
          source: 'rules/general.md',
          pieces: [text('Be exact.')],
        }),
        part({
          what: 'input',
          carried: 'message',
          name: 'request',
          source: 'blocks/request.toml',
          block: 'request',
          kind: 'latest',
          pieces: [text('The request:\n'), { piece: 'slot', name: 'request' }],
          held: [text('The request is as before.')],
          heldNew: [text('The request is here already.')],
        }),
        part({
          what: 'task',
          carried: 'message',
          name: 'task',
          source: 'cells/plan.toml',
          pieces: [text('Write the plan.')],
        }),
      ],
    },
    acts: {
      check: {
        source: 'acts/check.toml',
        words: [['passed', [text('The check passed on '), { piece: 'slot', name: 'head' }]]],
      },
    },
    toolFiles: {
      query: { source: 'agents/tools/query.toml', words: [['what', [text('Reads what the engine holds.')]]] },
    },
    unknown: [],
    unchecked: null,
  });
  /// A part of a panel, by its label.
  const partOf = (panel: HTMLElement, label: string) =>
    [...panel.querySelectorAll('.panel-part')].find((p) =>
      p.querySelector('.panel-part-label')?.textContent?.startsWith(label),
    ) as HTMLElement;

  it('shows an agent’s cell’s parts by the way each reaches it, each with its key, attributes and file', () => {
    const page = draw({ state: 'compiled', flow: small() }, given());
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    const panel = page.querySelector('section[aria-label="Cell plan"]') as HTMLElement;
    expect(texts(panel, '.panel-part-label')).toEqual(['watches 2', 'program 4', 'System prompt 1', 'Message 2']);
    // What runs it, as its file's watches names it, with the kind it is given each in.
    expect(items(partOf(panel, 'watches'))).toEqual(['request kind last_and_latest', 'opinions kind last_and_latest']);
    expect(items(partOf(panel, 'System prompt'))).toEqual([
      'line builder cells plan, design, answer',
      '5 general rules/general.md 9 characters Show the text',
    ]);
    // The content of a block is shown as sent, with each place filled in a run by its name, and what is sent where the
    // session holds it already; the task is folded.
    expect(items(partOf(panel, 'Message'))).toEqual([
      '6 request kind latest blocks/request.toml The request: {request} held The request is as before. held_new The request is here already.',
      '7 task cells/plan.toml 15 characters Show the text',
    ]);
  });

  it('shows each line of what is new by its datum’s name, and what follows the lines', () => {
    const shown = given();
    if (shown.state !== 'compiled') throw new Error('compiled');
    shown.cells.plan.push(
      part({
        what: 'message',
        carried: 'message',
        name: 'new',
        source: 'agents/message/message.toml',
        pieces: [text('Why:')],
        items: [
          ['request', [text(' request')]],
          ['opinions', [text(' opinions')]],
        ],
        after: [text(' Name them.')],
      }),
    );
    const page = draw({ state: 'compiled', flow: small() }, shown);
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    const panel = page.querySelector('section[aria-label="Cell plan"]') as HTMLElement;
    expect(items(partOf(panel, 'Message'))[2]).toBe(
      '8 new agents/message/message.toml Why: request request opinions opinions after Name them.',
    );
  });

  it('says what was not checked for want of the project’s declaration, and why, above the unknown names', () => {
    const shown = given();
    if (shown.state !== 'compiled') throw new Error('compiled');
    const why = 'The names of the project’s settings were not checked, since no declaration of the project was read.';
    shown.unchecked = why;
    shown.unknown = [{ name: 'no_such_thing', source: 'rules/general.md' }];
    const page = draw({ state: 'compiled', flow: small() }, shown);
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    const panel = page.querySelector('section[aria-label="Cell plan"]') as HTMLElement;
    expect(texts(panel, '.panel-part-label')).toEqual([
      'watches 2',
      'Not checked',
      'Unknown names 1',
      'program 4',
      'System prompt 1',
      'Message 2',
    ]);
    expect(partOf(panel, 'Not checked').querySelector('p')?.textContent).toBe(why);
  });

  it('says the file a task is written in beside the task', () => {
    const flow = small();
    flow.cells[0].taskFile = 'tasks/plan.md';
    const page = draw({ state: 'compiled', flow }, given());
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    const panel = page.querySelector('section[aria-label="Cell plan"]') as HTMLElement;
    expect(items(partOf(panel, 'Message'))[1]).toBe(
      '7 task file tasks/plan.md cells/plan.toml 15 characters Show the text',
    );
  });

  it('draws each of the form’s three parts as a tree of its own, each by its key and its files, nothing twice', () => {
    const page = draw({ state: 'compiled', flow: small() }, given());
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    const panel = page.querySelector('section[aria-label="Cell plan"]') as HTMLElement;
    const row = (key: string) =>
      [...partOf(panel, 'program').querySelectorAll('.uses li')].find(
        (li) => li.children[1]?.textContent === key,
      ) as HTMLElement;
    expect(items(partOf(panel, 'program')).slice(1)).toEqual([
      `2 form agents/return.toml ${FORM.length} characters Show the text`,
      `3 tools flow.toml, agents/tools/ ${TOOLS.length} characters Show the text`,
      `4 outputs cells/plan.toml, blocks/plan.toml ${OUTPUTS.length} characters Show the text`,
    ]);
    for (const key of ['form', 'tools', 'outputs']) {
      expect(row(key).querySelector('.form-tree')).toBeNull();
      click([...row(key).querySelectorAll('button')].find((b) => b.textContent === 'Show the text'));
    }
    // The kinds and the engine's fields, the kind that asks for tools holding none of them.
    expect(texts(row('form'), '.form-tree .tree-kind')).toEqual(['tools', 'outcome']);
    expect(texts(row('form'), '.form-tree .tree-tool')).toEqual([]);
    expect(texts(row('form'), '.form-tree .tree-required')).toEqual(['*']);
    // The flow's tools, and the line's blocks, each at the top of a tree of its own.
    expect(texts(row('tools'), '.form-tree .tree-tool')).toEqual(['query']);
    expect(texts(row('tools'), '.form-tree .tree-kind')).toEqual([]);
    expect(texts(row('outputs'), '.form-tree .tree-own')).toEqual(['plan']);
    expect(texts(row('outputs'), '.form-tree .tree-kind')).toEqual([]);
  });

  it('shows what an engine’s cell’s act writes, each text by its key as its file writes it', () => {
    const page = draw({ state: 'compiled', flow: small() }, given());
    click(page.querySelectorAll('thead .cell-head .head-button')[4]);
    const panel = page.querySelector('section[aria-label="Cell check"]') as HTMLElement;
    const act = partOf(panel, 'act');
    expect(texts(act, 'p .mono')).toEqual(['check', 'acts/check.toml']);
    expect(items(act)).toEqual(['passed The check passed on {head}']);
  });

  it('shows what the engine writes of a block it writes, each text by its key', () => {
    const flow = small();
    (flow.blocks.find((b) => b.name === 'main') as Block).writes = [
      [
        'text',
        [text('The main branch '), { piece: 'slot', name: 'main' }, text(' is at '), { piece: 'slot', name: 'head' }],
      ],
    ];
    const page = draw({ state: 'compiled', flow }, given());
    click(rowOf(page, 'main').querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Block main"]') as HTMLElement;
    expect(texts(panel, '.panel-part-label')).toEqual(['writes 1']);
    expect(items(partOf(panel, 'writes'))).toEqual(['text The main branch {main} is at {head}']);
  });

  it('opens a tool from its row with its file and its keys as written', () => {
    const page = draw({ state: 'compiled', flow: flowOf([cell('a', { tools: ['query'] })], {}) }, given());
    click(bandRow(page, 'tool-row', 'query').querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Tool query"]') as HTMLElement;
    expect(panel.querySelector('.drawer-belongs')?.textContent).toBe('agents/tools/query.toml');
    expect(items(panel)).toEqual(['what Reads what the engine holds.']);
  });

  it('says why it could not be read, over the chart and in a tool’s panel, and shows the flow without it', () => {
    const why = 'agents/return.toml cannot be read';
    const flow = flowOf([cell('a', { tools: ['query'] })], {});
    const page = draw({ state: 'compiled', flow }, { state: 'unreadable', why });
    expect(page.querySelector('.read-failed')?.textContent).toBe(
      `What an agent is sent could not be read, and the flow is shown without it: ${why}`,
    );
    expect(page.querySelector('.matrix')).not.toBeNull();
    click(bandRow(page, 'tool-row', 'query').querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Tool query"]') as HTMLElement;
    expect(panel.querySelector('.read-failed')?.textContent).toBe(`The tool's file could not be read: ${why}`);
  });

  it('is said to have failed with why where its read fails, and the flow is read all the same', async () => {
    const flow = small();
    vi.stubGlobal(
      'fetch',
      vi.fn(async (path: string) =>
        path === '/api/v1/flows/small'
          ? new Response(JSON.stringify({ state: 'compiled', flow }), { status: 200 })
          : new Response('the flows are not known', { status: 500 }),
      ),
    );
    try {
      const { definition, given } = await load('small');
      expect(definition.state).toBe('compiled');
      expect(given).toEqual({ state: 'unreadable', why: '/api/v1/flows/small/given answered 500: the flows are not known' });
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

describe('the flow and what its agents are sent, read by the flow’s name', () => {
  it('are each the flow’s own, at the address of the name as it is encoded', async () => {
    const [flowA, flowB] = [small(), small()];
    flowA.name = 'a';
    flowB.name = 'b c/d';
    const answers: Record<string, unknown> = {
      '/api/v1/flows/a': { state: 'compiled', flow: flowA },
      '/api/v1/flows/a/given': { state: 'notCompiled' },
      '/api/v1/flows/b%20c%2Fd': { state: 'compiled', flow: flowB },
      '/api/v1/flows/b%20c%2Fd/given': { state: 'unreadable', why: 'for b' },
    };
    vi.stubGlobal(
      'fetch',
      vi.fn(async (path: string) =>
        path in answers
          ? new Response(JSON.stringify(answers[path]), { status: 200 })
          : new Response('no such flow', { status: 404 }),
      ),
    );
    try {
      const [a, b] = [await load('a'), await load('b c/d')];
      expect(a.definition.state === 'compiled' && a.definition.flow.name).toBe('a');
      expect(a.given).toEqual({ state: 'notCompiled' });
      expect(b.definition.state === 'compiled' && b.definition.flow.name).toBe('b c/d');
      expect(b.given).toEqual({ state: 'unreadable', why: 'for b' });
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

describe('a task written in a file of its own', () => {
  it('is shown as written, with the file it comes from as a key', () => {
    const flow = flowOf([cell('a', { taskFile: 'tasks/better_way.md', outputs: ['x'] })], { x: { shown: true } });
    const page = draw({ state: 'compiled', flow });
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    const panel = page.querySelector('section[aria-label="Cell a"]') as HTMLElement;
    const task = [...panel.querySelectorAll('.panel-part')].find(
      (p) => p.querySelector('.panel-part-label')?.textContent === 'task',
    );
    expect(task?.textContent).toContain('file tasks/better_way.md');
    expect(task?.querySelector('.content')?.textContent).toBe('Do the part of a.');
  });
});

describe('a group a cell watches by its name', () => {
  // r watches the group planned: a new version of a, which w writes, or of b, which v writes after it.
  const flow = () =>
    flowOf(
      [
        cell('w', { outputs: ['a'] }),
        cell('r', { title: 'Review', watches: [{ group: 'planned', blocks: ['a', 'b'] }], does: { planned: 'Look again.' } }),
        cell('v', { outputs: ['b'] }),
      ],
      { a: {}, b: {} },
    );

  it('has a row of its own over its blocks, as flow.toml names it, opening the group’s panel', () => {
    const page = draw({ state: 'compiled', flow: flow() });
    const row = rowOf(page, 'planned');
    expect(row.querySelector('.row-label')).toBeNull();
    expect(row.querySelector('.head-button')?.getAttribute('aria-label')).toBe('Group planned');
    expect(row.querySelector('.words')?.textContent).toBe('[a, b]');
    expect(texts(row, '.spot .visually-hidden')).toEqual(['w outputs a', 'r watches planned', 'v outputs b']);
    expect(row.querySelectorAll('.arrow')).toHaveLength(1);
    // Its blocks' rows name the group, and mark nothing under r, which the group's row marks.
    expect(rowOf(page, 'a').querySelector('.row-label')?.textContent).toBe('planned');
    expect(texts(rowOf(page, 'a'), '.spot .visually-hidden')).toEqual(['w outputs a']);
    click(page.querySelectorAll('thead .cell-head .head-button')[1]);
    expect(row.querySelector('.words')?.textContent).toBe('watches: Look again.');
    expect(rowOf(page, 'a').querySelector('.words')?.textContent).toBe('watches planned, last_and_latest');
    click(row.querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Group planned"]') as HTMLElement;
    expect(panel.querySelector('.drawer-belongs')?.textContent).toBe('flow.toml');
    expect(texts(panel, '.status-line')).toEqual([]);
    // Its blocks, the cells that watch it, and the way back through it: v writes b after r.
    expect(texts(panel, '.panel-part-label')).toEqual(['blocks 2', 'watches 1', 'way_back 1']);
    expect(items(panel)).toEqual(['a', 'b', 'r Review', 'v to r']);
    expect(row.className).toContain('chosen');
  });

  it('is said in a cell’s panel by its group, and a way back through each of the group’s blocks', () => {
    const page = draw({ state: 'compiled', flow: flow() });
    click(page.querySelectorAll('thead .cell-head .head-button')[1]);
    const panel = page.querySelector('section[aria-label="Cell r"]') as HTMLElement;
    const watches = [...panel.querySelectorAll('.panel-part')].find((p) =>
      p.querySelector('.panel-part-label')?.textContent?.startsWith('watches'),
    ) as HTMLElement;
    expect(items(watches)).toEqual([
      '1 planned group [a, b] kinds [a last_and_latest, b last_and_latest] way_back [v] do Look again.',
    ]);
    click(rowOf(page, 'b').querySelector('.head-button'));
    const block = page.querySelector('section[aria-label="Block b"]') as HTMLElement;
    expect(items(block)).toEqual(['v to r watches [planned]']);
  });

  it('marks a cell that reads it on each of its blocks’ rows, with each block’s kind', () => {
    const read = flowOf(
      [cell('w', { outputs: ['a', 'b'] }), cell('t', { reads: [{ group: 'planned', blocks: ['a', 'b'] }], kinds: { a: 'all', b: 'latest' } })],
      { a: {}, b: {} },
    );
    const page = draw({ state: 'compiled', flow: read });
    expect(rowOf(page, 'planned')).toBeUndefined();
    expect(texts(rowOf(page, 'a'), '.spot .visually-hidden')).toEqual(['w outputs a', 't reads a, all']);
    expect(texts(rowOf(page, 'b'), '.spot .visually-hidden')).toEqual(['w outputs b', 't reads b, latest']);
  });
});

describe('a way back between two cells that never both run', () => {
  // reader runs when deep is no; writer, which writes x after it, when deep is yes: the two never both run, and only
  // both, which always runs, sends the work back to reader.
  const deep = (value: string) => [{ on: 'block' as const, block: 'deep', value }];
  const flow = () =>
    flowOf(
      [
        cell('first', { outputs: ['x', 'deep'] }),
        cell('reader', { watches: ['x'], when: deep('no') }),
        cell('writer', { outputs: ['x'], when: deep('yes') }),
        cell('both', { outputs: ['x'] }),
      ],
      { x: {}, deep: { values: ['yes', 'no'] } },
    );
  /// A part of a panel, by its label.
  const partOf = (panel: HTMLElement, label: string) =>
    [...panel.querySelectorAll('.panel-part')].find((p) =>
      p.querySelector('.panel-part-label')?.textContent?.startsWith(label),
    ) as HTMLElement;

  it('is neither counted in the legend nor listed in the block’s panel', () => {
    const page = draw({ state: 'compiled', flow: flow() });
    expect(page.querySelector('.legend')?.textContent).toContain('way back (1)');
    expect(page.querySelectorAll('.arrow')).toHaveLength(1);
    click(rowOf(page, 'x').querySelector('.head-button'));
    const block = page.querySelector('section[aria-label="Block x"]') as HTMLElement;
    expect(items(block)).toEqual(['both to reader watches [x]']);
  });

  it('is listed in neither cell’s panel', () => {
    const page = draw({ state: 'compiled', flow: flow() });
    const heads = page.querySelectorAll('thead .cell-head .head-button');
    click(heads[1]);
    const reader = page.querySelector('section[aria-label="Cell reader"]') as HTMLElement;
    expect(items(partOf(reader, 'watches'))).toEqual([
      '1 x kind last_and_latest written_by first, writer, both way_back [both]',
    ]);
    click(heads[2]);
    const writer = page.querySelector('section[aria-label="Cell writer"]') as HTMLElement;
    expect(items(partOf(writer, 'outputs'))).toEqual(['x read_by cells reader']);
    click(heads[3]);
    const both = page.querySelector('section[aria-label="Cell both"]') as HTMLElement;
    expect(items(partOf(both, 'outputs'))).toEqual(['x read_by cells reader way_back [reader]']);
  });

  it('is not listed in a group’s panel', () => {
    const grouped = flowOf(
      [
        cell('first', { outputs: ['a', 'deep'] }),
        cell('r', { watches: [{ group: 'planned', blocks: ['a', 'b'] }], when: deep('no') }),
        cell('v', { outputs: ['b'], when: deep('yes') }),
      ],
      { a: {}, b: {}, deep: { values: ['yes', 'no'] } },
    );
    const page = draw({ state: 'compiled', flow: grouped });
    click(rowOf(page, 'planned').querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Group planned"]') as HTMLElement;
    expect(texts(panel, '.panel-part-label')).toEqual(['blocks 2', 'watches 1']);
    expect(page.querySelector('.legend')?.textContent).toContain('way back (0)');
  });
});

describe('a way back from a cell whose condition is on a block it writes itself', () => {
  // writer runs when deep is yes and writes deep: once it has, deep may be no, and its write of x runs reader, which
  // runs when deep is no. The flowchart draws that way back, and every panel lists it, by the one rule.
  const deep = (value: string) => [{ on: 'block' as const, block: 'deep', value }];
  const flow = () =>
    flowOf(
      [
        cell('first', { outputs: ['deep'] }),
        cell('reader', { watches: ['x'], when: deep('no') }),
        cell('writer', { outputs: ['x', 'deep'], when: deep('yes') }),
      ],
      { x: {}, deep: { values: ['yes', 'no'] } },
    );
  const partOf = (panel: HTMLElement, label: string) =>
    [...panel.querySelectorAll('.panel-part')].find((p) =>
      p.querySelector('.panel-part-label')?.textContent?.startsWith(label),
    ) as HTMLElement;

  it('is counted in the legend and listed in the block’s panel and in each cell’s', () => {
    const page = draw({ state: 'compiled', flow: flow() });
    expect(page.querySelector('.legend')?.textContent).toContain('way back (1)');
    click(rowOf(page, 'x').querySelector('.head-button'));
    const block = page.querySelector('section[aria-label="Block x"]') as HTMLElement;
    expect(items(block)).toEqual(['writer to reader watches [x]']);
    const heads = page.querySelectorAll('thead .cell-head .head-button');
    click(heads[1]);
    const reader = page.querySelector('section[aria-label="Cell reader"]') as HTMLElement;
    expect(items(partOf(reader, 'watches'))).toEqual(['1 x kind last_and_latest written_by writer way_back [writer]']);
    click(heads[2]);
    const writer = page.querySelector('section[aria-label="Cell writer"]') as HTMLElement;
    expect(items(partOf(writer, 'outputs')).find((i) => i.startsWith('x '))).toBe('x read_by cells reader way_back [reader]');
  });

  it('is listed in a group’s panel', () => {
    const grouped = flowOf(
      [
        cell('first', { outputs: ['a', 'deep'] }),
        cell('r', { watches: [{ group: 'planned', blocks: ['a', 'b'] }], when: deep('no') }),
        cell('v', { outputs: ['b', 'deep'], when: deep('yes') }),
      ],
      { a: {}, b: {}, deep: { values: ['yes', 'no'] } },
    );
    const page = draw({ state: 'compiled', flow: grouped });
    click(rowOf(page, 'planned').querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Group planned"]') as HTMLElement;
    expect(texts(panel, '.panel-part-label')).toEqual(['blocks 2', 'watches 1', 'way_back 1']);
    expect(page.querySelector('.legend')?.textContent).toContain('way back (1)');
  });
});

describe('a definition that does not compile', () => {
  it('shows its faults, each with its file and field, in place of the chart', () => {
    const page = draw({
      state: 'faults',
      faults: [{ file: 'plan.toml', field: 'inputs[2]', what: { kind: 'noSuchBlock', block: 'ghost' } }],
    });
    expect(page.querySelector('.matrix')).toBeNull();
    expect(texts(page, '.faults tbody td')).toEqual([
      'plan.toml',
      'inputs[2]',
      "The block ghost is defined by no file of the flow: it has no blocks/ghost.toml and is not among the engine's data the flow names.",
    ]);
  });
});

describe('the version of the flow the engine runs', () => {
  const version = '3b1b7057e897a1fa6dfa08d41320e26621b4799d';
  const legend = (page: HTMLElement) => texts(page, 'ul.legend li');

  it('is said beside the flow’s name by the start of its digest, with no mark and none in the legend where the files are the same', () => {
    const page = draw({ state: 'compiled', flow: small(), installed: { version, same: true } });
    expect(texts(page, '.view-installed > *')).toEqual(['3b1b7057']);
    expect(page.querySelector('.files-changed')).toBeNull();
    expect(legend(page).some((item) => item.includes('files changed'))).toBe(false);
  });

  it('is marked, and the mark is in the legend, where the files read now differ from it', () => {
    const page = draw({ state: 'compiled', flow: small(), installed: { version, same: false } });
    expect(texts(page, '.view-installed > *')).toEqual(['3b1b7057', '≠ files changed']);
    // One mark beside the flow's name, and its sample in the legend.
    expect(page.querySelectorAll('.view-installed .files-changed')).toHaveLength(1);
    expect(page.querySelectorAll('ul.legend .files-changed')).toHaveLength(1);
    expect(legend(page)).toContain('≠ files changed');
  });

  it('is said of a definition that does not compile and of files that cannot be read, the second said neither the same nor changed', () => {
    const faults = draw({ state: 'faults', faults: [], installed: { version, same: false } });
    expect(texts(faults, '.view-installed > *')).toEqual(['3b1b7057', '≠ files changed']);
    unmount?.();
    const unreadable = draw({ state: 'unreadable', reason: 'gone', installed: { version, same: null } });
    expect(texts(unreadable, '.view-installed > *')).toEqual(['3b1b7057']);
    expect(unreadable.querySelector('.files-changed')).toBeNull();
  });

  it('is not said where no engine runs beside the page', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(page.querySelector('.view-installed')).toBeNull();
    expect(page.querySelector('.files-changed')).toBeNull();
  });
});

describe('the page round the view', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  it('marks the current view in the bar and switches the theme in Settings', () => {
    // The bar reads the items and the engine; this test has none to give it, and what the bar says of them is not its.
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => new Response('', { status: 404 })),
    );
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    act(() =>
      root.render(
        <Shell route={{ view: 'work', work: 3 }}>
          <p>view</p>
        </Shell>,
      ),
    );
    unmount = () => act(() => root.unmount());
    expect(texts(container, '.bar-tab')).toEqual(['Console', 'Works', 'Flow', 'Observations', 'System', 'Settings']);
    expect(texts(container, '.bar-tab[aria-current="page"]')).toEqual(['Works']);
    expect(container.querySelector('.bar')?.textContent).not.toContain('Light');
    act(() => root.render(<Look />));
    // The page is dark while the owner has picked nothing; `auto`, the system's, is a pick of its own.
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark');
    click([...container.querySelectorAll('.switch-choice')].find((b) => b.textContent === 'Light'));
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');
    click([...container.querySelectorAll('.switch-choice')].find((b) => b.textContent === 'Auto'));
    expect(document.documentElement.hasAttribute('data-theme')).toBe(false);
    expect(localStorage.getItem('wf-agents.theme')).toBe('auto');
  });
});

describe('the window with what is chosen, the console\'s', () => {
  afterEach(() => localStorage.clear());

  /// The window, whether it is out, and the panel it shows.
  const windowOf = (page: HTMLElement) => page.querySelector('aside.cw') as HTMLElement;
  const out = (page: HTMLElement) => windowOf(page).classList.contains('cw-open');
  const shown = (page: HTMLElement) => windowOf(page).querySelector('section')?.getAttribute('aria-label') ?? null;
  const tab = (page: HTMLElement) => windowOf(page).querySelector('.cw-tab');
  const escape = () =>
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    });

  it('floats over the chart, away at first with its tab on the screen, and comes out with what is chosen', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(page.querySelector('main.view-body.with-window > aside.cw')).not.toBeNull();
    expect(page.querySelector('.drawer-tab')).toBeNull();
    expect(page.querySelector('.view-body')?.className).not.toContain('with-panel');
    expect(out(page)).toBe(false);
    expect(tab(page)?.getAttribute('aria-label')).toBe('Show what is chosen');
    expect(shown(page)).toBe('Nothing chosen');
    click(rowOf(page, 'plan').querySelector('.head-button'));
    expect(out(page)).toBe(true);
    expect(shown(page)).toBe('Block plan');
    expect(tab(page)?.getAttribute('aria-label')).toBe('Put the panel away');
    // Another choice keeps it out and shows that.
    click(page.querySelector('thead .cell-head[data-key="cell:judge"] .head-button'));
    expect(out(page)).toBe(true);
    expect(shown(page)).toBe('Cell judge');
  });

  it('goes back as what is chosen is let go, unless its tab brought it out', () => {
    const page = draw({ state: 'compiled', flow: small() });
    const plan = () => rowOf(page, 'plan').querySelector('.head-button');
    click(plan());
    // Chosen again, it is let go of, and the window goes back with it.
    click(plan());
    expect(shown(page)).toBe('Nothing chosen');
    expect(out(page)).toBe(false);
    // Brought out by its tab, it says what to choose, and stays out once what is chosen is let go.
    click(tab(page));
    expect(out(page)).toBe(true);
    expect(windowOf(page).textContent).toContain("Choose a cell's head or a row's name");
    click(plan());
    expect(shown(page)).toBe('Block plan');
    click(plan());
    expect(shown(page)).toBe('Nothing chosen');
    expect(out(page)).toBe(true);
    // The tab takes it back without letting go, and the next choice brings it out again.
    click(plan());
    click(tab(page));
    expect(out(page)).toBe(false);
    expect(shown(page)).toBe('Block plan');
    click(page.querySelector('thead .cell-head[data-key="cell:judge"] .head-button'));
    expect(out(page)).toBe(true);
  });

  it('goes back on Escape while it has the keys, what is chosen kept; else Escape lets go, and it goes back', () => {
    const page = draw({ state: 'compiled', flow: small() });
    click(rowOf(page, 'plan').querySelector('.head-button'));
    (windowOf(page).querySelector('section button') as HTMLElement).focus();
    escape();
    expect(out(page)).toBe(false);
    expect(shown(page)).toBe('Block plan');
    click(tab(page));
    expect(out(page)).toBe(true);
    (document.activeElement as HTMLElement | null)?.blur();
    escape();
    expect(shown(page)).toBe('Nothing chosen');
    // Brought out by its tab, it stays.
    expect(out(page)).toBe(true);
    click(rowOf(page, 'plan').querySelector('.head-button'));
    click(tab(page));
    click(page.querySelector('thead .cell-head[data-key="cell:judge"] .head-button'));
    escape();
    expect(shown(page)).toBe('Nothing chosen');
    expect(out(page)).toBe(false);
  });

  it('keeps its width under the flow view\'s own key, apart from the console\'s', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(windowOf(page).style.width).toBe('560px');
    const edge = windowOf(page).querySelector('.cw-edge') as HTMLElement;
    act(() => {
      edge.dispatchEvent(new PointerEvent('pointerdown', { clientX: 900, bubbles: true }));
      window.dispatchEvent(new PointerEvent('pointermove', { clientX: 800 }));
      window.dispatchEvent(new PointerEvent('pointerup', { clientX: 800 }));
    });
    expect(windowOf(page).style.width).toBe('660px');
    expect(localStorage.getItem('wf-agents.flow-window-width')).toBe('660');
    expect(localStorage.getItem('console-window-width')).toBeNull();
  });

  it('brings what is chosen out from under it, the matrix keeping its whole width', () => {
    const width = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetWidth');
    Object.defineProperty(HTMLElement.prototype, 'offsetWidth', {
      configurable: true,
      get(this: HTMLElement) {
        return this.classList.contains('cw') ? 560 : 0;
      },
    });
    const brought: string[] = [];
    const scroll = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = function (this: Element) {
      brought.push(this.getAttribute('data-key') ?? '');
    };
    try {
      const page = draw({ state: 'compiled', flow: small() });
      const frame = page.querySelector('.frame') as HTMLElement;
      const covers = () => frame.style.getPropertyValue('--window-covers');
      expect(covers()).toBe('');
      click(page.querySelector('thead .cell-head[data-key="cell:merge"] .head-button'));
      // The frame scrolls on past the table by what the window covers, and keeps that much clear as it brings the
      // column chosen into view (styles/chart.css).
      expect(covers()).toBe('560px');
      expect(brought).toContain('cell:merge');
      // Put away, the frame is as it was.
      click(tab(page));
      expect(covers()).toBe('');
    } finally {
      Element.prototype.scrollIntoView = scroll;
      if (width) Object.defineProperty(HTMLElement.prototype, 'offsetWidth', width);
    }
  });
});

describe('the panel and the widths', () => {
  afterEach(() => localStorage.clear());

  it('draws each of the flow’s tools as a row, marked under each cell that may call it, and names them in the view’s line on both charts', () => {
    const tooled = flowOf(
      [cell('a', { tools: ['query', 'run_tests'] }), cell('e', { kind: 'engine', line: null, act: 'merge', task: null })],
      {},
    );
    const page = draw({ state: 'compiled', flow: tooled });
    const named = 'limits runs 3, returns 2, calls 40, leaves 3 · tools query, run_tests';
    expect(page.querySelector('.view-facts')?.textContent).toBe(named);
    expect(texts(page, 'tbody.band .tool-row .block-name')).toEqual(['query', 'run_tests']);
    const query = bandRow(page, 'tool-row', 'query');
    expect(query.querySelector('.row-label')).toBeNull();
    expect(texts(query, '.spot .visually-hidden')).toEqual(['a tools query']);
    expect(query.querySelectorAll('.part.tool')).toHaveLength(1);
    click(query.querySelector('.head-button'));
    expect(page.querySelector('section[aria-label="Tool query"]')).not.toBeNull();
    // A cell of a flow that names the tools of every agent's cell names none of its own.
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    const panel = page.querySelector('section[aria-label="Cell a"]') as HTMLElement;
    expect(texts(panel, '.panel-part-label').some((label) => label.startsWith('tools'))).toBe(false);
    // The view's line names them on the flowchart as on the matrix, each opening its panel there too.
    click([...page.querySelectorAll('button')].find((b) => b.textContent === 'Flowchart'));
    expect(page.querySelector('.view-facts')?.textContent).toBe(named);
    click([...page.querySelectorAll('.view-facts button.link')].find((b) => b.textContent === 'run_tests'));
    expect(page.querySelector('section[aria-label="Tool run_tests"]')).not.toBeNull();
  });

  it('draws what every agent cell is given alike as a band of rows as flow.toml writes them, and names it in the view’s line on both charts', () => {
    const every = everyAgent({
      reads: [['{each}_questions', ['a_questions', 'b_questions']]],
      kinds: { '{each}_questions': 'all' },
    });
    const flow = flowOf(
      [
        cell('a', { watches: ['a_questions'], outputs: ['a_questions'], kinds: { a_questions: 'all' } }),
        cell('n', {}),
        cell('b', { watches: ['b_questions'], outputs: ['b_questions'], kinds: { b_questions: 'all' } }),
        cell('e', { kind: 'engine', line: null, act: 'merge', task: null }),
      ],
      {
        a_questions: { outside: 'answer', what: 'The questions.' },
        b_questions: { outside: 'answer', what: 'The questions.' },
      },
      'small',
      {},
      every,
    );
    const page = draw({ state: 'compiled', flow });
    expect(texts(page, 'tbody.band .every-row .block-name')).toEqual(['{each}_questions']);
    // The data a name stands for have no rows of their own.
    expect(rows(page).map((tr) => tr.querySelector('.block-name')?.textContent)).toEqual([]);
    const questions = bandRow(page, 'every-row', '{each}_questions');
    expect(questions.querySelector('.row-label')).toBeNull();
    expect(questions.querySelector('[title="from answer"]')).not.toBeNull();
    expect(texts(questions, '.spot .visually-hidden')).toEqual([
      'a watches a_questions, all; outputs a_questions',
      'b watches b_questions, all; outputs b_questions',
    ]);
    expect(questions.querySelector('.words')?.textContent).toBe('every_agent reads all: The questions.');
    click(page.querySelectorAll('thead .cell-head .head-button')[1]);
    expect(questions.querySelector('.words')?.textContent).toBe('every_agent reads all');
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    expect(questions.querySelector('.words')?.textContent).toBe(
      'watches a_questions, all; outputs a_questions; every_agent reads all',
    );
    // A cell's panel lists it first among what the cell reads, by its key.
    const a = page.querySelector('section[aria-label="Cell a"]') as HTMLElement;
    const reads = [...a.querySelectorAll('.panel-part')].find((p) =>
      p.querySelector('.panel-part-label')?.textContent?.startsWith('reads'),
    ) as HTMLElement;
    expect(items(reads)[0]).toBe('every_agent reads {each}_questions');
    click([...reads.querySelectorAll('button.link')].find((b) => b.textContent === 'every_agent'));
    const panel = page.querySelector('section[aria-label="every_agent"]') as HTMLElement;
    expect(panel.querySelector('.drawer-belongs')?.textContent).toBe('flow.toml');
    expect(items(panel)).toEqual(['{each}_questions data [a_questions, b_questions] kind all']);
    // Chosen by its row, the band opens the same panel.
    click(questions.querySelector('.head-button'));
    click(questions.querySelector('.head-button'));
    expect(page.querySelector('section[aria-label="every_agent"]')).not.toBeNull();
    // The view's line names it on both charts, and opens the same panel there.
    const named = 'limits runs 3, returns 2, calls 40, leaves 3 · every_agent reads {each}_questions';
    expect(page.querySelector('.view-facts')?.textContent).toBe(named);
    click([...page.querySelectorAll('button')].find((b) => b.textContent === 'Flowchart'));
    expect(page.querySelector('.view-facts')?.textContent).toBe(named);
    const entry = page.querySelector('.view-facts button.link') as HTMLElement;
    expect(entry.getAttribute('aria-pressed')).toBe('true');
    click(entry);
    expect(entry.getAttribute('aria-pressed')).toBe('false');
    click(entry);
    expect(page.querySelector('section[aria-label="every_agent"]')).not.toBeNull();
  });

  it('says the flow’s limits once, in the view’s line, and a cell’s own limit in its panel, by their keys', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(page.querySelector('.view-facts')?.textContent).toBe('limits runs 3, returns 2, calls 40, leaves 3');
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    const plan = page.querySelector('section[aria-label="Cell plan"]') as HTMLElement;
    expect(texts(plan, '.status-line').some((line) => line.startsWith('limits'))).toBe(false);
    click(page.querySelectorAll('thead .cell-head .head-button')[3]);
    const answer = page.querySelector('section[aria-label="Cell answer"]') as HTMLElement;
    expect(texts(answer, '.status-line')).toContain('limits runs 5');
  });

  it('labels the corner with the cells to its right alone: the rows under it are of many kinds', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(texts(page, '.corner .label')).toEqual(['Cells']);
    expect(page.querySelectorAll('.corner .label-arrow')).toHaveLength(1);
  });

  it('has a row for each line at the top, its name in the accent, a dot under each cell on it, joined along it', () => {
    const page = draw({ state: 'compiled', flow: small() });
    expect(texts(page, 'tbody.band .line-row .block-name.line-name')).toEqual(['builder', 'review']);
    const builder = bandRow(page, 'line-row', 'builder');
    expect(texts(builder, '.spot .visually-hidden')).toEqual([
      'plan line builder',
      'design line builder',
      'answer line builder',
    ]);
    expect(builder.querySelectorAll('.part.on-line')).toHaveLength(3);
    // Joined from plan to answer, across judge's column.
    expect(builder.querySelectorAll('.seg.line')).toHaveLength(6);
    click(builder.querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Line builder"]') as HTMLElement;
    expect(panel.querySelector('.drawer-belongs')?.textContent).toBe('lines/builder.toml');
    expect(texts(panel, '.uses li')).toEqual(['planPlan', 'designDesign', 'answerAnswer comments']);
  });

  it('says a line’s keys as its file writes them, on its row and in its panel', () => {
    const flow = flowOf(
      [cell('a', { line: 'reviewer' }), cell('b', { line: 'builder' })],
      {},
      'small',
      { reviewer: { levelsAbove: 1, readsOnly: true, rules: ['general', 'engineering'] } },
    );
    const page = draw({ state: 'compiled', flow });
    const reviewer = bandRow(page, 'line-row', 'reviewer');
    expect(reviewer.querySelector('.words')?.textContent).toBe(
      'levels_above 1, reads_only true, rules [general, engineering]',
    );
    // A key the file leaves out is not said.
    expect(bandRow(page, 'line-row', 'builder').querySelector('.words')?.textContent).toBe('');
    click(page.querySelectorAll('thead .cell-head .head-button')[0]);
    expect(reviewer.querySelector('.words')?.textContent).toBe('line');
    click(reviewer.querySelector('.head-button'));
    const panel = page.querySelector('section[aria-label="Line reviewer"]') as HTMLElement;
    expect(texts(panel, '.status-line')).toEqual([
      'levels_above 1',
      'reads_only true',
      'rules [general, engineering]',
    ]);
  });
});

describe('the groups of rows and the view’s line, on both charts', () => {
  /// A flow with a line, a condition, a tool, what every agent's cell is given alike and a datum of its own, so that
  /// every group of rows has rows.
  function full() {
    return flowOf(
      [
        cell('a', {
          watches: ['a_questions'],
          outputs: ['a_questions', 'needs', 'plain'],
          kinds: { a_questions: 'all' },
          tools: ['query'],
        }),
        cell('b', {
          line: 'review',
          when: [{ on: 'block', block: 'needs', value: 'yes' }],
          watches: ['needs', 'plain'],
        }),
      ],
      {
        a_questions: { outside: 'answer', what: 'The questions.' },
        needs: { values: ['yes', 'no'] },
        plain: {},
      },
      'small',
      {},
      everyAgent({ reads: [['{each}_questions', ['a_questions']]], kinds: { '{each}_questions': 'all' } }),
    );
  }

  /// What the legend lists, one entry for each mark by its name alone (the words beside the mark's drawing, with no
  /// count), and `|` for its divider.
  const legendNames = (page: HTMLElement) =>
    [...page.querySelectorAll('ul.legend > li')].map((li) =>
      li.classList.contains('legend-divider')
        ? '|'
        : [...li.childNodes]
            .filter((n) => n.nodeType === 3)
            .map((n) => n.textContent)
            .join('')
            .trim()
            .replace(/ \(\d+\)$/, ''),
    );

  const flowchart = (page: HTMLElement) =>
    click([...page.querySelectorAll('button')].find((b) => b.textContent === 'Flowchart'));

  it('puts each group of rows under a title of its own, the first row of the group, and draws no title for a group with no rows', () => {
    const page = draw({ state: 'compiled', flow: full() });
    expect(texts(page, 'tbody.band > tr.band-title > th')).toEqual([
      'lines',
      'conditions',
      'tools',
      'every_agent',
      'data',
    ]);
    const groups = [...page.querySelectorAll('tbody.band')];
    expect(groups.map((g) => g.firstElementChild?.classList.contains('band-title'))).toEqual([true, true, true, true, true]);
    expect(groups.map((g) => g.children.length > 1)).toEqual([true, true, true, true, true]);
    // The data's rows are in the last group, under its title.
    expect(groups[4].classList.contains('data')).toBe(true);
    expect(rows(page).map((tr) => tr.querySelector('.block-name')?.textContent)).toEqual(['plain']);
    unmount?.();
    // The small flow has no tool and nothing for every agent: its groups are the other three.
    const small3 = draw({ state: 'compiled', flow: small() });
    expect(texts(small3, 'tbody.band > tr.band-title > th')).toEqual(['lines', 'conditions', 'data']);
  });

  it('writes no word of a row’s kind after its name: the title of its group says it', () => {
    const page = draw({ state: 'compiled', flow: full() });
    expect(page.querySelectorAll('tbody.band .row-label')).toHaveLength(0);
    unmount?.();
    const other = draw({ state: 'compiled', flow: small() });
    expect(other.querySelectorAll('tbody.band .row-label')).toHaveLength(0);
  });

  it('says the same in the view’s line on the matrix and on the flowchart, the arrows’ switch in its place, off on the matrix', () => {
    const page = draw({ state: 'compiled', flow: full() });
    const facts = () => page.querySelector('.view-facts')?.textContent;
    const same = 'limits runs 3, returns 2, calls 40, leaves 3 · tools query · every_agent reads {each}_questions';
    expect(facts()).toBe(same);
    const arrows = () => page.querySelector('.view-end .view-toggle input') as HTMLInputElement;
    expect(arrows().disabled).toBe(true);
    expect(page.querySelector('.view-end .view-toggle')?.getAttribute('title')).toContain('flowchart only');
    flowchart(page);
    expect(facts()).toBe(same);
    expect(arrows().disabled).toBe(false);
    // It stands left of the switch, so that the switch is the last thing at the right end on both charts.
    const end = page.querySelector('.view-end') as HTMLElement;
    expect([...end.children].map((c) => c.className.split(' ')[0])).toEqual(['view-toggle', 'switch']);
  });

  it('lists the marks both charts draw first, in one order, then a divider and the marks of the chart alone', () => {
    const page = draw({ state: 'compiled', flow: full(), installed: { version: 'a'.repeat(40), same: false } });
    const shared = ['watches', 'reads', 'latest', 'last_and_latest', 'all', 'requires', 'way back', 'people', 'outside'];
    expect(legendNames(page)).toEqual([
      ...shared,
      'files changed',
      '|',
      'line',
      'when yes',
      'when no',
      'tools',
      'outputs',
      'shown',
    ]);
    flowchart(page);
    expect(legendNames(page)).toEqual([
      ...shared,
      'files changed',
      '|',
      'main path',
      'wakes',
      'from outside',
      'when',
      'writer',
    ]);
  });
});
