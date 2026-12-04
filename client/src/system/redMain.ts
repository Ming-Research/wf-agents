// How a project's red main stands, in words, for the System view's part of what holds now. The owner needs it to know
// that the project's works wait on a test that fails on main's head, which no change of theirs fixes. The engine works
// the fact out from the checks it ran on main's head (`crates/driver`, module `red_main`), so the view works out none of
// its own, and shows a project whose main is not known to be red no row. A nightly workflow of the project that failed
// on main, and one the engine cannot say as it is (`crates/driver`, module `nightly`), are said here in the same way.

import { clock } from '../works/words';
import type { NightlyRed, NightlyUnknown, RedMain } from './api';

/// How many of the tests and checks that fail a row names; the rest are counted.
const TESTS = 5;

/// The tests and checks that fail on main's head, since when, and how many works wait for it to pass.
export function redMainWords(red: RedMain): string {
  // default: the engine leaves `checks` out of a project whose checks did not fail.
  const failing = [...red.tests, ...(red.checks ?? [])];
  const named = failing.slice(0, TESTS).map((thing) => thing.name);
  const more = failing.length > TESTS ? ` and ${failing.length - TESTS} more` : '';
  const heads = [...new Set(failing.map((thing) => thing.head.slice(0, 12)))].join(', ');
  const waiting =
    red.waiting.length === 0
      ? 'no work waits for it'
      : `${red.waiting.length} ${red.waiting.length === 1 ? 'work waits' : 'works wait'} for it to pass`;
  return `${named.join(', ')}${more} ${failing.length === 1 ? 'fails' : 'fail'} on its head ${heads}, since ${clock(red.since)}; ${waiting}`;
}

/// The first few of these names, and how many more there are: those the list leaves out, and the ones it holds past what
/// a row names.
function counted(names: string[], leftOut = 0): string {
  const more = Math.max(0, names.length - TESTS) + leftOut;
  const shown = names.slice(0, TESTS).join(', ');
  return more > 0 ? `${shown} and ${more} more` : shown;
}

/// A nightly workflow that failed on main, since when main has been red: the commit its run was on and when it ended, the
/// jobs and the tests that failed, the first few by name and the rest counted; where the jobs or the results of its tests
/// could not be read, that, with why, and no test or job is said to have failed.
export function nightlyRedWords(red: NightlyRed, since: number): string {
  const parts = [`failed on commit ${red.commit.slice(0, 12)}, in the run that ended ${clock(red.ended)}`];
  if (red.jobsUnreadable !== undefined) {
    parts.push(`its jobs could not be read: ${red.jobsUnreadable}`);
  } else if (red.jobs.length > 0) {
    parts.push(`failed jobs: ${counted(red.jobs.map((job) => job.name))}`);
  }
  if (red.testsUnreadable !== undefined) {
    parts.push(`the results of its tests could not be read: ${red.testsUnreadable}`);
  } else {
    // default: the engine leaves `more` out where no failed test was left out of what it names, which is none.
    const more = red.more ?? 0;
    if (red.failed.length > 0 || more > 0) {
      parts.push(`failed tests: ${counted(red.failed.map((test) => test.name), more)}`);
    }
    if (red.unbuilt.length > 0) {
      parts.push(`units not built: ${counted(red.unbuilt.map((unit) => unit.unit))}`);
    }
  }
  parts.push(`red since ${clock(since)}`);
  return parts.join('; ');
}

/// The nightly workflows that failed on main, of every project in the order given, each with the project it is of and
/// since when that project's main has been red.
export function nightlyReds(reds: RedMain[]): { project: string; since: number; nightly: NightlyRed }[] {
  return reds.flatMap((red) =>
    // default: the engine leaves `nightly` out of a project whose nightly workflows did not fail.
    (red.nightly ?? []).map((nightly) => ({ project: red.project, since: red.since, nightly })),
  );
}

/// What the engine cannot say of a nightly workflow, and since when: that it has not run on main as it usually does, with
/// why and when it last ran; that it ran once and how often it runs is not known; or that GitHub could not be read for it,
/// with why, and whether the engine tries again by itself.
export function nightlyUnknownWords(unknown: NightlyUnknown): string {
  const since = `since ${clock(unknown.since)}`;
  const { reason } = unknown;
  switch (reason.kind) {
    case 'notRun': {
      const last = reason.last === undefined ? '' : `; its latest run began ${clock(reason.last)}`;
      return `has not run on main as it usually does, ${since}: ${reason.why}${last}`;
    }
    case 'cadenceUnknown':
      return `has run once, so how often it runs is not known, ${since}`;
    case 'unreadable':
      return reason.held
        ? `could not be read, ${since}; the engine reads it again: ${reason.why}`
        : `was refused by GitHub, ${since}, which waiting does not mend: ${reason.why}`;
  }
}

/// The tone of what the engine cannot say of a nightly workflow: red for what GitHub refused, which waiting does not mend,
/// orange for the rest, which the owner is to look at.
export function nightlyUnknownTone(unknown: NightlyUnknown): 'warn' | 'failed' {
  return unknown.reason.kind === 'unreadable' && !unknown.reason.held ? 'failed' : 'warn';
}
