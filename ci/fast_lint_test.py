#!/usr/bin/env python3
"""Tests of `fast_lint.py`: the parts that need no Cargo, rustfmt, node or page. Each case reads the script as a module
and gives it a small workspace in a temporary git checkout; where a step runs, the tools are made-up programs on the
PATH that say what they were given and fail where told. Run it with `python3 ci/fast_lint_test.py` from any directory
(it needs a python with `tomllib`, from 3.11, and git).
"""

import contextlib
import hashlib
import importlib.util
import io
import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("fast_lint", HERE / "fast_lint.py")
fl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fl)

# A workspace of three crates: `low`, `page`, which carries the page, and `bin`, which uses both; with a document, the
# citations' check and a page whose build is stamped.
WORKSPACE = {
    "Cargo.toml": '[workspace]\nmembers = ["crates/*"]\n[workspace.package]\nedition = "2024"\n'
    '[workspace.dependencies]\nlow = { path = "crates/low" }\n',
    "Cargo.lock": "",
    "crates/low/Cargo.toml": '[package]\nname = "low"\nedition.workspace = true\n',
    "crates/low/src/lib.rs": "pub fn low() {}\n",
    "crates/page/Cargo.toml": '[package]\nname = "page"\nedition = "2021"\n',
    "crates/page/src/lib.rs": "",
    "crates/bin/Cargo.toml": '[package]\nname = "bin"\nedition.workspace = true\n[dependencies]\nlow.workspace = true\n'
    '[dev-dependencies]\npage = { path = "../page" }\n',
    "crates/bin/src/main.rs": "fn main() {}\n",
    "docs/notes.md": "# Notes\n\n1. One.\n\n2. Two.\n",
    "client/src/a.tsx": "export const a = 1;\n",
    "client/index.html": "<html></html>\n",
    "client/node_modules/eslint/bin/eslint.js": "",
    "client/node_modules/typescript/bin/tsc": "",
    ".gitignore": "target\nclient/node_modules\nclient/dist\n",
}


def write(root: Path, files: dict):
    for path, text in files.items():
        path = root / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def git(root: Path, *args) -> str:
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True, text=True).stdout


def stamp_page(root: Path):
    """Writes a build of the page stamped with the sources as they are."""
    lines = []
    for path in ("src/a.tsx", "index.html"):
        lines.append(f"{hashlib.sha256((root / 'client' / path).read_bytes()).hexdigest()}  {path}\n")
    write(root, {"client/dist/index.html": "built\n", "client/dist/source.sha256": "".join(lines)})


@contextlib.contextmanager
def checkout():
    """A checkout of WORKSPACE, with the citations' check beside it, committed, its page built; and the commit."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        write(root, WORKSPACE)
        (root / "docs/check_citations.py").write_bytes((HERE.parent / "docs" / "check_citations.py").read_bytes())
        git(root, "init", "-q")
        git(root, "add", "-A")
        git(root, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "base")
        stamp_page(root)
        yield root, git(root, "rev-parse", "HEAD").strip()


@contextlib.contextmanager
def tools(root: Path, failing=()):
    """Made-up cargo, rustfmt, node and npm first on the PATH: each appends what it was given to a log and prints a
    line; one named in `failing` prints a finding and fails. The log, as a list of argument lists, is yielded."""
    # In the target directory, which git ignores, so that the tools are no change of the checkout.
    bin_ = root / "target" / "tools"
    bin_.mkdir(parents=True, exist_ok=True)
    log = bin_ / "log"
    log.unlink(missing_ok=True)
    for name in ("cargo", "rustfmt", "node", "npm"):
        path = bin_ / name
        text = (
            f"#!{sys.executable}\nimport json, os, sys\n"
            f"open({str(log)!r}, 'a').write(json.dumps([{name!r}, os.path.basename(os.getcwd())] + sys.argv[1:]) + '\\n')\n"
            f"print('{name} ran')\n"
            f"if {name!r} in {list(failing)!r}:\n    print('{name}: a finding at x.rs:1')\n    sys.exit(1)\n"
        )
        # A tool written again is another tool to the record of what a page step last passed on.
        if not path.is_file() or path.read_text(encoding="utf-8") != text:
            path.write_text(text, encoding="utf-8")
            path.chmod(path.stat().st_mode | stat.S_IXUSR)
    before = os.environ["PATH"]
    os.environ["PATH"] = f"{bin_}{os.pathsep}{before}"
    runs = []
    try:
        yield runs
    finally:
        os.environ["PATH"] = before
        if log.exists():
            runs += [json.loads(line) for line in log.read_text().splitlines()]


def lint(root: Path, base):
    out = io.StringIO()
    code = fl.lint(root, base, out)
    return code, out.getvalue()


class Workspace(unittest.TestCase):
    def test_members_their_editions_and_the_crates_they_use_are_read_from_the_manifests(self):
        with checkout() as (root, _):
            members = fl.read_members(root)
        self.assertEqual(sorted(members), ["bin", "low", "page"])
        self.assertEqual([members[n].edition for n in ("bin", "low", "page")], ["2024", "2024", "2021"])
        self.assertEqual((members["bin"].uses, members["low"].uses), ({"low", "page"}, set()))
        self.assertEqual(members["bin"].directory, "crates/bin")
        self.assertEqual(fl.used_by({"bin"}, members), {"bin", "low", "page"})
        self.assertEqual(fl.member_of("crates/low/src/lib.rs", members).name, "low")
        self.assertIsNone(fl.member_of("crates/lowest/x.rs", members))


class Change(unittest.TestCase):
    def test_the_change_holds_changed_removed_added_and_untracked_files_and_not_ignored_ones(self):
        with checkout() as (root, base):
            write(root, {"crates/low/src/lib.rs": "pub fn low() { }\n", "new.rs": "", "target/x.rs": ""})
            (root / "docs/notes.md").unlink()
            write(root, {"added.md": ""})
            git(root, "add", "added.md")
            self.assertEqual(
                fl.changed_files(root, base, root / "target"), ["added.md", "crates/low/src/lib.rs", "docs/notes.md", "new.rs"]
            )
            git(root, "add", "-A")
            git(root, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "work")
            self.assertEqual(len(fl.changed_files(root, base, root / "target")), 4)
            self.assertEqual(fl.changed_files(root, "HEAD", root / "target"), [])

    def test_what_the_builds_write_in_a_target_directory_git_does_not_ignore_is_no_change(self):
        with checkout() as (root, base):
            write(root, {"built/debug/x.rs": "", "crates/low/src/lib.rs": "pub fn low() { }\n"})
            self.assertEqual(fl.changed_files(root, base, root / "built"), ["crates/low/src/lib.rs"])

    def test_a_base_that_is_no_commit_stops_the_tool(self):
        with checkout() as (root, _):
            with self.assertRaises(fl.Failure):
                fl.changed_files(root, "0" * 40, root / "target")


class Plans(unittest.TestCase):
    def test_format_checks_the_rust_files_of_crates_with_their_edition_and_everything_where_its_configuration_changed(self):
        with checkout() as (root, _):
            members = fl.read_members(root)
            step = fl.plan_format(["crates/low/src/lib.rs", "crates/low/src/gone.rs", "research/x.rs", "a.md"], root, members)
            self.assertEqual(step.argv, ["rustfmt", "--check", "--edition", "2024", "--", "crates/low/src/lib.rs"])
            step = fl.plan_format(["crates/low/src/lib.rs", "crates/page/src/lib.rs"], root, members)
            self.assertEqual([a[3] for a in step.argv], ["2021", "2024"])
            self.assertEqual(fl.plan_format(["rustfmt.toml"], root, members).argv, ["cargo", "fmt", "--all", "--check"])
            self.assertEqual(fl.plan_format(None, root, members).argv, ["cargo", "fmt", "--all", "--check"])
            self.assertTrue(fl.plan_format(["docs/notes.md"], root, members).skipped)

    def test_citations_read_the_changed_files_and_every_file_where_a_document_lost_a_paragraph(self):
        with checkout() as (root, base):
            check = fl.load_citations(root)

            def base_text(path):
                return git(root, "show", f"{base}:{path}")

            write(root, {"a.rs": "// (document `notes`, 3)\n", "b.rs": "// (document `notes`, 2)\n"})
            step = fl.plan_citations(["b.rs", "x.txt"], root, check, base_text)
            self.assertEqual((step.what, list(step.call())), ("1 file", []))
            step = fl.plan_citations(["a.rs"], root, check, base_text)
            self.assertEqual([f.split(":")[0] for f in step.call()], ["a.rs"])
            # A paragraph added changes no citation elsewhere; a paragraph lost may.
            write(root, {"docs/notes.md": "# Notes\n\n1. One.\n\n2. Two.\n\n3. Three.\n"})
            self.assertEqual(fl.plan_citations(["docs/notes.md"], root, check, base_text).what, "1 file")
            write(root, {"docs/notes.md": "# Notes\n\n1. One.\n"})
            step = fl.plan_citations(["docs/notes.md"], root, check, base_text)
            self.assertIn("lost paragraph 2", step.what)
            self.assertEqual([f.split(":")[0] for f in step.call()], ["a.rs", "b.rs"])
            (root / "docs/notes.md").unlink()
            self.assertIn("was removed", fl.plan_citations(["docs/notes.md"], root, check, base_text).what)
            self.assertTrue(fl.plan_citations(["x.txt"], root, check, base_text).skipped)

    def test_the_page_lint_reads_the_changed_files_of_the_page_and_every_file_where_its_configuration_changed(self):
        with checkout() as (root, _), tools(root):
            cache = root / "target/fast-lint"
            step = fl.plan_page_lint(["client/src/a.tsx", "client/src/gone.tsx", "docs/notes.md"], root, cache)
            self.assertEqual((step.cwd, step.argv[-2:]), ("client", ["--no-warn-ignored", "src/a.tsx"]))
            self.assertIn("--max-warnings", step.argv)
            self.assertEqual(fl.plan_page_lint(["client/eslint.config.js"], root, cache).argv[-1], ".")
            self.assertEqual(fl.plan_page_lint(None, root, cache).argv[-1], ".")
            self.assertTrue(fl.plan_page_lint(["crates/low/src/lib.rs"], root, cache).skipped)

    def test_the_page_types_are_checked_whole_where_any_file_of_the_page_changed(self):
        with checkout() as (root, _), tools(root):
            cache = root / "target/fast-lint"
            step = fl.plan_page_types(["client/index.html"], root, cache)
            self.assertEqual(step.argv[2:4], ["--noEmit", "--incremental"])
            self.assertTrue(fl.plan_page_types(["docs/notes.md"], root, cache).skipped)

    def test_a_missing_package_of_the_page_stops_the_tool(self):
        with checkout() as (root, _), tools(root):
            (root / "client/node_modules/eslint/bin/eslint.js").unlink()
            with self.assertRaises(fl.Failure):
                fl.plan_page_lint(["client/src/a.tsx"], root, root / "target")

    def test_clippy_checks_the_crates_that_hold_a_change_and_the_whole_workspace_where_a_shared_file_changed(self):
        with checkout() as (root, _):
            members = fl.read_members(root)
            step = fl.plan_clippy(["crates/low/src/lib.rs", "docs/notes.md"], root, members)
            self.assertEqual(step.argv[5:], ["-p", "low", "--", "-D", "warnings"])
            self.assertEqual(step.environ, {"CARGO_INCREMENTAL": "1"})
            self.assertIsNone(step.before)
            for shared in ("Cargo.lock", ".cargo/config.toml", "clippy.toml"):
                self.assertIn("--workspace", fl.plan_clippy([shared], root, members).argv)
            self.assertTrue(fl.plan_clippy(["client/src/a.tsx"], root, members).skipped)

    def test_the_page_is_built_before_clippy_only_for_a_crate_that_carries_it_and_only_where_its_build_is_stale(self):
        with checkout() as (root, _):
            members = fl.read_members(root)
            step = fl.plan_clippy(["crates/bin/src/main.rs"], root, members)
            self.assertTrue(step.before.skipped)
            write(root, {"client/src/a.tsx": "export const a = 2;\n"})
            self.assertEqual(fl.page_stamp_holds(root), "client/src/a.tsx is not as the page was built from it")
            step = fl.plan_clippy(["crates/bin/src/main.rs"], root, members)
            self.assertEqual(step.before.argv, ["npm", "run", "build"])
            self.assertIsNone(fl.plan_clippy(["crates/low/src/lib.rs"], root, members).before)
            (root / "client/dist/index.html").unlink()
            self.assertEqual(fl.page_stamp_holds(root), "client/dist has no index.html")

    def test_the_page_alone_is_built_for_named_crates_by_the_same_rule(self):
        with checkout() as (root, _):
            with tools(root) as runs:
                out = io.StringIO()
                self.assertEqual(fl.page_for(root, ["low"], out), 0)
                self.assertIn("none of low uses the crate page", out.getvalue())
                out = io.StringIO()
                self.assertEqual(fl.page_for(root, ["bin", "low"], out), 0)
                self.assertIn("built from the sources as they are", out.getvalue())
                write(root, {"client/src/a.tsx": "export const a = 2;\n"})
                out = io.StringIO()
                self.assertEqual(fl.page_for(root, ["bin"], out), 0)
                self.assertIn("Page build: the page, as client/src/a.tsx is not as the page was built from it", out.getvalue())
                with self.assertRaises(fl.Failure):
                    fl.page_for(root, ["nowhere"], io.StringIO())
            self.assertEqual(runs, [["npm", "client", "run", "build"]])


class Format(unittest.TestCase):
    def test_a_difference_rustfmt_says_twice_is_said_once(self):
        twice = "Diff in /w/a.rs:1:\n-a\n+b\nDiff in /w/m.rs:4:\n-c\n+d\nDiff in /w/m.rs:4:\n-c\n+d\n"
        self.assertEqual(fl.once_each(twice), "Diff in /w/a.rs:1:\n-a\n+b\nDiff in /w/m.rs:4:\n-c\n+d\n")
        self.assertEqual(fl.once_each("error: x\nerror: x\n"), "error: x\nerror: x\n")


class Running(unittest.TestCase):
    def test_every_step_runs_after_one_fails_and_the_report_holds_each_finding_and_the_time(self):
        with checkout() as (root, base), tools(root, failing=("rustfmt", "node")) as runs:
            write(root, {"crates/bin/src/main.rs": "fn main() { }\n", "client/src/a.tsx": "export const a = 2;\n"})
            write(root, {"crates/low/src/lib.rs": "// (document `notes`, 9)\npub fn low() {}\n"})
            code, out = lint(root, base)
        self.assertEqual(code, 1)
        self.assertEqual([r[0] for r in runs], ["rustfmt", "node", "node", "npm", "cargo"])
        self.assertEqual(runs[3][1:], ["client", "run", "build"])
        self.assertEqual(runs[4][2:8], ["clippy", "--locked", "--keep-going", "--all-targets", "-p", "bin"])
        self.assertIn("Format: 2 files: failed", out)
        self.assertIn("  rustfmt: a finding at x.rs:1", out)
        self.assertIn("crates/low/src/lib.rs:1: cites paragraph 9 of document `notes`", out)
        self.assertIn("Page build: the page, as client/src/a.tsx is not as the page was built from it: passed", out)
        self.assertIn("Clippy: bin, low: passed", out)
        table = out.split("Where the time went, in single-thread seconds:\n")[1].splitlines()
        names = [line.rsplit(None, 1)[0].strip() for line in table]
        self.assertEqual(names[1:-2], ["format", "citations", "page lint", "page types", "page build", "clippy"])
        seconds = [float(line.rsplit(None, 1)[1]) for line in table]
        self.assertAlmostEqual(sum(seconds[:-1]), seconds[-1], delta=0.01 * len(seconds))

    def test_a_step_with_nothing_to_check_says_why_and_runs_nothing(self):
        with checkout() as (root, base), tools(root) as runs:
            write(root, {"docs/notes.md": "# Notes\n\n1. One.\n\n2. Two, again.\n"})
            code, out = lint(root, base)
            # The tool writes nothing into the checkout that the next request would take for a change.
            self.assertEqual(fl.changed_files(root, base, root / "target"), ["docs/notes.md"])
        self.assertEqual((code, runs), (0, []))
        self.assertIn("The change since", out)
        for line in (
            "Format: not run: no Rust file of a crate changed.",
            "Citations: 1 file: passed",
            "Page lint: not run: no file of client/ changed.",
            "Page types: not run: no file of client/ changed.",
            "Clippy: not run: no file of a crate changed.",
        ):
            self.assertIn(line, out)

    def test_a_page_step_runs_again_only_where_the_page_changed_since_it_last_passed_or_failed(self):
        with checkout() as (root, base):
            write(root, {"client/src/a.tsx": "export const a = 2;\n"})
            with tools(root) as first:
                lint(root, base)
            with tools(root) as second:
                code, out = lint(root, base)
            self.assertEqual(([r[0] for r in first], second, code), (["node", "node"], [], 0))
            self.assertIn("Page types: not run: client/ is as it was when the step last passed.", out)
            write(root, {"client/src/a.tsx": "export const a = 3;\n"})
            with tools(root, failing=("node",)) as third:
                lint(root, base)
            with tools(root) as fourth:
                lint(root, base)
            self.assertEqual((len(third), len(fourth)), (2, 2))

    def test_without_a_base_every_step_checks_everything_and_says_so(self):
        with checkout() as (root, _), tools(root) as runs:
            code, out = lint(root, None)
        self.assertEqual(code, 0)
        self.assertTrue(out.startswith("No commit was given"))
        self.assertEqual(runs[0], ["cargo", root.name, "fmt", "--all", "--check"])
        self.assertIn("--workspace", runs[-1])


class Scripts(unittest.TestCase):
    def test_the_page_steps_run_the_tools_with_the_options_of_the_pages_scripts(self):
        scripts = json.loads((HERE.parent / "client/package.json").read_text(encoding="utf-8"))["scripts"]
        self.assertEqual({k: scripts[k] for k in fl.SCRIPTS}, fl.SCRIPTS)


if __name__ == "__main__":
    unittest.main()
