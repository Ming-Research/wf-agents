"""Sums the counts the counting commits print, over every test of a full run's JUnit (the last print of each test, as the
counts are the process's), and lists the tests that failed."""
import sys, re, collections, xml.etree.ElementTree as ET
for p in sys.argv[1:]:
    tot = collections.Counter(); fails = []; n = 0
    for tc in ET.parse(p).iter("testcase"):
        n += 1
        if tc.find("failure") is not None or tc.find("error") is not None:
            fails.append(tc.get("name"))
        text = (tc.findtext("system-out") or "") + "\n" + (tc.findtext("system-err") or "")
        best = {}
        for m in re.finditer(r"^count (\S+) (\d+)$", text, re.M):
            best[m.group(1)] = max(best.get(m.group(1), 0), int(m.group(2)))
        tot.update(best)
    print(p, n, "tests; failed:", fails)
    for k in ["told_calls", "told_with_place", "told_then_copies", "tick_records_entries", "tick_work_entries", "view_ref_versions"]:
        print(f"  {k:22s} {tot[k]}")
