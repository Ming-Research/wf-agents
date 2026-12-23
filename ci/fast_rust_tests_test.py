#!/usr/bin/env python3
"""Tests of `fast_rust_tests.py`: the parts that need no Cargo. Each case reads the script as a module and calls one of
its functions on a small source, a small workspace written to a temporary directory, or the records of a made-up
request; the wrappers and one whole request are run for real, on Python in place of rustc, the linker, Cargo and
nextest. Run it with
`python3 ci/fast_rust_tests_test.py` from any directory (it needs a python with `tomllib`, from 3.11).
"""

import ast
import contextlib
import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parent / "fast_rust_tests.py"
spec = importlib.util.spec_from_file_location("fast_rust_tests", SCRIPT)
fr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fr)


def write(root: Path, files: dict):
    for path, text in files.items():
        path = root / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def not_found(results: Path) -> list:
    """What `rust-not-found.xml` says as the engine reads it: each `unfound` property of the root element with the
    `near` properties after it, in order."""
    found = []
    for property in ET.parse(results / "rust-not-found.xml").getroot().find("properties"):
        if property.get("name") == "unfound":
            found.append((property.get("value"), []))
        else:
            assert property.get("name") == "near", property.attrib
            found[-1][1].append(property.get("value"))
    return found


def executable(path: Path, text: str) -> Path:
    """A Python program at `path`, with `text` as its source, which runs as a program does."""
    path.write_text(f"#!{sys.executable} -I\n{text}")
    path.chmod(0o755)
    return path


class Parse(unittest.TestCase):
    def test_only_functions_with_a_test_attribute_directly_in_a_module_are_tests(self):
        source = r'''
//! #[test] fn in_a_comment() {}
#[test]
fn plain() {}
#[tokio::test(flavor = "multi_thread")]
async fn on_tokio() {}
#[test]
#[should_panic(expected = "a ] in a string")]
pub(crate) fn with_more_attributes() {}
#[cfg(test)]
fn not_a_test() {}
fn outer() {
    #[test]
    fn inside_a_function() {}
}
impl Thing {
    #[test]
    fn in_an_impl() {}
}
macro_rules! make {
    () => {
        #[test]
        fn in_a_macro() {}
    };
}
/* a block /* nested */ #[test] fn in_a_block_comment() {} */
const TEXT: &str = "#[test] fn in_a_string() {} mod in_a_string;";
const RAW: &str = r#"a " quote, #[test] fn in_a_raw_string() {} }"#;
const BRACE: char = '{';
const QUOTE: char = '"';
fn lifetimes<'a>(x: &'a str) -> &'a str { x }
#[test]
fn after_all_of_that() {}
'''
        top = fr.parse(source, Path("/c/src/lib.rs"), True)
        self.assertEqual(top.tests, ["plain", "on_tokio", "with_more_attributes", "after_all_of_that"])
        self.assertEqual(top.children, {})

    def test_modules_in_blocks_and_in_files_are_kept_with_their_path_attribute(self):
        source = """
#[cfg(test)]
mod tests {
    #[test]
    fn a_row() {}
    mod deeper {
        #[test]
        fn a_cell() {}
        mod in_a_file;
    }
}
pub mod declared;
#[path = "elsewhere/other.rs"]
mod moved;
"""
        top = fr.parse(source, Path("/c/src/lib.rs"), True)
        self.assertEqual(sorted(top.children), ["declared", "moved", "tests"])
        [tests] = top.children["tests"]
        self.assertEqual((tests.tests, tests.inline), (["a_row"], ("tests",)))
        [deeper] = tests.children["deeper"]
        self.assertEqual((deeper.tests, deeper.inline), (["a_cell"], ("tests", "deeper")))
        self.assertIsInstance(deeper.children["in_a_file"][0], fr.Declared)
        self.assertEqual(top.children["moved"][0].path, "elsewhere/other.rs")
        self.assertIsNone(top.children["declared"][0].path)


class Modules(unittest.TestCase):
    def test_a_declared_module_is_looked_for_where_rustc_looks_for_it(self):
        def files(file, mod_rs, inline, name, path=None):
            module = fr.Module(Path(file), mod_rs, inline)
            return [(str(p), m) for p, m in fr.files_of(module, fr.Declared(name, path))]

        self.assertEqual(files("/c/src/lib.rs", True, (), "a"), [("/c/src/a.rs", False), ("/c/src/a/mod.rs", True)])
        self.assertEqual(files("/c/src/a.rs", False, (), "b"), [("/c/src/a/b.rs", False), ("/c/src/a/b/mod.rs", True)])
        self.assertEqual(files("/c/src/a.rs", False, ("t",), "b")[0], ("/c/src/a/t/b.rs", False))
        self.assertEqual(files("/c/src/a/mod.rs", True, (), "b")[0], ("/c/src/a/b.rs", False))
        # A `#[path]` is from the file's directory outside a block, and from the blocks' directories inside one.
        self.assertEqual(files("/c/src/a.rs", False, (), "x", "p.rs"), [("/c/src/p.rs", True)])
        self.assertEqual(files("/c/src/a.rs", False, ("t",), "x", "p.rs"), [("/c/src/a/t/p.rs", True)])
        self.assertEqual(files("/c/src/lib.rs", True, ("t",), "x", "p.rs"), [("/c/src/t/p.rs", True)])

    def test_a_name_is_followed_through_blocks_files_and_path_attributes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write(root, {
                "src/lib.rs": "mod git;\nmod moved_here;\n#[path = \"../shared/helpers.rs\"]\nmod helpers;\n",
                "src/git.rs": "#[cfg(test)]\nmod tests {\n    #[test]\n    fn a_file_is_added() {}\n    mod deep;\n}\n",
                "src/git/tests/deep.rs": "#[test]\nfn deep_one() {}\n",
                "src/moved_here/mod.rs": "mod child;\n",
                "src/moved_here/child.rs": "#[test]\nfn in_child() {}\n",
                "shared/helpers.rs": "mod inner;\n#[test]\nfn helper_test() {}\n",
                "shared/inner.rs": "#[test]\nfn inner_test() {}\n",
            })
            program = fr.Program("c", root, "lib", "c", root / "src/lib.rs")
            reader = fr.Reader()
            for name in ["git::tests::a_file_is_added", "git::tests::deep::deep_one", "moved_here::child::in_child",
                         "helpers::helper_test", "helpers::inner::inner_test"]:
                self.assertTrue(reader.holds(program, name), name)
            for name in ["a_file_is_added", "git::a_file_is_added", "git::tests::missing", "nowhere::x"]:
                self.assertFalse(reader.holds(program, name), name)
            self.assertEqual(
                sorted(reader.every_test(program)),
                ["git::tests::a_file_is_added", "git::tests::deep::deep_one", "helpers::helper_test",
                 "helpers::inner::inner_test", "moved_here::child::in_child"],
            )

    def test_a_file_included_by_a_literal_path_is_read_as_part_of_the_module(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write(root, {
                "src/lib.rs": "mod tests {\n    include!(\"in/more.rs\");\n}\ninclude!(concat!(\"x\", \".rs\"));\n",
                "src/in/more.rs": "#[test]\nfn included() {}\nmod below;\n",
                "src/in/below.rs": "#[test]\nfn under_an_included_file() {}\n",
            })
            program = fr.Program("c", root, "lib", "c", root / "src/lib.rs")
            reader = fr.Reader()
            names = ["tests::included", "tests::below::under_an_included_file"]
            for name in names:
                self.assertTrue(reader.holds(program, name), name)
            self.assertEqual(sorted(reader.every_test(program)), sorted(names))


def workspace(root: Path):
    """A workspace of three members: `lower`, with tests in its library and in `tests/all`; `upper`, with the same and a
    second program under `tests/`; and `tool`, a binary with tests and a test program that has no harness."""
    write(root, {
        "Cargo.toml": '[workspace]\nmembers = ["crates/*"]\nexclude = ["crates/left_out"]\n',
        "crates/lower/Cargo.toml": '[package]\nname = "lower"\n',
        "crates/lower/src/lib.rs": "#[cfg(test)]\nmod tests {\n    #[test]\n    fn shared_name() {}\n}\n",
        "crates/lower/tests/all/main.rs": "mod histories;\n",
        "crates/lower/tests/all/histories.rs": "#[test]\nfn every_history_ends() {}\n",
        "crates/upper/Cargo.toml": '[package]\nname = "upper"\n',
        "crates/upper/src/lib.rs": (
            "#[cfg(test)]\nmod tests {\n    #[test]\n    fn shared_name() {}\n    #[test]\n    fn own() {}\n}\n"
        ),
        "crates/upper/tests/all/main.rs": "#[test]\nfn upper_all() {}\n",
        "crates/upper/tests/second.rs": "#[test]\nfn in_second() {}\n",
        "crates/tool/Cargo.toml": (
            '[package]\nname = "tool"\n\n[lib]\ntest = false\n\n[[test]]\nname = "custom"\nharness = false\n'
        ),
        "crates/tool/src/lib.rs": "#[test]\nfn untested_library() {}\n",
        "crates/tool/src/main.rs": "fn main() {}\n#[test]\nfn in_the_binary() {}\n",
        "crates/tool/src/bin/extra.rs": "fn main() {}\n#[test]\nfn in_extra() {}\n",
        "crates/tool/tests/custom.rs": "#[test]\nfn without_harness() {}\n",
        "crates/left_out/Cargo.toml": '[package]\nname = "left_out"\n',
        "crates/left_out/src/lib.rs": "#[test]\nfn excluded() {}\n",
    })


class Workspace(unittest.TestCase):
    def test_the_programs_are_those_cargo_tests(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            workspace(root)
            programs = fr.workspace_programs(root)
            self.assertEqual(
                [p.binary_id() for p in programs],
                ["lower", "lower::all", "tool::bin/extra", "tool::bin/tool", "upper", "upper::all", "upper::second"],
            )
            selectors = {p.binary_id(): p.selector() for p in programs}
            self.assertEqual(selectors["lower"], ("--lib",))
            self.assertEqual(selectors["upper::all"], ("--test", "all"))
            self.assertEqual(selectors["tool::bin/tool"], ("--bin", "tool"))
            self.assertEqual(fr.workspace_root(root / "crates/lower/src"), root)

    def test_autotests_off_leaves_only_the_declared_programs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write(root, {
                "Cargo.toml": (
                    '[package]\nname = "one"\nautotests = false\n\n[[test]]\nname = "named"\npath = "checks/x.rs"\n'
                ),
                "src/lib.rs": "",
                "tests/found.rs": "",
                "checks/x.rs": "",
            })
            self.assertEqual([p.binary_id() for p in fr.workspace_programs(root)], ["one", "one::named"])


class Requests(unittest.TestCase):
    def request(self, root, names):
        return fr.Request(fr.read_names(names), fr.workspace_programs(root), fr.Reader())

    def test_each_name_goes_to_the_programs_that_hold_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            workspace(root)
            request = self.request(root, [
                "  histories::every_history_ends ", "tests::shared_name", "tests::own", "in_the_binary", "",
                "tests::own", "no::such::test", "excluded", "untested_library", "without_harness",
                "a page > shows a row",
            ])
            held = {n: [p.binary_id() for p in ps] for n, ps in request.held.items()}
            self.assertEqual(held, {
                "histories::every_history_ends": ["lower::all"],
                "tests::shared_name": ["lower", "upper"],
                "tests::own": ["upper"],
                "in_the_binary": ["tool::bin/tool"],
            })
            self.assertEqual(request.unheld, ["no::such::test", "excluded", "untested_library", "without_harness"])
            self.assertEqual(request.not_rust, ["a page > shows a row"])
            self.assertEqual(request.others, [
                "no::such::test", "excluded", "untested_library", "without_harness", "a page > shows a row",
            ])

    def test_packages_that_need_the_same_programs_share_a_run_and_each_run_selects_only_its_names(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            workspace(root)
            request = self.request(root, ["tests::shared_name", "histories::every_history_ends", "upper_all"])
            runs = [(packages, targets, {p.binary_id(): n for p, n in chosen.items()})
                    for packages, targets, chosen in fr.plan_runs(request.wanted())]
            self.assertEqual(runs, [
                (["lower", "upper"], ["--lib", "--test", "all"],
                 {"lower": ["tests::shared_name"], "upper": ["tests::shared_name"],
                  "lower::all": ["histories::every_history_ends"], "upper::all": ["upper_all"]}),
            ])
            request = self.request(root, ["tests::own", "histories::every_history_ends", "in_the_binary"])
            runs = fr.plan_runs(request.wanted())
            self.assertEqual([(p, t) for p, t, _ in runs],
                             [(["tool"], ["--bin", "tool"]), (["upper"], ["--lib"]), (["lower"], ["--test", "all"])])
            self.assertEqual(
                fr.filterset(runs[2][2]), "(binary_id(=lower::all) & (test(=histories::every_history_ends)))"
            )
            self.assertEqual(fr.filterset({p: ["a", "b::c"] for p in runs[1][2]}),
                             "(binary_id(=upper) & (test(=a) | test(=b::c)))")

    def test_a_request_of_names_that_no_program_holds_writes_an_empty_result_and_runs_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "w", Path(tmp) / "results"
            workspace(root)
            others = Path(tmp) / "others"
            others.write_text("left by an earlier request\n")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = fr.main(["--root", str(root), "--results", str(results), "--others", str(others),
                                "a page > row", "no::such", "a page > row"])
            self.assertEqual(code, 0)
            self.assertEqual(others.read_text(), "a page > row\nno::such\n")
            # The seconds file is written as for every request; this one built and ran nothing, so it holds the two steps
            # every request takes and no compile, link or preparing step.
            self.assertEqual(
                sorted(p.name for p in results.iterdir()),
                ["rust-not-found.xml", "rust.seconds.csv", "rust.status.csv", "rust.xml"],
            )
            self.assertEqual((results / "rust.xml").read_text(), "<testsuites/>\n")
            # The name no program holds is said to the engine with no near name, as the sources hold none close to it.
            self.assertEqual(not_found(results), [("no::such", [])])
            rows = (results / "rust.seconds.csv").read_text().splitlines()
            self.assertEqual(rows[0], "command,step,unit,seconds")
            self.assertEqual([row.split(",")[1] for row in rows[1:]], ["finding", "own"])
            self.assertIn("no::such: no test program holds it", out.getvalue())
            self.assertIn("a page > row: not a Rust test's name", out.getvalue())
            # The results of an earlier request are never taken for this one's.
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(fr.main(["--root", str(root), "--results", str(results), "no::such"]), 2)


    def test_the_preparing_command_runs_once_with_the_packages_and_its_failure_leaves_their_programs_unbuilt(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "w", Path(tmp) / "results"
            workspace(root)
            log = Path(tmp) / "prepared"
            script = Path(tmp) / "prepare.py"
            script.write_text("import sys\nopen(sys.argv[1], 'a').write(' '.join(sys.argv[2:]) + '\\n')\nsys.exit(3)\n")
            prepare = f"{sys.executable} {script} {log}"
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = fr.main(["--root", str(root), "--results", str(results), "--prepare", prepare,
                                "tests::own", "histories::every_history_ends", "tests::shared_name"])
            self.assertEqual(code, 1)
            self.assertEqual(log.read_text(), "lower upper\n")
            unbuilt = ET.parse(results / "rust-unbuilt.xml").getroot()
            self.assertEqual(sorted(s.get("name") for s in unbuilt.iter("testsuite")), ["lower", "lower::all", "upper"])
            self.assertIn("failed with 3 before it; nothing is built", out.getvalue())
            # Every name is held, so no file says a name has no test.
            self.assertFalse((results / "rust-not-found.xml").exists())
            # A request that names no test of a program runs no preparing command.
            log.unlink()
            with contextlib.redirect_stdout(io.StringIO()):
                fr.main(["--root", str(root), "--results", str(Path(tmp) / "none"), "--prepare", prepare, "no::such"])
            self.assertFalse(log.exists())


    def test_names_to_run_beside_a_request_run_once_and_only_where_the_request_names_a_rust_test(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "w"
            workspace(root)
            log = Path(tmp) / "prepared"
            script = Path(tmp) / "prepare.py"
            script.write_text("import sys\nopen(sys.argv[1], 'a').write(' '.join(sys.argv[2:]) + '\\n')\nsys.exit(3)\n")
            prepare = f"{sys.executable} {script} {log}"
            also = Path(tmp) / "also"
            also.write_text("in_the_binary\n\ntests::own\n")

            def run(name, *names):
                results = Path(tmp) / name
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    code = fr.main(["--root", str(root), "--results", str(results), "--prepare", prepare,
                                    "--also", str(also), *names])
                return code, results, out.getvalue()

            # A request that names a test of `upper` also runs the binary's test, and `tests::own` once.
            code, results, said = run("beside", "tests::own")
            self.assertEqual(code, 1)
            self.assertEqual(log.read_text(), "tool upper\n")
            unbuilt = ET.parse(results / "rust-unbuilt.xml").getroot()
            self.assertEqual(sorted(s.get("name") for s in unbuilt.iter("testsuite")), ["tool::bin/tool", "upper"])
            self.assertIn("in_the_binary: in tool::bin/tool", said)
            self.assertEqual(said.count("tests::own: in upper"), 1)
            # A request that names no Rust test runs and reports nothing beside it.
            log.unlink()
            code, results, said = run("alone", "a page > shows a row", "no::such")
            self.assertEqual(code, 0)
            self.assertFalse(log.exists())
            self.assertEqual((results / "rust.xml").read_text(), "<testsuites/>\n")
            self.assertNotIn("in_the_binary", said)

    def test_a_test_named_that_nextest_did_not_run_fails_the_request(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "w", Path(tmp) / "results"
            workspace(root)
            out = io.StringIO()
            # A run that ran nothing, as nextest leaves a test `#[ignore]` marks.
            with mock.patch.object(fr.Answer, "run_all", lambda self, wanted: None), contextlib.redirect_stdout(out):
                code = fr.main(["--root", str(root), "--results", str(results), "tests::own"])
            self.assertIn("tests::own: not run", out.getvalue())
            self.assertEqual(code, 1)

    def test_a_name_to_run_beside_a_request_that_no_program_holds_stops_the_tool(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "w", Path(tmp) / "results"
            workspace(root)
            also = Path(tmp) / "also"
            also.write_text("tests::own\nrenamed::away\na page > shows a row\n")
            err = io.StringIO()
            with contextlib.redirect_stderr(err):
                code = fr.main(["--root", str(root), "--results", str(results), "--also", str(also), "tests::shared_name"])
            self.assertEqual(code, 2)
            self.assertIn("renamed::away", err.getvalue())
            self.assertIn("a page > shows a row", err.getvalue())
            self.assertNotIn("tests::own,", err.getvalue())
            with contextlib.redirect_stderr(io.StringIO()):
                code = fr.main(["--root", str(root), "--results", str(results), "--also", str(Path(tmp) / "none"), "x"])
            self.assertEqual(code, 2)


class NextestSettings(unittest.TestCase):
    def test_the_stop_and_a_junit_path_go_to_the_tool_configuration_unless_the_project_sets_them(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            junit, text = fr.nextest_settings(root, "ci", 30)
            self.assertEqual(junit, root / "target/nextest/ci/junit.xml")
            self.assertEqual(
                text,
                '[profile.ci]\nslow-timeout = { period = "30s", terminate-after = 1 }\n\n'
                '[profile.ci.junit]\npath = "junit.xml"\n',
            )
            write(root, {".config/nextest.toml": '[store]\ndir = "out"\n[profile.ci.junit]\npath = "r.xml"\n'})
            junit, text = fr.nextest_settings(root, "ci", None)
            self.assertEqual((junit, text), (root / "out/ci/r.xml", ""))
            write(root, {".config/nextest.toml": '[profile.ci]\nslow-timeout = "60s"\n'})
            with self.assertRaises(fr.Failure):
                fr.nextest_settings(root, "ci", 30)
            self.assertEqual(fr.nextest_settings(root, "ci", None)[1], '[profile.ci.junit]\npath = "junit.xml"\n')

    def test_the_junit_is_read_where_nextest_writes_it_and_a_run_that_left_none_is_a_fault(self):
        # Nextest writes its JUnit under the workspace's root, in `target/nextest`, wherever Cargo's target directory
        # is. A Python program stands in for it: run in the workspace's root, as the tool runs nextest, it writes the
        # file there where the environment says so, and ends with 0. Cargo and rustc are stand-ins too; nothing builds.
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            root, tools = tmp / "w", tmp / "tools"
            workspace(root)
            tools.mkdir()
            executable(tools / "cargo", "")
            executable(tools / "rustc", "print('host: x86_64-unknown-linux-gnu')\n")
            executable(tools / "cargo-nextest", (
                "import os, pathlib\n"
                "if os.environ['NEXTEST_STAND_IN_WRITES'] == 'yes':\n"
                "    path = pathlib.Path('target/nextest/ci/junit.xml')\n"
                "    path.parent.mkdir(parents=True)\n"
                "    path.write_text('<testsuites><testsuite name=\"lower::all\">'\n"
                "                    '<testcase name=\"histories::every_history_ends\"/></testsuite></testsuites>')\n"
            ))
            environ = {"PATH": f"{tools}{os.pathsep}{os.environ['PATH']}", "RUSTC": str(tools / "rustc"),
                       "CARGO_HOME": str(tmp / "cargo-home"), "CARGO_TARGET_DIR": str(tmp / "elsewhere")}
            name = "histories::every_history_ends"
            for writes, code, said in [
                ("yes", 0, f"  {name}: passed in lower::all\n"),
                ("no", 1, f"  {name}: not known: its JUnit file was not found (lower::all)\n"),
            ]:
                results, out = tmp / f"results-{writes}", io.StringIO()
                with mock.patch.dict(os.environ, environ, NEXTEST_STAND_IN_WRITES=writes):
                    with contextlib.redirect_stdout(out):
                        self.assertEqual(fr.main(["--root", str(root), "--results", str(results),
                                                  "--cargo-profile", "ci", "--profile", "ci", name]), code)
                self.assertIn(said, out.getvalue())
                if writes == "yes":
                    self.assertEqual(
                        sorted(p.name for p in results.iterdir()), ["rust-1.xml", "rust.seconds.csv", "rust.status.csv"]
                    )
                else:
                    self.assertIn("Fault: nextest ended with 0", out.getvalue())
                    self.assertEqual(
                        sorted(p.name for p in results.iterdir()),
                        ["rust-unbuilt.xml", "rust.seconds.csv", "rust.status.csv"],
                    )
                    [suite] = ET.parse(results / "rust-unbuilt.xml").getroot().iter("testsuite")
                    self.assertEqual(suite.get("name"), "lower::all")
                    self.assertIn("its JUnit file is not at", suite.find("error").text)

    def test_the_target_directory_comes_from_the_environment_then_the_configuration(self):
        root = Path("/w")
        configs = [(Path("/w/.cargo/config.toml"), {"build": {"target-dir": "out"}})]
        self.assertEqual(fr.target_directory(root, {"CARGO_TARGET_DIR": "/t"}, configs), Path("/t"))
        self.assertEqual(fr.target_directory(root, {}, configs), Path("/w/out"))
        self.assertEqual(fr.target_directory(root, {}, []), Path("/w/target"))


class NearNames(unittest.TestCase):
    HELD = [
        "driver::runouts::a_window_a_quota_does_not_lapse_at_is_not_judged",
        "driver::runouts::a_window_on_pace_to_run_out_is_kept_once_for_its_cycle",
        "driver::acting::a_batch_adds_items_named_by_their_place",
        "store::opening::a_file_of_version_20_is_migrated_keeping_every_row_it_holds",
        "git::tests::a_file_is_added_to_the_index",
        "tests::a_file_is_added",
        "a_file_is_added",
    ]

    def test_a_name_that_lost_its_leading_modules_gets_the_name_it_has_now(self):
        self.assertEqual(
            fr.near_names("runouts::a_window_a_quota_does_not_lapse_at_is_not_judged", self.HELD),
            ["driver::runouts::a_window_a_quota_does_not_lapse_at_is_not_judged"],
        )

    def test_a_name_that_gained_modules_gets_the_shorter_name_it_has_now(self):
        self.assertEqual(
            fr.near_names("old::tests::a_file_is_added", ["tests::a_file_is_added", "other::a_file_is_added"]),
            ["tests::a_file_is_added"],
        )

    def test_the_names_that_differ_by_the_fewest_parts_come_first_and_no_more_than_three_are_given(self):
        held = self.HELD + ["x::y::z::a_file_is_added", "w::tests::a_file_is_added"]
        self.assertEqual(
            fr.near_names("a_file_is_added", held),
            ["a_file_is_added", "tests::a_file_is_added", "w::tests::a_file_is_added"],
        )

    def test_with_no_name_that_differs_only_by_its_modules_the_names_that_share_half_their_words_are_given(self):
        # Four of the seven words of the held name are the asked name's; the other has none.
        self.assertEqual(
            fr.near_names("moved::a_file_is_added", ["git::tests::a_file_is_added_to_the_index", "x::b_other_thing"]),
            ["git::tests::a_file_is_added_to_the_index"],
        )

    def test_a_name_gone_from_the_sources_with_no_close_name_gets_none(self):
        self.assertEqual(
            fr.near_names("opening::a_file_of_every_earlier_version_is_brought_to_this_one_as_it_is_opened", self.HELD),
            [],
        )

    def test_the_closer_words_come_first_and_a_share_of_half_still_counts(self):
        held = ["z::a_b_c_d_e", "y::a_b_c_d", "x::a_b_c_f_g", "w::a_b_h_i_j"]
        self.assertEqual(fr.near_names("q::a_b_c_d", held), ["y::a_b_c_d", "z::a_b_c_d_e", "x::a_b_c_f_g"])

    def test_a_name_held_by_two_programs_is_given_once(self):
        self.assertEqual(
            fr.near_names("runouts::a", ["driver::runouts::a", "driver::runouts::a"]), ["driver::runouts::a"]
        )

    def test_a_request_writes_the_near_names_of_a_name_no_program_holds_beside_its_results(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "w", Path(tmp) / "results"
            workspace(root)
            with contextlib.redirect_stdout(io.StringIO()):
                code = fr.main(["--root", str(root), "--results", str(results),
                                "every_history_ends", "no::such", "a page > row"])
            self.assertEqual(code, 0)
            self.assertEqual(
                not_found(results), [("every_history_ends", ["histories::every_history_ends"]), ("no::such", [])]
            )
            # It is no test program's result: the engine reads the properties, and a test's outcome is read from the
            # files of programs only.
            self.assertEqual((results / "rust.xml").read_text(), "<testsuites/>\n")

class ListAgainst(unittest.TestCase):
    def test_a_test_the_run_reported_that_the_reading_does_not_find_fails_the_comparison(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "w"
            workspace(root)
            junit = Path(tmp) / "junit.xml"

            def compare(*cases):
                junit.write_text("<testsuites>" + "".join(
                    f'<testsuite name="{binary}"><testcase name="{name}"/></testsuite>' for binary, name in cases
                ) + "</testsuites>")
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    code = fr.main(["--root", str(root), "--list", "--against", str(junit)])
                return code, out.getvalue()

            self.assertEqual(compare(("upper", "tests::own"))[0], 0)
            code, out = compare(("upper", "tests::own"), ("upper", "made_by_a_macro"))
            self.assertEqual(code, 1)
            self.assertIn("    upper made_by_a_macro", out)


class Results(unittest.TestCase):
    def test_a_program_not_built_is_a_suite_with_no_case_and_its_first_own_error(self):
        program = fr.Program("upper", Path("/w/crates/upper"), "test", "all", Path("/w/crates/upper/tests/all/main.rs"))

        def message(directory, kind, name, text):
            return {"reason": "compiler-message", "manifest_path": f"{directory}/Cargo.toml",
                    "target": {"kind": [kind], "name": name}, "message": {"level": "error", "rendered": text}}

        own = message("/w/crates/upper", "test", "all", "error[E0425]: cannot find value `x`")
        below = message("/w/crates/lower", "lib", "lower", "error[E0308]: mismatched types")
        warning = dict(own, message={"level": "warning", "rendered": "unused"})
        self.assertEqual(fr.why_unbuilt([warning, own, below], program), "error[E0425]: cannot find value `x`")
        self.assertEqual(fr.why_unbuilt([below], program),
                         "not built: the lib lower, which it uses, did not compile:\nerror[E0308]: mismatched types")
        lib = fr.Program("upper", Path("/w/crates/upper"), "lib", "upper", Path("/w/crates/upper/src/lib.rs"))
        self.assertEqual(fr.why_unbuilt([message("/w/crates/upper", "lib", "upper", "e")], lib), "e")
        xml = ET.fromstring(fr.unbuilt_xml([("upper::all", "error <here> & \"there\"")]))
        [suite] = xml.iter("testsuite")
        self.assertEqual((suite.get("name"), list(suite.iter("testcase"))), ("upper::all", []))
        self.assertEqual(suite.find("error").text, "error <here> & \"there\"")

    def test_what_became_of_each_test_is_read_from_nextests_junit(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "rust-1.xml"
            path.write_text("""<testsuites>
  <testsuite name="lower"><testcase name="tests::a"/><testcase name="tests::b"><failure type="test failure"/></testcase>
  <testcase name="tests::c"><failure type="test timeout"/></testcase></testsuite>
  <testsuite name="upper"><testcase name="tests::a"><skipped/></testcase></testsuite>
</testsuites>""")
            self.assertEqual(fr.outcomes([path]), {
                "tests::a": [("lower", "passed"), ("upper", "skipped")],
                "tests::b": [("lower", "failed")],
                "tests::c": [("lower", "stopped")],
            })


class Time(unittest.TestCase):
    def test_the_pieces_add_up_to_the_total_and_leave_the_wrappers_out(self):
        records = [
            {"role": "cargo", "command": "metadata", "child": 0.2, "wrapper": 0.02, "status": 0},
            {"role": "cargo", "command": "test", "child": 4.0, "wrapper": 0.02, "status": 0},
            {"role": "query", "child": 0.05, "wrapper": 0.01, "status": 0},
            {"role": "compile", "crate": "upper", "test": True, "package": "upper", "manifest_dir": "/w/upper",
             "child": 3.0, "wrapper": 0.01, "status": 0},
            {"role": "link", "child": 0.8, "wrapper": 0.01, "status": 0},
        ]
        result = fr.account(records, own=0.3, children=5.0, finding=0.1, queries=0.04)
        p = {k: round(v, 6) for k, v in result["pieces"].items()}
        self.assertEqual(p["compiling"], round(3.0 - 0.8 - 0.01, 6))
        self.assertEqual(p["linking"], 0.8)
        # Cargo's own work is every run of Cargo less the compiles and the compiler wrapper's own time.
        self.assertEqual(p["cargo"], round(4.2 - 3.0 - 0.01 - 0.01, 6))
        self.assertEqual(p["tests"], round(5.0 - 0.04 - 4.2 - 0.04, 6))
        self.assertEqual(p["own"], round(0.3 - 0.1 + 0.04, 6))
        self.assertAlmostEqual(sum(result["pieces"].values()), result["total"])
        self.assertAlmostEqual(result["total"], 5.3 - 0.07)
        self.assertEqual(result["cargo_runs"], ["metadata", "test"])
        self.assertIn("upper upper (tests)", fr.time_table(result, Path("/w")))

    def test_the_json_holds_every_piece_and_the_total_the_table_prints_a_piece_of_none_as_zero(self):
        records = [
            {"role": "cargo", "command": "test", "child": 4.0, "wrapper": 0.02, "status": 0},
            {"role": "compile", "crate": "upper", "test": True, "package": "upper", "manifest_dir": "/w/upper",
             "child": 3.0, "wrapper": 0.01, "status": 0},
            {"role": "link", "child": 0.8, "wrapper": 0.01, "status": 0},
        ]
        result = fr.account(records, own=0.3, children=5.0, finding=0.1, queries=0.0)
        written = fr.time_json(result)
        self.assertEqual(set(written["pieces"]),
                         {"finding", "preparing", "cargo", "compiling", "linking", "tests", "own"})
        # No preparing command ran: its piece is there, as 0, not left out.
        self.assertEqual(written["pieces"]["preparing"], 0.0)
        self.assertAlmostEqual(sum(written["pieces"].values()), written["total"])
        table = fr.time_table(result, Path("/w"))
        [total_line] = [line for line in table.splitlines() if line.split()[:1] == ["total"]]
        self.assertTrue(total_line.endswith(f"{written['total']:>7.2f}"), total_line)
        self.assertEqual(written["compiled"], [{"package": "upper", "crate": "upper", "test": True, "seconds": 3.0}])
        self.assertEqual(written["links"], 1)

    def test_the_seconds_file_has_a_row_for_each_crate_and_file_and_the_rows_of_a_step_add_up_to_it(self):
        records = [
            {"role": "cargo", "command": "test", "child": 4.0, "wrapper": 0.02, "status": 0},
            {"role": "compile", "crate": "upper", "test": True, "package": "upper", "manifest_dir": "/w/upper",
             "child": 3.0, "wrapper": 0.01, "status": 0},
            {"role": "compile", "crate": "upper", "test": False, "package": "upper", "manifest_dir": "/w/upper",
             "child": 1.0, "wrapper": 0.01, "status": 0},
            {"role": "compile", "crate": "lower", "test": False, "package": "lower", "manifest_dir": "/w/lower",
             "child": 0.5, "wrapper": 0.01, "status": 0},
            {"role": "link", "package": "upper", "crate": "upper", "output": "/w/target/deps/all-0123456789abcdef",
             "child": 0.8, "wrapper": 0.01, "status": 0},
            {"role": "link", "package": "upper", "crate": "upper", "output": "/w/target/deps/all-fedcba9876543210",
             "child": 0.2, "wrapper": 0.01, "status": 0},
        ]
        result = fr.account(records, own=0.3, children=6.0, finding=0.1, queries=0.0)
        text = fr.seconds_csv(result)
        lines = text.splitlines()
        self.assertEqual(lines[0], "command,step,unit,seconds")
        rows = [line.split(",") for line in lines[1:]]
        self.assertTrue(all(row[0] == "rust" and len(row) == 4 for row in rows), lines)

        def step(name):
            return {unit: float(seconds) for _, s, unit, seconds in rows if s == name}

        # The crates compiled each have a row, and the links rustc started are taken from the crate that linked them.
        compiling = step("compiling")
        self.assertEqual(set(compiling), {"upper upper (tests)", "upper upper", "lower lower"})
        self.assertAlmostEqual(compiling["upper upper (tests)"], 3.0 - 0.8 - 0.01 - 0.2 - 0.01, places=3)
        self.assertAlmostEqual(compiling["upper upper"], 1.0, places=3)
        self.assertAlmostEqual(sum(compiling.values()), result["pieces"]["compiling"], places=3)
        # Two files of the same name and different hashes are one unit.
        self.assertEqual(step("linking"), {"upper all": 1.0})
        self.assertAlmostEqual(sum(step("linking").values()), result["pieces"]["linking"], places=3)
        # A step with no unit has one row with the unit empty; what the tests take is not in the file.
        for name in ("finding", "cargo", "own"):
            self.assertEqual(list(step(name)), [""], name)
        # The preparing command did not run: it has no row, not a row of none.
        self.assertEqual(step("preparing"), {})
        self.assertNotIn("tests", [row[1] for row in rows])
        self.assertNotIn("total", [row[1] for row in rows])

    def test_a_link_no_compile_claims_is_taken_from_the_largest_crate_so_that_the_rows_still_add_up(self):
        records = [
            {"role": "compile", "crate": "big", "test": False, "package": "big", "manifest_dir": "/w/big",
             "child": 3.0, "wrapper": 0.0, "status": 0},
            {"role": "compile", "crate": "small", "test": False, "package": "small", "manifest_dir": "/w/small",
             "child": 0.5, "wrapper": 0.0, "status": 0},
            {"role": "link", "child": 0.4, "wrapper": 0.0, "status": 0},
        ]
        result = fr.account(records, own=0.1, children=3.5, finding=0.0, queries=0.0)
        rows = fr.seconds_rows(result)
        compiling = {unit: seconds for step, unit, seconds in rows if step == "compiling"}
        self.assertAlmostEqual(compiling["big big"], 2.6, places=6)
        self.assertAlmostEqual(compiling["small small"], 0.5, places=6)
        self.assertAlmostEqual(sum(compiling.values()), result["pieces"]["compiling"], places=6)
        self.assertEqual([(step, unit) for step, unit, _ in rows if step == "linking"], [("linking", "")])

    def test_a_piece_measured_a_little_under_nothing_gives_no_negative_row_that_the_engine_would_refuse_the_file_for(self):
        # Processor time is counted in ticks of the kernel and added up from three records, so that a piece got by taking
        # records away from another can come out a thousandth of a second under nothing: here Cargo's own work, which is
        # what Cargo took less what rustc and the wrappers took. The engine's reader refuses a file with a number under
        # nothing as a whole, so that the JUnit beside it would be read as unreadable (`results::seconds`).
        records = [
            {"role": "cargo", "command": "test", "child": 1.0, "wrapper": 0.0, "status": 0},
            {"role": "compile", "crate": "upper", "test": False, "package": "upper", "manifest_dir": "/w/upper",
             "child": 1.0, "wrapper": 0.0007, "status": 0},
        ]
        result = fr.account(records, own=0.3, children=1.0, finding=0.1, queries=0.0)
        self.assertLess(result["pieces"]["cargo"], 0.0)
        for line in fr.seconds_csv(result).splitlines()[1:]:
            self.assertGreaterEqual(float(line.rsplit(",", 1)[1]), 0.0, line)

    def test_a_request_writes_the_seconds_file_beside_the_junit_whatever_ran(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results = Path(tmp) / "w", Path(tmp) / "results"
            workspace(root)
            with contextlib.redirect_stdout(io.StringIO()):
                code = fr.main(["--root", str(root), "--results", str(results), "no::such"])
            self.assertEqual(code, 0)
            lines = (results / "rust.seconds.csv").read_text().splitlines()
            self.assertEqual(lines[0], "command,step,unit,seconds")
            # Nothing was built or run, so only what the tool itself did has a row.
            self.assertEqual([line.split(",")[1] for line in lines[1:]], ["finding", "own"])
            self.assertTrue((results / "rust.xml").is_file())
            # The steps it took ended well: the status file has a row for each row of the seconds file, each `ok`.
            self.assertEqual(
                (results / "rust.status.csv").read_text().splitlines(),
                ["command,step,unit,status", "rust,finding,,ok", "rust,own,,ok"],
            )

    def test_the_status_file_has_a_row_for_each_row_of_the_seconds_file_and_the_steps_that_build_failed_where_a_program_was_not_built(self):
        records = [
            {"role": "cargo", "command": "test", "child": 4.0, "wrapper": 0.02, "status": 0},
            {"role": "compile", "crate": "upper", "test": True, "package": "upper", "manifest_dir": "/w/upper",
             "child": 3.0, "wrapper": 0.01, "status": 0},
            {"role": "link", "package": "upper", "crate": "upper", "output": "/w/target/deps/all-0123456789abcdef",
             "child": 0.8, "wrapper": 0.01, "status": 0},
        ]
        result = fr.account(records, own=0.3, children=4.0, finding=0.1, queries=0.0)
        seconds = [(step, unit) for step, unit, _ in fr.seconds_rows(result)]
        self.assertTrue({"finding", "cargo", "compiling", "linking", "own"} <= {step for step, _ in seconds}, seconds)

        def statuses(built):
            lines = fr.status_csv(result, built).splitlines()
            self.assertEqual(lines[0], "command,step,unit,status")
            return [tuple(line.split(",")) for line in lines[1:]]

        well = statuses(True)
        self.assertEqual([row[1:3] for row in well], seconds, "a row for each row of the seconds file, in its order")
        self.assertEqual({row[3] for row in well}, {"ok"})
        stopped = {row[1]: row[3] for row in statuses(False)}
        # What builds did not end well; finding the tests and the tool's own work did.
        self.assertEqual(
            stopped, {"finding": "ok", "cargo": "failed", "compiling": "failed", "linking": "failed", "own": "ok"}
        )

    def test_json_names_a_file_that_the_request_writes_whatever_ran(self):
        with tempfile.TemporaryDirectory() as tmp:
            root, results, out = Path(tmp) / "w", Path(tmp) / "results", Path(tmp) / "time.json"
            workspace(root)
            with contextlib.redirect_stdout(io.StringIO()):
                code = fr.main(["--root", str(root), "--results", str(results), "--json", str(out), "no::such"])
            self.assertEqual(code, 0)
            written = json.loads(out.read_text())
            self.assertEqual(set(written["pieces"]),
                             {"finding", "preparing", "cargo", "compiling", "linking", "tests", "own"})
            self.assertAlmostEqual(sum(written["pieces"].values()), written["total"])
            self.assertEqual((written["compiled"], written["links"]), ([], 0))


class Wrappers(unittest.TestCase):
    def test_cargo_a_compile_and_its_link_are_logged_with_their_times_and_exit_codes(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            rustc_wrapper = fr.write_wrapper(tmp / "own/rustc", "rustc")
            linker_wrapper = fr.write_wrapper(tmp / "own/linker/cc", "linker")
            cargo_wrapper = fr.write_wrapper(tmp / "own/cargo", "cargo")
            log = tmp / "log"
            # Python programs stand in for the linker, for rustc, which starts the linker by its name as rustc does
            # and ends with 3, and for Cargo, which runs that compile and says whether it was given `CARGO`.
            linker = executable(tmp / "real-cc", "")
            rustc = executable(
                tmp / "rustc", "import subprocess, sys\nsubprocess.run(['cc', '-o', 'out'])\nsys.exit(3)\n"
            )
            compile_ = [str(rustc_wrapper), str(rustc), "--crate-name", "demo", "--test"]
            cargo = executable(tmp / "cargo", f"import os, subprocess\nsubprocess.run({compile_!r})\n"
                                    "print('CARGO' in os.environ)\n")
            path = f"{tmp / 'own/linker'}{os.pathsep}{os.environ['PATH']}"
            env = dict(os.environ, **{fr.LOG_VAR: str(log), fr.LINKER_VAR: str(linker), fr.CARGO_VAR: str(cargo),
                                      "CARGO": "given", "PATH": path})
            done = subprocess.run([str(cargo_wrapper), "--color=never", "test", "--no-run"], env=env,
                                  capture_output=True, text=True)
            self.assertEqual((done.returncode, done.stdout), (0, "False\n"))
            records = [ast.literal_eval(line) for line in log.read_text().splitlines()]
        self.assertEqual([r["role"] for r in records], ["link", "compile", "cargo"])
        link, compile_record, cargo_record = records
        self.assertEqual((compile_record["crate"], compile_record["test"], compile_record["status"]), ("demo", True, 3))
        self.assertEqual(cargo_record["command"], "test")
        # Each program's time holds the time of what it waited for, and each wrapper's own time is apart.
        self.assertGreater(compile_record["child"], link["child"] + link["wrapper"])
        self.assertGreater(cargo_record["child"], compile_record["child"] + compile_record["wrapper"])
        self.assertTrue(all(r["wrapper"] > 0 for r in records))

    def test_the_workspaces_own_compiler_wrapper_still_runs_rustc_and_a_query_is_no_compile(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            wrapper = fr.write_wrapper(tmp / "own/rustc", "rustc")
            inner = executable(tmp / "inner", "import subprocess, sys\nprint('inner', flush=True)\n"
                                    "sys.exit(subprocess.run(sys.argv[1:]).returncode)\n")
            rustc = executable(tmp / "rustc", "print('rustc')\n")
            log = tmp / "log"
            env = dict(os.environ, **{fr.LOG_VAR: str(log), fr.INNER_VAR: str(inner)})
            done = subprocess.run([str(wrapper), str(rustc), "-vV"], env=env, capture_output=True, text=True)
            self.assertEqual((done.returncode, done.stdout), (0, "inner\nrustc\n"))
            self.assertEqual([ast.literal_eval(line)["role"] for line in log.read_text().splitlines()], ["query"])


if __name__ == "__main__":
    unittest.main()
