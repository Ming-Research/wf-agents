// A section of the item's window, in a real browser (Chromium): the window is the same on the console and on a work's
// page, so its section looks the same in both, in light and in dark: its name in the head's colour with a line after
// it to the edge, and it folds away at a press.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import { Fold } from '../parts';
import { changedSince, Markdown } from './markdown';

/// `#rrggbb` as the browser gives a colour, `rgb(r, g, b)`.
const rgb = (hex: string) => {
  const n = Number.parseInt(hex.slice(1), 16);
  return `rgb(${n >> 16}, ${(n >> 8) & 255}, ${n & 255})`;
};

/// A section drawn inside an element of this class, none being outside the console as on a work's page, the look the
/// browser gives its head, and whether what it holds is still drawn after a press of its head.
function drawnIn(className: string) {
  const host = document.createElement('div');
  host.className = className;
  document.body.append(host);
  const root = createRoot(host);
  flushSync(() =>
    root.render(
      <Fold title="The cells' marks" count={3}>
        <p>What the section holds.</p>
      </Fold>,
    ),
  );
  const head = host.querySelector('.cw-fold-head') as HTMLButtonElement;
  const style = getComputedStyle(head);
  const look = {
    color: style.color,
    fontSize: style.fontSize,
    fontWeight: style.fontWeight,
    line: getComputedStyle(head, '::after').content,
    countWeight: getComputedStyle(head.querySelector('.cw-fold-count') as HTMLElement).fontWeight,
  };
  flushSync(() => head.click());
  const held = host.querySelector('.cw-fold-body') !== null;
  root.unmount();
  host.remove();
  try {
    localStorage.clear();
  } catch {
    // Kept only where the browser lets it be.
  }
  return { look, held };
}

describe("a section of the item's window", () => {
  afterEach(() => document.documentElement.removeAttribute('data-theme'));

  for (const [theme, head] of [
    ['light', '#285bb2'],
    ['dark', '#739ffa'],
  ]) {
    it(`looks the same on the console and on a work's page in ${theme}, and folds away at a press`, () => {
      document.documentElement.setAttribute('data-theme', theme);
      const onConsole = drawnIn('console');
      const onWork = drawnIn('');
      expect(onConsole.look).toEqual(onWork.look);
      expect(onConsole.look.color).toBe(rgb(head));
      expect(onConsole.look.fontSize).toBe('13px');
      expect(onConsole.look.line).not.toBe('none');
      expect(onConsole.look.countWeight).not.toBe(onConsole.look.fontWeight);
      expect(onConsole.held).toBe(false);
    });
  }
});

// Reference: #589, a section new to the owner lights only the blocks that changed. Fails where the section's body keeps
// the ground, where a changed block is not on it or an unchanged one is, or where the words of a lit block stand in
// another place than those of an unlit one.
describe('a new section that lights only what changed, in light and in dark', () => {
  afterEach(() => document.documentElement.removeAttribute('data-theme'));

  const BEFORE = 'Stays.\n\nChanges.\n\n- one\n- two';
  const NOW = 'Stays.\n\nChanged.\n\n- one\n- two, changed';

  /// The section drawn as the window draws a new one, `edits` saying whether what changed is lit; its parts.
  function drawnNew(edits: boolean) {
    const host = document.createElement('div');
    host.className = 'console';
    document.body.append(host);
    const root = createRoot(host);
    const lit = edits ? (changedSince(BEFORE, NOW) ?? undefined) : undefined;
    flushSync(() =>
      root.render(
        <ItemTitlesProvider items={null}>
          <Fold title="Plan" isNew>
            <Markdown text={NOW} lit={lit} />
          </Fold>
        </ItemTitlesProvider>,
      ),
    );
    const body = host.querySelector('.cw-fold-body') as HTMLElement;
    const box = (e: Element) => {
      const rect = e.getBoundingClientRect();
      const style = getComputedStyle(e);
      return { ground: style.backgroundColor, left: rect.left, words: rect.left + Number.parseFloat(style.paddingLeft) };
    };
    const found = {
      body: box(body),
      paragraphs: [...host.querySelectorAll('.cw-md > p')].map(box),
      items: [...host.querySelectorAll('.cw-md li')].map(box),
    };
    root.unmount();
    host.remove();
    return found;
  }

  for (const theme of ['light', 'dark']) {
    it(`puts the ground under the changed blocks alone, as wide as the section, and none under a section lit in no block, in ${theme}`, () => {
      document.documentElement.setAttribute('data-theme', theme);
      const probe = document.createElement('div');
      probe.style.background = getComputedStyle(document.documentElement).getPropertyValue('--new-ground').trim();
      document.body.append(probe);
      const ground = getComputedStyle(probe).backgroundColor;
      probe.remove();
      const none = 'rgba(0, 0, 0, 0)';
      expect(ground).not.toBe(none);
      // A new section with no block lit stands on the window's own ground in every part; the word New in its head tells it.
      const whole = drawnNew(false);
      expect([whole.body.ground, ...whole.paragraphs.map((p) => p.ground), ...whole.items.map((i) => i.ground)]).toEqual(
        [none, none, none, none, none],
      );
      // With blocks lit, the body holds no ground; the changed blocks do, and the unchanged ones stand on the window's own.
      const lit = drawnNew(true);
      expect(lit.body.ground).toBe(none);
      expect(lit.paragraphs.map((p) => p.ground)).toEqual([none, ground]);
      expect(lit.items.map((i) => i.ground)).toEqual([none, ground]);
      // The words of a lit paragraph stand where an unlit one's do, at the section's body edge, and its ground reaches past
      // them.
      expect(lit.paragraphs[1].words).toBeCloseTo(lit.paragraphs[0].words, 1);
      expect(lit.paragraphs[1].words).toBeCloseTo(lit.body.left, 1);
      expect(lit.paragraphs[1].left).toBeLessThan(lit.body.left);
    });
  }
});
