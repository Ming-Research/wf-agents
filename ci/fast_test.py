#!/usr/bin/env python3
"""Tests of `ci/fast`. Most build a small checkout in a temporary directory, with a copy of the command in it, and run the
command there with stand-ins for cargo, npm and the page's tools on its PATH, which keep how each was called and answer as
the case says; the others ask one part of it. Run it with `python3 ci/fast_test.py` from any directory.
"""

import importlib.util
import json
import os
import shutil
import subprocess
import tempfile
import unittest
import xml.etree.ElementTree as ET
from importlib.machinery import SourceFileLoader
from pathlib import Path

COMMAND = Path(__file__).resolve().parent / "fast"


def command_in(root):
    """The command as a module whose checkout is this directory."""
    loader = SourceFileLoader("fast", str(COMMAND))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader("fast", loader))
    loader.exec_module(module)
    module.ROOT, module.CLIENT = Path(os.path.realpath(root)), Path(os.path.realpath(root)) / "client"
    return module


def put(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


# The sources of a workspace of three packages: `a`, a library with a file of tests and helpers two programs share;
# `b`, a library that takes a file of `a` as a module of its own; and `wf-agents`, the command.
SOURCES = {
    "crates/a/src/lib.rs": "mod inner;\n\npub mod wide {\n    mod deep;\n}\n\n#[cfg(test)]\nmod tests {\n    fn at_the_root() {}\n}\n",
    "crates/a/src/inner.rs": "#[cfg(test)]\n#[path = \"../support/inner_tests.rs\"]\nmod tests;\nfn helper() {}\n",
    "crates/a/support/inner_tests.rs": "fn in_a_file_of_tests() {}\ncases! { made_by_a_macro }\n",
    "crates/a/src/wide/deep.rs": "mod tests {\n    fn deep_down() {}\n}\n",
    "crates/a/tests/one.rs": "mod shared;\nfn alike() {}\n",
    "crates/a/tests/shared/mod.rs": "fn in_the_helpers() {}\n",
    "crates/a/tests/two/main.rs": "#[path = \"../shared/mod.rs\"]\nmod shared;\nmod part;\nfn alike() {}\n",
    "crates/a/tests/two/part.rs": "fn in_a_part() {}\n",
    "crates/b/src/lib.rs": "#[path = \"../../a/support/inner_tests.rs\"]\nmod tests;\n",
    "crates/b/tests/one.rs": "fn only_in_b() {}\n",
    "crates/wf-agents/src/main.rs": "fn main() {}\n\nmod tests {\n    fn of_the_command() {}\n}\n",
    "crates/wf-agents/tests/real_page.rs": "fn of_the_page() {}\n",
}


# What each package uses; `dev` is what its tests alone use.
DEPENDS = {"b": [("a", "dev")]}


def target(root, kind, name, src):
    return {"kind": [kind], "name": name, "src_path": str(Path(os.path.realpath(root)) / src), "test": True}


def metadata(root):
    """What `cargo metadata` says of the workspace."""
    packages = {
        "a": [("lib", "a", "src/lib.rs"), ("test", "one", "tests/one.rs"), ("test", "two", "tests/two/main.rs")],
        "b": [("lib", "b", "src/lib.rs"), ("test", "one", "tests/one.rs")],
        "wf-agents": [("bin", "wf-agents", "src/main.rs"), ("test", "real_page", "tests/real_page.rs")],
    }
    return {
        "target_directory": str(root / "target"),
        "packages": [
            {
                "name": name,
                "id": f"path+file:///{name}",
                "dependencies": [{"name": d, "path": "/" + d, "kind": kind} for d, kind in DEPENDS.get(name, ())],
                "manifest_path": str(Path(os.path.realpath(root)) / "crates" / name / "Cargo.toml"),
                "targets": [target(root, kind, at, f"crates/{name}/{src}") for kind, at, src in targets],
            }
            for name, targets in packages.items()
        ],
    }


class Sources(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        for path, text in SOURCES.items():
            put(self.root / path, text)
        self.fast = command_in(self.root)
        self.programs = self.fast.programs_of(metadata(self.root))

    def holding(self, name):
        found = self.fast.programs_holding([name], self.programs)
        return [self.fast.binary_id(p) for p in found[name]]

    def chosen(self, *ids):
        return [p for p in self.programs if self.fast.binary_id(p) in ids]


class Programs(Sources):
    def test_a_name_is_in_the_programs_whose_modules_make_its_path(self):
        for name, found in {
            "tests::at_the_root": ["a"],
            "wide::deep::tests::deep_down": ["a"],
            "alike": ["a::one", "a::two"],
            "shared::in_the_helpers": ["a::one", "a::two"],
            "part::in_a_part": ["a::two"],
            "only_in_b": ["b::one"],
            "tests::of_the_command": ["wf-agents::bin/wf-agents"],
            # A file taken as a module by its `#[path]`, in each package that takes it, by the name it has there.
            "inner::tests::in_a_file_of_tests": ["a"],
            "tests::in_a_file_of_tests": ["b"],
        }.items():
            self.assertEqual(self.holding(name), found, name)

    def test_a_name_a_macro_is_given_is_found_by_its_word(self):
        self.assertEqual(self.holding("inner::tests::made_by_a_macro"), ["a"])

    def test_a_name_in_no_module_of_its_path_or_in_no_source_is_in_no_program(self):
        for name in ("deep_down", "tests::deep_down", "no_such_test"):
            self.assertEqual(self.holding(name), [], name)

    def test_the_calls_of_cargo_build_every_program_chosen_and_no_other(self):
        for ids in (
            ["a"],
            ["a", "b"],
            ["a", "a::one", "b::one"],
            ["a::one"],
            ["a::one", "b"],
            ["a::two", "b::one", "wf-agents::bin/wf-agents"],
            ["a", "a::one", "a::two", "b", "b::one", "wf-agents::bin/wf-agents", "wf-agents::real_page"],
        ):
            chosen = self.chosen(*ids)
            calls = self.fast.calls_for(chosen, self.programs)
            built = set().union(*(self.fast.built_by(call, self.programs) for call in calls))
            self.assertEqual(built, set(chosen), ids)

    def test_programs_that_one_call_builds_are_one_call(self):
        calls = self.fast.calls_for(self.chosen("a", "a::one", "a::two", "wf-agents::bin/wf-agents"), self.programs)
        self.assertEqual(len(calls), 1, calls)

    def test_a_call_names_the_package_whose_dependencies_have_every_feature(self):
        self.assertEqual(
            self.fast.arguments(self.chosen("a", "a::two")), ["-p", "a", "-p", "wf-agents", "--lib", "--test", "two"]
        )


# A stand-in for a command: it keeps how it was called and with which page, and runs what the case gives it.
STAND_IN = """#!/usr/bin/env python3
import json, os, pathlib, sys
place = pathlib.Path(os.environ["PLACE"])
name, args = pathlib.Path(sys.argv[0]).name, sys.argv[1:]
with open(place / "calls", "a") as calls:
    calls.write(json.dumps([name, *args, "WF_BUILD_PAGE=" + os.environ.get("WF_BUILD_PAGE", "")]) + "\\n")
exec((place / (name + ".py")).read_text())
"""

CARGO = """
answers = json.loads((place / "cargo.json").read_text())
if args[0] == "metadata":
    print(json.dumps(answers["metadata"]))
elif args[0] == "test":
    asked = {a for a in args}
    failed = False
    # As cargo does, nothing is begun after the first unit that does not compile. A library (`a:lib`) is a unit of its own,
    # compiled before what is built with it.
    for package in answers["metadata"]["packages"]:
        if package["name"] not in asked or failed:
            continue
        for target in package["targets"]:
            kind = target["kind"][0]
            lib = kind == "lib"
            if not (("--lib" in asked) if lib else any(args[i] == "--" + kind and args[i + 1] == target["name"] for i in range(len(args) - 1))):
                continue
            if failed:
                continue
            of = {"package_id": package["id"], "target": target}
            unit = package["name"] + ":" + target["name"]
            uses = [] if lib else [package["name"]]
            for other in answers["metadata"]["packages"]:
                if any(d["name"] == other["name"] for d in package["dependencies"]):
                    uses.append(other["name"])
            for used in [u for u in uses if u + ":lib" in answers["errors"]]:
                failed = True
                of_lib = next(p for p in answers["metadata"]["packages"] if p["name"] == used)
                said = {"level": "error", "rendered": answers["errors"][used + ":lib"]}
                print(json.dumps({"reason": "compiler-message", "message": said, "package_id": of_lib["id"], "target": of_lib["targets"][0]}))
            if unit in answers["errors"]:
                failed = True
                said = {"level": "error", "rendered": answers["errors"][unit]}
                print(json.dumps({"reason": "compiler-message", "message": said, **of}))
            if not failed:
                print(json.dumps({"reason": "compiler-artifact", "profile": {"test": True}, "executable": "/x", **of}))
    print(json.dumps({"reason": "build-finished", "success": not failed}))
    sys.exit(101 if failed else 0)
elif args[0] == "fmt":
    sys.exit(1 if answers["unformatted"] in args else 0)
elif args[0] == "clippy":
    if answers["warns"]:
        said = {"level": "warning", "rendered": answers["warns"]}
        for mode in (False, True):
            print(json.dumps({"reason": "compiler-message", "message": said, "target": {}}))
    print(json.dumps({"reason": "build-finished", "success": True}))
elif args[:2] == ["nextest", "run"]:
    config = pathlib.Path(args[args.index("--config-file") + 1])
    (place / "config").write_text(config.read_text())
    junit = pathlib.Path(answers["metadata"]["target_directory"]) / "nextest/ci/junit.xml"
    junit.parent.mkdir(parents=True, exist_ok=True)
    cases = "".join(f'<testcase name="{n}"/>' for n in answers["ran"] if f"test(={n})" in args[args.index("-E") + 1])
    junit.write_text(f'<testsuites><testsuite name="s">{cases}</testsuite></testsuites>')
    sys.exit(answers["ended"])
"""

VITEST = """
tests = json.loads((place / "page.json").read_text())
if args[0] == "list":
    project = args[args.index("--project") + 1]
    to = next(a.split("=", 1)[1] for a in args if a.startswith("--json="))
    listed = [t for t in tests if (".browser." in t["file"]) == (project == "browser")]
    pathlib.Path(to).write_text(json.dumps([{"name": t["name"], "file": os.getcwd() + "/" + t["file"]} for t in listed]))
else:
    import re
    pattern = re.compile(next(a.split("=", 1)[1] for a in args if a.startswith("--testNamePattern=")))
    to = next(a.split("=", 1)[1] for a in args if a.startswith("--outputFile.junit="))
    cases = ""
    for t in tests:
        if t["file"] in args:
            skipped = "" if pattern.search(t["name"].replace(" > ", " ")) else "<skipped/>"
            cases += f'<testcase name="{t["name"]}">{skipped}</testcase>'.replace(" > ", " &gt; ")
    pathlib.Path(to).write_text(f"<testsuites><testsuite>{cases}</testsuite></testsuites>")
"""

# `npm ci` installs the page's tools, and `npm run build` leaves a page with its stamp.
NPM = """
import hashlib
lock = pathlib.Path("package-lock.json").read_bytes()
if args[0] == "run":
    os.makedirs("dist", exist_ok=True)
    pathlib.Path("dist/index.html").write_text("page")
    pathlib.Path("dist/source.sha256").write_text(hashlib.sha256(lock).hexdigest() + "  package-lock.json\\n")
"""

PAGE_FILES = {
    "src/a.test.ts": "describe('the a', () => { it('does it', f); it('it\\'s done', f); it.each(x)('is %s', f); });",
    "src/b.browser.test.tsx": "describe('the b', () => { it('is drawn', f); });",
    "src/c.test.ts": "it('works', f); describe.each(y)('of %s', () => { it(`is ${z}`, f); });",
}
PAGE_TESTS = [
    ("the a > does it", "src/a.test.ts"),
    ("the a > it's done", "src/a.test.ts"),
    ("the a > is red", "src/a.test.ts"),
    ("the b > is drawn", "src/b.browser.test.tsx"),
    ("works", "src/c.test.ts"),
    ("of one > is two", "src/c.test.ts"),
]


class Runs(unittest.TestCase):
    """The command run as a whole, in a checkout every case starts with as it was made."""

    @classmethod
    def setUpClass(cls):
        directory = tempfile.TemporaryDirectory()
        cls.addClassCleanup(directory.cleanup)
        cls.root = Path(os.path.realpath(directory.name)) / "checkout"
        cls.place = cls.root.parent / "place"
        cls.results = cls.root.parent / "results"
        for path, text in SOURCES.items():
            put(cls.root / path, text)
        for path, text in PAGE_FILES.items():
            put(cls.root / "client" / path, text)
        put(cls.root / "ci/fast", COMMAND.read_text(encoding="utf-8"))
        put(cls.root / ".config/nextest.toml", '[profile.ci.junit]\npath = "junit.xml"\n')
        put(cls.root / "client/package-lock.json", "{}")
        put(cls.place / "page.json", json.dumps([{"name": n, "file": f} for n, f in PAGE_TESTS]))
        put(cls.place / "vitest.py", VITEST)
        put(cls.place / "playwright.py", "")
        put(cls.place / "tsc.py", "sys.exit(2 if pathlib.Path('src/wrong.ts').exists() else 0)\n")
        put(cls.place / "eslint.py", "")
        put(cls.root / "docs/check_citations.py", "print('the citations are checked')\n")
        for name in ("rustfmt.toml", "rust-toolchain.toml"):
            put(cls.root / name, name)
        put(cls.place / "npm.py", NPM)
        for name, where in (
            ("cargo", cls.place / "bin"),
            ("npm", cls.place / "bin"),
            ("vitest", cls.root / "client/node_modules/.bin"),
            ("playwright", cls.root / "client/node_modules/.bin"),
            ("tsc", cls.root / "client/node_modules/.bin"),
            ("eslint", cls.root / "client/node_modules/.bin"),
        ):
            put(where / name, STAND_IN)
            (where / name).chmod(0o755)
        subprocess.run(["git", "init", "-q"], cwd=cls.root, check=True)
        put(cls.root / ".git/info/exclude", "node_modules\ntarget\ndist\n__pycache__\n")
        cls.commit()

    @classmethod
    def commit(cls, changed=None):
        """Commits the checkout, with another line in each file of these."""
        for path in changed or []:
            with open(cls.root / path, "a", encoding="utf-8") as file:
                file.write("// changed\n")
        for args in (["add", "-A"], ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "c"]):
            subprocess.run(["git", *args], cwd=cls.root, check=True)

    def setUp(self):
        put(self.place / "cargo.py", CARGO)
        for left in (self.root / "client/dist", self.root / "target", self.place / "page-builds", self.results):
            shutil.rmtree(left, ignore_errors=True)
        (self.root / "client/node_modules/.wf-lock").unlink(missing_ok=True)

    def run_it(self, tests="", errors=None, ran=(), ended=0, stop="", checks="", warns="", unformatted=""):
        """Runs the command for these tests, the named units of cargo's failing, these tests run by nextest, clippy warning
        so and this package unformatted. Gives its code and what it said."""
        answers = {"metadata": metadata(self.root), "errors": errors or {}, "ran": list(ran), "ended": ended}
        answers |= {"warns": warns, "unformatted": unformatted}
        put(self.place / "cargo.json", json.dumps(answers))
        put(self.place / "calls", "")
        done = subprocess.run(
            ["python3", "-I", str(self.root / "ci/fast")],
            env={
                "PATH": f"{self.place / 'bin'}:{os.environ['PATH']}",
                "HOME": str(self.place),
                "PLACE": str(self.place),
                "TESTS": tests,
                "CHECKS": checks,
                "TEST_STOP": stop,
                "RESULTS": str(self.results),
            },
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            check=False,
        )
        return done.returncode, done.stdout

    def calls(self, *of):
        lines = (self.place / "calls").read_text(encoding="utf-8").splitlines()
        return [call for call in map(json.loads, lines) if call[: len(of)] == list(of)]

    def cases(self):
        """The tests the results say ran, and the units they say were not built, each with its error."""
        ran, unbuilt = set(), {}
        for file in self.results.iterdir():
            for suite in ET.parse(file).iter("testsuite"):
                ran |= {case.get("name") for case in suite.iter("testcase") if case.find("skipped") is None}
                if suite.find("error") is not None:
                    unbuilt[suite.get("name")] = suite.find("error").text
        return ran, unbuilt

    def test_a_rust_test_builds_and_runs_its_program_alone_with_no_page_and_no_list_of_the_pages_tests(self):
        code, said = self.run_it("tests::at_the_root\n", ran=["tests::at_the_root"])
        self.assertEqual(code, 0, said)
        self.assertEqual(self.cases(), ({"tests::at_the_root"}, {}))
        built = self.calls("cargo", "test")
        self.assertEqual(len(built), 1, built)
        self.assertEqual(built[0][-6:], ["-p", "a", "-p", "wf-agents", "--lib", "WF_BUILD_PAGE=none"])
        self.assertEqual(self.calls("npm") + self.calls("vitest"), [], said)

    def test_a_program_that_needs_the_page_has_it_built_and_the_next_finds_it_built(self):
        code, said = self.run_it("of_the_page\n", ran=["of_the_page"])
        self.assertEqual(code, 0, said)
        self.assertEqual([c[1:3] for c in self.calls("npm")], [["ci", "WF_BUILD_PAGE="], ["run", "build"]], said)
        self.assertEqual({c[-1] for c in self.calls("cargo", "test")}, {"WF_BUILD_PAGE="})
        self.run_it("of_the_page\n", ran=["of_the_page"])
        self.assertEqual(self.calls("npm"), [])
        # The machine keeps the build for a checkout that has none.
        subprocess.run(["rm", "-r", str(self.root / "client/dist")], check=True)
        self.run_it("of_the_page\n", ran=["of_the_page"])
        self.assertEqual(self.calls("npm"), [])
        self.assertTrue((self.root / "client/dist/index.html").is_file())

    def test_a_test_that_fails_ends_the_run_red(self):
        code, said = self.run_it("tests::at_the_root\n", ran=["tests::at_the_root"], ended=100)
        self.assertEqual(code, 100, said)

    def test_a_program_that_does_not_compile_is_said_and_the_others_tests_run(self):
        code, said = self.run_it(
            "tests::at_the_root\nonly_in_b\npart::in_a_part\n", errors={"a:a": "error: <wrong> & no\n"}, ran=["only_in_b"]
        )
        self.assertEqual(code, 101, said)
        self.assertEqual(self.cases(), ({"only_in_b"}, {"a": "error: <wrong> & no\n"}))
        self.assertIn("error: <wrong> & no", said)
        # What cargo did not begin is built, and only what was built is run.
        ran = [c for call in self.calls("cargo", "nextest") for c in call]
        self.assertTrue({"two", "one"} <= set(ran), ran)
        self.assertNotIn("--lib", ran)

    def test_what_is_built_with_a_library_that_does_not_compile_is_said_to_depend_on_it_and_the_rest_runs(self):
        code, said = self.run_it(
            "only_in_b\npart::in_a_part\ntests::in_a_file_of_tests\ntests::of_the_command\n",
            errors={"a:lib": "error: of the library\n"},
            ran=["tests::of_the_command"],
        )
        self.assertEqual(code, 101, said)
        depends = "not built: a unit it depends on did not compile (a)"
        ran, unbuilt = self.cases()
        self.assertEqual(ran, {"tests::of_the_command"})
        self.assertEqual(unbuilt, {"a::two": depends, "b": depends, "b::one": depends})
        # It is asked for once, with what is built with it, and not again.
        self.assertLessEqual(len(self.calls("cargo", "test")), 2)

    def test_a_build_cargo_cannot_begin_is_no_program_that_does_not_compile(self):
        put(self.place / "cargo.py", CARGO.replace('elif args[0] == "test":', 'elif args[0] == "test":\n    sys.exit(101)\nelif args[0] == "never":'))
        code, said = self.run_it("tests::at_the_root\n")
        self.assertEqual(code, 101, said)
        self.assertEqual(self.cases(), (set(), {}))

    def test_a_name_in_no_source_is_said_and_a_run_of_nothing_reports_no_test(self):
        code, said = self.run_it("no_such_test\n")
        self.assertEqual(code, 0, said)
        self.assertIn("In the sources of no program of tests: no_such_test", said)
        self.assertEqual([f.name for f in self.results.iterdir()], ["none.xml"])
        self.assertEqual(self.calls("cargo", "test") + self.calls("vitest"), [])

    def test_a_name_in_several_programs_is_run_in_each_and_said(self):
        _, said = self.run_it("alike\n", ran=["alike"])
        self.assertIn("In the sources of several programs: alike: a::one, a::two", said)
        self.assertEqual(self.calls("cargo", "test")[0][-5:-1], ["--test", "one", "--test", "two"])

    def test_names_on_one_line_are_split_at_white_space(self):
        _, said = self.run_it("alike  only_in_b", ran=["alike", "only_in_b"])
        self.assertIn("Named: alike\nNamed: only_in_b\n", said)

    def test_the_stop_goes_into_a_copy_of_nextests_file_and_with_none_the_file_is_used_as_it_is(self):
        own = (self.root / ".config/nextest.toml").read_text(encoding="utf-8")
        self.run_it("alike\n")
        self.assertEqual((self.place / "config").read_text(encoding="utf-8"), own)
        self.run_it("alike\n", stop="12")
        self.assertEqual(
            (self.place / "config").read_text(encoding="utf-8"),
            '[profile.ci]\nslow-timeout = { period = "12s", terminate-after = 1 }\n\n' + own,
        )
        for wrong in ("twelve", "0", "1.5", "-3", "12 s"):
            code, said = self.run_it("alike\n", stop=wrong)
            self.assertNotEqual(code, 0)
            self.assertIn("TEST_STOP is not a whole number of seconds", said)
            self.assertEqual(self.calls("cargo", "test"), [])

    def test_a_page_test_is_run_in_the_file_that_writes_it_and_nothing_is_listed_or_built(self):
        code, said = self.run_it("the a > does it\nthe a > it's done\n")
        self.assertEqual(code, 0, said)
        self.assertEqual(self.cases()[0], {"the a > does it", "the a > it's done"})
        self.assertEqual([c[1:3] for c in self.calls("vitest")], [["run", "src/a.test.ts"]])
        self.assertEqual(self.calls("cargo") + self.calls("playwright"), [])

    def test_a_title_a_test_makes_is_found_by_its_describe(self):
        self.run_it("the a > is red\n")
        self.assertEqual(self.cases()[0], {"the a > is red"})
        self.assertEqual(self.calls("vitest", "list"), [])

    def test_a_name_no_file_writes_is_looked_for_in_vitests_list_and_the_browser_starts_only_where_that_has_none(self):
        self.run_it("of one > is two\n")
        self.assertEqual(self.cases()[0], {"of one > is two"})
        self.assertEqual([c[3] for c in self.calls("vitest", "list")], ["unit"])
        self.assertEqual(self.calls("playwright"), [])
        code, said = self.run_it("of nothing > is there\n")
        self.assertEqual(code, 0, said)
        self.assertEqual([c[3] for c in self.calls("vitest", "list")], ["unit", "browser"])
        self.assertIn("No page test is named: of nothing > is there", said)

    def test_a_browser_test_installs_the_browser_before_it_runs(self):
        self.run_it("the b > is drawn\n")
        self.assertEqual(self.cases()[0], {"the b > is drawn"})
        names = [c[0] for c in self.calls()]
        self.assertLess(names.index("playwright"), names.index("vitest"))
        self.assertIn("browser", self.calls("vitest", "run")[0])

    def test_a_name_of_a_rust_tests_form_is_a_page_tests_only_where_a_file_writes_it_and_no_rust_test_has_it(self):
        self.run_it("works\n")
        self.assertEqual(self.cases()[0], {"works"})
        self.run_it("alike\n", ran=["alike"])
        self.assertEqual(self.calls("vitest"), [])

    def linted(self, **how):
        """What a run of the lint does beside clippy, which it always runs: the packages whose format it looks at, whether
        it looks at the page and at the citations; with its code."""
        code, said = self.run_it(checks="lint\n", **how)
        clippy = self.calls("cargo", "clippy")
        self.assertEqual(len(clippy), 1, said)
        self.assertEqual(clippy[0][-4:], ["--workspace", "--all-targets", "--locked", "WF_BUILD_PAGE=none"])
        formats = {a for call in self.calls("cargo", "fmt") for a in call[3:-1] if a != "-p"}
        page = [c[0] for c in self.calls("tsc") + self.calls("eslint")]
        return formats, page, "the citations are checked" in said, code

    def test_each_part_of_the_lint_is_run_once_for_what_it_reads(self):
        every = {"a", "b", "wf-agents"}
        self.assertEqual(self.linted(), (every, ["tsc", "eslint"], True, 0))
        self.assertEqual(self.linted(), (set(), [], False, 0))
        self.commit(["crates/b/src/lib.rs"])
        self.assertEqual(self.linted(), ({"b"}, [], False, 0))
        self.commit(["client/src/a.test.ts"])
        self.assertEqual(self.linted(), (set(), ["tsc", "eslint"], False, 0))
        put(self.root / "docs/a.md", "1. A paragraph.\n")
        self.commit()
        self.assertEqual(self.linted(), (set(), [], True, 0))
        self.commit(["rustfmt.toml"])
        self.assertEqual(self.linted(), (every, [], False, 0))

    def test_a_part_of_the_lint_found_red_is_run_again_until_it_passes(self):
        self.linted()
        self.commit(["crates/a/src/lib.rs"])
        for _ in range(2):
            self.assertEqual(self.linted(unformatted="a"), ({"a"}, [], False, 1))
        self.assertEqual(self.linted(), ({"a"}, [], False, 0))
        put(self.root / "client/src/wrong.ts", "")
        self.commit()
        for _ in range(2):
            # What the types fail is not linted.
            self.assertEqual(self.linted(), (set(), ["tsc"], False, 2))
        # What it passed as before needs no look again.
        (self.root / "client/src/wrong.ts").unlink()
        self.commit()
        self.assertEqual(self.linted(), (set(), [], False, 0))

    def test_a_warning_of_the_compilers_or_clippys_fails_the_lint_and_is_said_once(self):
        code, said = self.run_it(checks="lint\n", warns="warning: unused variable\n")
        self.assertEqual(code, 1, said)
        self.assertEqual(said.count("warning: unused variable"), 1, said)
        self.assertIn("The lint found: clippy", said)

    def test_the_tests_and_the_lint_named_together_both_run_and_either_red_is_red(self):
        code, said = self.run_it("alike\n", ran=["alike"], checks="lint\n")
        self.assertEqual(code, 0, said)
        self.assertEqual(self.cases()[0], {"alike"})
        self.assertIn("The lint passed: ", said)
        code, said = self.run_it("alike\n", ran=["alike"], checks="lint\n", warns="warning: unused variable\n")
        self.assertEqual(code, 1, said)
        self.assertIn("warning: unused variable", said)

    def test_a_check_that_is_none_is_refused(self):
        code, said = self.run_it(checks="page\n")
        self.assertNotEqual(code, 0)
        self.assertIn("No check is named: page", said)


if __name__ == "__main__":
    unittest.main()
