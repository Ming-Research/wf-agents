# How long the System view's read of its span took, and how often the view made it, measured on 2026-12-07

For: whoever judges how often the System view reads its span again (decision
the-system-view-reads-its-span-at-most-once-a-minute), and whoever cuts the lists of that read (the engine's part of
the same change, not built yet).
Kept: until the System view's reads are changed again, git keeping it.
Written: 2026-12-07, from the owner's installation, read only. The times are the engine's own: the minute samples of the
requests it answered (`request_samples`, kept by `crates/web/src/load.rs`), which are taken as the engine runs, on the
machine it runs on, with whatever else that machine does.

## How often, and how long

The samples of `GET /api/v1/system` from 2026-12-04 to 2026-12-07 (the store kept none before), by day:

| day | reads | minutes with a read | ms a read on average | ms at most | most reads in one minute |
|---|---|---|---|---|---|
| 2026-12-04 | 470 | 48 | 130.7 | 2,768 | 51 |
| 2026-12-05 | 123 | 21 | 163.6 | 1,474 | 50 |
| 2026-12-06 | 344 | 66 | 119.1 | 1,607 | 48 |
| 2026-12-07 | 6 | 6 | 320.3 | 885 | 1 |

In all, 943 reads of 132.0 ms on average. In the busiest minute the view's reads took the engine about 51 x 132 ms, or
6.7 s; at most one read a minute takes one read's time. The query, run on the store opened read only:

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
