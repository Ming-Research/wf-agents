// How a project's main stands where its head could not be read, in words, with a red main of the same project: the
// System view's part of what holds now says each project's main once, under one title. The owner needs it to know that
// what the engine takes for main's head is the last it read, so that the works are checked against a head that may
// have moved. The engine says which looks failed and why (`crates/driver`, `Driver::unreadable_main`), so the view works
// out none of its own, and a project whose head is read has no row from this.

import { headUnreadableWords } from '../works/words';
import type { RedMain, UnreadableMain } from './api';
import { redMainWords } from './redMain';

/// Since when the looks at main's head have failed, and why the latest did.
export function unreadableMainWords(unreadable: UnreadableMain): string {
  return headUnreadableWords(unreadable.since, unreadable.why);
}

/// What the System view says of each project's main, once for a project, in the order of the names: its red tests, checks
/// and workflows, and that its head could not be read, where it is either. A project red on a nightly workflow alone, with
/// no test, check or workflow failing on its head, has none here: that is said apart ([`nightlyReds`](./redMain.ts)).
export function mainEntries(red: RedMain[], unreadable: UnreadableMain[]): { project: string; said: string }[] {
  const tested = red.filter(
    // default: the engine leaves `checks` and `workflows` out of a project none of whose checks or workflows failed.
    (r) => r.tests.length > 0 || (r.checks ?? []).length > 0 || (r.workflows ?? []).length > 0,
  );
  const projects = [...new Set([...tested.map((r) => r.project), ...unreadable.map((u) => u.project)])].sort();
  return projects.map((project) => ({
    project,
    said: [
      ...tested.filter((r) => r.project === project).map(redMainWords),
      ...unreadable.filter((u) => u.project === project).map(unreadableMainWords),
    ].join('; '),
  }));
}
