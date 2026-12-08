# Checks whose cost follows the change: the engine and the flow

A design that no code implements yet, settled with the owner in a session on 2026-12-07 and 2026-12-08. It says what
the engine and the engineer's flow change once a project can evaluate all its checks on a content cheaply. Whom it
serves: the works that make those changes, and the architect who orders them. Nothing here is built before a project
gives the command described below. As a part is built, a file under `docs/` and the design tree's decisions take that
part over, and this file keeps the reasons and the measurements.

How a project makes the command cheap is the project's own matter. Whitefoot's way is recorded in Whitefoot's
repository, in `research/investigations/checks-follow-the-change/DESIGN.md`: results are kept by content, a test runs
from its start with kept calls, and only what read a change executes again.

## What is asked of a project

A project that takes part gives one command. For a content, which is a commit, the command evaluates every check of
the project and says of each whether it passed. The engine relies on four things and knows nothing else of the
command (Article 1):

1. The same content gives the same results, on any machine and at any time. No check is run again to see whether it
   passes this time.
2. Evaluating a content costs what changed since a content the project evaluated before. Evaluating "main plus a
   work" costs what the work's change and the merges since its base have in common.
3. For a check that failed, the command says which check, and where it can, whose merge changed what the check read.
4. Beside the verdicts the command returns two lists, each with a bound: the kept outputs that changed, and the
   branches of the changed functions that no check reaches.

A project that gives no such command keeps today's declaration, with its fast check and its check before a merge.

## Today, measured

- The engineer's flow has, after the plan: Implement (I1), Look at whether the work merges (I2, the engine), the
  reviews of code, tests and design tree (T1 to T3), Check before the merge (M1, the engine) and Merge (M2, the
  engine). These are the ids of 2026-12-08.
- A project's declaration names two sets of workflows, one for the fast check and one for the check before a merge,
  and an agent names the tests it wants run.
- In ten days the project merged 338 times and ran 4,904 jobs of the fast check and 3,617 jobs of the check before a
  merge (`docs/fast-checks.md`).
- The last 60 successful runs of wf-agents' fast check took, from the request to the end, 12 s at the least, 21 s at
  the median and 83 s at the most (`gh run list`, read on 2026-12-08).
- The study of how merging keeps up with the works (item #789) worked with a pass rate of 0.73 for the check before a
  merge.

## What changes

1. **The declaration names one check command and the batch workflows.** The command serves the work's content and
   the merged content alike. The measurements an agent asks for stay as they are.
2. **An agent names no tests.** `run_tests` comes to mean "check my present content". It returns the failed checks
   and the two lists above. All three are made by the command, none by an agent.
3. **Approval has two places, and no cell is added.** The plan's acceptance holds concrete cases, each an input and
   the output expected, written before the code. Where an exact output cannot be written then, the case is a
   property: a function that judges, expected to return true. The test review, done by a session that did not write
   the code, reads three things: how the approved cases changed, which outputs changed that nobody approved, and
   which branches no check reaches. This answers the weakness of a kept output, which is that whoever approves it by
   copying what the code computed has tested nothing.
4. **I2 stays; M1 and M2 become one engine cell.** I2 evaluates the checks on the latest main plus the work before
   the reviews, so that a real clash with another merge is known before review rounds are spent. The cell after the
   reviews evaluates the checks on the merged content and lands it, as one act: nothing may land between the
   evaluation and the landing, and the evaluation is a matter of lookups.
5. **After the merge, engine cells wait for the batch.** A batch is the project's checks that no content alone
   decides: the product build, speed, the real host. The work waits for the first batch that covers its merge. Where
   that batch lays a red on the work, the engine takes the merge back and the work returns to Implement with what
   failed. The work ends when the batch is green. Waiting takes no slot. An item that depends on the work may start at
   the merge and does not wait for the batch.
6. **A check service runs on the machines that run checks, and the engine calls it directly.** The result is then
   written to GitHub as a status. A check that takes a second or two cannot go through a workflow started for each
   request: the fastest of the 60 runs above took 12 s, the least that path has been seen to cost together with its
   check.

## Why a merge then rarely fails

A check before a merge can fail for three reasons: a check that did not run before, a failure the work did not
cause, and a main that moved.

- The first is gone. Every `run_tests` evaluates every check; the store makes that cheap.
- The second is gone. The same content has one result, and no limit of time decides a result.
- The third is left, and only where another merge and the work were read by one check and do not hold together.

The time in which the third can happen is short. The work's last evaluation is already on the latest main plus the
work, so only merges that land between that evaluation and the landing count. When it happens, the work that came
later goes back, with the check and with whose merge changed what the check read.

## The batch

The engine starts a batch on the latest main as soon as the one before it ends. Each check of a batch keeps its own
red or green, so that a new red shows while an older one stands. The project's command names the merge that caused a
red from what the failing check executed, and bisects where several merges are left.

The engine first takes the merge back, as an ordinary merge that passes the checks. Where that fails, later merges
already use it, and an item that fixes it goes ahead of all other work, as the architect's rules say of a red main
today. Today a failed night's run is a red main and the architect makes the item by hand; by Article 7 the flow does
what the flow can do.

A work whose purpose lies in the batch, such as a change for speed, asks for the batch's checks on its own content
before it merges, and waits for them itself.

## Ordering the works

A change that most checks read is a wide change. After it lands, each other work evaluates again only the checks that
read its own change, which is little. The wide work itself pays, because much executes for it. Two wide works at once
are what to avoid: when one lands, the other evaluates nearly everything again. So a project has at most one wide work
at a time. The architect's rules already say that works whose changes would touch the same code are not started side
by side where it can be helped. What is new is a number: the command reports what share of the checks a change
executed again.

## Moving the engine to Whitefoot

The engine moves after the compiler does. Counted on 2026-12-08 from the tracked files, with tests and blank lines:
315,208 lines of Rust, and for the owner's page 64,623 lines of TypeScript and 4,748 of CSS.

The page stays in TypeScript, because it runs in a browser. Its checks run only where a work changes the page, as the
fast check runs only the page tests an agent names today. The tests in a real browser belong to the batch or are
asked for. What the engine and the page exchange stays an agreement between two languages.

A Whitefoot program cannot link code written in another language. Its design rests on that: every outside influence
enters through the host modules its specification lists. So each of the 23 outside libraries the workspace's
dependency tables name (counted on 2026-12-08) is written again in Whitefoot or becomes a host module. The large ones
are the HTTP server (axum, hyper, tokio, tower), SQLite (rusqlite) and the parsers (serde_json, toml, roxmltree,
flate2). A JSON library in Whitefoot exists, in Halo.

Two things are missing and are open:

- **Starting an outside program.** The engine starts git, gh and the agents' command lines. Whitefoot's standard
  library has no function for it; one would be a new host function of its specification.
- **What stands in for SQLite.** Three ways are seen: a store written in Whitefoot, a database as a host module, or
  a database reached over TCP. None is chosen; it depends on what the engine asks of its storage and is studied when
  the move is near.

## Open and not measured

- How much of the 12 s is the path through a workflow and how much is the check was not taken apart.
- The changes to the flow are directions. Each cell is audited by itself before it changes (principle
  audit-cell-by-cell), and its words and data are worked out then.
- Waiting for a batch makes each work end later by one batch. How long a batch takes is not measured.
- The names of the declaration's new keys.
- How large the move of the engine is: how many lines of Whitefoot 315,208 lines of Rust become, and how fast agents
  write Whitefoot, are not known.
