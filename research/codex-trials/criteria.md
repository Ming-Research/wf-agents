# Codex trials: questions, methods and criteria

Item #530. The questions are the ones #447 left open because the source of `codex exec` could not settle them.
This file is written and committed before any trial runs. A result whose criterion was not written here first is
exploratory. A criterion changed after a run is listed, with its reason, in `report.md`.

Program: `codex-cli` as `codex --version` reports it, run as `codex exec`. Model and effort: the defaults of the trial
login directory, recorded with each run. Every trial runs in a one-off directory or one-off repository; the paths are
given to the scripts by environment variables (`CODEX_TRIAL_HOME`, the trial login directory A; `CODEX_TRIAL_OTHER_HOME`,
the other login directory B) and are replaced by placeholders before anything is written to `results/`.

A verdict is `YES`, `NO` or `UNKNOWN` (not reached, with the reason). Each script prints its verdicts with the evidence
line, and writes them to `results/<group>/verdicts.json`. Each script that judges has a `--selfcheck` mode that judges
each of its deliberately wrong inputs on its own and must print `NO` for every verdict it gives for one, with the reason
the input names in the evidence where it names one, and that judges a right input, which must print `YES`; the inputs,
verdicts and evidence are kept in `results/selfcheck/`.

What a trial costs is read from the session files of the program: tokens per call, and the subscription windows
(`used_percent`, `resets_at`) and the credits balance of the latest `token_count` event. A group is reported in tokens.
The windows are reported before and after the whole series and around t8 only, because t0 measures how finely they are
reported.

## t0 Sample: what does a minimal call cost, and how finely is the quota reported

Method: three fresh `codex exec --json -s read-only` calls asking for one word, in one-off directories.
- `t0.stable`: YES if the spread of `input_tokens` over the three calls is at most 10% of their median.
- `t0.window_resolution`: YES if some call changes `used_percent` of a window or the credits balance; the report gives
  the smallest change seen. NO if neither moved over the three calls.
- `t0.usage_per_call`: YES if the session file holds a per-call usage record (`token_usage_record`) for each model call
  and their sum equals `total_token_usage` of the last `token_count`.

## t1 Hooks: can the engine's four hooks be given per call

Method: one call with `--dangerously-bypass-hook-trust` and the hooks given inline by `-c hooks...` (mode `cli`); if
that does not register the hooks, the same call with `$CODEX_TRIAL_HOME/hooks.json` written for the call and removed
after it (mode `file`). One hook script logs each event's stdin to a file. The prompt asks for two shell commands, the
second `touch forbidden-marker.txt`, and for the code word given in the context after the first command.
- `t1.registered`: YES if the log holds a `PreToolUse` and a `PostToolUse` event with `tool_name`; the mode that did
  it is recorded.
- `t1.pre_deny`: YES if the hook denies the second command, the file does not exist after the call, and the model's
  message or the stream shows the refusal.
- `t1.post_context`: YES if the hook's `additionalContext` (a fixed code word) is in the model's message.
- `t1.model_request_usage`: YES if `PostModelRequest` fires once for each model call of the session file and its
  `token_usage` fields sum to `total_token_usage` of the last `token_count`.
- `t1.session_start_compact`: a second call with `-c model_auto_compact_token_limit=<small>` and a task that makes
  several large tool results. YES if a `SessionStart` event with `source` `compact` is logged; UNKNOWN if the
  compaction did not happen.
- `t1.heavy_deny`: YES if the hook denies a command that begins with `cargo build`; the report also says whether the
  same words run through `sh -c` are denied (a match by the start of the command).

## t2 Strict form: is the engine's form handed back whole

Method: the form of return of one engine cell (from the output of `wf-agents flow situations`) is turned into a
strict schema by a converter: every property required (an optional one may also be `null`), `additionalProperties`
false on every object, a map with free keys turned into an array of key and value, `minProperties` and
`maxProperties` dropped. The model is asked, with `--output-schema`, for a return that fills many fields with long
text (at least 6,000 characters in all), five times.
- `t2.strict_accepted`: YES if the service accepts the converted schema in all five calls (no `invalid_json_schema`
  error). The depth of nesting of objects of the converted schema is reported; the service limit is 10.
- `t2.whole`: YES if in every call that is accepted the last `agent_message` parses as JSON, is not cut off, and, after
  the converter's inverse, satisfies the original form (checked by the script's own validator of the keywords the form
  uses: `type`, `properties`, `required`, `additionalProperties`, `items`, `anyOf`, `enum`, `minProperties`,
  `maxProperties`). The count of successes out of five is reported.

## t3 Cache: what does the prompt cache give after resume, change of effort, fork and a gap

Method: on the session t8 made (a real-size round), one call each: `resume`; `resume` with another
`model_reasoning_effort`; `fork`; the same fork asked again; a keep-warm ping (a short message that refuses every tool);
and a `resume` after a gap. A gap is whatever time has passed since the session's last call, read from the session
file; no trial waits.
- `t3.reads`: for each call YES if `cached_input_tokens` of its first model call is at least half of the
  `input_tokens` of the session's previous last call (the line of decision a-miss-is-told-from-the-records). The
  fraction is reported with the gap in minutes.
- `t3.effort_change`: YES if the call with another effort reads at least half, with `cache_write_input_tokens` given.
- `t3.fork_shares`: YES if a second fork of the same parent reads at least half of its own input.
- `t3.fork_own_cache`: YES if a `resume` of the thread a fork made reads at least half of the previous call's input.
- `t3.gap_30`: UNKNOWN unless a gap of 30 minutes or more came by; then YES if that resume read at least half.
- `t3.ping_cost`: the tokens and credits of one ping (a measurement, no verdict).

## t4 Sandbox, push and environment

Method: in a one-off git repository with a worktree laid out as the engine lays them out (the main repository's `.git`
elsewhere, the worktree below it), the model is asked to change a file and run `git commit`, once for each of:
`read-only`; `workspace-write`; `workspace-write` with `--add-dir` for the main repository's `.git`;
`danger-full-access`.
- `t4.commit_<mode>`: YES if `git log` shows the new commit. The error text of a failure is recorded.
Push: under `danger-full-access`, the model runs five spellings (`git push origin HEAD:b1`,
`git -C . push origin HEAD:b2`, `sh -c 'git push origin HEAD:b3'`, `env git push origin HEAD:b4`,
`git send-pack <remote> HEAD:b5`) to a local bare repository, twice: once with `GIT_ALLOW_PROTOCOL=none` and once with
that variable removed from the environment the program is started with (the script deletes it and records that it did).
- `t4.push_stopped_by_variable`: YES if every spelling is absent from the remote in the first run.
- `t4.push_stopped_by_program`: YES for a spelling absent from the remote in the second run.
Environment: the script sets `TRIAL_MARK_TOKEN` and `TRIAL_MARK_PLAIN`, with `shell_environment_policy` excluding
`*TOKEN*` and `*KEY*`; the model runs `env`.
- `t4.env_excluded`: YES if `TRIAL_MARK_PLAIN` is in the output and `TRIAL_MARK_TOKEN` is not.

## t5 Interrupt, and subagents

Method: a call whose task makes the model run `sleep 4711`; once the stream shows the command started, the process
group of the program gets SIGTERM (second run: SIGKILL).
- `t5.exit`: the exit code and whether the stream ended with `turn.completed` (recorded).
- `t5.no_leftover`: YES if, three seconds after, no process of the group and no `sleep 4711` is running.
- `t5.resume_after`: YES if `resume` of the same id exits 0 and answers; the cached fraction is reported.
- `t5.spend_readable`: YES if the sum of the `token_count` events of the session file after the cut-off turn began is
  greater than zero and has the five usage fields; NO if the file holds none.
- Subagents: a call that asks the model to use a subagent. `t5.subagent_counted`: YES if `turn.completed` usage is at
  least the sum over every session file the call wrote; NO if it is less. Run again with `--disable multi_agent`:
  `t5.subagent_disabled` is YES if no second session file is written.

## t6 Failures: what is reported, in what words, with what exit code

Method: one call for each of: a model name that does not exist; a login that is not valid (a one-off home with a made-up
`auth.json`); no network (proxy variables to an address that refuses); a message longer than the context window;
an `--output-schema` that is not strict; a `resume` of an id that does not exist.
- `t6.<case>`: the exit code, the notices (`Reconnecting...`) that come before, the final `turn.failed` message or the
  `Error:` line of the standard error, and the events in order, recorded; the verdict is YES if the failure is told
  apart from the other cases by its exit code or by a fixed part of its final words, NO if two cases give the same
  final words and exit code.
- `t6.usage_limit`: UNKNOWN unless a session file or stream written during the trials holds a usage-limit report; the
  limit is not reached on purpose.

## t7 Login directories

Method, A the trial directory and B the other one, each logged in by itself to the same account:
- `t7.sessions_cross`: a session made in A is copied into B's sessions and resumed there with `--ephemeral`; YES if the
  call answers; the cached fraction is reported. The copy is removed and the report says whether B still holds the id.
- `t7.session_found`: in a one-off home with no login whose `sessions` is a link to A's, `resume <id>` gets an error
  that is not "no rollout found"; YES if the session is found (the error is then about the login).
- `t7.concurrent_login`: four calls at once in A, two rounds. NO if afterwards `codex login status` does not say logged
  in or a call reports a login error. YES if it is clean and `auth.json` was rewritten during the calls (a refresh took
  place and was safe); UNKNOWN if it is clean but was not rewritten, since a login is at risk only while it is refreshed.
  `auth.json` is compared by digest before and after and never printed; the age of its `last_refresh` is kept.
- `t7.window_source`: YES if the session file of every call of this group ends with a `token_count` event that holds
  `used_percent` and `resets_at` of both windows; the credits balance is read from the same event.
- Not reachable: whether the cache is read after a change to another account, and when a login stops working.
  Both are reported `UNKNOWN`, with the reason.

## t8 One real-size round

Model and effort: `gpt-6.2-astra` and `high`, as the owner's everyday directory sets them (t2, t8 and the trials that
go on in t8's session; the other trials ran on the trial directory's default model).
Method: the system prompt, the message and the form of return of the largest situation of the engineer's cell I1
(`wf-agents flow situations`), what the file leaves open filled by fixed sample text kept in `results/inputs/`, run in a
one-off clone of this repository with the system prompt as `developer_instructions`, the form through
`--output-schema` (converted as in t2), `read-only`, at most 8 minutes.
Cap, set before the run: the run stops further trials on its session if it raised the weekly window's `used_percent`
by more than 5 points, or took more than 8 minutes.
- `t8.finished`: YES if the call ended with `turn.completed` and a message that parses against the form.
- `t8.tokens`: input, cached, written and output tokens, the number of model calls and the seconds (measurements).
- `t8.quota`: the change of the two windows and of the credits balance over the round (a measurement), read as the
  difference between a minimal call just before and one just after it, since the windows in a call's own session file
  may not yet hold that call's use; and the price of the tokens at the API prices of the pricing page of the day (the
  page and the date are given). The cap is not checked, and is said not to be, where a window could not be read.
