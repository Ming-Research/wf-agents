# Whether agents write right queries from a shorter description of the store

Item 563 shortens what the tool `query` tells every session about the engine's store. Today that description is made
from every comment of `db/schema.sql` (decision `the-stores-comments-are-what-agents-are-told`) and is 29,708
characters on 2026-11-28. This file holds a trial of whether an agent still writes a right query when it is given less,
what the trial can and cannot say, and its numbers. Whom it serves: the owner, who chooses how the description is
shortened, and whoever next changes what `query` tells agents. It stays as the record of the trial.

## Question, comparison and what would reject the proposal

Written before any subject was run.

- Question: given (B) only the names of the tables and their columns, or (C) those names, the schema's opening
  paragraph and the description of any table read on request, does an agent write a query that gives the right rows as
  often as with (A) the whole description as it is now?
- Comparison: the same ten questions (below), asked of one new session for each arm, of the model most rounds of the
  research cell R1 ran on in works 500 to 562 (`claude-sonnet-5-5`, 94 of 109 tries since work 520). Each subject writes
  one SQL query for each question and cannot run it. Each query is then run through `query` on the engine's store, and
  its rows are compared with those of a query written and checked by hand (the oracle). A query is right where its rows
  hold the oracle's values; the order of rows and the names of columns are not compared unless the question asks.
- (B) is judged enough without a lookup where it scores at least A's score less one. Otherwise names alone are not
  enough, and a shorter description needs a way to read a table's description.
- (C) is rejected where it scores less than A's score less one, or where its subject reads, on average, the
  descriptions of more than three tables for each question.
- What the trial cannot say: one subject for each arm, ten questions; a difference of one question is within chance.
  The subjects are new sessions, not forks of real rounds: a fork keeps the system prompt its session began with
  (decision `a-fork-keeps-the-sessions-tools`), so a fork cannot be given another description. The subjects cannot run
  a query and look at its rows before they write the next, as a real round can. Reading a file stands for asking the
  engine for a table's description, which in a real round costs a round of its own.

## The arms

Made from `db/schema.sql` at the work's commit `a1bff5425` by the same rules as `describe` in
`crates/carry/src/tools/query.rs`, without the four columns its parser wrongly reads out of the check of
`observations`.

- A, 29,815 characters: the whole description, as every session is given it now.
- B, 3,504 characters: each table's name and its columns, nothing more.
- C, 4,206 characters: B, with the schema's opening paragraph (what `at` and times are), which today reaches no agent,
  and each table's description as in A in a file of its own, which the subject may read.

## The questions

1. How many works run on the flow named `study`?
2. What is the total cost, in US dollars, of all rounds of work 561?
3. For work 560, list every question the owner answered, with the option taken.
4. How many runs of the cell `R1` were started in work 561?
5. What is the current title of item 535?
6. In work 561, how many characters long is the second version of the block `tree_entries`?
7. At what time, in milliseconds since 1970, did the last run of work 561 finish?
8. How many works were cancelled and are still cancelled now, not reopened after their latest cancel?
9. What is the number of the pull request of work 553?
10. How many times did the owner pause work 562?

Questions 1 to 4 and 9 can be answered from the names alone; 5 to 8 and 10 need what the descriptions say (an item's
title as it stands, a version named by its place, a place that is not a time, a cancel after a reopen, the name of the
owner as a value).

## Results

Run on 2026-11-28. Each subject's query was run through `query` on the engine's store in the same round as the
oracle's. A right query is marked +, a wrong one -.

| Question | The oracle's rows | A | B | C |
| ---: | --- | :---: | :---: | :---: |
| 1 | 7 | + | + (by `on_flow` and `flows`) | + |
| 2 | 17.469974 | + | + | + |
| 3 | five rows, each a question's name and its option | + | + | + |
| 4 | 4 | + | + | + |
| 5 | the title of the item's fourth change | - (`$.title` where the key is `Title`, so the title the item was added with) | - (the title it was added with) | + (the change, as JSON) |
| 6 | 4785 | + | - (no rows: `version = 2`) | + |
| 7 | 1795922209111 | - (111, a place) | - (111) | - (111) |
| 8 | 78 | + | + | + |
| 9 | 534 | + | + | + |
| 10 | 1 | + | + (no test of who paused; right only because the work had no pause of the engine's) | + |
| Right | | 8 | 7 | 9 |
| Right of the five that need the descriptions | | 3 | 2 | 4 |

The subject of C read the descriptions of 16 tables for the ten questions, 1.6 for each, 7,274 characters in all:
`works`, `flows`, `spent`, `questions`, `answers`, `started`, `items`, `item_changes`, `contents`, `finished`,
`cancelled`, `reopened`, `pulls`, `pauses`, `on_flow`, `basis`.

## What the description takes, and who uses it

Read through `query` on 2026-11-28, over the works numbered 500 to 562 (15 of them have rounds).

- Their tries made 3,936 calls to the model. Each reads the system prompt, and the description in it, from the cache:
  at about four characters a token (an estimate, not counted), 29,708 characters are about 7,400 tokens, so about 29
  million tokens, 3.6% of the 807.6 million those works read from the cache. They cost $286.53 in all.
- The calls agents asked of the engine that are not `run_tests` and not a wait (so at most the calls of `query`), by
  cell: R1 63 (in 7 works), I1 34 (6), P1 15 (5), T1 2, R2 1, T2 1, T3 1; T4 and P2 none. The text of a call is hidden
  from agents, so which tables real queries read, and how many failed, cannot be counted here.
- Calls to the model by line: the code review and test lines (T1 to T4) made 641 of the 3,936.

## What the numbers say

- By the criterion written before, B scores A's score less one, so names alone pass; but one of B's seven is right
  only by the data (question 10), and of its two misses one gives a wrong answer that looks right (question 5) and one
  gives no rows (question 6), which a real round would see and ask again for, at the cost of a round.
- C is not rejected: it scores one more than A, and reads 1.6 tables' descriptions for each question.
- The whole description as it is now did not keep A from two wrong queries. All three subjects took `finished.at` for
  a time: no description an agent reads for `finished` says that `at` is a place or that `moments` gives its time, and
  the schema's opening paragraph, which says it, reached only C, which still missed it.
- This is one subject for each arm on ten questions, in new sessions that could not run a query: it says that names
  and a lookup lose nothing seen against the whole description on these questions, not how real rounds will do.

## As built

The owner chose arm C's shape: each session is given the schema's opening and, for each table agents may read, its name
and its columns' names; a table's description is read from the temporary table `table_descriptions`, which the engine
makes on each query's connection. Measured on 2026-11-28 by the test `the_store_part_of_the_words_is_measured`, run on
the commit `a8ec2a4961ac27922a256b66e3231b23778621fd` (made off `a9fe2a4a2afc9aa0affb6e392bd455483a08e578`, which no
branch holds; the fast workflow run 46233198129), with the real schema (72 tables) and the real
`flow/agents/tools/query.toml`:

- the store part of the words of `query`, which every session's system prompt holds: 3,897 characters, where it was
  29,708;
- the words of `query` whole: 4,533 characters;
- what is read from `table_descriptions` on request: 28,948 characters in all (each table's name and description),
  which a session reads only for the tables it queries.

The parser also read four lines of the check of `observations` as columns, and the schema's opening paragraph never
reached an agent; both are mended, and the description of every table now holds only the columns SQLite keeps.

What the table adds to a query, measured on 2026-11-28 by the test
`what_the_table_of_descriptions_adds_to_a_query_is_measured` on the commit `8828fd81f1d454314ff23dc31f6656a29cd54a2f`
(made off `93ccc99b569b03ced3adb71aebc5cab34c784482`, which no branch holds; the fast workflow run 46233739029, the `ci`
build profile, which is not optimised, so the engine's own build is faster). Each is the median of 400 runs, in
microseconds, with the real schema and the real `flow/agents/tools/query.toml`:

- opening the store's file read-only and turning `query_only` on, as a query did before: 9;
- the same with the temporary table made and left empty: 306;
- the same with the 71 rows (28,948 bytes) in it: 348;
- a whole query, `SELECT count(*) FROM items`, on an empty store: 373.

So a query takes about 0.34 ms more than before, nearly all of it making the temporary table, and 0.04 ms is filling it.
A query is bounded at five seconds and an agent's round takes seconds, so this is not a cost that changes how long a
round takes; it is not spent by a session that does not query.
