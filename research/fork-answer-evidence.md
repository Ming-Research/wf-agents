# What a fork that reported an empty block actually ran

For the owner and engineers checking #1091. Keep this record until the tests cover the ways the tool lost the
reason and a call on the installed build has checked the new reply. The records below were read on 2026-12-12.

## Which calls

The conclusion of #1004 (W1004, entry 868) reports 97 calls and 12 with zero usage. Five rounds gave no judgment.
Those five account for **10** of the zero counts. The other two were repeats of W411, which already had a judgment.
The table uses the rounds and time range of that study, with the retry and control from #1091 shown separately.

For each target, match `fork_began` to the next `forked` of the same work, run and round. In these rows the end
immediately follows the beginning. The pairs below are their positions in the target work. The number `n` comes
from the beginning. The usage columns of `forked` cover the entire fork. All rows below have `unpriced = 0`.
Zero means zero fresh or written input, cached input, output and cost.

| Work | Run | Round | n and positions, in order | Recorded usage |
| --- | ---: | ---: | --- | --- |
| W567 | 41 | 1 | 1 (405–406), 2 (407–408), 3 (409–410) | First had 232973 input tokens including cache writes, 223 output and 233530 millionths of a dollar. Both repeats were zero. |
| W589 | 5 | 2 | 1 (779–780), 2 (781–782), 3 (783–784) | First had 183006 input tokens including cache writes, 62 output and 732640 millionths of a dollar. Both repeats were zero. |
| W888 | 14 | 1 | 1 (683–684), 2 (685–686) | Both zero. |
| W947 | 39 | 1 | 1 (775–776), 2 (777–778) | Both zero. |
| W962 | 3 | 1 | 1 (341–342), 2 (343–344) | Both zero. |
| W411 | 45 | 1 | 3 (681–682), 4 (683–684) | Both zero. |
| W962, retry | 3 | 1 | 3 (345–346) | Zero. |
| W449, control | 16 | 1 | 3 (1040–1041) | 843 output tokens and 903671 millionths of a dollar. |

The last two calls have their tool replies in W1091, `fork_runs` entries 117 and 248. A shorter question about the
same choice in W962 gave “The fork wrote nothing in `plan_owner`” and unknown first request or cache information.
W449 returned `DECIDE` and a reason in `plan_owner`. The tool delivered both. These are observations of the tool.
They establish neither the cause of any earlier failure nor the validity of the choice.

## What the study could tell from the words

Two forks of W1004 run 268 round 1 read proposed tool replies (W1091, `fork_runs` entries 309 and 322). They
also described the earlier replies for the five rounds as the same empty-block notice, naming `evidence` for
W567 and `plan_owner` for the others. This is a lead from the session. It cannot replace the original streams.

The first reading found two ambiguities. A block missing from the return form could sound like a block left out
of the reply. A reply without nonblank text could have omitted the block or left it blank. The second reading
distinguished a form that does not allow the block, a program that gave only text, a missing block, a blank one,
a value of another type, an opening message alone and a judgment in the requested block. Only the last gave a
choice. Both readings warned against attributing a missing answer to a limit just because the program mentioned
one. The limit in the question was an example. Neither trial ran a changed engine.

## What the reply proves

The last `moments` entry at or before each beginning identifies launch 30. Its `launches` row names build
`22f840caeabd1bdf1b3f5591e833bded709254a3`. The tool file has the same digest in W1004 from entry 251 and in
W1091 (`on_flow`, `flows.files`). The tries in `ran` for all these targets used Claude. The fork takes the program
of the session's last try. The paths below describe that build.

* The carrier asks to record a beginning **before** starting the program. A spend can also close an interrupted
  fork when the engine restarts. Neither row establishes that a process ran (`crates/service/src/lib.rs`,
  `recover_forks` and `fork_events`).
* The empty-block reply in the W962 retry requires a successful spawn, a process that ended, and at least as many
  results as input messages. The carrier checks all three before handing the reply to the tool
  (`crates/carry/src/process.rs`, `run_with`, and `crates/carry/src/agents.rs`, `forked`). An error exit can
  still reach that reply. The same implication holds for each original call that gave that reply.
* Claude receives an opening message and then the question (`crates/claude/src/lib.rs`, `fork`). Its reader
  starts afresh for the next message, including attempts at a structured return (`crates/claude/src/read.rs`,
  `next_message` and `returned`). The carrier sums both results' tokens (`crates/carry_base/src/cli.rs`,
  `spent_of_result`). Even paid output could belong entirely to the opening message. A zero sum cannot establish
  whether a request reached the model.
* If reading the return fails and the program supplied text, `forked` saves the text and drops the reason.
  The tool tests only the optional structured return (`crates/service/src/fork_tool.rs`, `result` and `written`).
  Thus a program error with text, a plain reply and a structured return missing the requested text can all give
  the same sentence. No one of these paths can be selected from that sentence and the spend.

## What remains unknown

W1004 has no `fork_runs` entries. The `study` flow uses the tool without that datum. The query interface gives the
numbers of results (`given`, `results`), while `db/schema.sql` hides their contents. Even the tool reply kept by
W1091 lacks the program's output. The following files are on the engine side. Their names follow from
`crates/carry/src/kept.rs` and `forked`. Their contents have **not** been observed here.

For each row, the first start uses `rounds/<work>/<run>-<round>.fork.<n>.stream.jsonl` and, where written, the
matching `.answer` in place of `.stream.jsonl`. A second start under another account takes the next file number
under the same beginning. Check the question in the matching `.message.md` when assigning starts.

For W962 start 3 and W567 and W589 start 1, the available records cannot say which message had a model call,
what error the program reported, or whether the question produced a structured return. The same limits apply to
the other empty-block replies. Their individual causes remain unknown.

## Check after installation

Use the first recheck of W962 run 3 round 1 on the installed change that asks about
`program-flow-in-the-transition` in `plan_owner`. Use the call from #997 if it meets those conditions. Otherwise
use the question from W1091's first fork (`fork_runs` entry 117). Keep the result with the work that asks it.

Check what that reply establishes about the question separately from any opening message. For a failure, look
for the stage and the reported reason, with any missing evidence called out. For a structured outcome without
usable text, check that the reply identifies what was missing or invalid. A usable answer checks only delivery
of the requested text. A retry can diagnose its own result only. The original streams are unnecessary for
checking whether the tool now preserves a reason the reader supplies.

## Instruction count for the live path

The existing account-limit retry test runs the carrier with both a failed attempt and a completed reply. Compare its
user-space instruction count on the same fixture before and after the change using `test-instructions`. The twin
of the base gives the noise of the comparison. A candidate reliably above the base by more than the declared 1%
resolution would reject the expectation that using one stream reading avoids a runtime regression on this path.
The measurement includes the test harness and its stand-in processes.

The fixture's first attempt reaches the usage limit before producing the question's result, and its retry completes.
On 0552f9b49 against 36c1cf1f0, six rounds on the NUC gave medians of 146.21889 million instructions for the change
and 146.071957 million for the base. The 95% interval of their ratios ran from +0.06% to +0.13%, within the 1%
criterion. The twin interval ran from −0.00% to +0.05%.
[Measurement results](https://github.com/Ming-Research/wf-agents/actions/runs/49029144479)
