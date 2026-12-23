#!/usr/bin/env python3
"""Tests of `new_test_limit.py`, the gate that fails a pull request where a test it adds took longer than the limit the
declaration writes for one test. Each case writes a declaration, the results of a run and the sources of a base to a
temporary directory and calls the script's functions or its whole run on them; nothing is built or run. Run it with
`python3 ci/new_test_limit_test.py` from any directory (it needs a python with `tomllib`, from 3.11).
"""

import contextlib
import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "new_test_limit.py"
spec = importlib.util.spec_from_file_location("new_test_limit", SCRIPT)
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)

# The sources of a base: a Rust workspace with one test, `tests::fast_one` of the library `lower`, and a page whose
# file `src/view.test.ts` holds `a view > shows it` and a test whose title is built as the tests run.
BASE = {
    "Cargo.toml": '[workspace]\nmembers = ["crates/*"]\n',
    "crates/lower/Cargo.toml": '[package]\nname = "lower"\n',
    "crates/lower/src/lib.rs": "#[cfg(test)]\nmod tests;\n",
    "crates/lower/src/tests.rs": "#[test]\nfn fast_one() {}\n",
    "client/src/view.test.ts": (
        "import { describe, it } from 'vitest';\n"
        "describe('a view', () => {\n"
        "  it('shows it', () => {});\n"
        "  it.each([1, 2])('counts %d', () => {});\n"
        "});\n"
    ),
}


def write(root: Path, files: dict):
    for path, text in files.items():
        path = root / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def junit(cases) -> str:
    """JUnit of these cases, each its unit, its name, its time in seconds, and the element it ends in, if any."""
    suites = {}
    for unit, name, seconds, ended in cases:
        inner = f"<{ended}/>" if ended else ""
        suites.setdefault(unit, []).append(f'<testcase name="{name}" time="{seconds}">{inner}</testcase>')
    body = "".join(f'<testsuite name="{unit}">{"".join(cases)}</testsuite>' for unit, cases in suites.items())
    return f"<testsuites>{body}</testsuites>"


class Run:
    """A declaration, the results of a run and of its two runs again and a base, in a temporary directory, and what the
    gate says of them. The runs again read as the run did where they are not given."""

    def __init__(self, limit='"200ms"', results=None, base=BASE, again=None, names=False):
        self.dir = tempfile.TemporaryDirectory()
        root = Path(self.dir.name)
        declaration = "[ci]\n" + (f"test_too_long = {limit}\n" if limit is not None else "")
        write(root, {"wf-agents.toml": declaration})
        write(root / "results", results or {})
        write(root / "base", base)
        for n, files in enumerate(again if again is not None else [results or {}] * 2, 1):
            write(root / "again" / str(n), files)
        self.names = root / "names"
        self.args = [
            "--declaration", str(root / "wf-agents.toml"),
            "--results", str(root / "results"),
            "--base", str(root / "base"),
            *(["--names", str(self.names)] if names else ["--again", str(root / "again")]),
        ]

    def said(self):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = gate.main(self.args)
        self.written = {p.name: p.read_text(encoding="utf-8") for p in self.names.glob("*")}
        self.dir.cleanup()
        return code, out.getvalue(), err.getvalue()


class Limit(unittest.TestCase):
    # The limit is read as the engine reads it (`flow::agents::span`), so that the gate and the engine hold a test to
    # the same time; a time that is none is refused, and so is a limit of no time.
    def test_a_limit_is_read_as_the_engine_reads_it(self):
        for written, millis in [("200ms", 200), ("2s", 2000), ("1m", 60_000), (" 5ms ", 5), ("1h", 3_600_000)]:
            self.assertEqual(gate.span_millis(written), millis, written)
        for wrong in ["200", "ms", "0ms", "1.5s", "-1s", "2 s", "200MS"]:
            with self.assertRaises(gate.Failure, msg=wrong):
                gate.span_millis(wrong)

    # A declaration that writes no limit judges nothing, whatever a test took; one whose limit is no time stops the gate.
    def test_no_limit_judges_nothing_and_a_wrong_one_stops_the_gate(self):
        results = {"test.xml": junit([("upper", "tests::slow", "9.0", None)])}
        code, out, _ = Run(limit=None, results=results).said()
        self.assertEqual(code, 0)
        self.assertIn("writes no limit", out)
        code, _, err = Run(limit="200", results=results).said()
        self.assertEqual(code, 2)
        self.assertIn("test_too_long", err)


class Cases(unittest.TestCase):
    # A testcase is of the innermost testsuite that holds it; it passed where it ends in no failure, error or skip; its
    # time is in whole milliseconds rounded, as the engine reads it.
    def test_cases_are_read_as_the_engine_reads_junit(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            write(root, {
                "test.xml": (
                    '<testsuites><testsuite name="outer"><testsuite name="inner">'
                    '<testcase name="a" time="0.2005"/></testsuite>'
                    '<testcase name="b" time="0.3"><failure/></testcase>'
                    '<testcase name="c" time="0.3"><error/></testcase>'
                    '<testcase name="d" time="0.3"><skipped/></testcase>'
                    '<testcase name="e"/></testsuite></testsuites>'
                ),
                "page tests.xml": '<testsuite name="src/x.test.ts"><testcase name="f" time="1"/></testsuite>',
            })
            self.assertEqual(
                sorted(gate.cases_of(root)),
                [
                    ("inner", "a", True, 200),
                    ("outer", "b", False, 300),
                    ("outer", "c", False, 300),
                    ("outer", "d", None, 300),
                    ("outer", "e", True, None),
                    ("src/x.test.ts", "f", True, 1000),
                ],
            )

    # Results that cannot be read stop the gate: none is taken for a run with no slow test.
    def test_results_that_cannot_be_read_stop_the_gate(self):
        code, _, err = Run(results={}).said()
        self.assertEqual(code, 2)
        self.assertIn("holds no JUnit file", err)
        code, _, err = Run(results={"test.xml": "<testsuites>"}).said()
        self.assertEqual(code, 2)
        self.assertIn("cannot be read as JUnit", err)


class Judged(unittest.TestCase):
    # A test the pull request adds that passed and took longer than the limit fails the gate, said with what it took;
    # a test the base holds, Rust or page, by its name or by the pattern of a name built as the tests run, is main's and
    # is not judged; nor is a nightly test, by its name or its unit; nor a test that failed, nor one at the limit. Fails
    # where a test main has already holds a pull request back, which is how the engine held every work after a pull
    # request merged slow tests outside it.
    def test_only_a_slow_test_the_base_does_not_hold_fails_the_gate(self):
        results = {
            "test.xml": junit([
                ("lower", "tests::fast_one", "0.9", None),
                ("lower", "tests::new_one", "0.535", None),
                ("upper", "tests::moved_here", "0.25", None),
                ("upper", "tests::failed", "0.9", "failure"),
                ("lower", "tests::at_the_limit", "0.2", None),
                ("night", "tests::any", "9", None),
                ("lower", "tests::nightly_one", "9", None),
            ]),
            "page tests.xml": junit([
                ("src/view.test.ts", "a view > shows it", "0.7", None),
                ("src/view.test.ts", "a view > counts 2", "0.7", None),
                ("src/view.test.ts", "a view > saves it", "0.4", None),
                ("src/other.test.ts", "a view > shows it", "0.3", None),
            ]),
            "rust-nightly-tests.txt": "night\nlower\ttests::nightly_one\n",
        }
        code, out, err = Run(results=results).said()
        self.assertEqual((code, err), (1, ""), out)
        added = out.split("These tests the pull request adds took longer than the limit of 200 ms in all three readings:\n")[1]
        self.assertEqual(
            added.splitlines()[:4],
            [
                "  tests::new_one (lower)",
                "  a view > saves it (src/view.test.ts)",
                "  a view > shows it (src/other.test.ts)",
                "  tests::moved_here (upper)",
            ],
        )
        for name in ["tests::fast_one (lower)", "a view > shows it (src/view.test.ts)", "a view > counts 2"]:
            self.assertIn(f"not judged, on main already: {name}", out)
        self.assertIn("not judged, a nightly test, which takes what it takes: tests::any (night)", out)
        self.assertIn("not judged, a nightly test, which takes what it takes: tests::nightly_one (lower)", out)
        self.assertNotIn("tests::failed", out)
        self.assertNotIn("tests::at_the_limit", out)

    # Where every slow test is main's, the gate passes and says why each was not judged.
    def test_a_run_whose_slow_tests_are_all_mains_passes(self):
        results = {"test.xml": junit([("lower", "tests::fast_one", "0.9", None)])}
        code, out, _ = Run(results=results).said()
        self.assertEqual(code, 0, out)
        self.assertIn("No test the pull request adds took longer than the limit.", out)
        self.assertIn("not judged, on main already: tests::fast_one (lower), 900 ms", out)

    # A base that is no checkout stops the gate rather than taking every test for the pull request's.
    def test_a_base_that_cannot_be_read_stops_the_gate(self):
        run = Run(results={"test.xml": junit([("lower", "tests::fast_one", "0.9", None)])})
        run.args[run.args.index("--base") + 1] += "-missing"
        code, _, err = run.said()
        self.assertEqual(code, 2)
        self.assertIn("is no directory", err)


# A run with one slow test the pull request adds, in the Rust tests of `lower`, at this many seconds.
def slow(seconds="0.3", ended=None, unit="lower", name="tests::new_one"):
    return {"test.xml": junit([(unit, name, seconds, ended)])}


class Again(unittest.TestCase):
    # The tests judged over the limit are written by the language that runs them again, and those the base holds or a
    # nightly group holds are not; where none is, both files are empty. Fails where a slow page test is given to the
    # Rust runner, whose missing reading would stop the gate.
    def test_the_names_to_run_again_are_written_by_language(self):
        results = {
            "test.xml": junit([("lower", "tests::new_one", "0.5", None), ("lower", "tests::fast_one", "0.9", None)]),
            "page tests.xml": junit([("src/view.test.ts", "a view > saves it", "0.4", None)]),
        }
        run = Run(results=results, names=True)
        code, out, err = run.said()
        self.assertEqual((code, err), (0, ""), out)
        self.assertEqual(run.written, {"rust": "tests::new_one\n", "page": "a view > saves it\n"})
        for none in [{"test.xml": junit([("lower", "tests::fast_one", "0.9", None)])}]:
            run = Run(results=none, names=True)
            self.assertEqual(run.said()[0], 0)
            self.assertEqual(run.written, {"rust": "", "page": ""})

    # Over the limit in the run and both runs again fails, naming the three times; one reading within it, in either run
    # again, does not. Fails where a single slow reading holds a pull request back.
    def test_only_three_readings_over_the_limit_fail(self):
        code, out, _ = Run(results=slow("0.3"), again=[slow("0.25"), slow("0.21")]).said()
        self.assertEqual(code, 1, out)
        self.assertIn("tests::new_one (lower): 300 ms in the run, then 250 ms, 210 ms", out)
        for again in [[slow("0.1"), slow("0.3")], [slow("0.3"), slow("0.2")]]:
            code, out, _ = Run(results=slow("0.3"), again=again).said()
            self.assertEqual(code, 0, out)
            self.assertIn("No test the pull request adds took longer than the limit in all three readings.", out)

    # A test of the same name in another unit is no reading of this one, however it came out.
    def test_a_test_of_the_name_in_another_unit_is_not_read(self):
        both = {"test.xml": junit([
            ("lower", "tests::new_one", "0.1", None),
            ("upper", "tests::new_one", "9", "failure"),
        ])}
        code, out, _ = Run(results=slow("0.3"), again=[both, both]).said()
        self.assertEqual(code, 0, out)

    # A test that fails when run again fails the gate, though it took less than the limit.
    def test_a_test_that_fails_when_run_again_fails(self):
        code, out, _ = Run(results=slow("0.3"), again=[slow("0.3"), slow("0.1", "failure")]).said()
        self.assertEqual(code, 1, out)
        self.assertIn("failed when run again:\n  tests::new_one (lower)", out)

    # A run again that did not run the test, skipped it, gave no time for it or gave no results stops the gate: a
    # missing reading is taken for no pass.
    def test_a_missing_reading_is_no_pass(self):
        elsewhere = slow("0.1", unit="upper")
        unread = "a run again gives no passed reading with a time of: tests::new_one (lower)"
        for missing, why in [
            (elsewhere, unread),
            (slow("0.1", "skipped"), unread),
            (slow(""), unread),
            ({}, "the runs again cannot be read: "),
        ]:
            code, out, err = Run(results=slow("0.3"), again=[slow("0.3"), missing]).said()
            self.assertEqual(code, 2, (missing, out, err))
            self.assertIn(why, err, (missing, out))


if __name__ == "__main__":
    unittest.main()
