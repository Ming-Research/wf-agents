#!/usr/bin/env -S python3 -I
"""How the numbers of `research/whole-rebuild-per-merge-measured.md` were taken. It ran once, through the measure
workflow (`.github/workflows/measure.yml`), as the measurement `rust-build` of a commit whose `measure/rust-build` ran
this file instead, with the workflow's environment: `MEASURE_PHASE`, `MEASURE_SIDE`, `MEASURE_SCRATCH`,
`MEASURE_CANDIDATE` and `MEASURE_CORE`. It is kept as the record of the measurement, and is not run by anything else.

It does everything in the prepare phase, on the candidate's side only (the other sides do nothing): in a checkout and a
build directory of its own under the candidate's scratch directory, it builds main's head from nothing and measures its
whole rebuild (`ci/whole_rebuild.py --lowest`), then measures it again up to 45 times, nothing changed. It then prints
a summary of what it measured, at most 45 lines, and ends with 1. The first measurement, at commit 92eca52b9, replayed
main's latest first parents in the same directory before its repeats, and its summary was of that.
The workflow's step that times cannot run on the build machine, which has no measurement gate installed, and the
workflow keeps nothing a measurement prints unless it fails: the engine then gave the end of what a failed step
printed, 4,000 bytes, and that is how the summary was read.
"""

import json
import os
import re
import resource
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

REPEATS = 45
# Minutes from the start after which no further repeat is made, so that the job ends within its hour.
REPEAT_MINUTES = 40
# A unit is judged where its median over the repeats is at least this many seconds.
LISTED = 0.5
# The unit table of the summary is cut to this many lines, so that the whole summary fits in what the engine gives.
MOST_LINES = 25


def candidate() -> Path:
    return Path(os.environ["MEASURE_CANDIDATE"])


def home() -> Path:
    """The directory this measurement keeps its checkout and build in: the candidate side's scratch."""
    return Path(os.environ["MEASURE_SCRATCH"]) / "experiment"


def git(*args, cwd=None) -> str:
    done = subprocess.run(["git", *args], cwd=cwd or candidate(), capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"git {' '.join(args)} failed: {done.stderr.strip()}")
    return done.stdout.strip()


def load() -> float:
    return float(Path("/proc/loadavg").read_text().split()[0])


def workers() -> int:
    count = 0
    for entry in Path("/proc").iterdir():
        if entry.name.isdigit():
            try:
                count += (entry / "comm").read_text().strip() == "Runner.Worker"
            except OSError:
                pass
    return count


def children_seconds() -> float:
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def environment() -> dict:
    return dict(os.environ, CARGO_TARGET_DIR=str(home() / "target"), CARGO_INCREMENTAL="1")


def page(ws: Path) -> None:
    """Puts the page built from the checkout's sources in `client/dist`: the one main's build kept, else built here."""
    tree = git("rev-parse", "HEAD:client", cwd=ws)
    marker = home() / "page-tree"
    if marker.is_file() and marker.read_text() == tree and (ws / "client/dist/index.html").is_file():
        return
    kept = Path.home() / "page-builds" / tree
    if (kept / "index.html").is_file():
        shutil.rmtree(ws / "client/dist", ignore_errors=True)
        shutil.copytree(kept, ws / "client/dist")
    else:
        for command in (["npm", "ci", "--no-audit", "--no-fund"], ["npm", "run", "build"]):
            done = subprocess.run(command, cwd=ws / "client", capture_output=True, text=True)
            if done.returncode != 0:
                sys.exit(f"{' '.join(command)} failed: {done.stdout[-2000:]}{done.stderr[-2000:]}")
    marker.write_text(tree)


def measure(ws: Path, kind: str, commit: str) -> dict:
    out = home() / "last.json"
    before_load, before_workers = load(), workers()
    spent, started = children_seconds(), time.monotonic()
    command = [sys.executable, "-I", str(candidate() / "ci/whole_rebuild.py"), "--lowest", "--profile", "ci",
               "--core", os.environ.get("MEASURE_CORE", "2"), "--json", str(out), "--manifest-path",
               str(ws / "Cargo.toml")]
    done = subprocess.run(command, cwd=ws, env=environment(), capture_output=True, text=True)
    wall, cpu = time.monotonic() - started, children_seconds() - spent
    if done.returncode not in (0, 1):
        sys.exit(f"whole_rebuild.py failed with {done.returncode} at {commit}:\n{done.stdout[-3000:]}\n"
                 f"{done.stderr[-3000:]}")
    found = re.search(r"compiled (\d+) crates and test programs \(([\d.]+) s of wall-clock", done.stdout)
    crate = json.loads(out.read_text())["crates"][0]
    units = {}
    for unit in crate["units"]:
        key = f"{unit['kind']}.{unit['package']}.{unit['crate']}"
        units[key] = units.get(key, 0.0) + unit["compile"] + unit["link_seconds"]
    print(f"{kind} {commit[:9]}: total {crate['rows']['total']['seconds']:.2f} s, {wall:.1f} s by the clock, "
          f"{cpu:.1f} s of processor, load {before_load:.1f}, {before_workers} jobs", flush=True)
    return {
        "kind": kind,
        "commit": commit,
        "units": units,
        "total": crate["rows"]["total"]["seconds"],
        "cpu": cpu,
        "wall": wall,
        "catchup_units": int(found[1]) if found else -1,
        "load": before_load,
        "workers": before_workers,
        "third_party": len(crate["third_party"]),
    }


def swing(values: list) -> float:
    """(largest - smallest) / median, in a hundred."""
    return 100 * (max(values) - min(values)) / statistics.median(values)


def excess(values: list) -> float:
    """largest / median - 1, in a hundred."""
    return 100 * (max(values) / statistics.median(values) - 1)


def readings(values: list, k: int) -> list:
    """The smallest of each k measurements in order, none shared."""
    return [min(values[i:i + k]) for i in range(0, len(values) - k + 1, k)]


def summary(first: dict, repeats: list, minutes: float) -> list:
    lines = [f"SUMMARY on {os.cpu_count()} processors: {first['commit'][:9]} built from nothing ({first['wall']:.0f} s "
             f"by the clock, {first['cpu']:.0f} s of processor), then measured {len(repeats)} times, in "
             f"{minutes:.1f} minutes"]
    loads = [s["load"] for s in repeats]
    jobs = [s["workers"] for s in repeats]
    lines.append(f"load of 1 min before each: median {statistics.median(loads):.1f}, min {min(loads):.1f}, "
                 f"max {max(loads):.1f}; runner jobs running: median {statistics.median(jobs)}, min {min(jobs)}, "
                 f"max {max(jobs)}; third-party compiled: {sum(s['third_party'] for s in repeats)}")
    lines.append("one measurement: clock median "
                 f"{statistics.median(s['wall'] for s in repeats):.1f} s, processor median "
                 f"{statistics.median(s['cpu'] for s in repeats):.1f} s")
    totals = [s["total"] for s in repeats]
    lines.append("totals: " + " ".join(f"{t:.2f}" for t in totals))
    keys = sorted({k for s in repeats for k in s["units"]})
    series = {k: [s["units"].get(k, 0.0) for s in repeats] for k in keys}
    judged = [k for k in keys if statistics.median(series[k]) >= LISTED]
    small = [k for k in keys if 0.1 <= statistics.median(series[k]) < LISTED]
    for k in (1, 2, 3, 5):
        total = readings(totals, k)
        of = {u: readings(series[u], k) for u in judged + small}
        over = [u for u in judged if swing(of[u]) > 10]
        worst = max(judged, key=lambda u: excess(of[u]))
        worst_small = max(small, key=lambda u: excess(of[u])) if small else None
        tail = (f"; {len(small)} units of 0.1 to 0.5 s: largest swing {max(swing(of[u]) for u in small):.1f}, "
                f"excess {excess(of[worst_small]):.1f} ({worst_small[:24]})") if small else ""
        lines.append(f"k={k}, {len(total)} readings: total swing {swing(total):.1f}%, excess {excess(total):.1f}%; "
                     f"{len(judged)} units >= {LISTED} s, swinging > 10%: {len(over)}, largest excess "
                     f"{excess(of[worst]):.1f}% ({worst[:24]}){tail}")
    lines.append("unit: median s; swing % and excess % for k=1, k=2, k=3, k=5")
    for u in sorted(judged + small, key=lambda u: -statistics.median(series[u]))[:MOST_LINES]:
        parts = []
        for k in (1, 2, 3, 5):
            r = readings(series[u], k)
            parts.append(f"{swing(r):.0f}/{excess(r):.0f}")
        lines.append(f" {u[:30]}: {statistics.median(series[u]):.2f}; " + " ".join(parts))
    return lines


def prepare() -> None:
    if os.environ["MEASURE_SIDE"] != "candidate":
        return
    began = time.monotonic()
    base = home()
    shutil.rmtree(base, ignore_errors=True)
    base.mkdir(parents=True)
    free = shutil.disk_usage(base).free / 2**30
    if free < 12:
        sys.exit(f"{base} has {free:.1f} GiB free, and a build directory needs about 8")
    head = subprocess.run(["git", "rev-parse", "--verify", "-q", "refs/remotes/origin/main"], cwd=candidate(),
                          capture_output=True, text=True).stdout.strip() or os.environ["BASE"]
    ws = base / "ws"
    git("worktree", "add", "--detach", "-q", str(ws), head)
    page(ws)
    first = measure(ws, "first", head)
    repeats = []
    for _ in range(REPEATS):
        if time.monotonic() - began > REPEAT_MINUTES * 60:
            break
        repeats.append(measure(ws, "repeat", head))
    lines = summary(first, repeats, (time.monotonic() - began) / 60)
    print("\n".join(lines), flush=True)
    print("Ends with 1 on purpose: the summary above is read from the end of the failed step.", flush=True)
    sys.exit(1)


if __name__ == "__main__":
    {"prepare": prepare}[os.environ["MEASURE_PHASE"]]()
