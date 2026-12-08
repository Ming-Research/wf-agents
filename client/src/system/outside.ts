// What the System view says of the commits of main that did not come in through the flow, of the merges main does not
// hold and of the commits main holds that are not by the installation's identity: the three numbers over every project
// the engine can say it of, the lists they unfold into, and, for each project it cannot say it of, why. The engine
// works all of it out (`crates/web`, module `outside`); the view only puts it in words and sums it.

import { OUTSIDE_WORDS } from '../works/words';
import type { Cannot, NotByCommit, OutsideCommit, OutsideMain, UnreachableMerge } from './api';

/// How many commits and merges there are over the projects the engine can say them of, and the projects it cannot.
export function outsideTotals(mains: OutsideMain[]): {
  commits: number;
  merges: number;
  notBy: number;
  cannot: OutsideMain[];
} {
  return {
    commits: mains.reduce((n, main) => n + main.commits.length, 0),
    merges: mains.reduce((n, main) => n + main.unreachable.length, 0),
    // default: an engine that does not say has no commit to count.
    notBy: mains.reduce((n, main) => n + (main.notBy ?? []).length, 0),
    cannot: mains.filter((main) => main.cannot !== undefined),
  };
}

/// Why the engine cannot say it of a project, in words.
export function cannotWords(cannot: Cannot): string {
  return cannot.kind === 'unreadable'
    ? OUTSIDE_WORDS.cannotUnreadable(cannot.since, cannot.why)
    : OUTSIDE_WORDS.cannotWithout;
}

/// The works of a project the engine merged and kept no pull request for, and what that does to the count, in words;
/// none where there are none.
export function untoldWords(main: OutsideMain): string | null {
  if (main.untold.length === 0) return null;
  return OUTSIDE_WORDS.untold(main.untold.length, main.since);
}

/// The pull requests a commit came in by, in words: none where it came in by none.
export function pullsWords(commit: OutsideCommit): string {
  return OUTSIDE_WORDS.pulls(commit.pulls);
}

/// Who recorded a merge main does not hold, in words.
export function byWords(merge: UnreachableMerge): string {
  return merge.by === 'engine' ? OUTSIDE_WORDS.engineMerged : OUTSIDE_WORDS.endedOutside;
}

/// Every commit over the projects, the latest first, each with its project.
export function commitRows(mains: OutsideMain[]): { project: string; commit: OutsideCommit }[] {
  return mains
    .flatMap((main) => main.commits.map((commit) => ({ project: main.project, commit })))
    .sort((a, b) => b.commit.time - a.commit.time || a.commit.sha.localeCompare(b.commit.sha));
}

/// Every merge main does not hold over the projects, the latest first, each with its project.
export function mergeRows(mains: OutsideMain[]): { project: string; merge: UnreachableMerge }[] {
  return mains
    .flatMap((main) => main.unreachable.map((merge) => ({ project: main.project, merge })))
    .sort((a, b) => b.merge.at - a.merge.at || a.merge.work - b.merge.work);
}

/// Every commit not by the installation's identity over the projects, the latest first, each with its project.
export function notByRows(mains: OutsideMain[]): { project: string; commit: NotByCommit }[] {
  return mains
    // default: an engine that does not say has no commit to list.
    .flatMap((main) => (main.notBy ?? []).map((commit) => ({ project: main.project, commit })))
    .sort((a, b) => b.commit.time - a.commit.time || a.commit.sha.localeCompare(b.commit.sha));
}
