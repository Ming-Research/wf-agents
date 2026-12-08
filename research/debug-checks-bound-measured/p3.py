"""The catch-up check's parts, from one full run of the second part-2 probe: building the index anew, the whole check
and the comparison field by field, each part's own instructions per catch-up net of the probe's phase, and allocations;
and the catch-ups that repeat one checked before by a key read in O(24).

Usage: p3.py <dir>"""
import sys, re, glob, collections, xml.etree.ElementTree as ET
LINE = re.compile(r"^probe final (\S+) calls=(\d+) incl_ns=(\d+) own_ns=(\d+) ins_incl=(\d+) ins_own=(\d+) allocs=(\d+) bytes=(\d+)$", re.M)
EMPTY = 1073
s = collections.defaultdict(lambda: [0] * 7); tests = failed = 0
for p in [p for p in glob.glob(sys.argv[1] + "/**/*.xml", recursive=True) if "page" not in p and "tree" not in p]:
    for tc in ET.parse(p).iter("testcase"):
        tests += 1
        failed += tc.find("failure") is not None
        text = (tc.findtext("system-out") or "") + (tc.findtext("system-err") or "")
        for x in LINE.finditer(text):
            for i, v in enumerate(x.groups()[1:]):
                s[x.group(1)][i] += int(v)
n = s["check_catch_up"][0]
print(f"tests {tests}, failed {failed}; catch-up checks {n}")
WHOLE = ["check_runs_named", "check_finished_rounds", "check_done_held", "check_places", "check_put_in", "check_answers", "check_reopens_halts_dealt"]
def show(prefix, parent=None):
    tot_ins = tot_al = 0
    for k in (WHOLE if prefix == "check_" else [k for k in s if k.startswith(prefix)]):
        c, incl, own, iincl, iown, al, by = s[k]
        net = max(iown - c * EMPTY, 0)
        tot_ins += net; tot_al += al
        print(f"  {k:28s} calls {c:7d} own {own/1e9:6.3f} s  net own ins/catch-up {net/max(n,1):9.0f}  allocs/catch-up {al/max(n,1):6.2f}  MB {by/1e6:7.1f}")
    print(f"  {'sum':28s} net own ins/catch-up {tot_ins/max(n,1):9.0f}  allocs/catch-up {tot_al/max(n,1):6.2f}")
for title, prefix, parent in [("building anew (Index::of)", "of_", "sub_catch_up_build"), ("the whole check", "check_", None), ("comparison by field", "eq_", "eq_by_field")]:
    print(title + ":")
    if parent:
        c, incl, own, iincl, iown, al, by = s[parent]
        print(f"  {parent:28s} incl ins/catch-up {iincl/max(n,1):9.0f}, own (with the probe's phases) {iown/max(n,1):9.0f}, allocs {al/max(n,1):.2f}")
    show(prefix if prefix != "check_" else "check_", parent)
for k in ["sub_catch_up_build", "sub_catch_up_compare", "sub_catch_up_check", "check_catch_up"]:
    c, incl, own, iincl, iown, al, by = s[k]
    print(f"{k:24s} incl ins/call {iincl/max(c,1):9.0f} own {iown/max(c,1):9.0f} allocs/call {al/max(c,1):.2f}")
a, b = s["count_distinct_by_id_lengths"][0], s["count_distinct_by_id_lengths_added"][0]
d = s["count_catch_up_distinct"][0]
print(f"distinct by (kept index's number, lengths, check kept): {a} of {n}, repeats {n-a} ({(n-a)/max(n,1):.1%}); with the entries added: {b}, repeats {n-b}; by content: {d}, repeats {n-d}")
