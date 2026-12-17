# What a Codex call tells the engine about account usage

For the maintainers of the Codex adapter, while it relies on these events. This checks #1387 against the
[login trials](report.md) of 2026-11-29 and the source of Codex 0.172.0. The source shows the order in which
Codex produces events. Only the trials show what reached a real login.

## Calls in a new session and on resume

Each row compares the hook's `token_usage.total_tokens` with the session's `token_counts_all[].last.total_tokens`
in order. The last column gives the final five-hour and weekly percentages the trial saved.

| Run | Calls in this run | Counts in the session file | Last windows |
| --- | --- | --- | --- |
| [New](results/t9/n1.json), [hook](results/t9/hooks/n1/calls.jsonl) | 19202, 19280, 19387, 19499 | 19202, 19280, 19387, 19499 | 77%, 12% |
| [Same thread resumed](results/t9/r1.json), [hook](results/t9/hooks/r1/calls.jsonl) | 19705, 19770, 23771, 24099 | All four from New, then 19705, 19770, 23771, 24099 | 78%, 12% |
| [Before resume](results/t9/a_with-first-at-45000.json), [hook](results/t9/hooks/a_with-first-at-45000/calls.jsonl) | 17703 | 17703 | 78%, 12% |
| [Resume](results/t9/a_with-at-45000.json), [hook](results/t9/hooks/a_with-at-45000/calls.jsonl) | 31746, 32135 | 17703, 31746, 32135 | 79%, 12% |
| [Resume with compaction](results/t9/a_with.json), [hook](results/t9/hooks/a_with/calls.jsonl) | 31736, 32611, 45854 | 17703, 31736, 36621, 45854 | 81%, 13% |
| [With a subagent](results/t9/d.json), [hook](results/t9/hooks/d/calls.jsonl) | 17776, 17817, 17325, 17389, 17893 | 17776, 17817, 17893 | 84%, 13% |

New and Same thread resumed have the same session ID, thread ID and file path. Their turn IDs and all
eight response IDs differ. All eight hooks name their response and file. None contains `rate_limits`.
The two calls missing from the last row's file have their own thread and file. The compaction call has a
different last count. Neither position nor token total identifies a call. In the new session the first three
count timestamps precede the next response's usage record. On resume the first new count also precedes the
next response's usage record. These are writer timestamps. The [trial reader](common.py) kept windows only
from the final count and took its evidence from the session file. The archive cannot date the first time a
reader saw each complete line against the next request, or show the app-server notifications on the wire.
The [subscription trials](report.md#the-subscription-windows) also saw the change in usage lag a call.

## Two views of the same event

1. The [request hook](https://learn.chatgpt.com/docs/hooks#premodelrequest-and-postmodelrequest) can name the
   response and the file. A synchronous hook runs [before Codex releases the completed response][delivery].
   [The turn][turn] then records that response's token usage, drains outstanding tools and emits a token count.
   Reading the file in this hook cannot get that call's subsequent count. Waiting inside the hook holds up its
   production.
2. [The usage record][record] has a response ID. [The count][count] holds the token information and optional
   quota snapshot without that ID. The [writer][queue] queues work and [timestamps each line][writer] before
   writing and flushing it. A bounded reader can skip a partial first line, retain a partial last line up to
   a cap and require a known response ID from this try in the correct thread and turn. It must report a gap
   if it loses that marker. Even a perfect match cannot establish when the service supplied the windows.
3. [The app-server handler][handler] sends the token information with thread and turn IDs and the quota in a
   separate [account notification](https://learn.chatgpt.com/docs/app-server#6-rate-limits-chatgpt).
   For each of the same counts above, only a present quota produces that notification. [Local exec][exec]
   uses an embedded server, then [filters the notifications][filter] before making JSON events. The account
   notification does not pass. [Remote exec][remote] refuses the local model, configuration and output schema
   options and lacks the fork command. A client running the turn itself would need to carry those duties.

## What a repeated reading means

Consider a successful call that reports windows A and a second successful call on the same thread. In one case
the second reports A again. In the other it supplies no quota update. Codex handles [a quota update and a
completed response separately][transport]. [Completion requests a count][turn] in either case. To make it,
[the session][emit] takes [the latest windows it has][state]. With no intervening update both cases can give
the same A in both the file and the notification. This is a source counterexample, not a claim that the
production incident followed that sequence.

Neither view proves the service supplied a new quota on every call. Dating every repeated A as a fresh
service reading could also replace a newer reading from another concurrent round on the account. A test for
either view must include that case, an older turn already in the file, a split line and a last call with no
following call. A read time should describe exactly what the engine read.

## Check against the operator's version

The operator used Codex CLI 0.177.3 in #1452. That run found an extra home instruction in the standalone
server's effective configuration. It did not send it to a model. The [server][loader] and [exec][options]
load different settings. The isolated repeat in #1455 stopped before testing hooks. Neither trial observed
live quota delivery.

In 0.177.3 [response delivery][new-delivery] still runs synchronous hooks before handing off the response.
[The turn][new-turn] still asks for a count at completion even without a quota event. [The count][new-count]
uses [the last snapshot][new-state]. [The server][new-handler] sends it separately and [exec][new-filter]
still filters it out. [Remote exec][new-remote] now accepts model and effort but still excludes the output
schema. The [documented telemetry](https://learn.chatgpt.com/docs/config-file/config-advanced) lists kinds,
status and token counts for stream events. It specifies no quota windows for them.

## What this leaves open

The archive cannot show when a reader first saw each complete count, or the app-server's notifications on the wire.
So it does not settle whether the session file could update an account during a turn. #1387 did not try further.
The engine reads a login's usage by the app-server's own request (`account/rateLimits/read`) instead. A read becomes
due after each call under the account, and is made at most once in five minutes for it. That needs neither the
private file format nor a trial under a login. A later change that reads the session file needs that live check
first. Run it under an isolated home with a test login, and cover the cases above: a repeated snapshot, a missing
quota, an older turn in the file, a split line and a last call with no call after it.

[delivery]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/client/response_delivery.rs#L73-L110
[turn]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/session/turn.rs#L3654-L3948
[record]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/protocol/src/protocol.rs#L2622-L2631
[count]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/protocol/src/protocol.rs#L2700-L2720
[queue]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/rollout/src/recorder.rs#L1104-L1116
[writer]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/rollout/src/recorder.rs#L2114-L2133
[handler]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/app-server/src/bespoke_event_handling.rs#L1666-L1692
[exec]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/exec/src/lib.rs#L1116-L1147
[filter]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/exec/src/lib.rs#L1904-L1965
[remote]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/exec/src/remote.rs#L8-L47
[transport]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/codex-api/src/endpoint/responses_websocket.rs#L1022-L1036
[emit]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/session/mod.rs#L6043-L6079
[state]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/state/session.rs#L410-L421
[loader]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/cli/src/main.rs#L1395-L1404
[options]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/exec/src/lib.rs#L425-L435
[new-delivery]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/core/src/client/response_delivery.rs#L82-L128
[new-turn]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/core/src/session/turn.rs#L3909-L4210
[new-count]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/core/src/session/mod.rs#L6440-L6446
[new-state]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/core/src/state/session.rs#L417-L427
[new-handler]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/app-server/src/bespoke_event_handling.rs#L1632-L1658
[new-filter]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/exec/src/lib.rs#L2089-L2155
[new-remote]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/exec/src/remote.rs#L9-L34
