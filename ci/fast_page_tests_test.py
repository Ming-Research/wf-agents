#!/usr/bin/env python3
"""Tests of `fast_page_tests.py`: the parts that need no Vitest. Each case reads the script as a module and calls one of
its functions on a small source, a small tree of test files written to a temporary directory, or a JUnit file; a whole
request runs on a stand-in for Vitest, a Node script that writes the JUnit file Vitest would. Run it with
`python3 ci/fast_page_tests_test.py` from any directory; it needs `node` on the PATH.
"""

import contextlib
import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import xml.etree.ElementTree as ET
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "fast_page_tests.py"
spec = importlib.util.spec_from_file_location("fast_page_tests", SCRIPT)
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)


def write(root: Path, files: dict):
    for path, text in files.items():
        path = root / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def not_found(results: Path) -> list:
    """What `page-not-found.xml` says as the engine reads it: each `unfound` property of the root element with the
    `near` properties after it, in order."""
    found = []
    for property in ET.parse(results / "page-not-found.xml").getroot().find("properties"):
        if property.get("name") == "unfound":
            found.append((property.get("value"), []))
        else:
            assert property.get("name") == "near", property.attrib
            found[-1][1].append(property.get("value"))
    return found


def names(source: str, file: str = "a.test.tsx") -> list:
    """Each test of `source` as the reading gives it: its kind and its name or pattern."""
    return [(t.kind, t.shown()) for t in fp.tests_of(source, file)]


class Reading(unittest.TestCase):
    def test_calls_in_comments_strings_regular_expressions_and_jsx_are_no_tests(self):
        source = r"""
import { describe, it } from 'vitest';
// it('in a line comment', () => {});
/* it('in a block comment', () => {}); */
describe('the page\'s list', () => {
  const s = "it('in a string')";
  const r = /it\('in a regex'\)[/]/g;
  const quote = /'/; it('after a regular expression', () => {});
  const half = 4 / 2; it('after a division', () => {});
  const t = `it('in a template ${ `nested ${'}'}` }')`;
  const view = <p title="it('in an attribute')">don't {'it("in an expression")'} it('in text')
    {list.map((x) => <i key={x}>{x}</i>)}</p>;
  if (a < b) it('after a comparison', () => {});
  it('after all of that', () => {});
});
"""
        self.assertEqual(names(source), [
            ("written", "the page's list > after a regular expression"),
            ("written", "the page's list > after a division"),
            ("written", "the page's list > after a comparison"),
            ("written", "the page's list > after all of that"),
        ])

    # TSX as TypeScript reads it: a comment may stand between the attributes of an opening tag, and a tag name may take
    # type arguments. Each element here closes, and stands inside another, whose closing tag must not be taken for its.
    def test_a_comment_or_a_type_argument_in_a_nested_opening_tag_leaves_the_file_readable(self):
        cases = {
            "a line comment among the attributes": (
                "const view = (\n  <div>\n    <Foo\n      // why\n      value={1}\n    >\n      text\n    </Foo>\n"
                "  </div>\n);\n"
            ),
            "a block comment among the attributes": "const view = <div><b /* why */>text</b></div>;\n",
            "type arguments of a tag": 'const view = <div><Select<string> value="a">text</Select></div>;\n',
            "nested type arguments of a tag": "const view = <div><List<Map<string, () => void>>>text</List></div>;\n",
            "a comment in a closing tag": "const view = <div><b>text</b /* why */></div>;\n",
        }
        for case, source in cases.items():
            with self.subTest(case):
                self.assertEqual(names(source + "it('after', () => {});\n"), [("written", "after")])

    def test_a_ts_file_has_no_jsx_and_its_generics_are_no_jsx(self):
        source = "const f = <T,>(x: T) => x;\nconst n = a<b ? 1 : 2;\nit('found', () => {});\n"
        self.assertEqual(names(source, "a.test.ts"), [("written", "found")])

    def test_each_title_is_written_or_a_pattern_of_how_it_is_built(self):
        source = r"""
import { describe, it, test } from 'vitest';
describe('outer', () => {
  describe("inner A", () => {
    it('written', () => {});
    it.skip('skipped' + ' and joined', () => {});
    it(`a template of ${theme}`, () => {});
    it(`a template without anything in it`, () => {});
    it.each([1, 2])('one of %s at %#, 100%%', (n) => {});
    test.skipIf(x).each`a | b`('with $a and $b', () => {});
    it(name, () => {});
  });
});
describe.each(['light', 'dark'])('in the %s theme', (theme) => {
  it.only('is drawn', () => {});
});
"""
        self.assertEqual(names(source), [
            ("written", "outer > inner A > written"),
            ("written", "outer > inner A > skipped and joined"),
            ("template", r"outer\ >\ inner\ A\ >\ a\ template\ of\ .*"),
            ("written", "outer > inner A > a template without anything in it"),
            ("each", r"outer\ >\ inner\ A\ >\ one\ of\ .*\ at\ .*,\ 100%"),
            ("each", r"outer\ >\ inner\ A\ >\ with\ .*\ and\ .*"),
            ("expression", r"outer\ >\ inner\ A\ >\ .*"),
            ("each", r"in\ the\ .*\ theme\ >\ is\ drawn"),
        ])

    def test_a_call_in_a_function_not_a_describes_own_may_stand_under_any_describes(self):
        source = """
import { describe, it } from 'vitest';
function checks(name) {
  describe('checks', function () {
    it('holds', () => {});
  });
}
const more = () => it('more', () => {});
describe('group', async function named() {
  it('own', () => {});
  THEMES.forEach((theme) => { it('per theme', () => {}); });
  checks('a');
});
"""
        tests = fp.tests_of(source, "a.test.ts")
        self.assertEqual([(t.kind, t.shown()) for t in tests], [
            ("place", r"(?:.* > )?checks\ >\ holds"),
            ("place", r"(?:.* > )?more"),
            ("written", "group > own"),
            ("place", r"(?:.* > )?per\ theme"),
        ])
        self.assertTrue(tests[0].pattern.fullmatch("group > checks > holds"))
        self.assertTrue(tests[3].pattern.fullmatch("group > per theme"))
        self.assertFalse(tests[3].pattern.fullmatch("group > per theme of mine"))

    def test_only_vitests_functions_are_read_by_the_names_the_file_gives_them(self):
        source = """
import { describe as group, it as check } from 'vitest';
import { test } from './testing';
const fixture = check.extend({ page: 1 });
group('renamed', () => {
  check('a check', () => {});
  fixture('with a fixture', () => {});
  test('not vitest', 'a helper of the file');
  /x/.test('not a test either');
  page.it('nor this');
});
"""
        self.assertEqual(names(source, "a.test.ts"), [
            ("written", "renamed > a check"),
            ("written", "renamed > with a fixture"),
        ])


class Files(unittest.TestCase):
    def test_the_test_files_are_those_vitests_default_include_finds(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write(root, {name: "" for name in [
                "src/a.test.ts", "src/b.spec.tsx", "src/c.browser.test.tsx", "src/d.test.mjs", "build/e.test.cts",
                "src/f.ts", "src/g.test.css", "node_modules/x/h.test.ts", ".git/i.test.ts", "src/j.test.ts.snap",
            ]})
            self.assertEqual(fp.test_files(root), [
                "build/e.test.cts", "src/a.test.ts", "src/b.spec.tsx", "src/c.browser.test.tsx", "src/d.test.mjs",
            ])


class Requests(unittest.TestCase):
    def test_each_name_goes_to_the_files_that_hold_it_or_whose_patterns_match_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write(root, {
                "src/a.test.ts": "describe('a', () => { it('one', () => {}); it(`per ${x}`, () => {}); });\n",
                "src/b.test.ts": (
                    "describe('a', () => { it('one', () => {}); });\ndescribe('b', () => { it('two', () => {}); });\n"
                ),
                "src/c.browser.test.tsx": "describe.each([1])('c %s', () => { it('three', () => {}); });\n",
            })
            request = fp.Request(fp.read_names([
                " a > one ", "b > two", "a > per light", "c 1 > three", "a > none", "", "b > two",
            ]), fp.every_test(root))
            self.assertEqual(request.files, {
                "a > one": ["src/a.test.ts", "src/b.test.ts"],
                "b > two": ["src/b.test.ts"],
                "a > per light": ["src/a.test.ts"],
                "c 1 > three": ["src/c.browser.test.tsx"],
            })
            self.assertEqual(request.unheld, ["a > none"])
            self.assertEqual(request.built, {"a > per light": ["template"], "c 1 > three": ["each"]})
            self.assertEqual(request.every_file(), ["src/a.test.ts", "src/b.test.ts", "src/c.browser.test.tsx"])

    def test_the_name_pattern_joins_the_titles_by_a_space_and_escapes_what_javascript_reads(self):
        self.assertEqual(
            fp.name_pattern(["a > b (c) [d] 1.5 * $x / y", "e"]),
            r"^(?:a b \(c\) \[d\] 1\.5 \* \$x \/ y|e)$",
        )


class NearNames(unittest.TestCase):
    HELD = ["a > one", "a > two", "b > c > one", "the page's list > shows a row of the table", "one"]

    def test_a_name_that_lost_its_describes_gets_the_names_it_has_now_the_fewest_parts_away_first(self):
        self.assertEqual(fp.near_names("two", self.HELD), ["a > two"])
        self.assertEqual(fp.near_names("one", self.HELD), ["one", "a > one", "b > c > one"])

    def test_a_name_that_gained_describes_gets_the_shorter_name_it_has_now(self):
        self.assertEqual(fp.near_names("old > a > two", self.HELD), ["a > two"])

    def test_with_no_name_that_differs_only_by_its_describes_names_that_share_half_their_words_are_given(self):
        self.assertEqual(
            fp.near_names("list > shows a row of a table", self.HELD),
            ["the page's list > shows a row of the table"],
        )
        self.assertEqual(fp.near_names("list > hides it", self.HELD), [])

    def test_no_more_than_three_names_are_given(self):
        held = [f"{x} > one" for x in "abcde"]
        self.assertEqual(fp.near_names("one", held), ["a > one", "b > one", "c > one"])


class Results(unittest.TestCase):
    JUNIT = """<?xml version="1.0" encoding="UTF-8" ?>
<testsuites name="vitest tests" tests="3" failures="2" errors="0" time="0.1">
    <testsuite name="src/broken.test.ts" tests="1" failures="1" errors="0" skipped="0" time="0">
        <testcase classname="src/broken.test.ts" name="src/broken.test.ts" time="0">
            <failure message="Cannot find module './gone'" type="Error">Error: Cannot find module './gone'
 at src/broken.test.ts:2:1</failure>
        </testcase>
    </testsuite>
    <testsuite name="src/a.test.ts" tests="3" failures="1" errors="0" skipped="1" time="0.1">
        <testcase classname="src/a.test.ts" name="a &gt; one" time="0.01"></testcase>
        <testcase classname="src/a.test.ts" name="a &gt; two" time="0.02"><failure message="no" type="AssertionError">no</failure></testcase>
        <testcase classname="src/a.test.ts" name="a &gt; three" time="0"><skipped/></testcase>
    </testsuite>
</testsuites>
"""

    def test_a_file_that_did_not_load_becomes_a_unit_not_built_and_the_tests_stay_as_vitest_wrote_them(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "page.xml"
            path.write_text(self.JUNIT, encoding="utf-8")
            self.assertEqual(fp.mend(path), ["src/broken.test.ts"])
            root = ET.parse(path).getroot()
            broken = root.find("testsuite[@name='src/broken.test.ts']")
            self.assertEqual(broken.findall("testcase"), [])
            self.assertTrue(broken.find("error").text.startswith("Error: Cannot find module './gone'"))
            self.assertEqual(fp.outcomes(path), {
                "a > one": [("src/a.test.ts", "passed")],
                "a > two": [("src/a.test.ts", "failed")],
                "a > three": [("src/a.test.ts", "skipped")],
            })
            # A file with nothing to mend is left as it is.
            before = path.read_text(encoding="utf-8")
            self.assertEqual(fp.mend(path), [])
            self.assertEqual(path.read_text(encoding="utf-8"), before)


class Time(unittest.TestCase):
    def test_the_pieces_add_up_to_the_total(self):
        records = [{"pid": 1, "script": "/r/node_modules/vitest/vitest.mjs", "cpu": 0.6},
                   {"pid": 2, "script": "/r/node_modules/vitest/dist/workers/forks.js", "cpu": 0.4}]
        result = fp.account(records, "/r/node_modules/vitest/vitest.mjs", own=0.3, children=1.5, finding=0.2)
        p = {k: round(v, 6) for k, v in result["pieces"].items()}
        self.assertEqual(p, {"finding": 0.2, "vitest": 0.6, "workers": 0.4, "rest": 0.5, "own": 0.1})
        self.assertAlmostEqual(sum(result["pieces"].values()), result["total"])
        self.assertIn("Node processes that recorded their time: 2.", fp.time_table(result, 0))


    def test_the_seconds_file_holds_each_piece_that_does_not_depend_on_the_tests_named_and_leaves_out_one_that_did_not_run(self):
        records = [{"pid": 1, "script": "/r/node_modules/vitest/vitest.mjs", "cpu": 0.6},
                   {"pid": 2, "script": "/r/node_modules/vitest/dist/workers/forks.js", "cpu": 0.4}]
        result = fp.account(records, "/r/node_modules/vitest/vitest.mjs", own=0.3, children=1.5, finding=0.2)
        rows = [line.split(",") for line in fp.seconds_csv(result).splitlines()]
        self.assertEqual(rows[0], ["command", "step", "unit", "seconds"])
        # The test processes' piece is the tests' own time, which depends on which were named.
        self.assertEqual([(r[0], r[1], r[2]) for r in rows[1:]],
                         [("page", "finding", ""), ("page", "vitest", ""), ("page", "rest", ""), ("page", "own", "")])
        self.assertEqual([float(r[3]) for r in rows[1:]], [0.2, 0.6, 0.5, 0.1])
        # No Node process ran and nothing else was started: the pieces of Vitest and the rest have no row.
        none = fp.account([], "/r/node_modules/vitest/vitest.mjs", own=0.3, children=0.0, finding=0.2)
        steps = [line.split(",")[1] for line in fp.seconds_csv(none).splitlines()[1:]]
        self.assertEqual(steps, ["finding", "own"])

    def test_the_status_file_has_a_row_for_each_row_of_the_seconds_file_and_says_the_steps_after_the_finding_stopped_where_vitest_did(self):
        records = [{"pid": 1, "script": "/r/node_modules/vitest/vitest.mjs", "cpu": 0.6},
                   {"pid": 2, "script": "/r/node_modules/vitest/dist/workers/forks.js", "cpu": 0.4}]
        result = fp.account(records, "/r/node_modules/vitest/vitest.mjs", own=0.3, children=1.5, finding=0.2)
        steps = [line.split(",")[1] for line in fp.seconds_csv(result).splitlines()[1:]]
        well = [line.split(",") for line in fp.status_csv(result, True).splitlines()]
        self.assertEqual(well[0], ["command", "step", "unit", "status"])
        self.assertEqual([(r[0], r[1], r[2], r[3]) for r in well[1:]], [("page", step, "", "ok") for step in steps])
        # Where Vitest ended with other than 0 or left a file unloaded, the finding of the tests still ended well: it ended
        # before Vitest started; the steps that are Vitest's run and what it started did not.
        stopped = {line.split(",")[1]: line.split(",")[3] for line in fp.status_csv(result, False).splitlines()[1:]}
        self.assertEqual(stopped, {"finding": "ok", "vitest": "failed", "rest": "failed", "own": "failed"})


    def test_a_piece_measured_a_little_under_nothing_gives_no_negative_row_that_the_engine_would_refuse_the_file_for(self):
        # What the tool started took less, by the processors' own count, than the Node processes say they took: the rest is
        # a thousandth of a second under nothing. The engine's reader refuses a file with a number under nothing as a whole
        # (`results::seconds`), so that the JUnit beside it would be read as unreadable.
        records = [{"pid": 1, "script": "/r/node_modules/vitest/vitest.mjs", "cpu": 0.6},
                   {"pid": 2, "script": "/r/node_modules/vitest/dist/workers/forks.js", "cpu": 0.401}]
        result = fp.account(records, "/r/node_modules/vitest/vitest.mjs", own=0.3, children=1.0, finding=0.2)
        self.assertLess(result["pieces"]["rest"], 0.0)
        for line in fp.seconds_csv(result).splitlines()[1:]:
            self.assertGreaterEqual(float(line.rsplit(",", 1)[1]), 0.0, line)


# A stand-in for Vitest: it starts a child process of Node, which it stops with SIGTERM as Vitest stops its workers, and
# a program that spends a third of a second of processor time and outlives it, as the browser's processes do; and it
# writes a JUnit file for the files and the pattern it is given, each test of FILES that the pattern selects passing.
STAND_IN = r"""
const fs = require("fs");
const { fork, spawn } = require("child_process");
const FILES = %s;
if (process.argv[2] === "child") { setInterval(() => {}, 1000); return; }
const args = process.argv.slice(3);
const pattern = new RegExp(args.find((a) => a.startsWith("--testNamePattern=")).slice(18));
const out = args.find((a) => a.startsWith("--outputFile.junit=")).slice(19);
fs.writeFileSync(process.env.FAST_PAGE_TESTS_STAND_IN, JSON.stringify(args));
const spin = "import time\nt = time.process_time()\nwhile time.process_time() - t < 0.35: pass";
spawn(process.env.FAST_PAGE_TESTS_PYTHON, ["-c", spin], { detached: true, stdio: "ignore" }).unref();
const child = fork(__filename, ["child"]);
setTimeout(() => {
  child.kill();
  child.on("exit", () => {
    const suites = args.filter((a) => !a.startsWith("-") && FILES[a]).map((file) => {
      if (FILES[file] === "broken")
        return `<testsuite name="${file}"><testcase classname="${file}" name="${file}"><failure message="no">no</failure></testcase></testsuite>`;
      const cases = FILES[file].map((name) => {
        const run = pattern.test(name.split(" > ").join(" ")) && !name.includes("skipme");
        return `<testcase classname="${file}" name="${name.replace(/>/g, "&gt;")}">${run ? "" : "<skipped/>"}</testcase>`;
      });
      return `<testsuite name="${file}">${cases.join("")}</testsuite>`;
    });
    fs.writeFileSync(out, `<testsuites>${suites.join("")}</testsuites>\n`);
    process.exit(0);
  });
}, 200);
"""


class Request(unittest.TestCase):
    def tree(self, root: Path):
        write(root, {
            "src/a.test.ts": "describe('a', () => {\n"
                             "  it('one', () => {}); it('two', () => {});\n"
                             r"  it('first\\nsecond', () => {}); it('firstnsecond', () => {});" "\n"
                             "});\n",
            "src/b.test.ts": "describe('b', () => { it(`per ${x}`, () => {}); });\n",
            "src/broken.test.ts": "it('never loads', () => {});\n",
            "src/other.test.ts": "it('not named', () => {});\n",
        })
        files = {"src/a.test.ts": ["a > one", "a > two", r"a > first\nsecond", "a > firstnsecond"],
                 "src/b.test.ts": ["b > per light"],
                 "src/broken.test.ts": "broken"}
        # Node runs a `.mjs` file as a module; the stand-in is CommonJS, so the entry loads it.
        write(root, {"node_modules/vitest/vitest.mjs": "import './stand-in.cjs';\n",
                     "node_modules/vitest/stand-in.cjs": STAND_IN % json.dumps(files)})

    def run_main(self, args: list) -> tuple:
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            code = fp.main(args)
        return code, out.getvalue()

    def test_a_request_runs_only_the_files_of_its_names_and_the_tests_before_them_and_writes_what_became_of_each(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "client", Path(tmp) / "results"
            self.tree(root)
            given = Path(tmp) / "given.json"
            os.environ.update(FAST_PAGE_TESTS_STAND_IN=str(given), FAST_PAGE_TESTS_PYTHON=sys.executable)
            try:
                code, out = self.run_main(["--root", str(root), "--results", str(results),
                                           "a > one", r"a > first\nsecond", "b > per light", "b > per nothing",
                                           "never loads", "no > such"])
            finally:
                del os.environ["FAST_PAGE_TESTS_STAND_IN"], os.environ["FAST_PAGE_TESTS_PYTHON"]
            args = json.loads(given.read_text())
            # Only the files that hold a name, and only the named tests and those before them in their files selected.
            self.assertEqual([a for a in args if not a.startswith("-")],
                             ["src/a.test.ts", "src/b.test.ts", "src/broken.test.ts"])
            self.assertEqual(code, 1)  # a file did not load, and a name had no test of the files run
            self.assertIn("  a > one: passed in src/a.test.ts", out)
            self.assertIn("  b > per light: passed in src/b.test.ts", out)
            self.assertIn("  b > per nothing: no test of the files run has it", out)
            self.assertIn("  never loads: not loaded (src/broken.test.ts)", out)
            self.assertIn("  no > such: no page test has it", out)
            self.assertIn("No page test has this name: no > such", out)
            outcomes = fp.outcomes(results / "page.xml")
            # `a > two` stands before `a > first\nsecond` in its file, so it runs first; `a > firstnsecond` stands after.
            self.assertEqual(outcomes["a > two"], [("src/a.test.ts", "passed")])
            self.assertEqual(outcomes[r"a > first\nsecond"], [("src/a.test.ts", "passed")])
            self.assertEqual(outcomes["a > firstnsecond"], [("src/a.test.ts", "skipped")])
            self.assertIn(r"--testNamePattern=^(?:a one|a first\\nsecond|b per light|b per nothing|never loads|a two|b per [\s\S]*)$", args)
            self.assertIn("Tests selected to run before the named ones, each in its place in its file: 2", out)
            # The name no test has is said to the engine, with no near name: no test of the sources is close to it.
            self.assertEqual(not_found(results), [("no > such", [])])
            # The stand-in and the child it stopped with SIGTERM each recorded its time; on Linux, the time of the
            # program left behind is counted too.
            self.assertIn("Node processes that recorded their time: 2.", out)
            if sys.platform.startswith("linux"):
                rest = next(line for line in out.splitlines() if "other programs" in line)
                self.assertGreaterEqual(float(rest.split()[-1]), 0.3, out)
            # What the request cost, step by step, is written beside the JUnit, with no row for the tests' own time.
            rows = [line.split(",") for line in (results / "page.seconds.csv").read_text().splitlines()]
            self.assertEqual(rows[0], ["command", "step", "unit", "seconds"])
            self.assertEqual([r[1] for r in rows[1:3]], ["finding", "vitest"])
            self.assertNotIn("workers", [r[1] for r in rows])
            # Each of those steps has its status beside, in the same order. A file did not load here (the exit code is 1),
            # so the finding ended well and the steps of Vitest's run did not.
            statuses = [line.split(",") for line in (results / "page.status.csv").read_text().splitlines()]
            self.assertEqual(statuses[0], ["command", "step", "unit", "status"])
            self.assertEqual([r[1] for r in statuses[1:]], [r[1] for r in rows[1:]])
            self.assertEqual({r[1]: r[3] for r in statuses[1:]}, {r[1]: "ok" if r[1] == "finding" else "failed" for r in rows[1:]})
            # The results of an earlier request are never taken for this one's.
            code, _ = self.run_main(["--root", str(root), "--results", str(results), "a > one"])
            self.assertEqual(code, 2)

    def test_a_request_whose_names_no_test_has_runs_nothing_and_writes_no_test(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "client", Path(tmp) / "results"
            self.tree(root)
            code, out = self.run_main(["--root", str(root), "--results", str(results), "tests::a_rust_test"])
            self.assertEqual(code, 0)
            self.assertEqual((results / "page.xml").read_text(), "<testsuites/>\n")
            self.assertIn("tests::a_rust_test: no page test has it", out)
            # A page name that lost its describe is told the name it has now; one built as the tests run is no name to
            # give.
            code, out = self.run_main(["--root", str(root), "--results", str(Path(tmp) / "again"), "two", "per light"])
            self.assertEqual(code, 0)
            self.assertEqual(not_found(Path(tmp) / "again"), [("two", ["a > two"]), ("per light", [])])
            self.assertIn("  closest to two: a > two", out)

    def test_a_request_whose_names_every_test_has_says_no_name_missing(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "client", Path(tmp) / "results"
            self.tree(root)
            os.environ.update(FAST_PAGE_TESTS_STAND_IN=str(Path(tmp) / "given.json"), FAST_PAGE_TESTS_PYTHON=sys.executable)
            try:
                code, _ = self.run_main(["--root", str(root), "--results", str(results), "a > one"])
            finally:
                del os.environ["FAST_PAGE_TESTS_STAND_IN"], os.environ["FAST_PAGE_TESTS_PYTHON"]
            self.assertEqual(code, 0)
            self.assertFalse((results / "page-not-found.xml").exists())

    def test_the_results_of_an_earlier_request_that_only_said_names_missing_are_never_taken_for_this_ones(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "client", Path(tmp) / "results"
            self.tree(root)
            results.mkdir()
            (results / "page-not-found.xml").write_text("<testsuites/>\n")
            code, _ = self.run_main(["--root", str(root), "--results", str(results), "a > one"])
            self.assertEqual(code, 2)
            self.assertFalse((results / "page.xml").exists())

    def test_names_to_run_beside_a_request_run_once_and_only_where_the_request_names_a_page_test(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "client", Path(tmp) / "results"
            self.tree(root)
            given = Path(tmp) / "given.json"
            also = Path(tmp) / "also"
            also.write_text("b > per light\n\na > one\n")
            os.environ.update(FAST_PAGE_TESTS_STAND_IN=str(given), FAST_PAGE_TESTS_PYTHON=sys.executable)
            try:
                code, out = self.run_main(["--root", str(root), "--results", str(results), "--also", str(also),
                                           "a > one", "tests::a_rust_test"])
            finally:
                del os.environ["FAST_PAGE_TESTS_STAND_IN"], os.environ["FAST_PAGE_TESTS_PYTHON"]
            args = json.loads(given.read_text())
            self.assertEqual([a for a in args if not a.startswith("-")], ["src/a.test.ts", "src/b.test.ts"])
            self.assertIn("--testNamePattern=^(?:a one|b per light)$", args)
            self.assertEqual(code, 0)
            self.assertIn("  b > per light: passed in src/b.test.ts", out)
            self.assertEqual(out.count("  a > one: passed in src/a.test.ts"), 1)
            # A request that names no page test runs and reports nothing beside it.
            other = Path(tmp) / "other"
            code, out = self.run_main(["--root", str(root), "--results", str(other), "--also", str(also),
                                       "tests::a_rust_test"])
            self.assertEqual(code, 0)
            self.assertEqual((other / "page.xml").read_text(), "<testsuites/>\n")
            self.assertNotIn("b > per light", out)

    def test_a_name_to_run_beside_a_request_that_no_page_test_has_stops_the_tool(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "client"
            self.tree(root)
            also = Path(tmp) / "also"
            also.write_text("a > one\nrenamed > away\n")
            err = io.StringIO()
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
                code = fp.main(["--root", str(root), "--results", str(Path(tmp) / "r"), "--also", str(also), "a > two"])
            self.assertEqual(code, 2)
            self.assertIn("renamed > away", err.getvalue())
            self.assertNotIn("a > one", err.getvalue())
            with contextlib.redirect_stderr(io.StringIO()):
                code = fp.main(["--root", str(root), "--results", str(Path(tmp) / "s"), "--also", str(Path(tmp) / "none"),
                                "a > two"])
            self.assertEqual(code, 2)

    def test_the_list_against_the_runs_junit_says_what_the_reading_misses(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "client"
            self.tree(root)
            ran = Path(tmp) / "page.xml"
            suites = {
                "src/a.test.ts": ["a > one", r"a > first\nsecond", "a > firstnsecond", "made > elsewhere"],
                "src/b.test.ts": ["b > per dark"],
            }
            ran.write_text("<testsuites>%s</testsuites>" % "".join(
                '<testsuite name="%s">%s</testsuite>' % (file, "".join(
                    '<testcase name="%s"/>' % name.replace(">", "&gt;") for name in names))
                for file, names in suites.items()))
            code, out = self.run_main(["--root", str(root), "--list", "--against", str(ran)])
            self.assertEqual(code, 1)
            self.assertIn("  written      3\n  template     1\n", out)
            self.assertIn("  not found    1\n    src/a.test.ts\tmade > elsewhere", out)
            # The files the run did not report are no extra names.
            self.assertIn("Names written in the sources that the run does not report: 1", out)

    def test_a_generic_arrow_function_hides_no_test_and_an_element_left_open_is_a_fault(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "client"
            write(root, {"src/g.test.tsx": "const wrap = <T extends object>(target: T) => target;\n"
                                           "const one = <T,>(x: T) => x;\n"
                                           "type F = <T>(x: T) => T;\n"
                                           "interface A { <T>(x: T): T }\n"
                                           "let f: <T>(x: T) => T;\n"
                                           "const note = <p>(optional)</p>;\n"
                                           "test('after', () => {});\n"})
            code, out = self.run_main(["--root", str(root), "--list"])
            self.assertEqual(code, 0)
            self.assertIn("after", out)
            # A later closing tag of another name ends no element begun at the type's `<T>`, which would take the test
            # before it for text.
            write(root, {"src/g.test.tsx": "type F = <T>(x: T) => T;\n"
                                           "test('inside', () => {});\n"
                                           "const s = '</b>';\n"
                                           "test('after', () => {});\n"
                                           "const t = '</T>';\n"})
            code, out = self.run_main(["--root", str(root), "--list"])
            self.assertEqual(code, 0)
            self.assertIn("inside", out)
            # With no `</T` there is no element to try: each try reads to the end of the file, and trying the
            # signatures of one file within one another takes twice as long with each.
            signature = "function f(x: { g: <T>(v: T) => T }) {}\n"
            with mock.patch.object(fp.Lexer, "jsx", side_effect=AssertionError("a signature was tried as an element")):
                self.assertEqual(names(signature * 3 + "test('after', () => {});\n"), [("written", "after")])
            write(root, {"src/g.test.tsx": "const open = <div>;\ntest('after', () => {});\n"})
            err = io.StringIO()
            with contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(fp.main(["--root", str(root), "--list"]), 2)
            self.assertIn("src/g.test.tsx:1", err.getvalue())


class Place(unittest.TestCase):
    """A named test runs after the tests before it in its file, so that its time is read where the whole check read it."""

    # Four written tests, a table's tests, a test whose title is built, and one named after all of them.
    SOURCE = (
        "describe('p', () => {\n"
        "  it('first', () => {});\n"
        "  it.each([1, 2])('row %s', () => {});\n"
        "  it(`built ${x}`, () => {});\n"
        "  it('third', () => {});\n"
        "  it('fourth', () => {});\n"
        "});\n"
    )
    NAMES = ["p > first", "p > row 1", "p > row 2", "p > built z", "p > third", "p > fourth"]

    def run_request(self, args: list, also: str = "", extra: dict = None, files: dict = None):
        """Runs the tool on the stand-in for Vitest with `src/p.test.ts` holding SOURCE: the code, what the tool said,
        what it gave Vitest, and what became of each test."""
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "client", Path(tmp) / "results"
            sources = {"src/p.test.ts": self.SOURCE, **(extra or {})}
            write(root, sources)
            stand_in = {"src/p.test.ts": self.NAMES, **(files or {})}
            write(root, {"node_modules/vitest/vitest.mjs": "import './stand-in.cjs';\n",
                         "node_modules/vitest/stand-in.cjs": STAND_IN % json.dumps(stand_in)})
            given = Path(tmp) / "given.json"
            options = ["--root", str(root), "--results", str(results)]
            if also:
                (Path(tmp) / "also").write_text(also)
                options += ["--also", str(Path(tmp) / "also")]
            os.environ.update(FAST_PAGE_TESTS_STAND_IN=str(given), FAST_PAGE_TESTS_PYTHON=sys.executable)
            try:
                out = io.StringIO()
                with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
                    code = fp.main(options + args)
            finally:
                del os.environ["FAST_PAGE_TESTS_STAND_IN"], os.environ["FAST_PAGE_TESTS_PYTHON"]
            asked = json.loads(given.read_text()) if given.exists() else []
            happened = {name: [o for _, o in found] for name, found in fp.outcomes(results / "page.xml").items()}
            return code, out.getvalue(), asked, happened

    def test_a_named_test_runs_after_the_tests_before_it_in_its_file_and_not_the_ones_after_it(self):
        code, out, asked, happened = self.run_request(["p > third"])
        self.assertEqual(code, 0)
        for name in ["p > first", "p > row 1", "p > row 2", "p > built z", "p > third"]:
            self.assertEqual(happened[name], ["passed"], name)
        self.assertEqual(happened["p > fourth"], ["skipped"])
        # Of the tests before it the table's and the built one are selected by the patterns of their names.
        pattern = next(a for a in asked if a.startswith("--testNamePattern="))
        self.assertEqual(pattern, r"--testNamePattern=^(?:p third|p first|p row [\s\S]*|p built [\s\S]*)$")
        self.assertIn("Tests selected to run before the named ones, each in its place in its file: 3", out)

    def test_a_named_test_that_the_run_skipped_or_did_not_have_fails_the_request(self):
        skipped = "describe('s', () => { it.skip('skipme', () => {}); });\n"
        code, out, _, _ = self.run_request(["s > skipme"], extra={"src/s.test.ts": skipped},
                                           files={"src/s.test.ts": ["s > skipme"]})
        self.assertIn("s > skipme: skipped", out)
        self.assertEqual(code, 1)
        code, out, _, _ = self.run_request(["p > third"], files={"src/p.test.ts": ["p > first"]})
        self.assertIn("p > third: no test of the files run has it", out)
        self.assertEqual(code, 1)

    def test_the_first_test_of_a_file_has_no_test_before_it(self):
        code, out, asked, happened = self.run_request(["p > first"])
        self.assertEqual(code, 0)
        self.assertEqual(happened["p > first"], ["passed"])
        self.assertEqual([happened[n] for n in self.NAMES[1:]], [["skipped"]] * 5)
        self.assertIn("--testNamePattern=^(?:p first)$", asked)
        self.assertNotIn("Tests selected to run before", out)

    def test_two_named_tests_of_one_file_select_the_tests_before_the_later_one_once(self):
        code, out, asked, happened = self.run_request(["p > row 2", "p > fourth"])
        self.assertEqual(code, 0)
        self.assertEqual([happened[n] for n in self.NAMES], [["passed"]] * 6)
        pattern = next(a for a in asked if a.startswith("--testNamePattern="))
        # The table's test, which `p > row 2` is an instance of, runs by the pattern of its name; the test of that name
        # is selected once. The tests before `p > fourth` are the ones before the table's, the table, the built one and
        # `p > third`.
        self.assertEqual(pattern, r"--testNamePattern=^(?:p row 2|p fourth|p first|p row [\s\S]*|p built [\s\S]*|p third)$")
        self.assertIn("Tests selected to run before the named ones, each in its place in its file: 4", out)

    def test_a_test_run_beside_a_request_brings_no_test_before_it_into_the_run(self):
        other = "describe('q', () => { it('early', () => {}); it('guard', () => {}); });\n"
        code, out, asked, happened = self.run_request(
            ["p > first"], also="q > guard\n", extra={"src/q.test.ts": other},
            files={"src/q.test.ts": ["q > early", "q > guard"]})
        self.assertEqual(code, 0)
        self.assertEqual(happened["q > guard"], ["passed"])
        self.assertEqual(happened["q > early"], ["skipped"])
        self.assertIn("--testNamePattern=^(?:p first|q guard)$", asked)

    def test_a_test_named_as_a_place_in_a_function_the_file_calls_has_the_tests_before_that_call_run_first(self):
        source = ("describe('f', () => {\n  it('early', () => {});\n  for (const n of [1, 2]) { it(`loop ${n}`, () => {}); }\n"
                  "  it('late', () => {});\n});\n")
        code, out, asked, happened = self.run_request(
            ["f > loop 2"], extra={"src/f.test.ts": source},
            files={"src/f.test.ts": ["f > early", "f > loop 1", "f > loop 2", "f > late"]})
        self.assertEqual(code, 0)
        self.assertEqual([happened[n] for n in ["f > early", "f > loop 1", "f > loop 2", "f > late"]],
                         [["passed"], ["passed"], ["passed"], ["skipped"]])


if __name__ == "__main__":
    unittest.main()
