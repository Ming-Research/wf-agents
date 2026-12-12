#!/usr/bin/env -S python3 -I
"""The measurement `cold-build-ci` (`measure/cold-build`, which runs this command): the cold build of the checkout it is
run in, by `ci/whole_rebuild.py --cold`, of the tests (the piece `tests`) or of the lint (the piece `lint`). The cold
build is every member of the workspace compiled again from its start, with no incremental cache, the third-party crates
kept built. It is counted by its processor seconds with every core busy and by the clock, and by the seconds of each
crate and test program. It is run by the measure workflow's harness (`ci/measure.py`), which gives it what it reads in
its environment, and names nothing of the project it runs in; `measure/cold-build` gives what is the project's.

    measure_cold_build.py pieces  --tests-profile NAME --clippy ARGS
    measure_cold_build.py prepare --tests-profile NAME --clippy ARGS
    measure_cold_build.py time    --tests-profile NAME --clippy ARGS

What it is asked for: `MEASURE_ARGUMENTS`, `piece=tests` or `piece=lint`, one piece a request: on the NUC, where it was
first measured, the first slice of the two together would have taken about 45 minutes (1,785 s for the tests and 932 s
for the lint, `research/cold-build-measured.md`). Anything else, the empty text too, is refused in every phase, before
anything is built. The piece `tests` builds what the full workflow's job `test` builds before it runs a test
(`cargo test --workspace --no-run`, in the profile `--tests-profile`); `lint` what its job `lint` checks
(`cargo clippy --workspace --all-targets -- ARGS`, ARGS those `--clippy` gives, in Cargo's default profile, as that job
runs it).

The tool is the candidate's (`MEASURE_CANDIDATE`), so that every side is timed by the same one. The piece builds in
`MEASURE_SCRATCH/<piece>`, with `CARGO_INCREMENTAL=0` and no `CARGO_BUILD_JOBS`.

`pieces` writes the piece to `MEASURE_ROWS`. `prepare` refuses where the harness gives no `MEASURE_BASE`; keeps, in
`MEASURE_SCRATCH/packages`, the packages whose columns every side writes: the members of its own checkout, of the candidate's and of the base's (`MEASURE_BASE`), by
`cargo metadata` in each; and runs `whole_rebuild.py --prepare` with the piece's build, which builds the directory from
nothing. `time` runs `whole_rebuild.py --cold` with the piece's build, reads that list, starts no `cargo metadata` of
its own, and writes to `MEASURE_ROWS` a line `metric,value` for each of:

- `clock`, the build's seconds by the clock;
- `total`, `compiling`, `linking` and `cargo`, processor seconds with every core busy, as `whole_rebuild.py` counts
  them: `compiling` the crates and test programs compiled, `linking` their links, `cargo` Cargo's own work, and `total`
  the three together;
- `units`, how many crates and test programs were compiled, and `ncpu`, the machine's processors;
- for each package of the list and each kind of unit (`lib`, its library; `libtest`, its library or program built with
  its tests; `tests`, its test programs under `tests/`; `bin`, its program): `c_KIND_PACKAGE`, the processor seconds,
  links included; `w_KIND_PACKAGE`, the seconds by the clock; `s_KIND_PACKAGE`, the second of the build it began at;
  and, for a library, `m_lib_PACKAGE`, the second of the build its metadata was written at, from which the crates that
  use it may begin (a library whose metadata rustc does not write apart, such as a proc-macro, is ready when it ends).
  Several units of a kind add their seconds and take the first beginning. A kind a side has no unit of is written as 0,
  so that every side writes the same columns, whatever crates the change adds or takes away. Build scripts have no
  columns of their own; their compiles are in `compiling`.

It refuses a timed build that compiled a third-party crate: its directory was not prepared for the same build, and its
time is not the cold build's. It exits with 0 when it measured, and with 1 when it refused or the tool failed, saying
why, with the end of the tool's output.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

PIECES = ("tests", "lint")
KINDS = ("lib", "libtest", "tests", "bin")
# The rows of `whole_rebuild.py`'s table that are crates compiled.
COMPILED = ("library", "program", "test", "third-party")
# The file of the side's scratch directory that keeps the packages whose columns it writes.
PACKAGES = "packages"
# How much of a failed tool's output is shown.
TAIL = 40


class Refused(Exception):
    pass


def asked(text: str) -> str:
    """The piece the request's text asks for."""
    words = text.split()
    if len(words) == 1 and words[0].startswith("piece=") and words[0][len("piece="):] in PIECES:
        return words[0][len("piece="):]
    raise Refused(f"{text!r} is not one word piece=tests or piece=lint: a request measures one piece")


def kind_of(unit: dict):
    """The kind of a unit of `whole_rebuild.py`'s result, as its columns name it; None for a build script and a
    third-party crate, which have none."""
    if unit["kind"] == "library":
        return "lib"
    if unit["kind"] == "test":
        return "libtest" if unit["crate"] == (unit["package"] or "").replace("-", "_") else "tests"
    if unit["kind"] == "program" and not (unit["crate"] or "").startswith("build_script_"):
        return "bin"
    return None


def columns(packages: list, units: list) -> list:
    """The columns of each package of `packages` and each kind, from the units of the build."""
    out = []
    for package in packages:
        for kind in KINDS:
            mine = [u for u in units if u["package"] == package and kind_of(u) == kind]
            out.append((f"c_{kind}_{package}", sum(u["compile"] + u["link_seconds"] for u in mine)))
            out.append((f"w_{kind}_{package}", sum(u["clock"] for u in mine)))
            out.append((f"s_{kind}_{package}", min((u["began"] for u in mine), default=0.0)))
            if kind == "lib":
                ready = [u["metadata"] if u["metadata"] is not None else u["began"] + u["clock"] for u in mine]
                out.append((f"m_lib_{package}", min(ready, default=0.0)))
    return out


def rows(cold: dict, packages: list, ncpu: int) -> list:
    """What one timed build writes, as (metric, value), from `whole_rebuild.py`'s `cold`."""
    seconds = {name: row["seconds"] for name, row in cold["rows"].items()}
    members = [u for u in cold["units"] if u["kind"] != "third-party"]
    head = [("clock", cold["wall"]), ("total", seconds["total"]),
            ("compiling", sum(seconds[name] for name in COMPILED)), ("linking", seconds["links"]),
            ("cargo", seconds["cargo"]), ("units", float(len(members))), ("ncpu", float(ncpu))]
    return head + columns(packages, members)


class Measurement:
    def __init__(self, options, environ: dict):
        def given(name):
            value = environ.get(name)
            if not value:
                raise Refused(f"the harness gave no {name}")
            return value

        self.given = given
        self.root = Path.cwd().resolve()
        self.side = given("MEASURE_SIDE")
        self.candidate = Path(given("MEASURE_CANDIDATE"))
        self.scratch = Path(given("MEASURE_SCRATCH"))
        self.environ = environ
        self.options = options
        self.piece = asked(environ.get("MEASURE_ARGUMENTS", ""))

    def tool(self, args: list) -> subprocess.CompletedProcess:
        """Runs the candidate's `whole_rebuild.py` with `args` and the piece's build, in the piece's directory."""
        if self.piece == "tests":
            build = ["--profile", self.options.tests_profile]
        else:
            build = [f"--clippy={self.options.clippy}"]
        command = ([sys.executable, "-I", str(self.candidate / "ci" / "whole_rebuild.py")] + args + build
                   + ["--manifest-path", str(self.root / "Cargo.toml")])
        env = dict(self.environ, CARGO_TARGET_DIR=str(self.scratch / self.piece), CARGO_INCREMENTAL="0")
        env.pop("CARGO_BUILD_JOBS", None)
        done = subprocess.run(command, cwd=self.root, env=env, stdin=subprocess.DEVNULL, capture_output=True,
                              text=True)
        print(done.stdout + done.stderr, end="", flush=True)
        return done

    def failed(self, done: subprocess.CompletedProcess):
        tail = "\n".join((done.stdout + done.stderr).splitlines()[-TAIL:])
        return Refused(f"whole_rebuild.py failed with {done.returncode} in the {self.side} checkout; the end of its "
                       f"output:\n{tail}")

    def members(self, root: Path) -> set:
        """The names of the members of the workspace at `root`."""
        command = ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked", "--manifest-path",
                   str(root / "Cargo.toml")]
        done = subprocess.run(command, cwd=root, env=self.environ, stdin=subprocess.DEVNULL, capture_output=True,
                              text=True)
        if done.returncode != 0:
            raise Refused(f"`{' '.join(command)}` failed with {done.returncode}: {done.stderr.strip()}")
        metadata = json.loads(done.stdout)
        ids = set(metadata["workspace_members"])
        return {package["name"] for package in metadata["packages"] if package["id"] in ids}

    def prepare(self) -> None:
        base = Path(self.given("MEASURE_BASE"))
        self.scratch.mkdir(parents=True, exist_ok=True)
        roots = dict.fromkeys(path.resolve() for path in (self.root, self.candidate, base))
        packages = sorted(set().union(*(self.members(root) for root in roots)))
        (self.scratch / PACKAGES).write_text("".join(f"{name}\n" for name in packages), encoding="utf-8")
        done = self.tool(["--prepare"])
        if done.returncode != 0:
            raise self.failed(done)

    def time(self) -> list:
        listed = self.scratch / PACKAGES
        if not listed.is_file():
            raise Refused(f"the {self.side} checkout has no {listed}, which its prepare phase writes")
        ncpu = os.cpu_count()
        if not ncpu:
            raise Refused("the machine's processors cannot be counted")
        with tempfile.TemporaryDirectory(prefix="cold-build-") as tmp:
            out = Path(tmp) / "cold.json"
            done = self.tool(["--cold", "--json", str(out)])
            cold = json.loads(out.read_text(encoding="utf-8"))["cold"] if out.is_file() else None
        if cold is not None and cold["third_party"]:
            raise Refused(f"the cold build in the {self.side} checkout compiled the third-party crates "
                          f"{', '.join(cold['third_party'])}: its build directory was not prepared for the same build, "
                          "and its time is not the cold build's")
        if done.returncode != 0 or cold is None:
            raise self.failed(done)
        return rows(cold, listed.read_text(encoding="utf-8").split(), ncpu)


def main(argv=None, environ=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("phase", choices=["pieces", "prepare", "time"])
    parser.add_argument("--tests-profile", required=True, help="the Cargo profile the piece tests builds in")
    parser.add_argument("--clippy", required=True, metavar="ARGS", help="the arguments of clippy's lints, after --")
    options = parser.parse_args(argv)
    environ = dict(os.environ if environ is None else environ)
    try:
        measurement = Measurement(options, environ)
        if options.phase == "pieces":
            written = [measurement.piece]
        elif options.phase == "prepare":
            measurement.prepare()
            return 0
        else:
            written = [f"{metric},{value:.6f}" for metric, value in measurement.time()]
        rows_file = environ.get("MEASURE_ROWS")
        if not rows_file:
            raise Refused("the harness gave no MEASURE_ROWS")
        with open(rows_file, "a", encoding="utf-8") as out:
            out.writelines(f"{line}\n" for line in written)
        return 0
    except Refused as why:
        print(f"cold-build: {why}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
