// The diagram window and shared parts take their named styles in both themes.

import './styles/tokens.css';
import './styles/parts.css';
import './styles/works.css';
import './console/console.css';

import type { ReactNode } from 'react';
import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { DiagramWindow } from './diagram';

/// What a named value of the page comes to as a style, as the browser computes it in the theme now in use.
function named(property: string, value: string): string {
  const probe = document.createElement('div');
  probe.style.setProperty(property, value);
  document.body.append(probe);
  const computed = getComputedStyle(probe).getPropertyValue(property);
  probe.remove();
  return computed;
}

const DRAWN = { svg: '<svg viewBox="0 0 120 40" width="120" height="40"></svg>', width: 120, height: 40 };

describe.each(['light', 'dark'] as const)('what the named values leave as it was, in the %s theme', (theme) => {
  let host: HTMLDivElement;
  let root: Root;
  afterEach(() => {
    root.unmount();
    host.remove();
    document.documentElement.removeAttribute('data-theme');
  });

  function draw(part: ReactNode): HTMLElement {
    document.documentElement.setAttribute('data-theme', theme);
    host = document.createElement('div');
    document.body.append(host);
    root = createRoot(host);
    flushSync(() => root.render(part));
    return host;
  }

  it('dims the page under the window a diagram opens larger in, and leaves a margin of four spaces round it', async () => {
    const dialog = draw(<DiagramWindow drawn={DRAWN} id="wf-diagram-kept" onClose={() => undefined} />).querySelector(
      'dialog.diagram-window',
    ) as HTMLDialogElement;
    await expect.poll(() => dialog.open).toBe(true);
    expect.soft(getComputedStyle(dialog, '::backdrop').backgroundColor).toBe(named('background-color', 'var(--scrim)'));
    const margin = 4 * Number.parseFloat(named('width', 'var(--space-16)'));
    const rect = dialog.getBoundingClientRect();
    expect.soft(rect.width).toBeCloseTo(window.innerWidth - margin, 3);
    expect.soft(rect.height).toBeCloseTo(window.innerHeight - margin, 3);
  });

  it('keeps a key cap as it was: a corner of 4 pixels, a line as high as its letters, a cap of 18 pixels', () => {
    const key = draw(<kbd className="key">7</kbd>).querySelector('kbd.key') as HTMLElement;
    const look = getComputedStyle(key);
    expect.soft(look.borderTopLeftRadius).toBe('4px');
    expect.soft(look.lineHeight).toBe(look.fontSize);
    expect.soft(key.getBoundingClientRect().height).toBeCloseTo(18, 3);
    expect.soft(look.borderBottomWidth).toBe('2px');
  });

  it('keeps a size a token writes in em in the em of the part that takes it, not of the root that holds the token', () => {
    const part = draw(
      <div style={{ width: '800px' }}>
        <div className="run-facts" />
        <div className="cw-choice-few" />
      </div>,
    );
    // Reference: CSS Custom Properties Level 1 (an unregistered custom property is a stream of tokens, and an `em` in it
    // is worked out where the property is used, so by the font size of the part that takes it).
    const facts = part.querySelector('.run-facts') as HTMLElement;
    const em = Number.parseFloat(getComputedStyle(facts).fontSize);
    expect(getComputedStyle(facts).gridTemplateColumns).toMatch(new RegExp(`^${6 * em}px ${3 * em}px ${4 * em}px `));
    const folded = part.querySelector('.cw-choice-few') as HTMLElement;
    const line = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--line-height'));
    expect(Number.parseFloat(getComputedStyle(folded).maxHeight)).toBeCloseTo(3 * line * Number.parseFloat(getComputedStyle(folded).fontSize), 3);
  });

  it('keeps the card opaque, which the fade of a folded question is masked by (a mask reads the alpha of its image)', () => {
    draw(<span />);
    // `rgb(` and not `rgba(`: the browser says an alpha under one in the colour's own text.
    expect(named('background-color', 'var(--card)')).toMatch(/^rgb\(/);
  });
});
