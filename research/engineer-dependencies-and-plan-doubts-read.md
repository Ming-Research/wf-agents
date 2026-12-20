# What the engineer saw of its dependencies and of the plan dialogue (item 1588)

Read on 2026-12-20 through `query` and forks of recorded rounds. Nothing here is a measurement of speed; the
numbers are counts of records.

## 1. The false question about a dependency (observation 2937, work 794)

- `item_changes` of item 794 holds `{"DependsOn":509}`, made by the architect at 1796686480289 (2026-12-07 23:34 UTC).
- `depends` of item 794 holds one row, `on_item = 495`. The table is the dependencies an item was added with; later
  changes are only in `item_changes` (`db/schema.sql`, the comments of `depends` and `item_changes`; `table_descriptions`
  gives the one line "An item depends on another as it is added").
- So a query of `depends` gives a work a list that lacks a dependency added later: the fault is seen in the records.
- No cell of the engineer's flow reads the block `dependencies` (`git grep dependencies -- flow/engineer` finds the
  flow's `data` list and the `requires` of S1 only). The block's text with every dependency ended names no item
  (`flow/data/dependencies.toml`, `ready`); items completed without changes are named only in its `completed` line.

## 2. The plan dialogue that would not end (observation 2702, work 751)

- Versions of `plan_doubts` 167 to 329: each was written with `writes.matters = 1`, run 26 to 32 alternated R1 and I1,
  each run naming only `plan_doubts` in `dealt_with`. From version 186 (I1) on, no version held a point against the
  plan; each said the doubts were closed.
- Fork of run 29 (I1, round 1), cost $0.2296: it knew the task's words "write `plan_doubts` again only where a doubt
  still stands", read the answer as owed, and wrote a closing version. It said ending with `plan_doubts` in
  `dealt_with` and nothing written was what the words called for.
- Fork of run 30 (R1, round 1), cost $0.2583: R1's words for `plan_doubts` are "answer in `plan_doubts`", so it wrote
  an answer that only restated the closure; it said naming `plan_doubts` in `dealt_with` and writing nothing would have
  covered it. The engine would have sent that return back: R1 and D1 are the makers of the dialogue (I1 watches the
  plan they write, they watch nothing I1 writes), a maker woken by a point of the other side owes a word, and a return
  that names the dialogue, writes none and changes no block the other side watches is sent back as `word_owed`
  (`crates/decide/src/run.rs`, the loop over `requires.dialogues`; `crates/flow/src/compile.rs`, `sides`). I1 is no
  maker and owes nothing, so the exchange can end only where I1 writes no closing version.
- The I1 sentence is in the task, outside the list "Why you are run" where each new datum is given with what to do for
  it (`flow/agents/message/message.toml`, part `new`); R1 and D1 have no such sentence and need none.

## 3. Rounds that only asked for calls (observation 2977, works 496 and 764)

Read from `started`, `finished`, `rounds`, `halted` and `returned`, every run of cell I1 of each work (a run ends at a
return that asks for calls; the next run is the round that is given their results).

- Work 496: I1 runs 22, 26, 28, 30, 32, 37, 44, 47, 49, 51, 53, 55, 58, 62, 65, 69, 71, 75 and 78 are 19 runs in a row
  with `dealt_with = []`, each of one round, each asking 1 to 6 calls (halts). Run 22 was started by the first
  versions of `plan_owner`, `plan_agent` and `acceptance`; each later run's cause is the same plan versions with the
  results of the calls of the run before it, so the row is the first pass of I1 over the plan, not a series of new
  wakings. `returned.calls_allowed` was 20 at run 22 and 18 from run 37 on. Run 82 then dealt with `i1_words`.
- Work 764: I1 runs 47, 49, 51, 53, 55, 57, 59, 63, 66, 70, 72, 74, 76, 78, 80, 84, 87, 91 and 93 are 19 in a row with
  `dealt_with = []` (1 to 3 calls each), started the same way; run 97 dealt with `i1_words`. The row repeats later:
  runs 98 to 184 (halts up to 15 in one run) and runs 276 to 325 dealt with nothing between their rare returns.
  The five runs 357 to 367 seen first are the tail, not the whole.
- So the report's 19 rounds are 19 runs of one round each, and the engine's limit of calls stopped each work at the
  19th (the owner's words `i1_words` followed). Neither the engine's restarts (the `pauses` rows of work 496 hold many
  batches paused by the engine as it started again, at places 39 to 110, before the first I1 run at place 264) nor a
  newer plan woke these runs: each run is the result of the one before it.
- What the calls were is not read here: the requests of a halt (`halts.what`) and the marks of which request was new
  to its row are hidden from agents, so a replay of the current rule on these records cannot be made by an agent. Two
  forks of rounds of these works (work 764 run 362, $1.4956; work 496 run 78, $0.6261) were stopped by the service's
  safety check and gave no answer.
- The counting changed after the report (2026-12-08): PR840 (2026-12-15) does not count a run that asks a request new
  to its cell's row, PR872 (2026-12-16) takes a return that deals with nothing and writes nothing new. Whether the
  rows above would be stopped now depends on whether their requests were new, which is not readable here.

## 4. The new words for the implementation's `plan_doubts`, tried on the recorded round

The forks are of work 751 run 29 (the implementation's round that wrote a closing version), given the task's end
"Say where and why in `plan_doubts`. The answer comes there too." and the line "Judge the writer's answer. Write
`plan_doubts` only for a doubt that still stands; otherwise name it in `dealt_with` and write nothing."

- The first ($0.0287) read the worktree as it stands now, found a real difference there (a manual file changed since
  the recorded round) and wrote a doubt about it, quoting the new line as its reason; it read the words as meant, and
  the round it was asked about was not the recorded one.
- The second ($0.0411), told to take the round as its session saw it and read no file, returned an outcome that
  omitted `plan_doubts`. It gave no reason, so that return alone does not tell whether it omitted the block because the
  words say so or because it gave no answer to the question.
- The third ($0.0270; 73% of its session read from the cache; the same round, given the same words, told to read no
  file and to say in the block `evidence` what it would return) answered: it would write none of `plan_doubts`; its
  `dealt_with` would name `plan_doubts`; and the sentence that decides it is "Write `plan_doubts` only for a doubt that
  still stands; otherwise name it in `dealt_with` and write nothing", which it read as taking precedence over "The
  answer comes there too." It was not stopped by the safety check. This is one fork of
  one recorded round, not a real exchange: whether the words end the exchange in real runs is seen once they are
  installed.

## 5. The research given the dependencies block, tried on the recorded round of work 794

The question is whether the new block gives the research what it lacked in work 794: run 21 (cell R1) put the question
`depends-on-509` to the owner, whether to add a dependency on item 509.

- What the records say of the time. `written` holds three versions of `dependencies` of work 794, by the outside: at 3
  the value `merged`, at 78 `waiting`, at 86 `merged`. Run 21 started at 118 and put its question at 126, so the block
  stood at `merged` as the run began. `item_changes` of item 794 holds the one change `{"DependsOn":509}`, at
  1796686480289 (ms); the merge of work 495 is at 1796684365731 and that of work 509 at 1796688001829 (`moments`). So
  both dependencies had merged when run 21 began, and under the new words the block would have said, in the item's
  order (the titles are the items'):
  "Every item this one depends on has ended.", then `#495 "在Lean里为关系语言建模": merged` and `#509
  "在Lean里证完关系语言的定理": merged`.
- The fork of run 21 ($1.8441; not stopped by the safety check; its first request read none of the session from the
  cache, which had expired), told to read no file and to take the round as it stood with that block also given, said
  in a block what it would do. It would read the block and make no query of `depends`, which is what gave it the one
  row 794 → 495 in the recorded round; it would withdraw `depends-on-509` and not put it to the owner, since the
  dependency is recorded and has merged; the deciding line is the one that names #509 as merged. It added that it would
  still check the merge's content on main, which has nothing to do with the dependencies.
- This is the answer of one fork to one recorded round, with the block supposed given; it does not show what R1 does on
  a real run with the block in its message. That the block reaches R1's message is held by
  `engineer::the_research_is_given_the_dependencies_block_with_each_dependency_and_how_it_stands`; whether R1 stops
  asking such questions is seen in real rounds once the flow is installed.
