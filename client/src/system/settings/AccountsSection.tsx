// The Accounts section of the Settings view: the accounts the agents run under, as the engine holds them, which the owner
// adds, takes and removes here. They are the engine's own state, which takes a change at once: no change of an account is
// saved with the page.

import { useCallback, useEffect, useState } from 'react';

import { Button, Coded, Switch } from '../../parts';
import { useChanges, useReading } from '../../works/source';
import { useNow } from '../../works/marks';
import { clock, duration, fullTime, SETTINGS_ACCOUNT_WORDS } from '../../works/words';
import {
  type AccountAsked,
  type AccountDone,
  type AccountMove,
  type AccountsPage,
  type AccountUsage,
  useSystemSource,
} from '../api';
import { ViewTable } from '../parts';
import { message } from './model';

/// A name the owner gives an account: small letters, digits and dashes, beginning with a letter or a digit.
const NAME = /^[a-z0-9][a-z0-9-]*$/;

const ACCOUNT_DRAFT = 'settings-account-draft';

function keptName(): string {
  try {
    // default: no name kept is the empty name.
    return localStorage.getItem(ACCOUNT_DRAFT) ?? '';
  } catch { // default: a name kept that cannot be read is the empty name
    return '';
  }
}

const DAY = 24 * 60 * 60 * 1000;

/// From how long before its token ends a row says so.
const ENDING = 30 * DAY;

/// What the form says of signing in an account of a login: the command, with the name typed where the program's own
/// command takes one (a placeholder until the name is one), each command between backticks to copy.
function loginSaying(command: string, typed: string): string {
  const named = NAME.test(typed) ? typed : '<name>';
  return `To add an account signed in as you sign in to the program, run \`${command.replaceAll('{name}', named)}\` in a terminal, sign in there, then add it by the same name.`;
}

/// The words the row of an account of a login says of what it costs and how it stays signed in, on pointing.
const LOGIN_WORDS =
  "A login: the program keeps its own sign-in, which it renews itself. What its calls cost is counted at API prices, as for a token, not at what the subscription takes.";

/// When a usage limit resets, from now: how long until it does and the time it does, `resets in 2d 5h (11-22 16:00)`,
/// since the owner chooses the account by how soon its limit frees it; once the time has passed, the time it reset.
function resetsWords(resets: number, now: number): string {
  return resets > now ? `resets in ${duration(resets - now)} (${clock(resets)})` : `reset ${clock(resets)}`;
}

/// What the last act on an account came to, in words: done, or not, as when the engine refused it, in its words.
type AccountSaid = { ok: boolean; words: string } | null;

/// The accounts the agents run under, as the engine holds them, of every program: each by its name, with the program it
/// was added for where there is more than one, and its usage, which the owner chooses the account by ([`UsageCell`]),
/// counted down to its resets as the view stays open; the one in use marked, each other with Use, which takes it at once
/// and so changes the program the rounds run with to the account's, and Remove, asked once beside it. An account is added
/// for the program the owner picks (the choice stands where more than one program may have accounts, and starts at the
/// program of the account in use),
/// by its name and its token, which the engine checks with that program before it keeps it; how to get a token is said
/// under the form in the words of the picked program, each command in them to copy. Where the picked program has
/// accounts that are a login (the program keeps its own sign-in in a directory of the account's own), the form also says
/// the command that signs it in under the name typed, and adds the account once it is signed in. The name box keeps
/// what was typed through a reload; the token box keeps nothing. With no account in use, one line says that no agent's round runs until one is. As the view opens, the
/// engine looks under the accounts it has not heard of lately, and the view reads the accounts again each time the
/// engine says they changed.
export function Accounts() {
  const source = useSystemSource();
  const load = useCallback(() => source.loadAccounts(), [source]);
  const { value: page, failed, read } = useReading(load);
  // A look spends a short request under each account not heard of lately; reading the accounts spends nothing. A
  // refused look is said, so that usage not looked at is not taken for the latest.
  const [lookRefused, setLookRefused] = useState<string | null>(null);
  useEffect(() => {
    // default: a refused look is said by `setLookRefused`.
    source.look().then(
      () => setLookRefused(null),
      (e: unknown) => setLookRefused(message(e)),
    );
  }, [source]);
  useChanges((changed) => {
    if (changed.accounts) read();
  }, read);
  // The account whose removal is asked, and what is on its way: an act on an account, by its name.
  const [asking, setAsking] = useState<string | null>(null);
  const [busy, setBusy] = useState<AccountAsked | null>(null);
  const [said, setSaid] = useState<AccountSaid>(null);
  const [name, setName] = useState(keptName);
  // The token is held while the page is open, and written nowhere.
  const [token, setToken] = useState('');
  // The program the account to add is for, where the owner picked one; else the program of the account in use.
  const [picked, setPicked] = useState<string | null>(null);
  // The engine's time as it answered, carried on by the browser's clock, so that how long until a limit resets counts
  // down while the view is open.
  const ticking = useNow(page !== null);
  const [answered, setAnswered] = useState({ page, at: Date.now() });
  if (answered.page !== page) setAnswered({ page, at: Date.now() });
  if (page === null) {
    return failed ? (
      <p className="failed">The accounts could not be read: {failed}</p>
    ) : (
      <p className="muted">Reading the accounts</p>
    );
  }
  const now = page.now + Math.max(0, ticking - answered.at);
  const typed = name.trim();
  const named = page.accounts.some((a) => a.name === typed);
  const typeName = (v: string) => {
    setName(v);
    try {
      if (v === '') localStorage.removeItem(ACCOUNT_DRAFT);
      else localStorage.setItem(ACCOUNT_DRAFT, v);
    } catch { // default: a browser that refuses the name keeps it for this page only
      // Kept for this page only.
    }
  };
  const ask = (asked: AccountAsked, done: (answer: AccountDone) => { ok: boolean; words: string }) => {
    if (busy !== null) return;
    setBusy(asked);
    setSaid(null);
    source
      .account(asked)
      // default: a refused act is said as `Refused: ..`.
      .then(
        (answer) => {
          setSaid(done(answer));
          if (asked.kind === 'add' || asked.kind === 'addLogin') {
            setToken('');
            typeName('');
          }
        },
        (e: unknown) => setSaid({ ok: false, words: `Refused: ${message(e)}` }),
      )
      .finally(() => {
        setBusy(null);
        setAsking(null);
        read();
      });
  };
  const programs = page.programs;
  // default: with no account in use no program is the one the rounds run with.
  const inUseProgram = page.accounts.find((a) => a.name === page.inUse)?.program;
  const program =
    // default: where the owner picked none, or the one picked is no longer offered, the account is added for the program
    // of the account in use, else the first offered.
    programs.find((p) => p.name === picked) ?? programs.find((p) => p.name === inUseProgram) ?? programs[0];
  // Where no program is offered nothing can be added: the form says so and its buttons are off, and this refuses the act.
  const add = () => {
    if (program === undefined) return;
    ask({ kind: 'add', program: program.name, name: typed, token: token.trim() }, (answer) => {
      if (!answer.atLimit) return { ok: true, words: `Added ${typed}.` };
      const now = page.now + Date.now() - answered.at;
      const resets = answer.resets === null ? '' : `, which ${resetsWords(answer.resets, now)}`;
      return { ok: true, words: `Added ${typed}: its token is at its usage limit${resets}.` };
    });
  };
  const addLogin = () => {
    if (program === undefined) return;
    ask({ kind: 'addLogin', program: program.name, name: typed }, (answer) => {
      if (!answer.atLimit) return { ok: true, words: `Added ${typed}.` };
      const now = page.now + Date.now() - answered.at;
      const resets = answer.resets === null ? '' : `, which ${resetsWords(answer.resets, now)}`;
      return { ok: true, words: `Added ${typed}: its login is at its usage limit${resets}.` };
    });
  };
  // default: with no program offered the choice shows none picked, as an empty box does.
  const picking = program?.name ?? '';
  const nameWhy =
    page.closed !== null
      ? page.closed
      : program === undefined
        ? SETTINGS_ACCOUNT_WORDS.noProgram
        : !NAME.test(typed)
        ? 'A name is small letters, digits and dashes, beginning with a letter or a digit'
        : named
          ? `An account named ${typed} is added already`
          : undefined;
  const why =
    // default: a name with no fault is no reason to refuse; the token's own checks come next.
    nameWhy ??
    (token.trim() === ''
      ? "Paste the account's token"
      : busy !== null
        ? 'An act on an account is on its way'
        : undefined);
  // default: a name with no fault is no reason to refuse; a login has no token to paste, so only an act on its way
  // holds it.
  const loginWhy = nameWhy ?? (busy !== null ? 'An act on an account is on its way' : undefined);
  const moving = page.movingOn;
  const setMoving = (on: boolean) =>
    ask({ kind: 'setMovingOn', on }, () => ({
      ok: true,
      words: on
        ? 'The engine moves to another account at a usage limit.'
        : 'The engine no longer moves to another account at a usage limit.',
    }));
  return (
    <>
      <div className="account-moving">
        <span className="muted">Move on at the limit</span>
        <Switch<'on' | 'off'>
          label="Move on at the limit"
          value={moving ? 'on' : 'off'}
          onChange={(v) => {
            if (busy === null && (v === 'on') !== moving) setMoving(v === 'on');
          }}
          choices={[
            {
              value: 'on',
              name: 'On',
              title:
                'When the account in use is at its usage limit, the engine checks the other accounts, takes the first ' +
                'that is well, and the agents go on under it, spending its usage and writing each session to its cache.',
            },
            {
              value: 'off',
              name: 'Off',
              title: 'The agents wait for the limit to reset, unless you take another account.',
            },
          ]}
        />
      </div>
      {page.accounts.length > 0 && (
        <ViewTable heads={['Account', 'Usage', '']} label="The accounts">
          {page.accounts.map((a) => (
            <AccountRow
              key={a.name}
              account={a}
              page={page}
              now={now}
              asking={asking === a.name}
              busy={busy !== null}
              onUse={() =>
                ask({ kind: 'take', name: a.name }, () => ({ ok: true, words: `The agents run under ${a.name}.` }))
              }
              onAsk={(yes) => setAsking(yes ? a.name : null)}
              onRemove={() =>
                ask({ kind: 'remove', name: a.name }, (answer) =>
                  answer.notLetGo === null
                    ? { ok: true, words: `Removed ${a.name}.` }
                    : {
                        ok: false,
                        words:
                          `Removed ${a.name}, but ${a.login ? 'its sign-in is still in its login directory' : 'a token is still in the keychain'}, ` +
                          `and is let go of again at the next removal and as the engine starts: ${answer.notLetGo}`,
                      },
                )
              }
            />
          ))}
        </ViewTable>
      )}
      {page.moves.length > 0 && (
        <ViewTable heads={['Moved', 'From', 'To', 'Why']} label="The engine's moves">
          {page.moves.map((m) => (
            <MoveRow key={`${m.at}-${m.to}`} move={m} now={now} />
          ))}
        </ViewTable>
      )}
      {page.inUse === null && (
        <p className="warn-text small">No account is in use, and no agent's round runs until one is.</p>
      )}
      {lookRefused !== null && (
        <p className="failed small" role="alert">
          The usage was not looked at: {lookRefused}
        </p>
      )}
      <div className="account-add">
        {programs.length > 1 && (
          <>
            <label className="small muted" htmlFor="account-program">
              {SETTINGS_ACCOUNT_WORDS.programLabel}
            </label>
            <select
              id="account-program"
              className="select mono"
              title={SETTINGS_ACCOUNT_WORDS.programTitle}
              value={picking}
              onChange={(e) => setPicked(e.target.value)}
            >
              {programs.map((p) => (
                <option key={p.name} value={p.name}>
                  {p.name}
                </option>
              ))}
            </select>
          </>
        )}
        <label className="small muted" htmlFor="account-name">
          Name
        </label>
        <input id="account-name" className="field mono" value={name} onChange={(e) => typeName(e.target.value)} />
        <label className="small muted" htmlFor="account-token">
          Token
        </label>
        <input
          id="account-token"
          className="field mono"
          type="password"
          autoComplete="off"
          value={token}
          onChange={(e) => setToken(e.target.value)}
        />
        {/* default: `why` is the hint of a button: with none, the button says what it does. */}
        <Button disabled={why !== undefined} title={why ?? `Check the token and keep it for ${typed}`} onClick={add}>
          Add
        </Button>
      </div>
      {program !== undefined && (
        <p className="small">
          <Coded text={program.adding} />
        </p>
      )}
      {program !== undefined && program.login !== null && (
        <div className="account-add">
          <p className="small account-login">
            <Coded text={loginSaying(program.login, typed)} />
          </p>
          <Button
            disabled={loginWhy !== undefined}
            // default: `loginWhy` is the hint of a button: with none, the button says what it does.
            title={loginWhy ?? `Check the login signed in under ${typed} and add it`}
            onClick={addLogin}
          >
            Add login
          </Button>
        </div>
      )}
      {page.closed !== null && (
        <p className="failed small" role="alert">
          No account can be added or taken, and no agent runs: {page.closed}
        </p>
      )}
      {busy?.kind === 'add' && (
        <p className="muted small" role="status">
          Checking the token: this may take up to two minutes.
        </p>
      )}
      {busy?.kind === 'addLogin' && (
        <p className="muted small" role="status">
          Checking the login: this may take up to two minutes.
        </p>
      )}
      {said !== null && (
        <p className={said.ok ? 'said' : 'failed'} role={said.ok ? 'status' : 'alert'}>
          {said.words}
        </p>
      )}
    </>
  );
}

/// A move the engine made, one line: when, the account it left, the account it took, and why, the usage limit of the
/// account it left with when that resets where it was said, as a usage limit is said in the accounts' table.
function MoveRow({ move: m, now }: { move: AccountMove; now: number }) {
  const why = `reached its usage limit${m.leftResets === null ? '' : `, ${resetsWords(m.leftResets, now)}`}`;
  // default: a move with no account it left from is said in words, `no account`.
  const from = m.from ?? 'no account';
  return (
    <tr>
      <td title={fullTime(m.at)}>{clock(m.at)}</td>
      <td title={from}>
        <span className="mono">{from}</span>
      </td>
      <td title={m.to}>
        <span className="mono">{m.to}</span>
      </td>
      <td title={`${from} ${why}`}>{why}</td>
    </tr>
  );
}

/// An account's row: its name, with when it was added and until when its token lasts on pointing, and in the look of a
/// warning from a month before the token ends, that it does, of a token that ends; of an account of a login, that it is
/// one and what it costs on pointing, and, where its latest look failed because the program could not run under it, the
/// command that signs it in again; its usage;
/// and what may be done to it.
function AccountRow({ account: a, page, now, asking, busy, onUse, onAsk, onRemove }: {
  account: AccountsPage['accounts'][number];
  page: AccountsPage;
  now: number;
  asking: boolean;
  busy: boolean;
  onUse: () => void;
  onAsk: (yes: boolean) => void;
  onRemove: () => void;
}) {
  const left = a.lasts === null ? null : a.lasts - now;
  const ending = left !== null && left <= ENDING;
  // Signing in again is what mends a login that the program could not run under; a failed look of another kind (the
  // network down, the service busy) mends itself, and is said by the usage's own word.
  const facts = page.programs.find((p) => p.name === a.program);
  // default: an account of a program no longer offered has no facts, and nothing says its program reports no usage, so
  // its cell says the usage was not seen.
  const reported = facts?.usageReported ?? true;
  const signIn = a.login && facts !== undefined && facts.login !== null && a.usage.cannotRun ? facts.login : null;
  // The program is said where more than one may have accounts, so that a row is not marked in a page with no other; and
  // on a row of a program the settings give no table of, which is no longer offered.
  const marked = page.programs.length > 1 || facts === undefined;
  const busyWhy = busy ? 'An act on an account is on its way' : undefined;
  const cache = `${a.name}'s cache`;
  const use = `Run the agents under ${a.name} from now on: each line's next round writes its session to ${cache}`;
  return (
    <tr>
      <td
        title={
          (marked ? `${SETTINGS_ACCOUNT_WORDS.rowProgram(a.program)} ` : '') +
          (a.login
            ? `Added ${fullTime(a.added)}. ${LOGIN_WORDS}`
            : a.lasts === null
              ? `Added ${fullTime(a.added)}.`
              : `Added ${fullTime(a.added)}; its token lasts until ${fullTime(a.lasts)}.`)
        }
      >
        <span className="mono">{a.name}</span>
        {marked && (
          <span
            className="muted"
            title={facts === undefined ? SETTINGS_ACCOUNT_WORDS.noTable(a.program) : SETTINGS_ACCOUNT_WORDS.rowProgram(a.program)}
          >
            {' '}
            · {a.program}
          </span>
        )}
        {a.login && <span className="muted"> · login</span>}
        {ending && left !== null && (
          <span className="warn-text">{left > 0 ? ` · its token ends in ${duration(left)}` : ' · its token ended'}</span>
        )}
        {signIn !== null && (
          <div className="small">
            Sign it in again: <Coded text={`\`${signIn.replaceAll('{name}', a.name)}\``} />
          </div>
        )}
      </td>
      <UsageCell usage={a.usage} limit={a.limit} now={now} reported={reported} />
      <td>
        {page.inUse === a.name ? (
          <span className="tag account-in-use">in use</span>
        ) : asking ? (
          <span className="ask-line">
            Remove {a.name} and {a.login ? 'its sign-in' : 'its token'}?{' '}
            <Button
              disabled={busy}
              title={
                // default: `busyWhy` is the hint of a button: with none, the button says what it does.
                busyWhy ??
                (a.login
                  ? `Remove ${a.name} and delete its login directory, which keeps the sign-in; its sessions stay`
                  : `Remove ${a.name} and delete its token from the keychain`)
              }
              onClick={onRemove}
            >
              Remove it
            </Button>{' '}
            <Button onClick={() => onAsk(false)}>Cancel</Button>
          </span>
        ) : (
          <>
            {/* default: `busyWhy` and `closed` are the hint of a button: with none, the button says what it does. */}
            <Button disabled={busy || page.closed !== null} title={busyWhy ?? page.closed ?? use} onClick={onUse}>
              Use
            </Button>{' '}
            {/* default: `busyWhy` is the hint of a button: with none, the button says what it does. */}
            <Button disabled={busy} title={busyWhy ?? `Remove ${a.name}`} onClick={() => onAsk(true)}>
              Remove
            </Button>
          </>
        )}
      </td>
    </tr>
  );
}

/// An account's usage cell, on one line as every cell of the table is: the usage limit the engine holds the account's
/// rounds at, as its records say, until its reset has passed, since it is what holds the rounds, or else the limit the
/// service said it met naming no window; each window the service last named under it, by the name the service gives
/// it, with how much of it is used and how long until it resets and when, joined; then "looking" while a look under it is under way, or
/// "not seen" where nothing was heard of it, or "no usage reported" where the program never says any; and "failed"
/// where its latest look failed. A limit, and a window the
/// service lets through only with a warning or not at all, are in the look of a warning, and a failed look in the look
/// of a failure. On pointing, the cell says the whole line, when the service said it, what the warning's colour means,
/// and why the look failed.
function UsageCell({ usage, limit, now, reported }: {
  usage: AccountUsage;
  limit: AccountsPage['accounts'][number]['limit'];
  now: number;
  reported: boolean;
}) {
  const held = limit !== null && (limit.resets === null || limit.resets > now) ? limit : null;
  const atLimit =
    held !== null
      ? held.resets === null
        ? `at its limit since ${clock(held.since)}`
        : `at its limit · ${resetsWords(held.resets, now)}`
      : usage.atLimit !== null
        ? usage.atLimit.resets === null
          ? 'at its limit'
          : `at its limit · ${resetsWords(usage.atLimit.resets, now)}`
        : null;
  const parts: { text: string; look?: string }[] = [];
  if (atLimit !== null) parts.push({ text: atLimit, look: 'warn-text' });
  for (const w of usage.windows) {
    const used = w.utilization === null ? '' : ` ${Math.round(w.utilization * 100)}%`;
    const resets = w.resets === null ? '' : ` · ${resetsWords(w.resets, now)}`;
    parts.push({ text: `${w.name}${used}${resets}`, look: w.allowed ? undefined : 'warn-text' });
  }
  if (usage.looking) parts.push({ text: 'looking', look: 'muted' });
  else if (parts.length === 0 && usage.failed === null) {
    parts.push({ text: reported ? 'not seen' : 'no usage reported', look: 'muted' });
  }
  if (usage.failed !== null) parts.push({ text: 'failed', look: 'failed' });
  const title = [
    parts.map((p) => p.text).join(' · '),
    usage.seen === null ? null : `Said by the service ${fullTime(usage.seen)}.`,
    parts.some((p) => p.look === 'warn-text')
      ? 'In the look of a warning: the account at its limit, or a window the service lets its calls through in only ' +
        'with a warning or not at all.'
      : null,
    usage.failed === null ? null : `The latest look under it failed: ${usage.failed}`,
  ]
    .filter((line) => line !== null)
    .join('\n');
  return (
    <td title={title}>
      {parts.map((p, i) => (
        <span key={i}>
          {i > 0 && ' · '}
          <span className={p.look}>{p.text}</span>
        </span>
      ))}
    </td>
  );
}
