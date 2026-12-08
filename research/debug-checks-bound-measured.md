# What the branch's debug-only code costs a full run, and what made it cheaper

For: whoever judges the debug checks against the owner's bound (all of them at most 10 s of the Rust tests' summed time
in a full run), the owner's question on the catch-up check, and the reviewers of this work.
Kept: while the debug-only code of `decide` and `work` stands as measured here; deleted when it changes, git keeping it.
Written: 2026-12-08. All runs are of the full workflow (`ci.yml`) on the 14900K runner, which builds the tests in the CI
profile, unoptimised and with debug assertions.

## How it was measured

A probe, `timing.rs`, is measurement only and never merged. It is put on a checkout by `apply.py`, which finds the 41
debug-only sites by their lines at a29c794d9, or by `apply_any.py`, which finds the same sites on a later commit by
their text. `off.py` turns the 26 checks the branch added off, for the commit D.

- **Each site timed is a phase.** The probe keeps its calls, its time with what is nested in it and its own time, the
  instructions its thread retired in user space with and without what is nested, and the allocations made while it is
  under way.
- **Instructions** are counted by `perf_event_open`, with one counter for each kind of core of the processor. A generic
  counter counts nothing while its thread runs on the other kind, and the first counts came out about half.
- **Allocations** are counted by an allocator the probe sets for every program that links `decide`.
- **One process in 64 measures by loops** what an empty phase costs (1,073 instructions) and what the depth read of
  `count_entries` costs (61 instructions, about 9 ns a call).
- **Each test's process prints the totals as it exits.** A program a test starts prints nothing, since the test may
  read its standard error.

**Timed:** the 13 check blocks, 13 of the 14 `debug_assert!`s, `Checked::copy_before`, and the copy of the copies kept
with an index as it is copied.

**Counted only:**
- the assertion in `driver/src/judged.rs`, which ran 0 times;
- the depth read in `count_entries`, priced by its loop: 41.1 M calls at the base;
- `uncounted`: 364k calls, all inside the checks, whose time holds them.

The rest of the debug-only plumbing is fields, a type, a lock and an export.

**Instructions over a whole process do not tell H from D.** In most tests that enter no site, H and D differ by more
than 1%. So instructions are counted per phase, on the phase's own thread. `sites3.py`, `p2.py`, `p3.py`, `cparts.py`
and `total.py` sum a run's results; the text files hold their output.

## The cost at the base (a29c794d9)

The probe of the sites alone, H: run 48140155742 (`total-48140155742.txt`, `sites-…-against-48139254016.txt`). The
debug-only code's own time is 20.66 s.

| Site | Own time | Instructions a call | Allocations |
|---|---|---|---|
| the catch-up check (`kept.rs`, `brought_up`) | 10.45 s | 400k | 5.05 M, 1,014 MB |
| the next-place check (`work`, `tick`) | 5.03 s | 36k | 57k |
| the latest-version check (`view.rs`) | 1.30 s | 166k | 1.23 M |
| what a run was told (`walk.rs`) and `copy_before` | 0.96 + 1.17 s | 52k + 82k | 0.33 + 1.14 M |
| the walk with a finish supposed (`walk.rs`) | 1.11 s | 698k | 0.73 M |
| the depth read | 0.37 s | 61 | none |
| the rest | about 0.3 s | | |

**H against D, by summed test time.**
- D summed 326.3 s and 327.9 s in two runs; H summed 353.9 s and 369.1 s in two, 26 to 43 s more.
- Tests that enter a site make 27 to 32 s of that, of which the sites' own time is 20.1 to 20.3 s. The rest of it holds
  the probe's own cost and what the checks cost the code around them; no run here splits the two.
- Tests that enter no site differ by −5.8 to +15.9 s between H and D, and by 19.6 s between two runs of H. That is
  noise of a single run, mostly in carry's GitHub stand-in tests (`split-*.txt`).

## Where the two costliest checks spend

Counts: run 48142101773 (`counts-48142101773.txt`). Parts: run 48144343097 (`parts-48144343097.txt`).

**The catch-up check: about 407k instructions a catch-up.**
- Building the index anew costs 183k and 67 allocations: the cells 57k, the runs 42k, the blocks 31k, the latest
  place 16k (an iterator chained over 24 lists), the halts 14k, `orderly` 11k.
- Comparing the two indexes costs 96k and 16 allocations. `PartialEq for Index` copied each cell that was not empty
  into a vector on both sides.
- The whole check of the records costs 99k. The places taken twice cost 58k, by a set of every place.
- The records held 16.6 entries at a catch-up, and 1.12 had been added. So the cost is the fixed cost of unoptimised
  code, not the records' length.
- **Repeats.**
  - By the records' content, 15,969 of the 56,307 catch-ups repeat one checked before in the same process.
  - By a key read in O(24), the kept index's number and the lengths reached, 2,849 do (5.1%). With the entries added in
    that key, which makes it exact, 1,296 do (2.3%).

**The next-place check: 40k instructions a call.**
- The records' latest place costs 22.7k: a vector for each of 24 lists and a set of places.
- The walk of the work's own lists costs 11.1k: one iterator chained 19 deep.
- Its own code costs 6.4k.
- The 19 lists held 1.9 entries a call.

## What the changes saved

Each change compares the same two things as before, and only the fixed costs were cut. Parts A and B are commits
e9e435111 to 69c5c70f5, merged as 5c5ec450b; part C is this record's own change. Runs:
- the sites alone on A and B's head: 48148042707 (`total-48148042707.txt`), summed 363.3 s;
- the parts on that head: 48146629272 (`parts-48146629272.txt`);
- the sites alone on C's head: 48148758503 (`total-48148758503.txt`), summed 341.9 s.

| Check | Base | After A and B | After C |
|---|---|---|---|
| the catch-up check | 400k, 10.45 s | 338k, 8.87 s | 339k, 9.27 s |
| the next-place check | 36k, 5.03 s | 3.7k, 0.82 s | 3.7k, 0.85 s |
| the latest-version check | 166k, 1.30 s | 162k, 1.23 s | 14k, 0.21 s, and 0.16 s of kept copies read |
| what a run was told, and `copy_before` | 0.96 + 1.17 s | 0.95 + 1.13 s | 0.96 + 1.39 s |
| the walk with a finish supposed | 698k, 1.11 s | 650k, 1.00 s | 650k, 0.99 s |
| all the debug-only code | 20.66 s | 14.59 s | 14.25 s |

Figures are instructions a call, then own time.

**The catch-up check fell 15%.** Its parts on A and B's head:
- the build: 203k with the probe's phases, against 211k;
- the comparison: 73k, against 96k, with no allocation;
- the whole check: 91k, against 121k. The places part fell from 58k to 40k, as sorting every place costs too in an
  unoptimised build.

**The latest-version check's kept copies.** Its check now reads the copy kept with the index for a place.
- It made 994 of the 9,371 copies made in the run. The other 8,377 are the told check's, as at the base, and the
  copies hold 19.5 entries on average.
- 9,484 of its 20,265 calls read a kept copy. The rest have no place, a place past the next, or records held from a
  place on.
- The most copies one index kept at once was 5,040. The probe does not say which check made them.

**What is left.** All the debug-only code costs 14.25 s on C's head, 4.25 s over the bound. The catch-up check is
9.27 s of it, and the rest 4.97 s.

## One catch-up in three

The owner chose to hold one catch-up in three of each records' catch-ups to the index built anew, and always the first
after the index is built anew. On that change's head, the probe ran with the catch-up check timed under its turns:
commit 549caf3b3, run 48151300434, `apply_d.py`, `total-48151300434.txt`.
- Of 56,365 catch-ups, 20,952 were held (37%). The share is above a third, as the first catch-up after each build anew
  is always held, and many records have few catch-ups.
- The check cost 3.35 s and 6.83 G instructions, with 1.45 M allocations.
- All the debug-only code costs 8.18 s, within the bound by 1.82 s. Of it, the catch-up check is 3.35 s and the rest
  4.83 s. The run summed 331.1 s.
