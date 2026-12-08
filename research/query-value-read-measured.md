# What reading a long stored value, and building long values, cost in SQLite

Question: the tool `query` refuses every row whose stored value is over `Limits::FIXED.max_value_bytes` (64 KiB), even
for `substr(content, 1, 1)`. Is a read of a long stored value dear enough that the limit must stay, and what would
raising the limit for constructed values cost? The proposal "raise the limit" is rejected if one call on long values
can run past the query's 5 s stop.

Measured with SQLite 3.54.0 (the command-line build) and Python's `sqlite3`, on the owner's laptop, one run each, on a
table `c(id, content)` holding one text of the length in the first column (two-byte characters), no limit set:

| text | `substr` from the start | `substr` at the end | `instr` of a missing word |
|---|---|---|---|
| 64 KiB | 0.02 ms | 0.06 ms | 0.06 ms |
| 1 MiB | 0.19 ms | 0.67 ms | 0.75 ms |
| 4 MiB | 0.74 ms | 2.66 ms | 2.98 ms |
| 16 MiB | 3.77 ms | 12.02 ms | 15.04 ms |

So reading a part of a stored value costs time in line with the value's length and is small: 12 ms at 16 MiB.

What is not in line with the length is a function given two long texts. `instr(haystack, needle)` and
`replace(haystack, needle, x)`, with a haystack of `a` repeated and a needle of half its length ending in `b`:

| haystack | `instr` | `replace` |
|---|---|---|
| 64 KiB | 0.04 s | 0.04 s |
| 128 KiB | 0.15 s | 0.15 s |
| 256 KiB | 0.88 s | 0.73 s |

The time grows about six-fold for each doubling. At 1 MiB it would be about 14 s (a guess from that growth, not
measured), over the query's 5 s stop, which a single function call cannot be stopped by (the progress handler runs
between instructions). This is why the bound on every value, stored or built, is 64 KiB, and why raising it to cover
every stored value would take the cost of a call past the stop.

Conclusion: the cost of reading is no reason to refuse a long stored value; the cost of building long values is the
reason for the bound. The two need different limits, which SQLite's one connection limit cannot give.

## What one call of `part` costs

`part` reads on a connection of its own: it opens the store's file read-only (once for each query, at its first call) and
runs `SELECT substr("content", ?1, ?2) FROM "contents" WHERE rowid = ?3`. The same steps, timed in Python's `sqlite3`
(SQLite 3.54.0) on the same laptop, on a WAL file whose table `contents` holds one text of 72 KB and one of 16 MiB (a
repeated three-character pattern with a two-byte character), a part of 20,000 characters, 10 runs of each; the Rust
wrapper, the JSON of the answer and the engine's own connection are not in these figures:

| text | part taken at | open, prepare and first call (median, range) | next call on the open connection (median, range) |
|---|---|---|---|
| 72 KB | the start | 0.138 ms (0.128 to 0.360) | 0.053 ms (0.053 to 0.062) |
| 72 KB | the end | 0.129 ms (0.127 to 0.132) | 0.056 ms (0.055 to 0.056) |
| 16 MiB | the start | 4.9 ms (4.7 to 5.1) | 4.8 ms (4.6 to 5.2) |
| 16 MiB | the end | 8.5 ms (8.3 to 8.8) | 8.3 ms (8.2 to 8.4) |

Opening the connection is about 0.08 ms, the rest is the read of the value, which grows with its length as the table
above. A query of 200 rows (the most a query gives) of `part` over 72 KB values then takes about 12 ms, and over 16 MiB
values about 1 to 2 s, under the query's 5 s stop, which each call is checked against before it reads.
