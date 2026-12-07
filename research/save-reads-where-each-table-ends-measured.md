# How long one save of a work took, reading the whole work and reading where each table ends, measured on 2026-12-07

For: whoever judges the decision a-save-writes-what-comes-after-where-the-store-ends, and whoever changes how the store
saves a work again.
Kept: until the save is changed again, git keeping it.
Written: 2026-12-07. Each time is one reading of the project's CI (`ci.yml` on the runner `14900k`), in its test
profile: the workspace's crates unoptimized, their dependencies, SQLite among them, at opt-level 3. Other runs share
the machine, so one reading of a test can differ by up to five times (research/test-times-measured.md): the ratio below
is far past that spread, a difference of a few tenths of a millisecond is not.

## What was timed

A work of one run that made N calls, each with its result, and beside each a version of a block written from outside:
five entries for each call, in two lists kept by place (`halted`, `written`), two maps kept by key (`halts`, `results`)
and the contents. The work is saved whole to a store on a file, as the engine's is; then seven times its next call is
added and the work saved, each save timed by the clock (`std::time::Instant`). The test fails on purpose to say what it
read, and was run on two commits made for the reading alone and not merged:

- the old save, which reads the whole stored work and compares it with the work in memory: commit `6782045d7`, the
  base of the change (`651ed8c91`) with the test added, CI run 47806762706;
- the new save, which reads where each table ends: commit `f606984fb`, the change as of `54c668b8a` with the test added,
  CI run 47806767711.

## What it read

Milliseconds for one save of the next call, the median of seven and the seven in the order taken:

| entries | old save, median | old save, samples | new save, median | new save, samples |
|---|---|---|---|---|
| 1,000 | 2.02 | 1.75, 4.35, 2.36, 2.13, 1.89, 1.83, 2.02 | 0.35 | 0.47, 0.36, 0.72, 0.35, 0.35, 0.31, 0.28 |
| 10,000 | 17.71 | 15.63, 17.71, 16.33, 18.84, 34.56, 49.83, 14.08 | 0.35 | 0.55, 0.41, 0.35, 0.34, 0.35, 0.35, 2.05 |

The old save grew about nine times from 1,000 entries to 10,000, as a read of the whole work does; the new one took
the same at both. At 10,000 entries the new save took about a fiftieth of the old one's time. The work an architect's
root keeps grows by entries of many more tables than these five, each of which the old save read whole at every step.

What the new save reads does not depend on these timings: the unit test
`saving_the_next_call_reads_as_much_of_a_work_of_ten_thousand_entries_as_of_one_of_ten` (crates/store/src/tests.rs)
counts the steps SQLite runs for a save's reads and finds the same count at 10 entries and at 10,000.

## The code that took it

The file `crates/store/tests/all/store/save_timing.rs`, named in `crates/store/tests/all/store/mod.rs` beside the other
modules, on both commits; it builds on the store tests' own helpers (`Db`, `first_work`):

```rust
//! Times one save of a work's next call, for a work of 1,000 entries and one of 10,000, and fails on purpose to say what
//! it read: the reading of research/save-reads-where-each-table-ends-measured.md. Not kept in the tests.

use std::time::Instant;

use super::*;

/// A work of one run that made this many calls, each with its result, and beside each a version of a block written
/// from outside: five entries for each call.
fn grown(calls: u64) -> Work {
    let mut work = Work::default();
    work.moments.push(Moment {
        from: Seq(1),
        at: Time(1),
        launch: None,
    });
    work.records.started.push(Started {
        run: RunId(1),
        cell: "write".into(),
        at: Seq(1),
        because: Vec::new(),
        basis: BTreeMap::new(),
    });
    for n in 0..calls {
        call(&mut work, n);
    }
    work
}

/// Adds the work's call numbered `n`, from nought, with its result, and a version of a block written beside it.
fn call(work: &mut Work, n: u64) {
    let (at, halt) = (2 + 2 * n, HaltId(n + 1));
    work.records.halted.push(Halted {
        halt,
        run: RunId(1),
        on: None,
        at: Seq(at),
    });
    let input = format!("the call {n}");
    let name = "search".to_string();
    work.halts.insert(halt, engine::Halt::Asked(Ask::Tool { name, input }));
    work.results.insert(halt, format!("the result of {n}"));
    work.records.written.push(Written {
        block: "request".into(),
        by: Outsider::Person,
        matters: true,
        value: None,
        empty: false,
        said_to: None,
        at: Seq(at + 1),
    });
    work.contents
        .insert(("request".into(), Seq(at + 1)), format!("the request, {n}"));
}

#[test]
fn a_save_of_the_next_call_is_timed() {
    let mut said = Vec::new();
    for calls in [200, 2_000] {
        let db = Db::new();
        let mut store = db.open();
        let number = first_work(&mut store);
        let mut work = grown(calls);
        store.save(number, &work).expect("the work is saved");
        let mut took = Vec::new();
        for n in 0..7 {
            call(&mut work, calls + n);
            let start = Instant::now();
            store.save(number, &work).expect("the next call is saved");
            took.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let mut sorted = took.clone();
        sorted.sort_by(f64::total_cmp);
        let samples: Vec<String> = took.iter().map(|ms| format!("{ms:.2}")).collect();
        said.push(format!(
            "{} entries: median {:.2} ms, samples {}",
            calls * 5,
            sorted[3],
            samples.join(", ")
        ));
    }
    panic!("save timing: {}", said.join("; "));
}
```
