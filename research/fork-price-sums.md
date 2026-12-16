# What a bounded sum changes in a fork's estimate

## Question and comparison

Can the fork use all eligible reports without reading old reports at a lookup, a new round or a session's first
try, and still give the old charge and the same answer about whether it knows the cost?

Use the same prefixes and calls for every calculation. The reference is the fit in `crates/driver/src/prices.rs`
at `cbf5396290`. Add rounds in (run, round) order, then successful pings in record order. Compare
adding in record order, adding separate totals and combining them, and keeping the sums of the token counts
divided by cost and their products, applying the program's multipliers only when reading. Also check the effect
of summing the individual floating point terms exactly before rounding the sums. Keep the fit's tests for a
known price, the two equations and the per-call rounding in `crates/carry_base/src/cost.rs` fixed.

Use eligible Claude round reports of the architect's work and a history with pings if the records allow it.
At each prefix price a fresh token and a call with a recorded mix of tokens. A token mix is a probe, not evidence
that a fork needed an estimate. Check the three reports in the rounding test, a later round before an earlier
ping in the reference order, a delayed association and a fit at the boundary of a known price. Compare adding
one report after the snapshot separately. Count changed charges, the largest absolute difference in millionths
of a dollar where both prices exist, and changes in either direction between known and unknown.

One difference rules out promising the old result. Discard a rule if the same records at the same cutoff can
give different answers after a restart, if it drops eligible reports or if one update must revisit an unbounded
part of a work. These are checks of the calculation and record access, not a timing study.

## What must be kept

A round can finish after a ping but belong before it in the reference order. A round of a lower-numbered run
can also arrive after one of a higher-numbered run. The reference adds each term to the previous rounded
sum. A suffix therefore acts on an incoming value. Its sum from zero does not describe that action. Splitting
the sequence into blocks has the same problem at each join. Caching intermediate sums leaves a suffix of
arbitrary length to redo after an insertion near the front. This rules out those ways of keeping the old
answer. It is not a proof about all possible representations of a floating point function.

The driver can have reports without a keep-warm policy. A ping can even lack a known program until the first
try of its session. The program supplies the multipliers when the fork is priced. For each eligible report,
divide fresh (uncached less written, clamped at zero), written, output and read tokens by the reported
millionths of a dollar. Call the results x, y, z and b. Keep their four sums and the ten distinct sums of
products, including squares. With W the price of a write and O the price of an output in fresh tokens,
the existing fit needs just these five quantities. Each product below denotes a sum of row products.

```
aa = xx + 2 W xy + 2 O xz + W W yy + 2 W O yz + O O zz
ab = xb + W yb + O zb
bb = bb
a  = x + W y + O z
b  = b
```

Apply the expressions left to right as written, with the existing determinant and price tests. A missing
output multiplier gives no fit. No program table has to be copied into the driver or guessed for a waiting
ping. Using only five sums needs the multipliers at each addition. The keep-warm table in
`crates/carry_base/src/settings.rs` covers only configured programs with a cache lifetime.

I also tried compensating each of the fourteen additions. For nonnegative terms s and t and their rounded
sum h, add `(max(s,t) - h) + min(s,t)` to a separate correction, then add the incoming correction when
combining two summaries. Use h as the new running sum. Read the sum plus correction once before expanding.
This keeps 28 doubles instead of 14 and still requires a specified order. It does not make addition associative.
Use record order with a session's pending subtotal added once at its first association. A rebuild has to make
the same join even when the first try is already in memory. Replaying all tries, then pings, then returns
would change both the grouping and which reports a fork saw.

## Arithmetic on recorded token counts, 2026-12-16

I read the following rows through the engine, keeping the works separate. Use the last `ran` and last
`measured` by record position independently per (work, run, round), with program Claude, `priced = 0`,
positive `spent.usd_micros`, `unpriced = 0` and a known written count. Number `returned` per run from one
in record order to join the round and place its spend. The round keys increased in each sample. The ping
rows have a positive cost, known written tokens and a clear unpriced flag. The query hides ping failures,
so the mixed series assumes these pings succeeded on the sampled model. The rounds alone need no such
assumption. No attribution or success rate is inferred from the mixed series.

| Work | Claude model | Round reports | Last return used | Ping positions in mixed series |
| --- | --- | ---: | ---: | --- |
| W721 | sonnet-5-5 | 6 | 80 | 87 through 97 |
| W953 | opus-5-5 | 832 | 11245 | 5793 |
| W1050 | opus-5-5 | 49 | 681 | 235, 568, 569, 698, 699, 700 |

At each nonempty prefix I compared the price of one fresh token and of the last row's tokens treated as
one call with all writes long. I used binary64 arithmetic, W = 2, O = 5 and rounded each positive charge
to the nearest integer, ties up. For the exact-sum comparison I scaled the individual binary64 terms by
2^192, added as integers, then rounded the totals back to binary64 and undid the scaling. This covers the
fractional bits of these terms. Products and the fit still round. The table counts prefixes where at least
one fitted rate differed from the reference before rounding a charge.

| Sum | Rounds alone | With pings |
| --- | ---: | ---: |
| Five terms in arrival order | 0 | 419 |
| Round and ping totals added at the end | 0 | 22 |
| Fourteen sums in arrival order | 874 | 890 |
| Exact sums of five terms | 862 | 877 |
| Exact sums of fourteen terms | 865 | 882 |
| Fourteen compensated sums in arrival order | 865 | 882 |

With rounds alone 884 of 887 prefixes had a fit. With pings 902 of 905 did. All methods left each first
prefix unknown. None changed a status or a rounded charge. The largest absolute difference on the two
probes was zero millionths. These examples give no bound on other calls.

Changing the cutoff alone mattered. Price the same two probes at each prefix before and after adding its last
report, starting with the second report of each work. With compensation, the second report made a fit possible
in each work. Of 881 other comparisons on rounds alone, 175 changed the mixed charge, and of 899 with pings,
182 changed it. The one-token probe never changed between two known prices. The largest difference in both
series was 50,994 millionths. W1050 at 218 added the eighth round report. A call with 24 fresh, 87,008 written,
1,275,472 read and 28,721 output tokens went from 1,525,674 to 1,576,668 millionths. The reference gave the
same two amounts. These probes do not reconstruct any fork's bill. Of the 50 W953 fork starts through
position 14230, 7 had a round return between the start and the next end for that run and round.
For example, two rounds ended at 3842 and 3854 inside the fork from 3838 to 3862. That says nothing
about whether the fork needed a price or the round supplied one.

## Boundary examples

Each triple is (fresh tokens, read tokens, millionths of a dollar), with no writes or output. The reference
uses A, B, C. For a later round B after a ping C, the updates see A, C, B. A pending join first sums C and
B in that order and joins them to A. Compare the rounded charge for one fresh token. The last two columns
use the fourteen sums. The compensated result also holds for the pending join on these inputs.

| A | B | C | Reference | Plain | Compensated |
| --- | --- | --- | ---: | ---: | ---: |
| 1000,0,2500 | 22,10,58 | 40,10,103 | 3 | 2 | 3 |
| 1000,0,2500 | 4,10,13 | 14,10,38 | 2 | 3 | 3 |
| 1000,0,2500 | 6,10,18 | 46,10,118 | 3 | 2 | 2 |
| 1,2,3 | 1,1,3 | 4,2,12 | 3 | unknown | unknown |
| 1,3,3 | 4,1,12 | 8,2,24 | unknown | unknown | 3 |
| 2176307,5077853,7254160 | 2176189,5077971,7254160 | 2176248,5077912,7254160 | 1 | unknown | unknown |
| 2868977,25819793,28688770 | 2868777,25819993,28688770 | 2868877,25819893,28688770 | unknown | 1 | 1 |

The first three have a mathematical input rate of 2.5. Even summing the terms exactly and then rounding
the totals gave 3, 3 and 2. The next two have a mathematical read rate of zero. Cancellation in the
numerator can give a small positive rate instead. The last two are close to the determinant cutoff.
These constructed cases show that a different sum can change the status in either direction even with
the same guard. Keeping a known part of a charge and explicitly marking a missing part remains essential.

## Reproduction and scope

[CI 49780723898](https://github.com/Ming-Research/wf-agents/actions/runs/49780723898) on `e3656a21ba`
failed the read bound. The reader visits both reports for each of 4 and then 64 pairs, counting each
visit. The original rounding test passed there and in
[CI 49734771377](https://github.com/Ming-Research/wf-agents/actions/runs/49734771377).

The arithmetic above used the query rows. A separate Rust comparison, `compare_fork_sums_on_both_sides_of_the_price_boundaries`
at `e62df6ee01`, passed in [CI 49785153007](https://github.com/Ming-Research/wf-agents/actions/runs/49785153007).
It checked the seven reference charges or unknowns against the existing fork reader, the compensated column
with both orders of update, and the two W1050 amounts. It did not run a fork or test recovery. The comparison
is kept in that commit so the test suite does not carry a second implementation of the proposed sum.

There are two independent choices. Compensation retains the first example and reduces the error of the
additions there without a large integer accumulator. None of the bounded sums tried reproduces the reference
in general. An estimate also needs a cutoff. The request precedes the wait for the line in
`crates/carry/src/agents.rs`. The first start has a position in `fork_began`, but the request has none there.
The start can be replayed from existing records. Reproducing the earlier request would need to record where
the work stood when asked. In either case, using the latest reports after a restart can change the estimate
even if no addition changes order.
