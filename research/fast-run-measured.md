# What a fast run costs

Measured on the owner's machine (32 threads of an i9-14900K), with nothing else running on it. Every time is of the
command alone, without the push and the checkout, and the CPU seconds are user and system together.

## Requests

Fifteen real requests of two works, run in order in a directory of the work's own, begun from a build of everything at
the commit of main the work came from. Before: the shell of `fast.yml` as one command, the lint beside the tests. After:
`ci/fast` on the same commits with this change put on them. One pass before, two after (the second with the times of the
parts in the log); the outcome of each test named is the one the records hold for the request.

| Request | Before, s | Before, CPU s | After, s | After, CPU s |
|---|---:|---:|---:|---:|
| 598-33 | 100.2 | 615 | 22.3, 22.6 | 142, 145 |
| 598-35 | 20.6 | 125 | 11.1, 11.0 | 68, 67 |
| 598-37 (the lint alone) | 17.0 | 31 | 2.8, 3.0 | 5, 5 |
| 598-39 | 55.7 | 427 | 17.9, 18.1 | 58, 57 |
| 598-41 | 31.5 | 460 | 11.4, 12.3 | 66, 66 |
| 532-40 | 96.6 | 615 | 10.9, 11.7 | 60, 64 |
| 532-42 | 38.4 | 200 | 22.8, 22.5 | 89, 83 |
| 532-44 | 18.4 | 89 | 14.7, 15.1 | 36, 36 |
| 532-46 | 36.3 | 300 | 21.0, 23.7 | 99, 98 |
| 532-48 | 19.2 | 114 | 10.8, 11.1 | 43, 43 |
| 532-50 | 41.6 | 75 | 13.1, 13.2 | 4, 4 |
| 532-52 (the lint alone) | 37.4 | 64 | 2.0, 2.4 | 3, 3 |
| 532-62 | 46.7 | 201 | 19.1, 20.2 | 106, 114 |
| 532-64 | 18.5 | 73 | 6.3, 6.3 | 28, 22 |
| 532-72 | 8.5 | 54 | 1.6, 2.0 | 2, 2 |
| 532-73 | 14.9 | 65 | 2.1, 2.6 | 8, 8 |

## The level of flow

Three commits that change flow, each built from its parent's build: the whole workspace's tests took 318, 154 and 173 CPU
seconds with flow at level 1 and 273, 143 and 143 at level 0, 28 less on average; the program of the tests `compile` took
14.8 to 16.5 s and 38 to 43 CPU seconds at level 1, 2.9 to 4.1 s and 4 to 5 at level 0. The suite, three times each: 897
to 909 CPU seconds at level 1, 941 to 949 at level 0; most of the difference is in five tests that search works of the
engineer's flow, three of them in the nightly group `situations`.

## The lint

Where `CI` is set, cargo compiles with no incremental work unless `CARGO_INCREMENTAL=1` says so, and the lint had neither.
Clippy on every target of the workspace after a change of one line, without and with it: carry 6.9 and 2.1 s; driver 8.2
to 9.4 and 3.6 to 4.2; work 9.4 and 4.4 to 4.7; flow 9.9 and 4.5 to 4.9; decide 10.7 and 5.3 (38 to 42 and 14 CPU
seconds). A crate that has a warning made an error by `-D warnings` keeps no incremental work either, so the next lint of
it starts over: carry's took 6.9 s and 3.3 s in the same place of request 532-64.

The lint riding on the tests' build (`RUSTC_WORKSPACE_WRAPPER=clippy-driver`): the workspace's crates from nothing took
393 and 396 CPU seconds without and 398 and 402 with it; a changed line of carry, 3.5 to 3.9 s and 2.8 CPU seconds without
and 4.4 to 5.0 s and 3.4 with. It finds what the separate run finds in the programs built, and nothing of the others, and
its crates are no other build's: cargo puts the wrapper in their keys, so all 18 packages were built again.
