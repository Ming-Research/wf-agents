# What the carrier's loop over a round's stream takes, before and after the agents' program interface

## Question

Does the change that reached the agents' program through one interface (#529) make the carrier's loop over a round's
stream take longer, by enough to matter? Since that change, `Stream::cost()` and `Stream::unpriced()`
(`crates/carry_base/src/cli.rs`) ask the program's reader for the calls and the results each time they are called:
`Reader::calls()` builds a new list, copying each call's model name, and `Reader::results()` reads each result again.
On main they went over the stream's own lists. The round's loop (`each` in `crates/carry/src/agents.rs`) calls both on
every line that changes what the stream holds, and on main and after the change alike each such call prices every
call that no result has told the cost of, so the loop's work grows with the square of the calls on both.

## Comparison

The same loop runs on main's commit d6af233bd and on the work's commit, over the same stream. It calls `Stream::line`
for each line, and on each line it says changed it calls `unpriced()`, and then `cost()` where that is false, as the
round's loop does.

- The stream is made from the carrier's fixture `crates/carry/tests/fixtures/stream.jsonl`, a real stream of Claude
  Code's command line. Its first call, from the status line before it to its tool's result, is repeated N − 1 times,
  each copy with its own message and tool ids. Then come its second call and its result: N calls and one result.
- The model is given prices, as the work's earlier reports would give them, so that every call after the last result
  is priced on each changed line, as while a round runs.
- Each sample reads the whole stream with a new `Stream`, timed by the test itself. The test fails on purpose with the
  numbers, so that `run_tests` shows them. It runs on a scratch commit of each base that adds only the test, and is
  not kept in the repository.
- It runs in the project's fast CI, in its unoptimized test profile, the same for both commits. The engine runs an
  optimized build, which takes less.

The test, as the work's commit has it. Main's makes its stream with `Stream::default()`, since main's stream reads only
Claude Code's command line.

```rust
const STREAM: &str = include_str!("fixtures/stream.jsonl");

fn lines(calls: usize) -> Vec<String> {
    let all: Vec<&str> = STREAM.lines().collect();
    let starts: Vec<usize> = (0..all.len()).filter(|n| all[*n].contains("\"message_start\"")).collect();
    let (first, second) = (starts[0] - 1, starts[1] - 1);
    let mut out: Vec<String> = all[..first].iter().map(|l| l.to_string()).collect();
    for n in 0..calls - 1 {
        for line in &all[first..second] {
            let line = line.replace("msg_011Cgzr4nakbPgB7hCYJ8N5x", &format!("msg_{n:024}"));
            out.push(line.replace("toolu_01QgHSC1RdcVuJsFkeSw3KJT", &format!("toolu_{n:024}")));
        }
    }
    out.extend(all[second..].iter().map(|l| l.to_string()));
    out
}

fn read(lines: &[String]) -> (usize, Option<u64>) {
    let program: Arc<dyn program::Program> = Arc::new(claude::Claude);
    let mut stream = Stream::of(&program);
    let prices = driver::prices::Prices { input: 1.0, read: 0.1 };
    stream.learned.insert("claude-haiku-5-5".to_string(), prices);
    let (mut changed, mut usd) = (0, None);
    for line in lines {
        if stream.line(line.as_bytes()) {
            changed += 1;
            usd = (!stream.unpriced()).then(|| stream.cost().0);
        }
    }
    std::hint::black_box((changed, usd))
}
```

## Criterion, written before measuring

The change is kept as it is if, at N = 500 calls, the work's median time for the whole stream is at most 100 ms more
than main's. A round of 500 calls waits on the model 500 times, each for seconds, so 100 ms is under 0.01 % of it,
and the unoptimized build measured takes longer than the build the engine runs. If it is more, the reader gives the
calls and the results without copying them, or the stream keeps them, and the measurement is made again.

Both commits must give the same count of changed lines and the same cost, which shows that they read and price the
same stream.

The first run is the smallest useful one, N = 100 calls in 5 samples, to see the time and its spread before choosing
the scale.

## Results

Measured on 2026-11-26 in the project's fast CI, each commit in a run of its own. Every run read the same stream and
gave the same count of changed lines and the same cost, 2614 millionths of a dollar, which the stream's result tells.

| N calls | Lines | Changed | Commit | Samples, ms | Median, ms |
|---|---|---|---|---|---|
| 100 | 1,812 | 717 | main, d6af233bd | 11.75, 11.64, 11.66, 11.61, 11.64 | 11.64 |
| 100 | 1,812 | 717 | the work before the fix, 5626dee0b | 12.77, 17.34, 24.30, 19.74, 20.17 | 19.74 |
| 500 | 9,012 | 3,517 | main, d6af233bd | 160.50, 159.24, 185.89, 243.71, 231.85 | 185.89 |
| 500 | 9,012 | 3,517 | the work before the fix, 5626dee0b | 353.90, 294.15, 540.24, 426.76, 461.23 | 426.76 |
| 500 | 9,012 | 3,517 | the work with the fix, 5f34ddb3f | 283.66, 494.64, 349.89, 271.28, 265.12 | 283.66 |

The runs: 45939789723 and 45939791468 at N = 100; 45940267470, 45940272583 and 45940270958 at N = 500.

- Before the fix, the work's median was 240.87 ms more than main's at N = 500, past the criterion's 100 ms, so the
  criterion rejected it. The fix (5f34ddb3f) has `Reader::calls` and `Reader::results` give the reader's own lists,
  which Claude's reader keeps as each line comes, so that nothing is made again on each changed line.
- With the fix, the work's median is 97.77 ms more than main's, within the criterion, by 2 ms. The samples of one
  commit spread by as much as 246 ms, so this run does not tell whether the difference is above or below 100 ms on
  another day. It tells that the fix took away 143 ms of the 241.
- The fix's fastest sample is 1.66 times main's fastest. What is left is the per-call path through the interface:
  each call priced asks the program for the model's name as prices know it and for its price shape, where main read
  both from constants. No run measured that part alone.
- On both commits the loop's time grows with the square of the calls, since each changed line prices every call no
  result has told the cost of: from N = 100 to N = 500, main's median grew 16 times. That is main's own, which this
  change neither adds nor takes away.
