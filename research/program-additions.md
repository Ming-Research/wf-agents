# What the agents' programs add to a session by themselves

For #1787, and for whoever checks a new version of either program against `principle agents-get-only-what-the-flow-gives`.
Measured on 2026-12-22 with Claude Code 2.1.355 (macOS) and codex-cli 0.177.3 (Linux), the versions installed then.
"As today" means the arguments and variables the engine gave on that day, before #1787 changed them.

A script ran a program with a round's arguments against a stand-in on the same machine and searched each request for
markers. Every account, skill, plugin, connector and hook was made up. A way was rejected where a marker it should keep
out was in a request, where a hook of the engine's stopped running, or where a later start's first request did not begin
with all that the request before it held. The script is not kept here: it took its Codex arguments from the fixture lists
in `crates/codex/tests/fixtures/args/`, which #1787 changes. The runs' commits hold it as `research/program-additions.py`,
with those lists as they were and its workflow, `.github/workflows/program-additions.yml`. The last,
[691ea4c1ad](https://github.com/Ming-Research/wf-agents/tree/691ea4c1ad), holds every case; to try a new version, change
the version in that workflow. The runs:
[61e0c57cc4](https://github.com/Ming-Research/wf-agents/actions/runs/51232188271),
[2277766bd4](https://github.com/Ming-Research/wf-agents/actions/runs/51232836793) and
[691ea4c1ad](https://github.com/Ming-Research/wf-agents/actions/runs/51233632704).

## Claude

Each case began a session, with a subagent, went on in it, and went on again with a compaction.

| given | owner's address | git status | attribution lines |
|---|---|---|---|
| as today | in every request of the session, not in the subagent's | in all | in all |
| `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS=1` | there | gone | gone |
| setting `attribution` with empty texts | there | there | gone |
| `CLAUDE_CODE_DISABLE_ATTACHMENTS=1` | there | there | there |
| `CLAUDE_CODE_USER_EMAIL` alone, empty or a placeholder | there | there | there |
| the three account variables, with the identifiers the account file holds | there | there | there |
| the three account variables, with made-up identifiers | gone | there | there |
| `oauthAccount.emailAddress` empty in `.claude.json`, or no `oauthAccount` | gone | there | there |
| git instructions off and the address empty in the file | gone | gone | gone |

- With made-up identifiers, the made-up account id is what each request's `metadata` tells the service. Where the file
  holds no account, the program writes the made-up one there, and its address is then in the requests.
- The address left empty stayed empty over three starts. The sign-in was made up, so whether a real one has the program
  fill it again was not shown.
- In a session begun as today and gone on in with the last row's settings, what was added at its start stays in its
  history until it is compacted; the request after the compaction held none of it.
- In every case each later start began with all that the request before it held.

Since #1787 the engine gives every start `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS=1`, and, as the engine starts, it
empties the address in the program's `.claude.json`.

In the installation's transcripts, compared by digest only, the sessions looked at of eleven works from W12 to W1700 all
hold the same address, though the works ran under three accounts. So the program does not take the address anew for each
token (inferred).

## Codex

| given | skill list | connectors | plugin's skills and hooks | `hooks.json` of the program's directory | engine's hooks |
|---|---|---|---|---|---|
| as today, API key | there | none | run | runs | run |
| as today, login | there | there | run | runs | run |
| `skills.include_instructions=false` | gone | - | hooks run | runs | run |
| `skills.bundled.enabled=false` | only the bundled ones gone | - | run | runs | run |
| `features.plugins=false` | plugin's gone | there | gone | runs | run |
| `features.apps=false` | there | gone | run | runs | run |
| these four together, login | gone | gone | gone | runs | run |
| `features.hooks=false` | there | - | hooks gone | does not run | do not run |
| no `--dangerously-bypass-hook-trust` | there | - | hooks gone | does not run | do not run |
| `hooks.state` naming each hook of the file `enabled=false` | there | - | run | does not run | run |

- The connectors are the ChatGPT account's own (mail, calendar, contacts, files). The installation's own sessions under
  the login list them, `mcp__codex_apps__gmail` among them, beside a list of 22 skills.
- The worktree's `.codex/hooks.json` ran in no case.
- A message that holds `$<name>` of a skill still brings that skill's text in, with the list and the bundled skills off,
  from the worktree, the home, the program's directory, or a plugin while plugins are on.
- `OPENAI_BASE_URL` is not read: the program asked the stand-in nothing. `-c openai_base_url=...` before the command is
  taken, by `exec` and by `app-server`.
- In every case that went on in its session, the later start began with all that the request before it held.

Since #1787 the engine gives every start the four settings of the row "these four together", and, where the settings
keep `OPENAI_BASE_URL` for the programs, `-c openai_base_url=...`.
