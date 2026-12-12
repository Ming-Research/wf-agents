// @vitest-environment happy-dom
import '../../dom-setup';

import { afterEach, describe, expect, it } from 'vitest';

import declarationFile from '../../../../wf-agents.toml?raw';
import { fixtureProjects, fixtureSettings } from '../fixtures';
import { writtenValue } from '../written';
import { box, cleanUp, draw, heads, part, pairs, settingsSource, settle } from './harness';

afterEach(cleanUp);

/// The sections of the Projects part, one for each project, by the name of the project.
const project = (root: ParentNode, name: string) =>
  [...part(root, 'Projects').querySelectorAll<HTMLElement>('section.settings-project')].find(
    (p) => p.querySelector('.project-head .mono')?.textContent === name,
  )!;

describe("the Settings view's Projects section", () => {
  it("gives each project a section: the keys of its tables of the file, then its declaration as the engine read it, key by key as written", async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const own = project(page, 'wf-agents');
    expect(heads(own)).toEqual([
      'Project wf-agents',
      'Changed here',
      'Changed in wf-agents.toml only',
      'top level',
      '[files.guide]',
      '[files.constitution]',
      '[project]',
      '[tests]',
      '[ci.fast]',
      '[ci.full]',
      '[pull_request]',
      '[protected]',
      '[heavy]',
      '[environment]',
    ]);
    const declared = own.querySelectorAll('h4.label')[1] as HTMLElement;
    expect(declared.title).toBe(
      'The engine read it from refs/remotes/origin/main:wf-agents.toml as it started or as main last moved, and runs with it until main gains one it can use',
    );
    // The declaration's keys each with its value as written, one over lines kept so, and nothing beside it.
    const tables = [...own.querySelectorAll('.file-table')];
    const written = (table: string, key: string) => [key, writtenValue(declarationFile, table, key)];
    expect(pairs(tables[0])).toEqual([written('', 'tree')]);
    expect(pairs(tables[4])).toEqual([written('tests', 'paths')]);
    expect(pairs(tables[4])[0][1], 'the paths of the tests are written over lines in the file, and shown so').toContain('\n');
    expect(pairs(tables[7])).toEqual([written('pull_request', 'merge_method'), written('pull_request', 'delete_branch')]);
    expect(pairs(tables[8]), 'the paths the project protects are those of the file').toEqual([written('protected', 'paths')]);
    // The boxes of the project's section are the keys of its tables the page changes but its slots, which the Running
    // section holds beside every project's.
    expect([...own.querySelectorAll('input, select, button')].map((b) => b.getAttribute('aria-label'))).toEqual([
      'projects.wf-agents.repo',
      'projects.wf-agents.main',
      'projects.wf-agents.allowed_config',
      'projects.wf-agents.github.repository',
      'projects.wf-agents.github.remote',
      'projects.wf-agents.github.start_minutes',
      'projects.wf-agents.github.gh',
      'projects.wf-agents.github.runners',
    ]);
  });

  it('says why the engine holds a project, in its words, and that it read no declaration of one the file named only since it started', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const notes = project(page, 'notes');
    expect(heads(notes)).toEqual(['Project notes', 'Changed here', 'Changed in wf-agents.toml only']);
    const held = fixtureProjects().find((p) => p.name === 'notes')!.declaration;
    if (held.kind !== 'held') throw new Error('The fixtures hold the project notes');
    expect(notes.querySelector('p.failed')?.textContent).toBe(
      `Held, its works paused until the engine starts with its declaration mended: ${held.why}`,
    );
    expect((notes.querySelectorAll('h4.label')[1] as HTMLElement).title).toBe(
      "The engine reads it from the project's main as it starts and again as main moves, and runs with the last it could use",
    );
    const drafts = project(page, 'drafts');
    expect(heads(drafts)).toEqual(['Project drafts', 'Changed here', 'Changed in wf-agents.toml only']);
    // The engine runs the project's repository with none yet: the column of what runs says so.
    expect(box(drafts, 'projects.drafts.repo').closest('tr')?.lastElementChild?.textContent).toBe('none');
    expect(box(drafts, 'projects.drafts.main').closest('tr')?.lastElementChild?.textContent).toBe('none');
    expect(drafts.querySelector('p.failed')).toBeNull();
    expect(drafts.querySelector('p.muted')?.textContent).toBe(
      "Not read: the engine reads a project's declaration as it starts, and the file did not name this project then.",
    );
  });

  it('shows one project alone, a table its declaration writes with no keys by its head, and none where there is no project', async () => {
    const site = fixtureProjects().find((p) => p.name === 'site')!;
    const one = draw(settingsSource({ ...fixtureSettings(), projects: [site] }).source);
    await settle();
    expect(part(one, 'Projects').querySelectorAll('section.settings-project').length).toBe(1);
    const tables = [...project(one, 'site').querySelectorAll('.file-table')];
    expect(tables.map((t) => t.querySelector('h4')?.textContent).slice(-2)).toEqual(['[heavy]', '[environment]']);
    expect(pairs(tables[tables.length - 1])).toEqual([]);
    const none = draw(settingsSource({ ...fixtureSettings(), projects: [] }).source);
    await settle();
    expect(part(none, 'Projects').querySelectorAll('section.settings-project').length).toBe(0);
  });

  it('shows what the installation’s file holds of the tables the page does not change, under the name of the file', async () => {
    const page0 = fixtureSettings();
    page0.tables.push({
      name: 'extras',
      leftOut: false,
      keys: [{ key: 'colour', written: '"blue"', running: null, change: null }],
    });
    const page = draw(settingsSource(page0).source);
    await settle();
    const shown = part(page, 'Projects').querySelector('section.settings-project')!;
    expect(shown.querySelector('h4')?.textContent).toBe('Changed in install.toml only');
    expect(pairs(shown.querySelector('.file-table')!)).toEqual([['colour', '"blue"']]);
  });
});
