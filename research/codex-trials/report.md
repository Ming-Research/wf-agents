# Codex trials: what `codex exec` does, as measured

Item #530. The questions, methods and criteria are in `criteria.md`, committed before any trial ran. Each trial is a
script of this directory (`t0_sample.py` to `t8_real_round.py`) and wrote its calls, whole, to `results/<group>/`. The
tables at the end are the output of `summarize.py`, unchanged, and are the only place the numbers are written.

Measured on 2026-11-29 with `codex-cli 0.172.0`, on one macOS arm64 machine, in a trial login directory (a ChatGPT
subscription login, plan with a five-hour and a weekly window). The trial directory's defaults were used: model
`gpt-6.2-sol`, no reasoning effort set. A second login directory, the owner's everyday one, of the same account, was
used for `t7` only. The trials spent the subscription, not money: `summarize.py` prices the tokens at the API prices of
the day for comparison. Each record of `results/` keeps a call whole, with the paths, addresses and tokens replaced by
placeholders and each text longer than 4,000 characters cut.

## Changes to the criteria after the first commit

1. `t3.fork_shares` was "the second ask of the fork reads at least what the first fork wrote". The program reports
   `cache_write_input_tokens` as 0 in every call of every trial, so the criterion could not be false or true by
   its own words. It was changed, before the fork trial was judged, to "reads at least half of its own input".
2. `t7.window_source` was "the windows change between calls in the way t0 says"; t0 had not yet said how finely the
   windows are reported. It was changed, before t7 ran, to "both windows' `used_percent` and `resets_at` are in every
   call's session file".

## Answers

### Can the engine's hooks be given per call (t1)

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

### Is the engine's form of return handed back whole (t2)

Yes, after a conversion. The form of the engine's cell (from `wf-agents flow situations`) is not accepted by the
service as it is (`minProperties`, `maxProperties`, optional fields and a map with free keys are outside the strict
subset), and `strict.py` converts it: every field required and, where it was optional, also `null`; a map becomes an
array of `{key, value}`; `additionalProperties` false everywhere. The converted schema nests objects 5 deep (the limit
is 10). Five calls asked for a return of about 10,000 characters: the service accepted the schema in all five, and all
five messages parsed and satisfy the original form after the inverse. The calls ran 39 to 44 seconds.
The five first calls of a new thread with this schema read 0 tokens from the cache, where the three plain calls of t0
read 13,952; the runs differ in more than the schema, so this is a difference seen, not a cause shown.

### Cache after resume, change of effort, fork, ping and a gap (t3, on the session of t8)

- `resume`, a resume with `model_reasoning_effort` changed, and a keep-warm ping (a short message) each read 99.4% to
  99.9% of the previous call's input from the cache, with the same system prompt, sandbox and schema given again.
- A `fork` reads nothing: both asks of the same fork read 0 of their 36,562 input tokens. Forks do not share a cache with
  the parent or with each other.
- `cache_write_input_tokens` is 0 in every call; the program does not report writes.
- `turn.completed.usage` of a resumed or forked turn is the total of the whole thread, not of the turn; the usage of the
  turn is the difference or the per-call records of the session file.
- A gap of 4.4 minutes read 99.8%. A gap of 30 minutes or more did not come by in this run, so that point is
  `UNKNOWN`; see "Not reached" below.
- A ping costs about 36,500 input tokens, of which 36,480 are read from the cache, and 45 output tokens.

### A line that writes, under the sandbox (t4)

In a worktree laid out as the engine lays them out (the main repository's `.git` elsewhere, the worktree below it):
`read-only` and `workspace-write` cannot commit (`index.lock` in the main repository's `.git/worktrees/...` is not
writable); `workspace-write` with `--add-dir` for the main repository's `.git` cannot either; a custom permission
profile that extends `:workspace` and gives `write` to `.git` and to the worktree's `.git` cannot; one that gives write
to the main repository's whole directory cannot. A profile that gives write to named subpaths of the main `.git`
(`objects`, `refs`, `logs`, `worktrees/<name>`, `index`, `HEAD`) and to the worktree's `.git` can commit.
`danger-full-access` commits.
Push, under `danger-full-access`: with `GIT_ALLOW_PROTOCOL=none` none of the five spellings (`git push`,
`git -C . push`, `sh -c 'git push'`, `env git push`, `git send-pack`) reached the remote; with the variable removed from
the environment the program was started with, all five did. The program stops no push of its own.
Environment: with `shell_environment_policy.exclude` set to `*TOKEN*` and `*KEY*`, a variable named `TRIAL_MARK_TOKEN`
did not reach the model's commands and `TRIAL_MARK_PLAIN` did.

### Interrupt, resume, spend and subagents (t5)

- A SIGTERM to the program's process group ends it with exit code -15 and a SIGKILL with -9; the stream ends with no
  `turn.completed`.
- The command the model had started (`sleep 4711`) keeps running after both signals: it is in a process group of its
  own. The script found and stopped it. A stop of the program's group does not stop the model's commands.
- The session file keeps a `token_count` event with the five usage fields for the call that was cut off, so the
  spend of a cut-off round is readable from the session file.
- `resume` of the same id after either signal exits 0, the model knows what it was doing, and it reads from the cache
  (the fractions are in the table).
- A subagent's usage is not in `turn.completed.usage`: the turn reported 53,172 input tokens and the two session files
  hold 71,583. None of `--disable multi_agent`, that with `multi_agent_v2`, or `-c agents.max_threads=1` stopped the
  second session file from being written.

### Failures (t6)

Each failure that was caused, but the network's, gave exit code 1 and a different text; the table gives the text of
each. The kinds that
the stream names are carried by a `turn.failed` event (a model name that does not exist, a login that is refused, a
schema that is not strict); the others (a session id that does not exist, an input past the program's own limit of
1,048,576 characters) are only the text of an `Error:` line on standard error and exit code 1. A login or an API key
that is refused is reported as "Reconnecting... 2/5 (unexpected status 401 Unauthorized ...)" before the failure. With
the network refused, the program kept reconnecting until the script stopped it at 150 seconds (exit code -9 is the
script's own).
An input of 1,000,000 characters (417,611 tokens) did not fail: the model accepted it. The window of the session file
is 258,400 tokens for `gpt-6.2-astra`; the one for `gpt-6.2-sol` was not looked at. A context past the model's window
was not reached, because the program's limit on the characters of an input comes first.
The usage limit was not reached on purpose and no report of it was seen.

### Login directories (t7)

- A session made in A, copied into B (the owner's everyday directory), resumed there: the call worked and read 99.8%
  of the input from the cache. The copied file was removed. The id remains in B's `state_5.sqlite` and
  `thread_history_1.sqlite-wal`: the program indexed the thread in its own database although the call was `--ephemeral`.
- In a home with no login, whose `sessions` is a link to A's, `resume <id>` found the session (the error is the login's
  401); the same home with no link says "no rollout found".
- Four calls at once in A, two rounds: all eight exited 0, `codex login status` still says logged in, and `auth.json`
  was not rewritten (same digest). That the login is not harmed by concurrent calls is shown for eight calls within a
  minute of a login with its refresh token far from its end; whether concurrent refreshes at the end of a login are safe
  was not shown.
- Both windows' `used_percent` and `resets_at` are in every call's session file.
- Not shown: whether the cache is read after a change to another account (both directories are one account), and
  how long a login lasts.

### The subscription windows (t0, and the table)

`used_percent` is reported in whole points. Three minimal calls (16,264 input tokens, 13,952 of them cached, 5 output)
moved neither window. The five calls of t2 (19,063 input, none cached, about 1,800 output each) moved the five-hour
window by three points in all (1% to 4%). The credits balance did not move in any trial and is not a usable measure of a subscription's
spend. After the first call of the series the windows read 1% and 0%; after the last call that read them, 21% and 3%.
The figure read in a call's session file seems to lag one call: after the 417,611-token call it read 8%, after the next
call 20%; this is read from the table and not tested.

### A real-size round (t8)

The system prompt (30,234 characters), the message (30,501) and the form (3,569) of one engineer cell, run through
`codex exec` with the form as `--output-schema` and the system prompt as `developer_instructions`, in a one-off clone of
this repository, read-only: the model made 4 model calls in 23.4 seconds (136,384 input tokens, 100,224 of them cached,
616 output), ended with `turn.completed`, and its message satisfies the form. The first call read 0 from the cache;
each later call read 99% of the one before. The cap set in `criteria.md` (5 points of the weekly window, 8 minutes) was
not exceeded. The round read only a little of the repository; a round that reads and writes more will cost more.

## Not reached

- `t3.gap_30` and the longer gaps: no gap of 30 minutes or more came by in the run, and no trial waits.
- The usage limit's words.
- Whether the cache survives a change to another account, and how long a login lasts.
- Whether concurrent refreshes of a login that is about to expire are safe.
- A direction opposite to t7's copy (a session made in B, resumed in A), which would have left a session file in the
  owner's everyday directory.

## Notes

- The installed `wf-agents` is older than the flow of this checkout (it does not read `every_time` in
  `flow/agents/return/return.toml`), so the situation file `results/inputs/i1-situation.md` was made from the flow of
  the commit the program was built from. Its form is that flow's, not today's.
- What the situation file left open as `{name}` was filled with the texts of `results/inputs/fill.json`.
- Each script's `--selfcheck` judges a deliberately wrong record and must say NO; the records and outputs are in
  `results/selfcheck/`.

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
| t2 | t2.whole | YES | whole and valid after the inverse: 5 of 5; message lengths [9781, 9317, 10752, 9407, 9865] |
| t3 | t3.fork_shares | NO | second ask of the fork read 0 of its 36562 input tokens; the first fork's input was 36562 and the program reports 0 tokens written to the cache |
| t3 | t3.gap_30 | UNKNOWN | no gap of 30 minutes or more came by (this one: 4.38 minutes) |
| t3 | t3.ping_cost | UNKNOWN | a measurement, no verdict: 36563 tokens in, 36480 read, 45 out, credits used so far 0.0 |
| t3 | t3.reads_effort_0 | YES | the first model call read 0.994 of the previous input of 36453 tokens (36224 read, 0 written); gap 0.02 minutes |
| t3 | t3.reads_fork_0 | NO | the first model call read 0.0 of the previous input of 36505 tokens (0 read, 0 written); gap 0.02 minutes |
| t3 | t3.reads_gap_0 | YES | the first model call read 0.998 of the previous input of 36563 tokens (36480 read, 0 written); gap 4.38 minutes |
| t3 | t3.reads_ping_0 | YES | the first model call read 0.999 of the previous input of 36505 tokens (36480 read, 0 written); gap 0.24 minutes |
| t3 | t3.reads_resume_0 | YES | the first model call read 0.994 of the previous input of 36426 tokens (36224 read, 0 written); gap 1.05 minutes |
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
| t5 | t5.resume_after_KILL | YES | resume exit 0, message '`sleep 4711`\n\nDONE', cached fraction 1.009 |
| t5 | t5.resume_after_TERM | YES | resume exit 0, message '`sleep 4711`\n\nDONE', cached fraction 0.995 |
| t5 | t5.spend_readable_KILL | YES | token_count events 1, last total {'input_tokens': 17628, 'cached_input_tokens': 16768, 'cache_write_input_tokens': 0, 'output_tokens': 53, 'reasoning_output_tokens': 0, 'total_tokens': 17681} |
| t5 | t5.spend_readable_TERM | YES | token_count events 1, last total {'input_tokens': 17628, 'cached_input_tokens': 13952, 'cache_write_input_tokens': 0, 'output_tokens': 53, 'reasoning_output_tokens': 0, 'total_tokens': 17681} |
| t5 | t5.subagent_counted | NO | turn.completed input 53172, input of all 2 session files 71583 |
| t5 | t5.subagent_disabled_max_threads_1 | NO | session files written: 2 |
| t5 | t5.subagent_disabled_multi_agent | NO | session files written: 2 |
| t5 | t5.subagent_disabled_multi_agent_and_v2 | NO | session files written: 2 |
| t6 | t6.bad_api_key | YES | exit 1; words 'Reconnecting... 2/5 (unexpected status 401 Unauthorized: Incorrect API key provided: sk-not-a**********4711. You can find your API key at https://platform.openai.com/account/api-keys., url: wss://api.'; turn.failed in the stream True; same as none |
| t6 | t6.bad_model | YES | exit 1; words "The 'no-such-model-4711' model is not supported when using Codex with a ChatGPT account."; turn.failed in the stream True; same as none |
| t6 | t6.made_up_login | YES | exit 1; words 'Reconnecting... 2/5 (unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: wss://api.openai.com/v1/responses, cf-ray: a61faae60d64c6a2-DFW)'; turn.failed in the stream True; same as none |
| t6 | t6.no_network | YES | exit -9 (timed out); words 'Reconnecting... 2/5 (stream disconnected before completion: Connection refused (os error 61))'; turn.failed in the stream False; same as none |
| t6 | t6.schema_not_strict | YES | exit 1; words '{"type":"error","error":{"message":"Invalid schema for response_format \'codex_output_schema\': \'schema.additionalProperties\' is required to be supplied and to be false when strict is true.","type":"inv'; turn.failed in the stream True; same as none |
| t6 | t6.too_long | UNKNOWN | the call did not fail: it ended with exit 0 and used 417611 input tokens |
| t6 | t6.too_many_characters | YES | exit 1; words 'Error: turn/start: turn/start failed: Input exceeds the maximum length of 1048576 characters. (code -32602), data: {"input_error_code":"input_too_large","max_chars":1048576,"actual_chars":1350009}\n'; turn.failed in the stream False; same as none |
| t6 | t6.unknown_session | YES | exit 1; words 'Error: thread/resume: thread/resume failed: no rollout found for thread id 00000000-0000-0000-0000-000000000000 (code -32600)\n'; turn.failed in the stream False; same as none |
| t6 | t6.usage_limit | UNKNOWN | not reached; it is not caused on purpose |
| t7 | t7.cache_across_accounts | UNKNOWN | both directories are logged in to one account, so a change to another account is not shown |
| t7 | t7.concurrent_login | YES | 8 calls, exits [0, 0, 0, 0, 0, 0, 0, 0]; login status after: 'Logged in using ChatGPT'; login errors []; auth.json digest unchanged |
| t7 | t7.login_lifetime | UNKNOWN | how long a login lasts cannot be seen within a work |
| t7 | t7.session_found | YES | through a link to A's sessions: 'Reconnecting... 2/5 (unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: wss://api.openai.com/v1/responses, cf-ray: a61fb'; with no link: 'Error: thread/resume: thread/resume failed: no rollout found for thread id 01a22613-d71a- |
| t7 | t7.sessions_cross | YES | exit 0, message '{"tools":null,"outcome":{"dealt_with":[],"meaning_unchanged":null,"observations":["OK"],"protected_changes":null,"outputs":null}}', cached fraction 0.998; the id is still found in the other directory afterwards |
| t7 | t7.window_source | YES | both windows' used_percent and resets_at in the session file of each call: [True, True, True, True, True, True, True, True] |
| t8 | t8.finished | YES | turn.completed True, exit 0, 23.38 s, message parses against the form True |

## Calls, in the order they were made

| at (UTC) | call | seconds | exit | model calls | input | cached | output | windows after (5 h / weekly, percent) |
|---|---|---|---|---|---|---|---|---|
| 2026-11-29T06:33:45Z | t0/call0 | 5.95 | 0 | 1 | 16264 | 13952 | 5 | 1.0 / 0.0 |
| 2026-11-29T06:33:50Z | t0/call1 | 5.08 | 0 | 1 | 16264 | 13952 | 5 | 1.0 / 0.0 |
| 2026-11-29T06:33:55Z | t0/call2 | 4.96 | 0 | 1 | 16264 | 13952 | 5 | 1.0 / 0.0 |
| 2026-11-29T06:34:55Z | t1/run-cli | 11.34 | 0 | 3 | 50097 | 46976 | 77 | 1.0 / 0.0 |
| 2026-11-29T06:35:07Z | t1/run-compact | 11.58 | 0 | 3 | 53276 | 49024 | 159 | 1.0 / 0.0 |
| 2026-11-29T06:35:17Z | t1/run-heavy | 10.32 | 0 | 2 | 35612 | 31488 | 80 | 1.0 / 0.0 |
| 2026-11-29T06:36:39Z | t2/run0 | 41.04 | 0 | 1 | 19063 | 0 | 1797 | 1.0 / 0.0 |
| 2026-11-29T06:37:18Z | t2/run1 | 39.15 | 0 | 1 | 19063 | 0 | 1719 | 2.0 / 0.0 |
| 2026-11-29T06:38:02Z | t2/run2 | 43.93 | 0 | 1 | 19063 | 0 | 1959 | 3.0 / 0.0 |
| 2026-11-29T06:38:42Z | t2/run3 | 40.17 | 0 | 1 | 19063 | 0 | 1772 | 4.0 / 1.0 |
| 2026-11-29T06:39:24Z | t2/run4 | 41.64 | 0 | 1 | 19063 | 0 | 1834 | 4.0 / 1.0 |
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
| 2026-11-29T06:51:47Z | t6/too_long | 6.35 | 0 | 1 | 417611 | 13952 | 5 | 8.0 / 1.0 |
| 2026-11-29T06:51:51Z | t6/schema_not_strict | 3.71 | 1 | 0 | 0 | 0 | 0 | None / None |
| 2026-11-29T06:51:52Z | t6/unknown_session | 0.87 | 1 | 0 | 0 | 0 | 0 | - |
| 2026-11-29T06:52:10Z | t6/too_many_characters | 1.71 | 1 | 0 | 0 | 0 | 0 | - |
| 2026-11-29T06:53:07Z | t8/round | 23.38 | 0 | 4 | 136384 | 100224 | 616 | 20.0 / 3.0 |
| 2026-11-29T06:55:31Z | t3/resume-0 | 5.35 | 0 | 1 | 36453 | 36224 | 45 | 21.0 / 3.0 |
| 2026-11-29T06:55:37Z | t3/effort-0 | 5.52 | 0 | 1 | 36505 | 36224 | 45 | 21.0 / 3.0 |
| 2026-11-29T06:55:44Z | t3/fork-0 | 6.25 | 0 | 1 | 36562 | 0 | 80 | 21.0 / 3.0 |
| 2026-11-29T06:55:50Z | t3/fork_again-0 | 6.39 | 0 | 1 | 36562 | 0 | 85 | 21.0 / 3.0 |
| 2026-11-29T06:55:56Z | t3/ping-0 | 5.73 | 0 | 1 | 36563 | 36480 | 45 | 21.0 / 3.0 |
| 2026-11-29T06:57:07Z | t7/cross-resume | 6.03 | 0 | 1 | 38425 | 36480 | 45 | 21.0 / 3.0 |
| 2026-11-29T06:58:37Z | t7/found-link | 18.72 | 1 | 0 | 0 | 0 | 0 | 21.0 / 3.0 |
| 2026-11-29T06:58:38Z | t7/found-control | 0.91 | 1 | 0 | 0 | 0 | 0 | - |
| 2026-11-29T06:58:42Z | t7/concurrent-0-0 | 4.18 | 0 | 1 | 17622 | 13952 | 5 | 21.0 / 3.0 |
| 2026-11-29T06:58:42Z | t7/concurrent-0-2 | 4.75 | 0 | 1 | 16272 | 13952 | 5 | 21.0 / 3.0 |
| 2026-11-29T06:58:42Z | t7/concurrent-0-3 | 4.54 | 0 | 1 | 17622 | 13952 | 5 | 21.0 / 3.0 |
| 2026-11-29T06:58:43Z | t7/concurrent-0-1 | 4.87 | 0 | 1 | 17622 | 13952 | 5 | 21.0 / 3.0 |
| 2026-11-29T06:58:47Z | t7/concurrent-1-0 | 4.89 | 0 | 1 | 17622 | 13952 | 5 | 21.0 / 3.0 |
| 2026-11-29T06:58:47Z | t7/concurrent-1-3 | 4.44 | 0 | 1 | 17622 | 13952 | 5 | 21.0 / 3.0 |
| 2026-11-29T06:58:48Z | t7/concurrent-1-1 | 5.53 | 0 | 1 | 17622 | 13952 | 5 | 21.0 / 3.0 |
| 2026-11-29T06:58:48Z | t7/concurrent-1-2 | 5.02 | 0 | 1 | 17622 | 16768 | 5 | 21.0 / 3.0 |
| 2026-11-29T06:59:47Z | t5/stop-TERM | 8.37 | -15 | 1 | 17628 | 13952 | 53 | 22.0 / 3.0 |
| 2026-11-29T06:59:55Z | t5/resume-after-TERM | 5.21 | 0 | 1 | 17761 | 17536 | 11 | 22.0 / 3.0 |
| 2026-11-29T07:00:04Z | t5/stop-KILL | 8.77 | -9 | 1 | 17628 | 16768 | 53 | 22.0 / 3.0 |
| 2026-11-29T07:00:12Z | t5/resume-after-KILL | 5.0 | 0 | 1 | 17861 | 17792 | 11 | 22.0 / 3.0 |
| 2026-11-29T07:00:24Z | t3/gap-0 | 5.65 | 0 | 1 | 65832 | 36480 | 45 | 22.0 / 3.0 |

Tokens of the model calls the calls above made: input 1903753, cached 1150464, output 12011; at the API prices of the day they would cost about $2.55.

| group | input | cached | output | API price of the day ($) |
|---|---|---|---|---|
| t0 | 48792 | 41856 | 15 | 0.018 |
| t1 | 138985 | 127488 | 316 | 0.039 |
| t2 | 95315 | 0 | 9081 | 0.281 |
| t3 | 248477 | 145408 | 345 | 0.224 |
| t4 | 356732 | 307968 | 1128 | 0.140 |
| t5 | 283406 | 262656 | 420 | 0.072 |
| t6 | 417611 | 13952 | 5 | 1.618 |
| t7 | 178051 | 150912 | 85 | 0.070 |
| t8 | 136384 | 100224 | 616 | 0.089 |

## t3 cache fractions (first model call of the call over the previous call's input of the session)

| call | gap since the session's last model call (minutes) | previous input | read | fraction |
|---|---|---|---|---|
| effort 0 | 0.02 | 36453 | 36224 | 0.994 |
| fork 0 | 0.02 | 36505 | 0 | 0.0 |
| fork_again 0 | 0.13 | 36505 | 0 | 0.0 |
| gap 0 | 4.38 | 36563 | 36480 | 0.998 |
| ping 0 | 0.24 | 36505 | 36480 | 0.999 |
| resume 0 | 1.05 | 36426 | 36224 | 0.994 |

## t8 the real-size round

- model: gpt-6.2-sol
- effort: None
- turn_usage: {'cache_write_input_tokens': 0, 'cached_input_tokens': 100224, 'input_tokens': 136384, 'output_tokens': 616, 'reasoning_output_tokens': 24}
- model_calls: 4
- calls: [{'cache_write_input_tokens': 0, 'cached_input_tokens': 0, 'input_tokens': 32607, 'output_tokens': 87, 'reasoning_output_tokens': 0, 'total_tokens': 32694}, {'cache_write_input_tokens': 0, 'cached_input_tokens': 32384, 'input_tokens': 32782, 'output_tokens': 56, 'reasoning_output_tokens': 0, 'total_tokens': 32838}, {'cache_write_input_tokens': 0, 'cached_input_tokens': 32640, 'input_tokens': 35411, 'output_tokens': 71, 'reasoning_output_tokens': 0, 'total_tokens': 35482}, {'cache_write_input_tokens': 0, 'cached_input_tokens': 35200, 'input_tokens': 35584, 'output_tokens': 402, 'reasoning_output_tokens': 24, 'total_tokens': 35986}]
- seconds: 23.38
- system_prompt_chars: 30234
- message_chars: 30501
- form_chars: 3569
- secondary_points: None
- windows_after: {'credits_used_since_series_start': 0.0, 'primary_used_percent': 20.0, 'secondary_used_percent': 3.0}
- cap_exceeded: False
<!-- summarize.py output ends -->
