# The process listing test's occasional failure: `ps` prints a process the system is releasing in group 4294967295

The test `process::tests::a_listing_of_the_processes_that_cannot_be_made_is_why_and_not_a_group_with_none_left` failed
once in CI (run 48006368382, as the item says; its log was not readable here) with a process found in the group the
test takes for one with no process in it. Reproduced and explained on 2026-12-08 in the project's CI (the fast
workflow, run_tests on three trial commits of the work's branch, on main at df90f9ef9).

## Question

Why does `listing("ps", u32::MAX)` sometimes list a process, and is it the test's group or the code's listing?

## Comparison and what would reject the proposal

The proposal: `ps` of procps-ng prints the group of a process the system releases at the moment `ps` reads it as
4294967295 (the group -1, printed unsigned), which is the number the test takes for "no group". It was written before
the runs: the proposal is rejected if, under a heavy churn of short processes, the listing of group 4294967295 is empty
in every call, or if a line printed with group 4294967295 does not come from a process being released. The comparison:
the same listing and the same churn for group 4294967295 and for group 2147483647 (the largest process number the system
holds, which no process has and `ps` has no reason to print), and the raw `ps` lines with the parent and the session
added.

## How

Twelve threads each started `sleep 0.002` and waited for it, in a loop, so that processes were made and reaped as fast as
the threads could (the rate was not measured). Four callers in the same test ran the listing (or the raw `ps -A -o pid=,ppid=,pgid=,sid=`)
in a loop for six seconds: a test is stopped at 9 s here. The tests were run in copies at once, two requests at a time.
The machine: Ubuntu 26.04.1 LTS, kernel 7.0.0-44-generic, `ps from procps-ng 4.0.4`, 482 processes, `pid_max` 4194304
(run 48021320260). The harness, as run in the last of the three trial commits of the work's branch (6ee28a57e, 760af0fae, 7de73607a; the
first two ran the loops for 40 s, which a test is not given):

```rust
    fn research_churn(
        threads: usize,
    ) -> (
        std::sync::Arc<std::sync::atomic::AtomicBool>,
        Vec<std::thread::JoinHandle<()>>,
    ) {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handles = (0..threads)
            .map(|_| {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                        let _ = std::process::Command::new("sleep").arg("0.002").status();
                    }
                })
            })
            .collect();
        (stop, handles)
    }

    async fn research_calls(group: u32) -> (u32, Vec<String>) {
        let began = std::time::Instant::now();
        let mut calls = 0;
        let mut seen = Vec::new();
        while began.elapsed() < Duration::from_secs(6) {
            calls += 1;
            match listing("ps", group).await {
                Ok(members) if members.is_empty() => {}
                other => seen.push(format!("{other:?}")),
            }
        }
        (calls, seen)
    }

    async fn research_listing_under_churn(group: u32) {
        let (stop, churners) = research_churn(12);
        let began = std::time::Instant::now();
        let (a, b, c, d) = tokio::join!(
            research_calls(group),
            research_calls(group),
            research_calls(group),
            research_calls(group)
        );
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        for churner in churners {
            churner.join().unwrap();
        }
        let calls = a.0 + b.0 + c.0 + d.0;
        let seen: Vec<String> = [a, b, c, d].into_iter().flat_map(|(_, seen)| seen).collect();
        panic!(
            "RESULT group {group}: {calls} calls in {:?}: {} nonempty: {seen:?}",
            began.elapsed(),
            seen.len()
        );
    }

    fn research_raw_ps_under_churn() {
        let (stop, churners) = research_churn(12);
        let began = std::time::Instant::now();
        let (calls, anomalies): (u32, Vec<String>) = std::thread::scope(|scope| {
            let watchers: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        let (mut calls, mut found) = (0, Vec::new());
                        while began.elapsed() < Duration::from_secs(6) {
                            calls += 1;
                            let shown = std::process::Command::new("ps")
                                .args(["-A", "-o", "pid=,ppid=,pgid=,sid="])
                                .output()
                                .expect("ps runs");
                            for line in String::from_utf8_lossy(&shown.stdout).lines() {
                                let words: Vec<&str> = line.split_whitespace().collect();
                                if words.len() != 4 || words[2] == "4294967295" || words[2].parse::<u32>().is_err() {
                                    found.push(line.to_string());
                                }
                            }
                        }
                        (calls, found)
                    })
                })
                .collect();
            let mut all = (0, Vec::new());
            for watcher in watchers {
                let (calls, found) = watcher.join().unwrap();
                all.0 += calls;
                all.1.extend(found);
            }
            all
        });
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        for churner in churners {
            churner.join().unwrap();
        }
        panic!(
            "RESULT raw: {calls} calls in {:?}: {} anomalies: {anomalies:?}",
            began.elapsed(),
            anomalies.len()
        );
    }
```

Each copy of a test called `research_listing_under_churn(u32::MAX)`, `research_listing_under_churn(i32::MAX as u32)` or
`research_raw_ps_under_churn()`, and ended with a panic that said its counts, since a result of the tests is read only
as passed or failed with what a test says. A test written as a macro's output is not found by the fast workflow
(the run answered "no test in the run has this name" and ran none; the cause was not looked into), so each copy was
written out.

## Results

Listing of the group, calls of `listing("ps", group)` that listed a process:

| group | runs | calls | calls that listed a process |
|---|---|---|---|
| 4294967295 | 12 tests, 4 runs | 10,936 | 13 (9 of the 12 tests had at least one; 1.2 in 1,000 calls) |
| 2147483647 | 9 tests, 4 runs | 8,299 | 0 |

By run. Each is a run of the fast workflow that `run_tests` reported on the commit 7de73607a, which is the trial commit
that wrote the copies out by name; 760af0fae had them as a macro's output, and the runs of it ran none (their names were
not found). GitHub's API shows the four runs created between 08:39 and 08:42 UTC on 2026-12-08 with conclusion failure,
as each copy's panic makes it. Their head is main: a workflow run dispatched on main, not the tree tested, so the tested
tree is the engine's report.
Each test printed its counts in its failure text, which `run_tests` gave back; the counts below are those texts summed:

| run | 4294967295: calls, listed | 2147483647: calls, listed | raw `ps`: calls, odd lines |
|---|---|---|---|
| 48021687295 | 2,675, 3 | 879, 0 | 2,051, 2 |
| 48021693360 | 2,698, 3 | 1,769, 0 | 962, 1 |
| 48022074816 | 2,815, 4 | 2,821, 0 | none run |
| 48022070130 | 2,748, 3 | 2,830, 0 | none run |
| total | 10,936, 13 | 8,299, 0 | 3,013, 3 |

The environment (run 48021320260, on 6ee28a57e) is above. Two runs of the commit 760af0fae (48021581536, 48021585668)
ran none of the trial tests, which a macro had made; their names were not found.

At the rate of the first row, 0 in 8,299 calls has a chance of about 5 in 100,000, so the group is the difference. Each
listed process was one process (`Ok([1682871])`, `Ok([1956552])` and so on: numbers of the churn's short processes).

The raw lines whose group was 4294967295 or no number, in 3,013 calls of `ps -A -o pid=,ppid=,pgid=,sid=` (3
tests): three, all of one shape, pid, parent 0, group 4294967295, session -1:

```
1732712       0 4294967295   -1
1681676       0 4294967295   -1
1788610       0 4294967295   -1
```

No line in these calls had a missing field or a group that was no number. The exit status of `ps` was not read.

## Why `ps` says it (read, not run here)

- procps-ng `src/ps/output.c`: the group is printed as `snprintf(outbuf, COLWID, "%u", rSv(ID_PGRP, s_int, pp))`, a
  signed int printed as unsigned, at v4.0.4 and at the master of the day; the session as `"%d"`, at v4.0.4. Read through a fetch
  tool that summarises a page, not on the page itself. It agrees with the lines above: the group as 4294967295 and the
  session as -1 are the same -1.
- Linux `fs/proc/array.c`, `do_task_stat`, at v6.8, read through the same tool: `ppid` is started at 0, `pgid` and
  `sid` at -1, and all three are given their values inside the block that runs only where `lock_task_sighand` takes the
  task's signal handler. A task that is released between the moment `ps` has found it and the moment the kernel takes
  the handler would keep those starts: parent 0, group -1, session -1, as in the lines above. That is the reading that
  fits; no trace of the kernel was made, and the kernel of the runs (7.0.0) was not read.

## The fix

The test asks the live `ps` for the group 2147483647 (the largest process number the code's own calls accept) where it
asked for 4294967295. The second row of the table is that call under the same churn, so it is also the confirmation:
0 calls in 8,299 listed a process, against 13 in 10,936 for the old value. `ps` prints no group that is not a real one
except the -1 of a process being released, so no process can be listed in 2147483647.

Not done: moving the parsing of the listing into a function over text and testing it on the line `611997 4294967295`.
It would be more to keep, it would change code that is not a test, and it would not stop another test from asking the
live `ps` for that group. A retry of the assertion would hide the cause.

## What this settles and what it does not

- Settled: the test's "group with none in it" is the number `ps` prints for a process the system is releasing as `ps`
  reads it. Each call of the listing has about a 1 in 1,000 chance of it under this churn; the test makes one call, so a
  failure needs a process released in a window of microseconds while other tests start and end processes, and is rare;
  the item names one failure.
- The group asked of the code in use is always a real group, which no released process can be in: that process is
  already gone, so the listing leaving it out of every real group is right, and the code needs no change.
- Not settled: that run 48006368382 failed by this. Its log is not in the engine's store and was not readable here. The
  failure the item names (a process, pid 611997, in the group that should be empty) is what this gives; the line
  `left: Ok([611997])` in that log would confirm it.
- Not tried: other `ps` versions, other kernels, and macOS.
