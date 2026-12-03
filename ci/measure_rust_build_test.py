#!/usr/bin/env python3
"""Tests of `measure_rust_build.py`, the measurement `rust-build`: its reading of the request's text, the paths it
refuses, the line it puts on top of a file and takes away, and both phases run on a checkout made in a temporary
directory with stand-ins, short Python scripts, in place of `whole_rebuild.py` and `fast_rust_tests.py`. Each scenario
that `research/carry-lower-crate-measured.md` writes down for a later measurement is read as the measurement reads it.
Run it with `python3 ci/measure_rust_build_test.py` from any directory.
"""

import contextlib
import importlib.util
import io
import json
import os
import re
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("measure_rust_build", HERE / "measure_rust_build.py")
rb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rb)

# The stand-ins log each call, a JSON line, to the file STAND_IN_LOG names: the tool, its arguments, the build
# directory, the jobs, and the first line of the request's file where STAND_IN_FILE names it.
LOG = """
import json, os, sys
from pathlib import Path
def log(tool):
    first = None
    if os.environ.get("STAND_IN_FILE"):
        first = Path(os.environ["STAND_IN_FILE"]).read_text().splitlines()[0]
    with open(os.environ["STAND_IN_LOG"], "a") as out:
        out.write(json.dumps({"tool": tool, "args": sys.argv[1:], "target": os.environ.get("CARGO_TARGET_DIR"),
                              "jobs": os.environ.get("CARGO_BUILD_JOBS"), "first": first}) + "\\n")
def after(flag):
    return sys.argv[sys.argv.index(flag) + 1] if flag in sys.argv else None
"""
WHOLE = LOG + """
log("whole")
if after("--json"):
    rows = {"library": {"count": 3, "seconds": 4.5}, "program": {"count": 0, "seconds": 0.0},
            "test": {"count": 2, "seconds": 9.0}, "third-party": {"count": 0, "seconds": 0.0},
            "links": {"count": 2, "seconds": 1.0}, "cargo": {"seconds": 0.4}, "total": {"seconds": 14.9}}
    Path(after("--json")).write_text(json.dumps({"crates": [{"crate": "lowest", "rows": rows}]}))
"""
FAST = LOG + """
log("fast")
if os.environ.get("STAND_IN_OTHERS"):
    Path(after("--others")).write_text(os.environ["STAND_IN_OTHERS"] + "\\n")
if after("--json"):
    pieces = {"finding": 0.1, "preparing": 0.0, "cargo": 0.5, "compiling": 3.0, "linking": 0.6, "tests": 0.4,
              "own": 0.2}
    Path(after("--json")).write_text(json.dumps({"pieces": pieces, "total": 4.8}))
print("the fast check's own output")
sys.exit(int(os.environ.get("STAND_IN_EXIT", "0")))
"""


class Checkout:
    """A checkout with a Rust file, a candidate holding the stand-in tools, and a scratch directory."""

    def __init__(self, tmp: Path, side: str = "base", arguments: str = "", **extra):
        self.root, self.candidate, self.log = tmp / side, tmp / "candidate-tools", tmp / "log"
        (self.root / "crates/upper/src").mkdir(parents=True)
        self.file = self.root / "crates/upper/src/lib.rs"
        self.original = b"//! The upper crate.\n#![forbid(unsafe_code)]\npub fn f() {}\n"
        self.file.write_bytes(self.original)
        (self.candidate / "ci").mkdir(parents=True)
        (self.candidate / "ci/whole_rebuild.py").write_text(WHOLE)
        (self.candidate / "ci/fast_rust_tests.py").write_text(FAST)
        self.rows = tmp / "rows"
        self.rows.touch()
        self.environ = dict(os.environ, MEASURE_SIDE=side, MEASURE_CANDIDATE=str(self.candidate),
                            MEASURE_SCRATCH=str(tmp / "scratch" / side), MEASURE_ARGUMENTS=arguments,
                            MEASURE_ROWS=str(self.rows), STAND_IN_LOG=str(self.log), STAND_IN_FILE=str(self.file),
                            **extra)

    def run(self, *args: str):
        """Runs the measurement in the checkout, the processor it holds a tool to recorded, and returns its exit code,
        what it said on its standard error, and the processors asked for."""
        cores, err = [], io.StringIO()
        previous = os.getcwd()
        os.chdir(self.root)
        try:
            with mock.patch.object(rb, "pin", side_effect=lambda core: cores.append(core)), \
                    contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
                code = rb.main(list(args), self.environ)
        finally:
            os.chdir(previous)
        return code, err.getvalue(), cores

    def calls(self) -> list:
        return [json.loads(line) for line in self.log.read_text().splitlines()] if self.log.exists() else []

    def written(self) -> list:
        return [tuple(line.split(",")) for line in self.rows.read_text().splitlines()]


TESTS = "upper::tests::a,upper::tests::b"


class Arguments(unittest.TestCase):
    def test_no_words_ask_for_the_whole_rebuild_alone_and_a_file_with_tests_for_a_request_too(self):
        self.assertIsNone(rb.parse("  "))
        request = rb.parse(f"file=crates/a.rs tests={TESTS} candidate_file=crates/b/a.rs")
        self.assertEqual((request.file, request.tests), ("crates/a.rs", ["upper::tests::a", "upper::tests::b"]))
        self.assertEqual([request.file_of(s) for s in ("base", "twin", "candidate")],
                         ["crates/a.rs", "crates/a.rs", "crates/b/a.rs"])
        self.assertEqual(rb.parse("tests=x file=crates/a.rs").file_of("candidate"), "crates/a.rs")

    def test_each_text_that_does_not_say_one_request_is_refused_with_why(self):
        for text, why in [
            ("file", "'file' is not `key=value`"),
            ("test=x file=a.rs", "test is no key of rust-build's"),
            ("file=a.rs file=b.rs tests=x", "file is given twice"),
            ("file= tests=x", "file is given no value"),
            ("file=a.rs", "file is given without tests"),
            ("tests=x", "tests is given without file"),
            ("candidate_file=a.rs", "candidate_file is given without file"),
            ("file=a.rs tests=x,,y", "tests holds an empty name"),
        ]:
            with self.subTest(text=text):
                with self.assertRaises(rb.Refused) as refused:
                    rb.parse(text)
                self.assertIn(why, str(refused.exception))

    def test_the_scenarios_the_research_writes_down_are_requests_the_measurement_reads(self):
        note = (HERE.parent / "research/carry-lower-crate-measured.md").read_text(encoding="utf-8")
        blocks = re.findall(r"^```arguments\n(.*?)^```", note, re.MULTILINE | re.DOTALL)
        self.assertEqual(len(blocks), 1, "the note writes its scenarios in one block of `arguments`")
        scenarios = [line.split(": ", 1) for line in blocks[0].splitlines() if line.strip()]
        self.assertEqual([label for label, _ in scenarios], ["(i)", "(iii)", "(iv)"])
        for label, text in scenarios:
            with self.subTest(scenario=label):
                request = rb.parse(text)
                self.assertTrue(request.file.endswith(".rs"))
                self.assertGreaterEqual(len(request.tests), 3)
                # Each character is one the engine lets an agent give a measurement.
                self.assertRegex(text, r"^[A-Za-z0-9 _\-.,/:=+]+$")


class Paths(unittest.TestCase):
    def test_a_path_that_is_not_a_rust_file_inside_the_checkout_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "root"
            (root / "src").mkdir(parents=True)
            (root / "src/lib.rs").write_text("")
            (root / "Cargo.toml").write_text("")
            (Path(tmp) / "outside.rs").write_text("")
            (root / "src/away.rs").symlink_to(Path(tmp) / "outside.rs")
            self.assertEqual(rb.inside(root, "src/lib.rs"), root / "src/lib.rs")
            for path, why in [
                (str(root / "src/lib.rs"), "absolute or holds .."),
                ("src/../src/lib.rs", "absolute or holds .."),
                ("../outside.rs", "absolute or holds .."),
                ("Cargo.toml", "no Rust file"),
                ("src/missing.rs", "no file of the checkout"),
                ("src/away.rs", "no file of the checkout"),
                ("src", "no Rust file"),
            ]:
                with self.subTest(path=path):
                    with self.assertRaises(rb.Refused) as refused:
                        rb.inside(root, path)
                    self.assertIn(why, str(refused.exception))

    def test_the_line_goes_on_top_and_the_file_comes_back_byte_for_byte_whatever_happens(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "lib.rs"
            original = b"//! Docs.\r\n#![forbid(unsafe_code)]\npub fn f() {}"
            path.write_bytes(original)
            with rb.line_on_top(path):
                self.assertEqual(path.read_bytes(), rb.LINE + original)
            self.assertEqual(path.read_bytes(), original)
            with self.assertRaises(RuntimeError):
                with rb.line_on_top(path):
                    raise RuntimeError("the tool was stopped")
            self.assertEqual(path.read_bytes(), original)


class Phases(unittest.TestCase):
    def test_time_measures_the_whole_rebuild_and_the_request_on_one_core_and_writes_their_pieces(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkout(Path(tmp), arguments=f"file=crates/upper/src/lib.rs tests={TESTS}")
            code, said, cores = c.run("time", "--profile", "ci", "--core", "2")
            self.assertEqual((code, said), (0, ""))
            whole, timed, again = c.calls()
            scratch = Path(tmp) / "scratch/base"
            # The whole rebuild, held to the core, in a build directory of its own, its jobs held by its own tool.
            self.assertEqual(whole["tool"], "whole")
            self.assertEqual(whole["target"], str(scratch / "whole"))
            for flag in (["--lowest"], ["--profile", "ci"], ["--core", "2"],
                         ["--manifest-path", str(c.root.resolve() / "Cargo.toml")]):
                self.assertIn(" ".join(flag), " ".join(whole["args"]))
            # The request: on one core with one job, in its own build directory, with the line on top of the file.
            self.assertEqual((timed["tool"], timed["target"], timed["jobs"]), ("fast", str(scratch / "request"), "1"))
            self.assertEqual(timed["first"], rb.LINE.decode().rstrip("\n"))
            self.assertEqual(timed["args"][-2:], ["upper::tests::a", "upper::tests::b"])
            self.assertIn("--cargo-profile ci --profile ci", " ".join(timed["args"]))
            # Then once more, untimed, on every core, with the file as it was.
            self.assertEqual((again["tool"], again["jobs"], again["first"]), ("fast", None, "//! The upper crate."))
            self.assertNotIn("--json", again["args"])
            # whole_rebuild.py is given the core and holds its measured builds to it itself, and builds the file put
            # back on every core; the request is held to the core from outside.
            self.assertEqual(cores, [None, 2, None])
            self.assertEqual(c.file.read_bytes(), c.original)
            written = dict(c.written())
        self.assertEqual(list(written), [
            "whole-library", "whole-program", "whole-test", "whole-third-party", "whole-links", "whole-cargo",
            "whole-total", "request-finding", "request-preparing", "request-cargo", "request-compiling",
            "request-linking", "request-tests", "request-own", "request-total",
        ])
        self.assertEqual((written["whole-total"], written["request-total"]), ("14.900000", "4.800000"))
        # A piece that took no time is written as 0, not left out.
        self.assertEqual(written["request-preparing"], "0.000000")

    def test_with_no_request_only_the_whole_rebuild_is_measured(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkout(Path(tmp))
            self.assertEqual(c.run("time", "--profile", "ci", "--core", "2")[:2], (0, ""))
            self.assertEqual([call["tool"] for call in c.calls()], ["whole"])
            self.assertEqual([piece for piece, _ in c.written()][-1], "whole-total")

    def test_the_candidate_changes_the_file_at_its_own_path(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkout(Path(tmp), side="candidate", arguments=f"file=crates/gone.rs tests={TESTS} "
                                                                 "candidate_file=crates/upper/src/lib.rs")
            self.assertEqual(c.run("time", "--profile", "ci", "--core", "2")[:2], (0, ""))
            self.assertEqual(c.calls()[1]["first"], rb.LINE.decode().rstrip("\n"))
            # The base has no such file at the candidate's path: it is refused there before anything is built.
            c.environ["MEASURE_SIDE"] = "base"
            c.log.unlink()
            code, said, _ = c.run("time", "--profile", "ci", "--core", "2")
            self.assertEqual(code, 1)
            self.assertIn("crates/gone.rs is no file of the checkout", said)
            self.assertEqual(c.calls(), [])

    def test_a_request_that_ran_no_test_or_failed_is_refused_and_its_file_comes_back(self):
        for extra, why in [
            ({"STAND_IN_OTHERS": "upper::tests::b"}, "no test program of the base checkout holds upper::tests::b"),
            ({"STAND_IN_EXIT": "1"}, "fast_rust_tests.py failed with 1 in the base checkout"),
        ]:
            with self.subTest(why=why), tempfile.TemporaryDirectory() as tmp:
                c = Checkout(Path(tmp), arguments=f"file=crates/upper/src/lib.rs tests={TESTS}", **extra)
                code, said, _ = c.run("time", "--profile", "ci", "--core", "2")
                self.assertEqual(code, 1)
                self.assertIn(why, said)
                self.assertEqual(c.file.read_bytes(), c.original)
                self.assertEqual(c.written(), [], "a refused run writes no row")

    def test_a_text_that_is_refused_builds_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkout(Path(tmp), arguments="file=crates/upper/src/lib.rs")
            for phase in (["prepare", "--room-gib", "0"], ["time", "--core", "2"]):
                code, said, _ = c.run(*phase, "--profile", "ci")
                self.assertEqual(code, 1)
                self.assertIn("file is given without tests", said)
            self.assertEqual(c.calls(), [])

    def test_prepare_checks_the_room_then_builds_both_directories_on_every_core_untimed(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkout(Path(tmp), arguments=f"file=crates/upper/src/lib.rs tests={TESTS}")
            self.assertEqual(c.run("prepare", "--profile", "ci", "--room-gib", "0")[:2], (0, ""))
            whole, request = c.calls()
            self.assertEqual((whole["tool"], request["tool"]), ("whole", "fast"))
            self.assertNotIn("--core", whole["args"])
            self.assertNotIn("--json", whole["args"] + request["args"])
            self.assertEqual((request["jobs"], request["first"]), (None, "//! The upper crate."))
            self.assertEqual(c.written(), [])
            c.log.unlink()
            code, said, _ = c.run("prepare", "--profile", "ci", "--room-gib", "1e9")
            self.assertEqual(code, 1)
            self.assertIn("GiB free, and the two build directories of a side need 1e+09", said)
            self.assertEqual(c.calls(), [])


if __name__ == "__main__":
    unittest.main()
