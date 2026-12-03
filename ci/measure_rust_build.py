#!/usr/bin/env -S python3 -I
"""The measurement `rust-build` (`measure/rust-build`, which runs this command): in the checkout it is run in, what a
whole rebuild costs after one change of the workspace's lowest crate, by `ci/whole_rebuild.py`, and, where a file and
tests are given, what one request of a fast check costs after one change of that file, by `ci/fast_rust_tests.py`.
Both are single-thread seconds, measured on one core, as `docs/fast-checks.md` measures them. It is run by the measure
workflow's harness (`ci/measure.py`), which gives it what it reads in its environment, and names nothing of the project
it runs in; `measure/rust-build` gives what is the project's and the machine's.

    measure_rust_build.py prepare --profile NAME --room-gib N
    measure_rust_build.py time --profile NAME --core N

What it is asked for: `MEASURE_ARGUMENTS`, the request's text, words `key=value` apart by spaces. With none, it
measures the whole rebuild alone. With `file=PATH tests=NAME,NAME`, it also measures the request: PATH is a Rust file
of the checkout, by its path from the checkout's root, and each NAME a test as the fast check takes it. Where the change
measured moved the file, `candidate_file=PATH` gives its path in the candidate's checkout. It refuses, saying why and
before it builds anything, a word that is not `key=value`, a key other than those three, a key given twice, an empty
value or test name, `file` without `tests` or the other way round, `candidate_file` without `file`, and a path that is
absolute, holds `..`, is no Rust file, or is not a file inside the checkout.

The tools are the candidate's (`MEASURE_CANDIDATE`), so that every side is timed by the same ones. Each measurement
has a build directory of its own in the side's scratch directory (`MEASURE_SCRATCH`), `whole` and `request`: Cargo
builds a directory again whole when the linker it gives rustc changes, and `whole_rebuild.py` gives it its own linker
while `fast_rust_tests.py` leaves it as it is, so the two must not share one. The workflow keeps the scratch
directory in memory and removes it.

`prepare` brings both directories up to date for their tools, on every core and untimed: it checks first that the
scratch directory's file system has `--room-gib` free, then runs `whole_rebuild.py` once and the request once.
`time` measures, each tool held to the processor `--core` with one job:

1. The whole rebuild: `whole_rebuild.py --lowest`, which adds a private function to the lowest crate, builds, and puts
   the file back and builds again itself. It writes a row `whole-PIECE` for each piece of its table (`library`,
   `program`, `test`, `third-party`, `links`, `cargo`, `total`).
2. The request. It first runs the request once, untimed: the whole rebuild put the lowest crate's file back newer
   than the request's directory was built from, and that is brought up to date apart from what is timed. It then puts
   one comment line on top of the file, which moves every line below it, the most a change of one line costs; runs
   `fast_rust_tests.py` on the tests named; and puts the file back byte for byte. It writes a row `request-PIECE` for
   each piece of the fast check's table, a piece of none as 0, and `request-total`. A request is refused where a test
   named failed, a program did not build, a name was held by no test program, or it compiled a package of the
   workspace that a change of the file does not reach (by `cargo metadata`: the package that holds the file and those
   that use it): its time would not be that of one change.

It exits with 0 when it measured, and with 1 when it refused or a tool failed, saying why.
"""

import argparse
import contextlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path, PurePosixPath

KEYS = ("file", "candidate_file", "tests")
# The line put on top of the file the request changes.
LINE = b"// A line the measurement rust-build put on top of the file, which moves every line below it.\n"
# How much of a failed tool's output is shown.
TAIL = 40


class Refused(Exception):
    pass


class Request:
    def __init__(self, file: str, tests: list, candidate_file=None):
        self.file, self.tests, self.candidate_file = file, tests, candidate_file

    def file_of(self, side: str) -> str:
        """The file's path in the checkout of `side`."""
        return self.candidate_file if side == "candidate" and self.candidate_file else self.file


def parse(text: str):
    """The request `text` asks for, or None where it asks for the whole rebuild alone."""
    given = {}
    for word in text.split():
        key, equals, value = word.partition("=")
        if not equals:
            raise Refused(f"{word!r} is not `key=value`")
        if key not in KEYS:
            raise Refused(f"{key} is no key of rust-build's: {', '.join(KEYS)}")
        if key in given:
            raise Refused(f"{key} is given twice")
        if not value:
            raise Refused(f"{key} is given no value")
        given[key] = value
    if not given:
        return None
    if "candidate_file" in given and "file" not in given:
        raise Refused("candidate_file is given without file, the file's path in the base")
    if "file" in given and "tests" not in given:
        raise Refused("file is given without tests, the tests of the request")
    if "tests" in given and "file" not in given:
        raise Refused("tests is given without file, the file the request changes")
    tests = given["tests"].split(",")
    if any(not name for name in tests):
        raise Refused(f"tests holds an empty name: {given['tests']!r}")
    return Request(given["file"], tests, given.get("candidate_file"))


def inside(root: Path, path: str) -> Path:
    """The Rust file at `path` from the checkout's root `root`; refused where it is not one inside the checkout."""
    relative = PurePosixPath(path)
    if relative.is_absolute() or ".." in relative.parts:
        raise Refused(f"{path} is not a path inside the checkout: it is absolute or holds ..")
    if relative.suffix != ".rs":
        raise Refused(f"{path} is no Rust file: the line put on top of it is a Rust comment")
    full = root / relative
    real = full.resolve()
    if not real.is_relative_to(root.resolve()) or not real.is_file():
        raise Refused(f"{path} is no file of the checkout {root}")
    return full


@contextlib.contextmanager
def line_on_top(path: Path):
    """Puts `LINE` on top of the file, and the file back as it was, byte for byte, whatever happens meanwhile."""
    original = path.read_bytes()
    path.write_bytes(LINE + original)
    try:
        yield
    finally:
        path.write_bytes(original)


def reached(metadata: dict, file: Path) -> set:
    """The packages of the workspace that `metadata` (`cargo metadata --no-deps`) describes which a change of `file`
    reaches: the package whose directory holds the file, and every member that uses it, directly or through others, as
    a dependency of any kind."""
    members = set(metadata["workspace_members"])
    packages = [p for p in metadata["packages"] if p["id"] in members]
    names = {p["name"] for p in packages}
    users = {name: set() for name in names}
    for p in packages:
        for dependency in p["dependencies"]:
            if dependency["name"] in names:
                users[dependency["name"]].add(p["name"])
    real = file.resolve()
    holders = [(len(Path(p["manifest_path"]).parent.resolve().parts), p["name"]) for p in packages
               if real.is_relative_to(Path(p["manifest_path"]).parent.resolve())]
    if not holders:
        raise Refused(f"no package of the workspace holds {file}")
    reach, left = set(), [max(holders)[1]]
    while left:
        name = left.pop()
        if name not in reach:
            reach.add(name)
            left.extend(users[name])
    return reach


def pin(core):
    """What holds a tool to the processor `core`, run in the tool's process before it starts; None for no core."""
    if core is None:
        return None
    if not hasattr(os, "sched_setaffinity"):
        raise Refused("--core needs Linux, where a process can be held to one processor")
    return lambda: os.sched_setaffinity(0, {core})


class Measurement:
    def __init__(self, options, environ: dict):
        def given(name):
            value = environ.get(name)
            if not value:
                raise Refused(f"the harness gave no {name}")
            return value

        self.root = Path.cwd().resolve()
        self.side = given("MEASURE_SIDE")
        self.candidate = Path(given("MEASURE_CANDIDATE"))
        self.scratch = Path(given("MEASURE_SCRATCH"))
        self.environ = environ
        self.profile = options.profile
        self.request = parse(environ.get("MEASURE_ARGUMENTS", ""))
        self.file = inside(self.root, self.request.file_of(self.side)) if self.request else None

    def env(self, directory: str, one_job: bool) -> dict:
        env = dict(self.environ, CARGO_TARGET_DIR=str(self.scratch / directory), CARGO_INCREMENTAL="1")
        env.pop("CARGO_BUILD_JOBS", None)
        if one_job:
            env["CARGO_BUILD_JOBS"] = "1"
        return env

    def tool(self, name: str, args: list, env: dict, core=None) -> None:
        """Runs the candidate's tool `name`; raises `Refused` with the end of its output where it fails."""
        command = [sys.executable, "-I", str(self.candidate / "ci" / name)] + args
        done = subprocess.run(command, cwd=self.root, env=env, stdin=subprocess.DEVNULL, capture_output=True,
                              text=True, preexec_fn=pin(core))
        print(done.stdout + done.stderr, end="", flush=True)
        if done.returncode != 0:
            tail = "\n".join((done.stdout + done.stderr).splitlines()[-TAIL:])
            raise Refused(f"{name} failed with {done.returncode} in the {self.side} checkout; the end of its "
                          f"output:\n{tail}")

    def packages(self) -> dict:
        """The workspace's members as `cargo metadata --no-deps` gives them."""
        command = ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked", "--manifest-path",
                   str(self.root / "Cargo.toml")]
        done = subprocess.run(command, cwd=self.root, env=self.environ, stdin=subprocess.DEVNULL, capture_output=True,
                              text=True)
        if done.returncode != 0:
            raise Refused(f"`{' '.join(command)}` failed with {done.returncode}: {done.stderr.strip()}")
        return json.loads(done.stdout)

    def whole(self, core=None, json_file=None) -> None:
        args = ["--lowest", "--profile", self.profile, "--manifest-path", str(self.root / "Cargo.toml")]
        if core is not None:
            args += ["--core", str(core)]
        if json_file is not None:
            args += ["--json", str(json_file)]
        # whole_rebuild.py holds its measured builds to one job itself, and builds the rest on every core.
        self.tool("whole_rebuild.py", args, self.env("whole", one_job=False))

    def ask(self, core=None, json_file=None) -> None:
        with tempfile.TemporaryDirectory(prefix="rust-build-request-") as tmp:
            others = Path(tmp) / "others"
            args = ["--root", str(self.root), "--cargo-profile", self.profile, "--profile", self.profile,
                    "--results", str(Path(tmp) / "results"), "--others", str(others)]
            if json_file is not None:
                args += ["--json", str(json_file)]
            self.tool("fast_rust_tests.py", args + self.request.tests, self.env("request", one_job=core is not None),
                      core)
            unheld = others.read_text(encoding="utf-8").split() if others.exists() else []
            if unheld:
                raise Refused(f"no test program of the {self.side} checkout holds {', '.join(unheld)}: the request "
                              "would build and run nothing for it")

    def prepare(self, room_gib: float) -> None:
        self.scratch.mkdir(parents=True, exist_ok=True)
        free = shutil.disk_usage(self.scratch).free / 2**30
        if free < room_gib:
            raise Refused(f"the scratch directory {self.scratch} has {free:.1f} GiB free, and the two build "
                          f"directories of a side need {room_gib:g}")
        self.whole()
        if self.request:
            self.ask()

    def time(self, core: int, rows: Path) -> None:
        with tempfile.TemporaryDirectory(prefix="rust-build-") as tmp:
            written = []
            whole = Path(tmp) / "whole.json"
            self.whole(core, whole)
            [crate] = json.loads(whole.read_text(encoding="utf-8"))["crates"]
            written += [(f"whole-{piece}", row["seconds"]) for piece, row in crate["rows"].items()]
            if self.request:
                reach = reached(self.packages(), self.file)
                # The whole rebuild put the lowest crate's file back, newer than what the request's directory was built
                # from, and the request's own change of the last pair is newer too: brought up to date untimed, so that
                # the timed request compiles only what its own change reaches.
                self.ask()
                request = Path(tmp) / "request.json"
                with line_on_top(self.file):
                    self.ask(core, request)
                spent = json.loads(request.read_text(encoding="utf-8"))
                beyond = sorted({str(unit.get("package")) for unit in spent["compiled"]} - reach)
                if beyond:
                    raise Refused(f"the request in the {self.side} checkout compiled {', '.join(beyond)}, which a "
                                  f"change of {self.request.file_of(self.side)} does not reach: its directory was not "
                                  "up to date before it, and its time would not be that of one change")
                written += [(f"request-{piece}", seconds) for piece, seconds in spent["pieces"].items()]
                written.append(("request-total", spent["total"]))
        with open(rows, "a", encoding="utf-8") as out:
            out.writelines(f"{piece},{seconds:.6f}\n" for piece, seconds in written)


def main(argv=None, environ=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("phase", choices=["prepare", "time"])
    parser.add_argument("--profile", required=True, help="the Cargo profile, and nextest's, the fast check uses")
    parser.add_argument("--room-gib", type=float, help="the room a side's two build directories need, in GiB")
    parser.add_argument("--core", type=int, help="the processor each measured tool is held to")
    options = parser.parse_args(argv)
    environ = dict(os.environ if environ is None else environ)
    try:
        measurement = Measurement(options, environ)
        if options.phase == "prepare":
            if options.room_gib is None:
                raise Refused("prepare is given no --room-gib")
            measurement.prepare(options.room_gib)
        else:
            if options.core is None:
                raise Refused("time is given no --core")
            rows = environ.get("MEASURE_ROWS")
            if not rows:
                raise Refused("the harness gave no MEASURE_ROWS")
            measurement.time(options.core, Path(rows))
        return 0
    except Refused as why:
        print(f"rust-build: {why}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
