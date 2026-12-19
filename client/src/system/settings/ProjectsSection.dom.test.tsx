// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';

import { type SettingsSlice } from '../fixtures';
import dockSource from './Dock.tsx?raw';
import projectsSource from './ProjectsSection.tsx?raw';
import runningSource from './RunningSection.tsx?raw';
import { SETTINGS_PROJECT_WORDS, SETTINGS_RUNNING_WORDS } from '../../works/words';
import {
  box,
  button,
  cleanUp,
  pageOfThisFile,
  dock,
  dockButton,
  draw,
  part,
  save,
  settingsSource,
  settle,
  tick,
  type,
} from './harness';

afterEach(cleanUp);

// The tests of this section look at the table of the projects and the bar at the foot; the one that looks at the slots a
// project added takes in the table of the Running section draws that section too.
const PROJECTS = ['wf-agents', 'site', 'notes', 'drafts'];
// The tests of adding a project look at the new row and the two projects of the file that name every machine between them.
const TWO: SettingsSlice = { sections: ['projects'], projects: ['wf-agents', 'site'] };
pageOfThisFile({ sections: ['projects'], projects: PROJECTS });

const table = (root: ParentNode) => part(root, 'Projects').querySelector('table[aria-label="The projects"]')!;
const rows = (root: ParentNode) => [...table(root).querySelectorAll('tbody tr')];
/// The row of a project of the file, by the name in its first cell.
const rowOf = (root: ParentNode, name: string) => rows(root).find((r) => r.children[0].textContent === name)!;
const heads = (root: ParentNode) => [...table(root).querySelectorAll('thead th')].map((h) => h.textContent);
const pressed = (page: ParentNode) => act(() => button(part(page, 'Projects'), 'Add project').click());
/// What the bar says in red, by its lines.
const red = (page: ParentNode) => [...dock(page)!.querySelectorAll('.dock-line .failed')].map((l) => l.textContent);

describe("the Settings view's Projects section", () => {
  // One table of the projects, a column for each machine the file's projects name after the engine's own, in the order they
  // first stand. Fails where the section keeps a block for each project or a column is missing or moved.
  it('is one table of the projects: name, checkout, main branch, repository, and a column for each machine the file names', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect(heads(page)).toEqual(['Project', 'Checkout on this machine', 'Main branch', 'GitHub repository', 'github', '14900k', 'nuc']);
    expect(rows(page).map((r) => r.children[0].textContent)).toEqual(['wf-agents', 'site', 'notes', 'drafts']);
    const own = rowOf(page, 'wf-agents');
    expect(box(own, 'projects.wf-agents.repo').value).toBe('/path/to/wf-agents');
    expect(box(own, 'projects.wf-agents.main').value).toBe('main');
    expect(box(own, 'projects.wf-agents.github.repository').value).toBe('owner/wf-agents');
    expect(part(page, 'Projects').querySelector('.settings-project')).toBeNull();
    // The four keys the file alone changes have no box.
    for (const key of ['allowed_config', 'github.remote', 'github.start_minutes', 'github.gh']) {
      expect(box(page, `projects.wf-agents.${key}`), key).toBeNull();
    }
  });

  // The name opens the project's declaration where GitHub keeps it, on the main branch the file names, in a new tab that has
  // no handle to this page. Fails where the address uses another branch or the repository, or opens in this tab.
  it('makes each name a link to its declaration on GitHub, on its main branch, in a new tab', async () => {
    const page = draw(settingsSource().source);
    await settle();
    const own = rowOf(page, 'wf-agents').querySelector('a')!;
    expect(own.getAttribute('href')).toBe('https://github.com/owner/wf-agents/blob/main/wf-agents.toml');
    expect(own.getAttribute('target')).toBe('_blank');
    expect(own.getAttribute('rel')).toContain('noopener');
    expect(rowOf(page, 'site').querySelector('a')!.getAttribute('href')).toBe('https://github.com/owner/site/blob/trunk/wf-agents.toml');
    // The address is made from what the file gives, not from what is typed.
    type(box(page, 'projects.site.main'), 'next');
    expect(rowOf(page, 'site').querySelector('a')!.getAttribute('href')).toBe('https://github.com/owner/site/blob/trunk/wf-agents.toml');
  });

  it('writes a name with no link where the file gives no repository or no main branch', async () => {
    const page0 = settingsSource().page;
    const github = page0.projects[0].tables[1].keys.find((k) => k.key === 'repository')!;
    github.written = '""';
    const page = draw(settingsSource(page0).source);
    await settle();
    expect(rowOf(page, 'wf-agents').querySelector('a')).toBeNull();
    expect(rowOf(page, 'site').querySelector('a')).not.toBeNull();
  });

  // The check after a checkout is the engine's word of the directory the file gives, and stands only while the box holds what
  // the file gives. Fails where it stands over a changed box, is drawn for a checkout git does not find, or is missing for
  // one it does.
  it('draws a check after a checkout git finds, and a warning with git’s words after one it does not', async () => {
    const page = draw(settingsSource().source);
    await settle();
    const found = rowOf(page, 'wf-agents').children[1].querySelector('.mark')!;
    expect(found.classList.contains('mark-good')).toBe(true);
    expect(found.getAttribute('title')).toBe('A git checkout, its main branch found');
    expect(found.querySelector('svg path')).not.toBeNull();
    const missing = rowOf(page, 'notes').children[1].querySelector('.mark')!;
    expect(missing.classList.contains('mark-warn')).toBe(true);
    expect(missing.getAttribute('title')).toBe(
      'Not a git checkout with its main branch found: git rev-parse --verify --quiet refs/heads/main^{commit}: fatal: not a git repository',
    );
  });

  it('draws neither the check nor the warning once the box is changed, and the check again where the file’s value is typed back', async () => {
    const page = draw(settingsSource().source);
    await settle();
    type(box(page, 'projects.wf-agents.repo'), '/elsewhere');
    expect(rowOf(page, 'wf-agents').children[1].querySelector('.mark')).toBeNull();
    type(box(page, 'projects.wf-agents.repo'), '/path/to/wf-agents');
    expect(rowOf(page, 'wf-agents').children[1].querySelector('.mark')).not.toBeNull();
    // The check is of the main branch too: a main branch typed over the file's takes it back.
    type(box(page, 'projects.notes.main'), 'trunk');
    expect(rowOf(page, 'notes').children[1].querySelector('.mark')).toBeNull();
  });

  it('marks a project the engine holds beside its name, with the engine’s reason on pointing, and no other', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const held = rowOf(page, 'notes').children[0].querySelector('.mark')!;
    expect(held.classList.contains('mark-warn')).toBe(true);
    expect(held.getAttribute('title')).toBe(`The engine holds this project, and its works pause: ${s.page.projects[2].held}`);
    expect(rowOf(page, 'wf-agents').children[0].querySelector('.mark')).toBeNull();
    expect(rowOf(page, 'site').children[0].querySelector('.mark')).toBeNull();
  });

  // A tick changes the project's list of machines alone, and the list keeps the file's order for those still ticked; a list
  // given back as the file has it is no change.
  it('ticks a machine into the project’s list and keeps the file’s order, and a tick put back is no change', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const own = (machine: string) => box(page, `wf-agents checks run on ${machine}`) as unknown as HTMLInputElement;
    expect([own('github').checked, own('14900k').checked, own('nuc').checked]).toEqual([true, true, false]);
    tick(page, 'wf-agents checks run on github');
    expect(save(page).disabled).toBe(false);
    act(() => dockButton(page, 'Show changes').click());
    expect([...dock(page)!.querySelectorAll('tbody tr')].map((r) => [...r.children].map((c) => c.textContent))).toEqual([
      ['wf-agents checks run on', '["github", "14900k"] → ["14900k"]', 'after a restart', 'Undo'],
    ]);
    tick(page, 'wf-agents checks run on github');
    expect(dock(page)).toBeNull();
    // `site` lists github and nuc: the 14900k put in after them, in the order of the columns.
    tick(page, 'site checks run on 14900k');
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([{ base: 'fixture', set: [{ key: 'projects.site.github.runners', value: ['github', 'nuc', '14900k'] }] }]);
  });

  it('names the keys of a project in the list of what is not saved by its name and what they are of it', async () => {
    const page = draw(settingsSource().source);
    await settle();
    type(box(page, 'projects.site.repo'), '/other');
    type(box(page, 'projects.site.main'), 'next');
    type(box(page, 'projects.site.github.repository'), 'owner/else');
    act(() => dockButton(page, 'Show changes').click());
    expect([...dock(page)!.querySelectorAll('tbody tr td:first-child')].map((c) => c.textContent)).toEqual([
      'site checkout',
      'site main branch',
      'site GitHub repository',
    ]);
  });
});

describe("the Settings view's Projects section: adding a project", () => {
  // The button stands under the table, not in the header; a press adds one row to fill in, and the same project to the table
  // of slots. Fails where it stands elsewhere or adds a project with no row in the slots.
  it('adds a row of four empty boxes under the table with every machine ticked, and the project to the table of slots', async () => {
    const page = draw(settingsSource(undefined, { sections: ['projects', 'running'], projects: PROJECTS }).source);
    await settle();
    const add = button(part(page, 'Projects'), 'Add project');
    expect(add.closest('table')).toBeNull();
    expect(add.closest('h3')).toBeNull();
    expect(table(page).compareDocumentPosition(add) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    pressed(page);
    expect(rows(page)).toHaveLength(5);
    const row = rows(page)[4];
    expect([...row.querySelectorAll('input[type="text"], input:not([type])')].map((i) => [i.getAttribute('aria-label'), (i as HTMLInputElement).value, i.getAttribute('placeholder')])).toEqual([
      ['New project 1 name', '', 'name'],
      ['New project 1 checkout', '', 'its checkout on this machine'],
      ['New project 1 main branch', 'main', 'main'],
      ['New project 1 GitHub repository', '', 'owner/repository'],
    ]);
    expect([...row.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')].map((c) => c.checked)).toEqual([true, true, true]);
    // In the table of slots the project stands as it is named, not run yet.
    const slots = [...part(page, 'Running').querySelectorAll('table[aria-label="The slots of each project"] tbody tr')];
    expect(slots.map((r) => r.children[0].textContent)).toEqual(['wf-agents', 'site', 'notes', 'drafts', 'new project', 'All projects']);
    expect(slots[4].children[2].textContent).toBe('—');
    expect(slots[5].children[1].textContent).toBe('7');
  });

  // The bar says in red what is still to be given, in the words of the catalogue, and holds both saves back until it is.
  it('says in red what a new project still needs, shortened to what lacks, and holds both saves back until it is given', async () => {
    const page = draw(settingsSource(undefined, TWO).source);
    await settle();
    pressed(page);
    expect(red(page)).toEqual(['New project · new project needs a name, a checkout and a GitHub repository']);
    expect(dockButton(page, 'Save').disabled).toBe(true);
    expect(dockButton(page, 'Save and restart').disabled).toBe(true);
    type(box(page, 'New project 1 name'), 'docs');
    expect(red(page)).toEqual(['New project · docs needs a checkout and a GitHub repository']);
    type(box(page, 'New project 1 checkout'), '/path/to/docs');
    expect(red(page)).toEqual(['New project · docs needs a GitHub repository']);
    expect(dockButton(page, 'Save').disabled).toBe(true);
    type(box(page, 'New project 1 GitHub repository'), 'owner/docs');
    expect(red(page)).toEqual([]);
    expect(dockButton(page, 'Save').disabled).toBe(false);
    expect(dockButton(page, 'Save and restart').disabled).toBe(false);
    // What is typed is in the one fill of what is not saved.
    expect(box(page, 'New project 1 name').classList.contains('unsaved')).toBe(true);
    expect(box(page, 'New project 1 main branch').classList.contains('unsaved')).toBe(true);
  });

  /// A new project given its name, checkout and repository, as the owner gives them.
  const given = (page: ParentNode) => {
    pressed(page);
    type(box(page, 'New project 1 name'), 'docs');
    type(box(page, 'New project 1 checkout'), '/path/to/docs');
    type(box(page, 'New project 1 GitHub repository'), 'owner/docs');
  };

  // One request holds the five keys of the new project, as the file writes them, and the engine takes the project as it starts
  // again; what was typed is dropped only where the save was taken.
  it('keeps the new row with what was typed in it where the save is refused', async () => {
    const s = settingsSource(undefined, TWO);
    s.refuse = 'install.toml changed since the page read it: read it again, and change it then';
    const page = draw(s.source);
    await settle();
    given(page);
    act(() => save(page).click());
    await settle();
    expect(rows(page)).toHaveLength(3);
    expect(box(page, 'New project 1 name').value).toBe('docs');
  });

  it('saves a new project in one request of exactly its five keys, and drops the row once the save is taken', async () => {
    const s = settingsSource(undefined, TWO);
    const page = draw(s.source);
    await settle();
    given(page);
    tick(page, 'New project 1 checks run on nuc');
    act(() => save(page).click());
    await settle();
    expect(s.sent.at(-1)).toEqual({
      base: 'fixture',
      set: [
        { key: 'projects.docs.repo', value: '/path/to/docs' },
        { key: 'projects.docs.main', value: 'main' },
        { key: 'projects.docs.slots', value: 1 },
        { key: 'projects.docs.github.repository', value: 'owner/docs' },
        { key: 'projects.docs.github.runners', value: ['github', '14900k'] },
      ],
    });
    expect(rows(page)).toHaveLength(2);
    expect(dock(page)).toBeNull();
    expect(page.querySelector('.said')?.textContent).toContain('The engine takes it as it starts again.');
  });

  it('keeps the new row through a reload, with what was typed in it', async () => {
    const s = settingsSource(undefined, TWO);
    const page = draw(s.source);
    await settle();
    pressed(page);
    type(box(page, 'New project 1 name'), 'docs');
    type(box(page, 'New project 1 checkout'), '/path/to/docs');
    const again = draw(s.source);
    await settle();
    expect(box(again, 'New project 1 name').value).toBe('docs');
    expect(box(again, 'New project 1 checkout').value).toBe('/path/to/docs');
    expect(box(again, 'New project 1 main branch').value).toBe('main');
  });

  it('takes a new row out with its cross, and with it what was typed in it', async () => {
    const page = draw(settingsSource(undefined, TWO).source);
    await settle();
    pressed(page);
    type(box(page, 'New project 1 name'), 'docs');
    const out = rows(page)[2].querySelector<HTMLButtonElement>('button.row-out')!;
    expect(out.title).toBe('Take this new project out');
    expect(out.querySelector('svg path')).not.toBeNull();
    act(() => out.click());
    expect(rows(page)).toHaveLength(2);
    expect(dock(page)).toBeNull();
    expect(localStorage.getItem('settings-draft')).toBeNull();
  });

  it('undoes a new project from the bar, with all of it', async () => {
    const page = draw(settingsSource(undefined, TWO).source);
    await settle();
    pressed(page);
    type(box(page, 'New project 1 name'), 'docs');
    type(box(page, 'New project 1 checkout'), '/path/to/docs');
    act(() => dockButton(page, 'Show changes').click());
    expect([...dock(page)!.querySelectorAll('tbody tr')].map((r) => [...r.children].map((c) => c.textContent))).toEqual([
      ['New project · docs', '/path/to/docs', 'after a restart', 'Undo'],
    ]);
    act(() => button(dock(page)!, 'Undo').click());
    expect(rows(page)).toHaveLength(2);
    expect(dock(page)).toBeNull();
  });

  // What was typed that the engine would refuse is said under the table and holds the saves back. Fails where a name the file
  // has is taken for a new project, or a repository that is not owner/name is written.
  it('refuses a name a project has already, and says it once where two new projects have it', async () => {
    const page = draw(settingsSource(undefined, TWO).source);
    await settle();
    pressed(page);
    pressed(page);
    type(box(page, 'New project 1 name'), 'site');
    type(box(page, 'New project 2 name'), 'site');
    expect([...part(page, 'Projects').querySelectorAll('ul.failed li')].map((l) => l.textContent)).toEqual(['site is already a project']);
    expect(dockButton(page, 'Save').disabled).toBe(true);
  });

  it('refuses a repository that is not owner/name, beside the name a project has already', async () => {
    const page = draw(settingsSource(undefined, TWO).source);
    await settle();
    pressed(page);
    type(box(page, 'New project 1 name'), 'site');
    type(box(page, 'New project 1 GitHub repository'), 'not-a-repository');
    expect([...part(page, 'Projects').querySelectorAll('ul.failed li')].map((l) => l.textContent)).toEqual([
      'site is already a project',
      'not-a-repository is no GitHub repository: it is owner/name',
    ]);
    expect(dockButton(page, 'Save').disabled).toBe(true);
  });
});

/// Whether a source writes a text as a string or as words between tags: a comment, and a name of code that holds the text, do not.
/// The text stands as written, whole words of it, and not inside a longer name such as the key `dropProject` for the word Project.
function writes(source: string, text: string): boolean {
  const code = source.split('\n').filter((line) => !/^\s*\/\//.test(line)).join('\n');
  const literals = [...code.matchAll(/(['"`])((?:\\.|(?!\1)[^\\])*)\1/g)].map((m) => m[2]);
  const tagged = [...code.matchAll(/>([^<>{}]+)</g)].map((m) => m[1]);
  const as = new RegExp(`(?<![\\p{L}\\p{N}_])${text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\p{L}\\p{N}_])`, 'u');
  return [...literals, ...tagged].some((found) => as.test(found));
}

describe("the sentences of the Settings view's Running and Projects sections", () => {
  // Each sentence the catalogue gives is written there alone: no section or the bar says it again in its own words, and the
  // bar's red words are the catalogue's.
  it('are the catalogue’s: no component writes one of them again, and the bar’s red words are the catalogue’s', async () => {
    const strings = [
      ...Object.values(SETTINGS_RUNNING_WORDS),
      ...Object.values(SETTINGS_PROJECT_WORDS).filter((w) => typeof w === 'string'),
    ].filter((w): w is string => typeof w === 'string' && w.length > 4);
    expect(strings.length).toBeGreaterThan(10);
    for (const text of strings) {
      for (const [name, source] of [['RunningSection', runningSource], ['ProjectsSection', projectsSource], ['Dock', dockSource]] as const) {
        expect(writes(source, text), `${name} writes “${text}”`).toBe(false);
      }
    }
    const page = draw(settingsSource().source);
    await settle();
    pressed(page);
    const { newProject, needs, needName, needCheckout, needRepository } = SETTINGS_PROJECT_WORDS;
    expect(red(page)).toEqual([`${newProject('')} ${needs([needName, needCheckout, needRepository])}`]);
  });
});
