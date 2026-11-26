// What the row of an observation the engine added looks like in a real browser (Chromium), where the styles apply: its
// source line names the engine and leads to the work it was added for, on the one line the row's facts keep, the same
// line as the observation's number, and cut at its end where the line is too narrow, never wrapped.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/works.css';
import '../styles/observations.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import type { Observation } from '../observations-api';
import { ObservationsList } from './ObservationsView';

const AT = new Date(2026, 10, 14, 9, 0).getTime();

/// An observation the engine added for the work 9, which had ended; no item took it in.
const ENGINE: Observation = {
  number: 6,
  text: 'The work W9 had ended, so nothing was paused. The end of a round of run 3 was refused by it.',
  title: 'A work that had ended refused what happened to it',
  tags: [],
  project: 'wf-agents',
  reportedBy: 'example',
  round: null,
  engineWork: 9,
  kept: AT,
  read: null,
  takenInBy: null,
  handled: false,
};

let host: HTMLDivElement;
let root: Root;
afterEach(() => {
  root.unmount();
  host.remove();
  localStorage.clear();
});

/// The list of observations drawn in a container this wide.
function draw(width: number): HTMLElement {
  host = document.createElement('div');
  host.style.width = `${width}px`;
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root.render(<ObservationsList page={{ observations: [ENGINE] }} projects={['wf-agents', 'example']} />));
  return host.querySelector('[data-observation="6"] .observation-facts') as HTMLElement;
}

describe('the row of an observation the engine added', () => {
  it('names the engine and its work on the line of its number, whole where the line has room', async () => {
    const facts = draw(900);
    const number = facts.querySelector('.mono') as HTMLElement;
    const link = facts.querySelector('a.link') as HTMLElement;
    await expect.poll(() => link.getBoundingClientRect().width).toBeGreaterThan(0);
    expect(facts.textContent).toContain('added by engine');
    expect(link.textContent).toBe('W9');
    // The number, the engine and the work stand on one line, and nothing of the line is cut.
    expect(Math.abs(link.getBoundingClientRect().top - number.getBoundingClientRect().top)).toBeLessThan(3);
    expect(facts.scrollWidth).toBeLessThanOrEqual(facts.clientWidth);
  });

  it('keeps to one line where it is narrow, cutting it at its end', async () => {
    const wide = draw(900);
    await expect.poll(() => wide.getBoundingClientRect().height).toBeGreaterThan(0);
    const one = wide.getBoundingClientRect().height;
    root.unmount();
    host.remove();
    const narrow = draw(160);
    await expect.poll(() => narrow.getBoundingClientRect().height).toBeGreaterThan(0);
    expect(narrow.getBoundingClientRect().height).toBeCloseTo(one, 0);
    expect(narrow.scrollWidth).toBeGreaterThan(narrow.clientWidth);
  });
});
