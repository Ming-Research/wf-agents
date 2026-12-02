#!/usr/bin/env -S python3 -I
"""Answers the lint of one request of a fast check: it runs, of wf-agents' lint, only what the work's change needs, and
says where its time went. It carries out principle 1 of `docs/fast-checks.md` for the lint, as `docs/fast_rust_tests.py`
does for the Rust tests.

    fast_lint.py [--base COMMIT] [--root DIR]
    fast_lint.py --page-for CRATE... [--root DIR]

    --base COMMIT  a commit whose lint passed whole, such as the commit of the main branch the work's directory was
                   made from; the lint then checks only what differs from it. Without it, every step checks everything,
                   and the first line says so
    --root DIR     the checkout; by default the directory above the one that holds this file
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
4. Page types: `tsc`, with the options of `npm run typecheck`, on the whole page, where any file of `client/` changed.
   A change of one file can make a type error in a file that uses it, so tsc checks the whole page, with its own
   incremental record, which brings back the errors of every file and checks again only what the change reaches. One
   file changed: 2.9 to 4.3 seconds, where `npm run typecheck` takes 7.6.
5. Clippy: `cargo clippy --all-targets --keep-going -- -D warnings`, as the lint job runs it, on each crate that holds
   a file the change touched, with `CARGO_INCREMENTAL=1`. Where a file every crate's check reads changed (the
   workspace's manifest or lock, the toolchain, clippy's or Cargo's configuration), on the whole workspace. A crate
   above a changed crate is not checked: a change of a crate's interface can make an error or a lint in a crate that
   uses it, which the full check before the merge catches. Of the lint's red answers to fast checks before 1 December
   2026, 182 named the place of a finding; 3 of them named a crate the work had not changed. Checking every crate above
   costs most where the change is lowest: after a private function added to the lowest crate, clippy of that crate
   took 0.9 to 1.1 seconds, and of the crates above it 13 to 14 more. Where a crate checked uses the crate `page`, which
   carries the built page, the page is built first (`npm run build`, 27 seconds), unless `client/dist` was built from
   the sources as they are, by the stamp `crates/page/build.rs` checks. A crate that does not use `page` needs no page.

The page's steps run the tools in `client/node_modules` with node, as the scripts of `client/package.json` run them;
the test of this file holds those scripts to the options used here. They need the packages installed from the lock
(`npm ci`). The records of tsc and eslint are kept in `<target directory>/fast-lint/`, which a work's directory keeps
from one request to the next. So is what each of the two steps last passed on: the base, the command, the changed files
of `client/` as they were, and node and the packages. A page step given the same again does not run, as tsc takes 2.8
seconds and eslint 0.6 to find that nothing changed; the Rust steps find it in 0.06 each, and are run.

How the time is counted. Every time is single-thread seconds: the processor time of this tool and of every program it
waited for, taken from the operating system as each step ends. The table at the end gives each step's seconds, and the
tool's own start, finding of the change and report; the rows add up to the total.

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
# The files that change how rustfmt formats every file: its configuration anywhere, and the toolchain at the root.
FORMAT_WHOLE_NAMES = {"rustfmt.toml", ".rustfmt.toml"}
FORMAT_WHOLE_ROOT = {"rust-toolchain", "rust-toolchain.toml"}
# The page's directory, and the crate whose build carries the page's build (`crates/page/build.rs`).
PAGE = "client"
PAGE_CRATE = "page"
# The scripts of `client/package.json` that the page's steps stand for, held equal to the file by the test.
SCRIPTS = {"typecheck": "tsc --noEmit", "lint": "eslint . --max-warnings 0", "build": "vite build"}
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
                 said=None):
        self.name, self.argv, self.cwd, self.what, self.skipped = name, argv, cwd, what, skipped
        # What the step's programs printed, as the report shows it.
        self.said = said or (lambda text: text)
        # Where the step keeps what it last passed on, and what it is given now; set for the page's steps.
        self.record, self.inputs = None, None
        self.environ = environ or {}
        # A step run before this one where it is needed (the page's build), and a step done in this process.
        self.before, self.call = before, call


def plural(n: int, one: str) -> str:
    return f"{n} {one}" if n == 1 else f"{n} {one}s"


def plan_format(change, root: Path, members: dict) -> Step:
    whole = ["cargo", "fmt", "--all", "--check"]
    if change is None:
        return Step("Format", argv=whole, what="every crate")
    touched = [p for p in change if Path(p).name in FORMAT_WHOLE_NAMES] + [p for p in change if p in FORMAT_WHOLE_ROOT]
    if touched:
        return Step("Format", argv=whole, what=f"every crate, as {touched[0]} changed")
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
        return Step("Format", argv=argv, what=plural(len(files), "file"), said=once_each)
    # Files of crates of several editions: one run for each edition, one after another.
    runs = [["rustfmt", "--check", "--edition", e, "--", *paths] for e, paths in sorted(by_edition.items())]
    return Step("Format", argv=runs, what=plural(len(files), "file"), said=once_each)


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
    return Step("Page lint", argv=argv(files), cwd=PAGE, what=plural(len(files), "file"))


def plan_page_types(change, root: Path, cache: Path) -> Step:
    if change is not None and not any(p.startswith(PAGE + "/") for p in change):
        return Step("Page types", skipped=f"no file of {PAGE}/ changed")
    record = ["--incremental", "--tsBuildInfoFile", str(cache / "page.tsbuildinfo")]
    argv = page_tool(root, "typescript", "bin/tsc") + ["--noEmit"] + record
    return Step("Page types", argv=argv, cwd=PAGE, what="the whole page")


def plan_clippy(change, root: Path, members: dict) -> Step:
    clippy = ["cargo", "clippy", "--locked", "--keep-going", "--all-targets"]
    lints = ["--", "-D", "warnings"]
    environ = {"CARGO_INCREMENTAL": "1"}
    whole = None
    if change is None:
        whole = "every crate"
    else:
        for path in change:
            if path in CLIPPY_WHOLE or path.startswith(".cargo/"):
                whole = f"every crate, as {path} changed"
                break
    if whole:
        chosen = set(members)
        argv = clippy + ["--workspace"] + lints
    else:
        chosen = {m.name for m in (member_of(p, members) for p in change) if m is not None}
        if not chosen:
            return Step("Clippy", skipped="no file of a crate changed")
        argv = clippy + [a for name in sorted(chosen) for a in ("-p", name)] + lints
        whole = ", ".join(sorted(chosen))
    # Where no crate has the name, a crate that carries the page says so as it is checked: its build fails.
    before = plan_page_build(root) if PAGE_CRATE in used_by(chosen & set(members), members) else None
    return Step("Clippy", argv=argv, environ=environ, what=whole, before=before)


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


def page_inputs(root: Path, base: str, change: list, argv: list) -> str:
    """What a step of the page is given, as a hash: the base, the command, each changed file of the page as it is now,
    and the node and packages it runs with. The rest of the page is as it is at the base."""
    digest = hashlib.sha256(json.dumps([base, argv]).encode())
    for path in sorted(p for p in change if p.startswith(PAGE + "/")):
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


class Clock:
    """The seconds of each piece of the tool's work, in the order they were done."""

    def __init__(self):
        self.pieces = []

    @contextlib.contextmanager
    def piece(self, name: str):
        start = seconds()
        try:
            yield
        finally:
            self.pieces.append((name, seconds() - start))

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


def lint(root: Path, base, out) -> int:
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

        steps = [
            plan_format(change, root, members),
            plan_citations(change, root, check, base_text),
            plan_page_lint(change, root, cache),
            plan_page_types(change, root, cache),
            plan_clippy(change, root, members),
        ]
        # A step of the page whose inputs are as they were when it last passed does not run again: tsc and eslint take
        # 2.8 and 0.6 seconds to find that nothing changed, where the Rust steps take 0.06 each.
        if change is not None:
            for step in steps[2:4]:
                if not step.skipped:
                    step.record = cache / "passed" / step.name.lower().replace(" ", "-")
                    step.inputs = page_inputs(root, base, change, step.argv)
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
            with clock.piece(each.name.lower()):
                ok = run_step(each, root, out)
                if each.record:
                    each.record.parent.mkdir(parents=True, exist_ok=True)
                    each.record.write_text(each.inputs if ok else "", encoding="utf-8")
            passed = passed and ok
            if each is step.before and not ok:
                # Without the page, the crates that carry it cannot be checked: the build's fault is the finding.
                print(f"{step.name}: not run: the page it needs did not build.", file=out)
                break
    print(clock.table(seconds()), file=out)
    return 0 if passed else 1


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description="Runs, of the lint, only what the change since a commit needs.")
    parser.add_argument("--base", help="the commit whose lint passed whole, which the change is measured against")
    parser.add_argument("--root", type=Path, help="the checkout; by default the directory above this file's")
    parser.add_argument("--page-for", nargs="+", metavar="CRATE", help="builds the page alone, where these crates need it")
    options = parser.parse_args(argv)
    root = (options.root or Path(__file__).resolve().parent.parent).resolve()
    try:
        if options.page_for:
            return page_for(root, options.page_for, sys.stdout)
        return lint(root, options.base, sys.stdout)
    except Failure as why:
        print(f"fast_lint: {why}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
