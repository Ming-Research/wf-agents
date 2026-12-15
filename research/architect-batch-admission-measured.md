# Admit rounds after an architect's batch commits

Does moving round admission to the end of the transaction increase the cost of an ordinary architect batch? Compare retired user-space instructions on the same measurement runner before and after the change. Use the existing service test that adds an item and reads it in the same return, and the driver test that resumes and pauses one work in a batch. The former covers the common path without an account or hold edit. The latter covers a batch that changes the work's scheduling state.

Revisit the admission path if either case consistently takes over 5% more instructions, or if the change introduces a walk of unrelated work histories. The focused account-limit test separately judges whether a slotless round starts only under a runnable account.

The [instruction measurement](https://github.com/Ming-Research/wf-agents/actions/runs/48988648251) compared candidate `9437e5670` with base `835441009` over six rounds on one NUC core.

| Case | Base median, million instructions | Candidate median, million instructions | 95% interval for the increase |
| --- | ---: | ---: | ---: |
| Add, then read from the same return | 121.971 | 123.181 | 0.99% to 1.00% |
| Resume, then pause in the same batch | 137.354 | 139.870 | 1.82% to 1.84% |

Both intervals sit below 5%. A second runner was active during the slice. Both twin intervals were within 0.01% of the base, so the instruction counts were consistent across the two baseline runs. The result applies to these two batches.

The session notice now checks for a pending architect request when the driver writes session data. Compare retired
instructions on the same runner for the existing context-limit test whose loading cell reads the datum. Repeat the
add and read case to include the tool's schema check. Revisit the path if either case consistently grows by more
than 5% or the notice reads through earlier sessions.

The [follow-up measurement](https://github.com/Ming-Research/wf-agents/actions/runs/49016677519) compared
`acfc4b7423` with `7da8b53a2` over six rounds on one NUC core.

| Case | Base median, million instructions | Candidate median, million instructions | 95% interval for the increase |
| --- | ---: | ---: | ---: |
| Start a new session at the context limit and run its loading cell | 117.472 | 117.884 | 0.35% to 0.36% |
| Add, then read from the same return | 122.000 | 123.234 | 1.01% to 1.02% |

Both increases were below 5%. Each twin interval was within 0.01% of its base. The result covers these two paths
on the measured commit.
