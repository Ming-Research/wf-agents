# Main moved during a merge check

O7239 reports two Whitefoot merges made outside the engine in December 2026. The engine had already recorded the new main while each lot was checking its old commit. Times below are UTC, from launch 74.

| Lot in order | Old check and tail | Engine recorded new main | Last old job ended | Old verdict passed | Next check began |
| --- | --- | --- | --- | --- | --- | --- |
| W280 W2193 W2115 | W2115 run 284, `a4bd42f15552` | Dec 27 12:33:25.316, `3ce812bd9b0b` (PR1483) | 12:39:00 | 12:39:09.283 | 12:39:09.631, run 286 |
| W2148 W2214 | W2214 run 31, `1c92fcf8f280` | Dec 28 01:00:55.835, `8280f6fcff5d` (PR1486) | 01:18:50 | 01:18:57.558 | 01:18:57.752, run 33 |

The first checks started at 12:09:02.315 and 01:00:36.271. The engine recorded the new head about 24 minutes into the first and 20 seconds into the second. Neither old verdict was the verdict for the new tail. W2115 run 286 passed at 13:11:40.378, and the engine's merge records name that run's commits. Its initial `gate.yml` run 52109847734 failed, and `gate.yml` ran again as 52111809232. The time through 13:11 therefore includes an independent workflow retry. W2214 run 33 began work on tail `6d2e7c26adb2`.

After the new head was recorded, the old verdicts took another 5 min 44 s and 18 min 2 s. These intervals bound the queue time that an immediate restart could have recovered. Actual recovery depends on cancellation and the next CI run's queue. Of the jobs with usable timing, the time on runners after the new head was recorded totals 331.684 seconds in the first lot and 8,895.165 seconds in the second. These sums count parallel runners separately.

The head and when the engine recorded it come from `written` for block `main` joined to `contents`. The old and new checks come from `started` and `lot_checks`, and the first lot's landing comes from `merges`. For each entry, UTC comes from the latest `moments` row of that work whose `place` is at or before the entry's `at`. Whitefoot's overseer messages 787 and 795 identify the two external merges. CI job intervals come from `timed` joined to `timed_jobs` by work and place, for W2115 `run/284/round/1` and W2214 `run/31/round/1`. Each interval starts at `created_at + queued_millis` and ends `millis` later. For runner time after the read, sum the portion of each interval after that read.

The host watch waits 60 seconds after each look, including a fetch on GitHub, and an engine merge can wake it sooner. Check preparation reads main directly. The recorded head can therefore change during a check. The engineer flow's `main` datum can make a check due again, but it does not stop a running act. Its `lot` datum does. In both records, the engine ran I2 to look at whether the work merges on the new main and made M5 due again as soon as the old M5 returned. The flow also has an M6 check that the passed commit can land and a guard at the push.
