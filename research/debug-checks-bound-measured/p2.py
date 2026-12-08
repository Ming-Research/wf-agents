"""Part 2's counts from one run of the part-2 probe: the catch-up check split into its build, comparison and whole check;
how many catch-ups repeat one checked before in the same process; the next-place check split into the records' latest
place and the walk of the work's own lists.

Usage: p2.py <dir>"""
import sys, re, glob, collections, xml.etree.ElementTree as ET
LINE = re.compile(r"^probe final (\S+) calls=(\d+) incl_ns=(\d+) own_ns=(\d+) ins_incl=(\d+) ins_own=(\d+) allocs=(\d+) bytes=(\d+)$", re.M)
EMPTY = 1073  # an empty phase's own instructions, from the calibration of the same probe
s = collections.defaultdict(lambda: [0] * 7); tests = failed = printed = 0
per_test = []
for p in [p for p in glob.glob(sys.argv[1] + "/**/*.xml", recursive=True) if "page" not in p and "tree" not in p]:
    for tc in ET.parse(p).iter("testcase"):
        tests += 1
        failed += tc.find("failure") is not None or tc.find("error") is not None
        text = (tc.findtext("system-out") or "") + (tc.findtext("system-err") or "")
        m = {x.group(1): [int(v) for v in x.groups()[1:]] for x in LINE.finditer(text)}
        if not m: continue
        printed += 1
        for k, v in m.items():
            for i in range(7): s[k][i] += v[i]
        c = m.get("check_catch_up", [0])[0]
        if c: per_test.append((c, m["count_catch_up_distinct"][0], tc.get("classname") + " " + tc.get("name")))
print(f"tests {tests}, failed {failed}, printing {printed}")
def row(k):
    c, incl, own, iincl, iown, al, by = s[k]
    net = max(iown - c * EMPTY, 0)
    print(f"  {k:28s} calls {c:9d} own {own/1e9:7.3f} s incl {incl/1e9:7.3f} s  own ins {iown/1e9:7.3f} G (net {net/1e9:7.3f} G, {net/max(c,1):9.0f}/call)  allocs {al:9d} {by/1e6:8.1f} MB")
print("catch-up check:")
for k in ["check_catch_up", "sub_catch_up_build", "sub_catch_up_compare", "sub_catch_up_check", "probe_catch_up_key"]: row(k)
n = s["check_catch_up"][0]
d = s["count_catch_up_distinct"][0]; dr = s["count_catch_up_distinct_records"][0]
print(f"  catch-ups checked {n}; distinct by (records, lengths before, check kept) {d} ({d/max(n,1):.1%}); repeats {n-d}; distinct records {dr}")
print(f"  with a check kept {s['count_catch_up_with_check'][0]}; entries held per catch-up {s['count_catch_up_entries'][0]/max(n,1):.1f}; added per catch-up {s['count_catch_up_added'][0]/max(n,1):.2f}")
per_test.sort(key=lambda t: -(t[0] - t[1]))
print("  tests with most repeats:")
for c, dd, name in per_test[:8]: print(f"    {c:6d} checked, {dd:6d} distinct  {name[:120]}")
print("next-place check:")
for k in ["check_work_tick", "sub_tick_latest_place", "sub_tick_own_walk"]: row(k)
t = s["check_work_tick"][0]
print(f"  own-list entries per tick {s['count_tick_own_entries'][0]/max(t,1):.1f}")
