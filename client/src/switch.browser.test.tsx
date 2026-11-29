// The page's segmented switch in a real browser (Chromium): under the pointer, the choice taken neither changes nor shows
// the hand, as pressing it does nothing, and the others do both; as another choice is taken, the fill slides to it and
// every edge stays as it was.

import './styles/tokens.css';
import './styles/parts.css';

import { useState } from 'react';
import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import { Switch } from './parts';

function OnOrPaused() {
  const [value, setValue] = useState<'on' | 'paused'>('on');
  return (
    <Switch
      label="Whether the work goes on"
      value={value}
      onChange={setValue}
      choices={[
        { value: 'on', name: 'Start' },
        { value: 'paused', name: 'Pause it' },
      ]}
    />
  );
}

describe('a segmented switch', () => {
  let host: HTMLDivElement;
  let root: Root;
  beforeEach(() => {
    host = document.createElement('div');
    document.body.append(host);
    root = createRoot(host);
    flushSync(() => root.render(<OnOrPaused />));
  });
  afterEach(() => {
    root.unmount();
    host.remove();
  });
  const choices = () => [...host.querySelectorAll<HTMLButtonElement>('.switch-choice')];
  const look = (b: HTMLElement) => ({
    cursor: getComputedStyle(b).cursor,
    edge: getComputedStyle(b).borderColor,
    ground: getComputedStyle(b, '::before').backgroundColor,
  });

  it('looks pressable on hover only in the choices not taken', async () => {
    const [taken, other] = choices();
    expect(taken.getAttribute('aria-pressed')).toBe('true');
    const still = { taken: look(taken), other: look(other) };
    // At rest, the choice taken has the edge every other has.
    expect(still.taken.edge).toBe(still.other.edge);

    // The hover reaches the other choice, and its ground comes: waited for as long as the browser tests wait on a
    // condition, not for a time that a busy machine outlasts. The hand is the style's own and does not wait.
    await userEvent.hover(other);
    await expect.poll(() => look(other).ground).not.toBe(still.other.ground);
    expect(look(other).cursor).toBe('pointer');

    // The pointer moves to the choice taken. The other choice has its first look again once the hover has left it,
    // which says the hover has reached this one; a ground it would take starts in the same step, so it is read after.
    await userEvent.hover(taken);
    await expect.poll(() => look(other)).toEqual(still.other);
    expect(look(taken)).toEqual({ ...still.taken, cursor: 'default' });
  });

  it('slides its fill to the choice taken and leaves the edges where they were', async () => {
    const [first, second] = choices();
    const fill = host.querySelector<HTMLElement>('.switch-taken')!;
    const at = (el: HTMLElement) => {
      const box = el.getBoundingClientRect();
      return { left: Math.round(box.left), width: Math.round(box.width) };
    };
    const edges = choices().map(at);
    expect(at(fill)).toEqual(at(first));

    await userEvent.click(second);
    expect(second.getAttribute('aria-pressed')).toBe('true');
    // It is on its way, and not there at once: its style says both how far and for how long.
    expect(getComputedStyle(fill).transitionProperty).toBe('left, width');
    await expect.poll(() => at(fill)).toEqual(at(second));
    expect(choices().map(at)).toEqual(edges);
  });
});
