# What the carrier's loop over a round's stream takes, before and after the agents' program interface

## Question

Does the change that reached the agents' program through one interface (#529) make the carrier's loop over a round's
stream take longer, by enough to matter? Since that change, `Stream::cost()` and `Stream::unpriced()`
(`crates/carry/src/cli.rs`) ask the program's reader for the calls and the results each time they are called:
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
