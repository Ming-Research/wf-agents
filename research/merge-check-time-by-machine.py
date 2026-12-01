"""Replays the merge check's sum of the tests' times over the merged checks since 2026-11-24, to say how often a line
over one machine's own history would have blocked a work wrongly and how much slower a check must be to be told.
Read by research/merge-check-time-by-machine.md; run with `python3 -I`; it reads nothing and writes only to stdout.

The data is the sum, in milliseconds, of the 2,771 tests every one of the 74 merged checks of that time (the latest full
check of each work with over 3,000 tests) has, in the order the checks were read, all on the runners labelled 14900k
(the query is in the note).
"""
import statistics as st

v=[601170,589287,713822,763475,564034,510386,1033367,551989,495641,563314,345810,305943,526634,357073,308551,376687,305690,417971,459142,432581,518626,485729,439608,724146,448859,394474,498683,671156,532091,593550,509224,456301,415314,508736,534671,361826,508843,559988,567046,529649,522816,540918,501972,430925,586619,455239,520307,381868,505688,374149,645930,377708,411027,574064,375389,491690,595884,477317,474835,691859,543358,483724,491875,487011,633584,445561,509494,502282,455937,484096,599798,521409,480935,444884]

def mad(x):
    m = st.median(x)
    return st.median([abs(a - m) for a in x])


def line(h, kind, k):
    m = st.median(h)
    return m + k * 1.4826 * mad(h) if kind == "mad" else m * k


def replay(window, kind, k, rows, least=19):
    """`rows`: 1 is one check past the line; 2 is the check and the one after it, both past it."""
    false = n = 0
    found = {f: 0 for f in (1.1, 1.2, 1.3, 1.5, 2.0)}
    for i in range(least, len(v) - rows + 1):
        limit = line(v[max(0, i - window):i], kind, k)
        n += 1
        false += all(x > limit for x in v[i:i + rows])
        for f in found:
            found[f] += all(x * f > limit for x in v[i:i + rows])
    return false, n, {f: round(c / n, 2) for f, c in found.items()}


print(len(v), "checks; median", st.median(v), "min", min(v), "max", max(v), "cv", round(st.pstdev(v) / st.mean(v), 3))
for rows in (1, 2):
    for kind, ks in (("ratio", (1.3, 1.5, 1.7)), ("mad", (3, 4, 5, 6))):
        for k in ks:
            print("rows", rows, kind, k, "false/of/found-by-slowdown", *replay(20, kind, k, rows))

first = v[6]
before = st.median(v[:6])
print("check 7 is", round(first / before, 2), "times the median of the 6 before it and", round(first / st.median(v), 2),
      "times the median of all; it is not judged, the history being under 19 checks")
for window in (10, 20):
    print("window", window, "one check, median x 1.7: false/of", *replay(window, "ratio", 1.7, 1)[:2])
