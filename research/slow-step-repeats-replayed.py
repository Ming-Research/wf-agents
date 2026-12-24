"""Replays the judging of slower steps over recorded runs, by the rule on main and by the rule that a step is said
again only past the level already said. Usage: slow-step-repeats-replayed.py NAME=RESULT.json..., each file the whole
result of a query in slow-step-repeats-replayed.md, NAME the step's name where the rows give none. With no file, only
the simulation runs."""

import json
import random
import sys

SAMPLES = 19  # the values a line needs, the commits a level is read from, and those whose median ends it


def median(values):
    ordered, n = sorted(values), len(values)
    return ordered[n // 2] if n % 2 else (ordered[n // 2 - 1] + ordered[n // 2]) / 2


def line(values):
    ordered, n = sorted(values), len(values)
    return 2 * ordered[max(n - (n + 19) // 20 - 1, 0)] - median(values)


def load(arguments, count_unknown):
    """The runs of each step: (reading, machine, (base time, base commit), milliseconds, judged), in the order kept."""
    steps = {}
    for argument in arguments:
        name, path = argument.split("=", 1)
        with open(path) as file:
            for row in json.load(file)["rows"]:
                runs = steps.setdefault(row.get("k", name), [])
                for entry in row["g"].split(";"):
                    base, time, millis, reading, _, flags = entry.split(" ")
                    judged = flags.startswith("ok") or flags == "-1" or (count_unknown and flags == "--")
                    runs.append((int(reading), row["m"], (int(time), base), int(millis), judged))
    return {name: sorted(runs) for name, runs in steps.items()}


def grouped(runs):
    groups = {}
    for _, _, commit, millis, judged in runs:
        if judged:
            groups.setdefault(commit, []).append(millis)
    keys = sorted(groups)
    return keys, [groups[key] for key in keys]


def found(at, keys, values, level, bound):
    return {"base": keys[at], "level": level, "after": median(values[at:]), "bound": bound}


def on_main(keys, groups):
    values = [median(group) for group in groups]
    if len(values) < SAMPLES + 2:
        return None
    of = lambda end: max(line(values[:end]), line([x for group in groups[:end] for x in group]))
    start = next((at for at in range(SAMPLES, len(values) - 1) if min(values[at:]) > of(at)), None)
    if start is None:
        return None
    past = of(start)
    while start > 0 and values[start - 1] > past:
        start -= 1
    if start < SAMPLES or median(values[start:]) - median(values[:start]) < 500:
        return None
    return found(start, keys, values, median(values[:start]), of(start))


def proposed(machines, machine, said):
    """`machines` holds (commits, groups) of each machine; `said` (base commit with its time, machine) of what was said
    of the step. Nothing else is kept: the levels are read from the runs at each judging."""
    keys, groups = machines[machine]
    values = [median(group) for group in groups]
    before = lambda of, base: sum(key < base for key in machines[of][0])

    def rise(on, since, usual_until):
        """What the commits of `on` since `since` take, by the usual of those before `usual_until`."""
        own = [median(group) for group in machines[on][1]]
        at, start = before(on, usual_until), before(on, since)
        if not (at and own[start:]):
            return None
        # Never below what was said, which two commits gave, and read better as more commits come: those past it by
        # more than the history's swing are a further rise, not the level said.
        usual = median(own[:at])
        swing = max(max(line(own[:at]), line([x for group in machines[on][1][:at] for x in group])) - usual, 0)
        said_level = median(own[start:start + 2])
        return max(said_level, median([x for x in own[start:start + SAMPLES] if x <= said_level + swing])) / usual

    def gone(base, value):
        """Whether the step came back after what was said: some SAMPLES commits since its base have a median nearer the
        level before it than the one said."""
        start = before(machine, base)
        halfway = median(values[:start]) * (1 + value) / 2
        return any(median(values[at:at + SAMPLES]) <= halfway for at in range(start, len(values) - SAMPLES + 1))

    live = [(base, on) for base, on in said
            if before(machine, base) >= SAMPLES and (value := rise(on, base, base)) is not None
            and not gone(base, value)]
    if not live:
        return on_main(keys, groups)
    first = min(base for base, _ in live)
    start = before(machine, first)
    old = values[:start]
    level = median(old) * max(value for base, on in live if (value := rise(on, base, first)) is not None)
    bound = level + max(line(old), line([x for group in groups[:start] for x in group])) - median(old)
    at = len(values)
    while at > start and values[at - 1] > bound:
        at -= 1
    if len(values) - at < 2 or median(values[at:]) - level < 500:
        return None
    return found(at, keys, values, level, bound)


def replay(runs, rule, commits_of_project):
    seen, reports, per, said, keys_said = [], [], {}, [], set()
    for run in runs:
        seen.append(run)
        machine = run[1]
        commits = sorted({r[2] for r in seen} | {c for c in commits_of_project if c < run[2]})
        oldest = commits[-200] if len(commits) >= 200 else commits[0]
        per.setdefault(machine, []).append(run)
        machines = {m: grouped([r for r in own if r[2] >= oldest]) for m, own in per.items()}
        result = on_main(*machines[machine]) if rule == "main" else proposed(machines, machine, said)
        if result and (result["base"], machine) not in keys_said:
            keys_said.add((result["base"], machine))
            said.append((result["base"], machine))
            reports.append((run[0], machine, result))
    return reports


def raised(runs, scale):
    """Three more commits on every machine, at `scale` times the median of its latest 30 runs."""
    reading, time = max(r[0] for r in runs), max(r[2][0] for r in runs)
    extra = []
    for machine in sorted({r[1] for r in runs}):
        recent = [r[3] for r in runs if r[1] == machine and r[4]][-30:]
        for n in range(3):
            reading += 1
            extra.append((reading, machine, (time + n + 1, f"new{n}"), int(median(recent) * scale), True))
    return runs + extra


def returned_then_slower(runs):
    """On every machine 19 commits at its old level (its first 30 runs), then three at the slow level (its last 30)."""
    reading, time = max(r[0] for r in runs), max(r[2][0] for r in runs)
    extra = []
    for machine in sorted({r[1] for r in runs}):
        own = [r[3] for r in runs if r[1] == machine and r[4]]
        for n in range(SAMPLES + 3):
            reading += 1
            millis = median(own[:30]) if n < SAMPLES else median(own[-30:])
            extra.append((reading, machine, (time + n + 1, f"later{n:02}"), int(millis), True))
    return runs + extra


def said_line(reading, machine, r):
    return (f"  run {reading} machine {machine} from {r['base'][1]}: {r['level']:.0f} -> {r['after']:.0f} ms,"
            f" line {r['bound']:.0f}")


def simulate(seeds=40):
    """40 commits at 10 s, then 80 at 12 s that never recover, one run a commit on each of two machines, A with 2% noise
    and B with more: every report past the first is a repeat."""
    for noise in (0.02, 0.08, 0.12):
        counts = {"main": 0, "proposed": 0}
        for seed in range(seeds):
            random.seed(seed)
            runs, reading = [], 0
            for n in range(120):
                for machine, spread in (("A", 0.02), ("B", noise)):
                    reading += 1
                    millis = random.gauss(10000 if n < 40 else 12000, spread * (10000 if n < 40 else 12000))
                    runs.append((reading, machine, (n, f"c{n:03}"), int(millis), True))
            for rule in counts:
                counts[rule] += len(replay(runs, rule, ())) > 1
        print(f"simulation, B's noise {noise:.0%}: seeds with a repeat, of {seeds}: {counts}")


# `--unknown`: count the runs whose job's result was not kept, as the engine did before it judged by the job.
steps = load([a for a in sys.argv[1:] if a != "--unknown"], "--unknown" in sys.argv)
projects = {}
for name, runs in steps.items():
    projects.setdefault(name.startswith("wf-agents"), set()).update(r[2] for r in runs)
for name, runs in steps.items():
    commits = projects[name.startswith("wf-agents")]
    print(name)
    for rule in ("main", "proposed"):
        reports = replay(runs, rule, commits)
        print(f" {rule}: {len(reports)}")
        for report in reports:
            print(said_line(*report))
    if name in ("test-fast-state", "proof-runs"):
        for label, more in [(f"a further x{s}", raised(runs, s)) for s in (1.10, 1.20, 1.35)] + [
            ("back for 19 commits, then slow again", returned_then_slower(runs))
        ]:
            new = [r for r in replay(more, "proposed", commits) if r[2]["base"][1].startswith(("new", "later"))]
            print(f" {label}: {len(new)} new")
            for report in new:
                print(said_line(*report))
simulate()
