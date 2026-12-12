#!/usr/bin/env python3
"""Tests of `measure_cold_build.py`, the measurements `cold-build` and `cold-build-ci`: its reading of the request's
text, what it gives the tool for each piece, and the metrics and columns it writes, run on checkouts made in a temporary
directory with stand-ins, short Python scripts, in place of `whole_rebuild.py` and `cargo metadata`. The tool's result
the stand-in gives is made by hand here, and its sums are worked out by hand. Run it with
`python3 ci/measure_cold_build_test.py` from any directory.
"""

import contextlib
import importlib.util
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("measure_cold_build", HERE / "measure_cold_build.py")
cb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cb)

# The stand-in of `whole_rebuild.py`: it logs each call, a JSON line, to the file STAND_IN_LOG names, with the build
# directory, the incremental setting and the jobs it was given; it writes the result the file `result.json` of the
# checkout it runs in holds where it is given `--json`, says a line of its own, and exits with STAND_IN_EXIT.
TOOL = """
import json, os, sys
from pathlib import Path
with open(os.environ["STAND_IN_LOG"], "a") as out:
    out.write(json.dumps({"tool": sys.argv[1:], "target": os.environ.get("CARGO_TARGET_DIR"),
                          "incremental": os.environ.get("CARGO_INCREMENTAL"),
                          "jobs": os.environ.get("CARGO_BUILD_JOBS")}) + "\\n")
if "--json" in sys.argv:
    cold = json.loads(Path("result.json").read_text())
    Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps({"crates": [], "cold": cold}))
print("the tool's own output")
sys.exit(int(os.environ.get("STAND_IN_EXIT", "0")))
"""
# The stand-in of `cargo metadata --no-deps`: the members are those the file `members` of the checkout names, and the
# packages hold a third-party one besides.
CARGO = """
import json, os, sys
from pathlib import Path
with open(os.environ["STAND_IN_LOG"], "a") as out:
    out.write(json.dumps({"cargo": sys.argv[1:]}) + "\\n")
root = Path(sys.argv[sys.argv.index("--manifest-path") + 1]).parent
members = [{"name": n, "id": f"path+file://{root}/crates/{n}#0.1.0"} for n in (root / "members").read_text().split()]
packages = members + [{"name": "serde", "id": "registry+serde"}]
print(json.dumps({"packages": packages, "workspace_members": [p["id"] for p in members]}))
"""


def unit(package, crate, kind, compile, link, began, clock, metadata=None):
    return {"package": package, "crate": crate, "kind": kind, "compile": compile, "link_seconds": link,
            "began": began, "clock": clock, "metadata": metadata}


# A cold build of `lower` and `wf-agents`, made by hand: lower's library, its library with its tests and two test
# programs; wf-agents' program, its build script and the program with its tests.
UNITS = [
    unit("lower", "lower", "library", 2.0, 0.0, 0.5, 2.5, 1.5),
    unit("lower", "lower", "test", 3.0, 0.5, 2.0, 4.0),
    unit("lower", "all", "test", 1.0, 0.25, 3.0, 1.5),
    unit("lower", "more", "test", 0.5, 0.25, 2.5, 1.0),
    unit("wf-agents", "wf_agents", "program", 1.5, 0.5, 4.0, 2.0),
    unit("wf-agents", "build_script_build", "program", 0.25, 0.125, 0.25, 0.5),
    unit("wf-agents", "wf_agents", "test", 2.0, 0.5, 4.5, 3.0),
]
ROWS = {"library": {"count": 1, "seconds": 2.0}, "program": {"count": 2, "seconds": 1.75},
        "test": {"count": 4, "seconds": 6.5}, "third-party": {"count": 0, "seconds": 0.0},
        "links": {"count": 6, "seconds": 2.125}, "cargo": {"seconds": 0.625}, "total": {"seconds": 13.0}}
RESULT = {"rows": ROWS, "units": UNITS, "third_party": [], "build_scripts": ["wf-agents"], "wrappers": 0.5,
          "wall": 9.0}


class Sides:
    """The checkouts of the base and the candidate, each with the members its file `members` names and the result of
    its cold build, `result` with the units of those members alone; the candidate holds the stand-in tool, and each
    side has a scratch directory."""

    def __init__(self, tmp: Path, base=("lower", "wf-agents"), candidate=("lower", "wf-agents"), result=RESULT):
        self.tmp, self.log, self.rows = tmp, tmp / "log", tmp / "rows"
        for side, members in (("base", base), ("candidate", candidate)):
            (tmp / side).mkdir()
            (tmp / side / "members").write_text("\n".join(members) + "\n")
            units = [u for u in result["units"] if u["package"] in members]
            (tmp / side / "result.json").write_text(json.dumps(dict(result, units=units)))
        (tmp / "candidate/ci").mkdir()
        (tmp / "candidate/ci/whole_rebuild.py").write_text(TOOL)
        (tmp / "bin").mkdir()
        (tmp / "bin/cargo").write_text(f"#!{sys.executable}\n{CARGO}")
        (tmp / "bin/cargo").chmod(0o755)

    def environ(self, side: str, arguments: str, **extra: str) -> dict:
        environ = dict(os.environ, MEASURE_SIDE=side, MEASURE_CANDIDATE=str(self.tmp / "candidate"),
                       MEASURE_BASE=str(self.tmp / "base"), MEASURE_SCRATCH=str(self.tmp / "scratch" / side),
                       MEASURE_ARGUMENTS=arguments, MEASURE_ROWS=str(self.rows), STAND_IN_LOG=str(self.log),
                       CARGO_BUILD_JOBS="4",
                       PATH=f"{self.tmp / 'bin'}{os.pathsep}{os.environ['PATH']}")
        environ.update(extra)
        return {key: value for key, value in environ.items() if value is not None}

    def run(self, side: str, phase: str, arguments: str = "piece=tests", *more: str, **extra: str):
        """Runs the measurement in the checkout of `side`, and returns its exit code, what it said on its standard
        error, what it wrote to its rows, and the calls the stand-ins logged; the rows and the log start empty."""
        self.rows.write_text("")
        self.log.write_text("")
        args = [phase, "--tests-profile", "ci", "--clippy=-D warnings"] + list(more)
        err, previous = io.StringIO(), os.getcwd()
        os.chdir(self.tmp / side)
        try:
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
                code = cb.main(args, self.environ(side, arguments, **extra))
        finally:
            os.chdir(previous)
        calls = [json.loads(line) for line in self.log.read_text().splitlines()]
        return code, err.getvalue(), self.rows.read_text().splitlines(), calls

    def measured(self, side: str, arguments: str = "piece=tests") -> dict:
        """The metrics a side writes after it prepared, by name."""
        code, said, _, _ = self.run(side, "prepare", arguments)
        assert code == 0, said
        code, said, written, _ = self.run(side, "time", arguments)
        assert code == 0, said
        return {metric: float(value) for metric, value in (line.split(",") for line in written)}


class Request(unittest.TestCase):
    def test_each_text_that_is_not_one_piece_is_refused_in_every_phase_before_anything_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            s = Sides(Path(tmp))
            for text in ("", "piece=", "piece=both", "piece=tests piece=lint", "tests", "piece=tests,lint",
                         "file=a.rs"):
                for phase in ("pieces", "prepare", "time"):
                    with self.subTest(text=text, phase=phase):
                        code, said, written, calls = s.run("base", phase, text)
                        self.assertEqual((code, written, calls), (1, [], []))
                        self.assertIn("is not one word piece=tests or piece=lint", said)

    def test_the_piece_asked_for_is_the_one_written(self):
        with tempfile.TemporaryDirectory() as tmp:
            s = Sides(Path(tmp))
            self.assertEqual(s.run("candidate", "pieces", "piece=tests")[:3], (0, "", ["tests"]))
            self.assertEqual(s.run("candidate", "pieces", " piece=lint ")[:3], (0, "", ["lint"]))


class Build(unittest.TestCase):
    def test_tests_builds_in_its_profile_and_lint_with_clippys_arguments_each_in_a_directory_of_its_own(self):
        with tempfile.TemporaryDirectory() as tmp:
            s = Sides(Path(tmp))
            manifest = ["--manifest-path", str((Path(tmp) / "base").resolve() / "Cargo.toml")]
            scratch = Path(tmp) / "scratch" / "base"
            for piece, build in (("tests", ["--profile", "ci"]), ("lint", ["--clippy=-D warnings"])):
                with self.subTest(piece=piece):
                    _, said, _, prepared = s.run("base", "prepare", f"piece={piece}")
                    _, said, _, timed = s.run("base", "time", f"piece={piece}")
                    tools = [call for call in prepared + timed if "tool" in call]
                    self.assertEqual([call["tool"][:len(call["tool"]) - len(build) - 2] for call in tools],
                                     [["--prepare"], ["--cold", "--json", timed[0]["tool"][2]]], said)
                    self.assertEqual({tuple(call["tool"][-len(build) - 2:]) for call in tools},
                                     {tuple(build + manifest)})
                    # The piece's own directory, no incremental cache, and no limit on jobs, which the caller had.
                    self.assertEqual({(call["target"], call["incremental"], call["jobs"]) for call in tools},
                                     {(str(scratch / piece), "0", None)})

    def test_time_reads_the_packages_prepare_kept_and_starts_no_cargo_metadata(self):
        with tempfile.TemporaryDirectory() as tmp:
            s = Sides(Path(tmp))
            _, _, _, prepared = s.run("base", "prepare")
            code, said, _, timed = s.run("base", "time")
            self.assertEqual(code, 0, said)
        self.assertEqual(len([call for call in prepared if "cargo" in call]), 2,
                         "its own checkout, then the candidate's")
        self.assertEqual([call for call in timed if "cargo" in call], [])

    def test_a_side_that_did_not_prepare_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            code, said, written, calls = Sides(Path(tmp)).run("base", "time")
        self.assertEqual((code, written, calls), (1, [], []))
        self.assertIn("which its prepare phase writes", said)


class Metrics(unittest.TestCase):
    def test_the_metrics_and_each_packages_columns_are_the_tools_result_summed_by_hand(self):
        with tempfile.TemporaryDirectory() as tmp:
            got = Sides(Path(tmp)).measured("base")
        self.assertEqual({k: got[k] for k in ("clock", "total", "compiling", "linking", "cargo", "units", "ncpu")},
                         {"clock": 9.0, "total": 13.0, "compiling": 10.25, "linking": 2.125, "cargo": 0.625,
                          "units": 7.0, "ncpu": float(os.cpu_count())})
        lower = {"c_lib_lower": 2.0, "w_lib_lower": 2.5, "s_lib_lower": 0.5, "m_lib_lower": 1.5,
                 "c_libtest_lower": 3.5, "w_libtest_lower": 4.0, "s_libtest_lower": 2.0,
                 # Two test programs: their seconds added, the first beginning.
                 "c_tests_lower": 2.0, "w_tests_lower": 2.5, "s_tests_lower": 2.5,
                 "c_bin_lower": 0.0, "w_bin_lower": 0.0, "s_bin_lower": 0.0}
        # No library, so no metadata; the build script has no column, and its compile is in `compiling`.
        program = {"c_lib_wf-agents": 0.0, "w_lib_wf-agents": 0.0, "s_lib_wf-agents": 0.0, "m_lib_wf-agents": 0.0,
                   "c_libtest_wf-agents": 2.5, "w_libtest_wf-agents": 3.0, "s_libtest_wf-agents": 4.5,
                   "c_tests_wf-agents": 0.0, "w_tests_wf-agents": 0.0, "s_tests_wf-agents": 0.0,
                   "c_bin_wf-agents": 2.0, "w_bin_wf-agents": 2.0, "s_bin_wf-agents": 4.0}
        self.assertEqual({k: v for k, v in got.items() if k.endswith("_lower")}, lower)
        self.assertEqual({k: v for k, v in got.items() if k.endswith("_wf-agents")}, program)
        self.assertEqual(len(got), 7 + 13 * 2)

    def test_a_library_whose_metadata_is_not_written_apart_is_ready_when_it_ends(self):
        units = [unit("lower", "lower", "library", 2.0, 0.0, 0.5, 2.5)]
        self.assertIn(("m_lib_lower", 3.0), cb.columns(["lower"], units))

    def test_a_side_that_lacks_a_package_writes_its_columns_as_0_and_the_same_columns_as_the_other(self):
        # The base lacks `upper`, which the candidate adds; the candidate lacks `wf-agents`, which the base has built.
        for base, candidate, lacker, lacking in ((("lower", "wf-agents"), ("lower", "wf-agents", "upper"), "base",
                                                  "upper"),
                                                 (("lower", "wf-agents"), ("lower",), "candidate", "wf-agents")):
            with self.subTest(base=base, candidate=candidate), tempfile.TemporaryDirectory() as tmp:
                s = Sides(Path(tmp), base, candidate)
                of = {side: s.measured(side) for side in ("base", "candidate")}
                self.assertEqual(list(of["base"]), list(of["candidate"]))
                held = [k for k in of["base"] if k.endswith(f"_{lacking}")]
                self.assertEqual(len(held), 13)
                self.assertEqual({of[lacker][k] for k in held}, {0.0})
        self.assertNotEqual({of["base"][k] for k in held}, {0.0}, "the base built wf-agents")


class Refused(unittest.TestCase):
    def test_prepare_with_no_base_given_is_refused_before_anything_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            code, said, _, calls = Sides(Path(tmp)).run("base", "prepare", MEASURE_BASE=None)
        self.assertEqual((code, calls), (1, []))
        self.assertIn("the harness gave no MEASURE_BASE", said)

    def test_a_cold_build_that_compiled_a_third_party_crate_is_refused_naming_it(self):
        compiled = dict(RESULT, third_party=["serde"])
        with tempfile.TemporaryDirectory() as tmp:
            s = Sides(Path(tmp), result=compiled)
            s.run("base", "prepare")
            code, said, written, _ = s.run("base", "time", STAND_IN_EXIT="1")
        self.assertEqual((code, written), (1, []))
        self.assertIn("the cold build in the base checkout compiled the third-party crates serde", said)

    def test_a_tool_that_fails_is_refused_with_the_end_of_its_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            s = Sides(Path(tmp))
            code, said, _, _ = s.run("base", "prepare", STAND_IN_EXIT="2")
            self.assertEqual(code, 1)
            self.assertIn("whole_rebuild.py failed with 2 in the base checkout", said)
            self.assertIn("the tool's own output", said)
            s.run("base", "prepare")
            code, said, written, _ = s.run("base", "time", STAND_IN_EXIT="2")
        self.assertEqual((code, written), (1, []))
        self.assertIn("whole_rebuild.py failed with 2 in the base checkout", said)


if __name__ == "__main__":
    unittest.main()
