import { describe, expect, it } from 'vitest';

import type { Outage, Waited } from '../works-api';
import { haltWords, failureWords, outageWords, waitedWords } from './words';

const outage = (o: Partial<Outage>): Outage => ({
  service: 'agents',
  failure: 'usageLimit',
  why: "You've hit your limit",
  work: 3,
  run: 2,
  round: 1,
  since: 0,
  checked: null,
  until: { kind: 'checked', at: 0 },
  holds: true,
  mayMove: false,
  unchecked: false,
  ...o,
});

describe('the words of a round that failed and of the waits that follow', () => {
  it('names each kind of cause', () => {
    expect(failureWords('usageLimit')).toBe("the account's usage limit was reached");
    expect(failureWords('passing')).toBe('in passing');
  });

  it("says the engine's wait as a call, with how many failed in a row", () => {
    expect(haltWords({ kind: 'wait', until: 0, failed: 3, obstacle: null, why: null })).toMatch(
      /^the engine's wait until .*\(3 in a row\)$/,
    );
  });

  it("says the engine's wait before a round the host kept from running, with what kept it", () => {
    expect(haltWords({ kind: 'wait', until: 0, failed: 2, obstacle: 'limit', why: null })).toMatch(
      /^the engine's wait until .*, before the round the host kept from running is tried again: GitHub's limit on its requests \(2 in a row\)$/,
    );
    expect(haltWords({ kind: 'wait', until: 0, failed: 1, obstacle: 'noRunner', why: 'No toolchain.' })).toContain(
      'no machine took the run (1 in a row): No toolchain.',
    );
    expect(failureWords('held')).toBe('the host only kept it from running for now');
  });

  it('says a wait every work shares: what is down since when, what a check found, and what it holds', () => {
    const words = outageWords(outage({}));
    expect(words).toMatch(
      /^The account's usage limit was reached since [^.]*\. No agent's round begins until the limit resets\.$/,
    );
    expect(words).not.toContain('W3');
    expect(words).not.toContain("You've hit your limit");
    // What the owner does where the command line cannot run is the engine's to say, on the wait's card, once.
    expect(outageWords(outage({ failure: 'cannotRun' }))).not.toContain('install');
    // What the latest check found down is what is said down, with what it found, a sentence of its own.
    const found = 'It is not signed in, as `claude auth status` says.';
    const checked = outage({
      failure: 'unavailable',
      checked: { at: 0, taken: 2, found: { kind: 'down', failure: 'cannotRun', why: found } },
    });
    expect(outageWords(checked)).toMatch(/^The agents' command line cannot run since /);
    // The check's day is not said where it is the day the wait began.
    expect(outageWords(checked)).toMatch(/since \d\d-\d\d \d\d:\d\d\. At \d\d:\d\d the check found: /);
    expect(outageWords(checked)).toContain(` the check found: ${found} No agent's round begins until it runs again.`);
    // A check on another day says it.
    const later = outage({
      failure: 'cannotRun',
      checked: { at: 3 * 24 * 3600 * 1000, taken: 2, found: { kind: 'down', failure: 'cannotRun', why: found } },
    });
    expect(outageWords(later)).toMatch(/\. At \d\d-\d\d \d\d:\d\d the check found: /);
    const well = outage({
      holds: false,
      until: { kind: 'well', at: 0 },
      checked: { at: 0, taken: 1, found: { kind: 'well' } },
    });
    // It holds no work, so nothing is said: the owner has nothing to know or do.
    expect(outageWords(well)).toBeNull();
    // Each kind of cause says what it holds until in words that fit it.
    const held = (failure: Outage['failure']) => outageWords(outage({ failure }));
    expect(held('offline')).toMatch(/\. No agent's round begins until the service is reached again\.$/);
    expect(held('unavailable')).toMatch(/\. No agent's round begins until the service answers again\.$/);
    expect(held('other')).toMatch(/\. No agent's round begins until the cause is gone\.$/);
    // A usage limit ends as well where the engine may move to another account, and says so only then.
    expect(held('usageLimit')).toMatch(/\. No agent's round begins until the limit resets\.$/);
    expect(outageWords(outage({ mayMove: true }))).toMatch(
      /\. No agent's round begins until the limit resets or the engine moves to another account\.$/,
    );
    expect(outageWords(outage({ failure: 'offline', mayMove: true }))).toMatch(
      /\. No agent's round begins until the service is reached again\.$/,
    );
    const host = outage({ service: 'host', failure: 'offline', until: { kind: 'looked', at: 0 } });
    expect(outageWords(host)).toMatch(/No act of the engine's begins until it is reached again\.$/);
  });

  it("says that the account now in use is checked first where the limit that holds the rounds is the account's before", () => {
    const words = outageWords(outage({ unchecked: true, mayMove: true }));
    expect(words).toMatch(
      /^The account's usage limit was reached since [^.]*, under the account before the one now in use\. The engine checks the account now in use at once, and every work goes on once it is well\.$/,
    );
    // It does not say the limit must reset, which is of the account left.
    expect(words).not.toContain('resets');
  });

  it('says which round goes first once the outside is well again, and that the rest wait for it', () => {
    const first = outage({
      failure: 'offline',
      until: { kind: 'well', at: 0 },
      checked: { at: 0, taken: 1, found: { kind: 'well' } },
      first: 5,
    });
    expect(outageWords(first)).toMatch(
      /^The network cannot be reached since [^.]*\. It is well again: W5's round goes first, and the rest begin once it comes back\.$/,
    );
    const act = outage({ service: 'host', failure: 'offline', until: { kind: 'looked', at: 0 }, first: 2 });
    expect(outageWords(act)).toMatch(/W2's act goes first, and the rest begin once it comes back\.$/);
    // Each work the wait holds meanwhile says it waits for that one, not for the cause the check found gone.
    expect(waitedWords({ kind: 'agents', outage: first })).toBe("W5's round to come back: it is well again, and that round goes first");
    expect(waitedWords({ kind: 'agents', outage: act })).toBe("W2's act to come back: it is well again, and that act goes first");
  });

  it('says the wait every work shares as what the agents\' rounds wait for', () => {
    const agents = (failure: Outage['failure']): Waited => ({ kind: 'agents', outage: outage({ failure }) });
    expect(waitedWords(agents('offline'))).toBe("the agents' rounds to begin again, as the network cannot be reached");
  });
  // A usage limit says whose it is, in which windows the service refuses calls where the engine read them, and when it
  // resets; a work waiting for an account's own limit says that only the works pinned to it wait. A limit that names no
  // account is said as before. Fails where the account, the windows, the reset or the pin is left out.
  it("says whose usage limit a wait is, its windows and its reset, and that an account's own wait holds the pinned works alone", () => {
    const limit = outage({ account: 'mbbill-codex', windows: ['seven_day'], resets: 1_797_000_000_000, own: true });
    expect(outageWords(limit)).toMatch(
      /^The usage limit of account mbbill-codex \(seven_day\) was reached since [^.]*\. It resets at [^.]*\. No agent's round begins until the limit resets\.$/,
    );
    expect(waitedWords({ kind: 'agents', outage: limit })).toMatch(
      /^the agents' rounds to begin again, as the usage limit of account mbbill-codex \(seven_day\) was reached, resetting at [^;]*; only the works pinned to it wait$/,
    );
    const shared = outage({ account: 'mbbill', resets: null });
    expect(waitedWords({ kind: 'agents', outage: shared })).toBe(
      "the agents' rounds to begin again, as the usage limit of account mbbill was reached",
    );
    expect(waitedWords({ kind: 'agents', outage: outage({}) })).toBe(
      "the agents' rounds to begin again, as the account's usage limit was reached",
    );
    expect(waitedWords({ kind: 'providerLimit', account: 'a', since: 0, until: null, windows: ['five_hour'] })).toBe(
      "a's provider to lift its usage limit (five_hour)",
    );
  });

  // A cause outside every work holds the rounds of every work, an account's own wait included, so an own wait whose
  // cause is no usage limit, or whose round's usage limit a later check found to be such a cause, does not say that only
  // the pinned works wait. Fails where the pin is said of the network being down.
  it("does not say that an account's own wait holds the pinned works alone where its cause is no usage limit", () => {
    const offline = outage({ failure: 'offline', account: 'mbbill-codex', own: true });
    expect(waitedWords({ kind: 'agents', outage: offline })).toBe(
      "the agents' rounds to begin again, as the network cannot be reached",
    );
    const overtaken = outage({
      account: 'mbbill-codex',
      own: true,
      checked: { at: 1, taken: 2, found: { kind: 'down', failure: 'offline', why: 'no network' } },
    });
    expect(waitedWords({ kind: 'agents', outage: overtaken })).toBe(
      "the agents' rounds to begin again, as the network cannot be reached",
    );
  });
});
