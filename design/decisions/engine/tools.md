# The tools

The tools an agent asks the engine for through its return, which tools there are, and what their results give the agent.

### decision tools-are-asked-for-in-the-return
An agent asks for a tool in its return; the engine runs it and gives the result to the same session, which goes on from it.
- rejected: an agent proposed tools as cells of the engine on the chart, each running what a return lists; the owner rejected it, because a tool only turns input into output and decides no route: it is given in the agent's configuration, not drawn.
- rejected: an agent proposed calling tools during the round, through an engine channel that the agents' program reaches; the owner rejected it, because once the return is back the round has ended with the intent to call a tool, and the engine only runs it and resumes the session.
- rejected: an agent proposed making the quick reads tools of the program, called during the round; the owner rejected it, because to the model both ways are one tool call, and of the costs claimed for a return only one barely held up.

### decision a-fork-is-sent-a-rounds-message-by-the-engine
`fork` can have the engine send a round's kept message, alone, to a fork begun at the last earlier round that reached its session, and gives the whole return; the asker is not given the message.
- rejected: an agent proposed the engine giving the message as the question of a fork asked as before; the architect rejected it for the owner, because the words around it change what is tried, and a late starting round passes falsely.

### decision a-measurement-is-a-request-of-run-tests
A request of `run_tests` may name measurements its project declares, with the inputs and resolutions it lets an agent set: the engine runs each in slices and gives each comparison's interval.
- rejected: an agent proposed no new capability, with performance measured by the project's own tests, which `run_tests` runs once on main's commit and once on the work's; the owner rejected it, because before and after would be two separate runs, not compared fairly on one machine in one run.
- rejected: an agent proposed keeping `publish` and a request by which the engine starts any workflow of the project on that branch; the owner rejected it, because it is a new mechanism, the engine would read its result and count its quota, and it overlaps `measure`, a second way to do the same.
- replaced: Leaving the commit of a request on a branch of the work's own, so that the agent could start a workflow on it itself with `gh` (`publish`), was on main; the owner changed it, because without `gh` an agent starts none, and a measurement is a request the engine runs.
- replaced: One measure workflow for each project, which timed scripts a request named and gave each timing in seconds, was on main; the owner changed it, because the projects measure throughput and p99 by workflows of their own, so each work started its runs by hand and asked him to wait for them.
- replaced: One run of each measurement, of a count of rounds its workflow fixed or an agent set, its file given as written, was on main; the owner changed it, because three projects each had a count and a stop of their own, and one measurement took up to 115 minutes.

### decision a-measurement-of-a-call-can-be-cancelled-alone
The owner or the overseer can cancel one measurement of a `run_tests` call under way: its unfinished slices are dropped, and the call's other entries and finished slices stay.
- rejected: an agent proposed cancelling only the whole request; the architect rejected it for the owner, because it would drop the tests, checks and measurements of the same request still needed, to be asked for and queued again.

### decision a-measurement-stops-each-piece-by-the-interval-of-its-ratios
A measurement is judged after 6, 12, 24, ... rounds, and each piece ends by the 95% interval of each side's ratios to the reference, its twin's the control, or when `too_long` would pass.
- rejected: an agent proposed ending a piece only where a side is told apart from the reference, or at `too_long`; the owner rejected it, because every piece the change leaves alone would then run to the limit.
- rejected: an agent proposed a look after every 6 rounds; the owner rejected it, because with a spread of twice the resolution 13.8 in a hundred comparisons with no change stop as changed (data: `research/measurement-rounds-by-data.md`).
- rejected: an agent proposed ending a comparison at the first look its twin's interval does not hold 1; the owner rejected it, because 3.0 to 12.3 in a hundred comparisons with no change then end with no conclusion by chance (data: `research/measurement-rounds-by-data.md`).
- rejected: an agent proposed one level for all of a run's comparisons; the owner rejected it, because a first interval then needs 12 rounds and comparisons with no change take 2.04 times the rounds (data: `research/measurement-rounds-by-data.md`).

### decision a-look-runs-in-slices-of-the-declared-rounds
A measurement may declare `slice_rounds`, the most rounds one slice runs; a look then takes several slices and is judged only when all its rounds have run.
- rejected: an agent proposed raising the project's job and total limits so that one run holds 6 rounds; the architect rejected it for the owner, because a run could hold the machine for hours and lose all of it on failure.
- rejected: an agent proposed that each project's measure script stop at a deadline and return whole rounds; the architect rejected it for the owner, because every project's script would have to change.

### decision a-measurement-is-kept-as-a-run-and-the-turns-it-asked-for
Each slice of a measurement is kept as a run with its jobs and base commit, and each turn it took on a machine as it was taken; the result says how long they held it and why it stopped.
- replaced: Keeping no run of a measurement, and the stretches a machine was held with no work and no ending, was on main; the owner changed it, because the records held no measurement, so no one knew how long one really held a machine and no review could challenge whether it was worth it.
- replaced: Keeping a turn only when it ended, so that one under way as the engine stopped was lost, was on main; the owner changed it, because a measurement whose run the engine found again after a stop had no time its turn began, and no one knew how long it held the machine.
- rejected: an agent proposed keeping no turn as it is taken, a turn found again taking the time its run was made at GitHub as its beginning; the owner rejected it, because that time is only a late bound that leaves out the wait before the run, such as 132 s in one turn.

### decision a-tools-result-is-no-datum
A tool's result is not a datum for the cell that asked for it: the run that asked goes on with it, and it runs no cell.
- rejected: an agent proposed treating a tool's result as a new datum for the cell that asked for it; the owner rejected it, because what the cell asked for comes back within the same run, which is not a new run and wakes no other cell.
- rejected: an agent proposed a sentence in the design of data saying that a run's own results and send-backs continue that run; the owner rejected it, because that sentence was itself a new mechanism.
- replaced: A tool's result being no datum for any cell was on main; the owner changed it, because the test review must judge the evidence against what each call of `run_tests` gave, which no other record gives it whole, so the engine also writes it as a datum of its own.

### decision a-cell-asks-a-fork-by-a-tool
A cell of the engineer or the study flow asks a fork of a past round by the tool `fork`; the engine keeps each call and its result as the datum `fork_runs` where its flow has one.
- rejected: an agent proposed leaving the study flow without the tool, its forks run in the research of the work that changes what it studied; the owner rejected it, because the results would be buried there, not a conclusion of their own, and one review would judge the measuring and the change.
- replaced: Asking a fork only of a work that has ended was on main; the owner changed it, because the architect's work never ends, so a change to its rules or cells could not be tried on a fork in the flow before the merge.
- rejected: an agent proposed no tool, the architect running outside the flow the forks the engineers ask for; the owner rejected it, because the verification stays inside the work, drawn on the flow, and does not wait for a person.
- rejected: an agent proposed writing the calls of `run_tests` and of `fork` as one datum; the owner rejected it, because it changes the name and meaning of the datum the test review reads and the words of its task, and mixes two very different results in one.
- rejected: an agent proposed no datum of the calls, the implementation giving the fork's answer in its evidence; the owner rejected it, because the test review could then only trust what the implementation wrote, which breaks article 2.

### decision a-fork-can-be-previewed
A `fork` call with `preview` says without calling a model whether the round can be forked, what its session held, the cache's state, a likely cost and the blocks `into` may name.
- rejected: an agent proposed a cost ceiling in the fork request, refused where the estimate passes it; the architect rejected it for the owner, because the asker would guess the ceiling before seeing the facts, and a wrong estimate would block or let through wrongly.

### decision a-fork-tool-failure-gives-only-known-facts
A fork tool result with no answer gives known facts (start, stage, error, a file not kept, model calls, what is unknown) and, of a fork not isolated, the return it gave; no raw program output.
- rejected: an agent proposed including filtered and redacted excerpts of program errors; the architect rejected it for the owner, because redaction needs upkeep and could still disclose private content.
- replaced: Giving only the reason where the fork's return left the asked block empty was on main; the architect changed it for the owner, because the asker had paid for the return and could not see what it held.

### decision isolated-forks-read-the-design-tree-through-the-engine
A same-project fork may ask the engine for ranges of original design files and lists of eligible paths, and its reading summary is available through query.
- rejected: an agent proposed using the program's native file reader in a separate checkout; the architect rejected it for the owner, because the engine can verify the exact scope and text of each reply through its own reader (data: `research/fork-design-reads.md`).
- rejected: an agent proposed asking for file names only from the original session; the architect rejected it for the owner, because the trial must let the agent discover which files bear on the task.
- rejected: an agent proposed permitting an isolated trial across projects; the architect rejected it for the owner, because the recorded project gives the needed file access boundary.
- rejected: an agent proposed keeping reading details for recovery alone; the architect rejected it for the owner, because an engineer must be able to verify the reads after a withdrawal or restart.

### decision isolated-forks-are-rehearsed-against-a-stand-in
Before each start of an isolated read, the installed program is run on a copy of the recorded session against a local stand-in, and the fork starts only where no request held what it must not.
- rejected: an agent proposed forwarding every request of the fork through the engine and judging each; the architect rejected it for the owner, because the engine would stand in the path of every read's model calls and hold the account's token there.
- rejected: an agent proposed only dropping the pinned version; the architect rejected it for the owner, because the exchange's checks cannot see what the program adds to a request, which the version alone guarded against.
- replaced: Accepting one fixed CLI version was on main; the architect changed it for the owner, because every upgrade of the CLI stopped isolated reading, and naming the new version would only last until the next.

### decision tests-run-where-the-host-checks
`run_tests` allows conflicts with main in batch mode, runs locally on a local host and sends only what the batch item names to the machine reached over ssh, all else to GitHub.
- replaced: The machine stopping a request at five minutes and handing one it found too large to GitHub was on main; the owner changed it, because only the batch asks it, and its whole check there would do the same work again.
- replaced: Sending every work's named and reach checks to that machine was on main; the owner changed it, because one machine cannot carry dozens of works at once, and an answer in a minute or two from GitHub lets more run side by side.
- replaced: Refusing to test a branch in conflict with main was on main; the overseer changed it for the owner, because a batch can resolve the conflict after the engineer has tested the branch.
- replaced: Sending every fast request through GitHub was on main; the owner changed it, because on 73 works answers took about 13 minutes at the mean and the same builds 6 seconds at the median directly (data: `docs/direct-checks-and-batches.md`).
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
- rejected: an agent proposed that the engine work out which tests a change affects and run those; the architect rejected it for the owner, because the changes that broke were to flow words and fixtures, which nearly every test depends on, and the working out would be kept.
- rejected: an agent proposed also reading the logs and artifacts of any run by its number; the architect rejected it for the owner, because every project's agents could then read any run of the repository, and how much of an artifact to give would need rules.

### decision a-run-that-names-only-checks-is-not-told-test-results-are-missing
A run that names no test is not told test results are missing: with a passed check it says no test was named and what came of its JUnit files; an unreadable file says why.
- replaced: Telling a names-only run with no JUnit file that no test's result is known was on main; the architect changed it for the owner, because a normal run read as a failed one.
- rejected: an agent proposed that a project declare which checks run tests, and that a declared check which passes without JUnit results be named in the result; the architect rejected it for the owner, because it adds a declaration key and an engine rule for a case the repository has not had.
- rejected: an agent proposed saying nothing of result files where no test is named; the architect rejected it for the owner, because a check that runs tests and uploads no result would then pass as normal.
- rejected: an agent proposed an exception to principle nothing-passes-for-normal for a names-only run; the architect rejected it for the owner, because a sentence said beside the passed check meets the principle.

### decision no-cell-runs-the-tests
No cell of a flow runs the tests a cell asks for: they stay a call within that cell's run.
- rejected: an agent proposed a cell of the engine that runs the tests each cell asks for, with the request and the result as data; the owner rejected it, because it was there only to show a cell's CI run on the page, and a row for each tool on the chart shows that just as well.

### decision the-commit-of-the-lock-files-is-put-in-the-worktree-by-the-locked-update
The commit of a work's lock files is put into its worktree by the update of decision a-checked-out-main-moves-only-by-the-locked-update, with the work's branch in place of main; no `git merge` is run.
- replaced: Taking the commit into the worktree by `git merge --ff-only` was on main; the architect changed it for the owner, because under `-s ours`, `-s subtree` or `pull.twohead` it made an extra merge commit and overwrote an ignored file (data: `research/ignored-files-on-local-main.md`).

### decision a-workflow-a-push-starts-is-read-when-the-request-names-it
When `run_tests` names a workflow file in its commit, the engine follows only the run its branch push started, by number, and reports GitHub's conclusion, jobs, steps and printed text.
- rejected: an agent proposed reading every run the push started with no workflow named; the architect rejected it for the owner, because the engine cannot know how many runs will appear or when all are there, so calls would wait extra or miss one.

### decision a-pushed-run-is-cancelled-only-after-its-intent-is-kept
For the first attempt, the engine keeps the wait limit across retries, saves the intent before sending one cancellation request, saves a confirmed reply and tells the work when the reply is unknown.
- rejected: an agent proposed sending the cancellation again after a retry timed out; the architect rejected it for the owner, because GitHub can accept a request while still listing the same attempt as running.

### decision every-project-meets-one-contract-for-its-tests
A project's tests meet one contract: JUnit results, one name each, fast and full workflows with declared inputs, nightly tests listed; CSV for measurements and step seconds, a nightly run's by commit.
- rejected: an agent proposed that each project describe its own CI (its workflows, and how they are dispatched, read and name their tests) and the engine run it as described; the owner rejected it, because the projects are all his, and any of them can be changed to one general, reasonable design.
- replaced: Matching a named test to a log's tests by its whole name, a `::` ending or its binary's name was on main; the owner changed it, because the name the results give a test is the name an agent asks for it by and the name the fast workflow filters by.
- replaced: The fast workflow running lint besides the named tests was on main; the owner changed it, because a fast run should only build and run the tests needed, and everything else goes to the full workflows, run once at the end.
- replaced: The fast workflow declared in the installation's settings was on main; the owner changed it, because the installation keeps only what belongs to the machine: its tokens and the runners it has.
- rejected: an agent proposed having no fast workflow, with every check running the whole suite, which took two or three minutes; the owner rejected it, because much work had gone into the fast CI, with a machine of his kept to run what an agent needs within half a minute.
- replaced: A contract of workflows that take only a commit, a call, tests and checks was on main; the owner changed it, because how long a test may run comes from the history of the tests' times, which only the engine holds.
- replaced: A fast workflow that takes a commit, a call, the tests, the checks and a test's stop was on main; the owner changed it, because a fast run must keep to the budget the engine gives it, and keep what it builds for a work across that work's runs.
- replaced: A fast run's results only in one artifact, with no step seconds, was on main; the owner changed it, because the seconds of a lint's steps, as the 82 to 424 s of one request, could not be read by the engine, so a slower step was seen only by reading logs afterwards.
- rejected: an agent proposed reading only the seconds of the Rust and page commands, the lint uploading nothing; the owner rejected it, because a slower lint, which the real example was, would be told to no one.
- rejected: an agent proposed a job that merges the artifacts of the jobs into one, as the full workflow does; the owner rejected it, because every request that lints would wait for one more job to start: a median of 2 s, one in ten 236 s (data: `research/fast-step-bases-measured.md`).
- replaced: A declaration that may leave out the fast or the full workflow was on main; the owner changed it, because `run_tests` runs only the fast workflow and the check before the merge only the full ones, so a project without one cannot have its tests run or its work checked.
- replaced: A declaration that names one runner for each workflow (`runner`) was on main; the owner changed it, because the engine picks among machines, so each workflow names those it may run on in order (`runners`) and takes the one picked as an input.
- rejected: an agent proposed also reading the old `runner` key as a list of one while projects change; the owner rejected it, because it would be a second way to write the same thing, which someone must remember to remove.

### decision a-steps-ending-is-told-in-a-status-file-beside-its-seconds
A project may tell whether each step ended well in `<command>.status.csv` beside the seconds file, `ok` or `failed`; a step it tells nothing of counts where its job passed.
- rejected: an agent proposed that a seconds file's row is by contract a step that ran to its end, the engine not looking at job results; the architect rejected it for the owner, because the engine cannot find a script that breaks it, and Whitefoot's proof script would keep the false observations.
- rejected: an agent proposed an optional last column in the seconds files; the architect rejected it for the owner, because the engine now running refuses a seconds file with another header width, and the results of every run until the engine changed would be unreadable.

### decision a-runner-says-the-near-names-of-a-name-it-has-no-test-of
A runner may write, in the root properties of a results file, the nearest names of the commit's tests to each requested name it holds none of; the engine says them beneath that name's not-run line.
- rejected: an agent proposed that the engine find the near names in `tests_on_main`; the architect rejected it for the owner, because a work's own new, moved or renamed tests are not on main, so the case that started the item would still lose rounds.

### decision a-steps-budgets-are-given-in-a-file-of-their-own-beside-the-seconds
A project gives its steps' budgets in files ending `.budgets.csv` beside its files of seconds; the engine compares them and says a step over its budget in an observation, holding no work.
- rejected: an agent proposed a fifth column, the budget, in the files of seconds, the four-column header no longer read; the architect rejected it for the owner, because a project still writing four columns, this repository included, would have every run's results unread until its scripts changed.
- rejected: an agent proposed the declaration say where the project's own table of budgets is and how it is read; the architect rejected it for the owner, because the engine would read a format of the project's own, or the declaration would describe one, and one thing would be said in two places.

### decision a-hosted-job-reports-its-machine-beside-its-step-times
A hosted fast job reports the machine for its step times in one `machine.csv` beside its timing files.
- rejected: an agent proposed writing the machine fields on every timing row; the architect rejected it for the owner, because that repeats the data and makes workflows wait for an engine that reads the new columns.

### decision a-project-declares-one-input-for-the-lot-manifest
A project may declare one common input that carries the lot manifest to the fast and all full workflows checking a lot's commit, including when the lot contains one work.
- rejected: an agent proposed opting in one workflow at a time; the architect rejected it for the owner, because a new workflow or a change of search method could leave a check without the manifest.
- rejected: an agent proposed requiring the input for every project; the architect rejected it for the owner, because projects would have to update their workflows together even if they did not use the manifest.

### decision a-lot-manifest-and-its-digest-use-one-input
The lot manifest input is one JSON object holding the versioned manifest and its SHA-256 digest, calculated over the manifest's compact UTF-8 JSON in the specified field order.
- rejected: an agent proposed sending the original text and its digest in two inputs; the architect rejected it for the owner, because every workflow would have to declare both inputs and check that they arrive together.

### decision agents-read-the-records-by-one-query
Agents read records with `query` and cell inputs with `version`; `item_text` reads an item's numbered block text and its directory, and the architect reads computed views with `look`.
- replaced: Reading other items' text only through SQL in the engineer flow was on main; the architect changed it for the owner, because the review had to locate versions and split long texts by hand.
- rejected: an agent proposed extending `version` to other items; the architect rejected it for the owner, because the tool for a cell's own inputs would also have to read other items.
- rejected: an agent proposed that the engine give each round everything it might need from the records; the owner rejected it, because SQL is needed: an agent given a query, the store and a short description gets what it wants on the first try, while what the engine gives is a guess.
- rejected: an agent proposed a few fixed commands for reading the records; the owner rejected it, because fixed commands grow with every question, and a query reads more easily than commands wrapped around it.
- rejected: an agent proposed giving agents the item's data as files or commands; the owner rejected it, because the engine and the agents may be on different machines, and the way into the store is his to control.
- rejected: an agent proposed that the architect read what it needs through `query`; the owner rejected it, because reading through `query` was awkward and often went wrong, and the architect, which deals with items all day, needs a tool made for what it does.
- replaced: The installation's switch for `query`, off until the owner turned it on, was on main; the owner changed it, because the flow's cells use the tool, so it is always open.
- replaced: Setting the tool's four bounds in the installation was on main; the owner changed it, because they are the same on every machine.
- replaced: Giving cells the list of every item as an input was on main; the owner changed it, because the whole flow was to drop the list in favour of the tool, since a list of every item grows with the items.
- replaced: Giving a query's rows as one escaped JSON string was on main; the owner changed it, because the form belongs to the flow and the engine follows it: the engine once changed it on its own and stopped a work by disagreeing with the flow.

### decision a-stored-value-over-the-bound-is-read-in-parts-by-part
A stored value longer than a value may be is read by `part(table, column, rowid, from, length)`, on a connection of its own; the query's own bound on every value stays.
- rejected: an agent proposed raising the bound on every value; the owner rejected it, because it only moves the wall and a call of `instr` or `replace` takes 0.88 s at 256 KiB and, by a guess, 14 s at 1 MiB, past the 5 s stop (data: `research/query-value-read-measured.md`).
- replaced: Failing every row that held a stored value over 64 KiB, even for `substr`, was on main; the owner changed it, because the 72,291-byte conclusion of an item could not be read at all, so two works asked the owner and the architect copied sections into their backgrounds.

### decision a-cell-reads-its-datas-versions-by-version
An agent asks `version` in its return for a version of a datum its cell is given, by the datum's name and number, and is given it as a message gives a datum's latest, not bounded by `given_bytes`.
- replaced: Reading an earlier version only through `query`, by its place in the records, was on main; the owner changed it, because a review in a new session spent four rounds of queries finding the version it last reviewed and stopped at its limit of calls.
- rejected: an agent proposed writing each version of the data of a work's cells to a file of the temporary directory before every round, for the agent to read with its own tools; the owner rejected it, because with a tool the records show which version an agent asked for.
- rejected: an agent proposed giving every version of each datum in every message; the owner rejected it, because the message would grow with every version, most of them never read.

### decision the-stores-comments-are-what-agents-are-told
A session is given the columns of the tables `query`'s file lists; a query reads every table's description from `table_descriptions`; what the schema marks hidden is left out of both.
- replaced: Listing the columns of every table open to agents was on main; the owner changed it, because the list had grown to 7,500 characters in every session and fewer than 30 works had read 74 of its 135 tables in three weeks.
- rejected: an agent proposed a layer of views for agents, one for each need; the owner rejected it, because a view for each need is a guess, and many views will not fit in the context.
- rejected: an agent proposed no views and no description, with an agent reading `sqlite_master`; the owner rejected it, because an agent would then not know what the store holds and how, which a short text kept with the tables tells it.
- replaced: Giving the agents the whole of `db/schema.sql` as a rule was on main; the owner changed it, because it is over 20 KB of context and belongs in the tool.
- replaced: Every table and column open to agents was on main; the owner changed it, because a few columns hold this machine's paths, or raw text that may hold them.
- rejected: an agent proposed keeping `query` closed; the owner rejected it, because cells such as the research need it to look up earlier works.
- replaced: The whole description of every table, made from the schema's comments, in each system prompt was on main; the owner changed it, because it had grown to 29,708 characters and each comment change changed every prompt (data: `research/store-description-trial.md`).
- rejected: an agent proposed adding a table's description to the result of the first query of a session that reads it; the owner rejected it, because that first query is written without it (7 of 10 right with names alone), and the engine must keep which descriptions each session holds.
- rejected: an agent proposed keeping the whole description and hiding the installation's tables from agents; the owner rejected it, because those tables could then not be read, and the description would still grow with the schema and change the prompt with each comment.
- rejected: an agent proposed giving `query` only to the lines that use it; the owner rejected it, because it saves only the review and test lines' part (641 of 3,936 calls to the model), those lines lose the tool, and every cell is given the same tools.

### decision agents-read-what-a-call-was-not-its-text
Of a tool call an agent reads its tool, the earliest same request in its cell's row of calls or return, a query's failure and reads; request and result are hidden there, not in a datum of calls.
- rejected: an agent proposed also opening the requests' text; the architect rejected it for the owner, because every project's agents would read that text, which cannot be taken back and may hold this machine's paths.
- rejected: an agent proposed opening the requests and their results; the architect rejected it for the owner, because results often hold this machine's paths, as test output and the places of result files.
- rejected: an agent proposed agents reading a round's told message in their project; the architect rejected it for the owner, because it holds calls' requests, results and machine paths.
- rejected: an agent proposed agents reading that message with machine paths replaced; the architect rejected it for the owner, because it would not be the message, and rules the engine must keep would miss forms.

### decision a-tools-result-is-kept-whole-and-given-cut
A result is kept whole only where its tool brings in what the store lacks; a round's results are given whole within a total from the latest, older ones as a sentence naming a file or to ask again.
- replaced: Keeping every tool's result whole was on main; the owner changed it, because a result the engine works out from its own records is a second copy of what the store holds, and only what comes from outside is worth keeping.
- replaced: Writing every tool's whole result to a file was on main; the owner changed it, because a result that can be worked out again needs no file, the architect's work never ends, and a file for each `look` would grow without end.
- rejected: an agent proposed leaving out only results that can be worked out again, within 192 KB, keeping every kept result whole; the owner rejected it, because a kept result then had no bound and what a round does not use next is of no use later.
- replaced: Keeping a result that was too large only in a file on the engine's machine, and giving its path, was on main; the owner changed it, because an agent on another machine cannot read the engine's file, and he asked that the agent be told the result was too large.
- rejected: an agent proposed that an agent read the rest of a cut result from the records in parts by queries; the owner rejected it, because the results are hidden from agents and the store reads no value past 64 KB, while a file has no such limit.

### decision a-result-a-datum-gives-is-kept-once-whole-in-its-version
The result of a `run_tests` or `fork` call that a datum holds is kept once, whole, in the datum's version, and the call's record points at it; a block bounds what a round is given of it.
- replaced: A cut copy in the datum beside the whole result in the call's record was on main; the architect changed it for the owner, because the same result was stored twice and the reviewer could not read what was cut, such as the table printed at the end.
- rejected: an agent proposed keeping the whole result where agents cannot read it, with a reference in the datum; the architect rejected it for the owner, because a reviewer could not search it by query, and each reader of the record would build the text, which is more code.
- rejected: an agent proposed bounding these versions by the general bound of a message alone; the architect rejected it for the owner, because a test review could be given up to 64000 bytes of each of five results, and cost clearly more when results are large.

### decision a-checks-output-is-kept-whole-and-given-as-a-tests-output-is
Check results stay whole, and push-run excerpts omit confirmed successful checkout logs and runner headers, prioritizing conclusions and first reports only when eligible output exceeds the bound.
- rejected: an agent proposed excerpting successful checkout and runner headers where room remained; the architect rejected it for the owner, because step status is enough in the excerpt and the complete result gives the checkout details.
- replaced: Giving named push-run sections in log order, cut like failed test output, was on main; the architect changed it for the owner, because successful checkout put the actual report too far into the reply.
- replaced: Keeping only the last 4000 bytes of the step that failed a job with no failed test of its own was on main; the architect changed it for the owner, because a proof check with many long errors could not be read whole, and two extra runs were spent reading them in parts.
- replaced: Keeping only the last 4000 bytes of the local check command's output in a verdict, with no file, was on main; the architect changed it for the owner, because a check with many long errors could not be read whole on the local host either.
- replaced: Giving a round the first 20000 bytes of the local check command's output in `run_tests`, its end cut off, was on main; the architect changed it for the owner, because the errors are at the end of the output, and the same cut as GitHub's gives its beginning and its end.

### decision a-cut-results-file-is-for-the-round-it-is-given-to
The file that holds a result whole is written, from what the work and the store hold, as a round given that result is made ready, and is kept for that round alone.
- replaced: Writing at every round the file of every cut result the work had, so that each stays as young as the work's last round, was on main; the owner changed it, because what comes back is used at once by the next round, and once that round has run it is of no use.
- rejected: an agent proposed keeping the files the session's messages name, those of the calls the round is given and those the session holds; the owner rejected it, because a result the next round does not use will not be used later.
- rejected: a reviewer agent proposed keeping the files named since the session's previous compaction; the owner rejected it, because a result the next round does not use will not be used later.
- rejected: a reviewer agent proposed pointing a cut result at a reading the engine answers from the store, so that no file is needed; the owner rejected it, because once the round given the result has run, the result is of no use.
