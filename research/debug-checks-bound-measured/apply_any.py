"""apply.py on any later commit (measurement only, never merged): each site, named by its file and line at a29c794d9, is
found in the checkout by the text of its line and the line after it as they were there, and apply.py runs with the
lines found. A site whose text is not found once stops it.

Usage: apply_any.py (in the checkout)"""
import os, re, subprocess
B = os.path.dirname(os.path.abspath(__file__)) + "/"
src = open(B + "apply.py").read()
sites_src = re.search(r"SITES = \[.*?\n\]\n", src, flags=re.S).group(0)
ns = {}
exec(sites_src, ns)
found = []
for f, line, site, how in ns["SITES"]:
    base = subprocess.run(["git", "show", f"a29c794d9:{f}"], capture_output=True, text=True, check=True).stdout.split("\n")
    now = open(f).read().split("\n")
    i = line - 1
    for width in (3, 4, 5, 6, 8, 10, 2):
        anchor = [l.strip() for l in base[i:i + width]]
        hits = [k for k in range(len(now) - width + 1) if [l.strip() for l in now[k:k + width]] == anchor]
        if len(hits) == 1:
            found.append((f, hits[0] + 1, site, how))
            break
    else:
        # The same occurrence of the three lines, where they occur as often as they did.
        anchor = [l.strip() for l in base[i:i + 3]]
        at_base = [k for k in range(len(base) - 2) if [l.strip() for l in base[k:k + 3]] == anchor]
        at_now = [k for k in range(len(now) - 2) if [l.strip() for l in now[k:k + 3]] == anchor]
        if len(at_base) != len(at_now):
            raise SystemExit(f"site {site} ({f}:{line}) is not found once: {anchor}")
        found.append((f, at_now[at_base.index(i)] + 1, site, how))
moved = [(f, l0, l1) for (f, l0, _, _), (_, l1, _, _) in zip(ns["SITES"], found) if l0 != l1]
print("sites moved:", moved)
src = src.replace(sites_src, "SITES = " + repr(found) + "\n", 1)
exec(compile(src, "apply.py", "exec"), {"__name__": "__main__", "HERE": B})
