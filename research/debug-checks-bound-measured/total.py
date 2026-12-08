"""The debug-only code's own time over one full run of the sites' probe: every site timed, by its own time, and the
depth read, counted only, at the time per call its calibrating loop measured in the same run; with the catch-up check
apart, for the owner's options.

Usage: total.py <dir>"""
import sys, re, glob, collections, statistics, xml.etree.ElementTree as ET
LINE = re.compile(r"^probe final (\S+) calls=(\d+) incl_ns=(\d+) own_ns=(\d+) ins_incl=(\d+) ins_own=(\d+) allocs=(\d+) bytes=(\d+)$", re.M)
s = collections.defaultdict(lambda: [0] * 7); depth_ns = []; secs = 0.0
for p in [p for p in glob.glob(sys.argv[1] + "/**/*.xml", recursive=True) if "page" not in p and "tree" not in p]:
    for tc in ET.parse(p).iter("testcase"):
        secs += float(tc.get("time") or 0)
        text = (tc.findtext("system-out") or "") + (tc.findtext("system-err") or "")
        m = {x.group(1): [int(v) for v in x.groups()[1:]] for x in LINE.finditer(text)}
        for k, v in m.items():
            for i in range(7): s[k][i] += v[i]
        if m.get("calibrate_empty_phase", [0])[0]:
            depth_ns.append((m["calibrate_depth_read_loop"][2] - m["calibrate_twin_loop"][2]) / 1000)
timed = [k for k in s if k.split("_")[0] in ("check", "assert", "plumb") and k not in ("plumb_depth_read", "plumb_uncounted")]
own = {k: s[k][2] / 1e9 for k in timed}
depth = s["plumb_depth_read"][0] * statistics.median(depth_ns) / 1e9
total = sum(own.values()) + depth
print(f"summed Rust test time {secs:.1f} s; depth read {s['plumb_depth_read'][0]} calls x {statistics.median(depth_ns):.2f} ns = {depth:.2f} s")
for k in sorted(own, key=lambda k: -own[k])[:10]:
    print(f"  {k:30s} {own[k]:7.3f} s  ({s[k][0]} calls)")
print(f"  {'the rest':30s} {sum(sorted(own.values())[:-10]):7.3f} s")
cu = own.get("check_catch_up", 0)
print(f"total own {total:.2f} s; of it the catch-up check {cu:.2f} s; the rest {total - cu:.2f} s; over the 10 s bound by {total - 10:.2f} s")
for k in (2, 3, 4):
    print(f"  (a) one catch-up in {k} checked: catch-up {cu / k:.2f} s, total {total - cu + cu / k:.2f} s")
