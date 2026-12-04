// What the System view says of the commits of main that did not come in through the flow, of the merges main does not
// hold and of the commits main holds that are not by the installation's identity: the three numbers over every project
// the engine can say it of, the lists they unfold into, and, for each project it cannot say it of, why. The engine
// works all of it out (`crates/web`, module `outside`); the view only puts it in words and sums it.

import { clock } from '../works/words';
import type { Cannot, NotByCommit, OutsideCommit, OutsideMain, UnreachableMerge } from './api';

export const OUTSIDE_WORDS = {
  commits: 'Commits outside the flow',
  merges: 'Merges not on main',
  commitsTitle:
    "The commits of main in the span that came in by no pull request of a work the engine merged: merged by hand, pushed to main, or the pull request of a work whose item was ended as merged outside the engine. Counted from the project's first work, or from the latest merge of a work the engine kept no pull request for.",
  mergesTitle:
    'The works recorded as merged in the span, by the engine or by their item being ended as merged outside it, whose pull request is the pull request of no commit of main.',
  notBy: 'Commits not by the identity',
  notByTitle:
    "The commits of main in the span, brought in by any parent, whose author or committer is not the installation's identity, which every commit of the works is by: made by GitHub's own merge, on GitHub's site, or by a push from elsewhere. Each is timed by when it came into main, however long before it was made, and counted from the same time as the commits outside the flow.",
  cannotTitle: 'The projects the engine cannot say it of are named below.',
} as const;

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
    ? `the commits of its main have not been read since ${clock(cannot.since)}: ${cannot.why}`
    : 'its host has no pull requests, so the engine cannot say which commits of its main came in through the flow';
}

/// The works of a project the engine merged and kept no pull request for, and what that does to the count, in words;
/// none where there are none.
export function untoldWords(main: OutsideMain): string | null {
  if (main.untold.length === 0) return null;
  const n = main.untold.length;
  const from = main.since === undefined ? 'no time' : clock(main.since);
  return `${n} ${n === 1 ? 'work' : 'works'} the engine merged ${n === 1 ? 'has' : 'have'} no pull request kept, so commits are counted from ${from}`;
}

/// The pull requests a commit came in by, in words: none where it came in by none.
export function pullsWords(commit: OutsideCommit): string {
  if (commit.pulls.length === 0) return 'none';
  return commit.pulls.map((pull) => `pull request ${pull}`).join(', ');
}

/// Who recorded a merge main does not hold, in words.
export function byWords(merge: UnreachableMerge): string {
  return merge.by === 'engine' ? 'the engine merged it' : 'its item was ended as merged outside the engine';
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
