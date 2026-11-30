// How a project's main stands where its head could not be read, in words, with a red main of the same project: the
// System view's part of what holds now says each project's main once, under one title. The owner needs it to know that
// what the engine takes for main's head is the last it read, so that the works are checked against a head that may
// have moved. The engine says which looks failed and why (`crates/driver`, `Driver::unread_main`), so the view works
// out none of its own, and a project whose head is read has no row from this.

import { clock } from '../works/words';
import type { RedMain, UnreadMain } from './api';
import { redMainWords } from './redMain';

/// Since when the looks at main's head have failed, and why the latest did.
export function unreadMainWords(unread: UnreadMain): string {
  return `the head has not been read since ${clock(unread.since)}: ${unread.why}`;
}

/// What the System view says of each project's main, once for a project, in the order of the names: its red tests, and
/// that its head could not be read, where it is either.
export function mainEntries(red: RedMain[], unread: UnreadMain[]): { project: string; said: string }[] {
  const projects = [...new Set([...red.map((r) => r.project), ...unread.map((u) => u.project)])].sort();
  return projects.map((project) => ({
    project,
    said: [
      ...red.filter((r) => r.project === project).map(redMainWords),
      ...unread.filter((u) => u.project === project).map(unreadMainWords),
    ].join('; '),
  }));
}
