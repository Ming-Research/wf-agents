# How long a read of the System span took, and how often it was made, measured on 2026-12-07

For: whoever judges how often the System view reads its span again (`client/src/system/paced.ts`), and whoever cuts
the lists of that read (the engine's part of the same change). The cost of the read's waits, measured for item 413, is
in research/system-read-measured.md.
Kept: until the System view's reads are changed again, git keeping it.
Written: 2026-12-07, from the owner's installation, read only. The times are the engine's own: the minute samples of the
requests it answered, which the service samples as it runs (`crates/web/src/load.rs`) and the store keeps
(`store::samples`, the tables `request_samples` and `request_routes`), on the machine the engine runs on, with whatever
else that machine does. A sample counts every caller of the route alike: each tab that shows the System view,
`wf-agents system` and `wf-agents stop`, and the installer's poll every 30 s (crates/wf-agents/src/talk/system.rs). That
the reads of one minute were the view's, read again at each change of a work, is so likely a guess, and is not
confirmed by the samples.

## How often, and how long

The samples of `GET /api/v1/system` from 2026-12-04 to 2026-12-07 (the store kept none before), by day:

| day | reads | minutes with a read | ms a read on average | ms at most | most reads in one minute |
|---|---|---|---|---|---|
| 2026-12-04 | 470 | 48 | 130.7 | 2,768 | 51 |
| 2026-12-05 | 123 | 21 | 163.6 | 1,474 | 50 |
| 2026-12-06 | 344 | 66 | 119.1 | 1,607 | 48 |
| 2026-12-07 | 6 | 6 | 320.3 | 885 | 1 |

In all, 943 reads of 132.0 ms on average. In the busiest minute the reads took the engine about 51 x 132 ms, or 6.7 s;
at most one read a minute by a tab takes at most one read's time, 132 ms on average. What the span holds is sums over
weeks, but for the Now part, which says how things stand now (a red or unreadable main, the nightly workflows, a stop's
expected end, each round's time to go): the view reads the span at once where what that part says may have changed,
and a minute late elsewhere misleads no one, a judgment. The query, run on the store opened read only:

```sql
SELECT date(s.time / 1000, 'unixepoch', 'localtime') AS day, SUM(s.requests), COUNT(*),
       ROUND(1.0 * SUM(s.total_ms) / SUM(s.requests), 1), MAX(s.max_ms), MAX(s.requests)
FROM request_samples s JOIN request_routes r ON r.id = s.route
WHERE r.route = '/api/v1/system' AND r.method = 'GET'
GROUP BY day;
```

## How large

One read of the span the view shows first, asked of the running engine at its own address the same day, answered
2,573,147 bytes in 168 ms. Its longest lists, by rows and bytes of JSON:

| list | rows | bytes |
|---|---|---|
| `sentBack` | 954 | 1,478,762 |
| `failed` | 832 | 548,760 |
| `past` | 1,177 | 373,377 |
| `byWork` | 461 | 99,690 |
| `merged` | 365 | 94,996 |
| `added` | 781 | 38,053 |
| `cancelled` | 126 | 43,277 |

The rest of the answer is under 80,000 bytes. So the time is in how often the span is read, and the size in these lists,
which grow with the works' lives: the engine's cut of them is the other half of the change.
