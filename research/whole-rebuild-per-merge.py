#!/usr/bin/env -S python3 -I
"""How the numbers of `research/whole-rebuild-per-merge-measured.md` were taken. It ran once, through the measure
workflow (`.github/workflows/measure.yml`), as the measurement `rust-build` of a commit whose `measure/rust-build` ran
this file instead, with the workflow's environment: `MEASURE_PHASE`, `MEASURE_SIDE`, `MEASURE_SCRATCH`,
`MEASURE_CANDIDATE` and `MEASURE_CORE`. It is kept as the record of the measurement, and is not run by anything else.

It does everything in the prepare phase, on the candidate's side only (the other sides do nothing): in a checkout and a
build directory of its own under the candidate's scratch directory, it measures the whole rebuild
(`ci/whole_rebuild.py --lowest`) at each of main's latest first parents, oldest first, from a build from nothing, then
the newest one again several times. It then prints a summary of what it measured, at most 45 lines, and ends with 1.
The workflow's step that times cannot run on the build machine, which has no measurement gate installed, and the
workflow keeps nothing a measurement prints unless it fails: the engine gives the end of what a failed step printed,
4,000 bytes, and that is how the summary is read.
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

# The first commit of main built with today's settings: the profile `ci` with no crate of the workspace optimised.
START = "74753118e"
MOST_REPLAYED = 20
REPEATS = 15
# Minutes from the start after which no further commit is replayed, and no further repeat made, so that the job ends
# within its hour.
REPLAY_MINUTES = 25
REPEAT_MINUTES = 45
# A unit is listed and judged where its median over the repeats is at least this many seconds.
LISTED = 0.5
# Each list of the summary is cut to this many lines, so that the whole summary fits in what the engine gives.
MOST_LINES = 17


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


def medians_of_three(values: list) -> list:
    return [statistics.median(values[i:i + 3]) for i in range(0, len(values) - 2, 3)]


def summary(samples: list, minutes: float) -> list:
    machine = f"{os.cpu_count()} processors"
    replay = [s for s in samples if s["kind"] in ("first", "replay")]
    repeats = [s for s in samples if s["kind"] == "repeat"]
    later = replay[1:]
    lines = [f"SUMMARY on {machine}: {len(replay)} commits of main replayed ({replay[0]['commit'][:9]} to "
             f"{replay[-1]['commit'][:9]}), {len(repeats)} repeats of the last, in {minutes:.1f} minutes"]
    if later:
        lines.append(f"cost of one merge's measurement (four builds): clock median {statistics.median(s['wall'] for s in later):.1f} s, "
                     f"max {max(s['wall'] for s in later):.1f}; processor median {statistics.median(s['cpu'] for s in later):.1f} s, "
                     f"max {max(s['cpu'] for s in later):.1f}; units brought up to date, median "
                     f"{statistics.median(s['catchup_units'] for s in later)}")
    lines.append(f"the first, from nothing: clock {replay[0]['wall']:.0f} s, processor {replay[0]['cpu']:.0f} s; "
                 f"third-party crates compiled in a measured build: {sum(s['third_party'] for s in samples)}")
    loads = [s["load"] for s in samples]
    jobs = [s["workers"] for s in samples]
    lines.append(f"load of 1 min before each: median {statistics.median(loads):.1f}, min {min(loads):.1f}, "
                 f"max {max(loads):.1f}; runner jobs running: median {statistics.median(jobs)}, min {min(jobs)}, "
                 f"max {max(jobs)}")
    lines.append("totals: " + " ".join(f"{s['kind'][0]}{s['total']:.2f}" for s in samples))
    if len(repeats) >= 3:
        totals = [s["total"] for s in repeats]
        keys = sorted({k for s in repeats for k in s["units"]})
        series = {k: [s["units"].get(k, 0.0) for s in repeats] for k in keys}
        judged = [k for k in keys if statistics.median(series[k]) >= LISTED]
        over = [k for k in judged if swing(series[k]) > 10]
        over3 = [k for k in judged if swing(medians_of_three(series[k])) > 10] if len(repeats) >= 6 else []
        lines.append(f"repeats: total median {statistics.median(totals):.2f} s, swing {swing(totals):.1f}%, "
                     f"stdev {statistics.stdev(totals):.2f} s; units >= {LISTED} s: {len(judged)}, "
                     f"swinging > 10%: {len(over)}")
        if len(repeats) >= 6:
            lines.append(f"median of 3: total swing {swing(medians_of_three(totals)):.1f}%; units >= {LISTED} s "
                         f"swinging > 10%: {len(over3)}")
        lines.append("unit: median s, swing %, swing % of medians of 3, stdev s")
        for k in sorted(judged, key=lambda k: -statistics.median(series[k]))[:MOST_LINES]:
            v = series[k]
            three = f"{swing(medians_of_three(v)):.1f}" if len(v) >= 6 else "-"
            lines.append(f" {k[:34]}: {statistics.median(v):.2f} {swing(v):.1f} {three} {statistics.stdev(v):.3f}")
    lines.append("replay: commit, total, change, largest unit change, units changed > 10% and > 0.1 s")
    for before, after in list(zip(replay, replay[1:]))[-MOST_LINES:]:
        keys = set(before["units"]) | set(after["units"])
        changes = {k: after["units"].get(k, 0.0) - before["units"].get(k, 0.0) for k in keys}
        largest = max(changes, key=lambda k: abs(changes[k]))
        moved = sum(1 for k in keys if abs(changes[k]) > 0.1
                    and abs(changes[k]) > 0.1 * max(before["units"].get(k, 0.0), 1e-9))
        lines.append(f" {after['commit'][:9]} {after['total']:.2f} {after['total'] - before['total']:+.2f} "
                     f"{largest[:30]} {changes[largest]:+.2f} {moved}")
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
    parents = git("rev-list", "--first-parent", "--reverse", f"{START}^..{head}").split()
    replayed = parents[-MOST_REPLAYED:]
    print(f"Replaying {len(replayed)} of the {len(parents)} first parents of main from {START} to {head}.", flush=True)
    ws = base / "ws"
    git("worktree", "add", "--detach", "-q", str(ws), replayed[0])
    samples = []
    for number, commit in enumerate(replayed):
        if number and time.monotonic() - began > REPLAY_MINUTES * 60:
            print(f"Stopped the replay after {number} commits, at {REPLAY_MINUTES} minutes.", flush=True)
            replayed = replayed[:number]
            break
        if number:
            git("checkout", "--detach", "-q", commit, cwd=ws)
        page(ws)
        samples.append(measure(ws, "first" if number == 0 else "replay", commit))
    for _ in range(REPEATS):
        if time.monotonic() - began > REPEAT_MINUTES * 60:
            break
        samples.append(measure(ws, "repeat", replayed[-1]))
    lines = summary(samples, (time.monotonic() - began) / 60)
    print("\n".join(lines), flush=True)
    print("Ends with 1 on purpose: the summary above is read from the end of the failed step.", flush=True)
    sys.exit(1)


if __name__ == "__main__":
    {"prepare": prepare}[os.environ["MEASURE_PHASE"]]()
