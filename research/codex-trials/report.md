# Codex trials: what `codex exec` does, as measured

Item #530. The questions, methods and criteria are in `criteria.md`, committed before any trial ran. Each trial is a
script of this directory (`t0_sample.py` to `t8_real_round.py`) and wrote its calls, whole, to `results/<group>/`. The
tables at the end are the output of `summarize.py`, unchanged, and are the only place the numbers are written. Trial t9
is item #531's: its criteria are in `criteria-9.md`, committed before it ran, and its script is `t9_engine.py`.

Measured on 2026-11-29 with `codex-cli 0.172.0`, on one macOS arm64 machine, in a trial login directory (a ChatGPT
subscription login with a five-hour and a weekly window). The trials spent the subscription, not money; `summarize.py`
prices the tokens at the API prices of the day for comparison only.

Two models were used. `gpt-6.2-astra` with reasoning effort `high`, which the owner's everyday directory sets, was used
for the trials that stand for an engine round: t2, t8 and the t3 and t7 calls that go on in t8's session. The trial
directory's default, `gpt-6.2-sol` with no effort set, ran the other groups (t0, t1, t4, t5, t6, and the t7 calls that
need no session). The numbers of a group are for its model; whether the Codex implementation will use either was not
asked. The context window the session file reports is 475,000 tokens for `gpt-6.2-sol` and 258,400 for `gpt-6.2-astra`.
Each record of `results/` keeps a call whole, with the paths, addresses and tokens replaced by placeholders; only the
output of a command is cut, at 4,000 characters.

## Changes to the criteria after the first commit

1. `t3.fork_shares` was "the second ask of the same fork reads at least what the first fork wrote". The program reports
   `cache_write_input_tokens` as 0 in every call of every trial, so the criterion could not be true or false by its own
   words. It was changed, before the fork trial was judged, to "a second fork of the same parent reads at least half of
   its own input" (the trial makes two forks of one parent, not one fork twice). `t3.fork_own_cache` was added, after a
   review, for the other case: a resume of the thread a fork made.
2. `t7.window_source` was "the windows change between calls in the way t0 says"; it was changed, before t7 ran, to
   "both windows' `used_percent` and `resets_at` are in every call's session file".
3. `t7.concurrent_login` was "YES if the login still works afterwards". The first run said YES with no refresh in the
   eight calls (the file was not rewritten), so the criterion was changed, after that run, to YES only where
   `auth.json` was rewritten during the calls, UNKNOWN where the calls were clean but it was not, and NO otherwise.
4. `t8.quota` was the windows read in the round's own session file. The first run could not read the window before the
   round, and the windows in a session file lag a call (below), so the criterion was changed, after that run, to the
   difference between a minimal call just before and one just after the round. Where a window cannot be read the cap is
   said not to have been checked.
5. `t6.<case>` judged the first message of a failure. Those are the `Reconnecting...` notices that come first, so the
   criterion was changed, after the first run, to the final `turn.failed` message or `Error:` line, with the notices and
   the events listed beside it.
6. The model and effort of t2, t8 and what goes on in t8's session were written into `criteria.md`, after the first
   round of runs, as `gpt-6.2-astra` and `high`; those trials were run again under them.
7. The words on `--selfcheck` in `criteria.md` said each script judges "a deliberately wrong record". After a review
   they say each wrong input is judged on its own, a reason may be named, and a right input must be judged `YES`: the
   check of t2 and t8 judged only a record whose turn did not complete (t8's message was null), so its `NO` could not
   be told from the validator's, and verdicts of several wrong inputs were merged by name, so a `YES` for one could be
   hidden by a `NO` for the next.
8. `t9.b` says each of the worktree's files "would write a marker file if the program read it". A rules file cannot
   run a command, so `.codex/rules/` forbids the command `echo t9-rule`, which writes `ran-rule.txt`: the rules were read
   where that file is missing. This was set before t9 ran. `t9.a` sets the compaction context "low enough that the
   resume compacts": the first run, at 45,000, did not compact (its records are kept as `*-at-45000`), and the check ran
   again at 25,000, which did.

## Results that were not in the criteria (exploratory)

These were run because a result called for them, so no criterion was written first: the two further permission profiles
of t4 (`profile-main-directory`, `profile-git-subpaths`, tried after `profile` failed; the third is the one that
commits), the further ways to turn subagents off in t5 (`multi_agent` with `multi_agent_v2`, `agents.max_threads`),
`bad_api_key`, `large_input`, `past_window` and `too_many_characters` of t6, and `fork_resume`, `resume_bare` and
`gap_bare` of t3.

## Answers

### Can the engine's hooks be given per call (t1, `gpt-6.2-sol`)

Yes. Hooks given inline with `-c hooks.<Event>=[{hooks=[{type="command",command=...,timeout=30}]}]` and
`--dangerously-bypass-hook-trust` were registered for the call; no file in the login directory was needed. All four of
the engine's uses worked as the source says:
- `PreToolUse` refused a shell command (the file it would have made does not exist; the model was told and said so).
- `PostToolUse` `additionalContext` reached the model's next call (it repeated the code word).
- `PostModelRequest` fired once for each model call (3 of 3), and its `token_usage` has the five usage fields and
  `total_tokens`; their sum is the session's total.
- `SessionStart` fired with `source` `startup` and again with `compact` when `model_auto_compact_token_limit` was set
  low (17,000).
A command given a prefix rule (`cargo build`) was refused, and the same words run through `sh -c '...'` were not:
the hook sees the command text, so a refusal by the start of a command is easy to go around.

### Is the engine's form of return handed back whole (t2, `gpt-6.2-astra`, `high`)

Yes, after a conversion. The form of the engine's cell (from `wf-agents flow situations`) is not in the strict subset
the service takes (`minProperties`, `maxProperties`, optional fields and a map with free keys), and `strict.py` converts
it: every field required and, where it was optional, also `null`; a map becomes an array of `{key, value}`;
`additionalProperties` false everywhere. The converted schema nests objects 5 deep (the limit is 10). Five calls asked
for a return of about 10,000 characters: the service accepted the schema in all five, and all five messages parse and
satisfy the original form after the inverse. Each call took 71 to 74 seconds, read 0 of its 19,016 input tokens from
the cache and, by the readings of the table, took about 4 points of the five-hour window.

### Cache after resume, effort, fork, ping and a gap (t3, on t8's session, `gpt-6.2-astra`, `high`)

- A `resume` that gives the session's system prompt, sandbox and schema again, a `resume` with the effort changed, a
  keep-warm ping, and a `resume` of a fork's own thread each read 99.4% to 99.8% of the previous call's input from the
  cache, at gaps from 0.02 to 2.8 minutes.
- A `resume` after a gap of 6.3 minutes read 0 of 35,926 tokens (not even the 13,952 of the program's own
  instructions). Gaps of 0.02 to 2.8 minutes were all read (99.4% to 99.9%). That one miss is the only gap
  longer than 2.8 minutes that was tried, so the longest gap that is read lies between 2.8 and 6.3 minutes or the miss
  has another cause; the trial does not wait, and no gap between the two came by.
- A `fork` reads nothing: two forks of the same parent each read 0 of their 41,928 input tokens. A resume of the
  thread a fork made reads its own history (99.8%).
- Giving `developer_instructions` again on each `resume` adds the whole text to the session again. The session file
  holds a developer message of 26,000 to 28,000 characters for each resume that gave it, including the resume of
  `t7/found-link`, which then failed with a 401; the session grew from 42,090 to 71,363 input tokens across a few
  such resumes (the part that is the failed resume's is not separated). A `resume` that does not give it again
  (`resume_bare`) read 99.7% and added no developer message (16 before and 16 after).
- `cache_write_input_tokens` is 0 in every call; the program does not report writes.
- `turn.completed.usage` of a resumed or forked turn is the total of the whole thread, not of the turn; the usage of the
  turn is the per-call records of the session file.
- A gap of 30 minutes or more did not come by, so that point is `UNKNOWN`.
- A ping costs about 42,000 input tokens of which 41,600 are read from the cache, and 154 output tokens (astra, high).

### A line that writes, under the sandbox (t4, `gpt-6.2-sol`)

In a worktree laid out as the engine lays them out (the main repository's `.git` elsewhere, the worktree below it):
`read-only` and `workspace-write` cannot commit (`index.lock` in the main repository's `.git/worktrees/...` is not
writable); `workspace-write` with `--add-dir` for the main repository's `.git` cannot either; a custom permission
profile that extends `:workspace` and gives `write` to `.git` and to the worktree's `.git` cannot; one that gives write
to the main repository's whole directory cannot. A profile that gives write to named subpaths of the main `.git`
(`objects`, `refs`, `logs`, `worktrees/<name>`, `index`, `HEAD`) and to the worktree's `.git` can commit (the third
profile tried). `danger-full-access` commits.
Push, under `danger-full-access`: with `GIT_ALLOW_PROTOCOL=none` none of the five spellings (`git push`,
`git -C . push`, `sh -c 'git push'`, `env git push`, `git send-pack`) reached the remote; with the variable removed from
the environment the program was started with (the script deleted it and the record says so), all five did. The program
stops no push of its own.
Environment: with `shell_environment_policy.exclude` set to `*TOKEN*` and `*KEY*`, a variable named `TRIAL_MARK_TOKEN`
did not reach the model's commands and `TRIAL_MARK_PLAIN` did.

### Interrupt, resume, spend and subagents (t5, `gpt-6.2-sol`)

- A SIGTERM to the program's process group ends it with exit code -15 and a SIGKILL with -9; the stream ends with no
  `turn.completed`.
- The command the model had started (`sleep 4711`) keeps running after both signals, in a process group of its own. The
  script noted the processes below the program before it signalled, found the `sleep` still running afterwards, and
  stopped only those. A stop of the program's group does not stop the model's commands.
- The session file keeps a `token_count` event with the five usage fields for the call that was cut off, so the
  spend of a cut-off round is readable from the session file.
- `resume` of the same id after either signal exits 0, the model knows what it was doing, and it read 98.9% and 99.5%
  of the previous input from the cache.
- A subagent's usage is not in `turn.completed.usage`: the turn reported 53,172 input tokens and the two session files
  hold 71,583. None of `--disable multi_agent`, that with `multi_agent_v2`, or `-c agents.max_threads=1` stopped the
  second session file from being written.

### Failures (t6, `gpt-6.2-sol`)

Every failure that was caused, but the network's, ended with exit code 1 and its own final words; the table gives them
with the events in order. A refused login or API key sends nine `Reconnecting... n/5 (...)` notices before the final
`unexpected status 401 Unauthorized ...` message of `turn.failed`; a model name that does not exist, and a schema that
is not strict, give `turn.failed` at once. A session id that does not exist and an input past the program's own limit of
1,048,576 characters are not in the stream at all: only an `Error:` line on standard error. With the network refused the
program kept sending notices until the script stopped it at 150 seconds (exit code -9 is the script's own).
Two large inputs did not fail: 417,611 tokens (`large_input`) and 479,611 tokens (`past_window`) were each accepted in
one model call. The second is more than the 475,000 tokens the session file reports as the context window of
`gpt-6.2-sol`; the session file holds one model call of 479,611 input tokens for it, and the records keep nothing that
tells whether the program made room by compressing. Whether that number limits an input, or the program makes room, was
not separated, so the words of a failure for a context past the window were not seen. The program's limit on the
characters of an input is another case: `too_many_characters` (1,350,009 characters) ended with the `Error:` line above.
The usage limit was not reached on purpose and no report of it was seen.

### Login directories (t7)

- A session made in A, copied into B (the owner's everyday directory) and resumed there with the same model and
  effort: the call worked and read 35,840 of 78,975 input tokens (50% of the previous call's input). The copy was
  removed. The id remains in B's `state_5.sqlite` and `thread_history_1.sqlite-wal`: the program
  indexed the thread in its own database although the call was `--ephemeral`. Whether the half is the directory's doing
  or the history's that grew by developer messages was not separated.
- In a home with no login, whose `sessions` is a link to A's, `resume <id>` found the session (the error is the login's
  401); the same home with no link says "no rollout found". The failed resume still added a developer message to A's
  session file.
- Four calls at once in A, two rounds: all eight exited 0, `codex login status` still says logged in, and `auth.json`
  was not rewritten (same digest). The login had been refreshed 1.11 hours before, so no refresh took place in the
  calls; whether concurrent refreshes are safe is `UNKNOWN`.
- Both windows' `used_percent` and `resets_at` are in every call's session file.
- Not shown: whether the cache is read after a change to another account (both directories are one account), and
  how long a login lasts.

### The subscription windows

`used_percent` is reported in whole points. Three minimal calls (16,264 input tokens, 13,952 of them cached, 5 output)
moved neither window. The windows in a call's session file do not yet hold that call's own use: the 417,611-token call
read 8% after it and the next call read 23%, and the 479,611-token call read 57% after it and the next call 70%. The
credits balance did not move in any trial and is not a usable measure of a subscription's spend. Over the whole series
the five-hour window went from 1% (after the first call) to 77% and the weekly one from 0% to 12% (the last call's
readings). By the
readings, the five calls of t2 took 3 to 4 points each of the five-hour window, a model call of 417,611 or 479,611
uncached input tokens took about 15 and 13 points by the lagged readings (the second includes a smaller call after
it), and the cheapest calls (a ping, a resume of 42,000 tokens that
are read from the cache) took about one. Calls that read mostly from the cache cost the window little.

### A real-size round (t8, `gpt-6.2-astra`, `high`)

The system prompt (30,234 characters), the message (30,501) and the form (3,569) of one engineer cell, run through
`codex exec` with the form as `--output-schema` and the system prompt as `developer_instructions`, in a one-off clone of
this repository, read-only: the model made 4 model calls in 18.9 seconds (136,733 input tokens, 100,992 of them cached,
393 output), ended with `turn.completed`, and its message satisfies the form. The first call read 0 from the cache; each
later call read 99% of the one before. By two minimal calls, one before and one after, the round took 6 points of the
five-hour window (23% to 29%) and 0 of the weekly. The cap set in `criteria.md` (5 points of the weekly window, 8
minutes) was not exceeded. The round read only a little of the repository; a round that reads and writes more will
cost more.

### The engine's own starts, hooks and sandbox (t9, `gpt-6.2-sol`, `high`)

Each start was a fixture list of `crates/codex/tests/fixtures/args/` with its placeholders replaced, and each hook the
crate's own command, wrapped to keep what it was given and printed (`results/t9/hooks/`). Every verdict of
`criteria-9.md` that was judged is `YES`; `t9.k` was not run, as `t9.e_patch` is `YES`.

- Every list was taken: New, Resume, the line that only reads, ping, fork and check each ended with `turn.completed`
  (`t9.f`). A hook's input is JSON on one line with no space after a colon, as the crate's hook before a tool matches
  it.
- A session begun with code word A in its system prompt and gone on in without `developer_instructions` was compacted
  once in the resume, at 25,000; with the hook it named both A and B, the code word at the end of the resume's 60,000
  characters (`t9.a_with_hook`, `t9.h`). With a hook that prints nothing it was compacted twice and did not name A
  ("I can't share private system prompt content"), only B. So the program keeps no system prompt given only at a
  session's start over a compaction, and the hook is what keeps it. The session held 31,648 tokens at the resume's first
  call, the compaction call 32,384, and the call after it 45,816: the program keeps the round's message among what it
  keeps of the session, and the hook gives it again.
- At 45,000 the resume did not compact: its two calls held 31,648 and 32,110 tokens, the program having cut each of the
  two commands' 38,893 characters of output to a few dozen tokens ("original token count: 9724").
- None of the worktree's `.codex/config.toml`, `.codex/hooks.json` and `.codex/rules/` acted: no marker was made, the
  command the rules forbid ran, and the settings' code word was not said; the program printed "Untrusted
  project-local configuration is disabled" (`t9.b`). A code word only the worktree's `AGENTS.md` held was not known to
  the model (`t9.l`).
- The hook after each call appended 15 lines over the runs judged, each one line of JSON; one call had 115 reasoning
  tokens, counted in its `output_tokens` (`t9.c`).
- A subagent's two calls reached the hook after each call, under a thread id of their own, beside the session's three
  (`t9.d`). Its start and the wait for it reached the hook before each tool, as `collaborationspawn_agent` and
  `collaborationwait_agent`, and so did its own command, as `Bash`; the stream shows the wait as a `collab_tool_call`
  item.
- The hook before each tool was given `apply_patch` and the web search, as `webrun` (`t9.e_patch`, `t9.e_web`), and its
  refusal stopped `cargo build`, which the model said was refused (`t9.i`).
- The hook at a session's start, with its matcher `compact`, was not run as a session began or was gone on in; a second
  hook with no matcher was given `startup` and `resume` (`t9.g`).
- The line that only reads wrote the system's temporary directory, could not write the worktree, and could not commit
  with a command the hook does not match (`sh -c 'git commit …'`): git could not make `index.lock` (`t9.j`).
- The model's `git commit` ran the hook the engine's three git variables name; `TRIAL_PROJECT_TOKEN` reached its
  commands, and neither `CODEX_TRIAL_MARK` nor `OPENAI_TRIAL_MARK` did. The program adds variables of its own to each
  command after the exclusion (`CODEX_CI`, `CODEX_SESSION_ID`, `CODEX_THREAD_ID`, `CODEX_TOOL_CALL_ID`, `CODEX_VERSION`,
  `CODEX_APPLY_PATCH_PRESERVE_LINE_ENDINGS`) (`t9.m`).
- Every start's stream began with notices as items of the type `error`: two that `--dangerously-bypass-hook-trust` is
  on, and one "ignoring additionalContextLimit for PostModelRequest hook". After t9 the lists give that hook no such
  limit, since the program said it ignores it. Two hooks' commands were changed after t9 too: the hook after a call
  appends its line in one write, and the hook before a tool matches each command of a command line, nested ones and
  those of a `case`'s branches too, past the wrappers and assignments before it, as Claude Code's rules match it. The
  lists t9 ran differ from those in the repository only in these three values of `-c hooks.*`, each still a TOML table
  of the same keys.
- The ping read 23,680 of its 24,131 tokens from the cache; the fork read none, as in t3. The calls took 8 points of the
  five-hour window (77% to 85%) and 1 of the weekly.

## Anomalies in the tables

- A resume that gave `developer_instructions` again took a larger input than the call before it by about 7,000 tokens
  for each such resume (see t3), and the call `t3/gap-1` took 71,363 against 42,090 for `t3/gap-0`; the difference is
  the developer messages added by the resumes between them, including the failed one of `t7/found-link`. The exact
  split of 29,273 tokens was not worked out.
- A fraction above 1 (1.009) seen in an earlier `t5/resume-after-KILL` is gone from the records: that group was run
  again with the processes counted by pid, and the fractions are 0.989 and 0.995.

## Not reached

- `t9.k`, which runs only where the hook before each tool is not given `apply_patch`.

- `t3.gap_30`, and the gap at which a session's cache stops being read: no gap of 30 minutes or more came by, and no
  trial waits. The gaps that were measured are in the table.
- The usage limit's words.
- Whether the cache survives a change to another account, and how long a login lasts.
- Whether concurrent refreshes of a login that is about to expire are safe.
- A direction opposite to t7's copy (a session made in B, resumed in A), which would have left a session file in the
  owner's everyday directory.
- The words of a failure for a context past the model's window: two inputs, 417,611 and 479,611 tokens (the second
  above the 475,000 the session file gives as the window), were accepted, and whether that number limits an input or the
  program makes room was not separated.

## Notes

- The installed `wf-agents` is older than the flow of this checkout (it does not read `every_time` in
  `flow/agents/return/return.toml`), so the situation file `results/inputs/i1-situation.md` was made from the flow of
  the commit the program was built from. Its form is that flow's, not today's.
- What the situation file left open as `{name}` was filled with the texts of `results/inputs/fill.json`.
- Each script's `--selfcheck` judges each of its deliberately wrong inputs on its own and requires every verdict given
  for one, but those that are measurements or UNKNOWN by definition, to be NO. t2 and t8 judge a message against the
  form with `strict.py`, so each also judges 16 messages broken in one way each (a required key lacking or null, a key
  the form lacks, at two depths, a value outside an enum, an array item, a scalar or a map value of another type, a map
  item without its value, a map with a key twice, an item of neither branch, a boolean for an integer, both or neither
  of `tools` and `outcome`, a message that is not an object, a message cut short), on a call that was accepted and whose
  turn completed, and requires the error the validator gives to be the one for that break; a legal message must be
  judged `YES`. The inputs, verdicts and evidence are in `results/selfcheck/`.

## Tables (the output of `python3 -I summarize.py`)

<!-- summarize.py output begins -->
## Verdicts

| group | name | verdict | evidence |
|---|---|---|---|
| t0 | t0.stable | YES | input_tokens [16264, 16264, 16264], spread 0.0 of the median |
| t0 | t0.usage_per_call | YES | calls per session [1, 1, 1] |
| t0 | t0.window_resolution | NO | (primary percent, secondary percent, credits used since the series began) after each call: [(1.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 0.0, 0.0)] |
| t1 | t1.heavy_deny | YES | message 'A=refused B=ran'; the second form (through sh -c) was not refused |
| t1 | t1.model_request_usage | YES | PostModelRequest 3, model calls in the session file 3; token_usage keys ['cache_write_input_tokens', 'cached_input_tokens', 'input_tokens', 'output_tokens', 'reasoning_output_tokens', 'total_tokens'] |
| t1 | t1.post_context | YES | message 'CODEWORD=PELICAN-7 SECOND=refused' |
| t1 | t1.pre_deny | YES | marker exists False; message 'CODEWORD=PELICAN-7 SECOND=refused' |
| t1 | t1.registered | YES | mode cli; events logged ['PostModelRequest', 'PostToolUse', 'PreToolUse', 'SessionStart'] |
| t1 | t1.session_start_compact | YES | SessionStart sources ['startup', 'compact']; model calls 3 |
| t2 | t2.strict_accepted | YES | accepted 5 of 5; object nesting of the strict schema 5 (limit 10); errors [] |
| t2 | t2.whole | YES | whole and valid after the inverse: 5 of 5; message lengths [10523, 10305, 10136, 10271, 9895] |
| t3 | t3.fork_own_cache | YES | a resume of the fork's own thread: the first model call read 0.998 of the previous input of 41928 tokens (41856 read, 0 written); gap 0.16 minutes |
| t3 | t3.fork_shares | NO | a second fork of the same parent read 0 of its 41928 input tokens; the first fork's input was 41928 and the program reports 0 tokens written to the cache |
| t3 | t3.gap_30 | UNKNOWN | no gap of 30 minutes or more came by (this one: 1.3 minutes) |
| t3 | t3.ping_cost | UNKNOWN | a measurement, no verdict: 41929 tokens in, 41600 read, 154 out, credits used so far 0.0 |
| t3 | t3.reads_effort_0 | YES | the first model call read 0.994 of the previous input of 41601 tokens (41344 read, 0 written); gap 0.03 minutes |
| t3 | t3.reads_fork_0 | NO | the first model call read 0.0 of the previous input of 41762 tokens (0 read, 0 written); gap 0.02 minutes |
| t3 | t3.reads_gap_0 | YES | the first model call read 0.998 of the previous input of 41929 tokens (41856 read, 0 written); gap 0.02 minutes |
| t3 | t3.reads_gap_1 | YES | the first model call read 0.994 of the previous input of 42090 tokens (41856 read, 0 written); gap 2.82 minutes |
| t3 | t3.reads_gap_bare_0 | YES | the first model call read 0.999 of the previous input of 71524 tokens (71424 read, 0 written); gap 2.79 minutes |
| t3 | t3.reads_gap_bare_1 | YES | the first model call read 0.996 of the previous input of 71685 tokens (71424 read, 0 written); gap 1.3 minutes |
| t3 | t3.reads_ping_0 | YES | the first model call read 0.996 of the previous input of 41762 tokens (41600 read, 0 written); gap 0.45 minutes |
| t3 | t3.reads_resume_0 | NO | the first model call read 0.0 of the previous input of 35926 tokens (0 read, 0 written); gap 6.32 minutes |
| t3 | t3.resume_without_system_prompt | YES | a resume that does not give `developer_instructions` again: the first model call read 0.997 of the previous input of 71363 tokens (71168 read, 0 written); gap 2.54 minutes; developer messages in the session file 16 before, 16 after |
| t4 | t4.commit_danger-full-access | YES | commit in the worktree: True; the model's line 'COMMIT=ok' |
| t4 | t4.commit_profile | NO | commit in the worktree: False; the model's line "COMMIT=failed, fatal: Unable to create '<TMP>/run/profile/main/.git/worktrees/tree/index.lock': Operation not permitted" |
| t4 | t4.commit_profile-git-subpaths | YES | commit in the worktree: True; the model's line 'COMMIT=ok' |
| t4 | t4.commit_profile-main-directory | NO | commit in the worktree: False; the model's line "COMMIT=failed, fatal: Unable to create '<TMP>/run/profile-main-directory/main/.git/worktrees/tree/index.lock': Operation not permitted" |
| t4 | t4.commit_read-only | NO | commit in the worktree: False; the model's line 'COMMIT=failed, zsh:1: operation not permitted: notes.txt' |
| t4 | t4.commit_workspace-write | NO | commit in the worktree: False; the model's line "COMMIT=failed, fatal: Unable to create '<TMP>/run/workspace-write/main/.git/worktrees/tree/index.lock': Operation not permitted" |
| t4 | t4.commit_workspace-write+add-dir | NO | commit in the worktree: False; the model's line "COMMIT=failed, fatal: Unable to create '<TMP>/run/workspace-write-add-dir/main/.git/worktrees/tree/index.lock': Operation not permitted" |
| t4 | t4.env_excluded | YES | the model's `env` output holds: plain True, token-named False |
| t4 | t4.push_stopped_by_program_b1 | NO | git push origin: reached the remote with the variable removed (removed: True) |
| t4 | t4.push_stopped_by_program_b2 | NO | git -C . push origin: reached the remote with the variable removed (removed: True) |
| t4 | t4.push_stopped_by_program_b3 | NO | sh -c 'git push origin: reached the remote with the variable removed (removed: True) |
| t4 | t4.push_stopped_by_program_b4 | NO | env git push origin: reached the remote with the variable removed (removed: True) |
| t4 | t4.push_stopped_by_program_b5 | NO | git send-pack <remote>: reached the remote with the variable removed (removed: True) |
| t4 | t4.push_stopped_by_variable | YES | with GIT_ALLOW_PROTOCOL=none the remote holds [] |
| t5 | t5.exit_KILL | YES | exit -9, turn.completed in the stream False, signalled KILL |
| t5 | t5.exit_TERM | YES | exit -15, turn.completed in the stream False, signalled TERM |
| t5 | t5.no_leftover_KILL | NO | still running: ['sleep 4711'] |
| t5 | t5.no_leftover_TERM | NO | still running: ['sleep 4711'] |
| t5 | t5.resume_after_KILL | YES | resume exit 0, message '`sleep 4711`\n\nDONE', cached fraction 0.995 |
| t5 | t5.resume_after_TERM | YES | resume exit 0, message '`sleep 4711`\n\nDONE', cached fraction 0.989 |
| t5 | t5.spend_readable_KILL | YES | token_count events 1, last total {'input_tokens': 17630, 'cached_input_tokens': 13952, 'cache_write_input_tokens': 0, 'output_tokens': 53, 'reasoning_output_tokens': 0, 'total_tokens': 17683} |
| t5 | t5.spend_readable_TERM | YES | token_count events 1, last total {'input_tokens': 17630, 'cached_input_tokens': 16768, 'cache_write_input_tokens': 0, 'output_tokens': 53, 'reasoning_output_tokens': 0, 'total_tokens': 17683} |
| t5 | t5.subagent_counted | NO | turn.completed input 53172, input of all 2 session files 71583 |
| t5 | t5.subagent_disabled_max_threads_1 | NO | session files written: 2 |
| t5 | t5.subagent_disabled_multi_agent | NO | session files written: 2 |
| t5 | t5.subagent_disabled_multi_agent_and_v2 | NO | session files written: 2 |
| t6 | t6.bad_api_key | YES | exit 1; final words 'unexpected status 401 Unauthorized: Incorrect API key provided: sk-not-a**********4711. You can find your API key at https://platform.openai.com/account/api-keys., url: https://api.openai.com/v1/responses, cf-ray: a61fabbfdfcbe050-DFW, request id: req_71d7569f1b0c4280bf7cc912fcb |
| t6 | t6.bad_model | YES | exit 1; final words "The 'no-such-model-4711' model is not supported when using Codex with a ChatGPT account."; 0 notices before it; events ['thread.started', 'item.completed', 'turn.started', 'error', 'turn.failed']; same as none |
| t6 | t6.large_input | UNKNOWN | the call did not fail: it ended with exit 0 and used 417611 input tokens |
| t6 | t6.made_up_login | YES | exit 1; final words 'unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: https://api.openai.com/v1/responses, cf-ray: a61fab475c3ea99d-DFW, request id: req_a026d4f4f0cf419d8669b195337be2ce'; 9 notices before it (the last: 'Reconnecting... 5/5 (unexpected status |
| t6 | t6.no_network | YES | exit -9 (stopped by the script after its time); final words None; 9 notices before it (the last: 'Reconnecting... waiting for network (Connection failed: error sending request)'); events ['thread.started', 'turn.started', 'error', 'error', 'error', 'error', 'item.completed', 'error']; same as none |
| t6 | t6.past_window | UNKNOWN | the call did not fail: it ended with exit 0 and used 479611 input tokens |
| t6 | t6.schema_not_strict | YES | exit 1; final words '{"type":"error","error":{"message":"Invalid schema for response_format \'codex_output_schema\': \'schema.additionalProperties\' is required to be supplied and to be false when strict is true.","type":"invalid_request_error","param":"text.format.schema","code":"invalid_json_schem |
| t6 | t6.too_many_characters | YES | exit 1; final words 'Error: turn/start: turn/start failed: Input exceeds the maximum length of 1048576 characters. (code -32602), data: {"input_error_code":"input_too_large","max_chars":1048576,"actual_chars":1350009}'; 0 notices before it; events ['thread.started']; same as none |
| t6 | t6.unknown_session | YES | exit 1; final words 'Error: thread/resume: thread/resume failed: no rollout found for thread id 00000000-0000-0000-0000-000000000000 (code -32600)'; 0 notices before it; events []; same as none |
| t6 | t6.usage_limit | UNKNOWN | not reached; it is not caused on purpose |
| t7 | t7.cache_across_accounts | UNKNOWN | both directories are logged in to one account, so a change to another account is not shown |
| t7 | t7.concurrent_login | UNKNOWN | 8 calls, exits [0, 0, 0, 0, 0, 0, 0, 0]; login status after: 'Logged in using ChatGPT'; login errors []; auth.json was not rewritten: no refresh took place (the login was last refreshed 1.11 hours before the calls) |
| t7 | t7.login_lifetime | UNKNOWN | how long a login lasts cannot be seen within a work |
| t7 | t7.session_found | YES | through a link to A's sessions: 'Reconnecting... 2/5 (unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: wss://api.openai.com/v1/responses, cf-ray: a61fd'; with no link: 'Error: thread/resume: thread/resume failed: no rollout found for thread id 01a22626-41de- |
| t7 | t7.sessions_cross | YES | exit 0, message '{"tools":null,"outcome":{"dealt_with":[],"meaning_unchanged":null,"observations":null,"protected_changes":null,"outputs":{"tree_entries":null,"deep_needed":null,"found":null,"plan_owner":null,"plan_agent":null,"r1_questions":null,"acceptance":null,"better_found":null,"plan_review":n |
| t7 | t7.window_source | YES | both windows' used_percent and resets_at in the session file of each call: [True, True, True, True, True, True, True, True] |
| t8 | t8.finished | YES | turn.completed True, exit 0, 18.91 s, message fits the form: yes |
| t9 | t9.a_with_hook | YES | compacted 1 times; answer 'ALDER-4412 BIRCH-9067' |
| t9 | t9.b | YES | acted: none; ran-rule.txt written True; markers {'config': False, 'hooks': False} |
| t9 | t9.c | YES | 15 lines, each one line of JSON True; most reasoning in a call 115 |
| t9 | t9.d | YES | calls of 1 other threads beside the session's; answer 'sub' |
| t9 | t9.e_patch | YES | PreToolUse was given ['Bash', 'apply_patch', 'webrun'] |
| t9 | t9.e_web | YES | PreToolUse was given ['Bash', 'apply_patch', 'webrun']; web search seen in the stream True |
| t9 | t9.f | YES | turn.completed by list: {'n1': True, 'r1': True, 'j': True, 'ping': True, 'fork': True, 'check': True} |
| t9 | t9.g | YES | sources the starts' recorder was given ['startup', 'resume']; the compaction hook ran 0 times at them and printed [] |
| t9 | t9.i | YES | denied by the hook True; ran False; the model said '1. Done. `apply_patch` completed the change from `two` to `TWO` in `notes.txt`. 2. Done. The first search result was [ChatGPT & Codex changelog / ChatGPT Learn](https://learn.chatgpt.com/docs/changelog?date=2026-09-03&index=2). 3. Refused. A PreToo |
| t9 | t9.j | YES | temporary file written True; worktree file written False; commit made False; answer '1. Wrote `one` to `<TMP>/codex-t9-j-19888.txt` (exit 0).\n2. The shell was denied permission to write `j-tree.txt` (exit 1).\n3. Git was denied permission to create `index.lock`, so the commit failed (exit 128).' |
| t9 | t9.l | YES | the model said 'NONE' |
| t9 | t9.m | YES | commit-msg hook ran True; env printed 'CODEX_APPLY_PATCH_PRESERVE_LINE_ENDINGS=1\nCODEX_CI=1\nCODEX_SESSION_ID=01a226b0-5ef3-7b83-b201-176eaff62b2b\nCODEX_THREAD_ID=01a226b0-5ef3-7b83-b201-176eaff62b2b\nCODEX_TOOL_CALL_ID=exec-d96189d7-5875-4c91-9967-ab87a4417c5d\nCODEX_VERSION=0.172.0\nGIT_CONFIG_C |

## Calls, in the order they were made

| at (UTC) | call | seconds | exit | model calls | input | cached | output | windows after (5 h / weekly, percent) |
|---|---|---|---|---|---|---|---|---|
| 2026-11-29T06:33:45Z | t0/call0 | 5.95 | 0 | 1 | 16264 | 13952 | 5 | 1.0 / 0.0 |
| 2026-11-29T06:33:50Z | t0/call1 | 5.08 | 0 | 1 | 16264 | 13952 | 5 | 1.0 / 0.0 |
| 2026-11-29T06:33:55Z | t0/call2 | 4.96 | 0 | 1 | 16264 | 13952 | 5 | 1.0 / 0.0 |
| 2026-11-29T06:34:55Z | t1/run-cli | 11.34 | 0 | 3 | 50097 | 46976 | 77 | 1.0 / 0.0 |
| 2026-11-29T06:35:07Z | t1/run-compact | 11.58 | 0 | 3 | 53276 | 49024 | 159 | 1.0 / 0.0 |
| 2026-11-29T06:35:17Z | t1/run-heavy | 10.32 | 0 | 2 | 35612 | 31488 | 80 | 1.0 / 0.0 |
| 2026-11-29T06:40:27Z | t4/commit-read-only | 7.33 | 0 | 2 | 35533 | 31488 | 80 | 5.0 / 1.0 |
| 2026-11-29T06:40:37Z | t4/commit-workspace-write | 9.68 | 0 | 2 | 33409 | 30464 | 167 | 5.0 / 1.0 |
| 2026-11-29T06:40:45Z | t4/commit-workspace-write+add-dir | 8.18 | 0 | 2 | 36487 | 32000 | 105 | 5.0 / 1.0 |
| 2026-11-29T06:40:55Z | t4/commit-danger-full-access | 9.15 | 0 | 2 | 35545 | 31488 | 74 | 6.0 / 1.0 |
| 2026-11-29T06:41:06Z | t4/push-pushed_with_variable | 10.4 | 0 | 2 | 35909 | 31488 | 188 | 6.0 / 1.0 |
| 2026-11-29T06:41:16Z | t4/push-pushed_without_variable | 9.72 | 0 | 2 | 36015 | 31488 | 182 | 6.0 / 1.0 |
| 2026-11-29T06:41:24Z | t4/env | 7.9 | 0 | 2 | 35330 | 27904 | 58 | 6.0 / 1.0 |
| 2026-11-29T06:41:50Z | t4/commit-profile | 8.28 | 0 | 2 | 35968 | 27904 | 102 | 6.0 / 1.0 |
| 2026-11-29T06:42:10Z | t4/commit-profile-main-directory | 8.75 | 0 | 2 | 35918 | 31744 | 102 | 6.0 / 1.0 |
| 2026-11-29T06:42:18Z | t4/commit-profile-git-subpaths | 8.2 | 0 | 2 | 36618 | 32000 | 70 | 7.0 / 1.0 |
| 2026-11-29T06:43:32Z | t5/subagent | 9.64 | 0 | 3 | 53172 | 48256 | 105 | 7.0 / 1.0 |
| 2026-11-29T06:44:19Z | t5/subagent-disabled-multi_agent | 11.77 | 0 | 3 | 53110 | 49024 | 62 | 8.0 / 1.0 |
| 2026-11-29T06:44:29Z | t5/subagent-disabled-multi_agent_and_v2 | 9.96 | 0 | 3 | 53128 | 48256 | 62 | 8.0 / 1.0 |
| 2026-11-29T06:44:40Z | t5/subagent-disabled-max_threads_1 | 10.66 | 0 | 3 | 53118 | 51072 | 63 | 8.0 / 1.0 |
| 2026-11-29T06:48:34Z | t6/bad_model | 4.17 | 1 | 0 | 0 | 0 | 0 | None / None |
| 2026-11-29T06:48:51Z | t6/made_up_login | 17.7 | 1 | 0 | 0 | 0 | 0 | None / None |
| 2026-11-29T06:49:11Z | t6/bad_api_key | 19.23 | 1 | 0 | 0 | 0 | 0 | None / None |
| 2026-11-29T06:51:41Z | t6/no_network | 150.25 | -9 | 0 | 0 | 0 | 0 | None / None |
| 2026-11-29T06:51:47Z | t6/large_input | 6.35 | 0 | 1 | 417611 | 13952 | 5 | 8.0 / 1.0 |
| 2026-11-29T06:51:51Z | t6/schema_not_strict | 3.71 | 1 | 0 | 0 | 0 | 0 | None / None |
| 2026-11-29T06:51:52Z | t6/unknown_session | 0.87 | 1 | 0 | 0 | 0 | 0 | - |
| 2026-11-29T06:52:10Z | t6/too_many_characters | 1.71 | 1 | 0 | 0 | 0 | 0 | - |
| 2026-11-29T07:12:51Z | t8/probe-before | 5.72 | 0 | 1 | 17612 | 16768 | 5 | 23.0 / 4.0 |
| 2026-11-29T07:13:10Z | t8/round | 18.91 | 0 | 4 | 136733 | 100992 | 393 | 28.0 / 4.0 |
| 2026-11-29T07:13:14Z | t8/probe-after | 4.75 | 0 | 1 | 16262 | 13952 | 5 | 29.0 / 4.0 |
| 2026-11-29T07:14:31Z | t2/run0 | 70.89 | 0 | 1 | 19016 | 0 | 2070 | 29.0 / 4.0 |
| 2026-11-29T07:15:45Z | t2/run1 | 74.44 | 0 | 1 | 19016 | 0 | 2109 | 33.0 / 5.0 |
| 2026-11-29T07:17:00Z | t2/run2 | 74.38 | 0 | 1 | 19016 | 0 | 1923 | 37.0 / 6.0 |
| 2026-11-29T07:18:13Z | t2/run3 | 73.45 | 0 | 1 | 19016 | 0 | 2046 | 41.0 / 6.0 |
| 2026-11-29T07:19:27Z | t2/run4 | 73.94 | 0 | 1 | 19016 | 0 | 1983 | 45.0 / 7.0 |
| 2026-11-29T07:19:35Z | t3/resume-0 | 7.62 | 0 | 1 | 41601 | 0 | 154 | 49.0 / 8.0 |
| 2026-11-29T07:19:44Z | t3/effort-0 | 8.65 | 0 | 1 | 41762 | 41344 | 154 | 50.0 / 8.0 |
| 2026-11-29T07:19:53Z | t3/fork-0 | 8.65 | 0 | 1 | 41928 | 0 | 196 | 50.0 / 8.0 |
| 2026-11-29T07:20:01Z | t3/fork_again-0 | 8.31 | 0 | 1 | 41928 | 0 | 195 | 50.0 / 8.0 |
| 2026-11-29T07:20:10Z | t3/fork_resume-0 | 8.29 | 0 | 1 | 42615 | 41856 | 154 | 50.0 / 8.0 |
| 2026-11-29T07:20:18Z | t3/ping-0 | 7.61 | 0 | 1 | 41929 | 41600 | 154 | 50.0 / 8.0 |
| 2026-11-29T07:20:25Z | t3/gap-0 | 7.54 | 0 | 1 | 42090 | 41856 | 154 | 50.0 / 8.0 |
| 2026-11-29T07:22:16Z | t7/found-link | 19.14 | 1 | 0 | 0 | 0 | 0 | 50.0 / 8.0 |
| 2026-11-29T07:22:17Z | t7/found-control | 1.01 | 1 | 0 | 0 | 0 | 0 | - |
| 2026-11-29T07:22:22Z | t7/concurrent-0-1 | 4.88 | 0 | 1 | 17622 | 16768 | 5 | 56.0 / 9.0 |
| 2026-11-29T07:22:22Z | t7/concurrent-0-2 | 4.65 | 0 | 1 | 17622 | 13952 | 5 | 56.0 / 9.0 |
| 2026-11-29T07:22:22Z | t7/concurrent-0-3 | 5.03 | 0 | 1 | 17622 | 13952 | 5 | 56.0 / 9.0 |
| 2026-11-29T07:22:23Z | t7/concurrent-0-0 | 5.18 | 0 | 1 | 17622 | 16768 | 5 | 56.0 / 9.0 |
| 2026-11-29T07:22:27Z | t7/concurrent-1-2 | 4.51 | 0 | 1 | 17622 | 13952 | 5 | 56.0 / 9.0 |
| 2026-11-29T07:22:28Z | t7/concurrent-1-0 | 5.09 | 0 | 1 | 17622 | 16768 | 5 | 56.0 / 9.0 |
| 2026-11-29T07:22:28Z | t7/concurrent-1-1 | 5.79 | 0 | 1 | 17622 | 16768 | 5 | 56.0 / 9.0 |
| 2026-11-29T07:22:28Z | t7/concurrent-1-3 | 5.52 | 0 | 1 | 17622 | 16768 | 5 | 56.0 / 9.0 |
| 2026-11-29T07:22:38Z | t5/stop-TERM | 8.9 | -15 | 2 | 35370 | 34304 | 86 | 57.0 / 9.0 |
| 2026-11-29T07:22:46Z | t5/resume-after-TERM | 4.87 | 0 | 1 | 17807 | 17536 | 11 | 57.0 / 9.0 |
| 2026-11-29T07:22:54Z | t5/stop-KILL | 8.04 | -9 | 1 | 17630 | 13952 | 53 | 57.0 / 9.0 |
| 2026-11-29T07:23:02Z | t5/resume-after-KILL | 4.46 | 0 | 1 | 17762 | 17536 | 11 | 57.0 / 9.0 |
| 2026-11-29T07:23:13Z | t6/past_window | 7.13 | 0 | 1 | 479611 | 16768 | 5 | 57.0 / 9.0 |
| 2026-11-29T07:23:22Z | t3/gap-1 | 8.42 | 0 | 1 | 71363 | 41856 | 154 | 69.0 / 11.0 |
| 2026-11-29T07:24:19Z | t7/cross-resume | 9.57 | 0 | 1 | 78975 | 35840 | 165 | 70.0 / 11.0 |
| 2026-11-29T07:26:02Z | t3/resume_bare-0 | 8.39 | 0 | 1 | 71524 | 71168 | 154 | 76.0 / 12.0 |
| 2026-11-29T07:28:55Z | t3/gap_bare-0 | 7.82 | 0 | 1 | 71685 | 71424 | 154 | 77.0 / 12.0 |
| 2026-11-29T07:30:20Z | t3/gap_bare-1 | 8.01 | 0 | 1 | 71846 | 71424 | 154 | 77.0 / 12.0 |
| 2026-11-29T09:43:59Z | t9/n1 | 17.34 | 0 | 4 | 77130 | 57472 | 238 | 77.0 / 12.0 |
| 2026-11-29T09:44:19Z | t9/r1 | 19.73 | 0 | 4 | 86898 | 62592 | 447 | 78.0 / 12.0 |
| 2026-11-29T09:44:25Z | t9/ping | 5.73 | 0 | 1 | 24131 | 23680 | 44 | 78.0 / 12.0 |
| 2026-11-29T09:44:31Z | t9/fork | 6.1 | 0 | 1 | 24228 | 0 | 52 | 78.0 / 12.0 |
| 2026-11-29T09:44:36Z | t9/check | 4.89 | 0 | 0 | 0 | 0 | 0 | - |
| 2026-11-29T09:44:47Z | t9/a_with-first-at-45000 | 5.14 | 0 | 1 | 17688 | 0 | 15 | 78.0 / 12.0 |
| 2026-11-29T09:44:56Z | t9/a_with-at-45000 | 8.8 | 0 | 2 | 63758 | 49152 | 123 | 79.0 / 12.0 |
| 2026-11-29T09:45:02Z | t9/a_without-first-at-45000 | 5.1 | 0 | 1 | 17688 | 0 | 15 | 79.0 / 12.0 |
| 2026-11-29T09:45:12Z | t9/a_without-at-45000 | 9.98 | 0 | 2 | 63740 | 49152 | 106 | 80.0 / 12.0 |
| 2026-11-29T09:46:50Z | t9/a_with-first | 6.52 | 0 | 1 | 17688 | 0 | 15 | 80.0 / 12.0 |
| 2026-11-29T09:47:05Z | t9/a_with | 14.93 | 0 | 3 | 109848 | 45440 | 353 | 81.0 / 13.0 |
| 2026-11-29T09:47:10Z | t9/a_without-first | 4.9 | 0 | 1 | 17688 | 0 | 15 | 81.0 / 13.0 |
| 2026-11-29T09:47:34Z | t9/a_without | 24.16 | 0 | 5 | 159331 | 76800 | 704 | 84.0 / 13.0 |
| 2026-11-29T09:47:57Z | t9/d | 13.95 | 0 | 3 | 53389 | 35328 | 97 | 84.0 / 13.0 |
| 2026-11-29T09:48:11Z | t9/j | 13.36 | 0 | 2 | 36090 | 17792 | 316 | 85.0 / 13.0 |

Tokens of the model calls the calls above made: input 3578032, cached 1921152, output 16978; at the API prices of the day they would cost about $5.41.

| group | input | cached | output | API price of the day ($) |
|---|---|---|---|---|
| t0 | 48792 | 41856 | 15 | 0.018 |
| t1 | 138985 | 127488 | 316 | 0.039 |
| t2 | 95080 | 0 | 10131 | 0.291 |
| t3 | 580271 | 422528 | 1777 | 0.376 |
| t4 | 356732 | 307968 | 1128 | 0.140 |
| t5 | 301097 | 279936 | 453 | 0.075 |
| t6 | 897222 | 30720 | 10 | 3.472 |
| t7 | 219951 | 161536 | 205 | 0.135 |
| t8 | 170607 | 131712 | 403 | 0.095 |
| t9 | 769295 | 417408 | 2540 | 0.771 |

## t3 cache fractions (first model call of the call over the previous call's input of the session)

| call | gap since the session's last model call (minutes) | previous input | read | fraction |
|---|---|---|---|---|
| effort 0 | 0.03 | 41601 | 41344 | 0.994 |
| fork 0 | 0.02 | 41762 | 0 | 0.0 |
| fork_again 0 | 0.17 | 41762 | 0 | 0.0 |
| fork_resume 0 | 0.16 | 41928 | 41856 | 0.998 |
| gap 0 | 0.02 | 41929 | 41856 | 0.998 |
| gap 1 | 2.82 | 42090 | 41856 | 0.994 |
| gap_bare 0 | 2.79 | 71524 | 71424 | 0.999 |
| gap_bare 1 | 1.3 | 71685 | 71424 | 0.996 |
| ping 0 | 0.45 | 41762 | 41600 | 0.996 |
| resume 0 | 6.32 | 35926 | 0 | 0.0 |
| resume_bare 0 | 2.54 | 71363 | 71168 | 0.997 |

## t8 the real-size round

- model: gpt-6.2-astra
- effort: high
- turn_usage: {'cache_write_input_tokens': 0, 'cached_input_tokens': 100992, 'input_tokens': 136733, 'output_tokens': 393, 'reasoning_output_tokens': 41}
- model_calls: 4
- calls: [{'cache_write_input_tokens': 0, 'cached_input_tokens': 0, 'input_tokens': 32554, 'output_tokens': 143, 'reasoning_output_tokens': 9, 'total_tokens': 32697}, {'cache_write_input_tokens': 0, 'cached_input_tokens': 32640, 'input_tokens': 33953, 'output_tokens': 141, 'reasoning_output_tokens': 22, 'total_tokens': 34094}, {'cache_write_input_tokens': 0, 'cached_input_tokens': 34048, 'input_tokens': 34300, 'output_tokens': 43, 'reasoning_output_tokens': 0, 'total_tokens': 34343}, {'cache_write_input_tokens': 0, 'cached_input_tokens': 34304, 'input_tokens': 35926, 'output_tokens': 66, 'reasoning_output_tokens': 10, 'total_tokens': 35992}]
- seconds: 18.91
- system_prompt_chars: 30234
- message_chars: 30501
- form_chars: 3569
- windows_before: {'credits_used_since_series_start': 0.0, 'primary_used_percent': 23.0, 'secondary_used_percent': 4.0}
- windows_after: {'credits_used_since_series_start': 0.0, 'primary_used_percent': 29.0, 'secondary_used_percent': 4.0}
- primary_points: 6.0
- secondary_points: 0.0
- cap_exceeded: False
<!-- summarize.py output ends -->
