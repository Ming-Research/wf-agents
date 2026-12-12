# What it costs to restore a quote when an architect item opens

This record helps maintainers judge the cost of opening an item with quote support in #986. New measurements of
the paths below supersede it.

Both probes used the same Chromium architect fixture with its work page already available. Timing started before
`flushSync` mounted a fresh `ItemPanel` and ended when it returned. The window had no in-memory quote before each
mount. Each storage state had two warm-up mounts and seven timed mounts. The probe counted calls for the item's
quote key and parses of its record in a separate mount. Timing excludes network latency, browser paint and unmount.

The first comparison used one workflow run per revision. To isolate the state update on an empty restore, the
second comparison rotated three variants in one Chromium page. The third variant read the record as usual and only
set the quote state when it found a quote. Both probes reported their readings in a diagnostic error after sampling.

All times are in milliseconds. Samples are in collection order.

| Run | Revision | Quote record | Samples | Median |
| --- | --- | --- | --- | ---: |
| Separate | Main `835441009` | Absent | 4.6, 4.4, 4.1, 5.0, 4.4, 5.3, 4.2 | 4.4 |
| Separate | Main `835441009` | Present | 4.3, 3.9, 4.8, 4.9, 4.3, 4.8, 4.2 | 4.3 |
| Separate | Work `f82d58e45` | Absent | 9.0, 7.3, 7.9, 7.8, 7.1, 7.8, 7.0 | 7.8 |
| Separate | Work `f82d58e45` | Present | 8.1, 8.8, 8.2, 7.3, 8.0, 7.5, 8.1 | 8.1 |
| Together | Main `835441009` | Absent | 3.3, 3.7, 3.8, 4.7, 4.0, 1.6, 1.4 | 3.7 |
| Together | Main `835441009` | Present | 3.2, 3.3, 4.3, 4.5, 1.5, 1.7, 1.6 | 3.2 |
| Together | Work `f82d58e45` | Absent | 7.4, 7.7, 7.5, 7.1, 5.5, 2.2, 2.0 | 7.1 |
| Together | Work `f82d58e45` | Present | 7.8, 7.8, 7.5, 7.7, 2.4, 2.5, 2.3 | 7.5 |
| Together | Skip the state update on an empty restore | Absent | 3.4, 4.1, 5.3, 4.1, 1.6, 2.4, 1.4 | 3.4 |
| Together | Skip the state update on an empty restore | Present | 6.2, 7.8, 8.0, 7.2, 2.2, 2.1, 2.2 | 6.2 |

Both work variants read `localStorage` once for the quote. Each parsed JSON once when the record was present and
made zero writes or removals in both states. Main made zero calls for the quote. The Profiler recorded two React
commits for every variant and storage state. Skipping the empty update moved the median for an absent record back
into main's range in the paired sample. The commit counts did not establish which React work accounted for the
difference. The code path for a present record was the same in the two work variants, and their times varied.

The separate probes are `3c8a74e7a` and `c0245da51`. [Main readings](https://github.com/Ming-Research/wf-agents/actions/runs/48971388160) and [work readings](https://github.com/Ming-Research/wf-agents/actions/runs/48971396479).

The paired probe is `21cbdda6b`. [Paired readings](https://github.com/Ming-Research/wf-agents/actions/runs/48971565515).

## Choosing an Agents destination

Does an item window scan the work's history when it has no Agents destination to choose? Compare the window
before and after it defers the scan, in the same Chromium page. Count history entries visited in the Agents
selection code on the architect's Item tab, on an ordinary work's Step tab, and on that work's Item tab with
two available lines and no current line. The change fails the comparison if either of the first two cases still
scans history, or if the last case selects a different line. Time the same synchronous mount in each case and
report the sample spread. Read or paint after the mount is outside the timing.

The Chromium probe compared `90d0e0bd8` and `2a6d71791` with 256 synthetic runs in each fixture. It alternated
which revision mounted first. Each case had two warm-up pairs and five timed pairs. Times are in milliseconds,
from just before `flushSync` mounts the panel until it returns. The visit count was the same in all five samples
of each case and revision.

| Tab | Revision | History entries visited per mount | Samples | Median |
| --- | --- | ---: | --- | ---: |
| Architect Item | Before | 256 | 5.0, 4.4, 4.4, 3.9, 3.8 | 4.4 |
| Architect Item | After | 0 | 4.6, 4.6, 4.3, 3.8, 3.7 | 4.3 |
| Ordinary Step | Before | 256 | 3.3, 2.9, 2.4, 3.0, 2.5 | 2.9 |
| Ordinary Step | After | 0 | 2.8, 2.7, 2.6, 2.6, 2.6 | 2.6 |
| Ordinary Item with Agents | Before | 256 | 3.3, 3.3, 3.2, 3.5, 4.0 | 3.3 |
| Ordinary Item with Agents | After | 1 | 3.2, 3.7, 3.8, 3.3, 3.5 | 3.5 |

Both revisions selected `deep_research` in Agents. The newest run used that line, so the backward search stopped
at the first entry. The timing ranges overlap in each case. The counts show the change in history work with these
fixtures. The times do not establish a change in perceived page-opening speed.

The probe on `8a9fca96e` reports the sample as a diagnostic error after checking the selected line. [Chromium readings](https://github.com/Ming-Research/wf-agents/actions/runs/48972651843).
