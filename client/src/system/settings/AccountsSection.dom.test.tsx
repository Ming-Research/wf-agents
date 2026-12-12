// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { AccountDone, AccountUsage } from '../api';
import { fixtureAccounts } from '../fixtures';
import {
  accountBox,
  accountRows,
  button,
  buttons,
  cleanUp,
  draw,
  settingsSource,
  settle,
  storedText,
  type,
  withCodex,
  withLogin,
} from './harness';

afterEach(cleanUp);

describe('the Settings view\'s accounts', () => {
  it('lists the accounts: the one in use marked, the usage of each, and a token ending within a month', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const rows = accountRows(page);
    const heads = [...page.querySelectorAll('table[aria-label="The accounts"] thead th')].map((h) => h.textContent);
    expect(heads).toEqual(['Account', 'Usage', '']);
    expect(rows.map((r) => r.firstElementChild?.querySelector('.mono')?.textContent)).toEqual(['work', 'home', 'old']);
    expect(rows[0].querySelector('.account-in-use')?.textContent).toBe('in use');
    expect(rows[0].querySelector('button')).toBeNull();
    expect(buttons(rows[1])).toEqual(['Use', 'Remove']);
    // Each window the service named, by its own name, with how long until it resets and when, on one line; the whole
    // line and when it was said on pointing.
    const work = rows[0].children[1] as HTMLElement;
    expect(work.textContent).toMatch(
      /^five_hour 20% · resets in (2h 0m|1h 59m) \(\d\d-\d\d \d\d:\d\d\) · seven_day 67% · resets in (4d 0h|3d 23h) \(\d\d-\d\d \d\d:\d\d\)$/,
    );
    expect(work.title.split('\n')).toEqual([work.textContent, expect.stringMatching(/^Said by the service /)]);
    expect(work.querySelector('.warn-text')).toBeNull();
    // The engine's limit, and a window the service no longer lets through, in the look of a warning, which pointing
    // explains.
    const home = rows[1].children[1] as HTMLElement;
    expect(home.textContent).toMatch(/^at its limit · resets in [^·]+ · seven_day 100% · resets in [^·]+$/);
    const warned = [...home.querySelectorAll('.warn-text')].map((w) => w.textContent?.split(' ')[0]);
    expect(warned).toEqual(['at', 'seven_day']);
    expect(home.title).toContain('In the look of a warning: the account at its limit, or a window the service lets');
    expect(rows[2].children[1].textContent).toBe('not seen');
    // The token added 350 days ago ends within a month: its row says so beside its name, in the look of a warning; when
    // each was added and until when its token lasts is said on pointing.
    expect(rows[2].children[0].querySelector('.warn-text')?.textContent).toMatch(/^ · its token ends in (15d 0h|14d 23h)$/);
    expect(rows[0].children[0].querySelector('.warn-text')).toBeNull();
    expect((rows[0].children[0] as HTMLElement).title).toMatch(/^Added [-\d]+ [:\d]+; its token lasts until [-\d]+ [:\d]+\.$/);
    expect(page.textContent).not.toContain('No account is');
    // How to get a token is said in the program's words, its command in the monospace to copy.
    const adding = page.querySelector('.account-add + p') as HTMLElement;
    expect(adding.textContent).toBe(
      'Run claude setup-token while the browser is signed in to that account, and paste the token it prints.',
    );
    expect(adding.querySelector('code.mono')?.textContent).toBe('claude setup-token');
  });

  it('offers a login only where the program has one: the command with the name typed in it, and the account added by it', async () => {
    const plain = draw(settingsSource().source);
    await settle();
    expect(plain.querySelectorAll('.account-add').length).toBe(1);
    expect(buttons(plain)).not.toContain('Add login');
    const s = settingsSource();
    const command = 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login';
    s.accounts = withLogin(command);
    const page = draw(s.source);
    await settle();
    const login = page.querySelectorAll('.account-add')[1] as HTMLElement;
    // Until the name typed is a name, the command says where it goes; then the command is the one to copy.
    expect(login.querySelector('code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/<name> && CODEX_HOME=/data/logins/<name> codex login',
    );
    const add = () => button(login, 'Add login');
    expect(add().disabled).toBe(true);
    type(accountBox(page, 'name'), 'Plan!');
    expect(add().title).toBe('A name is small letters, digits and dashes, beginning with a letter or a digit');
    expect(login.querySelector('code.mono')?.textContent).toContain('<name>');
    type(accountBox(page, 'name'), 'home');
    expect(add().title).toBe('An account named home is added already');
    type(accountBox(page, 'name'), 'plan');
    expect(login.querySelector('code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/plan && CODEX_HOME=/data/logins/plan codex login',
    );
    expect(add().disabled).toBe(false);
    act(() => add().click());
    expect(s.asked).toEqual([{ kind: 'addLogin', program: 'claude', name: 'plan' }]);
    expect(page.querySelector('.account-add ~ [role="status"]')?.textContent).toBe(
      'Checking the login: this may take up to two minutes.',
    );
    await settle();
    expect(page.querySelector('.said')?.textContent).toBe('Added plan.');
    expect(accountBox(page, 'name').value).toBe('');
  });

  // The program an account is added for is picked in the form, which starts at the program of the account in use: the
  // words under the form, the login command and the button follow the pick, what is asked names it, and every account,
  // of whichever program, has Use, which takes it and so the program it was added for. Fails where the account is added
  // for the program of the account in use whatever is picked, the words stay those of that program, or an account of
  // another program has no Use.
  it('adds an account for the program picked, and offers Use on the account of the other program too', async () => {
    const s = settingsSource();
    s.accounts = withCodex();
    const page = draw(s.source);
    await settle();
    const pick = page.querySelector('select#account-program') as HTMLSelectElement;
    expect([...pick.options].map((o) => o.value)).toEqual(['claude', 'codex']);
    expect(pick.value).toBe('claude');
    expect(buttons(page)).not.toContain('Add login');
    expect((page.querySelector('.account-add + p') as HTMLElement).textContent).toContain('claude setup-token');
    type(pick, 'codex');
    expect(pick.value).toBe('codex');
    expect((page.querySelector('.account-add + p') as HTMLElement).textContent).toBe('Paste an OpenAI API key.');
    type(accountBox(page, 'name'), 'second');
    const login = page.querySelectorAll('.account-add')[1] as HTMLElement;
    expect(login.querySelector('code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/second && CODEX_HOME=/data/logins/second codex login',
    );
    act(() => button(login, 'Add login').click());
    expect(s.asked).toEqual([{ kind: 'addLogin', program: 'codex', name: 'second' }]);
    await settle();
    type(accountBox(page, 'name'), 'key');
    type(accountBox(page, 'token'), 'sk-proj-secret');
    act(() => button(page.querySelector('.account-add')!, 'Add').click());
    expect(s.asked[1]).toEqual({ kind: 'add', program: 'codex', name: 'key', token: 'sk-proj-secret' });
    await settle();
    // The rows say their program, and each has Use, whichever program it is of.
    const rows = accountRows(page);
    expect(rows[0].children[0].textContent).toBe('work · claude');
    expect((rows[0].children[0] as HTMLElement).title).toContain('Added for claude.');
    expect(rows[3].children[0].textContent).toBe('spare · codex · login');
    expect(buttons(rows[3] as HTMLElement)).toEqual(['Use', 'Remove']);
    expect((rows[3].children[0].querySelector('span.muted') as HTMLElement).title).toBe('Added for codex.');
    expect(button(rows[3] as HTMLElement, 'Use').disabled).toBe(false);
    expect(button(rows[1] as HTMLElement, 'Use').disabled).toBe(false);
    expect(button(rows[3] as HTMLElement, 'Remove').disabled).toBe(false);
  });

  it('says of an account of a login that it is one, that its spend is counted at API prices and, once its look failed, how to sign it in again', async () => {
    const s = settingsSource();
    const command = 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login';
    const base = fixtureAccounts();
    const quiet: AccountUsage = { seen: null, windows: [], atLimit: null, looking: false, failed: null, cannotRun: false };
    const failed = 'Your access token could not be refreshed. Please log out and sign in again.';
    const offline = "The network does not reach the agents' service.";
    const login = (name: string, usage = quiet) => ({ ...base.accounts[2], name, login: true, lasts: null, usage });
    s.accounts = {
      ...withLogin(command, false),
      accounts: [
        base.accounts[0],
        login('plan'),
        login('lapsed', { ...quiet, failed, cannotRun: true }),
        login('away', { ...quiet, failed: offline }),
      ],
      inUse: 'work',
    };
    const page = draw(s.source);
    await settle();
    const rows = accountRows(page);
    // A token's row is as it was: no mark of a login, and its end on pointing.
    expect(rows[0].children[0].textContent).toBe('work');
    expect((rows[0].children[0] as HTMLElement).title).toMatch(/its token lasts until/);
    // A login's row says it is one, and on pointing what it costs; it has no end of its own to warn of.
    expect(rows[1].children[0].textContent).toBe('plan · login');
    const title = (rows[1].children[0] as HTMLElement).title;
    expect(title).toContain('counted at API prices');
    expect(title).not.toContain('its token lasts');
    expect(rows[1].children[0].querySelector('.warn-text')).toBeNull();
    // Where the program says nothing of the usage, a row says so and not that none was seen.
    expect(rows[1].children[1].textContent).toBe('no usage reported');
    expect(rows[0].children[1].textContent).toContain('five_hour');
    // Nothing to sign in again where its look found nothing wrong; where it failed, the command, for its name.
    expect(rows[1].children[0].textContent).not.toContain('Sign it in again');
    const again = rows[2].children[0].querySelector('.small') as HTMLElement;
    expect(again.textContent).toBe(
      'Sign it in again: mkdir -p /data/logins/lapsed && CODEX_HOME=/data/logins/lapsed codex login',
    );
    expect(again.querySelector('code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/lapsed && CODEX_HOME=/data/logins/lapsed codex login',
    );
    expect(rows[2].children[1].textContent).toBe('failed');
    // A look that failed for a network that is down is said as failed, and holds no command: signing in again mends no
    // network, and the next look finds the login well.
    expect(rows[3].children[0].textContent).toBe('away · login');
    expect(rows[3].children[1].textContent).toBe('failed');
    expect((rows[3].children[1] as HTMLElement).title).toContain(offline);
    // Removing one says what goes with it.
    act(() => button(rows[1] as HTMLElement, 'Remove').click());
    expect(accountRows(page)[1].textContent).toContain('Remove plan and its sign-in?');
  });

  it("says how to get a token in the words of the program in use, and of a token with no end, no end", async () => {
    const s = settingsSource();
    const sentence =
      "Make an API key on OpenAI's API keys page (platform.openai.com/api-keys) for the account, and paste it: it has " +
      'no end, and lasts until it is deleted there.';
    const claude = fixtureAccounts().programs[0];
    s.accounts = {
      ...fixtureAccounts(),
      programs: [{ ...claude, adding: sentence }],
      accounts: fixtureAccounts().accounts.map((a) => ({ ...a, lasts: null })),
    };
    const page = draw(s.source);
    await settle();
    const adding = page.querySelector('.account-add + p') as HTMLElement;
    expect(adding.textContent).toBe(sentence);
    expect(adding.querySelector('code')).toBeNull();
    // The token added 350 days ago, which would end within a month were it Claude's, has no end, and no row warns.
    const rows = accountRows(page);
    expect(rows.map((r) => r.children[0].querySelector('.warn-text'))).toEqual([null, null, null]);
    // Pointed at, each row says only when it was added: no "lasts until".
    for (const r of rows) expect((r.children[0] as HTMLElement).title).toMatch(/^Added [-\d]+ [:\d]+\.$/);
    type(accountBox(page, 'name'), 'key');
    expect(button(page, 'Add').title).toBe("Paste the account's token");
  });

  it('looks under the accounts as it opens, says a look under way and one that failed, and reads them again on a change', async () => {
    const s = settingsSource();
    const accounts = fixtureAccounts();
    const failed = 'The network does not reach the agents\' service.';
    const looking = { seen: null, windows: [], atLimit: null, looking: true, failed: null, cannotRun: false };
    accounts.accounts[1] = { ...accounts.accounts[1], limit: null, usage: looking };
    accounts.accounts[2] = { ...accounts.accounts[2], usage: { ...looking, looking: false, failed } };
    s.accounts = accounts;
    const page = draw(s.source, s.works);
    await settle();
    expect(s.looks).toBe(1);
    expect(accountRows(page)[1].children[1].textContent).toBe('looking');
    // A failed look is one word in the look of a failure, its why on pointing.
    const away = accountRows(page)[2].children[1] as HTMLElement;
    expect(away.textContent).toBe('failed');
    expect(away.querySelector('.failed')?.textContent).toBe('failed');
    expect(away.title).toBe(`failed\nThe latest look under it failed: ${failed}`);
    // The looks come back: the engine says the accounts changed, and the view reads them again; a change of the works
    // alone reads nothing.
    const reads = s.accountReads;
    s.accounts = fixtureAccounts();
    act(() => s.changed({ works: [1], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(s.accountReads).toBe(reads);
    act(() => s.changed({ works: [], items: false, copies: false, accounts: true, observations: false }));
    await settle();
    expect(s.accountReads).toBe(reads + 1);
    expect(accountRows(page)[1].children[1].textContent).toContain('seven_day 100%');
    expect(s.looks, 'looked once, as it opened').toBe(1);
  });

  it('shows a limit the service named no window of, and says where a look was refused', async () => {
    const s = settingsSource();
    const accounts = fixtureAccounts();
    const old = accounts.accounts[2];
    const atLimit = { resets: accounts.now + 3 * 60 * 60_000 };
    accounts.accounts[2] = { ...old, usage: { ...old.usage, seen: accounts.now, atLimit } };
    s.accounts = accounts;
    s.source.look = async () => {
      throw new Error('The engine has stopped.');
    };
    const page = draw(s.source);
    await settle();
    const spent = accountRows(page)[2].children[1] as HTMLElement;
    expect(spent.textContent).toMatch(/^at its limit · resets in (3h 0m|2h 59m) \(\d\d-\d\d \d\d:\d\d\)$/);
    expect(spent.querySelector('.warn-text')?.textContent).toBe(spent.textContent);
    expect(page.querySelector('[role="alert"]')?.textContent).toBe(
      'The usage was not looked at: The engine has stopped.',
    );
  });

  it('counts down to a reset while the view stays open, and says a reset that has passed', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
    try {
      const s = settingsSource();
      const accounts = fixtureAccounts();
      const old = accounts.accounts[2];
      const windows = [
        { name: 'five_hour', utilization: 0.5, resets: accounts.now + 90 * 60_000, allowed: true },
        { name: 'seven_day', utilization: 0.1, resets: accounts.now - 60_000, allowed: true },
      ];
      accounts.accounts[2] = { ...old, usage: { ...old.usage, seen: accounts.now, windows } };
      s.accounts = accounts;
      const page = draw(s.source);
      await settle();
      const cell = accountRows(page)[2].children[1];
      expect(cell.textContent).toMatch(
        /^five_hour 50% · resets in 1h 30m \(\d\d-\d\d \d\d:\d\d\) · seven_day 10% · reset \d\d-\d\d \d\d:\d\d$/,
      );
      act(() => vi.advanceTimersByTime(10 * 60_000));
      expect(cell.textContent).toMatch(/^five_hour 50% · resets in 1h 20m /);
    } finally {
      vi.useRealTimers();
    }
  });

  it('lets the engine move to another account at a limit only as the owner switches it, off until then, and says it at once', async () => {
    const s = settingsSource();
    const page = draw(s.source, s.works);
    await settle();
    const row = page.querySelector('.account-moving') as HTMLElement;
    expect(row.textContent).toContain('Move on at the limit');
    const choice = (text: string) => button(row, text);
    expect(choice('Off').getAttribute('aria-pressed')).toBe('true');
    expect(choice('On').getAttribute('aria-pressed')).toBe('false');
    expect(choice('On').title).toMatch(/^When the account in use is at its usage limit, the engine checks the other accounts/);
    // Pressing the choice already pressed asks nothing.
    act(() => choice('Off').click());
    expect(s.asked).toEqual([]);
    act(() => choice('On').click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'setMovingOn', on: true }]);
    expect(page.querySelector('.said')?.textContent).toBe('The engine moves to another account at a usage limit.');
    // The engine's answer is what the switch shows: it is read again after the act.
    s.accounts = { ...fixtureAccounts(), movingOn: true };
    act(() => s.changed({ works: [], items: false, copies: false, accounts: true, observations: false }));
    await settle();
    expect((page.querySelector('.account-moving') as HTMLElement).querySelector('[aria-pressed="true"]')?.textContent).toBe(
      'On',
    );
    act(() => button(page.querySelector('.account-moving')!, 'Off').click());
    await settle();
    expect(s.asked[s.asked.length - 1]).toEqual({ kind: 'setMovingOn', on: false });
  });

  it("lists the engine's moves, newest first, only where there are any, each with the reset of the limit it left as the table says it", async () => {
    const s = settingsSource();
    const page = draw(s.source, s.works);
    await settle();
    const moves = () => [...page.querySelectorAll('table[aria-label="The engine\'s moves"] tbody tr')];
    expect(moves()).toEqual([]);
    expect(page.querySelector('table[aria-label="The engine\'s moves"]')).toBeNull();
    const accounts = fixtureAccounts();
    s.accounts = {
      ...accounts,
      movingOn: true,
      moves: [
        { at: accounts.now - 60_000, from: 'work', to: 'home', leftResets: accounts.now + 2 * 24 * 3_600_000 },
        { at: accounts.now - 9 * 3_600_000, from: 'home', to: 'work', leftResets: accounts.now - 3_600_000 },
        { at: accounts.now - 30 * 3_600_000, from: 'old', to: 'home', leftResets: null },
      ],
    };
    act(() => s.changed({ works: [], items: false, copies: false, accounts: true, observations: false }));
    await settle();
    const cells = moves().map((tr) => [...tr.children].map((td) => td.textContent));
    expect(cells).toHaveLength(3);
    expect(cells[0].slice(1)).toEqual([
      'work',
      'home',
      expect.stringMatching(/^reached its usage limit, resets in (1d 23h|2d 0h) \(\d\d-\d\d \d\d:\d\d\)$/),
    ]);
    // A reset that has passed is said as the table says it, not as one to come.
    expect(cells[1][3]).toMatch(/^reached its usage limit, reset \d\d-\d\d \d\d:\d\d$/);
    expect(cells[2].slice(1)).toEqual(['old', 'home', 'reached its usage limit']);
  });

  // The way back in is for a login: a token whose look failed is mended by a new token, not by signing in, and a page
  // whose program has no login command has none to give. Reference: acceptance 14 of the work (the row of a login
  // account whose latest check failed shows the command, for its name).
  it('gives the sign-in command only on the failed row of a login, and none where the program has no login command', async () => {
    const s = settingsSource();
    const command = 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login';
    const base = fixtureAccounts();
    const failed: AccountUsage = {
      seen: null,
      windows: [],
      atLimit: null,
      looking: false,
      failed: 'API Error: 401 Unauthorized',
      cannotRun: true,
    };
    const row = (name: string, login: boolean) => ({ ...base.accounts[2], name, login, lasts: null, usage: failed });
    s.accounts = { ...withLogin(null), accounts: [row('key', false), row('plan', true)], inUse: 'key' };
    const page = draw(s.source);
    await settle();
    expect(page.textContent).not.toContain('Sign it in again');
    s.accounts = { ...withLogin(command), accounts: s.accounts.accounts, inUse: 'key' };
    const again = draw(s.source);
    await settle();
    const rows = accountRows(again);
    expect(rows[0].children[0].textContent).toBe('key');
    expect(rows[1].children[0].textContent).toBe(
      'plan · loginSign it in again: mkdir -p /data/logins/plan && CODEX_HOME=/data/logins/plan codex login',
    );
  });

  // The owner pastes a token in the box beside the form of a login, and presses Add login: the engine is asked for a
  // login alone, and no token is sent or kept anywhere. A login refused leaves the name typed, for the owner to sign in
  // and press again. Reference: the typed-words rule of the design tree (a secret is kept nowhere) and acceptance 4.
  it('asks for a login with no token, though one is typed beside it, and keeps the name where the login is refused', async () => {
    const s = settingsSource();
    s.accounts = withLogin('mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login');
    s.answer = async () => {
      throw new Error('No account was added: the login was refused: /data/logins/plan holds no sign-in (auth.json).');
    };
    const page = draw(s.source);
    await settle();
    type(accountBox(page, 'name'), 'plan');
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    const login = page.querySelectorAll('.account-add')[1] as HTMLElement;
    act(() => button(login, 'Add login').click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'addLogin', program: 'claude', name: 'plan' }]);
    expect(JSON.stringify(s.asked)).not.toContain('sk-ant');
    expect(storedText()).not.toContain('sk-ant');
    expect(accountBox(page, 'name').value).toBe('plan');
    expect(page.querySelector('[role="alert"]')?.textContent).toContain('holds no sign-in (auth.json)');
  });

  // A login whose directory is in use by a round is removed all the same and its sign-in let go of later: the row's
  // words say its sign-in, not a token or the keychain, which the account never had. Reference: acceptance 15.
  it('says of a login removed while a round runs in it that its sign-in stays in its directory, with the engine\'s words', async () => {
    const s = settingsSource();
    const base = fixtureAccounts();
    s.accounts = { ...base, accounts: [base.accounts[0], { ...base.accounts[2], name: 'plan', login: true, lasts: null }] };
    s.answer = async () => ({
      atLimit: false,
      resets: null,
      notLetGo: 'plan: the login directory of plan is in use by a round',
    });
    const page = draw(s.source);
    await settle();
    act(() => button(accountRows(page)[1], 'Remove').click());
    act(() => button(accountRows(page)[1], 'Remove it').click());
    await settle();
    const said = page.querySelector('[role="alert"]')?.textContent ?? '';
    expect(said).toContain('Removed plan, but its sign-in is still in its login directory');
    expect(said).toContain('the login directory of plan is in use by a round');
    expect(said).not.toContain('keychain');
  });

  it('takes an account at once with Use, and asks once beside an account before removing it', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const use = button(accountRows(page)[1], 'Use');
    expect(use.title).toBe(
      "Run the agents under home from now on: each line's next round writes its session to home's cache",
    );
    act(() => use.click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'take', name: 'home' }]);
    expect(page.querySelector('.said')?.textContent).toBe('The agents run under home.');
    act(() => button(accountRows(page)[2], 'Remove').click());
    expect(accountRows(page)[2].querySelector('.ask-line')?.textContent).toContain('Remove old and its token?');
    act(() => button(accountRows(page)[2], 'Cancel').click());
    expect(accountRows(page)[2].querySelector('.ask-line')).toBeNull();
    expect(s.asked).toHaveLength(1);
    act(() => button(accountRows(page)[2], 'Remove').click());
    act(() => button(accountRows(page)[2], 'Remove it').click());
    await settle();
    expect(s.asked[s.asked.length - 1]).toEqual({ kind: 'remove', name: 'old' });
    expect(page.querySelector('.said')?.textContent).toBe('Removed old.');
  });

  it('adds an account: says it is checking the token, then what came of it, and keeps the name typed but never the token', async () => {
    const s = settingsSource();
    const held: { answer?: (done: AccountDone) => void } = {};
    s.answer = () => new Promise((resolve) => (held.answer = resolve));
    const page = draw(s.source);
    await settle();
    const add = () => button(page.querySelector('.account-add')!, 'Add');
    expect(add().disabled).toBe(true);
    type(accountBox(page, 'name'), 'max');
    expect(add().title).toBe("Paste the account's token");
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    expect(accountBox(page, 'token').type).toBe('password');
    expect(storedText()).toContain('max');
    expect(storedText()).not.toContain('sk-ant');
    act(() => add().click());
    expect(s.asked).toEqual([{ kind: 'add', program: 'claude', name: 'max', token: 'sk-ant-oat01-secret' }]);
    expect(page.querySelector('.account-add ~ [role="status"]')?.textContent).toBe(
      'Checking the token: this may take up to two minutes.',
    );
    expect(add().disabled).toBe(true);
    await act(async () => held.answer?.({ atLimit: true, resets: Date.UTC(2026, 10, 19, 15), notLetGo: null }));
    await settle();
    expect(page.querySelector('.said')?.textContent).toMatch(
      /^Added max: its token is at its usage limit, which resets in (3h 0m|2h 59m) \(\d\d-\d\d \d\d:\d\d\)\.$/,
    );
    expect(accountBox(page, 'token').value).toBe('');
    expect(accountBox(page, 'name').value).toBe('');
    expect(storedText()).not.toContain('sk-ant');
  });

  it('says the engine\'s words where a token is refused or could not be checked, and a name that is no name or is taken', async () => {
    const s = settingsSource();
    s.answer = async () => {
      throw new Error('No account was added: the service refused the token: Invalid bearer token.');
    };
    const page = draw(s.source);
    await settle();
    const add = () => button(page.querySelector('.account-add')!, 'Add');
    type(accountBox(page, 'name'), 'Max!');
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    expect(add().title).toBe('A name is small letters, digits and dashes, beginning with a letter or a digit');
    type(accountBox(page, 'name'), 'home');
    expect(add().title).toBe('An account named home is added already');
    type(accountBox(page, 'name'), 'max');
    act(() => add().click());
    await settle();
    expect(page.querySelector('.account-add ~ .failed')?.textContent).toBe(
      'Refused: No account was added: the service refused the token: Invalid bearer token.',
    );
    s.answer = async () => {
      throw new Error(
        'No account was added: the token could not be checked, so it was not kept: offline; add it again.',
      );
    };
    act(() => add().click());
    await settle();
    expect(page.querySelector('.account-add ~ [role="alert"]')?.textContent).toContain('could not be checked');
    expect(storedText()).not.toContain('sk-ant');
  });

  it('says in one line that no round runs while no account is in use, and why none can be added where none can', async () => {
    const s = settingsSource();
    const missing = '/usr/bin/security is not on this system, and no token can be kept in the login keychain';
    s.accounts = { ...fixtureAccounts(), accounts: [], inUse: null, closed: missing };
    const page = draw(s.source);
    await settle();
    expect(accountRows(page)).toEqual([]);
    expect(page.textContent).toContain("No account is in use, and no agent's round runs until one is.");
    expect(page.textContent).not.toContain('sign-in');
    type(accountBox(page, 'name'), 'max');
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    const add = button(page.querySelector('.account-add')!, 'Add');
    expect(add.disabled).toBe(true);
    expect(add.title).toBe(missing);
    expect(page.textContent).toContain(`No account can be added or taken, and no agent runs: ${missing}`);
  });

  it("says in the look of a failure that a removed account's token is still kept, and shows no limit past its reset", async () => {
    const s = settingsSource();
    const accounts = fixtureAccounts();
    const home = accounts.accounts[1];
    accounts.accounts[1] = { ...home, limit: { since: accounts.now - 7_200_000, resets: accounts.now - 1 } };
    s.accounts = accounts;
    s.answer = async () => ({ atLimit: false, resets: null, notLetGo: 'old: User interaction is not allowed.' });
    const page = draw(s.source);
    await settle();
    expect(accountRows(page)[1].children[1].textContent).not.toContain('at its limit');
    expect(accountRows(page)[1].children[1].textContent).toContain('seven_day 100%');
    act(() => button(accountRows(page)[2], 'Remove').click());
    act(() => button(accountRows(page)[2], 'Remove it').click());
    await settle();
    const said = page.querySelector('.account-add ~ [role="alert"]');
    expect(said?.className).toBe('failed');
    expect(said?.textContent).toBe(
      'Removed old, but a token is still in the keychain, and is let go of again at the next removal and as the ' +
        'engine starts: old: User interaction is not allowed.',
    );
  });
});
