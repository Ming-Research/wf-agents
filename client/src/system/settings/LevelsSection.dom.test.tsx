// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';

import { fixtureSettings } from '../fixtures';
import { box, cleanUp, dock, draw, known, part, save, settingsSource, settle, type } from './harness';

afterEach(cleanUp);

/// The prices of the model `gpt-6.2-sol`, a model the file gives none of.
const SOL = 'agents.programs.codex.prices."gpt-6.2-sol"';

/// The page with Codex, a program that reports no cost, the file giving its first level a model and that model's prices.
function withPricedCodex() {
  const page0 = fixtureSettings();
  page0.programs = [known('claude'), known('codex', { priced: true })];
  const price = (written: string) => ({ written, running: null, change: { kind: 'price' as const } });
  page0.tables.push(
    {
      name: 'agents.programs.codex.models',
      leftOut: false,
      keys: [{ key: '1', written: '"gpt-6-luna"', running: null, change: { kind: 'name' } }],
    },
    {
      name: 'agents.programs.codex.compact_at',
      leftOut: false,
      keys: [{ key: '1', written: '230000', running: null, change: { kind: 'count' } }],
    },
    {
      name: 'agents.programs.codex.prices.gpt-6-luna',
      leftOut: false,
      keys: [
        { key: 'input', ...price('0.25') },
        { key: 'cached', ...price('0.025') },
        { key: 'output', ...price('2.0') },
      ],
    },
  );
  return page0;
}

describe("the Settings view's Levels section", () => {
  // Each key of the section is a box with what the engine runs with beside it: the highest level one round may run at is
  // one too though the file leaves it out, each level's context at which a session is compacted is a box of its own, and
  // a program's command is one. Fails where a key of the section has no box, or a key left out is shown as written.
  it('shows each key of the levels in a box, the highest level a round may run at though the file leaves it out, and each level\'s context and each program\'s command as boxes of their own', async () => {
    const page = draw(settingsSource().source);
    await settle();
    const levels = part(page, 'Levels');
    expect(box(levels, 'items.highest_level').value).toBe('3');
    expect(box(levels, 'agents.highest_level').value).toBe('');
    expect(box(levels, 'agents.highest_level').querySelector('option')?.textContent).toBe('left out');
    expect(box(levels, 'agents.highest_level').closest('tr')?.lastElementChild?.textContent).toBe(' · left out of the file');
    expect(['1', '2', '3'].map((level) => box(levels, `agents.programs.claude.compact_at.${level}`).value)).toEqual([
      '500000',
      '500000',
      '500000',
    ]);
    expect(box(levels, 'agents.programs.claude.compact_at.2').getAttribute('inputmode')).toBe('numeric');
    expect(box(levels, 'agents.programs.claude.command').value).toBe('claude');
    // A project's slots are the Running section's, not this one's.
    expect(box(levels, 'projects.wf-agents.slots')).toBeNull();
    expect(dock(page)).toBeNull();
  });

  // The program a round runs with is the one its account was added for, so no box of the file names one: the keys the page
  // changes are each program's own tables, and a program's context range is said on pointing at its boxes. Fails where a
  // box for the program the rounds run with comes back, or a program's boxes stop saying what it takes of the context.
  it('has no box for the program the rounds run with, and says what each program takes of the context on pointing at its boxes', async () => {
    const page0 = fixtureSettings();
    page0.programs = [known('claude', { compactRange: [100_000, 1_000_000] }), known('other')];
    const page = draw(settingsSource(page0).source);
    await settle();
    expect(box(page, 'agents.program')).toBeNull();
    expect(page.querySelector('.program-note')).toBeNull();
    expect(box(page, 'agents.programs.claude.compact_at.1').title).toBe(
      'claude compacts a session within 100000 and 1000000 tokens',
    );
  });

  it('opens the three prices of a model the file gives none of beside its level, holds the save back until they are given, and closes them where the model is given back', async () => {
    const page = draw(settingsSource(withPricedCodex()).source);
    await settle();
    // The prices the file gives of the level's model are boxes beside it; none is opened while the model has them.
    expect(box(page, 'agents.programs.codex.prices.gpt-6-luna.output').value).toBe('2.0');
    expect(box(page, `${SOL}.input`)).toBeNull();
    type(box(page, 'agents.programs.codex.models.1'), 'gpt-6.2-sol');
    // The model has no prices: its three are opened right after its level, to be written with it.
    const rows = [...page.querySelectorAll('table[aria-label="The settings the page changes"] tbody tr')];
    const at = rows.findIndex((r) => r.querySelector('[aria-label="agents.programs.codex.models.1"]') !== null);
    expect(rows.slice(at + 1, at + 4).map((r) => r.querySelector('input')?.getAttribute('aria-label'))).toEqual([
      `${SOL}.input`,
      `${SOL}.cached`,
      `${SOL}.output`,
    ]);
    expect(rows[at + 1].lastElementChild?.textContent).toBe('written with the model');
    expect(box(page, `${SOL}.input`).getAttribute('inputmode')).toBe('decimal');
    expect(save(page).disabled).toBe(true);
    // The prices still to be given are said in the bar, which they hold back from saving, by their keys.
    expect([...dock(page)!.querySelectorAll('.failed')].map((l) => l.textContent)).toEqual(
      ['input', 'cached', 'output'].map((p) => `${SOL}.${p}: still to be given`),
    );
    // Given back a model the file gives prices of, the level opens none, and nothing is changed.
    type(box(page, `${SOL}.input`), '9');
    type(box(page, 'agents.programs.codex.models.1'), 'gpt-6-luna');
    expect(box(page, `${SOL}.input`)).toBeNull();
    expect(dock(page)).toBeNull();
  });

  it('saves a level changed to a model the file gives no prices of together with its three prices, in one request', async () => {
    const s = settingsSource(withPricedCodex());
    const page = draw(s.source);
    await settle();
    type(box(page, 'agents.programs.codex.models.1'), 'gpt-6.2-sol');
    type(box(page, `${SOL}.input`), '1.25');
    type(box(page, `${SOL}.cached`), '0.125');
    type(box(page, `${SOL}.output`), '10');
    expect(save(page).disabled).toBe(false);
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([
      {
        base: 'fixture',
        set: [
          { key: 'agents.programs.codex.models.1', value: 'gpt-6.2-sol' },
          { key: `${SOL}.input`, value: 1.25 },
          { key: `${SOL}.cached`, value: 0.125 },
          { key: `${SOL}.output`, value: 10 },
        ],
      },
    ]);
  });
});

describe("the Settings view's keys of a program that reports no cost, for model names the owner may type", () => {
  // What the engine reads of a saved file is the prices of the model by the name its models key gives, so a model typed
  // with spaces round it must reach the engine as one name in both the model's key and its prices' keys. The reference is
  // the TOML quoting of a key (a key is bare only of letters, digits, dashes and underscores) and the engine's reader,
  // which looks a model's prices up by the exact name. Fails where the name sent as the model is not the name the prices
  // are sent under.
  it('sends a model typed with spaces round it under the same name in its key and in its prices', async () => {
    const page0 = fixtureSettings();
    page0.programs = [known('claude'), known('codex', { priced: true })];
    page0.tables.push({
      name: 'agents.programs.codex.models',
      keys: ['1', '2', '3'].map((level) => ({ key: level, written: '"gpt-6-luna"', running: null, change: { kind: 'name' } })),
      leftOut: false,
    });
    const s = settingsSource(page0);
    const page = draw(s.source);
    await settle();
    type(box(page, 'agents.programs.codex.models.1'), '  big  ');
    type(box(page, 'agents.programs.codex.models.2'), 'big');
    type(box(page, 'agents.programs.codex.models.3'), 'big');
    const priced = [...page.querySelectorAll('[aria-label]')]
      .map((e) => e.getAttribute('aria-label') ?? '')
      .filter((label) => label.startsWith('agents.programs.codex.prices.'));
    for (const label of priced) type(box(page, label), '1');
    act(() => save(page).click());
    await settle();
    const set = s.sent[0].set;
    const model = set.find((x) => x.key === 'agents.programs.codex.models.1')?.value;
    expect(typeof model).toBe('string');
    const quoted = /^[A-Za-z0-9_-]+$/.test(model as string) ? (model as string) : JSON.stringify(model);
    const prices = set.filter((x) => x.key.startsWith('agents.programs.codex.prices.')).map((x) => x.key);
    expect(prices.length).toBeGreaterThan(0);
    for (const key of prices) {
      expect(
        key.startsWith(`agents.programs.codex.prices.${quoted}.`) ||
          // The three levels name `big` too, whose prices are the ones typed once.
          key.startsWith('agents.programs.codex.prices.big.'),
        `${key} for the model ${JSON.stringify(model)}`,
      ).toBe(true);
    }
    // The model of level 1 has prices under its own name, whichever name that is.
    expect(
      prices.some((key) => key.startsWith(`agents.programs.codex.prices.${quoted}.`)),
      `no price is sent under the model ${JSON.stringify(model)}: ${prices.join(', ')}`,
    ).toBe(true);
  });
});
