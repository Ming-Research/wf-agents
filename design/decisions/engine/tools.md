# The tools

The tools an agent asks the engine for through its return, which tools there are, and what their results give the agent.

### decision tools-are-asked-for-in-the-return
An agent asks for a tool in its return; the engine runs it and gives the result to the same session, which goes on from it.
- rejected: an agent proposed tools as cells of the engine on the chart, each running what a return lists; the owner rejected it, because a tool only turns input into output and decides no route: it is given in the agent's configuration, not drawn.
- rejected: an agent proposed calling tools during the round, through an engine channel that the agents' program reaches; the owner rejected it, because once the return is back the round has ended with the intent to call a tool, and the engine only runs it and resumes the session.
- rejected: an agent proposed making the quick reads tools of the program, called during the round; the owner rejected it, because to the model both ways are one tool call, and of the costs claimed for a return only one barely held up.

### decision the-tools-are-query-and-run-tests
The engine's tools are `query` and `run_tests`; an agent does everything else with its own command line.
- replaced: A read-only `gh` tool was on main; the owner changed it, because what CI ran comes whole in the result of `run_tests`, other works' pull requests come through `query`, and public pages through the agent's own web tools.
- replaced: The tool `dependency_sources`, which put dependencies' sources into the worktree, was on main; the owner changed it, because no round used it, and nothing keeps an agent from reading a dependency's sources on the web itself.
- replaced: The tool `measure` was on main; the owner changed it, because many measurements were made to get a result, not to pass.
- replaced: The tool `decision_history`, which ran `git log --follow` on the decisions, was on main; the owner changed it, because no round used it, its words took 3.9K characters, and an agent's own git does the same.
- rejected: an agent proposed a tool `read` that gives a version of a datum or the change between two versions; the owner rejected it, because one query gives any version and the agent diffs two itself, and the store was meant to give each version that way.

### decision a-measurement-is-a-request-of-run-tests
A request of `run_tests` may name measurements its project declares, each with the inputs it lets an agent set: the engine runs each one's workflow on the commit and gives the metrics its run wrote.
- rejected: an agent proposed no new capability, with performance measured by the project's own tests, which `run_tests` runs once on main's commit and once on the work's; the owner rejected it, because before and after would be two separate runs, not compared fairly on one machine in one run.
- replaced: One measure workflow for each project, which timed scripts a request named and gave each timing in seconds, was on main; the owner changed it, because the projects measure throughput and p99 by workflows of their own, so each work started its runs by hand and asked him to wait for them.

### decision a-commit-is-published-by-a-request-of-run-tests
A request of `run_tests` may ask to publish a commit: the engine pushes it to a branch of the work's own on GitHub, one for each commit, which stays until the work ends.
- rejected: an agent proposed leaving the branch of every call of `run_tests` until the work ends, with no new field; the owner rejected it, because each call would leave a branch, an agent would make a useless call to get one, and their number would follow the calls, not the commits published.
- rejected: an agent proposed a tool `publish` that only pushes; the owner rejected it, because every round of every session would carry one more tool's words and one more shape of request and result.
- rejected: an agent proposed letting an agent push to the branches under a prefix of its work's own, swept when the work ends; the owner rejected it, because pushing is the engine's alone, and an agent allowed a prefix could push more than a commit.

### decision the-lock-is-updated-by-a-request-of-run-tests
A request of `run_tests` with `lock` has the engine run the project's lock commands on a checkout of the work's head and commit the files they change; a cell that only reads or tests is refused it.
- rejected: an agent proposed a tool `update_lock` that only updates the lock files and commits them; the owner rejected it, because every session and round would carry one more tool's words and form, and updating, then testing, would take two rounds.
- rejected: an agent proposed a cell of the engine in the flow that updates the lock files once the implementation hands in a changed manifest; the owner rejected it, because the agent would not ask in its return, and every work would pass one more cell, whether it adds a dependency or not.
- rejected: an agent proposed running the commands in CI by a workflow of the project, the engine reading the files back; the owner rejected it, because the step only resolves dependencies, takes seconds and is rare, and a round of CI for each request is not worth waiting for.
- rejected: an agent proposed replacing, before the commands run, the files of the checkout that name programs with main's, as the project's declaration lists them; the owner rejected it, because a list of such files cannot be kept complete, so it lowers the risk and does not keep the principle.

### decision the-flow-names-its-tools
The tools a cell may ask for are those its flow names in `flow.toml`, the same for every cell of the flow.
- replaced: Giving tools cell by cell, in each cell's file, was on main; the owner changed it, because then the part of what a session is sent that every cell shares no longer varies with the cell.
- rejected: an agent proposed one set of tools for every flow alike; the owner rejected it, because another flow beside the engineer's, such as a researcher's, would not have these tools.

### decision a-tools-result-is-no-datum
A tool's result is not a datum for the cell that asked for it: the run that asked goes on with it, and it runs no cell.
- rejected: an agent proposed treating a tool's result as a new datum for the cell that asked for it; the owner rejected it, because what the cell asked for comes back within the same run, which is not a new run and wakes no other cell.
- rejected: an agent proposed a sentence in the design of data saying that a run's own results and send-backs continue that run; the owner rejected it, because that sentence was itself a new mechanism.
- replaced: A tool's result being no datum for any cell was on main; the owner changed it, because the test review must judge the evidence against what each call of `run_tests` gave, which no other record gives it whole, so the engine also writes it as a datum of its own.

### decision the-test-review-is-given-each-call-of-run-tests-as-a-datum
The engine writes each call of `run_tests`, with its request and its result as a round is given it, as a version of the datum `test_runs`, which only the test review reads and no cell watches.
- rejected: an agent proposed a digest of each call made from structured records; the owner rejected it, because it needs new records and a migration, tells a second time what the engineer was given and drifts from it, and earlier works have none of them.
- rejected: an agent proposed no datum, with the review reading `timed` and `timed_tests` through `query`; the owner rejected it, because they hold no measurement, no named check's result, no failure output and no named test that did not run, and the review would spend a round on SQL.
- rejected: a reviewer agent proposed hiding the datum's text from `query`; the owner rejected it, because `query` hides by column, `contents.content` holds every block, and hiding by block needs views; so paths of the machine that ran the tests may be read there.

### decision tests-run-where-the-host-checks
`run_tests` runs the tests an agent names, on the commit named or else the branch's last: on GitHub by the fast workflow, on a branch of its own; on a local host by the check command, on a checkout.
- rejected: an agent proposed letting an agent's tests run on the machine the agents run on; the owner rejected it, because the old system ran them only in CI.
- rejected: an agent proposed that agents build and test on a machine of their own; the owner rejected it, because a run in CI and a local one differ in nothing essential, and tests run locally fight the owner for the processor.
- rejected: an agent proposed running a work's named tests directly on the owner's build machine over SSH; the owner rejected it, because his computer is not always on the local network.
- rejected: an agent proposed leaving the push to the agent and taking only `gh` from it; the owner rejected it, because once GitHub is the engine's, everything done there is the engine's, including the push.
- rejected: an agent proposed naming the tool `check`; the owner rejected it, because `check` already names the engine's check of a return, the check before the merge and CI's format checks, and does not say what the tool does.
- replaced: Running only the branch's last commit was on main; the owner changed it, because a new test could be shown red on the code before the change only by pushing a commit that broke the branch, and 14 of 20 commits of one work were such demonstrations.
- replaced: Pushing the commit to the work's branch and opening its pull request for each run was on main; the owner changed it, because each push made GitHub run the full workflows on the pull request again, beside the run the engine asked for.
- replaced: Running the full workflows where nothing is named was on main; the owner changed it, because the full workflows are run once before the merge, and the passed tests were about 252 KB of one such result of 256 KB.
- rejected: an agent proposed pushing the work's branch and opening its pull request where the commit run is the branch's head, and a branch of its own for any other; the owner rejected it, because each run would still start another full run on the pull request, and there would be two ways to push.
- rejected: an agent proposed still running the full workflows where nothing is named and only leaving the passed tests out of the result; the owner rejected it, because every call would still be a full run on the owner's machine, against running the full workflows once before the merge.

### decision run-tests-names-the-files-git-does-not-track
Where no commit is named, `run_tests` runs the branch's last commit and names the untracked files before its result; a tracked file's uncommitted change refuses it. A named commit runs as it is.
- replaced: The local host refusing a commit that is named, and running the worktree as it stood, was on main; the owner changed it, because the same request passed there and failed in the check before the merge, which runs on the commit alone.
- replaced: Refusing to run while the worktree held anything not committed, untracked files included, was on main; the owner changed it, because a cache a local command left stopped the tool though the commit was sound, and a forgotten new file is named instead.
- rejected: an agent proposed refusing an uncommitted change where a commit is named too; the owner rejected it, because the agent has said which commit to run, and a demonstration commit is made while the changes it is made from are still uncommitted.

### decision a-result-says-its-summary-and-jobs-first
A result of `run_tests` says its summary and its jobs first, then the failed tests, those the budget stopped and those that passed, so that a result cut at its end loses tests only.
- replaced: Saying the failed tests before the jobs was on main; the owner changed it, because with many failed tests the cut result lost its job lines first, which are what the agent needs most.

### decision run-tests-says-only-what-main-is-known-to-fail
`run_tests` says a failed test also failed on main only where a check before a merge has already found it failing on main's head; it runs nothing on main for the call.
- rejected: an agent proposed that `run_tests` run the failed tests on main's head when main has no record of them, so the first work to meet a red main knows it; the owner rejected it, because each call with a failure would cost a CI run, mostly for nothing.

### decision no-cell-runs-the-tests
No cell of a flow runs the tests a cell asks for: they stay a call within that cell's run.
- rejected: an agent proposed a cell of the engine that runs the tests each cell asks for, with the request and the result as data; the owner rejected it, because it was there only to show a cell's CI run on the page, and a row for each tool on the chart shows that just as well.

### decision every-project-meets-one-contract-for-its-tests
Every project meets one contract for its tests: JUnit results, one name for a test, with `[ci]` a fast and a full workflow taking declared inputs, nightly ones reporting so; a measurement writes CSV.
- rejected: an agent proposed that each project describe its own CI (its workflows, and how they are dispatched, read and name their tests) and the engine run it as described; the owner rejected it, because the projects are all his, and any of them can be changed to one general, reasonable design.
- replaced: Matching a named test to a log's tests by its whole name, a `::` ending or its binary's name was on main; the owner changed it, because the name the results give a test is the name an agent asks for it by and the name the fast workflow filters by.
- replaced: The fast workflow running lint besides the named tests was on main; the owner changed it, because a fast run should only build and run the tests needed, and everything else goes to the full workflows, run once at the end.
- replaced: The fast workflow declared in the installation's settings was on main; the owner changed it, because the installation keeps only what belongs to the machine: its tokens and the runners it has.
- rejected: an agent proposed having no fast workflow, with every check running the whole suite, which took two or three minutes; the owner rejected it, because much work had gone into the fast CI, with a machine of his kept to run what an agent needs within half a minute.
- replaced: A contract of workflows that take only a commit, a call, tests and checks was on main; the owner changed it, because how long a test may run comes from the history of the tests' times, which only the engine holds.
- replaced: A fast workflow that takes a commit, a call, the tests, the checks and a test's stop was on main; the owner changed it, because a fast run must keep to the budget the engine gives it, and keep what it builds for a work across that work's runs.
- replaced: A declaration that may leave out the fast or the full workflow was on main; the owner changed it, because `run_tests` runs only the fast workflow and the check before the merge only the full ones, so a project without one cannot have its tests run or its work checked.

### decision each-workflow-runs-where-the-project-says
Each workflow the engine runs for a project runs on the runner its declaration names, and is not asked for when the installation has no such runner for the repository.
- replaced: The fast workflow running only on the owner's build machine was on main; the owner changed it, because GitHub's machines are now good enough as well.

### decision agents-read-the-records-by-one-query
An agent reads the engine's records through `query`: one read-only SQL query it asks for in its return, answered with rows as objects keyed by column name.
- rejected: an agent proposed that the engine give each round everything it might need from the records; the owner rejected it, because SQL is needed: an agent given a query, the store and a short description gets what it wants on the first try, while what the engine gives is a guess.
- rejected: an agent proposed a few fixed commands for reading the records; the owner rejected it, because fixed commands grow with every question, and a query reads more easily than commands wrapped around it.
- rejected: an agent proposed giving agents the item's data as files or commands; the owner rejected it, because the engine and the agents may be on different machines, and the way into the store is his to control.
- replaced: The installation's switch for `query`, off until the owner turned it on, was on main; the owner changed it, because the flow's cells use the tool, so it is always open.
- replaced: Setting the tool's four bounds in the installation was on main; the owner changed it, because they are the same on every machine.
- replaced: Giving cells the list of every item as an input was on main; the owner changed it, because the whole flow was to drop the list in favour of the tool, since a list of every item grows with the items.
- replaced: Giving a query's rows as one escaped JSON string was on main; the owner changed it, because the form belongs to the flow and the engine follows it: the engine once changed it on its own and stopped a work by disagreeing with the flow.

### decision the-stores-comments-are-what-agents-are-told
A session is given the schema's opening and each table's columns; a query reads a table's description from `table_descriptions`; what `db/schema.sql` marks hidden from agents is left out of both.
- rejected: an agent proposed a layer of views for agents, one for each need; the owner rejected it, because a view for each need is a guess, and many views will not fit in the context.
- rejected: an agent proposed no views and no description, with an agent reading `sqlite_master`; the owner rejected it, because an agent would then not know what the store holds and how, which a short text kept with the tables tells it.
- replaced: Giving the agents the whole of `db/schema.sql` as a rule was on main; the owner changed it, because it is over 20 KB of context and belongs in the tool.
- replaced: Every table and column open to agents was on main; the owner changed it, because a few columns hold this machine's paths, or raw text that may hold them.
- rejected: an agent proposed keeping `query` closed; the owner rejected it, because cells such as the research need it to look up earlier works.
- replaced: The whole description of every table, made from the schema's comments, in each system prompt was on main; the owner changed it, because it had grown to 29,708 characters and each comment change changed every prompt (data: `research/store-description-trial.md`).
- rejected: an agent proposed adding a table's description to the result of the first query of a session that reads it; the owner rejected it, because that first query is written without it (7 of 10 right with names alone), and the engine must keep which descriptions each session holds.
- rejected: an agent proposed keeping the whole description and hiding the installation's tables from agents; the owner rejected it, because those tables could then not be read, and the description would still grow with the schema and change the prompt with each comment.
- rejected: an agent proposed giving `query` only to the lines that use it; the owner rejected it, because it saves only the review and test lines' part (641 of 3,936 calls to the model), those lines lose the tool, and decision the-flow-names-its-tools gives every cell the same tools.

### decision a-tools-result-is-kept-whole-and-given-cut
A tool's result is kept whole in the work's records; when a round is given it cut at the tool's limit, the cut names a file in the temporary directory that holds the whole result.
- replaced: Keeping a result that was too large only in a file on the engine's machine, and giving its path, was on main; the owner changed it, because an agent on another machine cannot read the engine's file, and he asked that the agent be told the result was too large.
- rejected: an agent proposed that an agent read the rest of a cut result from the records in parts by queries; the owner rejected it, because the results are hidden from agents and the store reads no value past 64 KB, while a file has no such limit.

### decision what-a-failed-test-said-is-kept-whole-and-given-within-a-bound
What a failed test said is kept whole in the records; a round is given at most the bytes the `run_tests` words allow of it, in a tool result and in a block of test results, saying where the whole is.
- replaced: Giving what a failed test said whole, up to its result's bound, was on main; the owner changed it, because one test that printed its whole state took the room of the others, and a check of 3.5 million characters was too long for a round (data: `research/prompt-size-measured.md`).
- rejected: an agent proposed cutting what a failed test said as the result is formed, so that the records keep only the cut; the owner rejected it, because the records keep what ran whole (principle the-past-as-it-ran), and a result is kept whole and cut when given.
- rejected: an agent proposed the same cut with the whole of each cut test kept as a second record in a new table; the owner rejected it, because large content would be stored twice, and nothing needs the second copy.

### decision a-call-the-host-cannot-carry-out-for-now-is-held-and-asked-again
A `run_tests` call that GitHub's limit or fault, a run no machine takes or a network fault keeps from running stays open: the records hold it until a wait of the engine's ends, then it is asked again.
- replaced: Giving the agent such a failure as the call's result, in the words for a check that could not run, was on main; the owner changed it, because none of these is the work's fault, and a cell given one could only stop and ask him.
