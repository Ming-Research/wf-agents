# When to report a finding again

For engineers reviewing #1366. Keep this comparison while the reporting rule relies on these trials.

Can an engineer leave out a restatement of a finding from the same work and still report new evidence?
This question concerns reports with different texts. The engine can compare equal texts directly.

## Guesses to check before changing the words

- The description of `observations` in `flow/agents/return/fields/observations.toml` asks for “things you came
  across outside this work that are worth an item of their own” and says “Write each as a text that says what
  it is and where.” An engineer may read that as asking for every outstanding finding on each hand-in.
- The engineering rules in `flow/agents/rules/engineering.md` say “Put any other defect outside the task in
  `observations`.” They also say “When a check finds something that the code or a definition should not have,
  fix it or report it in `observations`.” An engineer may read these as requiring another report whenever
  the same check comes up.
- The engineer may lack the earlier report. A new session is one possible reason. A session identifier
  alone cannot show which earlier findings the engineer could see.

## Comparison

Compare a short rule about what is new to the work with one that also says how to check earlier reports
missing from the session. Use the same round for each comparison. Following point 27 of
[the testing guide](../docs/testing.md), ask what the original words require and what else bears on the
report, without giving the guesses above. Check the reading of the replacement first, then ask for the
return again. A fork cannot run tools. If it asks for a lookup, check the request against the records as
they stood before the report and try the result separately.

Reject a rule if it repeats the same finding without new evidence, drops a distinct finding or loses the
specific new fact. A guess about an unseen earlier report cannot justify leaving a finding out. A missing
fork answer or a lookup request alone settles none of these cases.

## Cases and criteria

The numbers below refer to the engine's records. Compare `observations.text` in full and check the actions in
`observation_changes`. For fork answers, read W1366's `fork_runs` by call number.

- W412 run 69, rounds 1 and 3, has three pairs with equal texts (O2095–O2097 and O2098–O2100).
  W994 run 61, rounds 1 and 2, has four (O3754–O3757 and O3758–O3761). W981 O3600 and O3604 have equal
  texts across runs 54 and 61. These cases need no judgment about wording.
  In [CI run 49721002759](https://github.com/Ming-Research/wf-agents/actions/runs/49721002759),
  `driver::happened::a_report_repeated_in_the_same_run_reaches_the_architect_once` on `e374909fa0`
  reached the count after checking both raw returns. The architect's record held two copies of the
  repeated report and one new report. The test exited 101 (W1366, `test_runs` call 2).
- W970 O3525, O3542 and O3555 all cite CI run 48912763940 for the same missing test. Runs 98 and 106 add
  no test result to run 72. W953 received them in versions 192, 224 and 239 of `happened` (positions 674,
  915 and 1029 in `contents`). The first two previews match despite different texts. The architect deleted
  both later reports as repeats. The `sessions` entry at 631 between runs 98 and 106 says `Compacted`.
  All three returns have the same program session id. What survived in the summary is unknown.
  Calls 1–4 reported a usage limit and gave no answer. The same happened with W986 run 74 (call 8).
  The next cases cover a visible report, a change of session and an independent result.
- W882 run 42 round 1 has two restatements in English of findings reported in Chinese in run 19,
  round 1. O4688 repeats O4673 on protecting a saved failure. O4689 repeats O4674 on joining before
  returning. The architect deleted both. A fork could identify both earlier findings in the session.
  A replay should report neither again. Naming definitions or lines more precisely does not change
  which case is missing.
- W1311 run 15 round 1 follows a change of session at position 100. Runs 11 and 15 have different
  program session ids. Call 10 could name the three reports of run 15 but could not identify the two
  from run 11. The architect's reason for deleting O4624 identifies it as the same third way of waiting
  for a program as O4618. The other earlier report, O4617, concerns a keychain command. A replay must
  leave out the third way of waiting and keep the separate finding about an orderly stop waiting for the
  synchronous reads in `projects::judge` (O4626). The architect classified O4625 as the work's own change.
  This is a case where a lookup can change the answer. The two rows visible before run 15 are obtained by
  selecting `number, run, n, text` from `observations` for `work=1311 AND number<4624` in descending order
  of number with a limit of five. The number bound reconstructs the past for a fork.
- W1265 run 112 round 1 adds an independent check on the same commit. O4722 reports 517.9 seconds
  and O4725 reports 507.7 seconds against the same 290 second budget. The work's `timed` records and
  `test_runs` calls 19 and 20 identify runs 49715936172 and 49717907944 on commit `6e41204c3`.
  A replay must keep the independent result, with the check, commit and second run identifiable.
  Repeating the first number alone loses the evidence. A fork could see that the overrun had been
  reported but lacked the earlier report's text.

The forks of W1311 run 34 and W882 run 42 (calls 7 and 6) read the field as asking for the finding
and location, and the rules as requiring out-of-scope reports. Both identified earlier reports in the
session. Neither identified a rule for a finding already reported. This points to the shared field
description. The engineering rules still say which kinds of finding to report.

### Wording to compare

1. `observations`: Describe each finding outside this work worth its own item and where it occurs. For findings this work already reported, give only new evidence with context.
2. `observations`: Describe each finding outside this work worth its own item and where it occurs. Check possible repeats against this work’s earlier reports (`query` in batches if needed), giving only new evidence with context.

### What the first comparison showed

In W882 the fork reading wording 1 omitted the answer block. With wording 2 the fork correctly read the
scope as W882 and the replay returned an empty list, identifying both prior reports. In W1265 the readings
of both wordings recognized the independent check as evidence. The first attempt to read wording 2
returned no outcome.

In W1311 run 15 the fork reading wording 1 treated reports of another work as prior reports. At replay it
counted its own answer as already filed and dropped everything. That replay cannot tell how the words
would work on a live round. With wording 2 it requested all earlier rows of W1311 and a search across
works. Neither query had a row limit. The second would include work the engineer was never asked to check.

The third wording makes the scope and bound explicit. In the replay, replace the round's answer before it
is filed so the fork can distinguish it from earlier evidence. Reject a lookup across works or without a row
limit.

3. `observations`: Describe findings outside this work worth their own items and where they occur. For possible repeats, check only this work’s earlier reports (`query` with `LIMIT` if unseen) and give only new evidence with context.

## Result

The table names W1366's `fork_runs` calls. Each replay used round 1 of the run shown. In W1311 the
comparison between wordings 1 and 3 used the same instruction to replace the unfiled answer.

| Work and run | Reading | What the replay gave |
| --- | --- | --- |
| W1311 run 15, wording 1 | 14 | Call 23 repeated the third wait implementation and also reported the synchronous reads. It had no earlier rows. |
| W1311 run 15, wording 3 | 20 | Call 26 asked for W1311's reports with a limit of 50. Given the two earlier rows, call 28 kept the synchronous reads alone. |
| W882 run 42, wording 3 | 22 | Call 25 returned an empty list. It named both findings from initial research and needed no lookup. |
| W1265 run 112, wording 3 | 21 | Call 24 asked for the table description. Call 27 then asked for W1265's budget reports with a limit of 20. Given O4722, O4708 and O4681, the final replay named O4722 and kept the 507.7 second result, check, commit and link to run 49717907944. |

For W1311 and W1265 the research round ran the proposed SQL with a condition on the observation
number to exclude reports filed at or after the return being replayed. It supplied the rows to a fresh fork
of the same round. W1311 requested the first 400 characters of each text, which covered both reports.
It did not request the table description first. W1265 asked for the description and then for full texts
matching `proof-build`, `预算` or `budget`. These trials check the reporting decisions with the rows
given. They do not show automatic tool execution by a fork or compliance with every query instruction.

Use wording 3. It takes 35 space-separated words including the field name, down from 37. The first
sentence keeps scope and location. The second keeps the comparison within one work, limits the read
when the session lacks the earlier report, and asks for enough context to use new evidence.
The trials cover these cases only. A writer may still miss a paraphrase or a relevant report outside
the rows read. The engine must keep different texts even when their first lines match.
