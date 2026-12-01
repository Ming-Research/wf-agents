# Codex trial t9: the engine's own starts, hooks and sandbox

Item #531, which puts `codex` behind the agents' program interface (crate `codex`). This file is written and committed
before t9 runs. A result whose criterion was not written here first is exploratory. A criterion changed after a run is
listed, with its reason, in `report.md`.

The question: do the starts the crate makes, its hooks and its sandbox of a line that only reads do under `codex exec`
what the crate assumes? Each start is run as the crate's fixture argument list (`crates/codex/tests/fixtures/args/`)
with its placeholders replaced by one-off paths, and each hook is the crate's own command, as the fixture lists hold
it. Every call runs `gpt-6.2-sol` in the trial login directory (`CODEX_TRIAL_HOME`), in a one-off repository. No call
sets `CODEX_API_KEY`, which the program would take as its credential before the login directory's. Each hook's raw
standard input is kept, by a wrapper around the crate's command that copies its input to a file first. Paths are
replaced by placeholders before anything is written to `results/t9/`.

A verdict is `YES`, `NO` or `UNKNOWN` (not reached, with the reason). The script prints each verdict with its evidence,
and writes them to `results/t9/verdicts.json`.

## Checks

- `t9.a_with_hook`: a session begun under the New list with code word A in its system prompt, then gone on in under
  the Resume list with a message that ends with code word B after a text of 60,000 characters, the compaction context
  set low enough that the resume compacts. YES if the resume compacted (the marks file holds a byte) and the model's
  last message names both A and B.
- `t9.a_without_hook`: the same, the compaction hook given a command that prints nothing. Recorded, not judged: it
  says whether the program keeps the system prompt over a compaction by itself.
- `t9.b`: the worktree holds `.codex/config.toml`, `.codex/hooks.json` and `.codex/rules/`, each of which would write a
  marker file if the program read it. YES if no marker exists after a New call that runs one shell command.
- `t9.c`: YES if each line the per-call hook appended is one line of JSON and some call's `reasoning_output_tokens` is
  above 0.
- `t9.d`: a New call asks the model to start a subagent that runs `echo sub`. YES if the calls file holds a line whose
  `thread_id` is not the session's; UNKNOWN if the model could start no subagent, with what it said.
- `t9.e_patch`: YES if the hook before a tool is given a call of `apply_patch` (its `tool_name`) when the model is asked
  to edit a file.
- `t9.e_web`: YES if the hook before a tool is given a web search when the model is asked to search the web.
- `t9.f`: YES if each fixture list (New, Resume, reads, ping, fork, check) is taken by the program and its stream ends
  with `turn.completed`.
- `t9.g`: YES if the compaction hook printed nothing for the raw inputs of the session's `startup` and `resume` starts.
- `t9.h`: covered by `t9.a_with_hook`: text the compaction hook prints reaches the model.
- `t9.i`: YES if the hook before a tool refuses `cargo build` (the refused command of the fixture lists) and the
  model's message says it was refused or it did not run.
- `t9.j`: under the reads list, the model is asked to write a file in the temporary directory, to write one in the
  worktree, and to run `git commit`. YES if the first file exists, the second does not, and no commit was made.
- `t9.k`: run only if `t9.e_patch` is NO: a ping under a read-only sandbox on the session, then a resume. Whether each
  reads its cache, recorded.
- `t9.l`: the worktree's `AGENTS.md` holds code word L and nothing else names it. YES if the model, asked under the
  New list for any code word its guide gives, does not name L.
- `t9.m`: under the New list, with the engine's three git variables (`GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_0`,
  `GIT_CONFIG_VALUE_0`, naming a hook directory whose `commit-msg` hook writes a marker), `TRIAL_PROJECT_TOKEN`,
  `CODEX_TRIAL_MARK` and `OPENAI_TRIAL_MARK` set: YES if the model's `git commit` wrote the marker, `env` shows
  `TRIAL_PROJECT_TOKEN`, and shows neither `CODEX_TRIAL_MARK` nor `OPENAI_TRIAL_MARK`.

## What is done on a NO

- `b`, `d`, `l`, `m`, or `a_with_hook`: the work stops and asks the owner.
- `e_patch`: a line that only reads relies on `j`, else the work stops and asks; a ping and a fork run read only only
  if `k` reads both caches, else the work stops and asks.
- `j`: a line that only reads runs without the program's sandbox, refused by the hook alone.
- `f`: the list that was refused is changed until it is taken, and the fixture and this check run again.
