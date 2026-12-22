#!/usr/bin/env python3
"""Tests of `fast_lint.py`: the parts that need no Cargo, rustfmt, node or page, and of the action `rust-workspace-lint`,
which runs this script's helpers. Each case reads the script as a module and gives it a small workspace in a temporary
git checkout; where a step runs, the tools are made-up programs on the PATH that say what they were given and fail where
told. Run it with `python3 ci/fast_lint_test.py` from any directory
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
LINT_ACTION = HERE.parent / ".github" / "actions" / "rust-workspace-lint" / "lint.py"
workspace_spec = importlib.util.spec_from_file_location("workspace_lint", LINT_ACTION)
wl = importlib.util.module_from_spec(workspace_spec)
workspace_spec.loader.exec_module(wl)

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
    "client/src/a.test.ts": "import { a } from './a';\n",
    "client/build/make.ts": "export const made = 1;\n",
    "client/index.html": "<html></html>\n",
    "client/tsconfig.tests.json": '{"include": ["src/**/*.test.ts", "build", "vite.config.ts"]}\n',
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


def commit(root: Path, message: str) -> str:
    git(root, "add", "-A")
    git(root, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", message)
    return git(root, "rev-parse", "HEAD").strip()


def clippy_crates(runs) -> list:
    """The crates the made-up cargo was given to lint, from its log; `workspace` where it was given the whole."""
    for run in runs:
        if run[0] == "cargo" and "clippy" in run:
            return ["workspace"] if "--workspace" in run else [run[i + 1] for i, a in enumerate(run) if a == "-p"]
    return []


def lint(root: Path, base, results=None):
    out = io.StringIO()
    code = fl.lint(root, base, out, results)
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

    def test_the_page_types_build_the_sources_project_or_the_tests_project_by_the_files_that_changed(self):
        with checkout() as (root, _), tools(root):
            cache = root / "target/fast-lint"

            def built(change):
                step = fl.plan_page_types(change, root, cache)
                return None if step.skipped else Path(step.argv[-1]).name

            step = fl.plan_page_types(["client/src/a.tsx"], root, cache)
            self.assertEqual(step.argv[2:], ["-b", str(cache / fl.SOURCES_PROJECT)])
            self.assertEqual(step.reads, ["client/src/a.tsx"])
            self.assertEqual(built(["client/index.html", "docs/notes.md"]), fl.SOURCES_PROJECT)
            self.assertEqual(built(["client/src/a.test.ts"]), fl.TESTS_PROJECT)
            self.assertEqual(built(["client/build/make.ts", "client/src/a.tsx"]), fl.TESTS_PROJECT)
            self.assertEqual(built(["client/vite.config.ts"]), fl.TESTS_PROJECT)
            for whole in ("client/package-lock.json", "client/tsconfig.json", "client/tsconfig.sources.json"):
                self.assertEqual(built([whole]), fl.TESTS_PROJECT)
            self.assertEqual((built(None), built(["docs/notes.md"])), (fl.TESTS_PROJECT, None))
            (root / "client" / fl.TESTS_PROJECT).unlink()
            with self.assertRaises(fl.Failure):
                fl.plan_page_types(["client/src/a.tsx"], root, cache)

    def test_the_lints_projects_extend_the_repositorys_and_send_what_tsc_keeps_into_the_lints_directory(self):
        with checkout() as (root, _):
            cache = root / "target/fast-lint"
            made = fl.page_projects(root, cache)
            sources = json.loads(made[fl.SOURCES_PROJECT].read_text(encoding="utf-8"))
            tests = json.loads(made[fl.TESTS_PROJECT].read_text(encoding="utf-8"))
            for name, config in ((fl.SOURCES_PROJECT, sources), (fl.TESTS_PROJECT, tests)):
                options = dict(config["compilerOptions"])
                self.assertEqual((cache / config["extends"]).resolve(), (root / "client" / name).resolve())
                roots = [(cache / r).resolve() for r in options.pop("typeRoots")]
                self.assertEqual(roots, [(root / "client/node_modules" / r).resolve() for r in ("@types", ".")])
                for path in options.values():
                    self.assertTrue((cache / path).resolve().is_relative_to(cache.resolve()), path)
            self.assertEqual(set(sources["compilerOptions"]), {"typeRoots", "outDir", "tsBuildInfoFile"})
            self.assertEqual(set(tests["compilerOptions"]), {"typeRoots", "tsBuildInfoFile"})
            self.assertEqual(tests["references"], [{"path": f"./{fl.SOURCES_PROJECT}"}])
            records = sources["compilerOptions"]["tsBuildInfoFile"], tests["compilerOptions"]["tsBuildInfoFile"]
            self.assertNotEqual(*records)
            # Written again only where its text changed: tsc builds again a project whose configuration is newer.
            os.utime(made[fl.TESTS_PROJECT], (1, 1))
            fl.page_projects(root, cache)
            self.assertEqual(made[fl.TESTS_PROJECT].stat().st_mtime, 1)

    def test_an_entry_of_include_names_what_tsc_reads_for_it(self):
        def names(entry, path):
            return bool(fl.include_pattern(entry).match(path))

        self.assertTrue(names("src/**/*.test.ts", "src/a.test.ts") and names("src/**/*.test.ts", "src/x/y/a.test.ts"))
        self.assertFalse(names("src/**/*.test.ts", "src/a.ts") or names("src/**/*.test.ts", "srcs/a.test.ts"))
        self.assertTrue(names("build", "build/x/stamp.ts") and names("src/guard", "src/guard/rule.ts"))
        self.assertFalse(names("build", "build.ts") or names("build", "builder/x.ts"))
        self.assertTrue(names("vite.config.ts", "vite.config.ts"))
        self.assertFalse(names("vite.config.ts", "vite.config.tsx") or names("src/a?.ts", "src/a/b.ts"))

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
            self.assertNotIn("CARGO_INCREMENTAL", step.environ)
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
        steps = ["format", "citations", "page lint", "page types", "page build", "clippy"]
        self.assertEqual(names[1:-2], steps)
        seconds = [float(line.rsplit(None, 1)[1]) for line in table]
        self.assertAlmostEqual(sum(seconds[:-1]), seconds[-1], delta=0.01 * len(seconds))

    def test_the_seconds_of_each_step_are_written_to_the_results_directory_and_add_up_to_the_total_the_table_gives(self):
        with checkout() as (root, base), tools(root), tempfile.TemporaryDirectory() as tmp:
            changed = {"crates/low/src/lib.rs": "pub fn low_again() {}\n", "client/src/a.tsx": "export const a = 2;\n"}
            write(root, changed)
            results = Path(tmp) / "made" / "results"
            code, out = lint(root, base, results)
            rows = [line.split(",") for line in (results / "lint.seconds.csv").read_text().splitlines()]
            statuses = (results / "lint.status.csv").read_text()
        self.assertEqual(code, 0, out)
        self.assertEqual(rows[0], ["command", "step", "unit", "seconds"])
        table = out.split("Where the time went, in single-thread seconds:\n")[1].splitlines()
        # Each row of the table but the total is a row of the file, in its order; only the format's has a unit, which
        # says it checked the changed files alone.
        self.assertEqual([r[1] for r in rows[1:]], [line.rsplit(None, 1)[0].strip() for line in table[:-1]])
        self.assertTrue(all(r[0] == "lint" for r in rows[1:]), rows)
        self.assertEqual({r[1]: r[2] for r in rows[1:] if r[2]}, {"format": "changed"})
        self.assertAlmostEqual(sum(float(r[3]) for r in rows[1:]), float(table[-1].rsplit(None, 1)[1]), delta=0.01)
        # Each of those rows has its status beside, in the same order, and every step passed here.
        with_status = [line.split(",") for line in statuses.splitlines()]
        self.assertEqual(with_status[0], ["command", "step", "unit", "status"])
        self.assertEqual([(r[0], r[1], r[2]) for r in with_status[1:]], [(r[0], r[1], r[2]) for r in rows[1:]])
        self.assertEqual({r[3] for r in with_status[1:]}, {"ok"})

    def test_a_format_of_every_crate_is_timed_under_a_unit_of_its_own(self):
        with checkout() as (root, base), tools(root), tempfile.TemporaryDirectory() as tmp:
            write(root, {"rustfmt.toml": "max_width = 120\n"})
            results = Path(tmp) / "results"
            code, out = lint(root, base, results)
            rows = [line.split(",") for line in (results / "lint.seconds.csv").read_text().splitlines()]
            statuses = (results / "lint.status.csv").read_text().splitlines()
        self.assertEqual(code, 0, out)
        self.assertIn(["lint", "format", "whole"], [r[:3] for r in rows])
        self.assertIn("lint,format,whole,ok", statuses)

    def test_the_option_results_of_the_command_names_the_directory_the_seconds_file_is_written_to(self):
        with checkout() as (root, base), tools(root), tempfile.TemporaryDirectory() as tmp:
            write(root, {"docs/notes.md": "# Notes\n"})
            results = Path(tmp) / "lint-results"
            with contextlib.redirect_stdout(io.StringIO()):
                code = fl.main(["--root", str(root), "--base", base, "--results", str(results)])
            self.assertEqual(code, 0)
            lines = (results / "lint.seconds.csv").read_text().splitlines()
            self.assertEqual(lines[0], "command,step,unit,seconds")
            # Only the steps that ran have a row: with a note changed, the citations step, the finding and the report.
            self.assertEqual([line.split(",")[1] for line in lines[1:]],
                             ["finding the change and what it needs", "citations", "the tool's start and report"])
            self.assertEqual(sorted(results.iterdir()), [results / "lint.seconds.csv", results / "lint.status.csv"])

    def test_the_seconds_the_tool_took_beside_its_steps_are_no_negative_row_where_the_steps_took_more_than_the_whole(self):
        # The steps are timed one by one and the whole is timed once, so that the tool's own start and report, the whole
        # less the steps, can come out a thousandth of a second under nothing. The engine's reader refuses a file with a
        # number under nothing as a whole (`results::seconds`).
        clock = fl.Clock()
        clock.pieces = [("clippy", 1.2), ("format", 0.3)]
        for line in clock.csv(1.4997).splitlines()[1:]:
            self.assertGreaterEqual(float(line.rsplit(",", 1)[1]), 0.0, line)

    def test_a_step_that_exited_with_other_than_nothing_is_a_step_that_did_not_end_well_in_the_status_file(self):
        clock = fl.Clock()
        clock.pieces = [("finding the change and what it needs", 0.1)]
        for name, stopped in (("format", False), ("clippy", True), ("citations", False)):
            with clock.piece(name):
                if stopped:
                    clock.stopped()
        self.assertEqual(
            clock.status_csv().splitlines(),
            [
                "command,step,unit,status",
                "lint,finding the change and what it needs,,ok",
                "lint,format,,ok",
                "lint,clippy,,failed",
                "lint,citations,,ok",
                "lint,the tool's start and report,,ok",
            ],
        )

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


class ClippySincePassed(unittest.TestCase):
    """Each request of a work in one directory: its commit, and the crates clippy is given."""

    def request(self, root, base, failing=()):
        with tools(root, failing=failing) as runs:
            lint(root, base)
        return clippy_crates(runs)

    def test_a_crate_changed_since_its_lint_passed_is_linted_and_one_not_changed_since_is_not(self):
        with checkout() as (root, base):
            write(root, {"crates/low/src/lib.rs": "pub fn low() { }\n"})
            commit(root, "low")
            self.assertEqual(self.request(root, base), ["low"])
            write(root, {"crates/bin/src/main.rs": "fn main() { }\n"})
            commit(root, "bin")
            self.assertEqual(self.request(root, base), ["bin"])
            self.assertEqual(self.request(root, base), [])
            write(root, {"crates/low/src/lib.rs": "pub fn low() {}\n"})
            commit(root, "low again")
            self.assertEqual(self.request(root, base), ["low"])
            # A crate whose files differ from the commit the checkout stands at keeps the record it had: the commit's
            # own files were not what passed.
            write(root, {"crates/bin/src/main.rs": "fn main() {  }\n"})
            commit(root, "bin, not linted")
            write(root, {"crates/bin/src/main.rs": "fn main() {}\n"})
            self.assertEqual(self.request(root, base), ["bin"])
            git(root, "checkout", "-q", "--", "crates/bin/src/main.rs")
            self.assertEqual(self.request(root, base), ["bin"])

    def test_a_failed_lint_leaves_the_records_as_they_were_so_that_the_next_request_lints_the_crate_again(self):
        with checkout() as (root, base):
            write(root, {"crates/low/src/lib.rs": "pub fn low() { }\n"})
            commit(root, "low")
            self.assertEqual(self.request(root, base, failing=("cargo",)), ["low"])
            self.assertEqual(self.request(root, base), ["low"])
            write(root, {"crates/low/src/lib.rs": "pub fn low() {}\n", "crates/bin/src/main.rs": "fn main() { }\n"})
            commit(root, "low and bin")
            self.assertEqual(self.request(root, base, failing=("cargo",)), ["bin", "low"])
            self.assertEqual(self.request(root, base), ["bin", "low"])

    def test_a_record_whose_commit_is_no_longer_in_the_history_falls_back_to_the_base(self):
        with checkout() as (root, base):
            write(root, {"crates/low/src/lib.rs": "pub fn low() { }\n"})
            commit(root, "low")
            self.assertEqual(self.request(root, base), ["low"])
            # The work moved: the same change, made again on the base, as a rebase makes it.
            git(root, "reset", "-q", "--hard", base)
            write(root, {"crates/low/src/lib.rs": "pub fn low() { }\n", "docs/notes.md": "# Notes\n\n1. One.\n"})
            commit(root, "low, moved")
            self.assertEqual(self.request(root, base), ["low"])

    def test_a_record_of_another_base_is_not_read(self):
        with checkout() as (root, base):
            # Main moves on with a change of no crate, while the work changes `low` and lints it against the old main.
            write(root, {"docs/notes.md": "# Notes\n\n1. One.\n\n2. Two.\n\n3. Three.\n"})
            main = commit(root, "main")
            git(root, "checkout", "-q", "--detach", base)
            write(root, {"crates/low/src/lib.rs": "pub fn low() { }\n"})
            commit(root, "low")
            self.assertEqual(self.request(root, base), ["low"])
            # Caught up with main: `low` is measured from the new base, whose lint it has not passed.
            git(root, "-c", "user.name=t", "-c", "user.email=t@t", "merge", "-q", "--no-edit", main)
            self.assertEqual(self.request(root, main), ["low"])
            self.assertEqual(self.request(root, main), [])

    def test_a_directory_with_no_record_lints_every_crate_changed_since_the_base(self):
        with checkout() as (root, base):
            write(root, {"crates/low/src/lib.rs": "pub fn low() { }\n", "crates/bin/src/main.rs": "fn main() { }\n"})
            commit(root, "low and bin")
            self.assertEqual(self.request(root, base), ["bin", "low"])
            write(root, {"Cargo.lock": "# changed\n"})
            commit(root, "lock")
            self.assertEqual(self.request(root, base), ["workspace"])
            self.assertEqual(self.request(root, base), [])


class Scripts(unittest.TestCase):
    def test_the_page_steps_run_the_tools_with_the_options_of_the_pages_scripts(self):
        scripts = json.loads((HERE.parent / "client/package.json").read_text(encoding="utf-8"))["scripts"]
        self.assertEqual({k: scripts[k] for k in fl.SCRIPTS}, fl.SCRIPTS)

    def test_every_file_the_pages_tsconfig_holds_is_in_one_of_its_two_type_check_projects_and_not_in_both(self):
        client = HERE.parent / fl.PAGE

        def project(name):
            config = json.loads((client / name).read_text(encoding="utf-8"))
            include = [fl.include_pattern(entry) for entry in config["include"]]
            exclude = [fl.include_pattern(entry) for entry in config.get("exclude", [])]
            return lambda p: any(i.match(p) for i in include) and not any(e.match(p) for e in exclude)

        whole, sources, tests = project("tsconfig.json"), project(fl.SOURCES_PROJECT), project(fl.TESTS_PROJECT)
        files = [p.relative_to(client).as_posix() for p in client.rglob("*.ts*") if "node_modules" not in p.parts]
        files = [p for p in files if p.endswith((".ts", ".tsx")) and whole(p)]
        self.assertGreater(len(files), 100)
        self.assertEqual([p for p in files if sources(p) == tests(p)], [])
        # The tests' project is told apart by its `include` alone, as the lint reads it.
        self.assertEqual(json.loads((client / fl.TESTS_PROJECT).read_text(encoding="utf-8")).get("exclude"), None)

    def test_the_pages_projects_refer_one_to_the_other_and_write_only_where_git_ignores_and_no_work_links(self):
        client = HERE.parent / fl.PAGE
        sources = json.loads((client / fl.SOURCES_PROJECT).read_text(encoding="utf-8"))["compilerOptions"]
        tests = json.loads((client / fl.TESTS_PROJECT).read_text(encoding="utf-8"))
        self.assertEqual(tests["references"], [{"path": f"./{fl.SOURCES_PROJECT}"}])
        self.assertEqual((sources["composite"], sources["emitDeclarationOnly"], sources["noEmit"]), (True, True, False))
        kept = (sources["outDir"] + "/a.d.ts", sources["tsBuildInfoFile"], tests["compilerOptions"]["tsBuildInfoFile"])
        for path in kept:
            self.assertNotIn("node_modules", Path(path).parts)
            ignored = subprocess.run(["git", "-C", str(client), "check-ignore", "-q", "--no-index", path])
            self.assertEqual(ignored.returncode, 0, f"{path} is not ignored by git")


class WorkspaceLint(unittest.TestCase):
    """The action `rust-workspace-lint`: the seconds of its steps and the status file beside them. Its `cargo` is a
    made-up program that fails where its arguments name a step, and the page build is the made-up one of a checkout
    whose `ci/fast_lint.py` has the real tool's clock and failure."""

    def written(self, cargo_fails_on=None, page_build_fails=False):
        """The exit code of the action, and the rows of its seconds file and its status file."""
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            root, bin_, results = tmp / "root", tmp / "bin", tmp / "results"
            (root / "ci").mkdir(parents=True)
            bin_.mkdir()
            (root / "ci" / "fast_lint.py").write_text(
                f"import runpy\nglobals().update(runpy.run_path({str(HERE / 'fast_lint.py')!r}))\n"
                "def page_for(root, crates, out):\n"
                f"    if {page_build_fails!r}:\n        raise Failure('the page cannot be built')\n    return 0\n",
                encoding="utf-8",
            )
            cargo = bin_ / "cargo"
            cargo.write_text(
                f"#!{sys.executable}\nimport sys\nsys.exit(1 if {cargo_fails_on!r} in sys.argv else 0)\n",
                encoding="utf-8",
            )
            cargo.chmod(cargo.stat().st_mode | stat.S_IXUSR)
            before = os.environ["PATH"]
            os.environ["PATH"] = f"{bin_}{os.pathsep}{before}"
            try:
                with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                    code = wl.lint(root, results)
            finally:
                os.environ["PATH"] = before
            rows = lambda name: [line.split(",") for line in (results / name).read_text().splitlines()]
            return code, rows("rust-workspace-lint.seconds.csv"), rows("rust-workspace-lint.status.csv")

    def test_every_step_that_ran_has_a_status_row_beside_its_seconds_row_and_all_ended_well_where_the_lint_passed(self):
        code, seconds, statuses = self.written()
        self.assertEqual(code, 0)
        self.assertEqual(seconds[0], ["command", "step", "unit", "seconds"])
        self.assertEqual([r[1] for r in seconds[1:]], ["format", "page build", "clippy"])
        self.assertEqual(statuses[0], ["command", "step", "unit", "status"])
        self.assertEqual(
            statuses[1:],
            [["rust-workspace-lint", step, "", "ok"] for step in ("format", "page build", "clippy")],
        )

    def test_a_step_that_exited_with_other_than_nothing_is_failed_and_the_steps_before_it_are_not(self):
        code, seconds, statuses = self.written(cargo_fails_on="clippy")
        self.assertEqual(code, 1)
        self.assertEqual([r[1] for r in statuses[1:]], [r[1] for r in seconds[1:]])
        self.assertEqual({r[1]: r[3] for r in statuses[1:]}, {"format": "ok", "page build": "ok", "clippy": "failed"})

    def test_the_steps_after_a_failed_one_did_not_run_and_have_no_row(self):
        code, seconds, statuses = self.written(cargo_fails_on="fmt")
        self.assertEqual(code, 1)
        self.assertEqual([r[1] for r in seconds[1:]], ["format"])
        self.assertEqual(statuses[1:], [["rust-workspace-lint", "format", "", "failed"]])

    def test_a_page_build_the_tool_could_not_run_did_not_end_well_either(self):
        code, seconds, statuses = self.written(page_build_fails=True)
        self.assertEqual(code, 2)
        self.assertEqual({r[1]: r[3] for r in statuses[1:]}, {"format": "ok", "page build": "failed"})
        self.assertEqual([r[1] for r in seconds[1:]], ["format", "page build"])


if __name__ == "__main__":
    unittest.main()
