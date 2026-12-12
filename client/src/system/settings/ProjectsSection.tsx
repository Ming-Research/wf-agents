// The Projects section of the Settings view: one table of the projects, each with its name (which opens its declaration on
// GitHub), its checkout on this machine and whether git finds a checkout with its main branch there, its main branch, its
// repository on GitHub, and a box to tick for each machine its checks may run on; under it, Add project, which adds a row to
// fill in and the same project to the table of slots. A project added is saved with the rest and runs once the engine has
// started again.

import { Button, Checkbox, CROSS, TICK } from '../../parts';
import { SETTINGS_PROJECT_WORDS as words } from '../../works/words';
import type { ProjectSettings } from '../api';
import { ViewTable } from '../parts';
import { EXCLAIM, Mark, Stroke, TextBox } from './controls';
import { Problems } from './KeyTable';
import {
  type Added,
  type Changeable,
  type Label,
  machinesOf,
  namesOf,
  problemsOf,
  type SectionProps,
  sectionOf,
  tickedRunners,
} from './model';

/// How many parts of the width of the table the project, its checkout, its main branch and its repository take, and each box
/// of a machine.
const SHARES = { project: 14, checkout: 33, main: 10, repository: 19, machine: 8 };

/// The keys of a project the section changes, by the end of their key.
const TAILS = ['repo', 'main', 'github.repository', 'github.runners'] as const;

/// The words the list of what is not saved names a key of a project by, by the end of its key.
const NAMES: Record<(typeof TAILS)[number], string> = {
  repo: 'checkout',
  main: 'main branch',
  'github.repository': 'GitHub repository',
  'github.runners': 'checks run on',
};

/// The keys of the section the page changes, each named by its project and what it is of it, in the order the page lists them.
export function projectsLabels(keys: SectionProps['keys']): Label[] {
  return keys.flatMap((c) => {
    const tail = tailOf(c);
    return tail === undefined || c.project === undefined ? [] : [{ key: c.key, label: `${c.project} ${NAMES[tail]}` }];
  });
}

/// Which of the keys the section changes of a project a key is.
function tailOf(c: Changeable): (typeof TAILS)[number] | undefined {
  return sectionOf(c.key) === 'projects' ? TAILS.find((t) => c.key.endsWith(`.${t}`)) : undefined;
}

export function ProjectsSection({ page, keys, valueOf, set, named, added, addedProblems, addProject, dropProject, setAdded }: SectionProps) {
  const machines = machinesOf(keys);
  const shares = [SHARES.project, SHARES.checkout, SHARES.main, SHARES.repository, ...machines.map(() => SHARES.machine)];
  const own = keys.filter((c) => tailOf(c) !== undefined);
  return (
    <>
      <ViewTable
        heads={['Project', 'Checkout on this machine', 'Main branch', 'GitHub repository', ...machines]}
        shares={shares}
        label="The projects"
      >
        {page.projects.map((p) => (
          <ProjectRow key={p.name} project={p} keys={keys} machines={machines} valueOf={valueOf} set={set} />
        ))}
        {added.map((a, at) => (
          <AddedRow
            key={a.id}
            added={a}
            at={at + 1}
            machines={machines}
            setAdded={setAdded}
            dropProject={dropProject}
          />
        ))}
      </ViewTable>
      <div className="settings-add">
        <Button onClick={() => addProject(machines)}>{words.addProject}</Button>
      </div>
      <Problems list={[...problemsOf(own, valueOf, named), ...addedProblems]} />
    </>
  );
}

/// The key of a project that ends so, the file's.
const keyOf = (keys: Changeable[], project: string, tail: (typeof TAILS)[number]) =>
  keys.find((c) => c.project === project && c.key.endsWith(`.${tail}`) && tailOf(c) === tail);

/// The address of a project's declaration on GitHub, from the repository and the main branch the file gives; none where it
/// gives either no repository or no main branch.
function declarationAt(repository: string, main: string): string | null {
  const repo = repository.trim();
  const branch = main.trim();
  return repo === '' || branch === '' ? null : `https://github.com/${repo}/blob/${encodeURI(branch)}/wf-agents.toml`;
}

/// Whether a list of names holds a machine.
// default: a list that is no list of names holds no machine ticked.
const ticks = (list: string, machine: string): boolean => (namesOf(list) ?? []).includes(machine);

/// A project of the file: its name, which opens its declaration, with a mark where the engine holds it; its checkout with
/// what git says of it; its main branch and repository; and a box for each machine.
function ProjectRow({ project: p, keys, machines, valueOf, set }: {
  project: ProjectSettings;
  keys: Changeable[];
  machines: string[];
  valueOf: SectionProps['valueOf'];
  set: SectionProps['set'];
}) {
  const repo = keyOf(keys, p.name, 'repo');
  const main = keyOf(keys, p.name, 'main');
  const repository = keyOf(keys, p.name, 'github.repository');
  const runners = keyOf(keys, p.name, 'github.runners');
  const mine = [repo, main, repository, runners].filter((c): c is Changeable => c !== undefined);
  const changed = mine.some((c) => valueOf(c) !== c.value);
  // The check is of the checkout and the main branch the file gives: a box changed since says nothing of it.
  const checked = (repo === undefined || valueOf(repo) === repo.value) && (main === undefined || valueOf(main) === main.value);
  const address = repository === undefined || main === undefined ? null : declarationAt(repository.value, main.value);
  return (
    <tr>
      <td className={changed ? 'mono unsaved-row' : 'mono'}>
        <span className="cell-flex">
          {address === null ? (
            <span title={p.name}>{p.name}</span>
          ) : (
            <a className="link" href={address} target="_blank" rel="noopener noreferrer" title={words.declarationTitle}>
              {p.name}
            </a>
          )}
          {p.held !== undefined && <Mark d={EXCLAIM} tone="warn" words={words.held(p.held)} />}
        </span>
      </td>
      <td>
        {repo !== undefined && (
          <span className="cell-flex">
            <TextBox c={repo} value={valueOf(repo)} onChange={(v) => set(repo.key, v)} />
            {checked && p.checkout !== undefined && (
              p.checkout.found ? (
                <Mark d={TICK} tone="good" words={words.found} />
              ) : (
                <Mark d={EXCLAIM} tone="warn" words={words.notFound(p.checkout.why)} />
              )
            )}
          </span>
        )}
      </td>
      <td>{main !== undefined && <TextBox c={main} value={valueOf(main)} onChange={(v) => set(main.key, v)} />}</td>
      <td>
        {repository !== undefined && (
          <TextBox c={repository} value={valueOf(repository)} onChange={(v) => set(repository.key, v)} />
        )}
      </td>
      {machines.map((machine) => {
        if (runners === undefined) return <td key={machine} />;
        const value = valueOf(runners);
        const on = ticks(value, machine);
        const inFile = ticks(runners.value, machine);
        return (
          <td key={machine}>
            <Checkbox
              checked={on}
              unsaved={on !== inFile}
              of={runners.key}
              label={`${p.name} checks run on ${machine}`}
              title={words.machineTitle(machine)}
              onChange={(ticked) => set(runners.key, tickedRunners(runners, value, machine, ticked, machines))}
            />
          </td>
        );
      })}
    </tr>
  );
}

/// A project added on the page: four boxes to fill in, a box for each machine, ticked at first, and the cross that takes the
/// row out. A box with something typed in it is in the one fill of what is not saved.
function AddedRow({ added: a, at, machines, setAdded, dropProject }: {
  added: Added;
  /// Its place among the projects added, from 1, which names its boxes for what reads the page.
  at: number;
  machines: string[];
  setAdded: SectionProps['setAdded'];
  dropProject: SectionProps['dropProject'];
}) {
  const box = (field: 'name' | 'repo' | 'main' | 'repository', label: string, placeholder: string) => (
    <input
      className={a[field] === '' ? 'field mono' : 'field mono unsaved'}
      aria-label={`New project ${at} ${label}`}
      placeholder={placeholder}
      value={a[field]}
      onChange={(e) => setAdded(a.id, field, e.target.value)}
    />
  );
  return (
    <tr>
      <td className="unsaved-row">
        <span className="cell-flex">
          {box('name', 'name', words.placeholders.name)}
          <button type="button" className="row-out" aria-label={words.takeOut} title={words.takeOut} onClick={() => dropProject(a.id)}>
            <Stroke d={CROSS} />
          </button>
        </span>
      </td>
      <td>{box('repo', 'checkout', words.placeholders.repo)}</td>
      <td>{box('main', 'main branch', words.placeholders.main)}</td>
      <td>{box('repository', 'GitHub repository', words.placeholders.repository)}</td>
      {machines.map((machine) => (
        <td key={machine}>
          <Checkbox
            checked={a.runners.includes(machine)}
            unsaved
            label={`New project ${at} checks run on ${machine}`}
            title={words.machineTitle(machine)}
            onChange={(ticked) =>
              setAdded(a.id, 'runners', JSON.stringify(machines.filter((m) => (m === machine ? ticked : a.runners.includes(m)))))
            }
          />
        </td>
      ))}
    </tr>
  );
}
