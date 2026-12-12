// The Projects section of the Settings view: for each project, what the installation's file holds of it beyond its slots,
// and its own declaration as the engine holds it. Here as the file writes them; the section is drawn anew as a table of
// projects by its own item.

import type { ReactNode } from 'react';

import { ViewTable } from '../parts';
import type { ProjectSettings } from '../api';
import { FileTable } from './FileTable';
import { KEY_SHARES, KeyRow, Problems } from './KeyTable';
import { choicesOf, type Label, problemsOf, type SectionProps, sectionOf } from './model';

/// The keys of the section, each named by its key, in the order the page lists them.
export function projectsLabels(keys: SectionProps['keys']): Label[] {
  return keys.filter((c) => sectionOf(c.key) === 'projects').map((c) => ({ key: c.key, label: c.key }));
}

export function ProjectsSection({ page, keys, valueOf, set, named }: SectionProps) {
  // default: `split` gives at least one part, so `pop` gives the file's name; the whole text is for the type only.
  const fileName = page.file.split('/').pop() ?? page.file;
  const fileOnly = page.tables
    .map((t) => ({ ...t, keys: t.keys.filter((k) => k.change === null) }))
    .filter((t) => t.keys.length > 0);
  return (
    <>
      {fileOnly.length > 0 && (
        <section className="settings-project">
          <h4 className="view-sub label">Changed in {fileName} only</h4>
          {fileOnly.map((t) => (
            <FileTable key={t.name} table={t} />
          ))}
        </section>
      )}
      {page.projects.map((p) => {
        const own = keys.filter((c) => c.project === p.name && sectionOf(c.key) === 'projects');
        return (
          <ProjectPart
            key={p.name}
            project={p}
            file={fileName}
            declarationFile={page.declarationFile}
            changed={own.map((c) => (
              <KeyRow key={c.key} c={c} value={valueOf(c)} choices={choicesOf(c, named)} onChange={(v) => set(c.key, v)} />
            ))}
            problems={problemsOf(own, valueOf, named)}
          />
        );
      })}
    </>
  );
}

/// A project, named: the rows of what the page changes of it, the rest of its tables of the installation's file, table by
/// table as the file's other tables are shown; then, under the name of the file it declares itself in, its declaration as
/// the engine goes on with it, read from the project's main as it started or as main last moved, table by table, each key
/// with its value as written; or why the engine holds the project, in the engine's words; or that the engine read none,
/// the file not naming the project as it started.
function ProjectPart({ project: p, file, declarationFile, changed, problems }: {
  project: ProjectSettings;
  /// The name of the installation's file.
  file: string;
  declarationFile: string;
  /// The rows of the keys of the project's tables the page changes.
  changed: ReactNode[];
  problems: string[];
}) {
  const d = p.declaration;
  const fileOnly = p.tables
    .map((t) => ({ ...t, keys: t.keys.filter((k) => k.change === null) }))
    .filter((t) => t.keys.length > 0);
  return (
    <section className="settings-project">
      <h4 className="view-sub project-head">
        Project <span className="mono">{p.name}</span>
      </h4>
      {changed.length > 0 && (
        <>
          <h4 className="view-sub label">Changed here</h4>
          <ViewTable heads={['Key', 'Value', 'The engine runs with']} shares={KEY_SHARES} label={`The settings of ${p.name} the page changes`}>
            {changed}
          </ViewTable>
          <Problems list={problems} />
        </>
      )}
      {fileOnly.length > 0 && (
        <>
          <h4 className="view-sub label">Changed in {file} only</h4>
          {fileOnly.map((t) => (
            <FileTable key={t.name} table={t} />
          ))}
        </>
      )}
      <h4
        className="view-sub label"
        title={
          d.kind === 'read'
            ? `The engine read it from ${d.at} as it started or as main last moved, and runs with it until main gains one it can use`
            : "The engine reads it from the project's main as it starts and again as main moves, and runs with the last it could use"
        }
      >
        Changed in {declarationFile} only
      </h4>
      {d.kind === 'read' ? (
        d.tables.map((t) => <FileTable key={t.name} table={t} />)
      ) : d.kind === 'held' ? (
        <p className="failed">Held, its works paused until the engine starts with its declaration mended: {d.why}</p>
      ) : (
        <p className="muted">
          Not read: the engine reads a project's declaration as it starts, and the file did not name this project then.
        </p>
      )}
    </section>
  );
}
