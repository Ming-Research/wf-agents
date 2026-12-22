#!/usr/bin/env -S python3 -I
"""Answers the lint of one request of a fast check: it runs, of wf-agents' lint, only what the work's change needs, and
says where its time went. It carries out principle 1 of `docs/fast-checks.md` for the lint, as `ci/fast_rust_tests.py`
does for the Rust tests.

    fast_lint.py [--base COMMIT] [--root DIR] [--results DIR]
    fast_lint.py --page-for CRATE... [--root DIR]

    --base COMMIT  a commit whose lint passed whole, such as the commit of the main branch the work's directory was
                   made from; the lint then checks only what differs from it. Without it, every step checks everything,
                   and the first line says so
    --root DIR     the checkout; by default the directory above the one that holds this file
    --results DIR  the directory the file of each step's seconds, `lint.seconds.csv`, is written to; it is made where
                   missing
    --page-for     builds the page alone, where one of the crates named uses the crate that carries it, by the rule
                   step 5 builds it by, so that what builds those crates' tests has the page it needs; nothing else

What the change is. The change is every file that differs between COMMIT and the checkout as it stands: what `git diff
--name-only COMMIT` lists, and the files git does not track and does not ignore, less what the builds write in Cargo's
target directory. It needs no network and nothing of the engine. A finding in a file the change did not touch was there
at COMMIT too, where the whole lint passed, so it is not looked for. A fault that the change makes in a file it did not
touch is the one thing this leaves out; the steps below say where that can happen and what catches it.

The steps, in the order they run. Every step runs, whatever the one before it found, so that one request shows every
finding. A step that does not run says why, in one line. The seconds are single-thread seconds measured on wf-agents'
build machine on 1 December 2026, in a work's directory where the lint had passed once.

1. Format: `rustfmt --check` on each Rust file of a crate the change touched, with the crate's edition, as `cargo fmt`
   gives it. rustfmt also reads the modules a file declares, as `cargo fmt` does, and says a difference in a module
   once where it read the module twice. Where a configuration of rustfmt or the toolchain changed, `cargo fmt --all
   --check`. Two files: 0.06 seconds, where `cargo fmt --all --check` takes 1.6.
2. Citations: `docs/check_citations.py`, read as a module, on each file the change touched that the check reads. A
   citation in another file can only break where a document lost a paragraph or was removed; then every file is read
   (0.9 seconds). Otherwise 0.01.
3. Page lint: eslint, with the options of `npm run lint`, on each file of `client/` the change touched; eslint's own
   configuration says which of them it reads (`--no-warn-ignored`). Each rule of the page's configuration judges one
   file alone. Where eslint's configuration or the page's packages changed, every file. One file: 0.7 seconds, nearly
   all of it eslint's start, where `npm run lint` takes 5.1.
4. Page types: `tsc -b`, as `npm run typecheck` runs it, on the page's two projects: its sources
   (`client/tsconfig.sources.json`), which emits only its declarations, and its tests with the files that build and
   serve it (`client/tsconfig.tests.json`, whose `include` says which files they are), which refers to the sources' and
   reads their declarations, not the sources. Where only sources changed, the sources' project is built; where a file of
   the tests' project changed, the tests' project, which builds the sources' first where their declarations are not
   current; where the page's packages or a tsconfig changed, both. tsc builds again only what the change reaches, from
   what it kept: each project's record and the sources' declarations, which the lint keeps in its own directory (below)
   by a configuration of each project it writes there, extending the repository's. A type error that a change of the
   sources makes in a test is left to the full check before the merge, as a fault that a change of a crate makes in a
   crate above it is (step 5). A source changed: 1.7 to 2.0 seconds, where the page as one project took 5.9 to 6.9; a
   test changed: 2.3 to 2.5, where it took 2.9 to 3.2. With nothing kept, as in the first request of a directory made
   from main's, a source changed costs 6.0 to 6.5 and a test 9.1 to 10.4. Both projects with nothing kept, as
   `npm run typecheck` checks them: 9.7 to 11.0, where the page as one project took 8.4 to 9.7: the two projects'
   checks take 0.9 to 1.3 seconds more than the one's, and writing the declarations 0.2 to 0.3.
5. Clippy: `cargo clippy --all-targets --keep-going -- -D warnings`, as the lint job runs it,
   on each crate that holds a file that changed since that crate's lint last passed in this
   directory, or since the base where it has not passed here. Where a file every crate's check reads changed in that
   time (the workspace's manifest or lock, the toolchain, clippy's or Cargo's configuration), the crate is checked too;
   where that makes every crate, the whole workspace. A crate above a changed crate is not checked, nor is a crate the
   work changed in an earlier request whose lint passed, though a crate it uses changed since: a change of a crate's
   interface can make an error or a lint in a crate that uses it, which the full check before the merge catches. Of the
   lint's red answers to fast checks before 1 December 2026, 182 named the place of a finding; 3 of them named a crate
   the work had not changed. Checking every crate above costs most where the change is lowest: after a private function
   added to the lowest crate, clippy of that crate took 0.9 to 1.1 seconds, and of the crates above it 13 to 14 more;
   and after a line of the lowest crate changed in a work that had changed the largest crate before, clippy of the two
   took 8.0 to 9.0 seconds, where of the lowest alone 1.1 to 1.5. Where a crate checked uses the crate `page`, which
   carries the built page, the page is built first (`npm run build`, 27 seconds), unless `client/dist` was built from
   the sources as they are, by the stamp `crates/page/build.rs` checks. A crate that does not use `page` needs no page.

The page's steps run the tools in `client/node_modules` with node, as the scripts of `client/package.json` run them; the
test of this file holds those scripts to the options used here. They need the packages installed from the lock
(`npm ci`). The records of tsc and eslint, and the page's declarations, are kept in `<target directory>/fast-lint/`,
which a work's directory keeps from one request to the next and does not share. So is what each of the page's steps last
passed on: the base, the command, the changed files of `client/` the step reads as they were, and node and the packages.
A page step given the same again does not run, as eslint takes 0.6 seconds to find that nothing changed, and `tsc -b`
0.1; the format and citations steps find it in 0.06 each, and are run. Clippy keeps there, for each crate whose lint
passed, the base, the command and the commit the checkout stood at, where the crate's files and the files every crate's
check reads were as that commit holds them. A record is dropped where the base or the command differ, or where its
commit is no longer in the history of the checkout, as when a work is moved onto a new main; the crate is then measured
from the base. A failed clippy writes no record. A directory made again from main's starts with none, as main's build
keeps none.

How the time is counted. Every time is single-thread seconds: the processor time of this tool and of every program it
waited for, taken from the operating system as each step ends. The table at the end gives each step's seconds, and the
tool's own start, finding of the change and report; the rows add up to the total.

The seconds file. With `--results` the tool writes `lint.seconds.csv`, which the engine reads to judge each step by the
history of the same step: the header `command,step,unit,seconds`, then a row for each step that ran and for the tool's
start and report, the format's with the unit `whole` or `changed` for what it checked and the others with none, so
that the rows add up to the total the table gives.

The status file. With `--results` the tool also writes `lint.status.csv`, with the header `command,step,unit,status` and a
row for each row of the seconds file, in its order: `failed` for a step that exited with other than 0, as one that found a
fault, and `ok` for the others. The engine counts the seconds of a step the file says ended well even where the job
failed, and leaves out those of a step that did not.

It exits with 0 when every step that ran passed, with 1 when one found a fault, and with 2 when it could not run, saying
why. It needs Python 3.11 or later (`tomllib`), git, and the tools each step that runs uses.
"""

import argparse
import contextlib
import hashlib
import importlib.util
import json
import os
import re
import resource
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

# The files at the workspace's root that every crate's check reads.
CLIPPY_WHOLE = {"Cargo.toml", "Cargo.lock", "clippy.toml", ".clippy.toml", "rust-toolchain", "rust-toolchain.toml"}
# Clippy's command, as the lint job runs it, before and after the crates it is given.
CLIPPY = ["cargo", "clippy", "--locked", "--keep-going", "--all-targets"]
CLIPPY_LINTS = ["--", "-D", "warnings"]
# The files that change how rustfmt formats every file: its configuration anywhere, and the toolchain at the root.
FORMAT_WHOLE_NAMES = {"rustfmt.toml", ".rustfmt.toml"}
FORMAT_WHOLE_ROOT = {"rust-toolchain", "rust-toolchain.toml"}
# The page's directory, and the crate whose build carries the page's build (`crates/page/build.rs`).
PAGE = "client"
PAGE_CRATE = "page"
# The page's two type-check projects, by the configuration each is read from in `client/`: the sources, which emits
# only its declarations, and the tests with the files that build and serve the page, which refers to the sources' and
# whose `include` tells its files from the sources'.
SOURCES_PROJECT = "tsconfig.sources.json"
TESTS_PROJECT = "tsconfig.tests.json"
# The scripts of `client/package.json` that the page's steps stand for, held equal to the file by the test.
SCRIPTS = {
    "typecheck": f"tsc -b {TESTS_PROJECT}",
    "lint": "eslint . --max-warnings 0",
    "build": "vite build",
}
# The files of the page that change what eslint says of every file: its configuration and the packages.
ESLINT_WHOLE = {"package.json", "package-lock.json"}
# The stamp `npm run build` writes beside the page's files (`crates/page/build_support/stamp.rs`).
STAMP = "source.sha256"


class Failure(Exception):
    """Why the tool could not run, said as it is printed."""


# ---- The workspace ---------------------------------------------------------------------------------------------------


def read_toml(path: Path) -> dict:
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as why:
        raise Failure(f"{path} cannot be read: {why}")


class Member:
    """A crate of the workspace: its name, its directory from the root, its edition, and the crates of the workspace it
    uses, as a normal, build or dev dependency."""

    def __init__(self, name: str, directory: str, edition: str, uses: set):
        self.name, self.directory, self.edition, self.uses = name, directory, edition, uses


def read_members(root: Path) -> dict:
    """The workspace's members by name, from the manifests."""
    manifest = read_toml(root / "Cargo.toml")
    workspace = manifest.get("workspace", {})
    excluded = {(root / e).resolve() for e in workspace.get("exclude", [])}
    shared = workspace.get("dependencies", {})
    directories = [root] if "package" in manifest else []
    for pattern in workspace.get("members", []):
        for directory in sorted(root.glob(pattern)):
            if (directory / "Cargo.toml").is_file() and directory.resolve() not in excluded and directory not in directories:
                directories.append(directory)
    manifests = {d.resolve(): (d, read_toml(d / "Cargo.toml") if d != root else manifest) for d in directories}
    names = {resolved: m.get("package", {}).get("name") for resolved, (_, m) in manifests.items()}
    members = {}
    for resolved, (directory, m) in manifests.items():
        package = m.get("package", {})
        edition = package.get("edition", "2015")
        if isinstance(edition, dict):
            edition = workspace.get("package", {}).get("edition", "2015")
        tables = [m]
        tables += [t for t in m.get("target", {}).values() if isinstance(t, dict)]
        uses = set()
        for table in tables:
            for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
                for key, spec in table.get(kind, {}).items():
                    if not isinstance(spec, dict):
                        continue
                    if "path" in spec:
                        path = (directory / spec["path"]).resolve()
                    elif spec.get("workspace") and isinstance(shared.get(key), dict) and "path" in shared[key]:
                        path = (root / shared[key]["path"]).resolve()
                    else:
                        continue
                    if path in names:
                        uses.add(names[path])
        relative = directory.relative_to(root).as_posix()
        members[package["name"]] = Member(package["name"], "" if relative == "." else relative, edition, uses)
    return members


def member_of(path: str, members: dict):
    """The member whose directory holds `path`, the deepest where several do; none where no member's does."""
    best = None
    for member in members.values():
        if member.directory and (path + "/").startswith(member.directory + "/"):
            if best is None or len(member.directory) > len(best.directory):
                best = member
    return best


def used_by(chosen: set, members: dict) -> set:
    """The members `chosen` use, directly or through others, with `chosen` itself."""
    seen, stack = set(chosen), list(chosen)
    while stack:
        for used in members[stack.pop()].uses:
            if used in members and used not in seen:
                seen.add(used)
                stack.append(used)
    return seen


def target_directory(root: Path, environ: dict) -> Path:
    """Cargo's target directory: the environment's, else the root's configuration file's, else `target`."""
    for variable in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"):
        if environ.get(variable):
            return root / environ[variable]
    for name in ("config.toml", "config"):
        config = root / ".cargo" / name
        if config.is_file():
            directory = read_toml(config).get("build", {}).get("target-dir")
            if directory:
                return root / directory
    return root / "target"


# ---- The change ------------------------------------------------------------------------------------------------------


def git(root: Path, *args) -> bytes:
    # No optional lock: a look at the checkout writes nothing into it.
    environ = dict(os.environ, GIT_OPTIONAL_LOCKS="0")
    done = subprocess.run(["git", "-C", str(root), *args], capture_output=True, env=environ)
    if done.returncode != 0:
        raise Failure(f"`git {' '.join(args)}` failed: {done.stderr.decode(errors='replace').strip()}")
    return done.stdout


def changed_files(root: Path, base: str, built: Path) -> list:
    """Every file, from the root, that differs between `base` and the checkout as it stands, removed ones too, and
    every file git neither tracks nor ignores, but those in Cargo's target directory `built`, which the builds write."""
    try:
        git(root, "rev-parse", "--verify", "--quiet", f"{base}^{{tree}}")
    except Failure:
        raise Failure(f"{base} is no commit of the checkout at {root}")
    tracked = git(root, "diff", "--name-only", "--no-renames", "-z", base, "--").split(b"\0")
    untracked = git(root, "ls-files", "--others", "--exclude-standard", "-z").split(b"\0")
    paths = {p.decode("utf-8", "surrogateescape") for p in tracked + untracked if p}
    try:
        inside = built.resolve().relative_to(root.resolve()).as_posix() + "/"
    except ValueError:
        inside = None
    return sorted(p for p in paths if inside is None or not p.startswith(inside))


# ---- What each step does ---------------------------------------------------------------------------------------------


class Step:
    """One step of the lint: what it runs and on what, or why it does not run."""

    def __init__(self, name: str, *, argv=None, cwd=".", what="", skipped="", environ=None, before=None, call=None,
                 said=None, unit=""):
        self.name, self.argv, self.cwd, self.what, self.skipped = name, argv, cwd, what, skipped
        # What the seconds of the step are told apart by, beside its name, where the same step does work of unlike size.
        self.unit = unit
        # What the step's programs printed, as the report shows it.
        self.said = said or (lambda text: text)
        # Where the step keeps what it last passed on, and what it is given now; set for the page's steps.
        self.record, self.inputs = None, None
        # The changed files of the page the step reads, for a page's step; the crates it checks, for clippy.
        self.reads, self.crates = [], set()
        self.environ = environ or {}
        # A step run before this one where it is needed (the page's build), a step done in this process, and what is
        # done after the step passed (clippy keeps what passed).
        self.before, self.call, self.after = before, call, None


def plural(n: int, one: str) -> str:
    return f"{n} {one}" if n == 1 else f"{n} {one}s"


def plan_format(change, root: Path, members: dict) -> Step:
    whole = ["cargo", "fmt", "--all", "--check"]
    if change is None:
        return Step("Format", argv=whole, what="every crate", unit="whole")
    touched = [p for p in change if Path(p).name in FORMAT_WHOLE_NAMES] + [p for p in change if p in FORMAT_WHOLE_ROOT]
    if touched:
        return Step("Format", argv=whole, what=f"every crate, as {touched[0]} changed", unit="whole")
    by_edition = {}
    for path in change:
        member = member_of(path, members)
        if path.endswith(".rs") and member is not None and (root / path).is_file():
            by_edition.setdefault(member.edition, []).append(path)
    if not by_edition:
        return Step("Format", skipped="no Rust file of a crate changed")
    files = [f for paths in by_edition.values() for f in paths]
    if len(by_edition) == 1:
        edition, paths = next(iter(by_edition.items()))
        argv = ["rustfmt", "--check", "--edition", edition, "--", *paths]
        return Step("Format", argv=argv, what=plural(len(files), "file"), said=once_each, unit="changed")
    # Files of crates of several editions: one run for each edition, one after another.
    runs = [["rustfmt", "--check", "--edition", e, "--", *paths] for e, paths in sorted(by_edition.items())]
    return Step("Format", argv=runs, what=plural(len(files), "file"), said=once_each, unit="changed")


def once_each(text: str) -> str:
    """rustfmt's report with each difference once: given a file and a module the file declares, it checks the module
    twice, and says each of its differences twice."""
    blocks, seen = [], set()
    for block in re.split(r"(?m)^(?=Diff in )", text):
        if block not in seen or not block.startswith("Diff in "):
            seen.add(block)
            blocks.append(block)
    return "".join(blocks)


def plan_citations(change, root: Path, check, base_text) -> Step:
    """`check` is the module `docs/check_citations.py`; `base_text(path)` gives a file's text at the base, none where it
    has none."""
    if change is None:
        return Step("Citations", call=lambda: check.faults(root), what="every file")
    for path in change:
        if path == "docs/check_citations.py":
            return Step("Citations", call=lambda: check.faults(root), what=f"every file, as {path} changed")
        if path.startswith("docs/") and path.count("/") == 1 and path.endswith(".md"):
            before = base_text(path)
            if before is None:
                continue
            now = root / path
            if not now.is_file():
                return Step("Citations", call=lambda: check.faults(root), what=f"every file, as {path} was removed")
            lost = check.paragraph_numbers(before) - check.paragraph_numbers(now.read_text(encoding="utf-8"))
            if lost:
                return Step(
                    "Citations",
                    call=lambda: check.faults(root),
                    what=f"every file, as {path} lost paragraph {', '.join(map(str, sorted(lost)))}",
                )
    read = [
        p
        for p in change
        if (Path(p).suffix in check.COMMENT_MARKS or p.endswith(".md"))
        and not check.SKIPPED_DIRS & set(Path(p).parts)
        and (root / p).is_file()
    ]
    if not read:
        return Step("Citations", skipped="no file the check reads changed")
    return Step("Citations", call=lambda: check.faults(root, read), what=plural(len(read), "file"))


def page_tool(root: Path, package: str, entry: str) -> list:
    path = root / PAGE / "node_modules" / package / entry
    if not path.is_file():
        raise Failure(f"{path.relative_to(root)} is missing: install the page's packages with `npm ci` in {PAGE}/")
    node = shutil.which("node")
    if node is None:
        raise Failure("node is not on the PATH")
    return [node, str(path)]


def plan_page_lint(change, root: Path, cache: Path) -> Step:
    def argv(targets):
        options = ["--max-warnings", "0", "--cache", "--cache-strategy", "content", "--cache-location"]
        options += [str(cache / "eslintcache"), "--no-warn-ignored"]
        return page_tool(root, "eslint", "bin/eslint.js") + options + targets

    if change is None:
        return Step("Page lint", argv=argv(["."]), cwd=PAGE, what="every file of the page")
    page = [p[len(PAGE) + 1 :] for p in change if p.startswith(PAGE + "/")]
    whole = [p for p in page if p in ESLINT_WHOLE or p.startswith("eslint.config.")]
    if whole:
        return Step("Page lint", argv=argv(["."]), cwd=PAGE, what=f"every file of the page, as {PAGE}/{whole[0]} changed")
    files = [p for p in page if (root / PAGE / p).is_file()]
    if not files:
        return Step("Page lint", skipped=f"no file of {PAGE}/ changed")
    step = Step("Page lint", argv=argv(files), cwd=PAGE, what=plural(len(files), "file"))
    step.reads = [f"{PAGE}/{p}" for p in page]
    return step


def include_pattern(entry: str):
    """The paths, from the directory of a tsconfig, that an entry of its `include` names, as a regular expression: `**/`
    is any directories, `*` and `?` stand within one name, and an entry whose last part has neither a wildcard nor an
    extension names every file under that directory, as tsc reads it."""
    parts = entry.strip("/").removeprefix("./").split("/")
    pattern = ""
    for i, part in enumerate(parts):
        if part == "**":
            pattern += "(?:[^/]+/)*"
            continue
        pattern += re.escape(part).replace(r"\*", "[^/]*").replace(r"\?", "[^/]")
        if i < len(parts) - 1:
            pattern += "/"
    if not re.search(r"[*?.]", parts[-1]):
        pattern += "/.+"
    return re.compile(pattern + "$")


def tests_project_files(root: Path):
    """Whether a path of `client/` is one of the tests' type-check project's own files, by its `include`."""
    path = root / PAGE / TESTS_PROJECT
    try:
        include = json.loads(path.read_text(encoding="utf-8"))["include"]
    except (OSError, UnicodeDecodeError, ValueError, KeyError, TypeError) as why:
        raise Failure(f"{PAGE}/{TESTS_PROJECT} gives no list of the files it includes: {why}")
    if not isinstance(include, list) or not all(isinstance(entry, str) for entry in include):
        raise Failure(f"{PAGE}/{TESTS_PROJECT}: `include` is not a list of paths")
    patterns = [include_pattern(entry) for entry in include]
    return lambda p: any(pattern.match(p) for pattern in patterns)


def page_projects(root: Path, cache: Path) -> dict:
    """The page's two projects as the lint builds them: a configuration of each in `cache`, which extends the
    repository's and sends what tsc keeps (the sources' declarations and each project's record) into `cache`, so that
    nothing is written in `client/`, whose `node_modules` a work's directory links from main's. The tests' configuration
    refers to the sources' one here, as a reference is not taken from the configuration extended. tsc looks for the
    packages of types a configuration names (`types`) from the configuration's own directory, so each names the page's
    packages as where to look (`typeRoots`). A file is written only where its text changed: `tsc -b` builds again a
    project whose configuration is newer than its record."""
    client = os.path.relpath(root / PAGE, cache)
    roots = [f"{client}/node_modules/@types", f"{client}/node_modules"]
    texts = {
        SOURCES_PROJECT: {
            "extends": f"{client}/{SOURCES_PROJECT}",
            "compilerOptions": {
                "typeRoots": roots,
                "outDir": "page-types/sources",
                "tsBuildInfoFile": "page-types/sources.tsbuildinfo",
            },
        },
        TESTS_PROJECT: {
            "extends": f"{client}/{TESTS_PROJECT}",
            "compilerOptions": {"typeRoots": roots, "tsBuildInfoFile": "page-types/tests.tsbuildinfo"},
            "references": [{"path": f"./{SOURCES_PROJECT}"}],
        },
    }
    cache.mkdir(parents=True, exist_ok=True)
    made = {}
    for name, config in texts.items():
        path = cache / name
        text = json.dumps(config, indent=2) + "\n"
        if read_record(path) != text:
            path.write_text(text, encoding="utf-8")
        made[name] = path
    return made


def plan_page_types(change, root: Path, cache: Path) -> Step:
    """The type check of the page by `tsc -b`: of the sources' project where only sources changed, and of the tests'
    project, which builds the sources' first where they are not current, where a file of the tests' project changed."""
    if change is None:
        project, what = TESTS_PROJECT, "the sources' and the tests' projects"
        page = []
    else:
        page = [p[len(PAGE) + 1 :] for p in change if p.startswith(PAGE + "/")]
        if not page:
            return Step("Page types", skipped=f"no file of {PAGE}/ changed")
        whole = [p for p in page if p in ESLINT_WHOLE or re.fullmatch(r"tsconfig[^/]*\.json", p)]
        of_tests = tests_project_files(root)
        tests = [p for p in page if of_tests(p)]
        if whole:
            project, what = TESTS_PROJECT, f"the sources' and the tests' projects, as {PAGE}/{whole[0]} changed"
        elif tests:
            project, what = TESTS_PROJECT, f"the tests' project, as {plural(len(tests), 'file')} of it changed"
        else:
            project, what = SOURCES_PROJECT, f"the sources' project, as {plural(len(page), 'file')} of it changed"
    config = page_projects(root, cache)[project]
    step = Step("Page types", argv=page_tool(root, "typescript", "bin/tsc") + ["-b", str(config)], cwd=PAGE, what=what)
    step.reads = [f"{PAGE}/{p}" for p in page]
    return step


def plan_clippy(change, root: Path, members: dict, since=None) -> Step:
    """Clippy of the crates that changed. `since` holds, for each crate whose lint passed in this directory, the files
    that changed since; a crate not in it is measured from the base, by `change`."""
    shared = None
    if change is None:
        chosen = set(members)
    else:
        since = since or {}
        owners = {}
        chosen = set()
        for name in members:
            for path in since.get(name, change):
                if path in CLIPPY_WHOLE or path.startswith(".cargo/"):
                    chosen.add(name)
                    shared = shared or path
                    break
                if path not in owners:
                    member = member_of(path, members)
                    owners[path] = member.name if member is not None else None
                if owners[path] == name:
                    chosen.add(name)
                    break
        if not chosen:
            shared_files = any(p in CLIPPY_WHOLE or p.startswith(".cargo/") for p in change)
            if shared_files or any(member_of(p, members) is not None for p in change):
                return Step("Clippy", skipped="no crate changed since its lint last passed in this directory")
            return Step("Clippy", skipped="no file of a crate changed")
    if chosen == set(members):
        argv = CLIPPY + ["--workspace"] + CLIPPY_LINTS
        what = f"every crate, as {shared} changed" if shared else "every crate"
    else:
        argv = CLIPPY + [a for name in sorted(chosen) for a in ("-p", name)] + CLIPPY_LINTS
        what = ", ".join(sorted(chosen))
    # Where no crate has the name, a crate that carries the page says so as it is checked: its build fails.
    before = plan_page_build(root) if PAGE_CRATE in used_by(chosen & set(members), members) else None
    step = Step("Clippy", argv=argv, what=what, before=before)
    step.crates = chosen
    return step


# ---- What clippy last passed on --------------------------------------------------------------------------------------


def clippy_record(cache: Path, name: str) -> Path:
    return cache / "passed" / "clippy" / name


def clippy_command() -> str:
    return " ".join(CLIPPY + CLIPPY_LINTS)


def in_history(root: Path, commit: str, head: str) -> bool:
    environ = dict(os.environ, GIT_OPTIONAL_LOCKS="0")
    done = subprocess.run(
        ["git", "-C", str(root), "merge-base", "--is-ancestor", commit, head], capture_output=True, env=environ
    )
    return done.returncode == 0


def clippy_since(root: Path, base: str, members: dict, cache: Path, built: Path) -> dict:
    """For each crate whose lint passed in this directory, by a record of this base and command whose commit is in the
    history of the checkout, the files that changed since that commit (`changed_files`)."""
    head = git(root, "rev-parse", "HEAD").decode().strip()
    from_commit, since = {}, {}
    for name in members:
        try:
            record = json.loads(clippy_record(cache, name).read_text(encoding="utf-8"))
        except (OSError, UnicodeDecodeError, ValueError):
            continue
        if not isinstance(record, dict) or record.get("base") != base or record.get("command") != clippy_command():
            continue
        commit = record.get("commit")
        if not isinstance(commit, str) or not re.fullmatch(r"[0-9a-f]{40}", commit):
            continue
        if commit not in from_commit:
            from_commit[commit] = changed_files(root, commit, built) if in_history(root, commit, head) else None
        if from_commit[commit] is not None:
            since[name] = from_commit[commit]
    return since


def keep_clippy_passes(root: Path, base: str, crates: set, members: dict, cache: Path, built: Path):
    """Records, for each crate of `crates`, whose lint passed, the commit the checkout stands at, where the crate's
    files and the files every crate's check reads are as that commit holds them; a crate with a file that differs keeps
    the record it had, so that the next request checks it again."""
    head = git(root, "rev-parse", "HEAD").decode().strip()
    differs = changed_files(root, "HEAD", built)
    if any(p in CLIPPY_WHOLE or p.startswith(".cargo/") for p in differs):
        return
    held = {m.name for m in (member_of(p, members) for p in differs) if m is not None}
    for name in sorted(crates - held):
        path = clippy_record(cache, name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({"base": base, "command": clippy_command(), "commit": head}), encoding="utf-8")


def page_stamp_holds(root: Path) -> str:
    """Why `client/dist` is not the build of the page's sources as they are, by the stamp the page's crate checks; empty
    where it is."""
    dist = root / PAGE / "dist"
    if not (dist / "index.html").is_file():
        return f"{PAGE}/dist has no index.html"
    try:
        stamp = (dist / STAMP).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as why:
        return f"{PAGE}/dist/{STAMP} cannot be read ({why})"
    lines = stamp.splitlines()
    if not lines:
        return f"{PAGE}/dist/{STAMP} lists no file"
    for line in lines:
        hash_, _, path = line.partition("  ")
        if not path or path.startswith("/") or ".." in path.split("/"):
            return f"{PAGE}/dist/{STAMP} has a line that names no file of {PAGE}/"
        try:
            now = hashlib.sha256((root / PAGE / path).read_bytes()).hexdigest()
        except OSError:
            return f"{PAGE}/{path} is gone, and the page was built from it"
        if now != hash_:
            return f"{PAGE}/{path} is not as the page was built from it"
    return ""


def plan_page_build(root: Path) -> Step:
    why = page_stamp_holds(root)
    if not why:
        return Step("Page build", skipped=f"{PAGE}/dist was built from the sources as they are")
    return Step("Page build", argv=["npm", "run", "build"], cwd=PAGE, what=f"the page, as {why}")


def page_inputs(root: Path, base: str, reads: list, argv: list) -> str:
    """What a step of the page is given, as a hash: the base, the command, each changed file of the page that it reads
    (`reads`) as it is now, and the node and packages it runs with. The rest of the page is as it is at the base."""
    digest = hashlib.sha256(json.dumps([base, argv]).encode())
    for path in sorted(reads):
        file = root / path
        digest.update(path.encode() + b"\0" + (hashlib.sha256(file.read_bytes()).digest() if file.is_file() else b"-"))
    for tool in (Path(argv[0]), root / PAGE / "node_modules" / ".package-lock.json"):
        try:
            facts = tool.resolve().stat()
            digest.update(f"{tool.resolve()} {facts.st_size} {facts.st_mtime_ns}".encode())
        except OSError:
            digest.update(f"{tool} -".encode())
    return digest.hexdigest()


def read_record(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except OSError:
        return ""


# ---- Running and the time --------------------------------------------------------------------------------------------


def seconds() -> float:
    own = resource.getrusage(resource.RUSAGE_SELF)
    children = resource.getrusage(resource.RUSAGE_CHILDREN)
    return own.ru_utime + own.ru_stime + children.ru_utime + children.ru_stime


# The name of the file in the results directory that holds the seconds of the steps, and its header.
SECONDS_FILE = "lint.seconds.csv"
SECONDS_HEADER = "command,step,unit,seconds"
# The name of the file beside it that says whether each step of it ended well, and its header.
STATUS_FILE = "lint.status.csv"
STATUS_HEADER = "command,step,unit,status"


def csv_field(text: str) -> str:
    """A value of a CSV line, quoted where it holds a comma, a quote or a line break."""
    return '"' + text.replace('"', '""') + '"' if any(c in text for c in ',"\n') else text


class Clock:
    """The seconds of each piece of the tool's work, in the order they were done."""

    def __init__(self):
        self.pieces = []
        # Which pieces, by their place in `pieces`, did not end well, and the place of the piece being timed.
        self.failed = set()
        self.at = 0
        # The unit of each piece that has one, by its place in `pieces`.
        self.units = {}

    @contextlib.contextmanager
    def piece(self, name: str, unit: str = ""):
        start = seconds()
        self.at = len(self.pieces)
        if unit:
            self.units[self.at] = unit
        try:
            yield
        finally:
            self.pieces.append((name, seconds() - start))

    def stopped(self):
        """Says the piece being timed did not end well: it exited with other than 0."""
        self.failed.add(self.at)

    def status_csv(self) -> str:
        """The text of the status file: the header `command,step,unit,status` and a row for each row of the seconds file, in
        its order, `failed` for a piece that did not end well and `ok` for the others, the tool's start and report among
        them."""
        names = [name for name, _ in self.pieces] + ["the tool's start and report"]
        lines = [STATUS_HEADER]
        lines += [
            f"lint,{csv_field(name)},{self.units.get(at, '')},{'failed' if at in self.failed else 'ok'}"
            for at, name in enumerate(names)
        ]
        return "\n".join(lines) + "\n"

    def csv(self, total: float) -> str:
        """The seconds of each step as the file the engine reads holds them: the header `command,step,unit,seconds`
        and a row, with the step's unit where it has one, for each step that ran and for the tool's start and report.
        The steps are timed one by one and the whole once, so that the start and report, the whole less the steps, can come
        out a little under nothing: it is written as nothing, since the engine's reader refuses a file with a number under
        nothing as a whole."""
        counted = sum(s for _, s in self.pieces)
        rows = self.pieces + [("the tool's start and report", total - counted)]
        lines = [SECONDS_HEADER]
        lines += [
            f"lint,{csv_field(name)},{self.units.get(at, '')},{max(0.0, s):.4f}" for at, (name, s) in enumerate(rows)
        ]
        return "\n".join(lines) + "\n"

    def table(self, total: float) -> str:
        counted = sum(s for _, s in self.pieces)
        rows = self.pieces + [("the tool's start and report", total - counted)]
        width = max(len(name) for name, _ in rows)
        lines = ["Where the time went, in single-thread seconds:"]
        lines += [f"  {name:<{width}}  {s:6.2f}" for name, s in rows]
        lines.append(f"  {'total':<{width}}  {total:6.2f}")
        return "\n".join(lines)


def run_step(step: Step, root: Path, out) -> bool:
    """Runs a step, prints what it found, and says whether it passed."""
    if step.call is not None:
        found = list(step.call())
        print(f"{step.name}: {step.what}: {'passed' if not found else plural(len(found), 'fault')}", file=out)
        for fault in found:
            print(f"  {fault}", file=out)
        return not found
    runs = step.argv if isinstance(step.argv[0], list) else [step.argv]
    environ = dict(os.environ, **step.environ)
    passed, said = True, []
    for argv in runs:
        try:
            done = subprocess.run(
                argv, cwd=root / step.cwd, env=environ, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
            )
        except OSError as why:
            raise Failure(f"{step.name}: `{argv[0]}` cannot be run: {why}")
        passed = passed and done.returncode == 0
        said.append(done.stdout)
    shown = " ; ".join(" ".join(shorten(a, root) for a in argv) for argv in runs)
    print(f"{step.name}: {step.what}: {'passed' if passed else 'failed'}: {shown}", file=out)
    if not passed:
        for line in step.said("".join(said)).rstrip("\n").splitlines():
            print(f"  {line}", file=out)
    return passed


def shorten(argument: str, root: Path) -> str:
    """An argument as the report shows it: a path in the checkout from its root."""
    try:
        return Path(argument).relative_to(root).as_posix() if os.path.isabs(argument) else argument
    except ValueError:
        return argument


def load_citations(root: Path):
    # Python would write the module's bytecode into the checkout, which the next request would take for a change.
    sys.dont_write_bytecode = True
    path = root / "docs" / "check_citations.py"
    spec = importlib.util.spec_from_file_location("check_citations", path)
    if spec is None or not path.is_file():
        raise Failure(f"{path} is missing")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def page_for(root: Path, crates: list, out) -> int:
    """Builds the page where one of `crates` uses, directly or through others, the crate that carries it, and
    `client/dist` is not the build of the page's sources as they are (`plan_page_build`), as clippy's step does."""
    members = read_members(root)
    unknown = [name for name in crates if name not in members]
    if unknown:
        raise Failure(f"no crate of the workspace is named {', '.join(unknown)}")
    if PAGE_CRATE not in used_by(set(crates), members):
        print(f"Page build: not run: none of {', '.join(crates)} uses the crate {PAGE_CRATE}.", file=out)
        return 0
    step = plan_page_build(root)
    if step.skipped:
        print(f"Page build: not run: {step.skipped}.", file=out)
        return 0
    return 0 if run_step(step, root, out) else 1


def lint(root: Path, base, out, results: Path | None = None) -> int:
    clock = Clock()
    with clock.piece("finding the change and what it needs"):
        built = target_directory(root, os.environ)
        change = changed_files(root, base, built) if base else None
        members = read_members(root)
        cache = built / "fast-lint"
        cache.mkdir(parents=True, exist_ok=True)
        check = load_citations(root)

        def base_text(path):
            try:
                return git(root, "show", f"{base}:{path}").decode("utf-8")
            except Failure:
                return None

        page_steps = [plan_page_lint(change, root, cache), plan_page_types(change, root, cache)]
        since = clippy_since(root, base, members, cache, built) if change is not None else None
        clippy = plan_clippy(change, root, members, since)
        if change is not None and not clippy.skipped:
            clippy.after = lambda: keep_clippy_passes(root, base, clippy.crates, members, cache, built)
        steps = [plan_format(change, root, members), plan_citations(change, root, check, base_text)]
        steps += [*page_steps, clippy]
        # A step of the page whose inputs are as they were when it last passed does not run again: tsc and eslint take
        # 2.8 and 0.6 seconds to find that nothing changed, where the format and citations steps take 0.06 each.
        if change is not None:
            for step in page_steps:
                if not step.skipped:
                    step.record = cache / "passed" / re.sub(r"[^a-z]+", "-", step.name.lower())
                    step.inputs = page_inputs(root, base, step.reads, step.argv)
    if change is None:
        print("No commit was given to measure the change against (--base): every step checks everything.", file=out)
    else:
        shown = ", ".join(change[:8]) + (f" and {len(change) - 8} more" if len(change) > 8 else "")
        print(f"The change since {base}: {plural(len(change), 'file')}{': ' + shown if change else ''}.", file=out)
    passed = True
    for step in steps:
        for each in [step.before, step] if step.before else [step]:
            if each.skipped:
                print(f"{each.name}: not run: {each.skipped}.", file=out)
                continue
            if each.record and read_record(each.record) == each.inputs:
                print(f"{each.name}: not run: {PAGE}/ is as it was when the step last passed.", file=out)
                continue
            with clock.piece(each.name.lower(), each.unit):
                ok = run_step(each, root, out)
                if not ok:
                    clock.stopped()
                if each.record:
                    each.record.parent.mkdir(parents=True, exist_ok=True)
                    each.record.write_text(each.inputs if ok else "", encoding="utf-8")
                if ok and each.after:
                    each.after()
            passed = passed and ok
            if each is step.before and not ok:
                # Without the page, the crates that carry it cannot be checked: the build's fault is the finding.
                print(f"{step.name}: not run: the page it needs did not build.", file=out)
                break
    total = seconds()
    print(clock.table(total), file=out)
    if results is not None:
        try:
            results.mkdir(parents=True, exist_ok=True)
            (results / SECONDS_FILE).write_text(clock.csv(total), encoding="utf-8")
        except OSError as why:
            raise Failure(f"the seconds of the steps cannot be written to {results / SECONDS_FILE}: {why}")
        try:
            (results / STATUS_FILE).write_text(clock.status_csv(), encoding="utf-8")
        except OSError as why:
            raise Failure(f"the statuses of the steps cannot be written to {results / STATUS_FILE}: {why}")
    return 0 if passed else 1


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description="Runs, of the lint, only what the change since a commit needs.")
    parser.add_argument("--base", help="the commit whose lint passed whole, which the change is measured against")
    parser.add_argument("--root", type=Path, help="the checkout; by default the directory above this file's")
    parser.add_argument("--page-for", nargs="+", metavar="CRATE", help="builds the page alone, where these crates need it")
    parser.add_argument("--results", type=Path, help="the directory the seconds file is written to")
    options = parser.parse_args(argv)
    root = (options.root or Path(__file__).resolve().parent.parent).resolve()
    try:
        if options.page_for:
            return page_for(root, options.page_for, sys.stdout)
        return lint(root, options.base, sys.stdout, options.results)
    except Failure as why:
        print(f"fast_lint: {why}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
