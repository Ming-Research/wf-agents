# The host

Where a project's repository is hosted, GitHub or the local repository, and what the engine does there to check and merge a work.

### decision one-interface-for-the-host
The engine reaches a project's host through one interface: on GitHub it pushes the work's branch, opens a pull request, runs CI and merges there; with a local host it does all of it in the clone.
- rejected: an agent proposed doing every work in the local repository alone, running its check command and merging the branch there; the owner rejected it, because the project's rules have every change go through a pull request and its tests run only in CI.

### decision the-engine-acts-on-github-as-its-app
The engine makes every call of GitHub, through gh and git over HTTPS, as a GitHub App of its own, with a token of the App's installation that curl gets anew before it expires.
- replaced: A token in the engine's environment, the owner's own sign-in of gh, was on main; the owner changed it, because the engine shared that sign-in's 5,000 calls an hour with the owner and the assistant, and when they ran out the checks before the merges failed for hours.

### decision the-github-host-reads-the-configuration-at-each-use-of-the-token
Before every fetch, push and listing that carries the token, the GitHub host reads the repository's git configuration itself and refuses what could send the token elsewhere or run a program with it.
- rejected: an agent proposed handing the host the listing the act had just read, so that it is read once; the owner rejected it, because the host's read is the check nearest to the token, costs one start of git a minute a project and does not grow with the works running.

### decision the-local-main-follows-the-main-the-github-host-fetched
After the GitHub host fetches main, it moves local main to that head by decision a-checked-out-main-moves-only-by-the-locked-update, in a checkout on main with nothing uncommitted.
- rejected: an agent proposed also moving a checked-out main where its folder has uncommitted changes; the architect rejected it for the owner, because it is a second rule for the same act, and where the changes overlap what main changed, as here, it moves nothing.
- rejected: an agent proposed never moving a main that is checked out anywhere; the architect rejected it for the owner, because main would stay old wherever it is checked out, and the local host's merge keeps its own rule.

### decision an-unchecked-local-merge-is-made-in-a-repository-of-its-own
With no check, the local host merges in its own repository, work side first, by the project's attributes and drivers, landed by decision a-checked-out-main-moves-only-by-the-locked-update.
- rejected: an agent proposed making it in a temporary checkout that shares the project's configuration, refusing where the two sets of rules differ; the architect rejected it for the owner, because some projects that could merge would stop for the owner over a configuration difference.
- replaced: Making it by `git merge`, with main's merge options and `pull.twohead`, was on main; the architect changed it for the owner, because one thing is done one way, and two merge algorithms drift apart.

### decision a-checked-out-main-moves-only-by-the-locked-update
The engine moves a checked-out main to a commit by one update that holds the index and the branch, keeps every ignored file and refuses where the branch or settings changed; it never runs `git merge`.
- replaced: `git merge --ff-only --no-overwrite-ignore` was on main; the architect changed it for the owner, because under `-s subtree` or `-s ours` it made an extra merge commit and overwrote an ignored file, and it moved the branch checked out when it ran.
- rejected: an agent proposed keeping `git merge` for the follow, its options replaced on the command; the architect rejected it for the owner, because Git cannot bind it to the branch checked, so a switch in between moves the other branch (data: `research/ignored-files-on-local-main.md`).

### decision an-uncertain-local-update-waits-for-the-owner
A local update of the owner's checkout (a merge or a move of main) that stops where files may have changed, main not known to have moved, leaves the checkout, index and locks and says what was done.
- rejected: an agent proposed a record of each update that a restart reads to finish the update by itself where the checkout is still that update's; the architect rejected it for the owner, because the engine would keep that record and more interrupted states for good, with checks at every update.

### decision the-engine-merges-the-pull-request
The engine merges a work's pull request itself once the check before the merge passes; the owner reviews no pull request.
- rejected: an agent proposed asking the owner to review a work's pull request before it merges; the owner rejected it, because he reviews no pull request, as the process already said, and his questions go where he works.

### decision the-check-judges-the-commit-that-lands
The whole check judges the exact commit that lands: a lot's last landing, each made on the one before it, or the last commit of a batch's branch, which lands as it stands.
- replaced: Making a batch's landings anew from its mender's merges, with all repairs in one commit, was on main; the owner changed it, because what was mended and reviewed was then not what landed, and two forms had to be kept in step.
- rejected: an agent proposed GitHub's merge queue; the owner rejected it, because it cannot be used for every repository and knows only the required checks, and two ways would give two sets of rules.
- replaced: Judging the engine's merge of main into the work's branch, and making the commit that lands at the merge, was on main; the owner changed it, because in a batch a later work's commit is built on the one before, which cannot be in its branch, and a review reads main to the branch's head.
- rejected: an agent proposed code that knows a commit an earlier engine's check passed and checks the work again at once; the owner rejected it, because it serves one install alone and needs an item to take it out, and installing while no work waits between its check and merge avoids the case.

### decision a-commit-that-cannot-land-is-made-again-by-the-check
A look between the check and the merge sends the work back where main's head is not the parent of the commit passed, or of its lot's first, and main does not hold it; the check makes it again.
- replaced: The merge refusing such a commit and trying again after a wait, the check running again only once main moved, was on main; the owner changed it, because with main unmoved the work held the project's turn through merges that could not land, and the others waited.

### decision the-check-pushes-the-commit-it-judges-to-a-branch-of-its-own
GitHub judges on `wf-check/<branch>/run/<run>[-<place>]`, released at verdict unless reserved for early completion. The prefix owner keeps it for retry and releases it after cleanup, also on relist.
- rejected: an agent proposed a ref outside the branches, under `refs/wf-agents/`; the owner rejected it, because whether GitHub takes such a ref and its CI checks it out could not be tried first, and a refusal would stop every merge until another change.

### decision a-lots-search-judges-every-earlier-commit-at-once
GitHub judges a red lot's earlier commits at once (a local host halves), sends back the first judged failing after the last judged passing, and cancels the rest once that is settled.
- replaced: Judging one commit at a time by halving was on main; the architect changed it for the owner, because each step held the project's turn while no other lot could be checked (data: `research/lot-search-at-once.md`).

### decision the-named-workflows-of-a-lots-earlier-commits-start-with-its-check
As a lot's check begins, the declared workflows are asked for on every commit before the last as a search step would ask; the search finds those runs, and those no step needs are cancelled.
- rejected: an agent proposed running them only on the commit before the last; the architect rejected it for the owner, because it saves about half as much check time, and merge speed comes first (data: `research/lot-prefix-checks-replayed.md`).
- rejected: an agent proposed running them only on the middle earlier commit; the architect rejected it for the owner, because it saves about 6% of check time against 18% (data: `research/lot-prefix-checks-replayed.md`).
- rejected: an agent proposed running the other full workflows on every earlier commit as a search begins; the architect rejected it for the owner, because after this it saves only about 1% more, for more jobs on every earlier commit (data: `research/lot-prefix-checks-replayed.md`).
- rejected: an agent proposed not starting them while many jobs already run; the architect rejected it for the owner, because the engine does not know how many jobs the account runs, and a project that sees runs queue can remove the names.

### decision one-likely-prefix-can-start-its-remaining-checks
While the tail waits, its listings may start one prefix per lot. All named workflows must pass from the first commit through the prefix, and one finish red on the next commit before the tail.
- replaced: Waiting for the tail and search to finish before starting the remaining checks was on main; the architect changed it for the owner, because starting one evidenced prefix saved an estimated 445 s in 12 replayed lots (data: `research/lot-prefix-completion.md`).

### decision a-passing-lot-records-the-runs-it-was-judged-by-on-its-last-commit
GitHub records each hosted run and attempt or passing machine call on the checked tip, after reservation for batches and on a pass for lots that declare publication.
- rejected: an agent proposed an annotated tag on the tail, pushed with main in one atomic push; the owner rejected it, because each lot would leave a tag for good that clones and git describe see, and keeping them few and their writer proven needs a deletion rule and a tag ruleset in every project.

### decision a-batch-check-runs-every-workflow-to-its-end
A batch's check follows every workflow to its end, so that its mender has every failure at once, while a lot's is judged by the first sure failure.
- replaced: Judging a batch by its first sure failure, as a lot, was on main; the owner changed it, because the mender then learned of each further failure only from another whole check.

### decision a-batch-is-checked-on-its-machine-alone
Where a project has a batch machine, a batch's whole workflows and what its agents name run there alone, and wait for it while it is away or gives no verdict for a fault of its own.
- replaced: Running them hosted where the machine was away or gave no verdict was on main; the owner changed it, because a repair tried in one place and judged in another fails again, and two ways are two things to keep right.

### decision a-promoted-build-can-go-to-hosted-checks
Where declared, the host sends the latest promoted build independently of landing. It resumes by draft and run number, records acceptance or refusal and reports an unresolved transfer as a work observation at the engine's retry limit.
- replaced: Keeping a promoted build on the batch machine alone was on main; the owner changed it, because hosted checks repeated the build for 26 to 40 minutes a batch and works starting from main repeated it too (data: `docs/direct-checks-and-batches.md`).

### decision a-work-is-checked-whole-before-a-batch-takes-it
In batch mode the full workflows judge each work's own commit against its own base, hosted, before its first review and again if its head has changed since.
- replaced: A list of the fast workflow's checks for what a change reaches was on main; the owner changed it, because a second list falls behind the full check, and a batch should find only what comes of joining works.

### decision the-check-before-the-merge-is-the-full-workflows-once
A lot's last commit runs full workflows together (one after its early run), first checks; slow tests, red jobs rerun once (none recurring); red first check or sure fail cancels; search: fails, guards.
- replaced: Running the whole check on each commit a search judges was on main; the owner changed it, because a step of only what failed took 341 s and 29.8 job-minutes against 457 s and 78.9 whole at Whitefoot, 1.09 times the works an hour (data: `research/lot-search-steps-measured.md`).
- replaced: Judging the merge by the checks GitHub ran on the pushes of the pull request was on main; the owner changed it, because the full workflows are dispatched on the exact commit, once, before the merge.
- replaced: Running the full workflows one after the other was on main; the owner changed it, because the check took their sum: 23.7 minutes at the median in 78 rounds of Whitefoot's check, though the slowest workflow's longest job takes 7.0 (data: `research/merge-check-workflows-together.md`).
- replaced: Running the full workflows alone was on main; the owner changed it, because 21 of Whitefoot's 242 merge checks were red in static or proof, which a run of those two finds in a median of 111 s against the full set's 448 s (data: `research/premerge-first-checks-measured.md`).
- rejected: the owner proposed running the first checks before the full workflows, and these only once they pass; the owner rejected it, because each check that passes would wait about 111 s more, 448 s becoming about 559 s (data: `research/premerge-first-checks-measured.md`).
- replaced: Waiting for every full workflow to end before judging the commit was on main; the overseer changed it for the owner, because a lot that had failed already held the merge turn until its slowest check ended (data: `research/certain-red-lot-waits.md`).
- rejected: an agent proposed letting the other workflows end while the search begins, their results used too; the overseer rejected it for the owner, because the turn would still be held until the proof check ends (data: `research/certain-red-lot-waits.md`).

### decision the-full-workflows-are-sent-the-kind-of-their-run
A project that names the kind input has each full workflow sent the kind of its run: check, precheck or ahead; fast workflows are never sent it; the engine does not check that workflows declare it.
- rejected: an agent proposed reading each workflow file before a start to check its declaration; the architect rejected it for the owner, because it adds cases to every start, while a project adds a few lines to each workflow.
- rejected: an agent proposed a fourth value for the runs that are not formal checks; the architect rejected it for the owner, because no current work needs those runs told apart.
- rejected: an agent proposed recording a workflow that does not declare the kind input as an engine observation on this work; the architect rejected it for the owner, because a wrongly written name is rare and each check already shows it, so a new write path in the engine is not worth it.
- rejected: an agent proposed recording such a workflow as a project-level engine observation, written when the declaration is read; the architect rejected it for the owner, because a wrongly written name is rare and each check already shows it, so a new write path in the engine is not worth it.
- rejected: an agent proposed recording such a workflow as a sentence in each check's observations; the architect rejected it for the owner, because the engine does not read the workflow files, so it cannot find such a workflow.

### decision the-next-lots-slowest-checks-start-early
A lot taking the turn starts the ahead workflows of the next, never merged, unless all its works are in a check before their turn; its check waits for a run of what it checks, then judges by its own.
- replaced: No check of a lot before its turn was on main; the architect changed it for the owner, because one early workflow adds one main job a lot, not what put running lots ahead past GitHub's limit, and saves an estimated 9% of check time (data: `research/early-next-lot.md`).
- rejected: an agent proposed holding and retrying a failed early start or look, as other steps are; the architect rejected it for the owner, because the run only saves time, and waiting for it would delay the next lot's check by more than it saves.

### decision a-waiting-work-is-checked-on-top-of-the-lot-being-checked
Waiting works run the named workflows on the lot checked, as many as declared; a failure sends one back once that lot lands; its check follows a run still going if all beneath landed as checked.
- replaced: Cancelling a run still going as its work takes the turn was on main; the architect changed it for the owner, because a faulty work then waits for its lot's check and search, an estimated 20 minutes more 2 to 3 times a day; following the run sends it back early, delaying no sound work.
- rejected: an agent proposed that a work whose run is unfinished wait for it before it joins a lot; the architect rejected it for the owner, because it would delay the many works that have no fault.
- rejected: an agent proposed checking each waiting work on current main alone; the architect rejected it for the owner, because the next lot is chosen as main moves, so its works are seldom checked in time (data: `research/queued-works-against-new-main.md`).
- rejected: an agent proposed only having the next lot's early run find and send back the failing work; the architect rejected it for the owner, because it covers only the next lot, not the other waiting works.
- rejected: an agent proposed letting only works whose run passed into a lot, where any has; the architect rejected it for the owner, because it would have avoided 1 of 18 failed lots, and a model gives -7% to +4% merges an hour (data: `research/checked-works-first-replayed.md`).
- rejected: an agent proposed letting a run end though a work beneath did not land; the architect rejected it for the owner, because all 14 runs that ended on a lot the same workflow failed had failed too (data: `research/checked-works-first-replayed.md`).

### decision a-run-is-found-by-the-time-its-call-began
Read by date if recent runs miss the cutoff or merge discovery expires, use saved IDs, and recheck a complete miss once in the same window if a running sibling then ends and the miss would pause work.
- replaced: Reading every page of the workflow's list of runs was on main; the owner changed it, because main held 2,500 runs and GitHub gives only the latest 1,000, so the read failed and no `run_tests` or check could run.
- replaced: Reading only the latest 100 runs of the workflow was on main; the owner changed it, because 100 newer runs push a run out of them, and the engine, finding none, could not tell its own run from one never made.
- rejected: an agent proposed having GitHub return the new run's number at the dispatch, so a wait reads it by number from the start; the owner rejected it, because it is a second way beside the list read, which a 204 answer and a restarted engine still need, and the gap it closes is a few seconds.
- replaced: Finding merge runs only through listings was on main; the architect changed it for the owner, because a queued run can lack a call in its title through the discovery deadline, and saving the receipt identifies it before jobs exist and after a restart.
- replaced: Looking by date only at the deadline was on main; the architect changed it for the owner, because a run can become identifiable while another check finishes, and one more read of the original window before pausing can save another round without waiting longer.

### decision a-round-tried-again-reads-the-runs-the-round-before-asked-for
A retry matches saved inputs and source where recorded and uses the original lookup rules for legacy records, asking for missing runs subject to first checks, sure failures and runner availability.
- replaced: Each round of the check asking for runs of its own was on main; the owner changed it, because a round tried again redispatched every workflow, whether the runs the round before asked for were still going or had passed, and so held the merge turn longer.

### decision a-released-check-can-recover-its-predecessors-workflows
A formal check after release can reread matching workflows of its immediate interrupted predecessor once it rebuilds the same lot, with the original candidate dates.
- rejected: an agent proposed recovering dispatches only when the same formal check continues, rerunning every workflow when a new formal check begins; the architect rejected it for the owner, because release gives up the merge turn and a matching new check can preserve completed work.

### decision a-formal-check-indexes-its-kept-dispatches-in-memory
The engine builds a dispatch index as it loads the work's journal. Formal checks use it to find the dispatches for the candidate, workflow and effective inputs they need.
- rejected: an agent proposed saving the index alongside the journal; the architect rejected it for the owner, because building it when the work loads avoids a store migration and keeping two sets of records in sync.

### decision a-fault-on-a-look-at-a-run-ends-the-round
A fault of GitHub's on any look at a run the check judges by ends that workflow's wait and so the round, which the engine tries again after a wait.
- rejected: an agent proposed retrying the look a few times inside the wait before the round ends; the owner rejected it, because the retries would happen where the chart cannot show them, and it is one more mechanism to keep.

### decision github-request-errors-name-the-safe-route
Errors of explicit GitHub API requests, including installation token requests, give the method, safe route, available HTTP status and recognized reasons, and say when the cause is unknown.
- replaced: Putting GitHub's response text and command errors into the failure was on main; the architect changed it for the owner, because the text can echo credentials and signed addresses and a 404 did not identify its request.
- rejected: an agent proposed retaining error text after removing known sensitive values; the architect rejected it for the owner, because unfamiliar credential formats or private echoes could still enter the records.

### decision a-job-list-short-of-its-total-fails-in-passing
A run's job list short of its total, its page after the last empty, fails in passing and is read again; artifact and check-run lists short of their totals are refused at once.
- rejected: an agent proposed a set of rules of its own for a job list short of its total; the architect rejected it for the owner, because a short job list is one transient fault like the others, which the existing eight tries (about 20 minutes) already serve.
- rejected: an agent proposed shortening every one-time wait to about five minutes; the architect rejected it for the owner, because it changes a rule in use for every other one-time fault, which may need longer tries.
- rejected: an agent proposed reading the artifact and check-run lists again as well; the architect rejected it for the owner, because a check-run list stops at the 1000 most recent check suites, so a short one stays short.
- rejected: an agent proposed reading the artifact list again as well, the check-run list still refused; the architect rejected it for the owner, because GitHub's documentation gives no cap for an artifact list, so there is no evidence for that wait.

### decision a-failed-measurement-recovery-is-checked-at-the-next-start
When GitHub cannot establish whether an old measurement can still run on an engine-only machine, the engine reports the fault and keeps the machine closed until a startup check clears it.
- rejected: an agent proposed an operation on the system page to check one machine after the fault was handled; the architect rejected it for the owner, because a restart already gives a way to check it again.

### decision a-red-the-change-did-not-make-is-not-sent-back
A failure that repeats on main holds a lot, while a batch mends it along with any failure it caused and retries an incomplete check or a host fault.
- replaced: Waiting for main to pass in every project was on main; the overseer changed it for the owner, because a repair waiting in the queue could never pass a red main.
- rejected: an agent proposed requiring every project's fast workflow to run each test the check names without a budget; the architect rejected it for the owner, because a project may keep long tests out of its fast check, and writing one as skipped is a compliant answer.
- rejected: an agent proposed also running the full workflow on the checked commit again to tell whether a skipped test's failure is flaky; the architect rejected it for the owner, because most real failures would wait for two more full runs to spare a rare flaky one.
- replaced: Any red in the check holding the work until the owner let it go was on main; the owner changed it, because a red the change did not cause, such as a test that sometimes hangs, held every work it met for the owner.
- replaced: A full workflow red again with no failed test to explain it failing the commit at once was on main; the owner changed it, because while main broke a workflow, each lot's first work would be sent back with a red it had not made.
- rejected: an agent proposed running such a workflow on main only where the search found the lot's first commit red; the owner rejected it, because main's red would hold the lot only after about log2 of its size wasted steps, and the rule would sit in the search apart from the tests'.
- replaced: Running again on main only the tests that failed, and failing the work at once for a check run by name that was red, was on main; the owner changed it, because while main's lint was red every work was sent back with a red it had not made.
- rejected: an agent proposed letting through every red the change did not cause, with an item to fix it; the owner rejected it, because while main is red, a change that broke the same test would not be seen.
- rejected: an agent proposed holding the work for every such red until an item fixes it; the owner rejected it, because one red would then hold every work after it.
- rejected: an agent proposed comparing the output of the failing step on the commit and on main, so that only the same output counts as red on main; the owner rejected it, because it needs two logs read and compared, which breaks whenever a log's format changes, and nothing reads logs that way now.

### decision a-workflow-red-with-no-failed-test-to-explain-it-runs-again-once
A full workflow with unexplained red reruns once unless recurring; a lone red summary job reruns alone, but an adopted run needing its archive gets a fresh workflow verified at attempt one.
- replaced: Running the whole workflow again where only the job that sums up the others was red was on main; the architect changed it for the owner, because a connection cut at that job cost a full run of minutes for a job of seconds.
- rejected: an agent proposed leaving the engine as it was and having each project add retries to its workflow's step that uploads results; the architect rejected it for the owner, because each project would have to change its own protected workflow, and retries cannot mend a long cut.
- replaced: A job red with no failed test of its own failing the commit at once was on main; the owner changed it, because reds no work made, such as a time budget just passed or a toolchain that failed to install, sent works back, and one such red holds a whole batch a round.
- rejected: the owner proposed rerunning the red jobs in the same GitHub run; the owner rejected it, because GitHub keeps each attempt's results under one name, and gh and the merge step take the highest id, not the newest, so only jobs were judged (data: `research/rerun-in-the-same-run-read.md`).
- rejected: an agent proposed first giving each job's results a name of its own in every project's workflows, then rerunning in the same run; the owner rejected it, because every project's protected CI and the contract of results would change, and until then such a red would still be sent back.
- rejected: an agent proposed running the rerun and the search at once; the architect rejected it for the owner, because on a rerun that goes green the search runs for nothing, and the engine would need logic to run and cancel both.
- rejected: an agent proposed no rerun of an earlier commit where the lot failed twice at the same job and step; the architect rejected it for the owner, because it saves one run of four, and a flake at that step would blame the wrong work.
- rejected: an agent proposed rerunning only the adopted summary job where a project can prove its archive's producer and attempt, with a fresh dispatch otherwise; the architect rejected it for the owner, because a fresh dispatch can be verified without changes to projects' workflows.

### decision a-merge-gives-mains-new-head-the-passes-of-the-commit-it-checked
A merge is kept with the commit the check judged where the landed one has the same tree; main's new head has that commit's full and first run passes, which end a red, a time-red if within the limit.
- replaced: A red of main that ended only by a pass read on a head of main was on main; the owner changed it, because a squash merge makes a head no run read, so a red a merge fixed never ended and a later red was not reported as new.
- rejected: an agent proposed waiting only for the nightly full run on main to give a new head its pass; the owner rejected it, because a red between a fix and the next night would not be reported for up to a day.
- rejected: an agent proposed that the engine run the fast workflow on the new head after a merge that fixes main, as a cell of the flow; the owner rejected it, because every such merge would cost another CI run, and the step needs a cell of its own in the protected flow.

### decision a-red-of-a-test-for-its-time-ends-only-by-a-reading-within-the-limit
A test red on main for being judged over the limit in three readings stays red until a reading within the limit, on any head; a passed reading over it ends none, and a failure makes it red by failure.
- replaced: Any passed reading of the test on main's head ending that red was on main; the architect changed it for the owner, because readings that judge nothing, run beside other tests or by a merge's full run ended it though the test stayed slow, so main went green and red again.

### decision a-merge-says-what-the-work-wrote
A work's merge puts under its title what the work wrote in the blocks the check names, then its commits' co-authors and its item and work lines; no other word of its commits is in it.
- replaced: The squash gathering each commit's first line and body was on main; the owner changed it, because scratch, revert and work-in-progress messages of commits reached main, which is public.
- rejected: an agent proposed leaving out the commits' messages that say scratch, work in progress or a revert; the owner rejected it, because it works only on the words on a list: another wording or an unmarked temporary commit gets through, and the list is a rule on natural language in the engine.

### decision a-measurement-times-while-no-other-job-runs-on-its-machine
A measurement on an engine-only machine waits there for the engine's runs to end; on any other self-hosted machine the engine tells its workflow to take the gate, and refuses one with no place for it.
- rejected: an agent proposed that the engine hold back every run on the runner's label while a measurement times, and that the timings taken beside a job be taken again; the owner rejected it, because jobs the engine does not start, such as a pull request's, could not be held back.
- rejected: an agent proposed that a measurement's workflow take every runner of its label with placeholder jobs before it times; the owner rejected it, because every project's workflow would carry them, the count of runners would be given it, and two measurements would each hold some.
- replaced: The gate on every self-hosted machine, held by each runner's job-started hook, was on main; the owner changed it, because on a machine only the engine dispatches to the engine knows every job, so none needs to wait at a gate.
- rejected: an agent proposed closing and emptying every machine and watching for a job beside the measurement, with no setting; the owner rejected it, because on the 14900K, where other jobs run too, each measurement would hold back fast requests and report gated runners as jobs beside it.
- replaced: A declaration that gave `gate = "yes"` to each measurement that runs elsewhere than the engine-only machine was on main; the owner changed it, because where a machine takes the gate would be written again outside the installation's settings, and the two places must change together.
- rejected: an agent proposed that the workflow take the gate where the machine has one installed; the owner rejected it, because a machine that should have the gate and has none would be timed with no gate, and no one would be told.

### decision a-measurement-keeps-its-scratch-in-its-runners-temporary-directory
A measurement job keeps its scratch directory, with its build directories, in its runner's temporary directory on the machine's disk, which the runner empties as each job begins and ends.
- replaced: The job removed every measurement scratch directory of the machine when it began was on main; the owner changed it, because the NUC has two runners and a job on the other runner lost its directory.
- replaced: A scratch directory in memory (`/dev/shm`), named by its runner and cleared by the job, was on main; the owner changed it, because a slice of rust-build with a request ran out of its 15.6 GiB on the NUC and passed on the disk (data: `research/rust-build-scratch-measured.md`).
- rejected: an agent proposed keeping it in memory, the NUC's memory disk raised to about 24 GiB; the owner rejected it, because on 32 GB a slice's builds already need over 16 beside the compilers, and the sources grew 39% in 8 days (data: `research/rust-build-scratch-measured.md`).

### decision the-engine-places-each-run-on-a-machine-its-workflow-may-run-on
The engine places a run on the work's build machine, never GitHub's, if it has an idle runner, else the first declared that has, else the build's; none where a step fails; a time rerun where slow.
- rejected: an agent proposed one label that every machine's runners share, GitHub giving each job to any idle runner; the owner rejected it, because GitHub does not prefer the machine where the work's build is, and the engine could not know what runs on each machine.
- rejected: an agent proposed the fast workflow on the 14900K, then the NUC where the 14900K has no idle runner; the owner rejected it, because a wait of 2 s at the median costs less than twice the run time and a first build from nothing (data: `research/nuc-fast-check-measured.md`).
- replaced: A machine whose runners could not be listed was taken as having an idle runner, was on main; the owner changed it, because 14900K, whose runners could not be listed, stayed picked: all of the latest 200 fast requests of 12-07 went to it and none to github, 143 as build_here.
- rejected: an agent proposed giving the App the repository permission Administration (read), to read the repository's list of runners; the owner rejected it, because it widens the App to a repository's administration settings and needs the installation approved again.

### decision the-engine-reads-the-nightly-workflows-of-a-project
The engine reads each `[ci.nightly]` workflow's latest runs on main hourly and at start, keeps the readings in the installation's records, and checks one not run as usual for off or not yet due.
- replaced: reporting a nightly workflow turned off on GitHub, or not yet due for its first scheduled run, as not run was on main; the owner changed it, because that report was false, and the architect and the owner had to check it again at each look.
- rejected: an agent proposed dispatching the nightly workflow once after each merge to main while it is red, so that a red goes sooner; the owner rejected it, because the engine would need a dispatch, a read of that run and a time limit for it, and every merge while red would cost a full run.
- rejected: an agent proposed dispatching the nightly workflow after every merge to main; the owner rejected it, because the checks the project moved to the night would then run on every merge, against why they were moved, at the highest cost.
- rejected: an agent proposed marking a workflow as closed by a flag in the project's declaration; the owner rejected it, because GitHub already says whether a workflow is turned off, and a second record of it could disagree with GitHub.
- rejected: an agent proposed taking a switched-off workflow off the nightly list; the owner rejected it, because the watch would then stop reading it, so a later failure of it would go unseen, and the declaration would no longer say what runs at night.
- rejected: an agent proposed a fixed number of days before a new workflow is reported as not run; the owner rejected it, because a fixed number cannot tell a new workflow from a broken one (principle judged-by-own-history).
- rejected: an agent proposed a grace for a first run past its due time, worked out from the project's own history of scheduled runs; the owner rejected it, because a first run not yet started reads as not run, as a late run with history does, with no rule added.
- rejected: an agent proposed treating a workflow GitHub turned off for inactivity as switched off and not reporting it as not run; the owner rejected it, because a workflow that stopped must be reported, not silently missed, and reporting costs a look each time it stops.
- rejected: an agent proposed recording each reading that a workflow is off, and counting a reopened workflow's first run from its reopening; the owner rejected it, because that record and rule are not worth a false not-run that lasts until the first run, a day at most.

### decision a-scheduled-nightly-workflow-is-late-by-the-times-its-cron-lines-name
A nightly workflow GitHub schedules that passed has not run as usual once two times its cron lines name pass after its latest run began, or after main took the lines if later.
- replaced: The longest gap between its recent runs alone telling it late was on main; the architect changed it for the owner, because runs GitHub starts late and runs started by hand made false reports.

### decision the-engine-starts-a-nightly-workflow-that-declares-a-period-when-its-latest-run-is-that-old
The engine starts a `[ci.nightly]` workflow `start_every` names when its latest run on main is that old or failed with nothing to name, keeping each start in the records before it is sent.
- replaced: A nightly run of the whole check, started by GitHub's schedule, was on main; the owner changed it, because a schedule written for 03:23 UTC had not started by 22:11 UTC, and the run guards only against a changed runner image or a missed path.
- rejected: an agent proposed starting a workflow again after the item that mends its red merges; the architect rejected it for the owner, because it adds a start by a merge, of the kind the owner rejected before, and one more whole check for each repair.
- rejected: an agent proposed leaving a run that failed with no failed test to name as the red of main until the next period's run; the architect rejected it for the owner, because one chance failure would keep main red a whole week, and the architect would add a repair item for it.

### decision the-names-of-tests-that-are-gone-stay-and-the-latest-nightly-list-tells-the-tests-main-has
The engine keeps the tests, seconds and machines of each whole run of the workflows `ci.nightly.tests` names; `tests_on_main` gives the tests main has now, and `tests_ever_reported` keeps every name.
- replaced: A query written in the schema's comment under `nightly_lists`, with the project's and the workflow's names put in, was on main; the architect changed it for the owner, because a name taken from the store is then a test main has, with no description to read.
- rejected: an agent proposed adding no view and rewriting the descriptions so that the table of all names says first that most names are not tests of main; the architect rejected it for the owner, because both engineers whose reports were checked read no description before they queried.
- rejected: an agent proposed only an index on the times of tests and words in the table's description; the owner rejected it, because it leaves no exact "now", and a test of a nightly group that no merge touched would be taken for gone.
- rejected: an agent proposed reading the list of every nightly workflow, kept apart by workflow; the owner rejected it, because every night dozens of names that are no tests (`whole rebuild of <commit>`) would enter the table of names, and an agent would have to tell which workflow lists tests.
- rejected: an agent proposed the key that names the workflows reporting step seconds as the marker of those that list no tests; the owner rejected it, because one key would carry two meanings, and a workflow that both reports seconds and has tests would be skipped.

### decision a-switched-off-nightly-workflow-keeps-the-red-and-has-a-line-in-the-main-state
A nightly workflow turned off by hand on GitHub stays a red of main while its last judged run failed; each declared nightly workflow has one line in the main-state look.
- rejected: an agent proposed showing a turned-off workflow whose last judged run failed as off, not as a red of main; the owner rejected it, because a failure stays a red of main that is not hidden, and the red stays until the owner fixes the workflow or takes it off the nightly list.
- rejected: an agent proposed leaving a turned-off or not-yet-due workflow out of the main-state look; the owner rejected it, because a turned-off workflow would then look the same as one never declared, and each declared workflow gets its one line in the look of main.
- rejected: an agent proposed a neutral line for a turned-off or not-yet-due workflow on the system page as well; the owner rejected it, because the system page lists only what needs handling, and such a line would ask the owner to look at what needs no action.

### decision a-check-is-sent-back-where-the-tests-main-has-took-longer-on-their-machine
The check sends a work back where its tests that main has took past 1.7 times the median of the machine's last merged checks, in a run again too; a machine with fewer than 19 is not judged.
- replaced: Judging that a test got slower by the line twice its largest time minus its median was on main; the owner changed it, because an extreme value lifts that line: on the sum of the tests' times it is 3.1 times the median (data: `research/merge-check-time-by-machine.md`).
- replaced: Only reporting the tests that got slower and the series of the CI's times that grew, holding no work, was on main; the owner changed it, because the tests main already has slower as a whole should hold the work that makes them so.
- replaced: Sending the work back on the first run past the line was on main; the owner changed it, because a machine busy for a moment sent works back that the code had not slowed, and each could only ask the owner whether to check again.
- rejected: an agent proposed judging by processor time and instruction counts and by another run of the full workflows on main's head; the owner rejected it, because it is too complex, and the machine is stable: what is slow is the eight runners competing for the processor.

### decision the-seconds-of-each-step-are-judged-by-the-history-of-the-same-step-and-unit
The engine says in an observation `wait` lists a step of fast or nightly runs past its history's line, counted by its status, else its job's result; a fast step only from a 0.5 s rise.
- replaced: A step judged slower by the line of its commits' medians alone was on main; the owner changed it, because it said three steps slower that the runs' own swing explains, as 0.4 s before and after, and 1.1 s to 1.6 s (data: `research/step-line-on-runs-measured.md`).
- rejected: an agent proposed sending the work back at the check before the merge where its own fast requests are slower than that history; the owner rejected it, because a request's seconds follow what the work changed, such as the lowest crate, so a work would be held for what it must do.
- rejected: an agent proposed a declared tracked measurement with a table, a rule and observations of its own; the owner rejected it, because the engine already keeps and judges almost the same for fast runs, and the owner wanted no second set.
- rejected: an agent proposed that the nightly workflow judge its readings against its own past artifacts and fail its run; the owner rejected it, because a rise would be said as a red main until the next night passed, and the history would sit in artifacts GitHub expires, out of the engine's reach.
- rejected: an agent proposed saying a rise at a commit no work merged only on the page of observations; the owner rejected it, because a rise should be seen whoever merged it.
- rejected: an agent proposed a standard set by hand, a rise of X in a hundred over N merges, to say a growth through the whole history; the owner rejected it, because the rule that says jumps and a growth after a steady stretch is kept (data: `research/step-line-on-nightly-readings-simulated.md`).
- replaced: Judging a step by the seconds of every run, whatever its job or step came to, was on main; the architect changed it for the owner, because 4,059 of 7,501 fast readings with steps had a failed job and six observations rested on such readings.
- rejected: an agent proposed judging a step by its job's result alone; the architect rejected it for the owner, because the compile steps of wf-agents' own failed test runs (about 2,100) and the other commits of a night with one commit that could not be measured are complete and would be lost.

### decision a-slower-step-is-said-once-to-the-project-whose-runs-were-slower
A slower step is said to the project whose runs were slower, and again, on any machine, only past the level already said, until it comes back near its level before.
- replaced: Saying a step once for each base commit and machine was on main; the architect changed it for the owner, because one rise was said up to six times (data: `research/slow-step-repeats-replayed.md`).
- replaced: Saying every project's slower step under the engine's project was on main; the architect changed it for the owner, because only the slower project's architect can act on it, and the numbers were passed on by hand.
- rejected: an agent proposed judging one series of all machines, each scaled by its usual; the architect rejected it for the owner, because a rise seen on few machines would be thinned out by the others.
- rejected: an agent proposed never saying a step again once said; the architect rejected it for the owner, because no later rise would be seen.
- rejected: an agent proposed saying it to the slower project and the engine's both; the architect rejected it for the owner, because two architects would be woken for each rise.

### decision a-ci-machines-load-is-judged-from-the-engines-own-waits-and-jobs
The engine judges a CI machine's load from its own waits, jobs and turns on no timer, each from 19 separate hours: a queue by its worst wait, a hold by its stretches, fast requests by their seconds.
- rejected: an agent proposed also reading the machine's runners every 5 minutes, to keep each runner's busy history for the whole day; the owner rejected it, because it costs 24 to 144 more GitHub requests an hour (0.5% to 2.9% of 5,000), a timer loop, two tables and some permissions.
- rejected: an agent proposed also listing every run of the repository and reading their jobs, to put other pull requests and workflows on runs and jobs; the owner rejected it, because it costs about 400 requests an hour at the busiest (over 8% of 5,000) and reads other projects' repositories.
- replaced: A history of 19 values met over any span was on main; the owner changed it, because 220 waits from 38 readings fell within 4 separate hours, so the count said little of how many occasions drew the line (data: `research/ci-queue-wait-measured.md`).
- replaced: The history of every job's wait on the machine was on main; the owner changed it, because 95.8% of 927 jobs waited 1 s to 2 s, so the line stood at 2 s and 11 runs in one day were said that were no fault (data: `research/queue-wait-per-hour-measured.md`).

### decision a-step-failing-for-several-works-on-a-machine-is-said-once-and-refused
The engine says once, in an observation of the works' project, a step that failed on a machine for two of its works, and keeps the measurements that failed there off it until handled.
- replaced: Saying it under the engine's project was on main; the architect changed it for the owner, because the project whose works failed could not take it in and resume its measurement.
- rejected: an agent proposed keeping it under the engine's project and letting the failing project's architect take it in too; the architect rejected it for the owner, because one observation would have two handlers, by a special rule.
- rejected: an agent proposed saying it once and running the measurements as before, with a line in the failed result; the owner rejected it, because every request would still run in vain for seconds to minutes and each work would still ask the owner once.
- rejected: an agent proposed checking, as the engine starts, the tools the project declares by a probe job on each measurement machine; the owner rejected it, because the list and the prepare step would be kept twice and drift, it finds only what the list holds, and each start sends one more job.
- rejected: an agent proposed telling a fault by the measurement's name, the same measurement failing at the same step for two works; the owner rejected it, because one machine fault would be said once for each name and each would need two works to fail first, so the records may reach none.

### decision a-runner-list-that-cannot-be-read-is-said-once-and-counts-no-idle-runner
The engine counts a machine's idle runners from the lists it can read, takes none uncounted as idle, and says a list it cannot read once, and again after it is taken in only for a list not named.
- rejected: an agent proposed only adding the reason to the queue, hold and beside observations, with no observation of its own; the owner rejected it, because runs go to github and no longer queue, so those observations would seldom appear and the fault would be unseen again.

### decision the-engine-makes-the-commit-that-lands-on-main
The engine makes the commit a merge lands, by the installation's identity, before it is judged; the merge puts that very commit on main, a lot's by one push, never forced; main settles a request.
- replaced: Asking GitHub to merge the pull request (`merge-async`) was on main; the owner changed it, because GitHub's API takes no author or committer, and its merge commit is by the App and committed by `GitHub <noreply@github.com>`.
- rejected: an agent proposed keeping GitHub's merge, so that the App needs no bypass of the rules of main; the owner rejected it, because every merge commit on main would stay GitHub's, and the identity would hold for the works' branches alone.
- replaced: Accepting `rebase` as a project's merge method was on main; the owner changed it, because a rebase may land a tree other than the one the check judged, and GitHub's rebase writes itself as every commit's committer.

### decision a-merge-request-is-kept-before-it-is-sent
The engine keeps each merge request before it pushes, a lot's push waiting for all of them, and each answer learnt for certain: refused, push taken, on main, main moved past it, or closed.
- rejected: an agent proposed telling the engine of a merge request once it is sent, as every telling is; the owner rejected it, because the engine stopping between the request and its record leaves none of a request in flight, and a cancel is taken with the merge on main.

### decision a-fast-request-run-time-is-its-jobs-time-from-creation
A fast request's run time is its jobs' running time, each counted from its creation, so no runner wait is in it, recounted at each read; with a job cut off it is not known.
- rejected: an agent proposed counting a cut-off job's time into the run time; the architect rejected it for the owner, because a time cut short stands for no whole check and would mislead later judgments of slowness.
- replaced: The span from the first job's start to the last job's end was on main; the architect changed it for the owner, because an observation of a fast request counted a runner wait as run time: two jobs that ran 203 s were read as 549 s (data: `crates/driver/tests/all/driver/requests.rs`).
- rejected: an agent proposed the span less every job's wait; the architect rejected it for the owner, because a job that runs while another waits loses its own run: a 500 s job beside a 400 s wait gives 100 s.
- rejected: an agent proposed counting each job from when its runner was got; the architect rejected it for the owner, because six 60 s jobs created together on two runners then take 180 s, though each ran 60 s.

### decision a-fast-request-run-time-has-one-limit-no-current-fast-job-meets
Where a job waits for a job that waited for a runner and an unwaited job overlaps its run, the run time can be off either way; no job link is recorded, and no fast job waits now.
- rejected: an agent proposed a bound on that error, the waited job's wait plus the delay before the waiting job was created; the architect rejected it for the owner, because the run time can be less as well as more, so a bound on one side is false.
- rejected: an agent proposed recording which job waits for which, to remove the limit; the architect rejected it for the owner, because no current fast request meets the limit, so the limit is written down instead.
