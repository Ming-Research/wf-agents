"""Part 1 of the bound plan, third version of the probe: per site, summed over every Rust test of one full run (each
test's process prints its totals once as it exits), the calls, own and inclusive time, own and inclusive instructions,
allocations and bytes; the calibrations (an empty phase's own instructions, the depth read's instructions per call).

Usage: sites3.py <H dir> [<D dir>]"""
import sys, glob, re, collections, statistics, xml.etree.ElementTree as ET
LINE = re.compile(r"^probe final (\S+) calls=(\d+) incl_ns=(\d+) own_ns=(\d+) ins_incl=(\d+) ins_own=(\d+) allocs=(\d+) bytes=(\d+)$", re.M)
REF = re.compile(r"^probe final refused=(\w+)$", re.M)
CHILD = re.compile(r"^probe child (\S+) calls=(\d+) incl_ns=(\d+) own_ns=(\d+) ins_incl=(\d+) ins_own=(\d+) allocs=(\d+) bytes=(\d+)$", re.M)
PROGRAMS = re.compile(r"^probe children programs=(\d+)$", re.M)
LOOP = 1000
def read(d):
    sites = collections.defaultdict(lambda: [0] * 7); tests = 0; failed = []; secs = 0.0; printed = 0; refused = 0
    empty = []; depth = []; child = collections.defaultdict(lambda: [0] * 7); programs = 0; with_children = 0
    for p in glob.glob(d + "/**/test.xml", recursive=True):
        for tc in ET.parse(p).iter("testcase"):
            name = tc.get("classname", "") + "::" + tc.get("name", "")
            if tc.find("failure") is not None or tc.find("error") is not None:
                failed.append(name)
            tests += 1; secs += float(tc.get("time") or 0)
            text = "\n".join((tc.findtext(k) or "") for k in ("system-out", "system-err"))
            lines = list(LINE.finditer(text))
            if not lines:
                continue
            printed += 1
            refused += any(m.group(1) == "true" for m in REF.finditer(text))
            mine = {m.group(1): [int(x) for x in m.groups()[1:]] for m in lines}
            for m in CHILD.finditer(text):
                for i, x in enumerate(m.groups()[1:]):
                    child[m.group(1)][i] += int(x)
            p_ = [int(x) for x in PROGRAMS.findall(text)]
            programs += sum(p_); with_children += bool(p_)
            for k, v in mine.items():
                for i in range(7):
                    sites[k][i] += v[i]
            if mine.get("calibrate_empty_phase", [0])[0]:
                e = mine["calibrate_empty_phase"]; empty.append(e[4] / e[0])
                depth.append((mine["calibrate_depth_read_loop"][4] - mine["calibrate_twin_loop"][4]) / LOOP)
    return dict(child=child, programs=programs, with_children=with_children, sites=sites, tests=tests, failed=failed, secs=secs, printed=printed, refused=refused, empty=empty, depth=depth)
runs = [(n, read(d)) for n, d in zip("HD", sys.argv[1:])]
for n, r in runs:
    print(f"{n}: tests {r['tests']}, failed {len(r['failed'])} {r['failed'][:4]}, summed test time {r['secs']:.1f} s, "
          f"processes printing {r['printed']}, refused a counter {r['refused']}")
    if r["empty"]:
        print(f"   calibrated in {len(r['empty'])} processes: an empty phase's own instructions median {statistics.median(r['empty']):.0f} "
              f"(min {min(r['empty']):.0f}, max {max(r['empty']):.0f}); the depth read per call median {statistics.median(r['depth']):.1f} "
              f"(min {min(r['depth']):.1f}, max {max(r['depth']):.1f})")
h = runs[0][1]
over = statistics.median(h["empty"]) if h["empty"] else 0
per_call_depth = statistics.median(h["depth"]) if h["depth"] else 0
print(f"\n{'site':28s} {'calls':>10s} {'own s':>7s} {'incl s':>7s} {'own Gins':>9s} {'(net)':>8s} {'ins/call':>9s} {'allocs':>9s} {'MB':>7s}")
kinds = collections.defaultdict(lambda: [0.0] * 4)
rate = []
for k in sorted(h["sites"], key=lambda k: (k.split("_")[0], k)):
    c, incl, own, iincl, iown, al, by = h["sites"][k]
    if k.startswith("calibrate"):
        continue
    net = max(iown - c * over, 0) if k != "outside" and k != "plumb_depth_read" else iown
    if k == "plumb_depth_read":
        net = c * per_call_depth
    print(f"{k:28s} {c:10d} {own/1e9:7.3f} {incl/1e9:7.3f} {iown/1e9:9.3f} {net/1e9:8.3f} {(net / c if c else 0):9.0f} {al:9d} {by/1e6:7.1f}")
    kind = k.split("_")[0]
    kinds[kind][0] += own / 1e9; kinds[kind][1] += net / 1e9; kinds[kind][2] += al; kinds[kind][3] += by / 1e6
    if k.startswith("check") and own:
        rate.append((own, net))
ns_per_ins = sum(o for o, _ in rate) / max(sum(n for _, n in rate), 1)
print(f"\nthe checks' own time per net instruction: {ns_per_ins:.3f} ns")
for kind, v in kinds.items():
    print(f"kind {kind:9s} own time {v[0]:7.3f} s, net own instructions {v[1]:8.3f} G (at the checks' rate {v[1] * ns_per_ins:6.3f} s), allocs {v[2]:.0f}, MB {v[3]:.1f}")
if h["programs"]:
    print(f"\nprograms the tests started, with their totals: {h['programs']} in {h['with_children']} tests")
    ck = collections.defaultdict(lambda: [0.0] * 4)
    for k in sorted(h["child"], key=lambda k: (k.split("_")[0], k)):
        c, incl, own, iincl, iown, al, by = h["child"][k]
        if not c and not al: continue
        net = max(iown - c * over, 0) if k not in ("outside", "plumb_depth_read") else iown
        if k == "plumb_depth_read": net = c * per_call_depth
        print(f"child {k:28s} {c:10d} {own/1e9:7.3f} {incl/1e9:7.3f} {iown/1e9:9.3f} {net/1e9:8.3f} {al:9d} {by/1e6:7.1f}")
        kind = k.split("_")[0]
        ck[kind][0] += own / 1e9; ck[kind][1] += net / 1e9; ck[kind][2] += al; ck[kind][3] += by / 1e6
    for kind, v in ck.items():
        print(f"child kind {kind:9s} own time {v[0]:7.3f} s, net own instructions {v[1]:8.3f} G, allocs {v[2]:.0f}, MB {v[3]:.1f}")
if len(runs) > 1:
    d = runs[1][1]
    o_h, o_d = h["sites"]["outside"], d["sites"]["outside"]
    print(f"\noutside every site: allocs H {o_h[5]} D {o_d[5]} (H-D {o_h[5]-o_d[5]:+d}), MB H {o_h[6]/1e6:.1f} D {o_d[6]/1e6:.1f}")
    print(f"summed test time H {h['secs']:.1f} s, D {d['secs']:.1f} s, H-D {h['secs']-d['secs']:+.1f} s")
