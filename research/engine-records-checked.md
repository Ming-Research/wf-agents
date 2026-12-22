# What 36 reports about reading and keeping the engine's records come to

Item 1544 gathers 36 reports made between 2026-11-26 and 2026-12-20. This file says what each came to when it was
checked on 2026-12-22, on `a9594915d` and on the installed store read through `query`. It serves item 1544, which
takes reports 34, 4, 16, 7, 8, 11, 22 and the note on 3, and the works that take the other changes. Delete it once the last of them has ended.

"Read" means seen in the code or the store. "Inferred" means not shown by a run.

## Needs a change

| Report | What was found |
|---|---|
| 34 current dependencies | Read. `depends` holds 642 rows, of which 585 still hold and 57 were taken away since. 2,577 dependencies hold now, so the table lacks 1,992 of them (77 %). W1166 (O5433) queried `depends` and got no row while its item had three dependencies. The query is below. |
| 4 questions | Read. `question()` in `crates/wf-agents/src/talk/works.rs` prints the first non-empty line of an ask, also where the questions are listed alone; of a withdrawn question only why. Agents can read the whole ask: `item_text` or `contents`, blocks such as `r1_questions` (tried on #375). |
| 16 main dependency | Read. The help of `wf-agents change` lists `main=ITEM` and does not say on which item it is written. The refusal is "#a does not depend on #b". The refusal of a detour already says what to change. |
| 7, 8, 11, 22 wording | Read. `store` uses `Pauser` for who turned a switch; the comment of `Driver::change` breaks in mid-sentence; `flow/scripts/engineer.toml` still tells of two migrations of one minute; item 21 of `docs/data-and-context.md` says the version last worked from is filled in. |
| 2, 35 calls | Read. `halts.what`, `results.result` and `call_progress` are hidden from agents. A query's result is not kept (`kept = false`), so nothing says whether it failed. `call_progress` keeps which requests were new, as judged when the return was taken. |
| 1, 23 words given to agents | Not known: no real round can be judged before 2 is done. |
| 29 measurement readings | Read. The slices, jobs and holds are in `timed`, `timed_jobs` and `machine_holds`; the readings themselves are only in `results`, which is hidden, and in artifacts that expire. |
| 5 held todos | Read. `held_back` and `held_events` of `crates/service/src/lib.rs` are emptied by a resume alone, not by a cancel. |
| 9 retired pause | Read. The last row of `everything_paused` is off since 1796065809340, so the conversion in `Driver::open` has nothing left to do. The time bar still reads the old stretches: 178 works added before that time have not let go of what they hold. |
| 10 mergeable | Read. The act `mergeable` checks main at the host's reference and does not write `main` at that head; `check` does (`main_at`). `landable` has the same gap. No wrong record was seen. |
| 13 copy before a migration | Read. `Store::start` copies without looking again at what was done. `Store::open` is reached by the engine, which holds the data directory's lock, so two processes at once are unlikely. Not reproduced. |
| 24 rounds under way | Read. `Work::under_way` still counts every round, and looks for each call's result in the whole list. |
| 25 notes | Read. No file of any flow version the store keeps holds `note = true`, nor does `flow/`. |
| 33 order of records | Read. The index's `check` does not compare a run's start with its rounds, returns, finish and basis. The store has no such record (0 rows for a finish, a round or a basis out of order). |
| 32 memory | Read. The contents of all versions are 335,177,187 bytes in 258,602 rows, and `Driver::open` keeps every work. Works that have not let go of what they hold have 29,504,739 of them, so about 91 % is text of ended works. The memory of the process was not read. |
| 19 test runs | Read. `test_runs` is 96,347,604 bytes, 29 % of all contents. How much of it repeats `results` cannot be read by an agent. |
| 26 trial after #375 | Read. No trial after the merge was found. The owner chose option 1 of `after-the-trial`, version 4. |
| 20 a round's message | Read. The page gives the message a round was told (`/rounds/{number}/told`); no command and no tool does. |

## Needs no change

| Report | Why |
|---|---|
| 3 space | `sum(octet_length(content))` over the whole of `contents` answers within a query's bounds. `GROUP BY block` over it fails, as the sort carries the text; one sum for each block does not. |
| 6 missing times | No work's first moment is after place 1, and no work lacks moments. |
| 12 migrations as SQL alone | New migrations are SQL alone and `STEPS` is gone; four older ones still have a step in Rust (`crates/store/src/migrate.rs`). |
| 14 situations search | It runs only when someone calls the tool (decision `the-situations-tool-writes-the-situations-a-search-reached`), and an earlier try gained nothing. |
| 15 repeated reads | A save reads only where each table ends; `fenced` splits the text once; a backup step reads its records up to three times, and its share of real work was not measured. Loading ended works is report 32. |
| 17 rounds and tests | `item_text` gives earlier versions of any item's blocks, `moments` gives times, `timed_tests` with `tests_ever_reported` gives a test's runs and failures (tried: one test, 144 runs, none red). |
| 18 merge with no title | One merge of 910 commits is named by its work, W616. The engineer flow requires a title. |
| 21 check run twice | `timed`, by work and `asking` (`run/<run>/round/<n>`), gives every run, and `lot_checks.judged` the commit accepted. `run_id` is null in old rows, as its description says. No round of a check since W377 ran the full workflow on two commits. |
| 27 reads before a migration | The readers that refuse such a store are opened by the running engine, which has migrated it. |
| 28 Codex compaction | Of the 40 latest Codex tries with a compaction, 39 read nearly all of their first prompt from the cache, so it came later in the round. The other had read nothing at its first call. |
| 30 `end_of` | It decides through the kept index; the walk was measured at 0.011 ms at 64,000 entries (`deciding-on-growing-records-measured.md`). |
| 31 page and time bar | The one copy left is for a wait for the merge turn, measured and decided (`flow-versions/turn-bar-cost.md`). |
| 36 failed step | All 6,266 failed jobs created since day 20797 name their step. Those without one are from before the column. |

## What the later works can start from

- Calls (2, 35): `call_progress` already keeps which requests were new, so report 35 needs a form of it that agents may
  read, not a replay. Whether a query failed is kept nowhere and needs a new record.
- Main at the head checked (10): `landable` needs what `mergeable` needs.
- The copy before a migration (13) can be reproduced without a race: read what was done on one connection, migrate the
  file on another, then start the store on the first with the number it read.
- Memory (32): read the memory of the engine's process first, which an agent cannot do.

## The query of the current dependencies

Tried on the store on 2026-12-22: 2,577 rows for 888 items.

```sql
WITH said AS (
    SELECT item, on_item, 0 AS n, 1 AS holds FROM depends
    UNION ALL
    SELECT item, coalesce(json_extract(change, '$.DependsOn'), json_extract(change, '$.NoLongerDependsOn')), n,
        json_extract(change, '$.DependsOn') IS NOT NULL
    FROM item_changes
    WHERE change LIKE '{"DependsOn":%' OR change LIKE '{"NoLongerDependsOn":%'
), latest AS (
    SELECT item, on_item, max(n) AS n, holds FROM said GROUP BY item, on_item
)
SELECT item, on_item FROM latest WHERE holds;
```
