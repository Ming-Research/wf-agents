# The engine's tests on the oldest Git, the time to write the flows' texts, and a stalled fetch, measured 2026-12-22

Whom it serves: the choice between keeping git 2.43 as the engine's minimum and raising it, and when CI writes the texts
each cell is sent (item 1491). It is kept while CI runs a job on the minimum git or a workflow that writes the texts.

Measured with temporary workflows on GitHub's `ubuntu-24.04` runners, on the tree of commit 24be15ae23.

## The tests of `carry` and `carry_base` on Ubuntu's git 2.43.0

Run 51277522692. Git was put in place of the image's 2.56.1 by
`apt-get install --allow-downgrades git=<Ubuntu's 1:2.43.0-…> git-man=<the same>` (step 13 s). The job took 127 s with
the test build restored; `cargo nextest run -p carry -p carry_base` ran 2,671 tests in 75.5 s: 2,665 passed, 6 failed.

- `commit_lines::tests::a_commit_the_agents_git_makes_ends_with_the_two_lines_however_it_is_made_and_once`: an agent's
  `git merge -m` gives the message with no newline at its end, and git 2.43's `interpret-trailers` then puts the two
  lines in the subject's paragraph. Run 51279020668 saw the same outside the tests: a blank line with 2.56.1, none with
  2.43.0. A fault of the engine's hook on 2.43.
- `git::tests::local_host::an_unchecked_merge_uses_the_main_rename_setting_to_report_a_conflict`: run 51279020668 ran
  git's own `git merge` with `merge.renames=false`: 2.56.1 reports modify/delete, 2.43.0 merges by the rename. The
  engine does what git does; the test expects what only the newer git does.
- Four tests with `reftable` in their name: `git init --ref-format=reftable` is unknown to 2.43.

## Writing the texts each cell is sent

Run 51277522692, the test build restored: `cargo build --profile ci -p wf-agents` with `CARGO_PROFILE_CI_OPT_LEVEL=3`
280 s, `wf-agents flow situations` on the five flows 115 s (engineer 75, architect 20, study 9, outside 7, deliver 4),
the job 424 s, the texts 27 MB before compression.

## A fetch from a server that accepts and never answers

Run 51277522692: with `GIT_HTTP_LOW_SPEED_LIMIT=1000` and `GIT_HTTP_LOW_SPEED_TIME=20`, `git fetch` over HTTP ended
after 20 s with "Operation too slow". `actions/checkout` at the pinned commit tries a failed fetch three times, 10 to
20 s apart (`src/retry-helper.ts`).

## A failed job's artifact id read by a later job

Run 51279778471: a job uploaded an artifact, gave `steps.<upload>.outputs.artifact-id` as a job output and then failed.
A job that `needs` it, with `if: always()` and `actions: read`, read the id and downloaded that artifact by
`gh api repos/<repository>/actions/artifacts/<id>/zip`. Not tried: whether a rerun of other jobs in the same run keeps
the outputs of the jobs it does not run again.

## How often a merge touches what the tests of `carry` and `carry_base` read

Counted on the 300 newest first-parent commits of main at 24be15ae23: 277 change a file under `crates/`, `flow/`,
`db/`, `.config/`, `.github/`, a `Cargo.*` file or `wf-agents.toml`. Running the minimum-git job only on such changes
would skip it on about 8% of merges.
