# Installing a build of the engine

How to get the program `wf-agents` that an installation runs: for whoever installs a new build, which today is the
assistant. It covers getting the program and putting it where the installation runs it; the GitHub App the engine acts
as on GitHub; and, at its end, the gate a machine of self-hosted runners needs where measurements run on it. What belongs to one machine, such as stopping the
engine, keeping a copy of the store and starting the engine again, is that installation's own and is not said here.

The program is made by the workflow `build.yml` on each push to `main`, for macOS on arm64, with the owner's page and
the flows built into it, and kept 30 days as the artifact `wf-agents-macos-arm64-<commit>`. Nothing is compiled on the
machine that installs. The program says the commit it was built from in `wf-agents --version`.

The engine needs git 2.41 or newer on the machine it runs on: it reads what a fetch from GitHub wrote from what
`git fetch --porcelain` prints, which an older git does not know. The engine does not look at git's version as it
starts; with an older git, each fetch from GitHub fails, saying that git 2.41 or newer is needed.

## Steps

1. Take the commit to install, which is main's head: `sha=$(git rev-parse origin/main)`, after `git fetch origin main`
   in the checkout.
2. Find the run of `build.yml` for it:
   `gh run list --workflow build.yml --commit "$sha" --json databaseId,status,conclusion`.
   Install only where exactly one run is there, `completed` and `success`. Where there is none, it is still going
   (`queued` or `in_progress`), or it is red, do not install an earlier build: say which of the three it is, and wait
   for the run or have the cause of the red mended.
3. Download its artifact into a new, empty directory:
   `gh run download <databaseId> -n "wf-agents-macos-arm64-$sha" -D <the directory>`, and unpack it there with
   `tar -xf wf-agents-macos-arm64.tar`.
4. Check the program names the commit: `<the directory>/wf-agents --version` ends with `($sha)`.
5. Check the installation with the new program, while the old one still runs: `<the directory>/wf-agents settings check
   --data <the data directory> --program-flow <name>...`, with the flow names the engine is started with. It reads the
   installation's settings, the flows and each project's declaration the way the engine does at its start, says every
   fault at once, and reads what the engine reads of GitHub and of the agents' program. It writes nothing to the data
   directory, to GitHub or to a project; its one short request to the agents' service spends a little of the account's
   usage. Install only where it exits 0: a fault it names would keep the new engine from starting, hold a project's
   works, or stop its calls.
6. Remove the old program, then copy the new one in its place: `rm <the installed program>`,
   `cp <the directory>/wf-agents <the installed program>`. Copying over the old file makes macOS kill the program at its
   start (exit code 137), because it keeps a record of the old file's signature.
7. Start the engine as the installation does, and check that it answers.

The old program is not kept: to run an earlier one, install the build of its commit, while its artifact is still kept.

## When a build is not there

A push to `main` that merges while the previous run is still going cancels that run, so the head's run is the one that
is never cancelled. The run of a commit that is not main's head may therefore be missing or cancelled, which is no
fault. A red run of the head is one: the commit does not build on macOS, and the work that mends it is an item.

## The agents' accounts

The agents' program runs under no credential but the accounts added on the Settings view (decision
no-default-credential). An account is a name and one of two credentials:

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
so the figure is a conversion and not what was spent. Codex says nothing of the usage of an account, so its row says so,
and the engine moves at a usage limit by the words of the failure, as the Settings view's switch allows.

## The engine's GitHub App

The engine acts on GitHub as a GitHub App of its own, never with a person's sign-in: every call it makes there, through
`gh` and through git over HTTPS, is given a token of the App's installation, and the App's calls count against a limit
of the App's own, which no person's use of GitHub shares. The table `[github_app]` of the installation's settings names
the App (`crates/carry/install.sample.toml`). It is needed where a project's repository or the copies of the database
are on GitHub, and is set up once, by the owner of the account that holds those repositories:

1. Make the App under that account (its settings, then Developer settings, then GitHub Apps), with no webhook, and
   give it these permissions: on repositories, Actions, Contents, Pull requests and Workflows read and write, and
   Checks and Commit statuses read; on the organisation, Self-hosted runners read, so that the engine can tell whether
   a runner is online.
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

## The gate on a machine that measurements run on

A measurement that a project declares on a self-hosted runner (`[ci.measure.<name>]` of its `wf-agents.toml`) times on a
machine that other jobs run on too. The gate, `runner/measure-gate.sh`, keeps them apart: every runner of the machine
runs it as its job-started hook, so that a job that starts while a measurement times waits in the hook; and the step
of a measurement's workflow that times sources it and calls `wait_for_a_quiet_machine`, which takes the gate and waits
for the jobs already running to end. The engine runs one measurement at a time on the machine, of whatever project, so
measurements do not wait for each other at the gate. A measurement's workflow fails, naming this guide, where the gate
is not installed.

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
