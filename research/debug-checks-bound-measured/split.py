"""H against D per test: the summed time of the tests that entered a site at H (with their sites' own time and the
probe's phases) and of those that entered none, which only contention, the machine and the noise of a run can move.

Usage: split.py <H dir> <D dir>"""
import sys, re, glob, collections, xml.etree.ElementTree as ET
LINE = re.compile(r"^probe final (\S+) calls=(\d+) incl_ns=(\d+) own_ns=(\d+)", re.M)
def read(d):
    out = {}
    for p in glob.glob(d + "/**/test.xml", recursive=True):
        for tc in ET.parse(p).iter("testcase"):
            text = (tc.findtext("system-out") or "") + (tc.findtext("system-err") or "")
            sites = {m.group(1): (int(m.group(2)), int(m.group(4))) for m in LINE.finditer(text)}
            entered = sum(c for k, (c, _) in sites.items() if k not in ("outside", "plumb_depth_read", "plumb_uncounted") and not k.startswith("calibrate") and not k.startswith("assert_index") and k != "assert_keyed_once" and k != "plumb_kept_clone_befores")
            own = sum(o for k, (c, o) in sites.items() if k != "outside" and not k.startswith("calibrate")) / 1e9
            out[tc.get("classname") + "::" + tc.get("name")] = (float(tc.get("time") or 0), entered, own)
    return out
h, d = read(sys.argv[1]), read(sys.argv[2])
groups = collections.defaultdict(lambda: [0, 0.0, 0.0, 0.0])
for t, (ht, entered, own) in h.items():
    if t not in d: continue
    crate = t.split("::")[0]
    g = groups[(crate, entered > 0)]
    g[0] += 1; g[1] += ht; g[2] += d[t][0]; g[3] += own
tot = collections.defaultdict(lambda: [0, 0.0, 0.0, 0.0])
for (crate, e), g in sorted(groups.items()):
    print(f"{crate:12s} {'sites' if e else 'none ':5s} tests {g[0]:5d} H {g[1]:7.1f} D {g[2]:7.1f} H-D {g[1]-g[2]:+6.1f} s  sites' own at H {g[3]:6.2f} s  rest {g[1]-g[2]-g[3]:+6.1f}")
    for k in (e, "all"):
        for i in range(4): tot[k][i] += g[i]
for k, g in tot.items():
    print(f"{'total':12s} {str(k):5s} tests {g[0]:5d} H {g[1]:7.1f} D {g[2]:7.1f} H-D {g[1]-g[2]:+6.1f} s  sites' own at H {g[3]:6.2f} s  rest {g[1]-g[2]-g[3]:+6.1f}")
