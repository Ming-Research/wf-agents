// @vitest-environment happy-dom
import '../../dom-setup';

import { afterEach, describe, expect, it } from 'vitest';

import { cleanUp, counted, MOST_NODES, nodesOf, pageOfThisFile, settingsSource, tooManyNodes, warmUpsRun } from './harness';

afterEach(cleanUp);

// The page of this file is the one of the accounts' tests: the file's `owner` table alone.
pageOfThisFile({ sections: [], keys: ['owner.'] });

/// A container holding this many nodes, as a page drawn would.
function holding(nodes: number): HTMLElement {
  const container = document.createElement('div');
  for (let i = 0; i < nodes; i += 1) container.append(document.createElement('span'));
  return container;
}

describe('the harness of the Settings view: the nodes a page may have', () => {
  // The limit is of the page's nodes: a page of 745, as the whole fixture draws, is over it and one of 300 is not, and a test that
  // says it needs the whole page is not held to it. Fails where the count or the limit is wrong.
  it('says a page of 745 nodes is too large for a test that did not say it needs the whole page, and one of 300 is not', () => {
    expect(nodesOf(holding(745))).toBe(745);
    expect(tooManyNodes(745, false)).toContain('745 nodes');
    expect(tooManyNodes(MOST_NODES, false)).toBeNull();
    expect(tooManyNodes(MOST_NODES + 1, false)).not.toBeNull();
    expect(tooManyNodes(300, false)).toBeNull();
    expect(tooManyNodes(745, true)).toBeNull();
  });

  // The check runs when the test ends. Fails where a page counted over the limit does not fail the test, or one that said
  // whole does. A test that ends the check twice finds the next test clean.
  it('fails the test that drew a page over the limit when the test ends, and not one that said it needs the whole page', () => {
    counted(holding(745), true);
    expect(() => cleanUp()).not.toThrow();
    counted(holding(745), false);
    expect(() => cleanUp()).toThrow(/745 nodes/);
    expect(() => cleanUp()).not.toThrow();
  });

  // A source gives the cut of its file, the whole fixture where the test says so, and another cut where the test gives one.
  // Fails where a cut of the file is not made, or `'whole'` is cut, or a cut given is not the one made.
  it('gives the page of its file, the whole page where a test says so, and another cut where a test gives one', () => {
    expect(settingsSource().page.projects).toEqual([]);
    expect(settingsSource().page.tables.map((t) => t.name)).toEqual(['owner']);
    expect(settingsSource(undefined, 'whole').page.projects.map((p) => p.name)).toEqual(['wf-agents', 'site', 'notes', 'drafts']);
    const cut = settingsSource(undefined, { sections: ['running'], projects: ['site'] }).page;
    expect(cut.projects.map((p) => p.name)).toEqual(['site']);
    expect(cut.tables.flatMap((t) => t.keys.map((k) => `${t.name}.${k.key}`))).toEqual([
      'agents.work_budget_usd',
      'agents.let_on_allowance_usd',
    ]);
    expect(cut.projects[0].tables.map((t) => t.keys.map((k) => k.key))).toEqual([['slots']]);
  });

  // The page of the file is drawn twice before the first test, and taken down each time: nothing of it is left in the body, in
  // what the browser keeps, or among the pages counted. Fails where the file's page is not warmed (the count is 0), or what it
  // drew stays.
  it('draws the page of its file twice before the first test, and leaves nothing of it', () => {
    expect(warmUpsRun()).toBe(2);
    expect(document.body.children).toHaveLength(0);
    expect(localStorage.length).toBe(0);
    expect(() => cleanUp()).not.toThrow();
  });
});
