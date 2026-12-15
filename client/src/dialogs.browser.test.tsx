// The diagram window takes the page's body size, square corners and shadow in both themes.

import './styles/tokens.css';
import './styles/parts.css';

import type { ReactNode } from 'react';
import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { DiagramWindow } from './diagram';

/// What a named value of the page comes to as a style, as the browser computes it in the theme now in use: a probe
/// takes the property from the value, so that the test does not write the value out again.
function named(property: string, value: string): string {
  const probe = document.createElement('div');
  probe.style.setProperty(property, value);
  document.body.append(probe);
  const computed = getComputedStyle(probe).getPropertyValue(property);
  probe.remove();
  return computed;
}

const DRAWN = { svg: '<svg viewBox="0 0 120 40" width="120" height="40"></svg>', width: 120, height: 40 };

describe.each(['light', 'dark'] as const)('the page’s dialogs in the %s theme', (theme) => {
  let host: HTMLDivElement;
  let root: Root;
  afterEach(() => {
    root.unmount();
    host.remove();
    document.documentElement.removeAttribute('data-theme');
  });

  function draw(dialog: ReactNode, selector: string): HTMLDialogElement {
    document.documentElement.setAttribute('data-theme', theme);
    host = document.createElement('div');
    document.body.append(host);
    root = createRoot(host);
    flushSync(() => root.render(dialog));
    return host.querySelector(selector) as HTMLDialogElement;
  }

  it('draws the window a diagram opens larger in, in the body size, with square corners and the window shadow', async () => {
    const dialog = draw(
      <DiagramWindow drawn={DRAWN} id="wf-diagram-test" onClose={() => undefined} />,
      'dialog.diagram-window',
    );
    await expect.poll(() => dialog.open).toBe(true);
    const look = getComputedStyle(dialog);
    expect.soft(look.fontSize).toBe(named('font-size', 'var(--size-body)'));
    expect.soft(look.borderRadius).toBe('0px');
    expect.soft(look.boxShadow).toBe(named('box-shadow', 'var(--window-shadow)'));
  });
});
