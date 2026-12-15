// @vitest-environment happy-dom
import './dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import type { FlowRow, Listed } from './api';
import { FlowsList } from './FlowsList';
import { small } from './testing';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
  window.location.hash = '';
});

const limits = small().limits;

/// A flow of the list that compiles.
const compiled = (name: string, more: Partial<Extract<FlowRow, { state: 'compiled' }>> = {}): FlowRow => ({
  name,
  state: 'compiled',
  cells: ['R0', 'R1'],
  lines: ['research', 'engineer'],
  tools: ['query', 'run_tests'],
  limits,
  ...more,
});

async function draw(listed: Listed | Error): Promise<HTMLElement> {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  const loadFlows = async () => {
    if (listed instanceof Error) throw listed;
    return listed;
  };
  act(() => root.render(<FlowsList loadFlows={loadFlows} />));
  unmount = () => act(() => root.unmount());
  // The list is read when it is first drawn.
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  return container;
}

/// The words of each cell of each row, row by row.
const cells = (page: HTMLElement) =>
  [...page.querySelectorAll('tbody tr')].map((tr) => [...tr.querySelectorAll('td')].map((td) => td.textContent ?? ''));

describe('the list of the flows', () => {
  it('has a row for each flow, in the order given, with the columns Name, Version, Cells, Lines, Tools and Limits', async () => {
    const page = await draw({
      flows: [
        compiled('zeta', { cells: ['R0', 'R1', 'R2'], tools: [], lines: ['engineer'] }),
        compiled('alpha', { cells: ['V1'] }),
      ],
    });
    expect([...page.querySelectorAll('thead th')].map((th) => th.textContent)).toEqual([
      'Name',
      'Version',
      'Cells',
      'Lines',
      'Tools',
      'Limits',
    ]);
    const { runs, returns, calls, leaves } = limits;
    const shown = `runs ${runs}, returns ${returns}, calls ${calls}, leaves ${leaves}`;
    expect(cells(page)).toEqual([
      ['zeta', '', 'R0 R1 R2', 'engineer', 'none', shown],
      ['alpha', '', 'V1', 'research, engineer', 'query, run_tests', shown],
    ]);
    // Nothing orders it, and nothing counts a running work.
    expect(page.querySelectorAll('thead button, .order-head')).toHaveLength(0);
    expect(page.querySelector('.view-facts')?.textContent).toBe('2 flows');
  });

  it('says the version each flow runs on by the start of its digest, and the mark of files that differ only for a flow whose files do', async () => {
    const page = await draw({
      flows: [
        compiled('kept', { installed: { version: '0123456789abcdef', same: true } }),
        compiled('edited', { installed: { version: 'fedcba9876543210', same: false } }),
      ],
    });
    const versions = [...page.querySelectorAll('tbody tr')].map((tr) => tr.querySelector('.col-flow-version'));
    expect(versions[0]?.textContent).toBe('01234567');
    expect(versions[0]?.textContent).not.toContain('files changed');
    expect(versions[1]?.textContent).toContain('fedcba98');
    expect(versions[1]?.textContent).toContain('files changed');
    // The legend names the mark while a row draws it.
    expect(page.querySelector('.legend')?.textContent).toContain('files changed');
  });

  it('draws no legend while no row has files that differ', async () => {
    const page = await draw({ flows: [compiled('kept', { installed: { version: '0123456789abcdef', same: true } })] });
    expect(page.querySelector('.legend')).toBeNull();
  });

  it('says a flow that does not compile, or whose directory cannot be read, in the place of its cells, and leaves what it cannot say empty', async () => {
    const page = await draw({
      flows: [
        { name: 'broken', state: 'faults', faults: 3 },
        { name: 'one', state: 'faults', faults: 1 },
        { name: 'gone', state: 'unreadable', reason: 'flow/gone: no such file' },
        compiled('bare', { tools: [] }),
      ],
    });
    const rows = cells(page);
    expect(rows[0]).toEqual(['broken', '', 'does not compile: 3 faults', '', '', '']);
    expect(rows[1][2]).toBe('does not compile: 1 fault');
    expect(rows[2]).toEqual(['gone', '', 'cannot be read: flow/gone: no such file', '', '', '']);
    // A flow that compiles and names no tools says none, which a flow that cannot be read does not.
    expect(rows[3][4]).toBe('none');
    expect(rows[0][4]).toBe('');
    expect(rows[2][4]).toBe('');
  });

  it('opens a flow at an address that holds its name, from its name and from its row', async () => {
    const page = await draw({ flows: [compiled('engineer'), compiled('a b/c')] });
    const link = page.querySelectorAll<HTMLAnchorElement>('tbody a');
    expect(link[0].getAttribute('href')).toBe('#/flow/engineer');
    expect(link[1].getAttribute('href')).toBe('#/flow/a%20b%2Fc');
    act(() => (page.querySelectorAll('tbody tr')[1] as HTMLElement).click());
    expect(window.location.hash).toBe('#/flow/a%20b%2Fc');
  });

  it('says that the engine runs no flow, and says why it could not be read', async () => {
    expect((await draw({ flows: [] })).textContent).toContain('The engine runs no flow');
    unmount?.();
    const failed = await draw(new Error('/api/v1/flows answered 500: no'));
    expect(failed.textContent).toContain('The page could not read the flows: /api/v1/flows answered 500: no');
  });
});
