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
