#!/usr/bin/env -S python3 -I
"""Measures the whole rebuild of a Rust workspace: what it costs, in single-thread seconds, to bring every library and
test program of the workspace up to date after a one-line change of one crate. It is step 2 of the method of
`docs/fast-checks.md`, and the measure its principle 9 asks for. It names nothing of the project it measures, so
another Rust project can copy it unchanged.

    whole_rebuild.py CRATE              changes the member CRATE
    whole_rebuild.py --lowest           changes the member that the most members use, directly or through others
    whole_rebuild.py --all              changes each member in turn
    whole_rebuild.py --prepare          changes nothing: it only brings the build directory up to date, with the wrappers

    --profile NAME        builds with the Cargo profile NAME, as `cargo test --profile NAME` does
    --core N              holds each measured build to processor N (Linux only)
    --json FILE           writes the results, with the seconds of each compile, to FILE
    --manifest-path PATH  the workspace's Cargo.toml; by default Cargo finds it from the current directory

What it does:

1. It reads the workspace from `cargo metadata`: the members, the file each member begins in (its library's, else its
   binary's), and which members use which, as a normal, build or dev dependency.
2. It builds the workspace once with its own wrappers, so that the build directory is up to date for them: Cargo
   builds everything again when the linker changes (a change of the compiler wrapper alone does not, measured on
   Cargo 1.99). The wrappers are kept in
   `<target directory>/whole-rebuild/`, so their paths stay the same from one run to the next, and a later run finds
   nothing to build here. It then builds once more on one core with one job, and stops if that build compiled
   anything: a measurement is only right from a build directory that is up to date.
3. For each crate changed, it adds one unused private function, with a new name each time, at the end of the file the
   crate begins in, and runs `cargo test --workspace --no-run --locked -v` (with `--profile NAME` where given) on one
   core (`--core`) with one job (`CARGO_BUILD_JOBS=1`). It then puts the file back, byte for byte, and builds again,
   not measured, so that the next crate is measured from an up-to-date directory too.
4. It prints a table of single-thread seconds for each crate changed, and names each third-party crate that was
   compiled, which should never happen. `--json` writes the same, and each compile's seconds.

How the seconds are counted. The compiler wrapper (`RUSTC_WRAPPER`) runs each rustc and logs the processor time, user
plus system, of rustc and everything rustc waited for. The linker wrapper (`CARGO_TARGET_<TRIPLE>_LINKER`) runs the
real linker and logs its processor time the same way, with the compile that started it. A compile's own seconds are
rustc's less the links it ran. The tool takes Cargo's processor time, with everything Cargo waited for, from the
operating system as Cargo ends. Cargo's own work is that less every compile; it holds Cargo's queries of rustc and any
build script Cargo ran, which the table names. The wrappers' own processor time is counted apart and left out of the
total, so the rows add up to the total. Cargo's `--timings` cannot do this: it gives each unit's wall-clock time, with
the threads of the build sharing the processors, and does not part the link from the compile.

The tool builds in the environment it is given. Cargo leaves incremental compilation off where the environment sets
`CI`, unless `CARGO_INCREMENTAL=1` is set too, and a build without it compiles each crate from its start: the table
says for how many compiles it was on.

Every file the tool changes is put back, byte for byte, when the build fails, when the tool is interrupted, and when
it is stopped by SIGTERM or SIGHUP. Before it changes a file it keeps a copy in `<target directory>/whole-rebuild/`, so
that a run killed by a signal it cannot catch has its file put back by the next run, which says so.

`--prepare` does the first build of step 2 and stops: the build directory is then up to date for the wrappers, which
is what a later run of the tool, in a checkout moved to another commit, needs to measure only what that commit changed.

It exits with 0 when every measurement was made and no third-party crate was compiled, with 1 when a third-party crate
was compiled, and with 2 when it could not measure, saying why. It needs Python 3.11 or later (`tomllib`).
"""

import argparse
import contextlib
import json
import os
import re
import resource
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

try:
    import tomllib
except ImportError as why:
    sys.exit(f"whole_rebuild.py: this python has no tomllib, which reads Cargo's configuration: {why}")

LIBRARY_TYPES = {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"}
# The directory, under the workspace's target directory, that holds the wrappers and the copy of a changed file.
OWN_DIR = "whole-rebuild"
# The names the wrappers read from the environment.
LOG_VAR = "WHOLE_REBUILD_LOG"
LINKER_VAR = "WHOLE_REBUILD_LINKER"
UNIT_VAR = "WHOLE_REBUILD_UNIT"

# The wrappers. One script serves both: the file it is written to sets ROLE. Each runs its program, waits for it with
# `wait4`, which gives the processor time of the program and of everything it waited for, and appends one JSON line to
# the log. It logs its own processor time too, so that the tool can leave it out. The compiler wrapper gives each
# compile an id in the environment, which rustc passes on to the linker it starts.
WRAPPER = r'''
import json, os, resource, sys, time


def seconds(usage):
    return usage.ru_utime + usage.ru_stime


def main():
    args = sys.argv[1:]
    record = {"role": ROLE}
    if ROLE == "rustc":
        program, args = args[0], args[1:]
        # Cargo asks rustc what it is and what it makes without a crate (`-vV`) or with the crate `___`.
        if "--crate-name" in args and "___" not in args:
            unit = "%d-%d" % (os.getpid(), time.time_ns())
            os.environ[UNIT_VAR] = unit
            record.update(role="compile", unit=unit, args=args, manifest_dir=os.environ.get("CARGO_MANIFEST_DIR"),
                          package=os.environ.get("CARGO_PKG_NAME"))
        else:
            record["role"] = "query"
    else:
        program = os.environ.get(LINKER_VAR)
        if not program:
            sys.exit("whole-rebuild linker: %s does not name the linker to run" % LINKER_VAR)
        output = next((args[i + 1] for i in range(len(args) - 1) if args[i] == "-o"), None)
        record.update(role="link", unit=os.environ.get(UNIT_VAR), output=output)
    pid = os.posix_spawnp(program, [program] + args, os.environ)
    _, status, usage = os.wait4(pid, 0)
    code = os.waitstatus_to_exitcode(status)
    record.update(child=seconds(usage), status=code, wrapper=seconds(resource.getrusage(resource.RUSAGE_SELF)))
    log = os.environ.get(LOG_VAR)
    if log:
        line = (json.dumps(record) + "\n").encode("ascii")
        fd = os.open(log, os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o644)
        try:
            os.write(fd, line)
        finally:
            os.close(fd)
    sys.exit(code if code >= 0 else 128 - code)


main()
'''


class Failure(Exception):
    """Why the tool could not measure, said as it is printed."""


# ---- The workspace ---------------------------------------------------------------------------------------------------


class Member:
    def __init__(self, name, directory, start, lib_uses, dev_uses):
        self.name = name
        self.directory = directory
        self.start = start
        # The members this one's libraries and programs use (normal and build dependencies), and those only its tests
        # use (dev dependencies).
        self.lib_uses = lib_uses
        self.dev_uses = dev_uses


def read_workspace(metadata: dict) -> dict:
    """The members of the workspace by name, from the output of `cargo metadata --format-version 1`."""
    ids = set(metadata["workspace_members"])
    packages = {p["id"]: p for p in metadata["packages"] if p["id"] in ids}
    names = {i: p["name"] for i, p in packages.items()}
    nodes = {n["id"]: n for n in (metadata.get("resolve") or {}).get("nodes", [])}
    members = {}
    for i, package in packages.items():
        targets = package["targets"]
        libraries = [t for t in targets if LIBRARY_TYPES & set(t["kind"])]
        binaries = [t for t in targets if "bin" in t["kind"]]
        if not libraries and not binaries:
            raise Failure(f"the member {package['name']} has neither a library nor a binary to begin in")
        if i not in nodes:
            raise Failure(f"cargo metadata gives no dependencies of the member {package['name']}")
        lib_uses, dev_uses = set(), set()
        for dep in nodes[i]["deps"]:
            if dep["pkg"] not in ids:
                continue
            for kind in dep["dep_kinds"]:
                (dev_uses if kind["kind"] == "dev" else lib_uses).add(names[dep["pkg"]])
        members[package["name"]] = Member(
            package["name"],
            Path(package["manifest_path"]).parent,
            Path((libraries or binaries)[0]["src_path"]),
            lib_uses,
            dev_uses - lib_uses,
        )
    return members


def users(members: dict, name: str) -> set:
    """The members a change of `name` makes stale: those whose libraries or programs use it, directly or through
    others, and those whose tests use it or a member that uses it."""
    reach = {}

    def reached(m):
        if m not in reach:
            reach[m] = set()
            for d in members[m].lib_uses:
                reach[m] |= {d} | reached(d)
        return reach[m]

    return {
        m
        for m in members
        if m != name and (name in reached(m) or any(d == name or name in reached(d) for d in members[m].dev_uses))
    }


def lowest(members: dict) -> str:
    """The member that the most members use; of several, the first by name."""
    return min(members, key=lambda m: (-len(users(members, m)), m))


# ---- The linker ------------------------------------------------------------------------------------------------------


def linker_variable(triple: str) -> str:
    return "CARGO_TARGET_" + re.sub(r"[-.]", "_", triple.upper()) + "_LINKER"


def configured_linker(triple: str, environ: dict, configs: list) -> str:
    """The linker Cargo would give rustc for `triple`: the environment's, else the first configuration file's that
    sets one, else `cc`, rustc's own on Linux. `configs` is a list of (path of the file, its contents) in Cargo's order
    of precedence; a path in a file that holds a slash is relative to the directory above the one that holds the
    file, as Cargo reads it."""
    variable = linker_variable(triple)
    if environ.get(variable):
        return environ[variable]
    for path, config in configs:
        linker = config.get("target", {}).get(triple, {}).get("linker")
        if linker:
            if "/" in linker and not os.path.isabs(linker):
                linker = str(Path(path).parent.parent / linker)
            return linker
    return "cc"


def config_files(root: Path, environ: dict) -> list:
    """Cargo's configuration files for a build in `root`, in its order of precedence, read."""
    paths = []
    for directory in [root, *root.parents]:
        paths += [directory / ".cargo" / "config.toml", directory / ".cargo" / "config"]
    home = Path(environ.get("CARGO_HOME") or Path.home() / ".cargo")
    paths += [home / "config.toml", home / "config"]
    configs, seen = [], set()
    for path in paths:
        if path.is_file() and path.resolve() not in seen:
            seen.add(path.resolve())
            try:
                configs.append((path, tomllib.loads(path.read_text(encoding="utf-8"))))
            except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as why:
                raise Failure(f"Cargo's configuration {path} cannot be read: {why}")
    return configs


# ---- Changing a file and putting it back -----------------------------------------------------------------------------


def probe(original: bytes, stamp: int) -> bytes:
    """The file with one unused private function added at its end, named by `stamp`."""
    newline = b"" if not original or original.endswith(b"\n") else b"\n"
    return original + newline + b"\n#[allow(dead_code)]\nfn whole_rebuild_probe_%d() {}\n" % stamp


@contextlib.contextmanager
def changed(path: Path, keep: Path):
    """Adds the probe to the file at `path` while the block runs, and puts the file back byte for byte when the block
    ends, however it ends. A copy of the file and its path are kept in `keep` until then, for `put_back_left` of a
    later run that this one was killed before it could put the file back."""
    original = path.read_bytes()
    keep.mkdir(parents=True, exist_ok=True)
    (keep / "original").write_bytes(original)
    (keep / "original-path").write_text(str(path), encoding="utf-8")
    try:
        path.write_bytes(probe(original, time.time_ns()))
        yield
    finally:
        path.write_bytes(original)
        (keep / "original-path").unlink()
        (keep / "original").unlink()


def put_back_left(keep: Path):
    """Puts back the file an earlier run changed and could not put back, and returns its path, or None."""
    where = keep / "original-path"
    if not where.is_file():
        return None
    path = Path(where.read_text(encoding="utf-8"))
    path.write_bytes((keep / "original").read_bytes())
    where.unlink()
    (keep / "original").unlink()
    return path


# ---- What a build did ------------------------------------------------------------------------------------------------


def read_compile(args: list) -> dict:
    """The crate's name, its types, whether it is a test program, whether rustc keeps an incremental cache of it and its
    first file, from rustc's arguments."""
    found = {"name": None, "types": [], "test": "--test" in args, "incremental": False, "source": None}
    for i, arg in enumerate(args):
        following = args[i + 1] if i + 1 < len(args) else None
        if arg == "--crate-name":
            found["name"] = following
        elif arg == "--crate-type":
            found["types"].append(following)
        elif arg == "-C" and (following or "").startswith("incremental=") or arg.startswith("-Cincremental="):
            found["incremental"] = True
        elif found["source"] is None and arg.endswith(".rs") and not arg.startswith("-"):
            found["source"] = arg
    return found


def kind_of(compile: dict, crate: dict, member_dirs: set) -> str:
    if os.path.realpath(compile.get("manifest_dir") or "") not in member_dirs:
        return "third-party"
    if crate["test"]:
        return "test"
    if LIBRARY_TYPES & set(crate["types"]) and not (crate["name"] or "").startswith("build_script_"):
        return "library"
    return "program"


def build_scripts_run(output: str) -> list:
    """The packages whose build script Cargo ran, from its output with `-v`, each as its build directory names it."""
    found = re.findall(r"Running `.*?/build/([^/\s`]+)-[0-9a-f]{16}/build-script-[^\s`]*", output)
    return sorted(set(found))


ROWS = [
    ("library", "Libraries compiled again"),
    ("program", "Other programs compiled again (binaries, build scripts, examples)"),
    ("test", "Test programs compiled again"),
    ("third-party", "Third-party crates compiled again"),
]


def account(records: list, member_dirs: set, cargo_seconds: float) -> dict:
    """The pieces of one build from the wrappers' records and Cargo's processor time, with everything Cargo waited
    for. `member_dirs` holds the real paths of the members' directories."""
    compiles = {r["unit"]: r for r in records if r["role"] == "compile"}
    links = {}
    for r in records:
        if r["role"] == "link":
            if r.get("unit") not in compiles:
                raise Failure(f"a link of {r.get('output')} ran outside every compile the compiler wrapper saw")
            links.setdefault(r["unit"], []).append(r)
    units = []
    for unit, r in compiles.items():
        crate = read_compile(r["args"])
        kind = kind_of(r, crate, member_dirs)
        own = links.get(unit, [])
        if kind == "test" and not own:
            raise Failure(
                f"the test program {crate['name']} of {r.get('package')} was compiled, but its link did not go through "
                "the tool's linker: a linker set elsewhere, such as in RUSTFLAGS, takes the tool's place"
            )
        link_seconds = sum(x["child"] for x in own)
        units.append(
            {
                "package": r.get("package"),
                "crate": crate["name"],
                "source": crate["source"],
                "kind": kind,
                "incremental": crate["incremental"],
                "compile": r["child"] - link_seconds - sum(x["wrapper"] for x in own),
                "links": len(own),
                "link_seconds": link_seconds,
            }
        )
    rows = {k: {"count": 0, "seconds": 0.0} for k, _ in ROWS}
    for u in units:
        rows[u["kind"]]["count"] += 1
        rows[u["kind"]]["seconds"] += u["compile"]
    rows["links"] = {"count": sum(u["links"] for u in units), "seconds": sum(u["link_seconds"] for u in units)}
    rustc_wrappers = sum(r["wrapper"] for r in records if r["role"] in ("compile", "query"))
    link_wrappers = sum(r["wrapper"] for r in records if r["role"] == "link")
    rows["cargo"] = {"seconds": cargo_seconds - sum(r["child"] for r in compiles.values()) - rustc_wrappers}
    rows["total"] = {"seconds": cargo_seconds - rustc_wrappers - link_wrappers}
    units.sort(key=lambda u: -(u["compile"] + u["link_seconds"]))
    return {
        "rows": rows,
        "units": units,
        "third_party": sorted({u["package"] for u in units if u["kind"] == "third-party"}),
        "wrappers": rustc_wrappers + link_wrappers,
        "cargo_measured": cargo_seconds,
    }


def table(result: dict) -> str:
    rows = result["rows"]
    lines = [f"  {'':<68} {'how many':>8} {'seconds':>8}"]
    for key, label in ROWS:
        lines.append(f"  {label:<68} {rows[key]['count']:>8} {rows[key]['seconds']:>8.2f}")
    lines.append(f"  {'Links':<68} {rows['links']['count']:>8} {rows['links']['seconds']:>8.2f}")
    lines.append(f"  {'Cargo' + chr(39) + 's own work':<68} {'':>8} {rows['cargo']['seconds']:>8.2f}")
    lines.append(f"  {'Total':<68} {'':>8} {rows['total']['seconds']:>8.2f}")
    if result["third_party"]:
        lines.append("Third-party crates were compiled, which should never happen: " + ", ".join(result["third_party"]))
    else:
        lines.append("No third-party crate was compiled.")
    members = [u for u in result["units"] if u["kind"] != "third-party"]
    if members:
        kept = sum(u["incremental"] for u in members)
        lines.append(f"Incremental compilation was on for {kept} of the {len(members)} compiles of members.")
    if result.get("build_scripts"):
        lines.append("Cargo's own work holds the build scripts it ran: " + ", ".join(result["build_scripts"]))
    lines.append(f"The tool's wrappers took {result['wrappers']:.2f} s more, which the total leaves out.")
    return "\n".join(lines)


def summary(results: list) -> str:
    head = f"  {'crate':<20} {'users':>5} {'libraries':>9} {'programs':>8} {'tests':>7} {'links':>7} {'cargo':>6} {'total':>7}"
    lines = [head]
    for r in sorted(results, key=lambda r: -r["rows"]["total"]["seconds"]):
        s = {k: v["seconds"] for k, v in r["rows"].items()}
        lines.append(
            f"  {r['crate']:<20} {r['users']:>5} {s['library']:>9.2f} {s['program']:>8.2f} {s['test']:>7.2f} "
            f"{s['links']:>7.2f} {s['cargo']:>6.2f} {s['total']:>7.2f}"
        )
    return "\n".join(lines)


# ---- Running Cargo ---------------------------------------------------------------------------------------------------


class Builder:
    """Runs `cargo test --workspace --no-run` with the tool's wrappers, and reads what each build did."""

    def __init__(self, root: Path, target: Path, profile, core, logs: Path, environ: dict, members: dict):
        self.root, self.core, self.logs = root, core, logs
        self.command = ["cargo", "test", "--workspace", "--no-run", "--locked", "-v"]
        if profile:
            self.command += ["--profile", profile]
        self.member_dirs = {os.path.realpath(m.directory) for m in members.values()}
        own = target / OWN_DIR
        own.mkdir(parents=True, exist_ok=True)
        triple = host_triple(root, environ)
        variable = linker_variable(triple)
        real_linker = configured_linker(triple, environ, config_files(root, environ))
        self.env = dict(environ)
        # The wrappers' paths stay the same from run to run, and a wrapper is written only where it differs, as Cargo
        # builds everything again when the wrapper or the linker changes.
        for role, path in (("rustc", own / "rustc"), ("linker", own / "linker")):
            text = f"#!{sys.executable} -IS\nROLE = {role!r}\nLOG_VAR = {LOG_VAR!r}\nLINKER_VAR = {LINKER_VAR!r}\n"
            text += f"UNIT_VAR = {UNIT_VAR!r}\n{WRAPPER}"
            if not path.is_file() or path.read_text(encoding="utf-8") != text:
                path.write_text(text, encoding="utf-8")
            path.chmod(0o755)
        if environ.get("RUSTC_WRAPPER"):
            print(f"RUSTC_WRAPPER was {environ['RUSTC_WRAPPER']}; the tool's own wrapper takes its place.", file=sys.stderr)
        self.env.update(
            {"RUSTC_WRAPPER": str(own / "rustc"), variable: str(own / "linker"), LINKER_VAR: real_linker}
        )
        self.count = 0

    def build(self, measured: bool) -> dict:
        """One build: on one core with one job where `measured`, else as the caller's processors allow. It returns
        what the build did, or raises `Failure` where it failed."""
        self.count += 1
        log, output = self.logs / f"{self.count}.jsonl", self.logs / f"{self.count}.out"
        env = dict(self.env, **{LOG_VAR: str(log)})
        if measured:
            env["CARGO_BUILD_JOBS"] = "1"
        core = self.core if measured else None
        before = resource_children()
        started = time.monotonic()
        with open(output, "wb") as out:
            process = subprocess.Popen(
                self.command,
                cwd=self.root,
                env=env,
                stdin=subprocess.DEVNULL,
                stdout=out,
                stderr=subprocess.STDOUT,
                preexec_fn=(lambda: os.sched_setaffinity(0, {core})) if core is not None else None,
            )
            try:
                code = process.wait()
            except BaseException:
                if process.poll() is None:
                    process.terminate()
                    process.wait()
                raise
        wall = time.monotonic() - started
        cargo_seconds = resource_children() - before
        text = output.read_text(encoding="utf-8", errors="replace")
        if code != 0:
            tail = "\n".join(text.splitlines()[-30:])
            raise Failure(f"`{' '.join(self.command)}` failed with {code}; the end of its output:\n{tail}")
        records = [json.loads(line) for line in log.read_text(encoding="utf-8").splitlines()] if log.exists() else []
        result = account(records, self.member_dirs, cargo_seconds)
        result["build_scripts"] = build_scripts_run(text)
        result["wall"] = wall
        return result


def resource_children() -> float:
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def host_triple(root: Path, environ: dict) -> str:
    rustc = environ.get("RUSTC") or "rustc"
    done = subprocess.run([rustc, "-vV"], cwd=root, capture_output=True, text=True)
    found = re.search(r"^host: (\S+)$", done.stdout, re.MULTILINE)
    if done.returncode != 0 or not found:
        raise Failure(f"`{rustc} -vV` does not say the host: {done.stderr.strip()}")
    return found.group(1)


def metadata(manifest) -> dict:
    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    if manifest:
        command += ["--manifest-path", manifest]
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode != 0:
        raise Failure(f"`{' '.join(command)}` failed: {done.stderr.strip()}")
    return json.loads(done.stdout)


# ---- The command -----------------------------------------------------------------------------------------------------


def stop_on(signum, _frame):
    raise SystemExit(128 + signum)


def measure(options) -> int:
    data = metadata(options.manifest_path)
    members = read_workspace(data)
    root, target = Path(data["workspace_root"]), Path(data["target_directory"])
    keep = target / OWN_DIR
    left = put_back_left(keep)
    if left:
        print(f"Put back {left}, which an earlier run changed and was stopped before it could put it back.", file=sys.stderr)
    if options.prepare:
        chosen = []
    elif options.all:
        chosen = sorted(members)
    elif options.lowest:
        chosen = [lowest(members)]
    elif options.crate in members:
        chosen = [options.crate]
    else:
        raise Failure(f"no member is named {options.crate}; the members are {', '.join(sorted(members))}")
    if options.core is not None and not hasattr(os, "sched_setaffinity"):
        raise Failure("--core needs Linux, where a process can be held to one processor")

    with tempfile.TemporaryDirectory(prefix="whole-rebuild-") as logs:
        builder = Builder(root, target, options.profile, options.core, Path(logs), dict(os.environ), members)
        held = f"core {options.core}" if options.core is not None else "any core"
        print(f"Profile {options.profile or 'test'}, {held}, one job; every time is single-thread seconds.\n", flush=True)
        warm = builder.build(measured=False)
        compiled = sum(r["count"] for k, r in warm["rows"].items() if k in dict(ROWS))
        print(f"Bringing the build up to date with the tool's wrappers compiled {compiled} crates and test programs "
              f"({warm['wall']:.1f} s of wall-clock time).", flush=True)
        if options.prepare:
            return 0
        still = builder.build(measured=True)
        stale = [f"{u['package']} {u['crate']}" for u in still["units"]]
        if stale:
            raise Failure("a second build with nothing changed compiled " + ", ".join(stale)
                          + ": something changes between builds, and no measurement would be right")
        print(f"A second build with nothing changed compiled nothing; Cargo's own work took "
              f"{still['rows']['cargo']['seconds']:.2f} s.\n", flush=True)

        results = []
        for name in chosen:
            member = members[name]
            shown = os.path.relpath(member.start, root)
            with changed(member.start, keep):
                result = builder.build(measured=True)
            result.update(crate=name, file=shown, users=len(users(members, name)))
            results.append(result)
            print(f"{name}: one private function added at the end of {shown}; {result['users']} members use {name}.")
            print(table(result) + "\n", flush=True)
            # The file is back as it was, and newer than what was built from it: the build that follows brings the
            # directory up to date again for the next crate and the next run.
            builder.build(measured=False)
        if len(results) > 1:
            print("Every crate changed, the largest whole rebuild first:")
            print(summary(results))

    if options.json:
        out = {
            "profile": options.profile,
            "core": options.core,
            "unchanged": {"cargo": still["rows"]["cargo"]["seconds"]},
            "crates": [
                {
                    "crate": r["crate"],
                    "file": r["file"],
                    "users": r["users"],
                    "rows": r["rows"],
                    "third_party": r["third_party"],
                    "build_scripts": r["build_scripts"],
                    "wrappers": r["wrappers"],
                    "wall": r["wall"],
                    "units": r["units"],
                }
                for r in results
            ],
        }
        Path(options.json).write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
    return 1 if any(r["third_party"] for r in results) else 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawTextHelpFormatter)
    which = parser.add_mutually_exclusive_group(required=True)
    which.add_argument("crate", nargs="?", help="the member to change")
    which.add_argument("--lowest", action="store_true", help="change the member that the most members use")
    which.add_argument("--all", action="store_true", help="change each member in turn")
    which.add_argument("--prepare", action="store_true", help="only bring the build directory up to date")
    parser.add_argument("--profile", help="the Cargo profile to build with")
    parser.add_argument("--core", type=int, help="the processor to hold each measured build to (Linux)")
    parser.add_argument("--json", help="a file to write the results to")
    parser.add_argument("--manifest-path", help="the workspace's Cargo.toml")
    options = parser.parse_args(argv)
    for signum in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(signum, stop_on)
    try:
        return measure(options)
    except Failure as why:
        print(f"whole_rebuild.py: {why}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        print("whole_rebuild.py: interrupted; every file it changed is back as it was", file=sys.stderr)
        return 130


if __name__ == "__main__":
    sys.exit(main())
