// How a project's red main stands, in words, for the System view's part of what holds now. The owner needs it to know
// that the project's works wait on a test, a check or a full workflow that fails on main's head, which no change of
// theirs fixes. The engine works
// the fact out from the checks it ran on main's head (`crates/driver`, module `red_main`), so the view works out none of
// its own, and shows a project whose main is not known to be red no row. A nightly workflow of the project that failed
// on main, and one the engine cannot say as it is (`crates/driver`, module `nightly`), are said here in the same way.

import { NIGHTLY_WORDS, type RedNamed, redMainSaidWords, redSlowTestWords } from '../works/words';
import type { NightlyRed, NightlyUnknown, RedMain } from './api';

/// How many of the tests, checks and workflows that fail a row names, and how many of the tests that took too long; the
/// rest are counted.
const TESTS = 5;

/// These, as a row names them: the first few by name, the rest counted, and the heads they were red on.
function namedOf(red: { name: string; head: string }[]): RedNamed {
  return {
    named: red.slice(0, TESTS).map((thing) => thing.name),
    more: Math.max(0, red.length - TESTS),
    count: red.length,
    heads: [...new Set(red.map((thing) => thing.head.slice(0, 12)))],
  };
}

/// The tests, checks and workflows that fail on main's head; the tests that passed there and took longer than the
/// project's limit for one test, with what each took; since when, and how many works wait for it to pass.
export function redMainWords(red: RedMain): string {
  // default: the engine leaves `checks` and `workflows` out of a project none of whose checks or workflows failed.
  const failing = [...red.tests.filter((test) => test.overLimit === undefined), ...(red.checks ?? []), ...(red.workflows ?? [])];
  const slow = red.tests.flatMap((test) =>
    test.overLimit === undefined ? [] : [{ name: redSlowTestWords(test.name, test.overLimit.millis), head: test.head }],
  );
  return redMainSaidWords({
    failed: namedOf(failing),
    slow: namedOf(slow),
    limitMs: red.tests.find((test) => test.overLimit?.limit !== undefined)?.overLimit?.limit,
    since: red.since,
    waiting: red.waiting.length,
  });
}

/// The first few of these names, and how many more there are: those the list leaves out, and the ones it holds past what
/// a row names.
function counted(names: string[], leftOut = 0): string {
  const more = Math.max(0, names.length - TESTS) + leftOut;
  return NIGHTLY_WORDS.counted(names.slice(0, TESTS).join(', '), more);
}

/// A nightly workflow that failed on main, since when main has been red: the commit its run was on and when it ended, the
/// jobs and the tests that failed, the first few by name and the rest counted; where the jobs or the results of its tests
/// could not be read, that, with why, and no test or job is said to have failed.
export function nightlyRedWords(red: NightlyRed, since: number): string {
  const parts = [NIGHTLY_WORDS.failedOn(red.commit.slice(0, 12), red.ended)];
  if (red.jobsUnreadable !== undefined) {
    parts.push(NIGHTLY_WORDS.jobsUnreadable(red.jobsUnreadable));
  } else if (red.jobs.length > 0) {
    parts.push(NIGHTLY_WORDS.failedJobs(counted(red.jobs.map((job) => job.name))));
  }
  if (red.testsUnreadable !== undefined) {
    parts.push(NIGHTLY_WORDS.testsUnreadable(red.testsUnreadable));
  } else {
    // default: the engine leaves `more` out where no failed test was left out of what it names, which is none.
    const more = red.more ?? 0;
    if (red.failed.length > 0 || more > 0) {
      parts.push(NIGHTLY_WORDS.failedTests(counted(red.failed.map((test) => test.name), more)));
    }
    if (red.unbuilt.length > 0) {
      parts.push(NIGHTLY_WORDS.unbuilt(counted(red.unbuilt.map((unit) => unit.unit))));
    }
  }
  parts.push(NIGHTLY_WORDS.redSince(since));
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
  const { reason } = unknown;
  switch (reason.kind) {
    case 'notRun':
      return NIGHTLY_WORDS.notRun(unknown.since, reason.why, reason.last);
    case 'cadenceUnknown':
      return NIGHTLY_WORDS.cadenceUnknown(unknown.since);
    case 'unreadable':
      return reason.held
        ? NIGHTLY_WORDS.held(unknown.since, reason.why)
        : NIGHTLY_WORDS.refused(unknown.since, reason.why);
  }
}

/// The tone of what the engine cannot say of a nightly workflow: red for what GitHub refused, which waiting does not mend,
/// orange for the rest, which the owner is to look at.
export function nightlyUnknownTone(unknown: NightlyUnknown): 'warn' | 'failed' {
  return unknown.reason.kind === 'unreadable' && !unknown.reason.held ? 'failed' : 'warn';
}
