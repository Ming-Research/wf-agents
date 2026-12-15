# Missing waits in the time bar and System

Evidence for #594, for the engineer and reviewers checking the fix.

- The [work route tests](https://github.com/Ming-Research/wf-agents/actions/runs/48964301084) ran the engine on the
  trial flow. The work waiting for the owner after its last round returned a bar of 96 model cells. The work let on
  while another held its only slot reported the slot wait but returned an empty bar.
- The [time-reading tests](https://github.com/Ming-Research/wf-agents/actions/runs/48964476859) read a recorded 100 ms
  cell with a 20 ms round at its middle. The bar returned `.` for that cell, though it waited for a slot on both sides
  of the round. System's stop reader returned an empty list for six consecutive outside holds with distinct causes.
- The [browser probes](https://github.com/Ming-Research/wf-agents/actions/runs/48964753896) replayed the three bar values
  in the real TimeTrack in Chromium. It rendered one block labelled “A model ran”, no block, and a leading block
  labelled “Nothing ran”, respectively. A separate browser probe rendered the five current Waited causes; the same CI
  run checked those five causes on the System route. These probes rendered captured values and fixtures. The route
  tests exercised the server separately.

The installation already has recorded stretches for each outside cause. Examples from `kept_time` are W237 (usage
limit), W274 (offline), W455 (service unavailable), W377 (GitHub request limit), W380 (GitHub fault), and W532 (no CI
runner). The read looked at the recorded stretch labels; it did not infer causes for older records labelled `other`.

#580 removed the two time-bar decisions named by #594. Its parent still records why the bar starts at first release
and why expanding every live bar from every wait was rejected. `research/flow-versions/bar-cost.md` holds that earlier
comparison.

## Cost of reading work waits

For #594 and its reviewers. Keep these readings while the bar and System reuse the same wait readers.

Does extending the bar and retaining the wait at the System read time raise the cost of reading a live bar
or the System view? Count instructions on the same fixtures on main and on the change, using
`test-instructions` with the existing live seven-day bar and cached System route tests. Use the measurement's
unchanged twin to judge noise. An increase beyond the twin's spread and 10% on either fixture calls for measuring
the affected operation alone before accepting the cost. The System fixture includes both cached and full reads.

For account attribution, also compare the existing round catch-up test on main and on the change. It records named
accounts on histories of 10 and 1,000 rounds and adds one more round to each. Count instructions for the whole test and
use the same 10% threshold before measuring the added round alone. The test also counts the entries visited by that
round, which should remain three for both lengths.

For item reads, the cursor test counts newly worked-out summaries when two works are waiting. A clock-only
read may work out the selected work once and an unselected work zero times. A recorded change still reaches
the page on the same cursor. This counts how many summaries are rebuilt, independently of instruction cost.

The [six rounds on the NUC](https://github.com/Ming-Research/wf-agents/actions/runs/48985341415) compared
`d92948043` with `835441009`. The numbers count the whole test, including fixture setup.

| Fixture | Main (million instructions) | Change (million instructions) | Change, 95% interval | Twin, 95% interval |
|---|---:|---:|---:|---:|
| Live seven-day bar | 10.279509 | 10.286786 | +0.06% to +0.08% | −0.01% to +0.01% |
| Cached and full System reads | 189.819212 | 192.041685 | +1.16% to +1.18% | −0.01% to +0.04% |

The runner reported another job on the machine during the slice. Both instruction increases were below the
investigation's 10% threshold. Elapsed time was not used to judge this comparison.

After account attribution, [six rounds on the NUC](https://github.com/Ming-Research/wf-agents/actions/runs/49009945913)
compared `a83da6f45` with `7da8b53a2`.

| Fixture | Main (million instructions) | Change (million instructions) | Change, 95% interval | Twin, 95% interval |
|---|---:|---:|---:|---:|
| Live seven-day bar | 10.278399 | 10.315245 | +0.35% to +0.37% | −0.02% to +0.00% |
| Cached and full System reads | 189.850610 | 192.141094 | +1.19% to +1.22% | −0.03% to +0.02% |
| Round catch-up with named accounts | 96.827075 | 103.878446 | +7.28% to +7.28% | −0.00% to +0.00% |

All three were below the 10% threshold. The round catch-up count was three entries at both lengths.
The instruction count includes setup and the initial reading of the histories.

After the fixes to the account history (a limit ends when a round sent after the failure comes back under the
account, the account in use follows record order, and a pin is found through an index of pin changes),
[six rounds on the NUC](https://github.com/Ming-Research/wf-agents/actions/runs/49026536584) compared `60225564e`
with `77e8758ae`.

| Fixture | Main (million instructions) | Change (million instructions) | Change, 95% interval | Twin, 95% interval |
|---|---:|---:|---:|---:|
| Live seven-day bar | 10.275228 | 10.311894 | +0.35% to +0.36% | −0.00% to +0.01% |
| Cached and full System reads | 191.649637 | 193.973474 | +1.18% to +1.24% | −0.02% to +0.01% |
| Round catch-up with named accounts | 96.818348 | 108.654547 | +12.22% to +12.23% | −0.00% to +0.00% |

The round catch-up is above the 10% line. The test counts the entries the added round visits: three at both
lengths, and the test passes (`outage::tests::one_more_round_reads_as_many_entries_of_a_long_history_as_of_a_short_one`
in [CI run 49472220658](https://github.com/Ming-Research/wf-agents/actions/runs/49472220658)), so the added round
costs the same on a history of 10 rounds and of 1,000. The measure counts the whole test, which builds the history
and reads it once whole. The extra 11.84 million instructions over its 1,012 rounds is about 11.7 thousand for each
round read, paid once as the round is read and not again; this is arithmetic on the table, and the share of it in
the index of returns is not measured on its own. The installation's records held 43,496 rounds when this was written
(a read of the engine's `rounds` table), so reading every round once would add about 0.5 billion instructions in
this build of the test: under a second of one core even at a billion instructions a second. The cost is accepted
because the index of returns is what ends a limit only on proof of service (`outage::tests::an_account_limit_ends_when_a_later_round_returns_with_service`);
the cheaper index, which ended it at the next attempt's start, cut the stretch short, as the review found.
The instruction count includes setup and the initial reading of the histories.
