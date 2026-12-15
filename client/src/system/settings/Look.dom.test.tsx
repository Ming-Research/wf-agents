// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { ownName, PRESETS, startAccent, type Theme, TONES, tones } from '../../accent';
import type { SettingsPage } from '../api';
import { cleanUp, dock, draw, settingsSource, settle, unmountAll } from './harness';

afterEach(cleanUp);

/// The tones the root has of the accent, each by its name, or none where it has none set.
function onRoot(): Record<string, string> {
  const style = document.documentElement.style;
  return Object.fromEntries(
    (['light', 'dark'] as Theme[]).flatMap((theme) =>
      Object.keys(TONES[theme])
        .map((tone) => [ownName(theme, tone), style.getPropertyValue(ownName(theme, tone))])
        .filter(([, v]) => v !== ''),
    ),
  );
}

/// The tones a colour gives, as the root is to have them.
function given(colour: string): Record<string, string> {
  const t = tones(colour);
  return Object.fromEntries(
    (['light', 'dark'] as Theme[]).flatMap((theme) =>
      Object.keys(TONES[theme]).map((tone) => [ownName(theme, tone), t[theme][tone]]),
    ),
  );
}

const choices = (root: ParentNode) =>
  [...root.querySelectorAll('[aria-label="The accent, kept in this browser"] button')] as HTMLButtonElement[];
const choice = (root: ParentNode, name: string) => choices(root).find((b) => b.textContent === name) as HTMLButtonElement;
const pressed = (root: ParentNode) =>
  choices(root)
    .filter((b) => b.getAttribute('aria-pressed') === 'true')
    .map((b) => b.textContent);

describe("the Settings view's Look group", () => {
  it('sets the theme in this browser without an installation change', async () => {
    const page = draw(settingsSource().source);
    await settle();
    const buttons = [...page.querySelectorAll<HTMLButtonElement>('[aria-label="Look"] [aria-label="Theme"] button')];
    expect(buttons.map((b) => b.textContent)).toEqual(['Auto', 'Light', 'Dark']);
    expect(document.documentElement.dataset.theme).toBe('dark');
    act(() => buttons[1].click());
    expect(document.documentElement.dataset.theme).toBe('light');
    act(() => buttons[0].click());
    expect(document.documentElement.hasAttribute('data-theme')).toBe(false);
    expect(localStorage.getItem('wf-agents.theme')).toBe('auto');
    expect(dock(page)).toBeNull();
  });

  it('offers four colours, in the default at first with nothing set on the root, each with a mark of the accent it gives in light and in dark', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect(choices(page).map((b) => b.textContent)).toEqual(['Blue', 'Violet', 'Magenta', 'Cyan']);
    expect(pressed(page)).toEqual(['Blue']);
    expect(page.querySelector('.accent-pick')).toBeNull();
    expect(page.querySelector('input[type="color"]')).toBeNull();
    expect(onRoot()).toEqual({});
    const marks = choices(page).map((b) => b.querySelector('.accent-mark') as HTMLElement);
    expect(
      marks.map((m) => [m.style.getPropertyValue('--accent-mark'), m.style.getPropertyValue('--accent-mark-dark')]),
    ).toEqual(PRESETS.map((p) => [tones(p.colour).light.accent, tones(p.colour).dark.accent]));
    expect(page.querySelector('[aria-label="Look"]')?.textContent).toContain('Kept in this browser; takes effect at once.');
  });

  it('stands in the Others group of the page once the file is read, and alone where it could not be, and waits while it is read', async () => {
    const reading = settingsSource();
    reading.source.loadSettings = () => new Promise<SettingsPage>(() => undefined);
    const waiting = draw(reading.source);
    await settle();
    expect(waiting.querySelector('.message')?.textContent).toBe('Reading the settings');
    expect(waiting.querySelector('[aria-label="Look"]')).toBeNull();

    const s = settingsSource();
    s.source.loadSettings = async () => {
      throw new Error('the engine is not running');
    };
    const unreadable = draw(s.source);
    await settle();
    expect(unreadable.querySelector('.message')?.textContent).toBe(
      'The page could not read the settings: the engine is not running',
    );
    expect(pressed(unreadable)).toEqual(['Blue']);
  });

  it('draws the page in a colour as it is pressed, outside what Save writes, keeps it, and has it again as the page starts anew', async () => {
    const page = draw(settingsSource().source);
    await settle();
    const violet = PRESETS[1];
    act(() => choice(page, 'Violet').click());
    expect(onRoot()).toEqual(given(violet.colour));
    expect(onRoot()['--own-accent']).toBe(violet.colour);
    expect(pressed(page)).toEqual(['Violet']);
    expect(localStorage.getItem('wf-agents.accent')).toBe(violet.colour);
    // It is no change of the file: the bar of what is not saved does not come, and the draft holds nothing.
    expect(dock(page)).toBeNull();
    expect(localStorage.getItem('settings-draft')).toBeNull();

    // The page started anew: the root as the browser loads it, the accent read from what this browser keeps.
    unmountAll();
    document.documentElement.removeAttribute('style');
    startAccent();
    expect(onRoot()).toEqual(given(violet.colour));
    const again = draw(settingsSource().source);
    await settle();
    expect(pressed(again)).toEqual(['Violet']);

    act(() => choice(again, 'Blue').click());
    expect(onRoot()).toEqual({});
    expect(localStorage.getItem('wf-agents.accent')).toBeNull();
    expect(pressed(again)).toEqual(['Blue']);
  });

  it('starts a colour kept that is none of the four as the default, and forgets it, though it passes the rule that keeps clear of the meanings', async () => {
    // An accent an earlier page offered (or the owner chose): it would leave no colour pressed, so it is not taken.
    localStorage.setItem('wf-agents.accent', '#5f68f6');
    startAccent();
    expect(onRoot()).toEqual({});
    expect(localStorage.getItem('wf-agents.accent')).toBeNull();
    const page = draw(settingsSource().source);
    await settle();
    expect(pressed(page)).toEqual(['Blue']);
  });

  it('takes a kept value that is not a colour or is near a meaning as none, and one in capitals as itself', async () => {
    localStorage.setItem('wf-agents.accent', PRESETS[1].colour.toUpperCase());
    startAccent();
    expect(onRoot()).toEqual(given(PRESETS[1].colour));
    localStorage.setItem('wf-agents.accent', 'blue');
    startAccent();
    expect(onRoot()).toEqual({});
    localStorage.setItem('wf-agents.accent', '#e5484d');
    startAccent();
    expect(onRoot()).toEqual({});
    expect(localStorage.getItem('wf-agents.accent')).toBeNull();
    const page = draw(settingsSource().source);
    await settle();
    expect(pressed(page)).toEqual(['Blue']);
  });

  it('draws the page in a colour picked where the browser keeps nothing, and throws nothing', async () => {
    const refuse = () => {
      throw new Error('the browser keeps nothing here');
    };
    vi.stubGlobal('localStorage', {
      getItem: refuse,
      setItem: refuse,
      removeItem: refuse,
      clear: refuse,
      key: refuse,
      length: 0,
    });
    startAccent();
    const page = draw(settingsSource().source);
    await settle();
    act(() => choice(page, 'Cyan').click());
    expect(onRoot()).toEqual(given(PRESETS[3].colour));
    expect(pressed(page)).toEqual(['Cyan']);
    vi.unstubAllGlobals();
    expect(localStorage.getItem('wf-agents.accent')).toBeNull();
  });
});
