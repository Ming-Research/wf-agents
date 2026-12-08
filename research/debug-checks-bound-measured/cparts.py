"""The parts of the told, latest-version and stalled checks, and of the next-place check, from one run of the parts'
probe: calls, own time, net own instructions per call of the check, allocations per call.

Usage: cparts.py <dir>"""
import sys, re, glob, collections, xml.etree.ElementTree as ET
LINE = re.compile(r"^probe final (\S+) calls=(\d+) incl_ns=(\d+) own_ns=(\d+) ins_incl=(\d+) ins_own=(\d+) allocs=(\d+) bytes=(\d+)$", re.M)
EMPTY = 1073
s = collections.defaultdict(lambda: [0] * 7)
for p in [p for p in glob.glob(sys.argv[1] + "/**/*.xml", recursive=True) if "page" not in p and "tree" not in p]:
    for tc in ET.parse(p).iter("testcase"):
        text = (tc.findtext("system-out") or "") + (tc.findtext("system-err") or "")
        for x in LINE.finditer(text):
            for i, v in enumerate(x.groups()[1:]):
                s[x.group(1)][i] += int(v)
for check, parts in [("check_view_latest_version", ["latest_version_copy", "latest_version_versions"]),
                     ("check_walk_stalled", ["stalled_copy", "stalled_decide"]),
                     ("check_walk_told", ["told_copy_now", "plumb_copy_before", "told_reading"]),
                     ("check_work_tick", ["sub_tick_latest_place", "sub_tick_own_walk"]),
                     ("check_catch_up", ["sub_catch_up_build", "sub_catch_up_compare", "sub_catch_up_check"])]:
    c, incl, own, iincl, iown, al, by = s[check]
    print(f"{check}: calls {c}, incl {incl/1e9:.3f} s, own {own/1e9:.3f} s, incl ins/call {iincl/max(c,1):.0f}, own ins/call {iown/max(c,1):.0f}, allocs/call {al/max(c,1):.2f}")
    for k in parts:
        pc, pincl, pown, piincl, piown, pal, pby = s[k]
        print(f"    {k:26s} calls {pc:7d} incl {pincl/1e9:6.3f} s own {pown/1e9:6.3f} s  incl ins per check call {piincl/max(c,1):9.0f}  own net {max(piown - pc*EMPTY,0)/max(c,1):9.0f}  allocs/check call {pal/max(c,1):6.2f}")
