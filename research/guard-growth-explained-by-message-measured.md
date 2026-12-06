# Run guard: growth that the message explains

Question: the run guard stopped rounds of three works whose message was large (85,000 to 103,000 characters); does a
third condition on growth, the growth for each thousand characters of the message, release those rounds and stop no
more of the history than before?

Criterion written before the measure: the rounds the owner named (P1 of #458 and #462, T3 of #672) must not be stopped
by the lines drawn from the rounds that ended before each began, and over the whole history only rounds whose message is
small and whose growth is large may still be stopped. If a stopped round of the history had a large message and were
still stopped, the third line would be wrong for it.

Data: the engine's records on 2026-12-06: table `measured` (19,435 rounds with at least one call, 365 works, 6 with
`crossed = 1`), `started` for each round's cell, `moments` for when a round ended and `rounds` for when it began. The
lines are drawn as the history draws them: of the cell's rounds with `crossed = 0`, `2 * x[n - (ceil(n / 20) + 1)] -
median`, in SQL by `row_number()` and `count(*)` over the cell. Growth for each call is `added / (model_calls - 1)`,
growth for each thousand characters is `added * 1000 / given`.

## What explains the growth

Mean growth over the round of the rounds with `crossed = 0` and calls, by the characters of the message:

| cell | message | rounds | mean growth | largest |
|---|---|---|---|---|
| P1 | under 8k | 346 | 2,969 | 53,412 |
| P1 | 8k to 20k | 591 | 6,624 | 123,849 |
| P1 | 20k to 40k | 397 | 13,957 | 121,460 |
| P1 | 40k to 70k | 189 | 22,425 | 147,739 |
| P1 | 70k and over | 79 | 22,307 | 155,863 |
| T3 | under 8k | 910 | 3,219 | 44,886 |
| T3 | 8k to 20k | 23 | 5,966 | 29,675 |
| T3 | 40k to 70k | 9 | 23,511 | 73,555 |
| T3 | 70k and over | 6 | 14,366 | 34,112 |

Rounds with a message of 60,000 characters or more: 119 of 1,604 in P1, 15 of 951 in T3. A line drawn from the cell is
therefore the line of small messages.

## The six stopped rounds, with the lines as they stood when each began

Lines drawn from the cell's rounds that ended before the round began (`moments` gives each round's start and end, to
the place of the nearest entry). The recorded lines are those the item gives (P1 99,025 and 100,801; T3 28,822 and
7,266).

| round | growth | growth a call | message | growth for 1,000 characters | line of growth | line a call | line for 1,000 characters |
|---|---|---|---|---|---|---|---|
| #458 P1 run 27 | 102,051 | 11,339 | 85,458 | 1,194 | 101,311 (n 1,523; recorded 99,025) | 9,077 | 5,417 |
| #462 P1 run 34 | 103,585 | 9,416 | 81,809 | 1,266 | 101,655 (n 1,525; recorded 100,801) | 9,167 | 5,417 |
| #672 T3 run 789 round 1 | 37,849 | 7,569 | 103,529 | 366 | 28,823 (n 945; recorded 28,822) | 7,302 (recorded 7,266) | 5,696 |
| #672 T3 run 789 round 2 | 39,341 | 9,835 | 102,763 | 383 | 28,823 | 7,302 | 5,696 |
| #468 P2 run 35 | 51,062 | 12,765 | 3,071 | 16,627 | 50,793 | 11,949 | 16,647 |
| #630 T3 run 282 | 31,845 | 15,922 | 5,407 | 5,890 | 27,481 | 7,304 | 5,910 |

The replay reproduces the stops: each of the six is past the line of growth and the line for each call. The lines
differ from the recorded ones by 2.3% (#458), 0.8% (#462), 0.003% (#672 growth) and 0.5% (#672 for each call); the
order in which rounds ended is read from the nearest moment, not from the engine's own order, which accounts for the
difference (a guess; not tested).

With the third line, none of the six is stopped: the four rounds of the owner's three works are far under it (366 to
1,266 against 5,417 and 5,696), and #468 and #630 are under it by 0.1% and 0.3%. Those two, a message of 3,000 and of
5,000 characters, are only just under the line, and on the history of today the line for T3 is 5,696 against #630's
5,890: that round would be stopped on today's history.

## Over the whole history, on today's lines

All cells with at least 19 rounds, the lines drawn from the whole history of each cell. Rounds past the line of growth
and the line for each call, and of those past the line for each thousand characters too:

| cell | rounds | past two lines | past three |
|---|---|---|---|
| R1 | 2,737 | 1 | 0 |
| P1 | 1,604 | 0 | 0 |
| T3 | 951 | 3 | 1 |
| every other cell that has the three lines (I1, T2, T1, P2, T4, R0, D1, R2) | 13,812 | 0 | 0 |

The three rounds past two lines in T3 are #630's and #672's two; with the third line only #630's stays. The one in R1 is
round 3 of run 10 of #352: it grew 131,910 over 10 calls (line 112,230; 14,656 a call against 13,492) with a message of
16,300 characters, which is 8,093 for 1,000 characters against a line of 18,822; the third line releases it too. It was
not stopped when it ran (it is in the history the lines are drawn from), so it adds no stop that happened; it shows that
the line for R1, whose messages are mostly small, is high enough to release a medium message that grew by much.
So on the recorded history the third line releases the rounds of the three works, #468's, and this one.

Lines today: T3 growth 28,822, each call 7,301, 1,000 characters 5,694; P1 105,231, 9,521 and 5,351; P2 54,304, 12,817 and
18,029.

## What the third line gives up

The line for 1,000 characters is drawn mostly from small messages, and so it stands near 5,400 tokens for 1,000
characters whatever the message. A round given 100,000 characters stops only past some 540,000 tokens of growth. In P1
and T3 no round with a message of 70,000 characters or more grew more than 155,863; the other cells were not looked at. The jump signal already works this
way (its line for each character of the message).

## Not tested

- A round that really ran away: the records hold none labelled so, and the six that were stopped are all, by what the
  owner says of three of them, rounds that should not have been.
- The effect of the rounds that enter the history now (those past two lines and explained by the message) on the lines
  after some months: the replay was not run forward.
- Rounds with no call after the first: they have no growth for each call and are not judged for growth.

## Queries

The queries run on the engine's records are of the forms below (the `rounds`, `moments`, `started` and `measured`
tables); the stopped rounds are `(work, run)` = (458, 27), (462, 34), (468, 35), (630, 282), (672, 789).

```sql
-- m: a round with its cell, growth, growth a call, growth for 1,000 characters and the time it ended
with m as (
  select m.work w, m.run r, m.round k, s.cell cell, m.added a, m.crossed x,
         case when m.model_calls >= 2 then m.added / (m.model_calls - 1) end rate,
         case when m.given > 0 then m.added * 1000.0 / m.given end pk,
         (select time from moments mo where mo.work = m.work and mo.place <= m.at order by mo.place desc limit 1) t
  from measured m join started s on s.work = m.work and s.run = m.run
  where m.model_calls > 0),
-- rs: the time each round began
rs as (
  select work w, run r, row_number() over (partition by work, run order by at) k,
         (select time from moments mo where mo.work = rounds.work and mo.place <= rounds.at order by mo.place desc limit 1) ts
  from rounds),
-- tg: the stopped rounds; h: the history before each began
tg as (select m.w, m.r, m.k, m.cell, rs.ts from m join rs on rs.w = m.w and rs.r = m.r and rs.k = m.k
       where (m.w = 458 and m.r = 27) or (m.w = 462 and m.r = 34) or (m.w = 672 and m.r = 789)
          or (m.w = 630 and m.r = 282) or (m.w = 468 and m.r = 35)),
h as (select tg.w tw, tg.r tr, tg.k tk, m.a a, m.rate rate, m.pk pk
      from tg join m on m.cell = tg.cell and m.x = 0 and m.t < tg.ts),
-- o: each value ranked in its history, for each of the three measures
o as (select tw, tr, tk, 'added' key, a v, row_number() over (partition by tw, tr, tk order by a) rn,
             count(*) over (partition by tw, tr, tk) n from h
      union all select tw, tr, tk, 'rate', rate, row_number() over (partition by tw, tr, tk order by rate),
             count(*) over (partition by tw, tr, tk) from h where rate is not null
      union all select tw, tr, tk, 'per1000', pk, row_number() over (partition by tw, tr, tk order by pk),
             count(*) over (partition by tw, tr, tk) from h where pk is not null)
select tw, tr, tk, key, max(n) n,
       round(2.0 * max(case when rn = n - (n + 19) / 20 then v end)
             - avg(case when rn in ((n + 1) / 2, (n + 2) / 2) then v end)) line
from o group by tw, tr, tk, key order by tw, tr, tk, key;
```

The whole-history table replaces the `h` and `tg` parts by the rounds of each cell with `crossed = 0` and compares each
round of the cell with the three lines of its cell.
