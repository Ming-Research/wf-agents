#!/usr/bin/env -S python3 -I
"""Fails a pull request whose run has a test that the pull request adds and that took longer than the limit the
project's declaration writes for one test (`test_too_long` of `[ci]` in `wf-agents.toml`): the gate the engine's check
before a merge holds a work to, for a pull request merged outside the engine. It reads the run's own results, and the
results of two runs again of the tests they say are slow, and runs and builds nothing itself: the workflow runs those
tests again, each time on a machine of its own, as the engine does.

    new_test_limit.py --declaration FILE --results DIR --base DIR (--names DIR | --again DIR)
                      [--rust-root PATH] [--page-root PATH]

    --declaration FILE  the project's declaration, which writes the limit; a declaration that writes none judges nothing
    --results DIR       the results of the run, as the engine reads them: every `.xml` file under it is JUnit, and every
                        file whose name ends in `nightly-tests.txt` lists the tests run in the whole check on main
    --base DIR          a checkout of the commit the run is based on, the head of main the pull request's change is
                        merged into, whose sources say which tests main has
    --names DIR         writes the names of the tests judged over the limit in the results, one a line, the Rust tests'
                        to DIR/rust and the page tests' to DIR/page, both empty where none is, and judges nothing more
    --again DIR         gives the verdict: the results of the two runs again are in DIR/1 and DIR/2
    --rust-root PATH    the Rust workspace under the checkout, `.` by default
    --page-root PATH    the directory Vitest runs in under the checkout, `client` by default

Which tests it judges. A test, as the engine reads JUnit (`crates/carry/src/host/github/results.rs`), is the `name` of a
testcase in the unit that is the `name` of the innermost testsuite holding it; it passed where it has no `failure`,
`error` or `skipped`, and its time is its `time` in seconds, in whole milliseconds rounded. A test is judged where it
passed and took longer than the limit, the files of nightly tests do not name it or its unit, and the sources of the
base do not hold it: neither a Rust test of a test program whose nextest id is its unit (`fast_rust_tests.py`, which
reads the sources as nextest names their tests), nor a page test of the file that is its unit, by its name or by the
pattern of a name built as the tests run (`fast_page_tests.py`). Such a test is one the pull request adds, renames or
moves; a test main has already, however it reached main, is not judged, as the engine does not judge it before a merge.

What it takes to fail. A judged test fails the pull request only where it is over the limit in all three readings, the
results of the run and those of the two runs again, each matched by its unit and its name; one that took the limit or
less in either run again does not. A test that failed in a run again fails the pull request. A judged test with no
passed reading with a time in a run again, which did not run there, was skipped or has no results, is not judged, and
the script ends with 2: no reading is taken as a pass.

What it says. Each test that fails the pull request, with its three times and the limit, and what to do; it then ends
with 1. Where none does it ends with 0, and says how many tests took longer than the limit and why each was not judged.
Where the declaration, the results or the base cannot be read it says why and ends with 2.
"""

import argparse
import importlib.util
import re
import sys
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path

HERE = Path(__file__).resolve().parent

# The end of the name of a file of the results that lists the tests run in the whole check on main.
NIGHT_FILES = "nightly-tests.txt"

# The unit of a page test is its file, under the directory Vitest runs in; a Rust test's is its program's nextest id.
PAGE_UNIT = re.compile(r"\.[cm]?[jt]sx?$")

# How many runs again a test judged over the limit has to be over it in as well.
AGAIN = 2


class Failure(Exception):
    """Something the gate needs cannot be read; what it says is why."""


def load(name: str):
    """A script of this directory, read as a module: the readers of the sources that the fast checks use."""
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def span_millis(text: str) -> int:
    """A time as the declaration writes it, `200ms`, `2s`, `1m`, `1h` or `1d`, in milliseconds, as the engine reads it
    (`flow::agents::span`): digits, then the unit, and a millisecond or more."""
    text = text.strip()
    digits = len(text) - len(text.lstrip("0123456789"))
    number, unit = text[:digits], text[digits:]
    scale = {"ms": 1, "s": 1000, "m": 60_000, "h": 3_600_000, "d": 86_400_000}.get(unit)
    if not number or scale is None:
        raise Failure(f"{text!r} is no time such as 200ms or 2s")
    millis = int(number) * scale
    if millis == 0:
        raise Failure(f"{text!r} is no time a test can be held to: a limit is a millisecond or more")
    return millis


def limit_of(declaration: Path):
    """The limit the declaration writes for one test, in milliseconds; none where it writes none."""
    try:
        read = tomllib.loads(declaration.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as why:
        raise Failure(f"the declaration {declaration} cannot be read: {why}")
    written = (read.get("ci") or {}).get("test_too_long")
    if written is None:
        return None
    if not isinstance(written, str):
        raise Failure(f"test_too_long of [ci] in {declaration} is no time: {written!r}")
    try:
        return span_millis(written)
    except Failure as why:
        raise Failure(f"test_too_long of [ci] in {declaration}: {why}")


def millis_of(seconds: str):
    """A JUnit time in seconds, in whole milliseconds rounded, as the engine reads it; none where it is empty."""
    seconds = seconds.strip()
    if not seconds:
        return None
    try:
        value = float(seconds)
    except ValueError:
        raise Failure(f"{seconds!r} is no time in seconds")
    if not value >= 0 or value == float("inf"):
        raise Failure(f"{seconds!r} is no time in seconds")
    return int(round(value * 1000))


def cases_of(results: Path) -> list:
    """Every testcase of the JUnit files under `results`: its unit, its name, whether it passed (none where it was
    skipped) and its time."""
    files = sorted(p for p in results.rglob("*.xml") if p.is_file())
    if not files:
        raise Failure(f"{results} holds no JUnit file")
    cases = []
    for path in files:
        try:
            root = ET.parse(path).getroot()
        except (OSError, ET.ParseError) as why:
            raise Failure(f"{path} cannot be read as JUnit: {why}")
        # Each testcase is of the innermost testsuite that holds it.
        pending = [(root, root.get("name", "") if root.tag == "testsuite" else None)]
        while pending:
            node, unit = pending.pop()
            for child in node:
                if child.tag == "testsuite":
                    pending.append((child, child.get("name", "")))
                elif child.tag == "testcase":
                    cases.append(case_of(path, child, unit))
    return cases


def case_of(path: Path, case, unit):
    """A testcase of the file `path` in the unit `unit`: its unit, its name, whether it passed (none where it was
    skipped) and its time."""
    name = case.get("name")
    if name is None:
        raise Failure(f"{path} holds a testcase with no name")
    if unit is None:
        raise Failure(f"{path}: the testcase {name} is in no testsuite")
    if case.find("failure") is not None or case.find("error") is not None:
        passed = False
    else:
        passed = None if case.find("skipped") is not None else True
    try:
        millis = millis_of(case.get("time", ""))
    except Failure as why:
        raise Failure(f"{path}: the time of the test {name}: {why}")
    return unit, name, passed, millis


def nightly_of(results: Path):
    """The units and the tests the files of nightly tests under `results` name: a line with a tab is a unit and a test's
    name, a line with none a unit, all of whose tests it names."""
    units, tests = set(), set()
    for path in sorted(p for p in results.rglob(f"*{NIGHT_FILES}") if p.is_file()):
        try:
            lines = path.read_text(encoding="utf-8").splitlines()
        except (OSError, UnicodeDecodeError) as why:
            raise Failure(f"{path} cannot be read: {why}")
        for line in lines:
            if not line.strip():
                continue
            unit, tab, name = line.partition("\t")
            if tab:
                tests.add((unit.strip(), name.strip()))
            else:
                units.add(unit.strip())
    return units, tests


class Base:
    """The tests the sources of the base hold: the Rust tests by their program's nextest id and name, and the page tests
    by their file, each by its name or the pattern of a name built as the tests run."""

    def __init__(self, rust_root: Path, page_root: Path):
        rust, page = load("fast_rust_tests"), load("fast_page_tests")
        self.rust = set()
        if (rust_root / "Cargo.toml").is_file():
            try:
                reader = rust.Reader()
                for program in rust.workspace_programs(rust_root):
                    for name in reader.every_test(program):
                        self.rust.add((program.binary_id(), name))
            except rust.Failure as why:
                raise Failure(f"the Rust tests of the base cannot be read: {why}")
        self.page = {}
        if page_root.is_dir():
            try:
                for test in page.every_test(page_root):
                    self.page.setdefault(test.file, []).append(test)
            except page.Failure as why:
                raise Failure(f"the page tests of the base cannot be read: {why}")

    def has(self, unit: str, name: str) -> bool:
        if (unit, name) in self.rust:
            return True
        return any(
            test.name == name if test.name is not None else bool(test.pattern.fullmatch(name))
            for test in self.page.get(unit, [])
        )


def judge(limit, cases, nightly, base):
    """Of the tests that passed and took longer than the limit: those judged, the pull request's, and the others, each
    with why it is not judged, each as its unit, its name and its time, the slowest first."""
    units, tests = nightly
    slowest = {}
    for unit, name, passed, millis in cases:
        if passed and millis is not None and millis > limit:
            slowest[(unit, name)] = max(millis, slowest.get((unit, name), 0))
    judged, others = [], []
    for (unit, name), millis in sorted(slowest.items(), key=lambda kv: (-kv[1], kv[0])):
        if unit in units or (unit, name) in tests:
            others.append((unit, name, millis, "a nightly test, which takes what it takes"))
        elif base.has(unit, name):
            others.append((unit, name, millis, "on main already"))
        else:
            judged.append((unit, name, millis))
    return judged, others


def slow_in(limit, cases, nightly) -> bool:
    """Whether a test that passed took longer than the limit and is no nightly test, so that the base's tests matter."""
    units, tests = nightly
    return any(
        passed and millis is not None and millis > limit and unit not in units and (unit, name) not in tests
        for unit, name, passed, millis in cases
    )


def reading_of(cases, unit, name):
    """What the run again that gave these cases came to for the test: `failed`, its time where it passed with one (the
    slowest), and none where it has no passed test of its unit and name with a time."""
    own = [(passed, millis) for u, n, passed, millis in cases if (u, n) == (unit, name)]
    if any(passed is False for passed, _ in own):
        return "failed"
    times = [millis for passed, millis in own if passed and millis is not None]
    return max(times) if times else None


def verdict(limit, judged, again: Path) -> int:
    """Holds the tests judged over the limit in the results to the two runs again under `again`; returns the code."""
    if not judged:
        print("No test the pull request adds took longer than the limit.")
        return 0
    try:
        runs = [cases_of(again / str(n)) for n in range(1, AGAIN + 1)]
    except Failure as why:
        print(f"new_test_limit.py: the runs again cannot be read: {why}", file=sys.stderr)
        return 2
    slow, failed, unread = [], [], []
    for unit, name, millis in judged:
        readings = [reading_of(cases, unit, name) for cases in runs]
        said = ", ".join(
            "failed" if r == "failed" else "no reading" if r is None else f"{r} ms" for r in readings
        )
        print(f"  {name} ({unit}): {millis} ms in the run, then {said}")
        if None in readings:
            unread.append(f"{name} ({unit})")
        elif "failed" in readings:
            failed.append(f"{name} ({unit})")
        elif all(r > limit for r in readings):
            slow.append(f"{name} ({unit})")
    if unread:
        print(
            f"new_test_limit.py: a run again gives no passed reading with a time of: {'; '.join(unread)}",
            file=sys.stderr,
        )
        return 2
    if failed:
        print(f"These tests the pull request adds took longer than the limit of {limit} ms and failed when run again:")
        for test in failed:
            print(f"  {test}")
    if slow:
        print(f"These tests the pull request adds took longer than the limit of {limit} ms in all three readings:")
        for test in slow:
            print(f"  {test}")
        print(
            "Make each faster, do its work in memory, or, where it must take what it takes, move it to a nightly group "
            "(.config/nightly.toml). The first test of a page test file pays for the file's start: draw and use the "
            "file's page before its tests (`pageOfThisFile` in client/src/system/settings/harness.tsx)."
        )
    if failed or slow:
        return 1
    print("No test the pull request adds took longer than the limit in all three readings.")
    return 0


def write_names(directory: Path, judged):
    """Writes the names of the judged tests, one a line, the Rust tests' to `rust` and the page tests' to `page`."""
    directory.mkdir(parents=True, exist_ok=True)
    for file, page in (("rust", False), ("page", True)):
        names = sorted({name for unit, name, _ in judged if bool(PAGE_UNIT.search(unit)) == page})
        (directory / file).write_text("".join(f"{name}\n" for name in names), encoding="utf-8")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0], formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument("--declaration", required=True, help="the project's declaration, wf-agents.toml")
    parser.add_argument("--results", required=True, help="the directory of the run's results")
    parser.add_argument("--base", required=True, help="a checkout of the commit the run is based on")
    parser.add_argument("--rust-root", default=".", help="the Rust workspace under the base")
    parser.add_argument("--page-root", default="client", help="the directory Vitest runs in under the base")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--names", help="the directory the names of the tests to run again are written to")
    mode.add_argument("--again", help="the directory of the results of the runs again, in 1 and 2")
    options = parser.parse_args(argv)
    try:
        limit = limit_of(Path(options.declaration))
        if limit is None:
            print("The declaration writes no limit for one test, so no test's time is judged.")
            if options.names:
                write_names(Path(options.names), [])
            return 0
        cases = cases_of(Path(options.results))
        nightly = nightly_of(Path(options.results))
        base_dir = Path(options.base)
        if not base_dir.is_dir():
            raise Failure(f"the base {base_dir} is no directory")
        # Reading the base's sources is only worth its time where a test is over the limit.
        base = None
        if slow_in(limit, cases, nightly):
            base = Base(base_dir / options.rust_root, base_dir / options.page_root)
    except Failure as why:
        print(f"new_test_limit.py: {why}", file=sys.stderr)
        return 2
    judged, others = judge(limit, cases, nightly, base)
    print(f"The limit for one test is {limit} ms; {len(judged) + len(others)} of the {len(cases)} tests that ran took longer.")
    for unit, name, millis, why in others:
        print(f"  not judged, {why}: {name} ({unit}), {millis} ms")
    if options.names:
        write_names(Path(options.names), judged)
        for unit, name, millis in judged:
            print(f"  to run again: {name} ({unit}), {millis} ms")
        return 0
    return verdict(limit, judged, Path(options.again))


if __name__ == "__main__":
    sys.exit(main())
