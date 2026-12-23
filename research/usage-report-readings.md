# What the records say about prompt cache reads by gap, and about spend not fully recorded

Measured on the installation's store on 2026-12-22, for item #1501. It backs what the `system` report says and does
not say, and the choice to set no keep-warm interval for Codex.

## Cache reads by the gap between two rounds of one session

Question: do the records show a gap past which a session's cache is gone, enough to set a keep-warm interval?
Rejection: no interval is set if the share of first calls reading under half of their prompt does not step up at one
gap for the models of a program. This is an exploratory reading of existing records, not a controlled trial.

Method: works after W1350. Sessions are told apart by the id the program said (`said_sessions`). The gap is from the
end of the earlier try (`measured`) to the start of the later (`ran`), each placed in time by `moments`. The reading
is the later try's `first_read` against its `first_context`. Keep-warm pings are not counted in the gap, so a Claude
row past 5 minutes may have been pinged in between; Codex is never pinged.

Each cell is: pairs / pairs that read under half.

| model | < 5 min | 5-10 min | 10-30 min | 30-60 min | > 1 h |
|---|---|---|---|---|---|
| gpt-6.2-sol | 2589 / 2 | 242 / 0 | 315 / 1 | 24 / 12 | 23 / 21 |
| gpt-6.3-astra | 1051 / 0 | 107 / 0 | 88 / 0 | 16 / 0 | 10 / 0 |
| claude-opus-5-5 | 1739 / 34 | 195 / 3 | 158 / 2 | 28 / 0 | 70 / 18 |
| claude-sonnet-5-5 | 2232 / 15 | 175 / 3 | 168 / 5 | 31 / 0 | 36 / 11 |
| claude-opus-5-6 | 1608 / 6 | 213 / 0 | 235 / 1 | 30 / 0 | 18 / 0 |
| claude-sonnet-5-6 | 1528 / 7 | 54 / 0 | 55 / 1 | 11 / 0 | 5 / 0 |

Result:

- Under 30 minutes a low read is rare (0 to 2 in a hundred) and does not grow with the gap. The single miss after 6.3
  minutes that raised the doubt (O1501, O1509) is of that kind and says nothing of a lifetime.
- For Codex the two models differ: `gpt-6.2-sol` falls off past 30 minutes, `gpt-6.3-astra` does not, on a few dozen
  pairs. The records give no one lifetime for the program, so no interval is set.
- Claude's rows agree with the hour its usage says a write is kept.

The query (one read of the store, under its 5 s limit):

```sql
with t as materialized (select work,run,round,attempt,id from said_sessions where work>1350),
a as materialized (select t.id,t.work,r.model,m.at end_at,r.at start_at,m.first_read fr,m.first_context fc from t
  join measured m on m.work=t.work and m.run=t.run and m.round=t.round and m.attempt=t.attempt
  join ran r on r.work=t.work and r.run=t.run and r.round=t.round and r.attempt=t.attempt),
ev as materialized (select work,place p,time,0 k,null id,null model,null fr,null fc from moments where work>1350
  union all select work,start_at,null,1,id,model,fr,fc from a
  union all select work,end_at,null,2,id,model,fr,fc from a),
g as materialized (select *, sum(k=0) over (partition by work order by p,k) grp from ev),
h as materialized (select work,p,k,id,model,fr,fc,max(time) over (partition by work,grp) tm from g),
s as (select *, lag(tm) over w prev, lag(k) over w prevk from h where k>0 window w as (partition by id order by p,k))
select model, case when tm-prev<300000 then 'a <5m' when tm-prev<600000 then 'b 5-10m'
  when tm-prev<1800000 then 'c 10-30m' when tm-prev<3600000 then 'd 30-60m' else 'e >1h' end gap,
  count(*) n, sum(coalesce(fr,0)*2<fc) under_half
from s where k=1 and prevk=2 and fc>0 group by 1,2 order by 1,2
```

## Spend the records do not hold whole

- One round of 80,817 in `spent` has a cost and no token at all: work 28, run 21, round 1, 5.877220 USD (#381 found
  the calls in the raw record). No other round is so.
- Keep-warm pings and forks record no model and no account; a round records both with its try.
- No record keeps how much of a cache write is kept five minutes and how much an hour.
- No record keeps an account's usage windows: the engine holds the latest reading in memory, and the store only the
  latest of a window with a ceiling.

## Input sent again

Question: is input that was already sent to a session of the same cell a large enough share of spend to change in this
item? An exploratory reading of existing records of works after W1420 (285 works, 5,869.9 USD, 305.1 million tokens
written to the cache).

`filled` says which block versions each try was given whole, and `contents` their bytes. A version given again to the
same cell of the same work (a session begun anew, or a try made again) counts as sent again.

| blocks | given whole | bytes | times given again | bytes again |
|---|---|---|---|---|
| questions | 2,508 | 8,620,654 | 404 | 854,925 |
| tool results (`test_runs`, `fork_runs`) | 2,214 | 10,546,689 | 75 | 278,307 |
| all others | 14,427 | 38,645,578 | 1,420 | 4,444,800 |

At 3 bytes a token (assumed, not counted) what was sent again is about 1.9 million tokens, 0.6% of what was written to
the cache. At the dearest write price in use, 10 USD a million, that is 19 USD; with the later cache reads of those
tokens (about 42 reads a written token, at a tenth of the input price) it is about 60 USD, 1% of the spend, as an upper
estimate. All question versions together, first sends included, are about 2.9 million tokens. So nothing is changed
here for it.

The records cannot separate: the protected-file questions from the other questions of a block; a version cut to the
block's bound from a whole one (the bytes are the stored version's); what each re-send was charged, since the price
paid is kept per round and not per part of its input. Changes sent as differences and the system prompt are not counted.

```sql
with f as materialized (select f.work,f.run,json_extract(j.value,'$.Whole.block') b,
  json_extract(j.value,'$.Whole.version') v from filled f, json_each(f.filled) j
  where f.work>1420 and json_extract(j.value,'$.Whole.block') is not null),
g as materialized (select f.work,s.cell,b,v,count(*) n from f join started s on s.work=f.work and s.run=f.run
  group by 1,2,3,4),
c as materialized (select g.*, (select octet_length(content) from contents x
  where x.work=g.work and x.block=g.b and x.version=g.v) len from g)
select case when b like '%questions' then 'questions' when b like 'test_runs%' or b like 'fork_runs%' then 'tool'
  else 'other' end kind, sum(n), sum(n*len), sum(n-1), sum((n-1)*len) from c group by 1
```

## Three old rounds, against their kept streams

Summed from `rounds/<work>/<run>-<round>.stream.jsonl` in the data directory, each call counted once by its message id,
with the largest of each count any line of it says. None of the three has a result line, and no call of them has a
closing line, so output tokens are lower bounds.

| round | | calls | sent, not read | of them written | read | output | cost USD |
|---|---|---|---|---|---|---|---|
| W28 run 21 round 1 | recorded | | 0 | not kept | 0 | 0 | 5.877220 |
| | stream | 117 | 302,661 | 302,425 | 34,029,318 | 1,223 | |
| W28 run 24 round 1 | recorded | | 117,657 | not kept | 12,857,081 | 510 | 1.761251 |
| | stream | 47 | 123,576 | 123,480 | 13,208,242 | 520 | |
| W26 run 29 round 1 | recorded | | 220,764 | not kept | 17,307,174 | 1,423 | 5.255174 |
| | stream | 104 | 222,716 | 222,506 | 17,528,659 | 1,426 | |

All writes in the three are kept an hour. The stream gives the missing tokens, so one correction of each row is
possible: the stream's token counts. W28 run 21's cost stands. The other two costs lack one call each (5,919 and 1,952
tokens sent, 351,161 and 221,485 read), which the stream gives no cost for, so their costs can only be raised by an
estimate at list price. The change of the installed data is the overseer's (O1909).
