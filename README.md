# wf-agents

wf-agents runs coding agents through a defined flow.

- `design/`: the design tree. [flow/agents/tree_rules.md](flow/agents/tree_rules.md) says how it is read and changed; `constitution.md`
  holds what wf-agents is for and its lasting values; `principles/` holds the rules whatever is made later must
  follow; `decisions/` holds what one thing does and why, where the code does not show the why; `docs/` holds the
  designs that hold only as a whole, which may be ahead of the code.
- `research/`: what a work's research made for its problem beside the tests: data, code, probes and notes, with what
  was measured and how to measure it again.
- `runner/`: what is installed on a machine of self-hosted runners that measurements run on: the gate that keeps its
  other jobs off while a measurement times, which [docs/installing.md](docs/installing.md) says how to install.
- `db/`: the engine's database schema (`schema.sql`) and its migrations; a change of the schema adds a migration to
  `migrations/`, named by the minute it was written and what it does. The build lists the directory by name, and the
  store runs the ones a database has not done in that order, so no list or number is edited.
- `crates/`: the engine's Rust crates. `crates/wf-agents` is the `wf-agents` command; `wf-agents flow page <dir>...`
  serves the owner's flow page for the definitions in these directories, `wf-agents flow definition <dir> <file>` writes
  the page's text of one definition to a file (the page's copy of the engineer flow, `client/src/graph/engineer-flow.json`,
  is written with it), and `wf-agents run` runs the engine with the
  owner's pages, on every flow the program carries, built in from the source it was built from, in the order of their
  names, or, given `--flow <directory>` for each, on the flows in those directories. `wf-agents --version` says the
  commit it was built from, as the build was given it in `WF_BUILD_COMMIT`. The engine keeps each run of itself in its store, with that
  version, the text of the settings it read and the version of each flow, and how the run ended
  ([docs/installing.md](docs/installing.md)); `wf-agents list` says the program the engine runs and since when.
  Its agents run with the agents' program of the account they run under, of those the command registers (today
  `claude`, Claude Code's command line, in `crates/claude`, and `codex`, in `crates/codex`, behind the interface of
  `crates/program`), and its
  acts with git, as the installation's settings say
  (`<data>/install.toml`, of which `crates/carry/install.sample.toml` is a sample: what is of one machine, such as the
  repositories, the tokens and the runners); what is a project's own (its files, tests, workflows, heavy and lock
  commands, the command that checks it where its repository is the host, and how its pull requests are merged) is its
  declaration, `wf-agents.toml` at the root of its repository, of which this repository's own is the example; a project
  whose declaration cannot be read as the engine starts is held, and the others go on; the engine reads the declaration
  again as main moves, and goes on with the last one it could use where a newer one cannot be used, saying so in an
  observation. Given `--script`, they follow the script instead.
  `wf-agents settings check --data <directory>` (or, for flows in directories, with `--flow <directory>...`) checks the
  installation without starting the engine: it reads the settings, the flows, the flow of each work of the store and each
  project's declaration as `run` does, says every fault at once, including each project the engine would hold, and then
  reads what the engine reads of the outside with this program: of each project on GitHub that is not held, the latest runs of its workflows (and,
  where they are not every run, the runs made since the oldest of them, page after page, up to ten pages), the newest
  run by its number and its jobs, its nightly runs, its pull requests and its runners, and how many requests the
  GitHub App may still make; and whether the agents' program starts and its service answers under the account in use
  (or `--account`), with that account's usage. The account's credential is what the store says it was added as: a token
  of the keychain, or a login directory, of which the check runs the program in a copy. Where the store is
  one of an engine from before an account could be a login, which keeps no kind, `--account` is a token, and the check
  says so; a store refused for any other reason is a fault. It fails where it finds a fault. It
  only reads: it writes nothing to the data directory, GitHub or a project, takes no hold of the data directory, and so
  runs beside a running engine; the one short request to the agents' service spends a little of the account's usage,
  and the runs made since a time cost up to ten more requests for each workflow whose latest runs are not every run. It
  does not open the store to write, bind a port or serve a page.
  `wf-agents install --data <directory>` installs the build of main's head in the place of the program that runs it, in
  one command: it takes the run of `build.yml` that built the commit the engine's own project's main is at, only where it succeeded, has the new
  program run `settings check`, which checks every flow that program carries, has the engine stop and waits until its process has ended
  (the lock on the data directory's `engine.lock`), swaps the program, keeping the old one beside it as
  `<program>.before-<commit>`, and waits for the engine, which the system's restart starts again, to answer as the
  new build; [docs/installing.md](docs/installing.md) says what each step does and what stays by hand.
  To try it on the trial flow with a script, in `crates/service/tests/trial`:
  `wf-agents run --data <an empty directory> --new --flow flow --flow home --script script.toml`
  (`--new` makes the directory's store, and is given only where it holds none); set `WF_AGENTS_SESSION=<name>` in the
  shell first, which every command that changes an item or a work needs, as the engine keeps who made each change and
  refuses one that names nobody ([decision](design/decisions/engine/actors.md)); then, as an item is added under the item
  of its own project that waits for it (`--under`) or, for the first item of a project, as the one root of the project
  (`--root`, only for a flow whose `flow.toml` says `root = true`, such as `home` there, and refused once the project
  has its root), the root first:
  `wf-agents add --title "Home" --flow home --project script --root`, then
  `wf-agents add --title "Greet the user" --flow trial --project script --under 1 --write "request=Greet the user."` and
  `wf-agents open --all`, which opens the running scope, so that each item not on hold starts in its project's order as
  slots come free,
  and `wf-agents list` or the pages to follow it; a work starts from the head of main, or from the head of a branch or a
  pull request its item continues (`wf-agents add ... --continue-branch <name>` or `--continue-pull <number>`, changed
  until the work's branch is made with the kinds `continue-branch=<name>`, `continue-pull=<number>` and
  `no-longer-continues`);
  `wf-agents close --all` closes the running scope, so that nothing runs, and `wf-agents open <item>` or
  `close <item>` opens or closes one item with what it depends on in its own project (what it depends on in another
  project runs only as that project's own items are opened); `wf-agents hold <item> --why <sentence>` puts an item
  on hold, so that its work begins no round, nor does any item of its project that only items on hold depend on,
  `wf-agents unhold <item>`
  lifts that hold, and `wf-agents order <item> --under <item> --before <item>` (or `--first`, `--last`) moves an item
  among what the item it stands under depends on, `wf-agents order-layer <item> <item>... --why <sentence>` puts all
  that an item depends on and has not ended in the order named, and `wf-agents layer <item>` lists them in their order
  with how each stands; `wf-agents resume <work>` lets a work on from the engine's pause, as
  after a round that failed. Whoever plans the work waits
  with `wf-agents wait` for what needs them, each answer ending with the mark to give the next: each thing the mark has
  not seen at once, once as it comes and again only where what is to be done about it changed, and never again for the
  time that passes; a call with no mark gives everything that stands (`wait --for 0` does not wait), and one with the
  mark of the last call is held until something new comes, so that it can wait in the background; and read the
  observations with `wf-agents observations`, the newest first, which leaves out those an item took in unless given
  `--all` and takes `--tag` and `--project`; they add one with `add-observation`, naming the project it is of and the
  project that reported it, and give each a title and tags, delete it or have an item take it in with
  `change-observations --why <sentence> <observation>:<kind>[=<value>]...`, all or none. Each item has a talk between
  the owner and the architect that no agent is given: `wf-agents talks` lists the items the owner follows that have
  one, the items whose owner's words are unanswered first (`--project`, `--from`, `--limit`), `wf-agents talk <item>`
  reads one, each message cut at 2,000 characters unless given `--whole`, and
  `wf-agents talk-say <item> --after <message> --text <words>` says something in it as having read up to
  that message, which is new to the owner in an item they follow; the owner's words follow the item, and
  `wf-agents wait` gives them until they are answered. On a question put to the owner, the architect writes a remark
  that the owner reads on the question's card and no agent is given, with
  `wf-agents remark <work> <question> <version> --text <words>` (or `--file <file>`); `wf-agents show <work> questions`
  says each question's remark, and `wf-agents wait` names the questions whose latest version has none. A question the
  architect leaves to the owner `wf-agents wait` names in a line of its own as it is left, whether or not it holds its
  work, and `wf-agents reserved` lists all of them that the owner has not answered, of every project
  (`--after <place>` for the next twenty). A project's
  architect asks the overseer, the session outside the engine that does what no act can, with its act `tell`;
  `wf-agents wait` names each project whose architect asked what the overseer has not answered, and each work on the
  flow `outside` that waits for the overseer's `outside_step` and is not on hold, with the items it still waits for (the
  overseer writes it with `wf-agents write`),
  `wf-agents overseer-messages <project>` reads the messages between the two, each cut at 2,000 characters unless given
  `--whole`, and `wf-agents tell <project> --after <message> --text <words>` says the overseer's words to the
  architect as having read up to that message. They read the
  plan with `wf-agents changes --since <mark>`, `candidates`, `search <text>`, `graph <item>` (up to what it depends on
  and down to what depends on it; `--up` or `--down` for one), `tags` and `text <item> [<block>]`, `pulls` (the pull
  requests open on each project's host, each with the work that keeps it) and `list`, which opens with how many items
  of each project are in each state, leaves out what ended unless given `--all`, gives the items of
  one project with `--project`, and gives of each line's free text only its first line, cut, and says where more is
  (`wf-agents show` of the work, which gives up to 2,000 characters of each text and the whole with `--whole`); they
  change items with
  `wf-agents change --why <sentence> <item>:<kind>[=<value>]...`, all or none, or one at a time with `set-title`,
  `set-level`, `add-dependency`, `remove-dependency`, `tag`, `untag`, `cancel` and `reopen`, each with `--why`.
  `wf-agents system` says how the system ran over the last days: what went past the lines of its history, and what is
  under way against its own. `wf-agents system usage` groups what rounds, keep-warm pings and forks took, by model
  and account or by day, project, cell and kind, and `wf-agents system windows` sets it against each cycle of the
  accounts' usage windows.
- `client/`: the owner's page, which the `wf-agents` binary carries: build it with `npm ci` and `npm run build` in
  `client/` before building the Rust. `npm run build` leaves `dist/source.sha256`, the files it read and their hashes,
  and the Rust build refuses a page that is not made from the sources it finds. The program an installation runs is not
  built that way on its machine: the workflow `build.yml` makes it for macOS on arm64 on each push to `main`, and
  [docs/installing.md](docs/installing.md) says how to install that build.
