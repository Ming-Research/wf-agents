"""Sums, over every test of one full run, the debug checks' timing lines (the last print of each test, global totals),
and lists the tests where the checks take most."""
import sys, re, collections, xml.etree.ElementTree as ET
tot = collections.defaultdict(lambda: [0, 0, 0])
per = []
crate = collections.defaultdict(float)
n_with = 0
for tc in ET.parse(sys.argv[1]).iter("testcase"):
    text = (tc.findtext("system-out") or "") + "\n" + (tc.findtext("system-err") or "")
    best = {}
    for line in text.splitlines():
        m = re.match(r"timing (\S+) calls=(\d+) incl_ns=(\d+) own_ns=(\d+)", line)
        if m:
            v = (int(m.group(2)), int(m.group(3)), int(m.group(4)))
            if m.group(1) not in best or v[0] > best[m.group(1)][0] or v[1] > best[m.group(1)][1]:
                best[m.group(1)] = v
    if best:
        n_with += 1
    for k, v in best.items():
        for i in range(3):
            tot[k][i] += v[i]
    u = best.get("uncounted", (0, 0, 0))[1] / 1e9
    per.append((u, float(tc.get("time")), tc.get("classname"), tc.get("name"), {k: v[1] / 1e9 for k, v in best.items() if v[1]}))
    crate[tc.get("classname")] += u
print("tests with timing lines:", n_with)
for k, v in sorted(tot.items(), key=lambda x: -x[1][1]):
    print(f"{k:26s} calls={v[0]:8d} incl={v[1]/1e9:8.3f}s own={v[2]/1e9:8.3f}s")
print("\nby binary (uncounted, s):")
for k, v in sorted(crate.items(), key=lambda x: -x[1])[:15]:
    print(f"  {v:7.3f} {k}")
per.sort(reverse=True)
print("\ntop tests by uncounted:")
for u, t, c, n, d in per[:25]:
    top = sorted(d.items(), key=lambda x: -x[1])[:3]
    print(f"  {u:6.3f}/{t:6.3f} {c.split('::')[0]} {n[:90]}  " + " ".join(f"{k}={v:.3f}" for k, v in top if k != 'uncounted'))
print("\ntests where uncounted > 50 ms:", sum(1 for x in per if x[0] > 0.05), " > 20 ms:", sum(1 for x in per if x[0] > 0.02))
