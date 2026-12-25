// The Accounts section of the Settings view: the accounts the agents run under, as the engine holds them, which the
// owner takes, adds and removes here, and the account takes the engine made and the owner made. They are the engine's
// own state, which takes a change at once, but for an account's usage ceilings: what is typed of them is in the page's
// draft, listed in the bar at the foot of the view and saved with the page, which gives each to the engine.

import { useEffect, useState } from 'react';

import { AGAIN, AsOf, Button, Coded, Meter, Switch } from '../../parts';
import { useNow } from '../../works/marks';
import { clock, duration, fullTime, SETTINGS_ACCOUNT_WORDS as WORDS, usageWindowName } from '../../works/words';
import {
  type AccountAsked,
  type AccountDone,
  type AccountMove,
  type AccountsPage,
  type UsageWindow,
  useSystemSource,
} from '../api';
import { ViewTable } from '../parts';
import { FormInput, Stroke } from './controls';
import { Problems } from './KeyTable';
import { ceilingKey, ceilingPercent, ceilingWindows, type Draft, message, savedCeiling } from './model';

type Account = AccountsPage['accounts'][number];
const shareNumber = new Intl.NumberFormat('en', { maximumSignificantDigits: 15, useGrouping: false });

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

/// The span an account's week is, which the bar of what is left of it is drawn against.
const WEEK = 7 * DAY;

/// From how long before its token ends a row says so.
const ENDING = 30 * DAY;

/// The room each column of the accounts takes: the button, the name, the program, what is used (room for the share and
/// when it was read), the usage ceilings (a short box each), when it resets, whether the engine may take it at a limit,
/// and Remove (room for its question).
const SHARES = [7, 11, 6, 25, 8, 17, 10, 16];

/// The room each column of the moves takes: when, from and to, why.
const MOVE_SHARES = [22, 30, 48];

/// What the form says of signing in an account of a login: the command, with the name typed where the program's own
/// command takes one (a placeholder until the name is one), each command between backticks to copy.
function loginSaying(command: string, typed: string): string {
  const named = NAME.test(typed) ? typed : '<name>';
  return WORDS.loginSaying(command.replaceAll('{name}', named));
}

/// When a usage limit resets, from now: how long until it does and the time it does, `resets in 2d 5h (11-22 16:00)`;
/// once the time has passed, the time it reset.
function resetsWords(resets: number, now: number): string {
  return resets > now ? WORDS.resetsIn(duration(resets - now), clock(resets)) : WORDS.resetAt(clock(resets));
}

/// What the last act on an account came to, in words: done, or not, as when the engine refused it, in its words.
type AccountSaid = { ok: boolean; words: string } | null;

/// The window an unused quota is lost at, the account's week, where the service named it.
const weekOf = (a: Account): UsageWindow | undefined => a.usage.windows.find((w) => w.lapses);

/// Whether the service lets the account's calls through in the window with a warning: neither allowed nor refused.
const warned = (w: UsageWindow): boolean => !w.allowed && !w.refused;

/// Whether the program of the account says its usage, for the kind of credential the account has.
function reports(page: AccountsPage, a: Account): boolean {
  const facts = page.programs.find((p) => p.name === a.program);
  // default: an account of a program no longer offered has no facts, and nothing says its program reports no usage, so
  // its cell says the usage was not seen.
  return facts === undefined ? true : a.login ? facts.usageByLogin : facts.usageByToken;
}

/// Why the usage of an account is not known, where its row says it was not seen and no failure says why: the reading of
/// it names no week, the latest look under it heard nothing of its usage, or no look under it has ended since the
/// engine started and no call under it has said its usage. None for any other row, which says what is known itself.
function unknownWhy(a: Account, reported: boolean): string | null {
  const notSeen = weekOf(a) === undefined && a.limited === null && !a.usage.looking && a.usage.failed === null;
  if (!notSeen || !reported || a.usage.notRead !== null) return null;
  if (a.usage.readAt !== null) return WORDS.weekNotNamed(a.name, clock(a.usage.readAt));
  if (a.usage.lookedAt !== null) return WORDS.lookHeardNothing(a.name, clock(a.usage.lookedAt));
  return WORDS.nothingSinceStart(a.name);
}

/// The accounts the agents run under, as the engine holds them, of every program, in a table: the button at its left
/// (the one in use says so, greyed, and cannot be pressed; another is taken at once, with no question, even at its
/// limit), its name, with a turning arrow on the one in use that checks it at once, its program, how much of its week is
/// used, its usage ceilings, each a box typed in and saved with the page, when its week resets, whether the engine may take it at a usage limit (a switch, On or Off, that acts as it is
/// pressed), and Remove, asked once beside it. Under the table, what is wrong with a ceiling typed, and Add account,
/// which opens a row of its own in it: the account is added for the program the owner picks, by its name and its token,
/// which the engine checks with that program before it keeps it; how to get a token is said in the words of the picked
/// program, each command in them to copy; and where the program has accounts that are a login, the command that signs
/// it in under the name typed, and a button that adds the account once it is signed in. The name box keeps what was
/// typed through a reload; the token box keeps nothing. Under the table too, for each account whose row says its usage
/// was not seen, a line that says why. Under that, a fold that holds every account taken in the last seven days, who
/// took it, and why the engine did, and the switch that lets the engine move to another account at a usage limit. As
/// the view opens, the engine looks under the accounts it has not heard of lately, as it looks under every account as it
/// starts; the view reads the accounts, again each time the engine says they changed, and gives them here with the
/// draft.
export function Accounts({ reading, drafts, problems, onCeiling }: {
  /// The accounts as the view read them, why its latest read failed, and how it reads them again.
  reading: { value: AccountsPage | null; failed: string | null; read: () => void };
  /// What the owner typed and did not save, of which the section reads the usage ceilings.
  drafts: Draft;
  /// What is wrong with the ceilings typed, one line for each.
  problems: string[];
  /// Types an account's ceiling, by its key in the draft.
  onCeiling: (key: string, typed: string) => void;
}) {
  const source = useSystemSource();
  const { value: page, failed, read } = reading;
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
  // The account whose removal is asked, and what is on its way: an act on an account, by its name.
  const [asking, setAsking] = useState<string | null>(null);
  const [busy, setBusy] = useState<AccountAsked | null>(null);
  const [said, setSaid] = useState<AccountSaid>(null);
  const [name, setName] = useState(keptName);
  // The form of a new account is open while a name is kept: what was typed and not sent is still there to go on with.
  const [adding, setAdding] = useState(() => keptName() !== '');
  const [movesOpen, setMovesOpen] = useState(false);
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
      <p className="failed">{WORDS.unread(failed)}</p>
    ) : (
      <p className="muted">{WORDS.reading}</p>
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
  const closeForm = () => {
    setAdding(false);
    setToken('');
    typeName('');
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
          if (asked.kind === 'add' || asked.kind === 'addLogin') closeForm();
        },
        (e: unknown) => setSaid({ ok: false, words: WORDS.refused(message(e)) }),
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
      if (!answer.atLimit) return { ok: true, words: WORDS.added(typed) };
      const resets = answer.resets === null ? '' : WORDS.whichResets(resetsWords(answer.resets, now));
      return { ok: true, words: WORDS.addedAtLimit(typed, 'token', resets) };
    });
  };
  const addLogin = () => {
    if (program === undefined) return;
    ask({ kind: 'addLogin', program: program.name, name: typed }, (answer) => {
      if (!answer.atLimit) return { ok: true, words: WORDS.added(typed) };
      const resets = answer.resets === null ? '' : WORDS.whichResets(resetsWords(answer.resets, now));
      return { ok: true, words: WORDS.addedAtLimit(typed, 'login', resets) };
    });
  };
  // default: with no program offered the choice shows none picked, as an empty box does.
  const picking = program?.name ?? '';
  const busyWhy = busy !== null ? WORDS.busy : undefined;
  const nameWhy =
    page.closed !== null
      ? page.closed
      : program === undefined
        ? WORDS.noProgram
        : !NAME.test(typed)
          ? WORDS.nameRule
          : named
            ? WORDS.nameTaken(typed)
            : undefined;
  const why =
    // default: a name with no fault is no reason to refuse; the token's own checks come next.
    nameWhy ?? (token.trim() === '' ? WORDS.pasteToken : busyWhy);
  // default: a name with no fault is no reason to refuse; a login has no token to paste, so only an act on its way
  // holds it.
  const loginWhy = nameWhy ?? busyWhy;
  const moving = page.movingOn;
  const setMoving = (on: boolean) =>
    ask({ kind: 'setMovingOn', on }, () => ({
      ok: true,
      words: on ? WORDS.movesOnSaid : WORDS.movesOffSaid,
    }));
  // The accounts a new sign-in mends, each with the command, to copy.
  const signIns = page.accounts.flatMap((a) => {
    const command = programs.find((p) => p.name === a.program)?.login;
    return a.login && a.usage.cannotRun && command !== null && command !== undefined
      ? [{ name: a.name, command: command.replaceAll('{name}', a.name) }]
      : [];
  });
  return (
    <div className="accounts">
      <ViewTable
        heads={[
          '',
          WORDS.accountHead,
          WORDS.programLabel,
          WORDS.usedHead,
          WORDS.ceilingHead,
          WORDS.resetsHead,
          { head: WORDS.openHead, title: WORDS.openTitle },
          '',
        ]}
        shares={SHARES}
        label={WORDS.tableLabel}
      >
        {page.accounts.map((a) => (
          <AccountRow
            key={`${a.name}:${a.added}`}
            account={a}
            page={page}
            now={now}
            asking={asking === a.name}
            busy={busy !== null}
            onUse={() =>
              ask({ kind: 'take', name: a.name }, () => ({
                ok: true,
                words: a.name === page.inUse ? WORDS.checkSaid(a.name) : WORDS.takenSaid(a.name),
              }))
            }
            onOpen={(open) =>
              ask({ kind: 'setOpenToMoves', name: a.name, open }, () => ({
                ok: true,
                words: open ? WORDS.openSaid(a.name) : WORDS.closedSaid(a.name),
              }))
            }
            drafts={drafts}
            onCeiling={onCeiling}
            onAsk={(yes) => setAsking(yes ? a.name : null)}
            onRemove={() =>
              ask({ kind: 'remove', name: a.name }, (answer) =>
                answer.notLetGo === null
                  ? { ok: true, words: WORDS.removed(a.name) }
                  : {
                      ok: false,
                      words: WORDS.removedButLeft(a.name, a.login, answer.notLetGo),
                    },
              )
            }
          />
        ))}
        {adding && (
          <tr className="account-form">
            <td />
            <td>
              <FormInput
                id="account-name"
                className="field mono"
                aria-label={WORDS.nameLabel}
                placeholder={WORDS.namePlaceholder}
                value={name}
                onText={typeName}
              />
            </td>
            <td>
              <select
                id="account-program"
                className="select mono"
                aria-label={WORDS.programLabel}
                title={WORDS.programTitle}
                value={picking}
                onChange={(e) => setPicked(e.target.value)}
              >
                {programs.map((p) => (
                  <option key={p.name} value={p.name}>
                    {p.name}
                  </option>
                ))}
              </select>
            </td>
            <td colSpan={4}>
              <input
                id="account-token"
                className="field mono"
                type="password"
                autoComplete="off"
                aria-label={WORDS.tokenLabel}
                placeholder={WORDS.tokenPlaceholder}
                value={token}
                onChange={(e) => setToken(e.target.value)}
              />
            </td>
            <td className="account-form-end">
              {/* default: `why` is the hint of a button: with none, the button says what it does. */}
              <Button disabled={why !== undefined} title={why ?? WORDS.checkToken(typed)} onClick={add}>
                {WORDS.add}
              </Button>{' '}
              <Button onClick={closeForm}>{WORDS.cancel}</Button>
            </td>
          </tr>
        )}
      </ViewTable>
      <Problems list={problems} />
      <div className="accounts-after">
        <Button disabled={adding} title={adding ? WORDS.formOpen : WORDS.addTitle} onClick={() => setAdding(true)}>
          {WORDS.addAccount}
        </Button>
      </div>
      {adding && program !== undefined && (
        <p className="small account-words">
          <Coded text={program.adding} />
        </p>
      )}
      {adding && program !== undefined && program.login !== null && (
        <div className="account-login-line">
          <p className="small account-login">
            <Coded text={loginSaying(program.login, typed)} />
          </p>
          <Button
            disabled={loginWhy !== undefined}
            // default: `loginWhy` is the hint of a button: with none, the button says what it does.
            title={loginWhy ?? WORDS.checkLogin(typed)}
            onClick={addLogin}
          >
            {WORDS.addLogin}
          </Button>
        </div>
      )}
      {page.inUse === null && (
        <p className="warn-text small">{WORDS.noneInUse}</p>
      )}
      {signIns.map((s) => (
        <p key={s.name} className="small">
          {WORDS.signInAgain(s.name)} <Coded text={`\`${s.command}\``} />
        </p>
      ))}
      {page.accounts.map((a) => {
        const why = unknownWhy(a, reports(page, a));
        return why === null ? null : (
          <p key={`${a.name}:${a.added}`} className="muted small">
            {why}
          </p>
        );
      })}
      {lookRefused !== null && (
        <p className="failed small" role="alert">
          {WORDS.lookRefused(lookRefused)}
        </p>
      )}
      {page.closed !== null && (
        <p className="failed small" role="alert">
          {WORDS.closedWhy(page.closed)}
        </p>
      )}
      {busy?.kind === 'add' && (
        <p className="muted small" role="status">
          {WORDS.checkingToken}
        </p>
      )}
      {busy?.kind === 'addLogin' && (
        <p className="muted small" role="status">
          {WORDS.checkingLogin}
        </p>
      )}
      {said !== null && (
        <p className={said.ok ? 'said' : 'failed'} role={said.ok ? 'status' : 'alert'}>
          {said.words}
        </p>
      )}
      <div className="moves-line">
        <button
          type="button"
          className="fold"
          aria-expanded={movesOpen}
          title={WORDS.movesTitle}
          onClick={() => setMovesOpen(!movesOpen)}
        >
          <span className="caret" aria-hidden="true" />
          {WORDS.moves(page.moves.length)}
        </button>
        <span className="moves-tail">
          <span className="muted small">{WORDS.moveOn}</span>
          <Switch<'on' | 'off'>
            label={WORDS.moveOn}
            value={moving ? 'on' : 'off'}
            onChange={(v) => {
              if (busy === null && (v === 'on') !== moving) setMoving(v === 'on');
            }}
            choices={[
              { value: 'on', name: WORDS.on, title: WORDS.movingOn },
              { value: 'off', name: WORDS.off, title: WORDS.movingOff },
            ]}
          />
        </span>
      </div>
      {movesOpen &&
        (page.moves.length === 0 ? (
          <p className="muted small">{WORDS.noMoves}</p>
        ) : (
          <div className="moves-table">
            <ViewTable heads={WORDS.moveHeads} shares={MOVE_SHARES} label={WORDS.movesTableLabel}>
              {page.moves.map((m) => (
                <MoveRow key={`${m.at}-${m.to}`} move={m} />
              ))}
            </ViewTable>
          </div>
        ))}
    </div>
  );
}

/// An account taken, one row: when, the account it left and the account it took, and why: by the owner's hand, or, of the
/// engine's, that the account it left was at its usage limit, with when that resets where it was said.
function MoveRow({ move: m }: { move: AccountMove }) {
  // default: a move with no account it left from is said in words, `no account`.
  const from = m.from ?? WORDS.noAccount;
  const until = m.leftResets === null ? null : clock(m.leftResets);
  const why =
    m.by === 'owner'
      ? WORDS.byHand
      : m.leftCeiling === undefined
        ? WORDS.leftAtLimit(from, until)
        : WORDS.leftAtCeiling(from, m.leftCeiling.window, m.leftCeiling.percent, until);
  return (
    <tr>
      <td className="mono muted" title={fullTime(m.at)}>
        {clock(m.at)}
      </td>
      <td className="mono" title={`${from} → ${m.to}`}>
        {from} → {m.to}
      </td>
      <td className="muted small" title={why}>
        {why}
      </td>
    </tr>
  );
}

/// An account's row: the button, which says In use, greyed, on the account in use and cannot be pressed,
/// and takes another at once, even one at its limit, which the button says on pointing with what taking it does; its
/// name, with a turning arrow after it on the account in use, which checks it at once, and with when it was added and
/// until when its token lasts on pointing, and in the look of a warning from a month before the token ends, that it
/// does; its program; how much of its week is used; its usage ceilings; when its week resets; whether it is open to
/// moves, a switch that acts as it is pressed, and says on pointing, while the engine is to move to no account, that it
/// takes effect once it is; and Remove, which the account in use has none of. A row with a ceiling not saved has the
/// bar of what is not saved at the left of its first cell.
function AccountRow({ account: a, page, now, asking, busy, drafts, onUse, onOpen, onAsk, onRemove, onCeiling }: {
  account: Account;
  page: AccountsPage;
  now: number;
  asking: boolean;
  busy: boolean;
  drafts: Draft;
  onUse: () => void;
  onOpen: (open: boolean) => void;
  onAsk: (yes: boolean) => void;
  onRemove: () => void;
  onCeiling: (key: string, typed: string) => void;
}) {
  const left = a.lasts === null ? null : a.lasts - now;
  const ending = left !== null && left <= ENDING;
  const facts = page.programs.find((p) => p.name === a.program);
  const reported = reports(page, a);
  const busyWhy = busy ? WORDS.busy : undefined;
  const mine = page.inUse === a.name;
  const limitedUntil = a.limited?.resets == null ? null : clock(a.limited.resets);
  const limitedWhy = a.limited?.ceiling;
  const limitHint = limitedWhy === undefined ? WORDS.limitedUntil(limitedUntil)
    : WORDS.leftAtCeiling(a.name, limitedWhy.window, limitedWhy.percent, limitedUntil);
  // An account at its limit can be taken all the same: a service may reset early or be given more, and taking the
  // account is how the owner finds out, as the engine looks under it at once.
  const takeTitle = a.limited === null ? WORDS.takeTitle(a.name) : WORDS.takeAtLimit(limitHint);
  // default: `busyWhy` and `closed` are the hint of a button: with none, the button says what it does.
  const useHint = busyWhy ?? page.closed ?? takeTitle;
  const is = a.limited === null ? WORDS.runsUnder(a.name) : limitHint;
  // default: as above, of the mark that checks the account in use.
  const checkHint = busyWhy ?? page.closed ?? WORDS.checkTitle(a.name);
  // A ceiling's reading the engine says holds no longer is no reading: its window's share and reset are not known.
  const windows = a.usage.windows.map((window) => {
    const until = a.ceilings?.find((ceiling) => ceiling.window === window.name)?.readingValidUntil;
    return until !== undefined && until <= now ? { ...window, utilization: null, resets: null } : window;
  });
  const current = { ...a, usage: { ...a.usage, windows } };
  const ceilings = ceilingWindows(a, drafts);
  const unsaved = ceilings.some((window) => drafts[ceilingKey(a, window)] !== undefined);
  return (
    <tr>
      <td className={unsaved ? 'unsaved-row' : undefined}>
        {mine ? (
          <Button disabled title={is}>
            {WORDS.inUse}
          </Button>
        ) : (
          <Button disabled={busy || page.closed !== null} title={useHint} onClick={onUse}>
            {WORDS.use}
          </Button>
        )}
      </td>
      <td
        title={
          a.login
            ? `${WORDS.addedOn(fullTime(a.added))} ${WORDS.loginWords}`
            : a.lasts === null
              ? WORDS.addedOn(fullTime(a.added))
              : WORDS.addedLasts(fullTime(a.added), fullTime(a.lasts))
        }
      >
        <span className="mono">{a.name}</span>
        {mine && (
          <button
            type="button"
            className="account-check"
            aria-label={WORDS.check(a.name)}
            disabled={busy || page.closed !== null}
            title={checkHint}
            onClick={onUse}
          >
            <Stroke d={AGAIN} />
          </button>
        )}
        {a.login && <span className="muted">{WORDS.loginTag}</span>}
        {ending && left !== null && (
          <span className="warn-text">{left > 0 ? WORDS.tokenEnds(duration(left)) : WORDS.tokenEnded}</span>
        )}
      </td>
      <td
        className="mono muted"
        title={facts === undefined ? WORDS.noTable(a.program) : WORDS.rowProgram(a.program)}
      >
        {a.program}
      </td>
      <UsedCell account={current} now={now} reported={reported} />
      <td>
        {ceilings.map((window) => (
          <CeilingBox
            key={window}
            account={a}
            window={window}
            named={ceilings.length > 1}
            // default: a ceiling with nothing typed of it has no draft, and its box shows the one saved.
            typed={drafts[ceilingKey(a, window)] ?? null}
            onCeiling={(typed) => onCeiling(ceilingKey(a, window), typed)}
          />
        ))}
      </td>
      <ResetsCell account={current} now={now} />
      <td>
        <Switch<'on' | 'off'>
          label={WORDS.openLabel(a.name)}
          value={a.openToMoves ? 'on' : 'off'}
          onChange={(v) => {
            if (!busy && (v === 'on') !== a.openToMoves) onOpen(v === 'on');
          }}
          choices={[
            { value: 'on', name: WORDS.on, title: moveTitle(WORDS.open(a.name), page.movingOn) },
            { value: 'off', name: WORDS.off, title: moveTitle(WORDS.closed(a.name), page.movingOn) },
          ]}
        />
      </td>
      <td className="account-end">
        {mine ? null : asking ? (
          <span className="ask-line">
            <span>{WORDS.removeAsk}</span>{' '}
            <Button
              disabled={busy}
              title={
                // default: `busyWhy` is the hint of a button: with none, the button says what it does.
                busyWhy ??
                (a.login
                  ? WORDS.removeLoginTitle(a.name)
                  : WORDS.removeTokenTitle(a.name))
              }
              onClick={onRemove}
            >
              {WORDS.remove}
            </Button>{' '}
            <Button onClick={() => onAsk(false)}>{WORDS.cancel}</Button>
          </span>
        ) : (
          // default: `busyWhy` is the hint of a button: with none, the button says what it does.
          <Button disabled={busy} title={busyWhy ?? WORDS.removeTitle(a.name)} onClick={() => onAsk(true)}>
            {WORDS.remove}
          </Button>
        )}
      </td>
    </tr>
  );
}

/// One usage ceiling of an account, always in view in its row: a box that holds the percentage saved, or what was typed
/// and not saved, in the fill of what is not saved; empty, with `none` in it, where no ceiling is set; and `%` after
/// it. Where the account has more than one window, the window's name stands before it. A box that holds no percentage
/// from 0 to 100 is marked wrong and says so on pointing; else it says which ceiling it is and what it does.
function CeilingBox({ account, window, named, typed, onCeiling }: {
  account: Account;
  window: string;
  named: boolean;
  /// What was typed of it and not saved; none where nothing was.
  typed: string | null;
  onCeiling: (typed: string) => void;
}) {
  // default: a ceiling with nothing typed of it shows the one saved, empty where none is.
  const value = typed ?? savedCeiling(account, window);
  const wrong = ceilingPercent(value) === undefined;
  return (
    <span className="account-ceiling">
      {named && <span className="muted">{usageWindowName(window)} </span>}
      <FormInput
        className={typed === null ? 'field mono' : 'field mono unsaved'}
        inputMode="decimal"
        aria-label={WORDS.ceilingLabel(account.name, window)}
        aria-invalid={wrong}
        title={wrong ? WORDS.ceilingRange : WORDS.ceilingTitle(account.name, window)}
        placeholder={WORDS.noCeiling}
        value={value}
        onText={onCeiling}
      />
      {' %'}
    </span>
  );
}

/// What a choice of an account's mark says on pointing: what it does, and, while the engine moves to no account, that it
/// does so once the engine is to move.
function moveTitle(says: string, moving: boolean): string {
  return moving ? says : `${says}. ${WORDS.openIdle}`;
}

/// How much of the account's week is used: a bar and the share, in red where the account is at its limit, with a line
/// on the bar at the week's ceiling where one is saved, which the bar says on pointing; and where the service named no
/// week, what is known instead, in words, never an empty bar: that a look is under way, or that none was seen or the
/// program reports none, or that the account is at its limit. A look that failed says so, and why on pointing. On
/// pointing, every window the service named, and what a warning's look means. Last, where the service named windows,
/// when the engine took that reading, which gives way first as the column narrows.
function UsedCell({ account: a, now, reported }: { account: Account; now: number; reported: boolean }) {
  const week = weekOf(a);
  // default: a week whose share the service did not say has no share used, and the cell says so in words, never as an empty bar.
  const used = week?.utilization ?? null;
  const percent = used === null ? null : shareNumber.format(used * 100);
  const ceiling = week === undefined ? undefined : a.ceilings?.find((c) => c.window === week.name)?.percent;
  const limited = a.limited !== null;
  const lines = a.usage.windows.map((w) => {
    const share = w.utilization === null ? '' : ` ${shareNumber.format(w.utilization * 100)}%`;
    const resets = w.resets === null ? '' : ` · ${resetsWords(w.resets, now)}`;
    const how = w.refused ? ' · refused' : warned(w) ? ' · warns' : '';
    // A window heard before the one the cell is dated by says when, so that no window is taken for as new as the rest.
    const read = w.readAt != null && a.usage.readAt !== null && w.readAt < a.usage.readAt ? ` · read ${clock(w.readAt)}` : '';
    return `${w.name}${share}${resets}${how}${read}`;
  });
  const title = [
    ...lines,
    a.usage.windows.some(warned) ? WORDS.warnedWindow : null,
    a.usage.failed === null ? null : WORDS.lookFailed(a.usage.failed),
    a.usage.notRead === null ? null : WORDS.lookFailed(a.usage.notRead),
  ]
    .filter((line) => line !== null)
    .join('\n');
  return (
    <td title={title === '' ? undefined : title}>
      {week !== undefined && percent !== null && used !== null ? (
        <>
          <Meter
            share={used}
            tone={limited ? 'red' : 'neutral'}
            label={ceiling === undefined ? WORDS.weekUsed(percent) : WORDS.weekUsedCeiling(percent, ceiling)}
            mark={ceiling === undefined ? undefined : ceiling / 100}
          />
          <span className={warned(week) ? 'mono num warn-text' : 'mono num'}>{percent}%</span>
        </>
      ) : limited ? (
        <>
          <Meter share={1} tone="red" label={WORDS.atLimit} />
          <span className="warn-text">{WORDS.atLimitSaid}</span>
        </>
      ) : a.usage.looking ? (
        <span className="muted">{WORDS.looking}</span>
      ) : week !== undefined ? (
        <span className="muted">{WORDS.usedNotSaid}</span>
      ) : a.usage.failed === null ? (
        <span className="muted">{reported ? WORDS.notSeen : WORDS.noUsageReported}</span>
      ) : null}
      {(a.usage.failed !== null || a.usage.notRead !== null) && <span className="failed">{WORDS.failed}</span>}
      {a.usage.readAt !== null && (
        <>
          {' '}
          <AsOf at={a.usage.readAt} now={now} />
        </>
      )}
    </td>
  );
}

/// When the account's week resets: a bar of how much of the week is left, in the accent, how long until then and when; or,
/// where the service named no week, the time its limit ends, where that was said, without a bar.
function ResetsCell({ account: a, now }: { account: Account; now: number }) {
  const week = weekOf(a);
  // default: no week named, or one whose reset the service did not say, has no reset to count to, and the cell says so.
  const resets = week?.resets ?? null;
  if (resets !== null && resets > now) {
    const left = resets - now;
    return (
      <td title={WORDS.resetsTitle(fullTime(resets))}>
        <Meter share={left / WEEK} tone="accent" label={WORDS.weekLeft(duration(left))} />
        <span className="num">{duration(left)}</span> <span className="muted mono">{clock(resets)}</span>
      </td>
    );
  }
  if (resets !== null) {
    return (
      <td className="muted" title={WORDS.resetTitle(fullTime(resets))}>
        {WORDS.resetAt(clock(resets))}
      </td>
    );
  }
  // default: an account not at its limit, or one whose end the service did not say, has no end of a limit to show.
  const ends = a.limited?.resets ?? null;
  if (week === undefined && ends !== null) {
    return (
      <td title={WORDS.limitEnds(fullTime(ends))}>
        <span className="num">{duration(Math.max(0, ends - now))}</span> <span className="muted mono">{clock(ends)}</span>
      </td>
    );
  }
  return (
    <td className="muted" title={WORDS.resetsNotSaid}>
      —
    </td>
  );
}
