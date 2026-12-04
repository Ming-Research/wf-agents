#!/usr/bin/env -S python3 -I
"""How the numbers of the third measurement of `research/whole-rebuild-per-merge-measured.md` were taken. It ran once,
through the measure workflow (`.github/workflows/measure.yml`), as the measurement `rust-build` of a commit whose
`measure/rust-build` ran this file instead, with the workflow's environment: `MEASURE_PHASE`, `MEASURE_SIDE`,
`MEASURE_SCRATCH`, `MEASURE_CANDIDATE`, `MEASURE_CORE` and `PAIRS`. It is kept as the record of the measurement, and is
not run by anything else.

The prepare phase, without the gate, of each of the three sides: in a checkout and a build directory of its own under
the side's scratch directory, it builds the commit `BASE` (a commit of main, the same for the three sides) from
nothing. The time phase, under the gate, of each side and each pair: it measures that commit once, with
`ci/whole_rebuild.py --lowest`, nothing changed, and keeps the reading in a file shared by the sides. The run that
takes the last reading (the 3 x `PAIRS`th) prints a summary and ends with 1: the workflow keeps only what a failed step
printed, and the engine gives its last 4,000 bytes.
"""

import json
import os
import resource
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

# A unit is judged where its median over the readings is at least this many seconds.
LISTED = 0.5
# The unit table of the summary is cut to this many lines, so that the whole summary fits in what the engine gives.
MOST_LINES = 30


def candidate() -> Path:
    return Path(os.environ["MEASURE_CANDIDATE"])


def home() -> Path:
    """The directory this side keeps its checkout and build in."""
    return Path(os.environ["MEASURE_SCRATCH"]) / "experiment"


def shared() -> Path:
    """The file the readings of every side are kept in, in the candidate's checkout, which the workflow removes."""
    return candidate() / "whole-rebuild-gated-readings.jsonl"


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
    kept = Path.home() / "page-builds" / tree
    if (kept / "index.html").is_file():
        shutil.rmtree(ws / "client/dist", ignore_errors=True)
        shutil.copytree(kept, ws / "client/dist")
        return
    for command in (["npm", "ci", "--no-audit", "--no-fund"], ["npm", "run", "build"]):
        done = subprocess.run(command, cwd=ws / "client", capture_output=True, text=True)
        if done.returncode != 0:
            sys.exit(f"{' '.join(command)} failed: {done.stdout[-2000:]}{done.stderr[-2000:]}")


def measure(ws: Path) -> dict:
    out = home() / "last.json"
    before_load, before_workers = load(), workers()
    spent, started = children_seconds(), time.monotonic()
    command = [sys.executable, "-I", str(candidate() / "ci/whole_rebuild.py"), "--lowest", "--profile", "ci",
               "--core", os.environ.get("MEASURE_CORE", "2"), "--json", str(out), "--manifest-path",
               str(ws / "Cargo.toml")]
    done = subprocess.run(command, cwd=ws, env=environment(), capture_output=True, text=True)
    wall, cpu = time.monotonic() - started, children_seconds() - spent
    if done.returncode not in (0, 1):
        sys.exit(f"whole_rebuild.py failed with {done.returncode}:\n{done.stdout[-3000:]}\n{done.stderr[-3000:]}")
    crate = json.loads(out.read_text())["crates"][0]
    units = {}
    for unit in crate["units"]:
        key = f"{unit['kind']}.{unit['package']}.{unit['crate']}"
        units[key] = units.get(key, 0.0) + unit["compile"] + unit["link_seconds"]
    return {
        "side": os.environ["MEASURE_SIDE"],
        "units": units,
        "total": crate["rows"]["total"]["seconds"],
        "cpu": cpu,
        "wall": wall,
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


def summary(readings: list) -> list:
    totals = [r["total"] for r in readings]
    lines = [f"SUMMARY on {os.cpu_count()} processors, {len(readings)} readings under the gate of {os.environ['BASE'][:9]}"]
    lines.append("load of 1 min before each: median {:.1f}, max {:.1f}; runner jobs running: median {}, max {}; "
                 "third-party compiled: {}".format(statistics.median(r["load"] for r in readings),
                                                    max(r["load"] for r in readings),
                                                    statistics.median(r["workers"] for r in readings),
                                                    max(r["workers"] for r in readings),
                                                    sum(r["third_party"] for r in readings)))
    lines.append("one measurement: clock median {:.1f} s, processor median {:.1f} s".format(
        statistics.median(r["wall"] for r in readings), statistics.median(r["cpu"] for r in readings)))
    lines.append("totals in order: " + " ".join(f"{t:.2f}" for t in totals))
    lines.append(f"total: median {statistics.median(totals):.2f} s, swing {swing(totals):.1f}%, "
                 f"largest over median {excess(totals):.1f}%")
    keys = sorted({k for r in readings for k in r["units"]})
    series = {k: [r["units"].get(k, 0.0) for r in readings] for k in keys}
    judged = [k for k in keys if statistics.median(series[k]) >= LISTED]
    over = [k for k in judged if swing(series[k]) > 10]
    lines.append(f"{len(judged)} units of {LISTED} s or more; swinging by more than 10%: {len(over)}; "
                 f"{len(keys)} units in all")
    lines.append("unit: median s, swing %, largest over median %")
    for k in sorted(keys, key=lambda k: -statistics.median(series[k]))[:MOST_LINES]:
        lines.append(f" {k[:34]}: {statistics.median(series[k]):.2f}, {swing(series[k]):.1f}, {excess(series[k]):.1f}")
    return lines


def prepare() -> None:
    base = home()
    shutil.rmtree(base, ignore_errors=True)
    base.mkdir(parents=True)
    free = shutil.disk_usage(base).free / 2**30
    if free < 12:
        sys.exit(f"{base} has {free:.1f} GiB free, and a build directory needs about 8")
    ws = base / "ws"
    git("worktree", "add", "--detach", "-q", str(ws), os.environ["BASE"])
    page(ws)
    reading = measure(ws)
    print(f"{os.environ['MEASURE_SIDE']} built from nothing: {reading['wall']:.0f} s by the clock", flush=True)


def time_phase() -> None:
    reading = measure(home() / "ws")
    with shared().open("a") as file:
        file.write(json.dumps(reading) + "\n")
    readings = [json.loads(line) for line in shared().read_text().splitlines()]
    if len(readings) < 3 * int(os.environ["PAIRS"]):
        return
    print("\n".join(summary(readings)), flush=True)
    print("Ends with 1 on purpose: the summary above is read from the end of the failed step.", flush=True)
    sys.exit(1)


if __name__ == "__main__":
    {"prepare": prepare, "time": time_phase}[os.environ["MEASURE_PHASE"]]()
