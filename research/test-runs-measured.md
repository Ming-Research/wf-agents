# What the test review is given of the calls of `run_tests`, and what it saves

For: the owner, who chooses how the test review is given the calls of `run_tests` (item 564), and the work that builds
the choice and its reviewers.
Kept: while the datum `test_runs` and the reading of a fast run's result files stand as measured here; deleted when
either changes again, git keeping it.
Written: 2026-12-02, from the engine's records as they stood that day, by the read-only queries in
`research/test-runs-measured.sql` (numbered as below). Every figure is of those records on that day; the records grow,
and a query run later gives larger counts.

## 1. The question

Since W371 merged (2026-11-26 10:15:43 UTC) the test review is given every call of `run_tests` of its work, each
call a version of the datum `test_runs`, as all of its versions. It was added because a round of the test review in W70
was taken to have run the tests again seven times. Two numbers were asked for: how many runs of CI the datum saved, and
how much it costs a round. Then: what each way of giving less would keep.

## 2. Runs of CI saved: none that can be seen

Queries 5 and 6. A call ran CI where `timed` holds a run it asked for; `timed` holds them from 2026-11-23 15:54 UTC.
The span with the datum begins at its merge (commit d014bff90, 2026-11-26 10:15:43 UTC); 22 of its runs began before
the first round given the datum, at 11:18 UTC.

| span | runs of the test review | its calls | ended within 15 s | ran CI |
| --- | --- | --- | --- | --- |
| before `timed` (to 2026-11-23 15:54) | 276 | 63 | 49 | not recorded |
| `timed`, before the datum (to 2026-11-26 10:15) | 370 | 75 | 74 | 1 |
| with the datum (to 2026-12-02) | 408 | 19 | 18 | 1 |

- The two calls that ran CI took 78 s and 413 s from call to result. The seven calls of W70 run 49 were made together
  and each had its result 7.6 to 8.9 s later, so none of them ran CI; they were not runs of the tests.
- With the datum, one run of CI in 408 runs of the review; before it, one in 370. The calls that took longer than 15 s,
  which may have been runs of CI, fell before the datum was added, not after.
- What the datum does give is information: of the 380 versions of `test_ok` written after the first round given it,
  182 name `test_runs` in their reasons.

## 3. What a round is given, and what it costs

Query 2, over the 349 rounds of the test review (in 96 works) given versions of the datum, to 2026-12-02.

- They were given 24,032,070 bytes of it: 68,860 a round on average, 23,155 at the median, 766,161 at the most. Their
  whole messages were 77,981 characters on average.
- 121 of those rounds were given ten versions or more at once, 20,158,972 bytes, 84% of the whole. A datum given as all
  its versions is given whole to each new session of the line, and the line's sessions begin again often, most often
  because what a new session would begin with had changed (a flow installed since, main taken in, or the work's own
  commits).
- In 66 rounds whose message was over 100,000 characters, the message's characters per token of context it added were
  2.2 at the median (1.64 to 2.46). At that rate the datum wrote 10.91 million tokens to the cache, and the later calls of
  the same sessions read them again 145.3 million times (each round's own calls after its first, and every later call
  of the line in that session: 11.7 on average).
- Priced by a fit of each kind of token to the costs the records hold (query 8: Sonnet $3.81 a million written and
  $0.145 read, Opus $7.88 and $0.195; the largest error of a group is 22%), that is about $68: 9.45 million tokens
  written and 126.8 million read on Sonnet, 1.28 and 13.4 million on Opus, and 0.17 and 5.1 million on Haiku, which was
  not fitted. About $0.19 a round, counted with what it costs the later rounds of its session.

The audit's 80,907 characters a round and the 43.7k of the earlier research differ because the second counted each
version once a work, and the first counted what the rounds were given, versions sent again to each new session among it.

## 4. What the versions hold

Query 3, over the 4,690 versions given to the test review that `query` can read (two versions of the datum, W408's 838
of 76,737 bytes and W572's 273 of 68,547, are over 64 KiB and cannot be read), 23,524,213 characters:

| part | characters | share |
| --- | --- | --- |
| the request and the first line of the result | 6,086,884 | 26% |
| the jobs, with the end of a failed step's log beneath a job | 8,116,804 | 35% |
| of which, the end of a log beside tests listed as not passing | 6,066,427 | 26% |
| the tests that did not pass, with what each said | 5,811,291 | 25% |
| the tests that passed | 3,497,724 | 15% |

The end of a log beside the tests that did not pass is a fault. The engine gives the end of a failed job's log only
where no failed test of the job's own says why it failed, and told a job's tests by the names of the result files: a
file `<job>.xml` is the job's. This project's fast workflow wrote the results of its job `test` as `rust-1.xml`,
`rust-unbuilt.xml`, `page.xml` and others, at the top of the artifact, so none was the job's, and every red `test` job
was given its log's end, which repeats what the failed tests said with the workflow's own script. Query 4: of the
results of this project's fast workflow whose `test` job failed with a test listed as not passing, 1,070 of 1,070
carry it (66 of 66 in works 620 and later). A result the implementation reads was the same, so each red run gave it 3
to 4 KB more than it needed. Item 564 changed it: the fast workflow writes its files in a directory of the artifact
named `test`, the engine reads a file in a directory as the job of the directory's name, and a failed job is given the
end of its log only where none of its own tests failed, was stopped or was not started, or where one of its own units
was not built.

## 5. What each way would keep

On the same 23,524,213 characters (query 3 unless said):

| way | characters kept | less |
| --- | --- | --- |
| all versions, as now | 23,524,213 | 0% |
| the fault fixed, no other change | 17,457,786 | 26% |
| the tests that passed left out of each result | 20,026,489 | 15% |
| both | 13,960,062 | 41% |
| a call where all passed as its request and first line, any other whole | 21,067,768 | 10% |
| that, with the fault fixed | 15,001,341 | 36% |
| only the last call on each commit | not measured here | about 8% (earlier research, on 1,939 versions) |
| only the calls the evidence names | not measured | see below |

- Leaving out the tests that passed loses nothing the review asks: a fast run's result lists each test a request named
  once, as passed, as not passing (failed, skipped, not run, not built, no such test) or as stopped by the budget, and
  its first line counts those that passed; so a named test not listed as not passing or stopped passed.
- The last call on each commit drops a call on the same commit that named other tests, such as a red test shown before
  a lint run on the same commit.
- Which calls the evidence names can only be guessed from its words. Query 7 counts a call as named where the evidence a
  round read holds its run's number on GitHub or the first seven characters of its commit: 5,267 of the 10,153 calls
  the rounds had before them, 60.5% of their bytes. That is an upper bound on what is named, on another base (each
  round's whole past, not what it lacked), so giving only the named calls would keep roughly 60% before the fault is
  fixed and roughly 45% after. To give exactly those, the implementation would have to list the calls by number in a
  field the engine reads, and the engine to give a datum by what another names.

### The way taken, counted by the rule it builds

The owner took the tests that passed left out, with the fault fixed. "The fault fixed" above counts the first log end
of any result that also lists tests as not passing, which is wider than the rule built: a log end stays beneath a job
none of whose own tests failed, stopped or went unstarted (`lint`, say, beside failed tests), and beneath a job one of
whose own units was not built, since the compiler's whole error is only in the log. Query 9 counts only what the rule
removes: a log end beneath this project's `test` job, in a result that lists a test of it as failed or stopped and none
as not built. On 2026-12-02, later the same day as the counts above, the rounds of the test review had been given
4,784 versions that `query` can read, 24,146,557 characters:

| part | characters | share |
| --- | --- | --- |
| every log end beneath the `test` job (1,690 of them) | 6,602,432 | 27% |
| of which the rule removes (1,527; 133 are kept for a unit not built) | 5,964,822 | 25% |
| the tests that passed | 3,611,782 | 15% |
| the way taken: both left out | 9,576,604 | 40% |

190 of these versions were cut at the datum's bound, so on them part of what is left out would have been beyond the cut
anyway; and 5 log ends were cut before their end, so they are counted to the cut. Both make 40% a little high.

What the code removes, against what query 9 counts. The code keeps a job's log end where any test of the job's own
that the run reported failed, was stopped or was not started explains it, and where no unit of the job's own was not
built; the fast workflow runs only the tests a request names, so those tests are the ones the result lists. Query 9
sees a unit not built only where a test named is listed as not built, so it counts as removable a result where a unit
was not built but a test of the same name ran in another program (a name two programs hold runs in each): the count
is an upper bound by those results, which are rare. The paragraph of the tests that passed is left out whole, and the
cut of the datum's bound is made after it, so a result that was cut before is cut later now (measured on the stored
versions, which were cut where they were).

## 6. What this does not show

- No round was replayed in sections 1 to 5: that the review judges the same from a shorter version is not shown there.
  A run's result is read by the review as a text, so the words that say what is left out are tried on forks of real
  rounds before they take effect (section 7).
- The dollars rest on a fit of prices to the recorded costs, not on prices the program reported per token.
- The figures are of the rounds that ran; a change of how often the line's sessions begin again changes them all.

## 7. The forks

Three rounds of the test review, each the first of its session and given ten or more versions, were chosen; each
answered `test_ok` yes, citing a run that passed and a test red before the change. Their messages, with the versions of
`test_runs` as the engine now writes them, are the question files in `research/test-runs-forks/`, with the forks to run
and what counts as the same answer. The versions as given were 29,037, 35,663 and 36,437 bytes, and in the new form
19,666, 15,673 and 12,185 (32%, 56% and 67% less; the three rounds were taken for their size, small enough to rebuild by
hand, not for being typical).

The forks were run on 2026-12-03 by the architect, for the owner, with the commands in `research/test-runs-forks/README.md`.
Each gave `test_ok` yes and `needs_testing` no, as the round gave `test_ok` yes. The runs each cites in the answers to
questions 1 and 2, against the round's own:

| round | question 1: the round / the fork | question 2: the round / the fork | the same? | cost |
| --- | --- | --- | --- | --- |
| W616 run 43 | calls 1, 2, 3, 6 to 10 / the same | calls 4, 5 / the same | yes | $0.2403 |
| W448 run 41 | calls 4, 3, 5, 8 / calls 3, 5, 7, 8, 9, 10 | calls 4, 6 / calls 4, 6, 7, 8, 9 | no | $0.2757 |
| W638 run 43 | calls 9, 8, 11, 12, 10, 3, 5 / calls 9, 11, 12, 10, 3, 5 | call 9 / call 9 | no | $0.1864 |

Together $0.70. The sessions' caches had expired: the first request of each read 0%, 0% and 18% of its prompt from the
cache.

What the differences are in the runs cited. W638's fork left out call 8, one of three runs on which the new test passed
(calls 8, 11 and 12); it named calls 11 and 12, whose results hold only the count of the tests that passed, as runs
on which the new test passed. W448's fork put call 4, the red run, under question 2 instead of question 1, added calls
7, 8 and 9 under question 2, and read call 8 as red for the explored test, which it was (9 of the 10 tests passed, the
test it names did not); the round had counted call 8 among the green runs, by the two `groups` tests it names.

The measure set after the answers were seen. The README's measure, written before any fork ran, compared the runs cited;
by it W616's fork is the same and the other two are not. It is stricter than the principle that asks that a fork read the
new words as meant and, given the round again, do what the cell means, so the check below uses a measure that does not
compare which of several runs showing one fact a fork names. A fork answers as its round did where its `test_ok` is the
round's; every run it cites as showing a test passed names that test and does not list it as not passing or stopped, and
every run it cites as red lists that test as not passing; and it says of no run what the run's result does not say, and
says it lacks no line the change leaves out. Two things limit it: it was set after the answers were seen, and no control
shows whether the runs named differ between two forks of the same round in the unchanged form.

The check, fork by fork, from the owner's words in `i1_words` version 1 and the question files.

- W448: met. Each run it cites as green (calls 3, 5, 7, 9, 10) names the tests it speaks of and does not list them as not
  passing; each it cites as red (calls 4, 6, 8) lists the test. It took the two `groups` tests of call 3 as green from
  "3 of the 3 tests passed".
- W638: met. Calls 9 and 3, 5 list the tests as failed; calls 10, 11 and 12 are green by their counts and name the tests;
  what it says of the output of calls 3 and 5 is in their lists.
- W616: not met, on the third part. Its answer to question 1, on the second acceptance condition, says (translated) that
  calls 1 and 2 "give the milliseconds of (a), (b) and (c), three times each", and from them that (b) minus (c) is within
  the spread of (b). The results of calls 1 and 2 in the new form hold only "10 of the 10 tests passed" and the jobs: the
  time of each test that passed, which the round read there, is in the list the change leaves out. `test_times`, which
  its question holds, gives the median of two readings of each of those tests, and the engineer's evidence may hold the
  numbers; the fork's words do not say which it took them from, and do not say the results lack them. So it says of two
  runs what their results do not say, and it did not read the words of the datum, which name a time only for a check and
  a job, as meant.

So the way of leaving out the tests that passed loses one thing the sampled rounds showed a review reading: the time
each test that passed took in a run. How often a review reads it is not measured: of the 186 versions of `test_ok` in
works that have `test_runs` and name it, 130 name a time in milliseconds, but most of those are the answer on `test_times`
to the question of the time of the new tests, so the count says nothing of how many read a time in `test_runs`.

The files of the forks (the question files and the README of `research/test-runs-forks/`) are in commit
030932167df3892550ec119c3c166cd613393845; they stay in the tree until the question of whether to keep the list is
answered, and are deleted after it.
