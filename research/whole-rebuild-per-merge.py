#!/usr/bin/env -S python3 -I
"""How the numbers of `research/whole-rebuild-per-merge-measured.md` were taken. It ran once, through the measure
workflow (`.github/workflows/measure.yml`), as the measurement `rust-build` of a commit whose `measure/rust-build` ran
this file instead, with the workflow's environment: `MEASURE_PHASE`, `MEASURE_SIDE`, `MEASURE_PAIR`, `MEASURE_ROWS`,
`MEASURE_SCRATCH`, `MEASURE_CANDIDATE` and `MEASURE_CORE`. It is kept as the record of the measurement, and is not run
by anything else.

prepare (the candidate's side only; the others do nothing): in a checkout and a build directory of its own under the
candidate's scratch directory, it measures the whole rebuild (`ci/whole_rebuild.py --lowest`) at each of main's latest
first parents, oldest first, from a build from nothing, then the newest one again several times. It keeps every
measurement in `samples.json` there.

time (each of the phase's 15 runs, under the machine's gate): it measures the newest commit once more in the same
directory, and writes as its pieces that measurement (`g.`) and two of the prepare phase's (`x1.`, `x2.`): run i, from
0, in the order base, twin, candidate within each pair, carries the samples 2i and 2i + 1. Every run writes the same
pieces, as the harness asks: a unit a sample did not compile is 0, a unit outside the units the prepare phase saw is
added to `extra`, and a slot with no sample has `present` 0 and every other piece 0.
"""

import json
import os
import re
import resource
import shutil
import subprocess
import sys
import time
from pathlib import Path

# The first commit of main built with today's settings: the profile `ci` with no crate of the workspace optimised.
START = "74753118e"
MOST_REPLAYED = 20
REPEATS = 9
# Minutes from the start of the prepare phase after which no further commit is replayed, and no further repeat made,
# so that the job ends within its hour with the time phase after it.
REPLAY_MINUTES = 18
REPEAT_MINUTES = 26
SIDES = ("base", "twin", "candidate")
ROWS = ("total", "library", "program", "test", "third-party", "links", "cargo")
META = ("present", "sample", "commit", "kind", "cpu", "wall", "probe_wall", "catchup_units", "catchup_wall",
        "load_before", "load_after","workers_before", "workers_after", "third_party", "page_built", "extra")
# What a sample is: the first build from nothing, a later commit of the replay, a repeat without the gate, a repeat
# under the gate.
KINDS = {"first": 0, "replay": 1, "repeat": 2, "gated": 3}


def candidate() -> Path:
    return Path(os.environ["MEASURE_CANDIDATE"])


def home() -> Path:
    """The directory this measurement keeps its checkout, build and samples in: the candidate side's scratch."""
    return Path(os.environ["MEASURE_SCRATCH"]).parent / "candidate" / "experiment"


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


def page(ws: Path) -> int:
    """Puts the page built from the checkout's sources in `client/dist`: the one main's build kept, else built here.
    Returns 1 where it was built here."""
    tree = git("rev-parse", "HEAD:client", cwd=ws)
    marker = home() / "page-tree"
    if marker.is_file() and marker.read_text() == tree and (ws / "client/dist/index.html").is_file():
        return 0
    kept = Path.home() / "page-builds" / tree
    built = 0
    if (kept / "index.html").is_file():
        shutil.rmtree(ws / "client/dist", ignore_errors=True)
        shutil.copytree(kept, ws / "client/dist")
    else:
        for command in (["npm", "ci", "--no-audit", "--no-fund"], ["npm", "run", "build"]):
            done = subprocess.run(command, cwd=ws / "client", capture_output=True, text=True)
            if done.returncode != 0:
                sys.exit(f"{' '.join(command)} failed: {done.stdout[-2000:]}{done.stderr[-2000:]}")
        built = 1
    marker.write_text(tree)
    return built


def measure(ws: Path, kind: str, commit: str, page_built: int) -> dict:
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
        "rows": {name: crate["rows"][name]["seconds"] for name in ROWS},
        "cpu": cpu,
        "wall": wall,
        "probe_wall": crate["wall"],
        "catchup_units": int(found[1]) if found else -1,
        "catchup_wall": float(found[2]) if found else -1.0,
        "load_before": before_load,
        "load_after": load(),
        "workers_before": before_workers,
        "workers_after": workers(),
        "third_party": len(crate["third_party"]),
        "page_built": page_built,
    }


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
    machine = {"nproc": os.cpu_count(), "shm_free_gib": free}
    for line in Path("/proc/meminfo").read_text().splitlines():
        if line.startswith("MemTotal:"):
            machine["mem_total_gib"] = int(line.split()[1]) / 2**20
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
        samples.append(measure(ws, "first" if number == 0 else "replay", commit, page(ws)))
    for _ in range(REPEATS):
        if time.monotonic() - began > REPEAT_MINUTES * 60:
            break
        samples.append(measure(ws, "repeat", replayed[-1], 0))
    units = sorted({key for sample in samples for key in sample["units"]})
    (base / "samples.json").write_text(json.dumps({"machine": machine, "units": units, "samples": samples,
                                                   "newest": replayed[-1]}, indent=1))


def pieces(prefix: str, sample, units: list, number: int) -> list:
    if sample is None:
        return [(f"{prefix}.{name}", 0.0) for name in META] + \
            [(f"{prefix}.row.{name}", 0.0) for name in ROWS] + [(f"{prefix}.u.{key}", 0.0) for key in units]
    extra = sum(seconds for key, seconds in sample["units"].items() if key not in units)
    values = dict(sample, present=1, sample=number, commit=int(sample["commit"][:7], 16), kind=KINDS[sample["kind"]],
                  extra=extra)
    return [(f"{prefix}.{name}", float(values[name])) for name in META] + \
        [(f"{prefix}.row.{name}", sample["rows"][name]) for name in ROWS] + \
        [(f"{prefix}.u.{key}", sample["units"].get(key, 0.0)) for key in units]


def time_phase() -> None:
    recorded = json.loads((home() / "samples.json").read_text())
    units, samples = recorded["units"], recorded["samples"]
    run = (int(os.environ["MEASURE_PAIR"]) - 1) * len(SIDES) + SIDES.index(os.environ["MEASURE_SIDE"])
    gated = measure(home() / "ws", "gated", recorded["newest"], 0)
    rows = [(f"m.{name}", float(value)) for name, value in sorted(recorded["machine"].items())]
    rows += [("m.samples", float(len(samples)))]
    rows += pieces("g", gated, units, run)
    for slot, number in (("x1", 2 * run), ("x2", 2 * run + 1)):
        rows += pieces(slot, samples[number] if number < len(samples) else None, units, number)
    with open(os.environ["MEASURE_ROWS"], "a", encoding="utf-8") as out:
        for piece, seconds in rows:
            # The harness takes no number below zero; a count the tool's output did not give is written as 0.
            out.write(f"{piece},{max(seconds, 0.0)}\n")


if __name__ == "__main__":
    {"prepare": prepare, "time": time_phase}[os.environ["MEASURE_PHASE"]]()
