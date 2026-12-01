"""Replays the tests that failed in the full checks of wf-agents' works against git, for research/touched-tests-replay.md.

For each test that failed in a check before a merge (`failed-in-full-checks.json`, the result of query Q1 in
`queries.sql`), it works out the work's own change at the commit checked (from where that commit left main to the
commit) and says at which of these levels the change touched the test:

- `file`: the change edits the file that defines the test;
- `module`: the change edits the Rust module the test is in, or a module above it within its unit (`a/b.rs` holds
  the tests named `a::b::…`), or the root of its unit; for a page test, a file its relative imports reach;
- `unit`: the change edits a source of the test's own unit (its test binary's directory or file, or for a library's
  tests the crate's `src/`; for a page test, its file);
- `package`: the change edits a file of the test's crate (for a page test, of `client/`);
- `deps`: the change edits a crate the test's crate depends on, at any depth, or the workspace's `Cargo.toml` or
  `Cargo.lock`;
- `none`: none of these.

It also says whether the test is old (defined where the commit left main) and how many works' checks it failed in.
It reads only git, in the repository it is run in, and prints a CSV on standard output. Run it from the root of the
repository, with Python's isolated mode: `python3 -I research/touched-tests-replay/replay.py > research/touched-tests-replay/failed-classified.csv`;
then `python3 -I research/touched-tests-replay/replay.py summary research/touched-tests-replay/failed-classified.csv`
prints the table of the report.
"""

import collections
import csv
import json
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).parent
# The head of main this replay was run against, so that a run again gives the same.
MAIN = "373ed30c8414194912abc998ed7105349daa2d7b"


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def git_ok(*args):
    r = subprocess.run(["git", *args], capture_output=True, text=True)
    return r.returncode == 0, r.stdout


def packages(commit):
    """Each crate's directory under crates/ by its package name, and the crates each depends on by path."""
    names, deps = {}, {}
    for line in git("ls-tree", "--name-only", f"{commit}:crates").split():
        ok, text = git_ok("show", f"{commit}:crates/{line}/Cargo.toml")
        if not ok:
            continue
        m = re.search(r'^name\s*=\s*"([^"]+)"', text, re.M)
        if not m:
            continue
        names[m.group(1)] = line
        deps[line] = set(re.findall(r'path\s*=\s*"\.\./([^"/]+)"', text))
    return names, deps


def closure(deps, start):
    seen, todo = set(), [start]
    while todo:
        d = todo.pop()
        for e in deps.get(d, ()):
            if e not in seen:
                seen.add(e)
                todo.append(e)
    return seen


def rust_target(unit, names):
    """The crate's directory, and the paths of the test's own unit, for a nextest binary id."""
    pkg, _, rest = unit.partition("::")
    d = names.get(pkg)
    if d is None:
        return None, []
    base = f"crates/{d}/"
    if not rest:
        return d, [base + "src/"]
    if rest.startswith("bin/"):
        return d, [base + "src/"]
    return d, [base + f"tests/{rest}.rs", base + f"tests/{rest}/"]


def under(path, prefixes):
    return any(path == p or (p.endswith("/") and path.startswith(p)) for p in prefixes)


def defining_files(commit, name, paths):
    fn = name.split("::")[-1]
    ok, out = git_ok("grep", "-l", "-E", rf"fn {re.escape(fn)}([^A-Za-z0-9_]|$)", commit, "--", *paths)
    if not ok:
        return []
    return [line.split(":", 1)[1] for line in out.splitlines() if ":" in line]


def module_of(path, d):
    """The unit and the module path a Rust source file of crate directory `d` is, by the module rules: `None` for the
    module path where the file is the root of its unit (`lib.rs`, `main.rs`, a test binary's own file)."""
    src, tests = f"crates/{d}/src/", f"crates/{d}/tests/"
    if path.startswith(src) and path.endswith(".rs"):
        rel = path[len(src):-3]
        unit = "lib"
    elif path.startswith(tests) and path.endswith(".rs"):
        rel = path[len(tests):-3]
        first, _, rest = rel.partition("/")
        if not rest:
            return ("test", first), None
        unit, rel = ("test", first), rest
    else:
        return None, None
    parts = rel.split("/")
    if parts[-1] == "mod":
        parts = parts[:-1]
    if unit == "lib" and parts in (["lib"], ["main"]):
        return unit, None
    if unit != "lib" and parts == ["main"]:
        return unit, None
    return unit, "::".join(parts)


def in_module(unit, name, changed, d):
    """Whether a changed file is the module, or a module above, of the test `name` of nextest binary `unit`."""
    _, _, rest = unit.partition("::")
    want = "lib" if not rest or rest.startswith("bin/") else ("test", rest)
    for p in changed:
        u, module = module_of(p, d)
        if u != want:
            continue
        if module is None or name.startswith(module + "::"):
            return True
    return False


IMPORT = re.compile(r"""(?:from|import)\s*\(?\s*['"](\.{1,2}/[^'"]+)['"]""")


CLIENT_FILES = {}
TEXTS = {}


def page_imports(commit, path):
    """The files of `client/` a page test file reaches by its relative imports, at any depth."""
    if commit not in CLIENT_FILES:
        CLIENT_FILES[commit] = set(git("ls-tree", "-r", "--name-only", commit, "--", "client/").split())
    files = CLIENT_FILES[commit]
    seen, todo = {path}, [path]
    while todo:
        p = todo.pop()
        if (commit, p) not in TEXTS:
            TEXTS[(commit, p)] = git_ok("show", f"{commit}:{p}")
        ok, text = TEXTS[(commit, p)]
        if not ok:
            continue
        for spec in IMPORT.findall(text):
            target = str(pathlib.PurePosixPath(p).parent / spec)
            parts = []
            for part in target.split("/"):
                if part == "..":
                    parts.pop()
                elif part != ".":
                    parts.append(part)
            target = "/".join(parts)
            for cand in [target] + [target + e for e in (".ts", ".tsx", ".css", "/index.ts", "/index.tsx")]:
                if cand in seen:
                    break
                if cand in files:
                    seen.add(cand)
                    todo.append(cand)
                    break
    return seen


def page_defined(commit, unit, name):
    path = f"client/{unit}"
    ok, text = git_ok("show", f"{commit}:{path}")
    if not ok:
        return path, False
    title = name.split(" > ")[-1]
    return path, title[:40] in text


def main():
    rows = json.loads((HERE / "failed-in-full-checks.json").read_text())["rows"]
    failed_works = collections.defaultdict(set)
    for r in rows:
        failed_works[(r["unit"], r["name"])].add(r["work"])
    out = csv.writer(sys.stdout)
    out.writerow(["work", "at", "commit", "unit", "name", "old", "level", "reads", "works_failed_in",
                  "ran_fast_before", "changed_files", "defined_in"])
    cache = {}
    for r in rows:
        commit = r["commit_id"]
        if commit not in cache:
            base = git("merge-base", commit, MAIN).strip()
            changed = [p for p in git("diff", "--name-only", "--no-renames", base, commit).splitlines() if p]
            cache[commit] = (base, changed, packages(commit))
        base, changed, (names, deps) = cache[commit]
        unit, name = r["unit"], r["name"]
        reads = 0
        if "::" in unit or unit in names:
            d, own = rust_target(unit, names)
            if d is None:
                level, old, files = "unknown", "", []
            else:
                files = defining_files(commit, name, own)
                old = bool(defining_files(base, name, own))
                crate = [f"crates/{d}/"]
                upstream = [f"crates/{e}/" for e in closure(deps, d)] + ["Cargo.toml", "Cargo.lock"]
                if any(p in changed for p in files):
                    level = "file"
                elif in_module(unit, name, changed, d):
                    level = "module"
                elif any(under(p, own) for p in changed):
                    level = "unit"
                elif any(under(p, crate) for p in changed):
                    level = "package"
                elif any(under(p, upstream) for p in changed):
                    level = "deps"
                else:
                    level = "none"
                reads = int(any(under(p, READS.get(d, [])) for p in changed))
        else:
            path, _ = page_defined(commit, unit, name)
            files = [path]
            _, old = page_defined(base, unit, name)
            if path in changed:
                level = "file"
            elif page_imports(commit, path) & set(changed):
                level = "module"
            elif any(p.startswith("client/") for p in changed):
                level = "package"
            else:
                level = "none"
        out.writerow([r["work"], r["at"], commit[:10], unit, name, int(bool(old)), level, reads,
                      len(failed_works[(unit, name)]), r["ran_fast_before"], len(changed), " ".join(files)])


LEVELS = ["file", "module", "unit", "package", "deps", "none"]

# The paths outside `crates/` that each crate's sources and tests read, by its directory: each top-level entry its files
# name as `../../<entry>` (`git grep -o -E '\.\./\.\./[A-Za-z_.-]+' -- crates/<dir>`), leaving out other crates, the
# root alone and names of no file.
READS = {
    "carry": [".config/", ".github/", "docs/", "flow/", "install.sample.toml", "runner/", "wf-agents.toml"],
    "claude": ["flow/"],
    "context": ["flow/"],
    "driver": ["flow/"],
    "engine": ["flow/"],
    "flow": ["flow/"],
    "service": ["flow/"],
    "store": ["db/"],
    "web": ["client/", "flow/"],
    "wf-agents": ["flow/"],
}


def flaky(unit, name):
    """The tests commit b438e3355 (#593) made wait for what they need, as flaky: the host's tests of carry, the gate's
    and the console's browser tests."""
    return (unit == "carry::gate" or (unit == "carry" and name.startswith("host::github::tests::"))
            or (unit.startswith("src/console/") and unit.endswith(".browser.test.tsx")))


def summary(path):
    """Per check with a failed test: the widest level a test that failed and is not flaky needed, and how many checks
    each level would have caught whole."""
    rows = list(csv.DictReader(open(path)))
    checks = collections.defaultdict(list)
    for r in rows:
        checks[(int(r["work"]), int(r["at"]))].append(r)
    needed = {}
    print("| work | at | failed | flaky | widest level of the others | levels of the others |")
    print("|---|---|---|---|---|---|")
    for key in sorted(checks):
        rs = checks[key]
        others = [r for r in rs if not flaky(r["unit"], r["name"])]
        levels = collections.Counter(r["level"] + ("" if r["old"] == "1" else " (new)") for r in others)
        widest = max((LEVELS.index(r["level"]) for r in others), default=None)
        needed[key] = widest
        print(f"| {key[0]} | {key[1]} | {len(rs)} | {len(rs) - len(others)} | "
              f"{'only flaky' if widest is None else LEVELS[widest]} | "
              f"{', '.join(f'{k} {v}' for k, v in sorted(levels.items()))} |")
    real = [k for k, w in needed.items() if w is not None]
    print()
    print(f"Checks with a failed test: {len(checks)}; with only flaky ones: {len(checks) - len(real)}.")
    for i, level in enumerate(LEVELS[:-1]):
        caught = [k for k in real if needed[k] <= i]
        print(f"- up to `{level}`: {len(caught)} of {len(real)} checks caught whole, in "
              f"{len({k[0] for k in caught})} works")
    for level in ("unit", "package", "deps"):
        i = LEVELS.index(level)
        caught = [k for k in real if all(LEVELS.index(r["level"]) <= i or r["reads"] == "1"
                                         for r in checks[k] if not flaky(r["unit"], r["name"]))]
        print(f"- up to `{level}`, or the crate reads a path the change touches: {len(caught)} of {len(real)} "
              f"checks caught whole, in {len({k[0] for k in caught})} works")


TEST_ATTR = re.compile(r"#\[(?:tokio::)?test\b")


def batch(commit, paths):
    """The text of each path at the commit, read by one `git cat-file --batch`."""
    if not paths:
        return {}
    stdin = "".join(f"{commit}:{p}\n" for p in paths)
    out = subprocess.run(["git", "cat-file", "--batch"], input=stdin.encode(), capture_output=True, check=True).stdout
    texts, i = {}, 0
    for p in paths:
        nl = out.index(b"\n", i)
        header = out[i:nl].decode()
        i = nl + 1
        if header.endswith("missing"):
            continue
        size = int(header.split()[2])
        texts[p] = out[i:i + size].decode(errors="replace")
        i += size + 1
    return texts


def rust_units(commit, names):
    """Each nextest unit of the workspace at the commit, by crate directory: (unit, kind, the paths it is built of)."""
    files = git("ls-tree", "-r", "--name-only", commit, "--", "crates/").split()
    units = collections.defaultdict(list)
    for pkg, d in names.items():
        src, tests = f"crates/{d}/src/", f"crates/{d}/tests/"
        if f"{src}lib.rs" in files:
            units[d].append((pkg, "lib"))
        if f"{src}main.rs" in files:
            units[d].append((f"{pkg}::bin/{pkg}", "lib"))
        for f in files:
            if f.startswith(f"{src}bin/") and f.endswith(".rs") and f.count("/") == 4:
                units[d].append((f"{pkg}::bin/{f.rsplit('/', 1)[1][:-3]}", "lib"))
            if f.startswith(tests):
                rest = f[len(tests):]
                if "/" not in rest and rest.endswith(".rs"):
                    units[d].append((f"{pkg}::{rest[:-3]}", ("test", rest[:-3])))
                elif rest.endswith("/main.rs") and rest.count("/") == 1:
                    units[d].append((f"{pkg}::{rest.split('/')[0]}", ("test", rest.split("/")[0])))
    return units, files


def cost(n):
    """For each of the last `n` merges on main, the tests each level selects and their time, worked out from the
    times of the units in `unit-times.csv` (the tests of a unit taken as alike for the levels `file` and `module`)."""
    times = {r["unit"]: (int(r["tests"]), int(r["total_ms"])) for r in csv.DictReader(open(HERE / "unit-times.csv"))}
    merges = git("log", "--first-parent", "--format=%H %s", f"-{n}", MAIN).splitlines()
    out = csv.writer(sys.stdout)
    out.writerow(["commit", "subject", "changed", "level", "tests", "seconds"])
    for line in merges:
        commit, subject = line.split(" ", 1)
        parent = commit + "^"
        changed = [p for p in git("diff", "--name-only", "--no-renames", parent, commit).splitlines() if p]
        names, deps = packages(commit)
        units, files = rust_units(commit, names)
        all_units = {u for d in units for u, _ in units[d]}
        page_files = [f for f in git("ls-tree", "-r", "--name-only", commit, "--", "client/").split()
                      if re.search(r"\.(ts|tsx)$", f) and "/node_modules/" not in f]
        page_tests = [f for f in page_files if re.search(r"\.test\.tsx?$", f)]
        chosen = {lvl: collections.Counter() for lvl in LEVELS[:-1]}

        def whole(level, unit):
            if unit in times:
                chosen[level][unit] = times[unit][0]

        def part(level, unit, count):
            if unit in times and count:
                chosen[level][unit] = min(times[unit][0], chosen[level][unit] + count)

        rs_changed = [p for p in changed if p.endswith(".rs")]
        texts = batch(commit, sorted({f for f in files if f.endswith(".rs")}))
        rdeps = {d: {e for e in names.values() if d == e or d in closure(deps, e)} for d in names.values()}
        for p in changed:
            m = re.match(r"crates/([^/]+)/", p)
            if m and m.group(1) in units:
                d = m.group(1)
                mine = units[d]
                kind, module = module_of(p, d)
                own = [u for u, k in mine if k == kind] if kind else []
                if p in rs_changed and own:
                    for u in own:
                        part("file", u, len(TEST_ATTR.findall(texts.get(p, ""))))
                        if module is None:
                            whole("module", u)
                        else:
                            stem = p[:-3]
                            stem = stem[:-4] if stem.endswith("/mod") else stem
                            count = sum(len(TEST_ATTR.findall(t)) for f, t in texts.items()
                                        if f == p or f.startswith(stem + "/"))
                            part("module", u, count)
                for u in (own or [u for u, k in mine if k != "lib"] if p.startswith(f"crates/{d}/tests/")
                          else own or [u for u, _ in mine]):
                    whole("unit", u)
                for u, _ in mine:
                    whole("package", u)
                for e in rdeps[d]:
                    for u, _ in units.get(e, []):
                        whole("deps", u)
            elif p in ("Cargo.toml", "Cargo.lock"):
                for u in all_units:
                    whole("deps", u)
        page_changed = [p for p in changed if p.startswith("client/")]
        if page_changed:
            page_texts = batch(commit, page_files)
            imports = collections.defaultdict(set)
            fileset = set(page_files) | set(git("ls-tree", "-r", "--name-only", commit, "--", "client/").split())
            for f, t in page_texts.items():
                for spec in IMPORT.findall(t):
                    parts = []
                    for part_ in str(pathlib.PurePosixPath(f).parent / spec).split("/"):
                        if part_ == "..":
                            parts.pop()
                        elif part_ != ".":
                            parts.append(part_)
                    target = "/".join(parts)
                    for cand in [target] + [target + e for e in (".ts", ".tsx", ".css", "/index.ts", "/index.tsx")]:
                        if cand in fileset:
                            imports[cand].add(f)
                            break
            reached, todo = set(page_changed), list(page_changed)
            while todo:
                for g in imports[todo.pop()]:
                    if g not in reached:
                        reached.add(g)
                        todo.append(g)
            for t in page_tests:
                unit = t[len("client/"):]
                if t in page_changed:
                    whole("file", unit)
                if t in reached:
                    whole("module", unit)
                whole("unit", unit) if t in reached else None
                whole("package", unit)
                whole("deps", unit)
        read = collections.Counter()
        for d, entries in READS.items():
            if any(under(p, entries) for p in changed):
                for u, _ in units.get(d, []):
                    if u in times:
                        read[u] = times[u][0]
        for level in ("unit", "package", "deps"):
            merged = collections.Counter(chosen[level])
            for u, c in read.items():
                merged[u] = max(merged[u], c)
            chosen[level + "+reads"] = merged
        for level in LEVELS[:-1] + ["unit+reads", "package+reads", "deps+reads"]:
            tests = sum(chosen[level].values())
            ms = sum(times[u][1] * c / times[u][0] for u, c in chosen[level].items())
            out.writerow([commit[:10], subject[:60], len(changed), level, tests, round(ms / 1000, 1)])


def cost_summary(path):
    rows = list(csv.DictReader(open(path)))
    merges = len({r["commit"] for r in rows})
    print(f"{merges} merges on main.")
    print()
    print("| level | merges that run nothing | tests, median | serial s, median | serial s, mean | serial s, 90th "
          "| serial s, most | merges over 600 s |")
    print("|---|---|---|---|---|---|---|---|")
    for level in LEVELS[:-1] + ["unit+reads", "package+reads", "deps+reads"]:
        rs = [r for r in rows if r["level"] == level]
        secs = sorted(float(r["seconds"]) for r in rs)
        tests = sorted(int(r["tests"]) for r in rs)
        pick = lambda xs, q: xs[min(len(xs) - 1, int(q * len(xs)))]
        print(f"| {level} | {sum(1 for r in rs if int(r['tests']) == 0)} | {pick(tests, 0.5)} | {pick(secs, 0.5)} | "
              f"{round(sum(secs) / len(secs), 1)} | {pick(secs, 0.9)} | {secs[-1]} | {sum(1 for s in secs if s > 600)} |")


if __name__ == "__main__":
    if sys.argv[1:2] == ["summary"]:
        summary(sys.argv[2])
    elif sys.argv[1:2] == ["cost"]:
        cost(int(sys.argv[2]))
    elif sys.argv[1:2] == ["cost-summary"]:
        cost_summary(sys.argv[2])
    else:
        main()
