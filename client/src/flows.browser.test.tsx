// The list of the flows and a flow opened from it, in a real browser (Chromium), whose layout, history and address are
// its own: a flow with many cells is cut at its column's edge and stays on one line, a row opens the flow at an address
// that holds its name, the address names the flow whatever brought the owner to it, and the way back leads to the list.

import './styles/tokens.css';
import './styles/parts.css';
import './styles/chart.css';
import './styles/graph.css';
import './styles/works.css';
import './styles/flows.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import type { Definition, FlowRow, Listed } from './api';
import { Views } from './App';
import { CHOICE_KEYS, write } from './kept';
import { useRoute } from './route';
import { small } from './testing';

const was = window.location.hash;
let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
  history.replaceState(null, '', was === '' ? window.location.pathname : was);
});

/// A flow with this many cells.
const flowOf = (name: string, cells: number): FlowRow => ({
  name,
  state: 'compiled',
  cells: Array.from({ length: cells }, (_, i) => `R${i + 1}`),
  lines: ['engineer'],
  tools: ['query', 'run_tests'],
  limits: small().limits,
});

/// The third flow's name holds a space and a slash, which an address carries encoded.
const LISTED: Listed = { flows: [flowOf('short', 2), flowOf('long', 400), flowOf('a b/c', 3)] };

/// Draws the page's views, followed by the address as the page follows it, and gives the flows read by their names.
function draw() {
  const read: string[] = [];
  const loadFlow = async (name: string): Promise<{ definition: Definition }> => {
    read.push(name);
    return { definition: { state: 'compiled', flow: small() } };
  };
  function Follow() {
    return <Views route={useRoute()} loadFlow={loadFlow} loadList={async () => LISTED} serves="flow" />;
  }
  const host = document.createElement('div');
  host.style.cssText = 'display:flex;flex-direction:column;height:600px;width:900px';
  document.body.append(host);
  const root = createRoot(host);
  flushSync(() => root.render(<Follow />));
  unmount = () => flushSync(() => root.unmount());
  return { host, read };
}

describe('the list of the flows', () => {
  it('keeps each row on one line, opens a flow at an address that holds its name, and leads back to the list', async () => {
    write(CHOICE_KEYS.flowView, 'matrix');
    history.replaceState(null, '', '#/flow');
    const { host, read } = draw();
    await expect.poll(() => host.querySelectorAll('tr.flow-row').length).toBe(3);
    // Each row stays on one line and the list inside its window, whatever the number of cells a flow has: the cells of
    // the long flow are cut at the edge of their column, and are whole on pointing at them.
    const [short, long] = [...host.querySelectorAll<HTMLElement>('tr.flow-row')];
    expect(long.offsetHeight).toBe(short.offsetHeight);
    const list = host.querySelector<HTMLElement>('.list-view');
    expect(list?.scrollWidth).toBeLessThanOrEqual(list?.clientWidth ?? 0);
    const cells = long.querySelector<HTMLElement>('.col-flow-cells');
    expect(cells?.scrollWidth).toBeGreaterThan(cells?.clientWidth ?? 0);
    expect(cells?.querySelector('span')?.getAttribute('title')).toContain('R400');
    // A row opens its flow at the address of its name, and the way back leads to the list, where the owner came from.
    await userEvent.click(long.querySelector('.col-flow-cells') as HTMLElement);
    await expect.poll(() => window.location.hash).toBe('#/flow/long');
    await expect.poll(() => host.querySelector('.matrix') !== null).toBe(true);
    expect(read).toEqual(['long']);
    const back = [...host.querySelectorAll<HTMLElement>('.view:not([hidden]) a')].find((a) => a.textContent === '← Back');
    expect(back).toBeDefined();
    await userEvent.click(back as HTMLElement);
    await expect.poll(() => host.querySelector('.view:not([hidden]) table.flows') !== null).toBe(true);
    expect(window.location.hash).toBe('#/flow');
    // A name that holds a space and a slash is carried encoded, and read from the address as it was.
    await userEvent.click(host.querySelectorAll('tr.flow-row .col-flow-cells')[2]);
    await expect.poll(() => window.location.hash).toBe('#/flow/a%20b%2Fc');
    await expect.poll(() => read).toEqual(['long', 'a b/c']);
    // The address names the flow whatever brought the owner to it: a link typed in, as a reload brings it.
    window.location.hash = '#/flow/short';
    await expect.poll(() => read).toEqual(['long', 'a b/c', 'short']);
  });
});
