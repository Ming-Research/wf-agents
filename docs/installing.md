# Installing a build of the engine

How to get the program `wf-agents` that an installation runs: for whoever installs a new build, which is the overseer,
the session outside the engine that does for the projects' architects what they cannot. It covers the one command that
installs a build; what the engine keeps of each run it makes; the files a project declares `temporary`; the GitHub App
the engine acts as on GitHub; and, at its end, what a machine of self-hosted runners needs where measurements run on it:
the gate, or the promise that only the engine dispatches there. What belongs to one machine, such as how the engine is
started again after it stops, is that installation's own and is not said here beyond what the command needs.

The program is made by the workflow `build.yml` on each push to `main`, for macOS on arm64, with the owner's page and
the flows built into it, and kept 30 days as the artifact `wf-agents-macos-arm64-<commit>`. Nothing is compiled on the
machine that installs. The program says the commit it was built from in `wf-agents --version`.

The engine needs git 2.43 or newer on the machine it runs on. The full workflow tests the engine's crates
that run git, `carry` and `carry_base`, on git 2.43.0. The engine does not check git's version at startup.
With git older than 2.41 each fetch from GitHub fails because the engine reads `git fetch --porcelain`.
To compare a protected change across main the engine uses `git merge-file` on private copies of the files.
Git 2.53.0 can abort when given object IDs directly.

The `PATH` the engine gives the agents' programs must give `python3` 3.11 or later, which scripts the agents run need;
the one macOS keeps at `/usr/bin/python3` is older.

The engine raises its own limit of open files to 10,240 as it starts, or as far as the system lets it, and says in its
log where it cannot. macOS starts a login item with a limit of 256, which about forty agents' rounds that begin together
go past. Nothing has to be set for it on the machine.

## Installing

Run `wf-agents install --data <the data directory>` with the installed program, which the command replaces. It reads
the installation's settings (`install.toml` in the data directory, or `--settings`), and takes these steps, each only if
the one before it held. Run it while the items run, without closing them first: the engine is asked to stop only once the
new program is downloaded, checked and signed, and a failure before that leaves everything running. The first three steps
change nothing, and the fourth only a file beside the installed program:

1. It asks GitHub, as the engine's GitHub App, which commit the engine's own project's main is at, and finds the run of
   `build.yml` that built it. Only a run that completed and succeeded is installed: where the head has no run yet (one is
   made within seconds of a push), it is still going, or it ended red, the command says which, with the run's address,
   and stops. It never installs the build of an earlier commit instead. It reads only what it needs of the settings (the
   engine's own project, its main branch, its repository on GitHub and the App), to find the repository and the App: a
   key that only the new program knows, one that it has dropped, or one that only it requires does not stop it here,
   since the new program's check, in step 3, has the last word on the settings. A settings format may therefore change
   between two builds without a manual crossing.
2. It downloads the run's artifact into a new directory of its own and unpacks it there, and says how long the build took
   and how big the artifact was. The program it unpacked must say, in `--version`, that it was built from that commit.
3. It runs that new program's `settings check`, which checks every flow the new program carries and that the store holds
   no work of a flow it does not carry: the settings, the flows and each project's declaration, as the engine would read
   them as it starts, and what the engine reads of GitHub and of the agents' program. It checks that the
   self-hosted machines for fast and full checks have runners online. It checks each measurement workflow
   on GitHub but leaves a machine used only for measurements to the measurement that needs it. The agents'
   accounts and the flows of the works are read from the store without changing it; where the store lacks migrations the new program has, which the
   engine applies as it starts, they are read from a copy of the store with those migrations done, made in the check's
   own temporary directory and removed with it. A fault stops the install, with the faults said, before the engine is
   touched: a fault it names would keep the new engine from starting, hold a project's works, or stop its calls.
4. It copies the new program beside the installed one and signs the copy where the settings name an identity
   ([signing](#signing-the-installed-program)). Where it cannot, it says why and stops; the engine runs on.
5. Where an engine runs on the data directory, it asks it to stop, as `wf-agents stop` does, and waits until the
   engine's process has ended. That is when the engine lets go of the lock on `engine.lock` in the data directory: the
   command waits on that lock and holds it from then on, and does not take the return of the request to stop, or the
   engine not answering, for the engine's end. It says the rounds the engine waits for, and then only each round that
   ends, so that what it says does not grow with the wait. A process that holds the directory and does not answer a
   request to stop for thirty seconds is no engine to wait for: the command says so and changes nothing; one that lets
   go of the directory meanwhile is an engine that has ended. A list of faults, or of lines a program said, is cut at
   twenty, with how many were left out. From the request until the new engine runs, no new agent round begins; the
   rounds under way and the queued merges finish first, so the items stand still for that long too.
6. With the lock held, it links the installed one as
   `<program>.before-<its commit>`, and renames the copy over the installed one, so that the path holds a whole program at
   every moment, and holds a new file: copying over the old file makes macOS kill the program at its start (exit code
   137), because it keeps a record of the old file's signature. Of the programs kept this way only the latest stays.
7. It lets go of the lock. The engine is started again by whatever starts it after it stops, which on the owner's
   machine is the login item's own restart (`KeepAlive`): that start runs the program at the path again, and one that
   comes while the command holds the lock is refused as a second engine and tried again, within ten seconds of the lock
   being let go. The command waits for the engine to answer, reads from it the commit it was built from (`GET
   /api/v1/engine/build`), and says it is the build installed, and, where no item is open in the running scope, that
   nothing runs until the owner starts it: Start on the page, or `wf-agents open --all` (run with
   `WF_AGENTS_SESSION=<name>` set, as every command that changes what runs is; see [the
   decision](../design/decisions/engine/actors.md)). Where no engine answers in time, or another build answers, it
   fails, saying so and where the kept program is. It does not roll back.

A work whose check passed a commit made as an earlier build makes it, which the new build does not land, is found by
the look at whether the commit lands, which runs between the check and the merge: it sends the work back to the check at
once, which makes the commit again on main's head and checks it, with main as it is. The work keeps the project's turn
for that check, as it does where main moves after a check. A build can be installed while works stand between a check
and a merge; it costs those works one more check.

The store is not copied by the command: the program makes a copy of the store as it first opens one that its migrations
change (`backups/before-migration-*`, the latest seven kept), and the engine keeps a copy each day. A program kept beside
the installed one cannot run on a store that a later program migrated, which refuses a store with migrations it does not
have: to go back, put the store's copy from before the migration back with the kept program.

A backup that records migrations by version number in `schema_version` needs one conversion before this engine
can open it. Open a copy once with an earlier engine that supports that version number and converts it to migration
names. Then use the converted copy with the current engine.

The settings check reads a committed snapshot and leaves the database and its directory as they were. Where SQLite
needs new working files to read the store, the check puts a copy in a temporary directory. The check can need space
for the database and its write-ahead log, plus a second copy if it needs to apply migrations. A writable engine opening
can recover a rollback journal before checking the migration record. If the store is then refused, it stays at its last
committed state. An opening that refuses the store leaves no new files beside it.

## The settings on the Settings view, and a restart from it

The engine's settings route, which the Settings view reads and writes, lists every key of `install.toml` that the
engine takes, each with the value written, the value the engine runs with where it differs, and, for a key the file
leaves out, what the engine takes for it. Six keys of a project's tables (the configuration its agents may use, the
git remote, how long to wait for GitHub to start a run, the gh program and the two direct check settings) and the signing
identity of an install (`install.signing_identity`) are the file's alone: the listing gives them as written, and a change of one is refused,
saying it is changed only in the file. A key is changed through it as the file is: its comments and layout kept,
written only where the file has not changed since it was read and its directory's git has nothing uncommitted of it, and
committed there. A key can be left out of the file again; one
the engine refuses the file without cannot. A project is added by writing its tables, its own and its GitHub table, in
one change. The project's root item, which holds its architect, is added after it on the flow `architect`; it is at the
level `items.root_level` names, which every installation sets, since the architect's rounds run on that level's model and at
its reasoning effort. Every level has both in the table of each agents' program the file names, and the engine refuses a
file that leaves one out.
The settings the engine would not start with are never written: the page checks the file as it would be with
the functions the engine's own start runs, on the flows and the files beside them the running engine holds, and refuses
the change with every fault at once; a project it would only hold is written, and the answer says which.

A save puts the file as it then stands in force in the running engine, whichever keys it changed: a model, a program's
parameters, a project's slots, the backup, a project added or taken out, and a hand edit in the file that the engine did
not run with yet. The engine takes the settings in one step of its loop, and each part of it takes them where it next
uses them: a round under way ends with the settings it began with, and the next round runs with the new. A level whose
model changed begins a new session at its next round. A project added is cared for from then on: its declaration is read
from its main branch and its main is watched. When the watch finds a new head, a merge check that already adopted an
older head stops and the same lot checks again on the new head in its turn. A project taken out stops being watched.
The declaration of a project that goes on is judged again by the new settings, from the text the engine holds, with no
start of git. Settings that leave it unusable are not put in force. A project whose repository, main branch or GitHub
repository changed is cared for as a
new one, and the other keys of a project change what its carrier does without making a new one, so that its repository
lock and the runs under way are kept. The settings of the engine's own process, the port and the data directory, are
given on the command line and are no keys; they change with a start. Accounts are the engine's own state and change at
once, as before.

The engine puts nothing in force that takes away what works that have not ended use: a project with such a work (taken
out of the file, or given another repository, main branch or GitHub repository), a level an item of such a work stands
at (taken out of the levels, or above the highest level an item may be at), or the table of an agents' program an item of such a work is pinned to. The page refuses such a save before it
writes anything, and names the works, and the engine's step refuses it again, since a work may have begun between the
two. A save that takes away the table of the program of the account in use is refused whichever works there are. Where
the file was written and the engine could not take it, the answer says that the settings are written and not in force,
and why; the listing shows the keys whose written value is not the one the engine runs, and a restart runs with the
file. The engine's start applies none of these rules: a start on a file that takes a project away leaves the works of
that project to fail each round, with the reason, as a start always has, because a start the engine refuses is seen only
in the log.

The engine's restart route, `POST /api/v1/settings/restart`, stops the engine as `wf-agents install` does. It starts no
new agent round. It finishes rounds under way and drains the existing merge queue. The system (`KeepAlive`, above) starts
it again. Where nothing starts the engine again, it only stops. The Settings view's Restart, in the line at the top of
the page, asks for it, and can be pressed with nothing waiting to be saved: it is for a file changed by hand, which the
engine then runs with from its start; it saves nothing. The route is refused, and the engine not stopped, where the file
as it stands would not start, or would take away what works that have not ended use, as a save would. The owner chooses
what is open when the engine starts again: `Held`, as every start does, closes the running scope, so that nothing runs
until the owner starts the engine (Start on the page, or `wf-agents open --all`), and `GoOn` leaves open what was open.
The choice is kept with the stop (the column `works` of `stops`), is read by the next start alone, and belongs to the
latest request; `wf-agents stop` and `wf-agents install` ask for `Held`.

## What the engine keeps of each run

Each time the engine starts and opens its store, it keeps a launch there: the time, the program as `wf-agents --version`
says it, the text of the settings file as the engine read it (a file changed by hand and not committed is kept as it
was; each distinct text once), and the version of each flow it runs. Each later time the engine puts settings in force
while it runs is kept too, in `settings_applied`, and the `applied` of a moment names the application that stood from it
on, except that what an agents' round reports of itself (its tries, its measures, its spend and its end) names the
application the round was given under, which it runs on to its end. `launches`, `launch_flows`, `launch_ends`,
`settings_applied` and `settings_texts` hold them; the schema's comments say how to read them, and `settings_texts` is
hidden from agents because the settings hold paths of the machine, so whoever reads it reads the store's file. Each
thing the engine takes for a work (each round, try, return, cost and merge) names the launch that took it, so that a row
is read to the engine that wrote it. A launch ends with its `how` and `why` kept where the engine can: the stop the
owner asked for, a signal (`TERM`, `INT`, `HUP`, as `launchctl kickstart -k` sends), a fault of the loop or of the start
after the launch was kept, and an end of the page's server. A second signal that comes before the engine has stopped
(the loop may be held in one long call) ends the program at once, with the status 128 plus the signal's number and no
end kept if the loop did not keep one. A launch that has no end, and is followed by a later launch, ended unseen: the
program was killed or the machine lost power. The latest launch may be running.

A start the engine refuses, for a fault of the settings or the flows or a data directory another engine holds, ends
before the engine runs on the store and keeps no launch: it is only in the log. The log is the engine's standard error:
each line begins with its time in UTC, and a text said again is written at most once an hour: it is counted until an hour
has passed since it was last written, and the next time it is said it is written again, with how many times it came in
between. As the engine ends in order it says how many repeats are in no line written, so that a fault that stopped
repeating before its hour was up is still counted. A panic is said the same way, its stack after it where
`RUST_BACKTRACE` asks for it. `wf-agents list` says the program the engine runs and since when; the owner's page does
not say it.

What stays by hand, and is the installation's own: starting the engine where the system does not (the command then says
`no engine answers`), and, where the overseer's rules are assembled from main and the settings (`overseer/assemble.py`),
assembling them again.

## Installing a program that has no `install` command

The program that has no command is installed by hand, once, with the same checks. Take main's head, find the run of
`build.yml` for it (`gh run list --workflow build.yml --commit <commit>`) and install only a run that completed and
succeeded; download its artifact into a new, empty directory (`gh run download <run> -n
wf-agents-macos-arm64-<commit> -D <the directory>`) and unpack it there (`tar -xf wf-agents-macos-arm64.tar`); check that
`<the directory>/wf-agents --version` ends with the commit and that `<the directory>/wf-agents settings check --data <the
data directory>` exits 0; have the engine stop (`wf-agents stop`) and wait until its process has
ended, which `wf-agents stop` does not tell; remove the installed program and copy the new one in its place; start the
engine. This section goes once the installed program has `install`.

## Signing the installed program

A build the workflow makes is signed only by its linker, with no identity of its own, so macOS takes every build for
another program and asks again for the permissions it gave the one before, such as to read a protected folder. Signed
with one identity of this machine and one identifier, every build is the same program to macOS.

1. Make the identity once: in Keychain Access, Certificate Assistant, Create a Certificate, with the Identity Type
   Self Signed Root and the Certificate Type Code Signing. `security find-identity -v -p codesigning` lists it.
2. Let `codesign` use its private key without asking at each install: open the key in Keychain Access, Access Control,
   and add `/usr/bin/codesign` (or answer Always Allow the first time it asks).
3. Name it in the installation's settings, `[install] signing_identity`.

`wf-agents install` then signs the new program with that identity and the identifier `org.ming-research.wf-agents`, and
checks the signature, before the engine is asked to stop: where it cannot, it says why, and nothing is stopped or
changed. Without the setting it installs the build unsigned and says so. The install runs as the installed program,
which may be older than the setting and then ignores it, while an older engine refuses a key it does not know: add it
after the build that reads it is installed, and the build after that is the first one signed.

`codesign` is given 300 seconds. A signing that has not ended by then was most likely waiting at the keychain's dialog:
with the machine's screen unlocked, run the install again and answer Always Allow, giving the login keychain's password.

## When a build is not there

A push to `main` that merges while the previous run is still going cancels that run, so the head's run is the one that
is never cancelled. The run of a commit that is not main's head may therefore be missing or cancelled, which is no
fault. A red run of the head is one: the commit does not build on macOS, and the work that mends it is an item.

## The agents' accounts

The agents' program runs under no credential but the accounts added on the Settings view (decision
no-default-credential). An account is a name and one of two credentials, and belongs to the agents' program the owner
picks in the form as they add it: the form picks among the programs the settings give a table of (the program of the
account in use first), and the engine checks the account with that program and says its way of getting a token or
signing in. A round runs with the program of the account it runs under: an item pinned to an account (below) runs under
that account, any other under the one account in use, whichever program either belongs to, with that program's model for
the item's level, its compact point and its prices. The accounts of every program are listed, checked for their usage,
and taken or removed on the Settings view, and taking one as the one in use changes the program the rounds run with, from
the line's next round: no setting names the program, and no restart is needed. A line whose session was begun under
another program begins a new session there, since a session belongs to its program; one whose account changes within a
program goes on with its session. A name is one account's, whichever program it belongs to. A program the settings give
no table of cannot run: an account added for it is refused as the one in use, and the engine does not start, nor does
`settings check` pass, with such an account in use.

- A token, which the form takes once and the engine keeps in the macOS login keychain: Claude's, made by
  `claude setup-token` while the browser is signed in to the account, or an OpenAI API key made on its page of API keys
  for Codex.
- A login, for a program whose sign-in has no token to paste (Codex's, to a ChatGPT plan). The form gives the command to
  run in a terminal: it makes the account's directory, `logins/<name>/` in the data directory, and signs the program in
  there (`codex login`, through the browser). Once it has run, add the account by the same name: the engine checks the
  login with a short request before it records the account. The sign-in is the file `auth.json` in that directory,
  which the program writes and renews itself; the directory links its `sessions` to the engine's, so that a session goes
  on under another account. Any agent runs as the engine's own user and can read that file, as it can read the data
  directory. Where the program says its sign-in cannot be renewed, the account's row on the Settings view shows the
  same command to run again.

A login's calls are counted in dollars at API prices, as an API key's are: a subscription does not charge by the token,
so the figure is a conversion and not what was spent. Codex's stream says nothing of the usage of an account, but a ChatGPT
plan has two usage windows, five hours and a week, which the engine reads for an account of a login: each check under
it, the owner's look included, starts the program's app-server beside its short request, with the same sign-in, and asks
it for the windows (`account/rateLimits/read`), so that the row shows them as it does Claude's. The engine reads them
again after each call made under the account, one of a fork included, by the app-server alone, with no short request and
no use of the account's quota, and at most once in five minutes for an account, so that a running account has a reading
to warn from (see below) while a long round is still under way. Calls within five minutes of a reading share it, and
Codex may show a call's use a little after it. The row and `look` say when the engine took the reading they show, and a
reading that finds what the last did moves that time, so the time shown is never more than five minutes older than the
engine's latest. A read that cannot be
made or read says why on the row and in `look`, keeps the windows and the time of the last read that found them, and the
check's finding stands: so does one whose values a window
cannot have, such as a share outside 0 to 100, a window with no length, or a reset that is not within the window's
length from now, which is how a wrong unit of the reset shows. An API key has no windows, so the row of
an account of one says the program says no usage, and the engine moves at a usage limit by the words of the failure, as
the Settings view's switch allows. Where the short request met the usage limit and the windows read name none the
service refuses, the engine takes the account as at its limit, its reset not known, and adds an observation of its own
project that names the account, once for the account while the last of them is not taken in.

Where the Settings view's switch lets the engine move at a usage limit, it checks every other account that is open to
moves with a short request, in the order they were added, and takes none until each has been checked. An account is open
to moves as it is added, and the owner marks it closed or open again in the Accounts section of the Settings view; the
engine never takes a closed account at a usage limit, though the owner may take it and the items pinned to it still run
under it. Of those found able to run it takes
the one whose usage resets first, since what an account has left unused is lost at its reset. Accounts are compared by
one window alone, the weekly one, which the agents' program says; an account whose reset is not known, as an API key's never
is, comes after those whose reset is, and accounts that reset together go in the order they were added. The engine says
each move once in `wf-agents wait`: from which account to which, why, and when the account it left resets, where that
is known. Taking an account is the owner's: the engine checks it with a short request at once, whatever its record of a
usage limit says, since the owner may have reset it, does not move on from it before that check, and keeps using it
until it reaches its limit again, after a restart too. A check that finds an account able to run ends the usage limit
that account met before the check began, at once and for every work: every round begins, none goes first and none waits
for it, and the Settings view and `wf-agents wait` say the limit no more. The look the engine takes under each account
is such a check, so an account whose usage the owner reset before the reset its record says is no longer held to it.
The engine takes it under every account as it starts, since it keeps what it heard of the accounts' usage in memory
only, and under each it has not heard of in five minutes when the owner opens the Settings view: one short request
under each account at each start. A limit otherwise lapses once a round under the account comes back.

In Settings, open Ceilings on an account to set or clear a percentage for each window the account reports.
Reaching the ceiling holds new rounds under that account and lets rounds already under way finish. The same move
switch and account eligibility apply. An account with a ceiling in force cannot be taken by the engine. A work pinned
to that account waits for it. A provider limit can still hold an account on its own.

The engine uses the current cycle's valid measured usage, with its full precision. It accepts new measurements when
the provider revises the same cycle's reset estimate by a second, and keeps an established wait through the later
observed deadline. A valid reading for the next cycle supersedes the old reading. The engine also wakes at the deadline
and looks again at the works without spending a short request for the ceiling. It keeps each configured ceiling and
its current reading across restart. A service refusal reported with that reading, whether it covers the window or
the whole account, is restored with it, and a confirmed recovery is kept as well. Clearing the last ceiling preserves
provider limits already holding dispatch, including across a restart. A failed read leaves a valid
reading in force until its deadline. With no valid reading for the current cycle, the ceiling supplies no hold
and Settings says the usage is unavailable.

The store keeps ceiling edits, the latest valid reading of each configured window, and the reason for each move
caused by a ceiling. These are in the same SQLite database as the accounts. Restoring a database backup restores
all of them as of the backup. The engine checks each saved reading's deadline at opening.

### Running an item under an account, and holding it before its merge

To compare models, two items that are the same but for their numbers each run under an account of its own, and stop
before they merge; one is then cancelled and the other let merge. The commands are the overseer's to run. Which account
an item runs under is the owner's: no act of the project's architect names an account, so a request of its `act` that
carries `account` is refused whole. The architect sets only a merge hold, with `change` (`hold_before_merge`) while the
owner has switched on that architects answer, and clears only a hold the architect of its own project set, before the
work's first merge check starts; after that it lets such a hold go by answering the hold's question:

- `wf-agents change N:account=NAME` pins item `N` to an account added under that name, whichever program it belongs to;
  `N:no-account` takes the pin away. Every round, keep-warm ping and fork of the item's work then runs under that
  account, with the program it belongs to and the model that program's table gives the item's level. The engine never
  moves such a work to another account: where the account is at its usage limit the item's work waits for it, and the
  works of other items go on. The work's wait names the account, the windows its service refuses calls in where the
  engine has read them, and when the limit resets, and `wf-agents wait` has one line for the account that names the items
  waiting for it, so that the owner or the overseer sees whether to pin them to another account or to wait for the reset.
  An account an unended item is pinned to is not removed. An item taken off its account,
  or put on another, goes on at once under the one it then runs under, and is not held for the limit of the account it
  left.
- `wf-agents change N:hold-before-merge` makes the work stop at the check before its merge, after everything before it
  has passed and before the host is asked to build or test anything. It asks the owner once, in the questions of the
  cell that implements, and waits for the answer `Let it merge`; cancelling the item merges nothing. An item that holds
  no more (`N:no-hold-before-merge`) does not withdraw a question already asked: the answer lets the work on. The
  question is asked by the check, so an item set to hold after its work's check has passed asks nothing and its work
  merges: set it before the work's check begins.
- `wf-agents change N:queue-first` puts the item's work first in its project's queue to check and merge, and
  `N:no-queue-first` takes it back; each says why, and the engine records the reason, who and when. The owner and the
  overseer set it by this command; the item's window shows it and has no control for it, and the project's architect
  has no act for it. A lot already being checked goes on, and the next list names the work first, before the works
  that wait longer, once it has come to its check: it passes every check and review as any work does. It also goes
  ahead of a work that leads the queue (below), which is listed behind it.

A login account is run in the login directory of its own program, which is `logins/<name>/`, and removing it deletes
that directory. A Codex login directory that holds a guide (`AGENTS.md`, `AGENTS.override.md`) or a file of hooks
(`hooks.json`) is refused, as the program's own directory, `profile/`, is; Codex runs without the account's skills,
plugins and connectors, its GitHub connector among them.

## The works' branches kept off the machine

Where the copies of the database are kept off the machine (`[backup]`), each hourly step also pushes to that private
repository the work branches and the kept heads of every project on GitHub, from the project's clone, under
`refs/kept/<project>/heads/work-*` and `refs/kept/<project>/wf-agents/*`, so that what a work committed outlives the
machine before it is merged. It sends only what the backup repository lacks and what the project's main, as last
fetched from GitHub, does not hold, oldest first, at most fifty references a push, since GitHub refuses a push of
hundreds. A push of which nothing was kept is halved and tried again after the others; after sixteen such pushes a
project waits for the next hour. A kept head at the same commit as its branch is not sent. So in a project that merges
with merge commits a merged work's branch is not sent, and its commits are fetched from the project's own repository;
in one that squashes, merged branches are kept too. The branches are pushed even when the database's copies failed.
Where either goes on failing, two hourly steps in a row, `wf-agents wait` has a line for it. A character of a project's name that is no letter, digit, `-` or `_` is written as `=` and
its bytes in hexadecimal. Nothing is removed or overwritten there, so a branch deleted on the machine stays, and one
made again under its name, or rewritten, is kept beside it, as `refs/kept/<project>/aside/heads/work-<n>-<name>/<commit>`. A project on no host but
the machine is not pushed, and without `[backup]` the commits of works not merged yet are on this machine only.

To put a branch back into a project's clone, fetch it from that repository and make a branch of it:

```
git -C <clone> fetch https://github.com/<owner>/<backup repository>.git refs/kept/<project>/heads/work-<n>-<name>
git -C <clone> branch work-<n>-<name> FETCH_HEAD
```

`git ls-remote <that repository> 'refs/kept/*'` lists what is kept.

## The engine's GitHub App

The engine acts on GitHub as a GitHub App of its own, never with a person's sign-in: every call it makes there, through
`gh` and through git over HTTPS, is given a token of the App's installation, and the App's calls count against a limit
of the App's own, which no person's use of GitHub shares. The table `[github_app]` of the installation's settings names
the App (`crates/carry/install.sample.toml`). It is needed where a project's repository or the copies of the database
are on GitHub, and is set up once, by the owner of the account that holds those repositories:

1. Make the App under that account (its settings, then Developer settings, then GitHub Apps), with no webhook, and
   give it these permissions: on repositories, Actions, Contents, Pull requests and Workflows read and write, Checks
   read, and Commit statuses read; on the organisation, Self-hosted runners read, so that the engine can tell whether
   a runner is online and busy, which it says of a machine's load beside the waits and jobs it keeps. Checks is read
   and write, instead, before any project enables batches or sets `publish_runs` in `[ci.full]`, which has the engine make a check run
   (the section on the lot manifest below): change it once in the App's settings, then approve the change at each
   installation.

   The engine lists a machine's runners in two lists: the repository's, and, where an organisation owns the
   repository, the organisation's. GitHub's table of the permissions an App needs (docs.github.com, REST API,
   "Permissions required for GitHub Apps") gives the repository's list (`GET /repos/{owner}/{repo}/actions/runners`)
   the repository permission Administration, read, and the organisation's list (`GET /orgs/{org}/actions/runners`) the
   organisation permission Self-hosted runners, read. The list above gives the App the second and not the first, so the
   repository's list is expected to be refused. That is from the table and has not yet been confirmed by a real
   listing: `wf-agents settings check` reads both lists as the App and prints, for each list that cannot be read, whose
   it is and GitHub's own words.

   Where a list cannot be read, the engine counts the runners of the lists it can read as at least that many, and does
   not take a machine whose idle runners it cannot count as having one: a fast request goes to the next machine its
   workflow may run on. It says the lists it cannot read once, in an observation of the engine's own, and says them
   again, once the observation is taken in, only for a list that observation did not name. To read the repository's
   list, give the App the repository permission Administration, read, and approve it again for the installation.
2. Install it on the account, for every repository the engine reaches: each project's, and the one the copies are kept
   in.
3. Make a private key on the App's page, and keep the file on the machine the engine runs on, readable by the user the
   engine runs as alone (`chmod 600`).
4. Write the table into the settings: `app_id`, the App ID the App's page shows; `installation_id`, the number that
   ends the address of the installation's page; and `private_key`, the key's path written out whole.

The engine needs `openssl` and `curl` on its `PATH`. `openssl` signs a token with the key, which the engine itself never
reads. `curl` sends that token to GitHub for a token of the installation, since GitHub takes it only in the header
`Authorization: Bearer`, and `gh` sends a token as `Authorization: token`. The engine does not start where a project or
the copies are on GitHub and the settings name no App, or where the key cannot be read. Where GitHub then gives no
token, each call fails saying why, and no other credential is tried.

## Who every commit is by

Every commit of the works is by one identity, the table `[commits]` of the installation's settings, as author and as
committer (`crates/carry/install.sample.toml`): the engine does not start without it, nor with a name or an email git
would not write as it is, as no commit would ever be by it. The engine gives every agents' round its git's
`GIT_AUTHOR_NAME`, `GIT_AUTHOR_EMAIL`, `GIT_COMMITTER_NAME` and `GIT_COMMITTER_EMAIL`, which no git configuration and no
`-c` overrides, and makes its own commits by it: its merge of main into a work's branch, its commit of the lock files,
the commit the check before a work's merge makes for that merge to land on main, and a local project's merge into main
where its flow has no check. The end of every round of a
line that may change the work reads who made each commit of the work's branch that main does not hold, and sends the
return back where one is by another. Before it pushes a commit to GitHub, or merges a branch into a local main, the
engine refuses one that holds such a commit. The engine's git reads each commit as it is stored, never through a
replacement (`git replace`), so what it reads of a commit is what a push sends.

The engine lands a work's merge on main itself, and what lands is the commit the check before the merge judged. The
check makes it outside the work's branch: main's head is its parent, the work's head is its second parent where the
project merges by `merge` or the repository is local, and its tree is the two merged.

When the engine moves a checked-out local main forward to a fetched head, to a checked commit or to the last commit of a
lot, it does so by the update described below, not by `git merge --ff-only`. Main becomes exactly that commit: no merge
commit is made, whatever `branch.<main>.mergeOptions` or `pull.twohead` of the repository name (`-s subtree` and `-s
ours` make Git merge where a fast-forward was asked), and the repository's merge settings are not read. The update
refuses an ignored file or directory in the way, a checkout that is not on the main branch at the commit the move was
prepared at, a changed setting or rules file, and a cherry-pick under way, and leaves main, the index and the files as
they were. After a GitHub fetch, the engine then uses the fetched head and logs the reason; where its looks at your main
then fail for five minutes, on the same checkout and head, it also leaves an observation of the engine that says how far
behind your main is, why, and how to clear it. In a local repository, the merge reports the reason for each checked work
that was to land, and a lot lands whole or not at all. A submodule of your checkout is not part of what the engine asks
to be committed: one that stands at another commit than the index records, or holds changes of its own, does not stop a
move, and its files are left as they are; a record of a submodule that you staged against `HEAD` does stop it. Where a
move stops with the engine unable to tell what it did, the reservation `index.lock` is left as described below, with a
directory `wf-agents-advance` in the repository's git directory, and a GitHub project's follow of main says so in the
engine's log and at once in an observation of the engine.

For a local project whose flow has no check, the engine makes the merge commit in a temporary Git repository of its
own, beside the work's worktree, which reads the project's objects and nothing else of it. That repository is given
the settings the owner's checkout reads for a merge: the rename and normalization settings, the default and the
named merge drivers and filters that `allowed_config` lets through, the settings of line endings and of the file system, the attributes files (`info/attributes`, `core.attributesFile`
and the local `.gitattributes` files that Git ignores or does not track) and the sparse checkout selection. It reads
no system or global configuration, and nothing the owner's checkout did not lend it. The merge commit is made there and
only the objects it made are given to the project; the local attributes files are in no commit and no object of the
project. The merge is worked out with the work's side first, as the check before a merge works
it out, so of a file merged by `union` the work's lines stand above main's; main stays the commit's first parent. An
option only `git merge` reads, such as the main branch's merge options or the two-head strategy, has no effect.

The engine then puts the merge commit into the checkout in one update, which every move of a checked-out main uses
(a move to a commit that is made already is prepared in a temporary repository in the repository's git directory, with
the same settings and no merge). It reserves the index by making `index.lock`,
never replacing one that is there; has Git prepare the change of the main branch from the commit the merge was made on
to the merge commit, which also refuses while a cherry-pick is under way and sets `ORIG_HEAD`; reads the checkout, the
settings and the files again; and writes the files with Git's own refusal to overwrite ignored files, to a copy of the
index that replaces the index only afterwards. If the main branch, the checkout, a setting or a rules file changed since
the merge was made, the update stops before it writes anything and a retry makes the merge again. When an ignored
file or its directory is in the way, Git names the path and the engine leaves main, the index and every file as they
were; move the obstruction before retrying. The merge keeps the sparse selection of a sparse checkout and a split
index, and, as Git's own merge does, leaves the files of a submodule as they are: where the merge moved its commit, the
index holds the new commit and `git status` shows the submodule with new commits. If the merge already landed, a retry
finds that commit.

Git cannot write files and move a branch as one act. If the update stops where the engine cannot tell what it did (the
engine stopped, a command was lost or timed out, a write failed after it began), it changes nothing more: the work waits
for you, with what was done, where the branch and `ORIG_HEAD` stand, and what it left. It leaves the reservation
`index.lock`, whose content names the work and the merge commit, the index it was writing next to your index
(`index.wf-agents-pending`, with the lock Git made for it), possibly a lock Git itself left on a reference
(`HEAD.lock`, `ORIG_HEAD.lock`, `CHERRY_PICK_HEAD.lock` or the lock of the main branch, which Git names where it finds
one), and the temporary repository. Look at the checkout with `git status`; when it is as you want it and no Git
command runs there, remove the reservation, and the engine goes on: it takes away the index it was writing and its
lock, and takes the merge for landed if main holds it, and otherwise makes it again. It never undoes or finishes such
an update itself, and it takes away the temporary repository, and the reservation if it is its own and the merge
landed, only when the update is known to be over.

The commit of a work's lock files (`"lock": true` in a request of `run_tests`) is taken into the work's own worktree by
the same update, with the work's branch in place of main: the branch becomes exactly that commit, whatever
`branch.<the work's branch>.mergeOptions` or `pull.twohead` of the repository name, and a file the worktree ignores is
never overwritten; the request is refused, saying the file, with the branch, the index and the file as they were. The
update is prepared in the work's own directory beside its worktree (`<worktree>.check`), which the work's end takes
away. Where it stops with the engine unable to tell what it did, the request's answer tells the agent, who owns the
worktree, what it left (the reservation `index.lock` of the worktree's index among it) and what to look at, and the
requests for the lock files after it are refused with the same words until the reservation is removed.

The check before a merge gives the runs it asks the fast workflow for no time budget (`ci.fast.budget_input`), so that
a test the workflow refuses to an agent for its time can run there. A test a fast workflow will not run it writes in its
results as skipped, with why, and never as a failure, which would say the code was judged; the reason is said to the one
who asked. A project whose `budget_input` is empty gives no run a budget. A failed test the fast workflow then skips is
judged on main's head: by its own result there where the records hold one, and otherwise by running there the full
workflows that reported it. The work is held where it fails on main's head and fails where it passes there; where that
run does not judge it, the work fails without saying that main passes it. Whether it was flaky is not judged.

A project may let several works be checked and merged together, as a lot (`lot_most` of `[pull_request]`, 1 where left
out): the works put first in the queue, then those that have waited longest for the project's turn, each told the list. Each work's commit
is made on the commit of the work before it, the first on main, and the full workflows run on the last commit alone,
under the last work. Green, every work passes, and one push lands them all: main to the last commit and, for a squash,
each pull request's branch to its own commit. Red on main too, every work waits for main: the tests and checks that
failed are run on main's head, and so is a full workflow that failed twice on the last commit with no failed test of
its own to explain it. Otherwise the commits before the last are judged until the first that fails is found, each
running what failed on the last commit: the tests and checks the fast workflow runs by name (with the guards of defaults
it runs beside a test it names), or the full workflows that failed, and the whole check only where that cannot tell, as
for a test skipped there. On GitHub all of them are judged at the same time, and the search ends as soon as the answers
in settle which work is sent back: every commit it may still be is judged. The runs of the other steps are then
cancelled and their branches deleted. A local repository judges one at a time, halving. Where the answers contradict one
another, as a flaky test's may, a commit that passes clears those before it: of the commits judged, the work sent back is
that of the first that fails after the last that passes, the last commit where none does. A pass that would come only
after the search has ended clears nothing, and halving judges only some of the commits, so where the answers contradict
one another GitHub and a local repository may send back different works. Only that work is sent back.

On GitHub the check does not wait for every full workflow to end before it judges the last commit. A full workflow has
shown a failure once one of its jobs has failed, or its run has ended with a failed test or results that cannot be read.
Once each that has shown one has ended, run again included, the engine judges the commit by what has ended, as above:
failed tests run again, and main's head is read. Where the commit fails by that, the full runs that have shown no failure
are cancelled, and so is the run started early that the check waits for, the verdict says which workflows came to no
result, and the search starts. A commit found failed so stays failed: a workflow that has shown a
failure since is still waited for and judged, and nothing it comes to passes the commit. Where the commit passes or is
held by that first judging, nothing is cancelled. A reading of main's head and the check of a waiting work before its
turn run to their end, and so does a step of the search that runs what failed alone, unless the search ends without it.

A check stopped because its lot's list now names other works cancels the runs of the whole check it asked for, and so
does one that fails its work on a followed run. One stopped for any other reason, as by an engine that stops, keeps them
for the round given again.

The works before it in the list land without being checked again where the whole check passes the last of their commits.
On GitHub the engine asks for that check only where full workflows failed the lot's last commit, so that the search ran
them on that commit, and each other full workflow took less on the lot's last commit than the longest of those that
failed took on that commit: it runs the first checks and the other full workflows, reading the search's runs, and runs
none of them again for the time its tests took. A full workflow with no result on the lot's last commit, as one
cancelled once the lot had failed, is taken for the longer of what it usually takes, the median of its times in the
project's latest merged checks, as many as a history is judged by, and what a run of it had run there, a run started
early included; where fewer merged checks have it, the works before are checked again. The works behind wait as long as
the check of the works before takes, which the engine does not limit: longer than estimated where its runs are slower,
or where those works made a workflow slower and it had not run as long as what failed when it was cancelled, and for
nothing where that check does not pass and the works are then checked again. A local repository ran its whole command on
the commit already. The failing work hands in once their merge is on main, and the works after it, or all the others
where nothing lands, are checked again in a new list, written once no merge of the old one is under way. A work whose
branch merges into main but not onto the works before it leaves the lot and waits for a list of its own. The works of a
lot are checked together: where one work's check is to run again while another work of the lot is past its own, the
engine writes the same list into each work again, which checks every work of the lot again.

Where the flow has a `[merge_first]` table, a work that main keeps sending back leads the merge queue: once its content
is done and main has failed to merge into its branch the table's number of times, it heads the next lot it waits for,
after works put first by hand, with the other waiting works behind it. It holds no work back: while it is not waiting for
the turn, the others are checked and merged as usual. Of several such works, the one that reached the number first comes
first. The lot that has the turn finishes.

A normal stop and a close of the running scope let works already in line finish their checks and merge into main. A
work that needs an agent or a person gives way. No check or approval is skipped. A work paused by the engine releases
its place once its current round ends, and the works of its lot can then proceed without it. A work put on hold or left
outside the running scope while in the queue keeps its place: it is checked and merges. One not yet in the queue does
not join it. If the group changes, the engine checks the new list before merging.

On GitHub the check pushes each commit it judges to a branch of
the engine's own, `wf-check/<the work's branch>/run/<run>`, runs the full workflows there, and deletes the branch once it
has the verdict; each step of a search pushes its commit to a branch beside it, `…/run/<run>-<its place in the list>`,
and runs there what failed; a workflow of the project that runs on every push runs on that
branch too, as on the `wf-try/…` branches of `run_tests`. The merge pushes that very commit
to main, never forced, only while main's head is still its parent, and, for a squash, to the pull request's branch in
the same push, so that GitHub shows the pull request merged. A pull request still open once the merge landed is
closed, saying the commit. A project merges by `squash` or `merge` (`wf-agents.toml`, `[pull_request]`); `rebase` is
refused.

A GitHub project can run the checks of its batch item on a machine the installation reaches over ssh.
Set `ssh` and `slots` in `[projects.<name>.github.direct]` and declare `ci.fast.direct` on main.
Name the full workflows the machine can run whole in `[ci.full.whole]`. Every work's own checks run on GitHub.
[Direct checks](fast-checks.md#direct-checks) gives the setup, the command and its result.
Keep the fast workflow available for mixed requests, connection failures and the checks before a merge.

A `run_tests` call that names a push-started workflow keeps its `wf-try/…` branch until the work ends. A retry
reads the commit already at that branch, even if the local reference now points to a different commit. If the push
cannot create the branch, the engine checks it again and uses its commit if it exists.

A project may name checks of its fast workflow that the check runs first, beside the full workflows
(`first_checks` of `[ci.full]`, each one of `ci.fast.checks`, such as `["static", "proof"]`): the fast workflow runs them
by name on the same commit as the full workflows start. Once one of them fails, the engine cancels the full runs that go
on, runs what failed again on the commit and on main's head, and fails or holds the work by that (where the results mark
the failure `type="recurs"`, which says the same commit fails again, only on main's head); where it passes when
run again, each full run that was cancelled is asked for anew, a full run that had ended stands, and they judge the
commit. A project that names none runs the full workflows alone.

A project that checks a lot's works individually can name one workflow input with `lot_input` in `[ci]`. First add
that name as an optional string input to `workflow_dispatch` in the fast and every full workflow on main. Then set
`lot_input` in the declaration. Choose a name distinct from every other engine input in those workflows, ignoring
letter case. A lot of one uses the same contract. A project can adopt it before raising `lot_most`.

The input is a JSON object with `manifest` and `sha256`. To verify `sha256`, encode `manifest` as compact UTF-8 JSON
with no trailing newline, in the following order, and calculate the lowercase hexadecimal SHA-256 of those bytes.

- `version` is the integer `1`.
- `base` is the original main commit.
- `works` is an array in landing order. Each object contains `work`, `item`, `head` and `commit`, in that order.
  `work` and `item` are decimal integers, `head` is the original branch head, and `commit` is the synthetic commit
  the engine made to land. Each synthetic commit's first parent is `base` or the preceding entry's `commit`.
- `tail` is the last entry's `commit` and must match the checked out commit.

In a batch each work's `commit` is its merge commit on the batch's branch, with parents the entry before and `head`. After
the works come the repairs, each an entry with the batch item's number whose `commit` has one parent, the entry before,
which is also its `head`. There can be several. A merge of main made after the works is an entry of the same number
whose `head` is the commit of main merged, the second parent.

Commit IDs are full lowercase hexadecimal strings. A search of an earlier commit gets only the entries through
that commit, with their own `tail` and digest. The check uses one declaration for the tail and its searches. GitHub
loads the workflow files from main at dispatch. Main comparisons, tool requests and measurements omit the input.
Keep the complete [dispatch inputs](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_dispatch)
within 25 keys and 65,535 characters in compact JSON.

### Using the merge queue

Install the `batch` flow alongside `engineer`. Add one item on it, first under the project's architect item
(`wf-agents add --under <item> --flow batch`, then `wf-agents order <batch item> --under <item> --first`), and set
`batches = true` in the project's existing `[pull_request]` table. The setting defaults to false. The item opens,
closes and holds as every item under the architect's does. It never ends, and nothing waits for its end.
The engine reads old flows that say `root = true` as the architect's. New flows name the role explicitly.

Before switching a GitHub project, provide the lot manifest input and allow the App to publish check runs. Teach
the project's manifest reader the form below. Until the project's
push workflow verifies the published record it must keep checking main. Local projects use the local whole check.
The switch drains the lot in progress. It is one way for a running queue. Holding the batch item stops new
batches while works can still queue. Without a batch item the project continues to use lots.
To return to lots, [drain and retire the queue](direct-checks-and-batches.md#moving-over) before restarting.

### Starting the next lot's slowest check early

A project whose lots wait long for one workflow may name it in `ahead` of `[ci.full]`, a list of names each also in
`ci.full.workflows`, such as `ahead = ["proof.yml"]`. As a lot is given the turn, the engine makes throw-away commits of
the works checked now and then of those that would be checked next, and starts the named workflows on the last, never
waiting for them. The check of the next lot waits for such a run, where it is of the same tree of main and the same works
at the same heads, before it asks for its own run of that workflow; its other workflows start at once. The verdict comes
from the check's own runs alone, so the early run is worth naming only for a workflow whose own run is much faster where
an earlier run of the same tree left a build behind.

The early run is cancelled where what is checked next is no longer what it was made of. One whose work was sent back,
paused or cancelled may run to its end. Each workflow is started on its own, so one that fails stops no other. A start
or a look that fails is said in the work's record and on its page, is not tried again and holds nothing: the check then
runs as it would have without it. A start that got no answer may have been taken, so the check waits for it as for a
run, at most the time a run takes to be listed. A work that comes to wait for the
turn after a lot was given it is in no early run. The workflow receives the same inputs as a run of the check, and the
commit is pushed to `wf-check/<branch>/ahead`.

### Checking a lot's earlier commits as its check begins

A project whose failed lots wait long for the search to run one workflow again may name it in `earlier_commits` of
`[ci.full]`, a list of names each also in `ci.full.workflows`:

```toml
[ci.full]
earlier_commits = ["proof.yml"]
```

As the check of a lot begins, the engine pushes each commit before the last to the branch the search would judge it on,
`wf-check/<branch>/run/<run>-<place>`, all in one push, and asks for each named workflow on each of them, with the calls
and inputs of the search's runs. It waits for none. Where the named workflow fails the last commit, the search finds
these runs and asks for no second one. The runs that are still going and that no step needs are cancelled: all of them
where the lot passes, is held, or fails otherwise than by whole workflows; those of the other workflows where it fails by
workflows. After a lot's failure is confirmed, the next lookup can start while an earlier cancellation request is
awaiting its reply. Lookups of the same workflow and branch still run one at a time. The search starts after cleanup
finishes. Time queued behind another listing does not count against the time allowed for a rerun attempt to appear.
The engine does not wait for these jobs to end, so a run GitHub does not list yet may go on to its end.
Once the last commit has its verdict, no more are asked for. A run that cannot be started is said beside the lot's
verdict and changes nothing of it.

The setting costs runners' time: each lot of N works asks for up to N - 1 more runs of each named workflow. Removing it
stops that. `research/lot-prefix-checks-replayed.md` holds what it saved and cost on a replay of past lots.

While the last commit is being checked, the engine also reads these earlier results from the workflow lists it already
fetches. If every named workflow has passed on each commit through a prefix and a named workflow has failed on its
next commit, which must also precede the last, the engine starts the prefix's first checks and remaining full workflows.
Only one prefix per lot can start this way, including after a restart. An incomplete or ambiguous result gives no
signal.

The tail verdict and the search still decide which prefix can be checked in full. If that check needs an early run,
it can use it only when the commit and all dispatch inputs match. A definite dispatch refusal leaves the formal
check to start normally. A matching dispatch with an uncertain outcome uses the original discovery limit, and an
unresolved request can hold the formal check as it would any other dispatch. The prefix round keeps the outcome
of its sent requests before ending. The tail and search do not wait for them.
For a job rerun in an adopted run, the check saves GitHub's acknowledgement before using the later attempt. An
attempt number alone cannot settle an unacknowledged request, even after a restart. If the check switches to its
ordinary request, it reads any run already present before deciding whether to dispatch another.

If the guessed prefix does not need the checks, they can use runners without advancing the merge. The replay in
`research/lot-prefix-completion.md` shows the overlap and the queue cost that could erase it.

### Checking waiting works before their turn

A project whose waiting works often fail on a main that moved may name, in `precheck` of `[ci.full]`, full workflows to
run on each work that waits, with `precheck_most`, how many works at once:

```toml
[ci.full]
precheck = ["proof.yml"]
precheck_most = 8
```

Each name must also be in `ci.full.workflows`, and `precheck_most` is required and at least 1. While a lot is checked,
the engine makes throw-away commits of the lot's works and of one waiting work on top, and runs the named workflows on
the last, judged as the check of a lot of one work is. A work that fails is sent back with what failed, once the works
beneath it have landed. Where they do not land, it is run again on main alone, and sent back only if it fails there too.
A failure main has as well sends nothing back. A pass lets no work skip its check. Each lot checked costs at most one
run of each named workflow for each waiting work, more where a failed job is run again.

A work may take the turn while its run goes on. Where the works beneath it have landed with the heads it was checked
on, or it was checked on main alone, the run is not cancelled: the check of the work follows it, reading the same runs
and asking for no first run again. Where the followed run fails before the whole check of the lot's last commit does,
the work is sent back and the others are checked again in a new list. Where the whole check fails first, the search for
the work that fails decides, and where the work lands the followed runs are cancelled. A followed run counts among the
`precheck_most` checked at once. Where the works beneath have not landed, the run is cancelled and the work is checked
as usual. On a local repository nothing is followed.

The commits of a run are made on the head of main the engine read since the last work of the project landed, so no run
is asked before that read.

### Telling the kind of each full run

A project whose full workflows must tell their runs apart may name, in `kind_input` of `[ci.full]`, an input that each full
workflow takes. Each dispatch of a full workflow then carries that input, given one of three values. A precheck's runs go
only to the workflows of `ci.full.precheck`, and an early start's only to those of `ci.full.ahead`; the other runs go to the
workflows they went to before:

- `check`: a formal check, a run of the full workflows on main's head, or a step of the search for a failed lot, those
  asked for as the lot's check begins (`earlier_commits`) included.
- `precheck`: a run on a work waiting for its turn, from `precheck`.
- `ahead`: a run started early for the lot after the one that has the turn, from `ahead`.

Each workflow declares the input in its own file, with `check` as its default, and `wf-agents.toml` names it:

```yaml
on:
  workflow_dispatch:
    inputs:
      kind:
        type: string
        default: check
```

```toml
[ci.full]
kind_input = "kind"
```

The default only matters for a dispatch made by hand: the engine always gives the value. The name is one or more ASCII
letters, digits, `_` or `-`; the engine checks no more than that, and GitHub's own rule for input names is what a start
refused for a name it does not take shows. It must not be the name of another input the full workflows take (`runner_input`, `commit_input`,
`call_input`, `test_stop_input`, `work_input`) or of `lot_input`, letter case aside; the declaration is refused otherwise.

The engine sends the input with every dispatch of a full workflow and reads no workflow file. A workflow that does not
declare the input is sent it all the same. GitHub's answer to such an input is not checked here: GitHub either refuses
the dispatch, which then fails as any refused dispatch does, or ignores the input, and then that workflow's runs carry no
kind. The fast workflow and the runs of `run_tests` never carry it. A project that names no `kind_input` dispatches its
full workflows with the inputs it had before.

### Recovering an unlisted merge check run

The engine asks GitHub for the run ID when it dispatches a merge check workflow. It saves a usable ID from the response
before following the run. Waiting, recovery and cancellation use that ID, including when a queued run has no jobs and
its display title only gives the workflow name.

When no usable receipt was saved, the engine looks for the original call in the display titles of dispatches of the
workflow on the dispatch branch. It excludes earlier known IDs and requires one distinct eligible match. If the recent
list has none, the check makes a dated lookup at the original discovery deadline and also requires the list to be
complete. The engine saves the confirmed ID and uses it on subsequent reads. The dispatch branch's commit and the time
of a run do not establish its ownership. A resumed check keeps its original discovery limit and follows the runner
recorded at dispatch without waiting for new placement.

A complete dated lookup with no match ends that workflow's lookup and can interrupt workflows waiting to dispatch.
If another running check finishes while the round is still waiting and the missing run would cause a pause, the engine
uses any confirmation saved meanwhile. If none was saved, it checks the same dated window once more without adding a wait.
Once the engine knows which run belongs to the dispatch, it follows that run and keeps the other results. The engine
completes any required checks that were interrupted before it can report a pass. A decisive failure may make those
checks unnecessary.

Older records read the discovery limit from the settings in force when the dispatch was kept and the runner from the
workflow's title. When those settings are unavailable, the engine says that any dated lookup will use the current
discovery limit. If the lookup finds several eligible runs, GitHub reports more runs than it supplied, or no match is
found and there is no further lookup, the engine explains the outcome when it pauses for the missing run. If GitHub is
temporarily unreadable, the existing retry rules apply to the check and it reuses the original dispatch.

If GitHub answers 404 to a read of a resource the check has evidence exists, the round ends and retries after a wait.
Examples include a run named in a dispatch receipt and an artifact named in a listing. After eight retries with no
success, the work pauses. The reason gives the method, safe resource path and HTTP status. It omits query values,
signed download addresses and unrecognized response text.

If a first check fails or a verdict is already certain, the check can proceed with its verdict and report any dispatch
it could not confirm for cancellation. When several candidates match an outstanding dispatch, cleanup can still cancel
previously identified runs.

A cancellation response acknowledges the request. A run that completes during cancellation supplies its actual result.
Only a confirmed terminal cancellation can make that run eligible for the existing redispatch rules.

### Reusing runs after a merge check is let on

A pause gives up the merge turn. The next formal check can recover runs from the immediately preceding interrupted
formal check, including after a precheck or an engine restart. It compares the base, ordered works and heads, and
rebuilds the lot's commits with their original dates. It uses the earlier dispatches only if the rebuilt commits match.
A completed or superseding formal check ends the lookup.

The check matches each dispatch's workflow, source revision, role and effective inputs. A retry with matching inputs
uses the original call and its discovery records. Different inputs name a separate call. Older records still support
the recovery they supported within a single check. A new check verifies the workflow afresh when those records cannot
establish a match. When a matching dispatch has no receipt, the check first uses the original discovery window and
keeps a unique match. An unresolved or ambiguous match follows the usual wait and pause rules.

Opening a work rebuilds its in-memory index from the operation journal. A formal check uses that index to
find the dispatches for the candidate, workflow and inputs it is judging. Confirmed bindings for other
inputs remain available if the settings change back.

The new check reads the matching run's jobs and results again. A receipt, saved timing or precheck supplies no formal
verdict. A confirmed first attempt can be reused. An unproven archive from a later attempt requires fresh verification.
If only the summary job of an adopted run failed and its archive is needed, the check dispatches that workflow afresh.
A check's own dispatches keep the existing summary-only rerun rule.

Only the check that owns a dispatch may request cleanup. It checks the observed attempt before cancelling an adopted
run. GitHub accepts the run ID alone, so a rerun started independently after that read can race the cancellation.

### The runs a lot's check was judged by

A project whose own check on main is to skip what the engine's check ran already can have the engine record, for each
lot whose check passed, which runs of the full workflows judged its last commit. It sets `publish_runs = true` in
`[ci.full]`, which needs `lot_input` in `[ci]`: the record names the manifest the full workflows were given, which a
reader compares with the one each run holds, and the declaration is refused where `lot_input` is missing. The engine's
GitHub App needs the permission Checks at read and write first (the section on the App above). Where it does not have
it, the first lot that passes fails its round with GitHub's refusal and the permission it names, and does not merge.
A project that does not set the key gets no call and no change.

Once the whole check passes the lot's last commit, and before the check's branch is deleted, the engine makes one check
run on that commit as its App: named `wf-agents check`, completed, `success`, with a summary that links each run and the
record in its text (`output.text`). Nothing else is written: no tag, no trailer on the commit, which would change the
commit the check judged. A step of the search for the first commit that fails records nothing, nor does a tail that
failed or is held. A round the engine tries again finds the check run it made, of the same text, and makes no second.
A tail that passed and then did not land keeps its check run, which no push to main has as its head, so none reads it.
The words are in `flow/agents/acts/check.toml`, `[record]`.

The text is compact JSON, in this order: `version` (1); `manifest`, exactly as the runs were given it; `sha256`, its
digest; and `runs`, one `{"workflow", "run", "attempt"}` for each full workflow, in the order the declaration lists
them, each the run the check read last of that workflow, which is the run again where the check ran it again (for a job
nothing explains, or for the time its tests took; where only the job that sums up the others did not pass, the same run,
read at its next attempt), and `attempt` the one GitHub gave when the engine read the run. A run
for which GitHub gave no attempt fails the round, with no check run. For the lot of research/lot-check-runs.md, with
the runs `full.yml` 7 attempt 1 and `proof.yml` 8 attempt 2, it is this one line:

```json
{"version":1,"manifest":{"version":1,"base":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","works":[{"work":31,"item":71,"head":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","commit":"1111111111111111111111111111111111111111"},{"work":12,"item":52,"head":"cccccccccccccccccccccccccccccccccccccccc","commit":"2222222222222222222222222222222222222222"}],"tail":"2222222222222222222222222222222222222222"},"sha256":"99bc03033b2e830d5d43671290c759bdaed15e2566ebaf6d831de861d81f24ed","runs":[{"workflow":"full.yml","run":7,"attempt":1},{"workflow":"proof.yml","run":8,"attempt":2}]}
```

A reader, such as a project's check on main, takes a record as true only where each of these holds, and otherwise runs
the checks as if there were none: a missing record, a conflict, a late read and a mismatch are the same.

1. On the head the push to main gives, exactly one check run of that name that the engine's App made (the list of a
   commit's check runs takes `check_name`, `app_id` and `filter=all`). GitHub records which App made a check run and
   nobody else can set it, so no rule about who may write is needed. The reader's workflow needs `checks: read`.
2. Its text parses as above, `manifest.tail` is the head, and `sha256` is the SHA-256 of the compact JSON of `manifest`.
3. For each workflow the declaration lists, one entry of `runs` names it, and `/actions/runs/{run}/attempts/{attempt}`
   says the run is of that workflow's file, was started by `workflow_dispatch`, by the engine's App, and concluded
   `success`. The commit and digest that attempt checked are read from its own artifact, never from the list of the
   run's artifacts, which is per run and not per attempt: the project's workflows check `lot_input` against their
   checkout and name the attempt in what they upload.

A tail the check judged passing where a full workflow's run failed tests that the fast workflow then ran by name and
passed names that run, which did not succeed, so a reader finds no success there and checks. The runs of `first_checks`
are not listed. A workflow of the project that runs `on: check_run` runs when the engine makes the check run.

On each project's repository, a rule of main that only pull requests or passing checks may change it, kept by branch
protection or by a ruleset, refuses that push: give the engine's GitHub App the right to bypass each such rule. A rule
that main takes only signed commits refuses it whatever the bypass, as the engine signs no commit. GitHub's answer to a
refused push is said to the owner.

A pull request the engine did not open is not merged with GitHub's button or `gh pr merge`: the commit those make is
GitHub's, committed by `GitHub <noreply@github.com>`. Merge it on the machine, by the identity, and push main.

GitHub refuses a push by who made its commits only on GitHub Enterprise. Elsewhere, the System view's tile `Commits not
by the identity` and `wf-agents system` list each commit a project's main holds, by any parent, that is not by the
identity and that came into main from the time the commits outside the flow are counted from, however long before it
was made: one that came in by GitHub's own merge, an edit on GitHub's site, or a push from elsewhere.

The install that first brings this to an engine that ran without it is made in this order, so that no work is sent back
for a commit no agent made:

1. Stop the engine.
2. In each project's repository, rewrite every commit main, the works' branches and the engine's references
   (`refs/wf-agents/*`) hold that is not by the identity, as author and committer, with a tool that rewrites them and
   writes the map of each commit's old name to its new one, such as `git filter-repo`. Put each commit name the store
   holds through that map.
3. Force-push main and each work's branch GitHub holds. Where a rule of main refuses a forced push, lift it for that
   push and put it back.
4. Check, in each project's repository after a fetch, that `git log --all --format='%an <%ae>|%cn <%ce>' | sort -u`
   gives the identity alone.
5. Write `[commits]` into the settings, and start the new engine.

## Files a project declares temporary

A project's `wf-agents.toml` can name files that a work makes for a trial and that must never merge. They go in the
`temporary` list of the `[protected]` table:

```toml
[protected]
paths = [".github/workflows/", "wf-agents.toml"]
temporary = [".github/workflows/tmp-*"]
```

Each entry ends in one `*`. The text before the `*` is the start of a file's name, and it must lie under a directory
named in `paths`. The `*` stands for the rest of the name, which may not contain `/`: `.github/workflows/tmp-*` matches
`.github/workflows/tmp-a.yml`, and not `.github/workflows/tmp-x/a.yml`. An entry that breaks these rules makes the whole
`wf-agents.toml` unusable.

A file that a work holds is never asked about and never merges. While the work holds one, the check before its merge
fails and names each such file. Deleting a file that main holds is a change like any other, and is asked about.

What happens when the declaration cannot be used depends on when the engine sees it:

- If main gains an unusable `wf-agents.toml` while the engine runs, the engine keeps the last declaration it could use,
  and says why main's cannot be used.
- If the engine starts while main already holds one, the project is held: its works do not advance. Once main holds a
  usable declaration, restart the engine; the project is not carried again before then. Changing the project's
  repository, main branch or GitHub repository in the settings is no way round this: that makes another project, which
  runs on the new repository or branch.

## A machine only the engine dispatches to

A self-hosted machine whose every job the engine dispatches, and which no push, schedule, pull request or hand ever puts
a job on, can be named in the settings, once, for every project, at the top of the file:

```toml
[machines]
engine_only = ["nuc"]
```

Each name is the label of the machine's runners that some project's `github.runners` lists. The settings are refused,
saying which, where a name is no such label, is `github` or is written twice. The promise is the owner's to keep: the
engine cannot tell a job it did not dispatch from one it did until the job runs.

On such a machine the engine does what the gate does elsewhere, and no job waits at a gate:

- Each run of a workflow a project declares on the machine (`ci.fast`, `ci.full`, `ci.measure.<name>`, each with its
  `runners`, in the order of preference) is placed by the engine and given the machine as its input `runner`; the
  workflow's `runs-on` and its `run-name` use that input. A project's declaration puts a machine on the list only if its
  workflows take the input.
- The engine places a run on the machine where the work's build is, if that machine is known to have an idle runner,
  else on the first machine declared that is, else, where none is known to, on the machine of the build, where it waits
  for a runner. A machine whose runners cannot be counted is not known to have an idle runner, and a runner that does not
  say whether it is busy is not counted idle. GitHub's own machines (`github`) keep no build between runs and have no
  limit, so a work whose latest run was there has no build machine, and its next run goes to the first machine declared
  that is known to have an idle runner. Each placement and why is kept
  with the run's reading (`timed.picked_machine`, `timed.picked_why`).
- A slice waiting for its turn keeps new ordinary runs off the machine while its work can go on. The slice waits for
  the runs already placed there to end and its runners to be idle before dispatch. A pause ends the slice's wait and
  the work queues again when it goes on. When no eligible slice or active measurement holds the machine, ordinary
  runs may use it again. In the meantime, ordinary runs use another declared machine or wait.
- A dispatched slice holds its turn while the engine waits for its run. If a running slice uses the time left in
  the measurement, the engine asks GitHub to cancel it. If GitHub accepts the request (HTTP 202) or reports a
  conflict (HTTP 409), the engine keeps the turn and continues checking the run. An error sending the request or
  reading the run ends the wait and releases the turn. This includes a refusal, rate limit or timeout on the
  cancellation request. If GitHub reports that the run has ended, the engine uses its actual conclusion, including
  the readings from a run that succeeded before cancellation took effect. If the run is still open after another
  interval equal to the slice's allowance, counted from the cancellation request, the engine ends the turn and
  reports that GitHub had yet to end the run. Earlier completed slices keep their readings. A fresh measurement
  still waits for existing placements, the runs GitHub lists and the runners to clear before dispatch.
- The project protects files its jobs share. Before reusing them or clearing a lock after a forced stop, the project
  must establish who owns the resources and that the previous writers have stopped. GitHub's run conclusion tells
  the engine when the workflow ended. The project's workflow establishes the conditions for safe file reuse.
- At startup, the engine checks whether measurements dispatched before it stopped could still use each affected
  machine. Ordinary CI and fresh measurements wait there until GitHub confirms the older runs have ended or the
  search establishes that there were none. Other machines can accept work during the check. A failed or incomplete
  check adds one observation for the machine in that launch. It names the machine, the workflow whose check failed
  first, the reason, and every workflow the launch has not yet confirmed on that machine. Use that observation to
  restore access to the run history of each workflow it names, then restart the engine to check the machine again.
  It keeps the outstanding check even if the original `run_tests` call ends.
- After seeing the first active job of a slice, the engine checks for interference by the next fast poll, even if
  GitHub still says the run is queued. It lists runners, then reads jobs by the slice's GitHub run number. Later
  checks are at least a slow poll apart. The engine reports a busy runner only when the same job was active before
  and after the runner read and none of the slice's jobs accounts for the busy runner. A job already seen for the
  slice can still account for a busy runner if a later jobs response omits the job. Once a runner is seen idle
  after GitHub confirmed that its job ended, that job cannot account for the runner being busy again. A queue
  check or a partial listing that shows the runner idle can establish this, even if a later jobs response first
  names the runner the finished job used. The observation gives the machine, runner names and counts from the
  reading that confirmed interference.
  The engine records the turn as disturbed (`machine_holds.disturbed`) and warns the agent that asked. After
  dispatch, an incomplete runner check while the slice is queued or running leaves the machine reserved and gives
  the slice and reason in the result. If a busy runner's job could not be attributed because assignments were
  missing, the result says so unless a later job response assigns a job that was active on both sides of that
  runner read to that runner.
- The turn keeps how many of these checks were complete (`machine_holds.runner_checks_complete`): the runners were
  read and each busy one was the slice's own or could be told not to be. A check that could not be made, or that
  found a busy runner it could not place, is not counted. So a turn with `disturbed` 0 and a count above 0 was
  looked at and nothing was seen, and one with a count of 0 had no complete check; the result says which, for a
  slice whose run did not finish well, with the count and the least time between two checks.
  A job shorter than that time can run beside a slice between two checks and go unseen. The engine does not list
  the repository's other runs, so a busy runner is not tied to a run: only that some job was on it.

What the engine can see and what keeps the machine to the engine's jobs are two things. The engine sees only what the
checks above read: the runners' busy flags at the times it looks, and the jobs of the slice's own run. The promise that
no other job is put on the machine is the owner's; three things back it and none of them is the engine's:

- Nothing of the gate is installed on such a machine, and no workflow of the repository other than `fast.yml`, `ci.yml`
  and `measure.yml` may name its label. The workflow tests check both rules on the files of the commit they run on; a
  branch cut before them, or a copy in another repository, can still carry a workflow that names the label, and the
  old cleanup commands of `measure.yml`, which emptied the measurement directories of every runner of the machine,
  may still be in such a branch.
- The machine's runners are in a runner group (`nuc-measure`, as read on 12-16, item 1466) that GitHub limits to the
  repository's `measure.yml` on main. The group is set in GitHub, outside this repository, and nothing here checks it.
  The same reading found the machine's two runners online and the other machine's eight offline in the default group,
  which every repository may use.
- A job of a push-started workflow that names the label and runs on the machine, which the group does not let in,
  would show to the engine only as a busy runner at one of its checks, if the check fell within the job.

Other self-hosted machines that run measurements need the gate below.

## The gate on a machine that measurements run on

A measurement that a project declares on a self-hosted runner (`[ci.measure.<name>]` of its `wf-agents.toml`) on a
machine the settings do not name engine-only times on a machine that other jobs run on too. The gate, `runner/measure-gate.sh`, keeps them apart: every runner of the machine
runs it as its job-started hook, so that a job that starts while a measurement times waits in the hook; and the step
of a measurement's workflow that times sources it and calls `wait_for_a_quiet_machine`, which takes the gate and waits
for the jobs already running to end. The engine runs a measurement in slices, each a run of its workflow, until each
piece is told apart or found within its resolution. A slice runs all the rounds of the next judgment (6, then as many
again as before), or at most `slice_rounds` of them where the measurement declares it, so that a judgment takes several
slices; a project whose rounds are long declares it so that each run ends within its job's limit. The engine judges once
all the rounds of a judgment have run, never a part of them, and counts the part of a slice that is not rounds once for
each slice when it asks whether the next judgment fits in `too_long`. It runs one slice at a time on the machine, of whatever project:
each slice takes a turn of its own, so a measurement that waits can take the machine between two slices of another,
and measurements do not wait for each other at the gate. On a shared machine, measurements of works linked to a
confirmed failure on their project's main queue ahead of other measurements. Within each group, the oldest wait goes
first. A measurement's `too_long` is the time all its slices may take
together: a slice may take what the slices before it left, and one that would not end within it is not asked for. A
measurement's workflow fails, naming this guide, where the gate is not installed.

The engine tells the workflow whether to take the gate, so that the settings are the one place that says which machine
is the engine's alone: it gives the input that holds `{gate}` the text `yes` for a slice placed on a self-hosted machine
the settings do not name engine-only, and nothing for a slice placed on an engine-only machine or on `github`. A
project that measures on such a machine adds three things: the place `{gate}` in an input of the measurement's
declaration (`gate = "{gate}"`); the input `gate` in its measure workflow, whose step that times takes the gate where it
is `yes`, as this repository's `.github/workflows/measure.yml` does; and the gate on the machine, as below. A request
that names a measurement that may run on such a machine and holds no `{gate}` in its inputs is refused before anything
is run, naming the measurement and the machine, so that nothing is timed beside the machine's other jobs unseen.

A measurement's declaration may say `cores`, how many cores its workflow times on, which only the workflow knows. The
result an agent is given says it beside how long the measurement's slices waited for their turns, how long they held
the machine and why it stopped; where the declaration leaves it out, the result says the project does not say. The
engine keeps each turn a slice asks for on a self-hosted machine, with its cores, in `machine_holds` of its store, and each turn
as it is taken in `turns_taken`, so that a turn under way as the engine stops is kept with the time it was asked for and taken,
and a slice whose run is found on the machine after the stop has them.

A measurement may count what the processor counts instead of timing. This project's `test-instructions` counts the
instructions a test retires in user space, with the processor's own counter (`perf_event_open`, the generic event of
instructions), so the machine it runs on must give the runners' user that counter: `/proc/sys/kernel/perf_event_paranoid`
at 1 or less (the NUC has -1), and a processor with the generic event, which a virtual machine or a processor with two
kinds of cores may not have (the 14900K gave none on 2026-12-11, `research/test-instructions-measured.md`). A machine
without it fails the measurement's prepare step, naming the error the system gave, before anything is built.

This project's declared measurements all run on the engine-only NUC. The fast and full checks run on GitHub.
The installer checks every self-hosted runner label that these checks or measurements declare, even if no work
has asked for a run.

The separate workflow `.github/workflows/whole-rebuild.yml`, when enabled, takes the gate once for all the commits
it measures. It skips the gate when there are no new commits. The workflow runs on its own schedule.

It is installed once on the machine, by someone who may restart its runners:

1. As the user the runners run as, copy the gate from a checkout of main:
   `mkdir -p ~/.wf-agents-runner && cp runner/measure-gate.sh ~/.wf-agents-runner/measure-gate.sh`. The runners of the
   machine share that home, and the gate keeps its lock and its marks of the jobs that wait in that directory.
2. In each runner's directory, add to its `.env` file the line
   `ACTIONS_RUNNER_HOOK_JOB_STARTED=<that home>/.wf-agents-runner/measure-gate.sh`, the path written out whole.
3. Restart each runner's service in its directory: `sudo ./svc.sh stop`, then `sudo ./svc.sh start`.
4. Check that the next job of each runner shows the hook in its log, as a step `A job started hook` under `Set up job`.

When the gate changes on main, copy it again (step 1); a runner reads it at each job, so nothing is restarted. To take
it away, remove the line from each `.env`, restart the runners, and delete the directory.

A job that meets a measurement waits in the hook as long as the measurement's step that times takes, and that wait
counts in the job's own `timeout-minutes`: each workflow that runs on the machine gives its jobs room for it. The engine
does not count that wait in a run's `too_long` while it runs a measurement on the machine.

## Telling a measurement's workflow by when its run must be over

A measurement's workflow may be told the time by which its run must be over, so that it skips optional work it could
not finish, such as publishing a report after its timings are taken, instead of the engine cancelling the run and
losing the timings. A project adds two things: the place `{deadline_ms}` in an input of the measurement's declaration
(`deadline_ms = "{deadline_ms}"`), and that input in its measure workflow, which compares it with its own clock before
each optional step. A measurement whose declaration has no such place is run as before. An input that an agent sets
(`open`) is never filled, and one name cannot be both given in `inputs` and left open.

The engine gives the input a decimal number: milliseconds since 1970 (UTC). It is the engine's clock read just before
it asks GitHub for the slice's run, plus what is left of the measurement's `too_long` after the slices before it. A
slice that waits for the machine's turn is given the time after that wait, and a run that was cancelled and is asked for
again is given the time of the new request. A run the engine finds already asked for, as after it started again, is not
asked for again and keeps the time it was given.

The time is the earliest the engine cancels the run. The engine does not count the run's wait for a runner in what it
may take, so a run that waited may pass the time and not be cancelled yet; its workflow still skips what it need not
do. A request fails before it asks for the run where the engine's clock cannot be read or the time cannot be
written as a whole number of milliseconds, as for a `too_long` of billions of days, and says which.
