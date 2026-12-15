#!/usr/bin/env python3
"""Tests of `nightly_groups.py`. Each test builds a small repository in a temporary directory, runs the script on it as the
full workflow runs it (its `main` with the arguments of its command line), and checks what it prints and how it ends. Run it with `python3 .config/nightly_groups_test.py`
from any directory (it needs a python with `tomllib`, from 3.11).
"""

import contextlib
import importlib.util
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

# The script, read as a module so that each case runs it in this process: a case is then a few milliseconds.
_spec = importlib.util.spec_from_file_location("nightly_groups", Path(__file__).resolve().parent / "nightly_groups.py")
script = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(script)

GROUPS = """
[group.situations]
why = "A search of the flow takes a minute."
paths = ["flow/", "crates/context/", "Cargo.lock"]
rust = ["binary_id(=a::b) & test(=slow)", "test(=other)"]

[group.console]
why = "Browser tests."
paths = ["client/"]
page = ["src/console/a.browser.test.tsx", "src/console/b.browser.test.tsx"]

[group.later]
why = "Runs only at night."
paths = []
rust = ["test(=night)"]
"""

# What the groups name, which the repository of a test holds.
FILES = [
    "flow/engineer/a.toml",
    "crates/context/src/lib.rs",
    "Cargo.lock",
    "client/src/console/a.browser.test.tsx",
    "client/src/console/b.browser.test.tsx",
]


def repository(root: Path, groups: str = GROUPS, files=FILES) -> Path:
    (root / ".config").mkdir(parents=True, exist_ok=True)
    (root / ".config/nightly.toml").write_text(groups, encoding="utf-8")
    for name in files:
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text("", encoding="utf-8")
    return root


def run(root: Path, *args: str):
    """The script's exit code, what it printed and what it said."""
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = script.main(["--root", str(root), *args])
    return code, out.getvalue(), err.getvalue()


def compare(root: Path, *names: str, previous=None) -> Path:
    files = [{"filename": n} for n in names]
    if previous:
        files.append({"filename": previous[0], "previous_filename": previous[1], "status": "renamed"})
    path = root / "compare.json"
    path.write_text(json.dumps({"files": files}), encoding="utf-8")
    return path


def skipped(out: str):
    """The two values `skip` printed: the filterset and the page files left out."""
    lines = dict(line.split("=", 1) for line in out.splitlines())
    assert list(lines) == ["rust_skip", "page_skip"], out
    return lines["rust_skip"], json.loads(lines["page_skip"]) if lines["page_skip"] else []


SITUATIONS = "(binary_id(=a::b) & test(=slow)) | (test(=other))"
LATER = "(test(=night))"
CONSOLE = ["src/console/a.browser.test.tsx", "src/console/b.browser.test.tsx"]


class Skip(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = repository(Path(self.tmp.name))

    def tearDown(self):
        self.tmp.cleanup()

    def skip(self, *names, **kwargs):
        code, out, err = run(self.root, "skip", "--compare", str(compare(self.root, *names, **kwargs)))
        self.assertEqual((code, err), (0, ""))
        return skipped(out)

    def test_a_change_that_touches_no_group_leaves_every_group_out(self):
        rust, page = self.skip("docs/testing.md")
        self.assertEqual(rust, f"not ({SITUATIONS} | {LATER})")
        self.assertEqual(page, CONSOLE)

    def test_a_group_a_file_of_its_directory_touches_is_kept(self):
        rust, page = self.skip("flow/engineer/b.toml")
        self.assertEqual(rust, f"not ({LATER})")
        self.assertEqual(page, CONSOLE)

    def test_a_group_whose_path_is_a_file_is_kept_by_that_file_only(self):
        self.assertEqual(self.skip("Cargo.lock")[0], f"not ({LATER})")
        self.assertEqual(self.skip("Cargo.lock.bak", "crates/context-two/a.rs")[0], f"not ({SITUATIONS} | {LATER})")

    def test_a_group_whose_directory_is_named_like_another_path_is_not_touched_by_that_path(self):
        self.assertEqual(self.skip("clients/a.ts")[1], CONSOLE)

    def test_the_page_group_is_kept_by_a_file_of_the_page_and_its_files_are_not_left_out(self):
        rust, page = self.skip("client/src/other.tsx")
        self.assertEqual((rust, page), (f"not ({SITUATIONS} | {LATER})", []))

    def test_a_file_renamed_out_of_a_directory_touches_it_by_its_old_name(self):
        rust, _ = self.skip("docs/a.md", previous=("docs/b.md", "flow/engineer/a.toml"))
        self.assertEqual(rust, f"not ({LATER})")

    def test_a_group_with_no_path_is_left_out_of_every_change_that_touches_no_governing_path(self):
        self.assertIn(LATER, self.skip("flow/a.toml", "client/a.ts", "Cargo.lock")[0])

    def test_a_change_to_the_group_file_or_a_workflow_touches_every_group(self):
        for name in [".config/nightly.toml", ".config/nightly_groups.py", ".github/workflows/ci.yml"]:
            self.assertEqual(self.skip("docs/a.md", name), ("", []), name)

    def test_where_every_group_is_touched_nothing_is_left_out(self):
        self.assertEqual(self.skip("flow/a.toml", "client/a.ts", ".config/nightly.toml"), ("", []))

    def test_the_nightly_run_leaves_nothing_out(self):
        code, out, err = run(self.root, "skip", "--all")
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(skipped(out), ("", []))

    def test_where_github_s_answer_cannot_tell_what_changed_every_group_is_touched(self):
        for answer in [None, "not json", '{"message":"Not Found"}', '{"files":null}', '{"files":[]}', '{"files":[{}]}']:
            path = self.root / "compare.json"
            path.unlink(missing_ok=True)
            if answer is not None:
                path.write_text(answer, encoding="utf-8")
            code, out, err = run(self.root, "skip", "--compare", str(path))
            self.assertEqual((code, err, skipped(out)), (0, "", ("", [])), answer)

    def test_a_listing_that_stops_at_the_most_github_lists_touches_every_group(self):
        for count, left_out in [(299, True), (300, False)]:
            names = [f"docs/a{n}.md" for n in range(count)]
            code, out, _ = run(self.root, "skip", "--compare", str(compare(self.root, *names)))
            self.assertEqual((code, skipped(out)[0] != ""), (0, left_out), count)

    def test_a_group_file_that_cannot_be_read_is_an_error_and_not_no_group(self):
        (self.root / ".config/nightly.toml").unlink()
        code, out, err = run(self.root, "skip", "--compare", str(compare(self.root, "docs/a.md")))
        self.assertEqual((code, out), (1, ""))
        self.assertIn("nightly.toml cannot be read", err)


class Selectors(unittest.TestCase):
    def test_each_filterset_of_the_file_is_one_line_in_the_file_s_order(self):
        with tempfile.TemporaryDirectory() as tmp:
            code, out, err = run(repository(Path(tmp)), "selectors")
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out.splitlines(), ["binary_id(=a::b) & test(=slow)", "test(=other)", "test(=night)"]
        )


class Listed(unittest.TestCase):
    """The tests of the groups, as the workflow tells them to the check before a merge."""

    def test_each_page_file_of_the_file_is_one_line_in_the_file_s_order(self):
        with tempfile.TemporaryDirectory() as tmp:
            code, out, err = run(repository(Path(tmp)), "page-files")
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out.splitlines(), CONSOLE)

    def matched(self, answer: str):
        """What `matched` says of this answer of `cargo nextest list --message-format json`, as (exit code, lines, what
        it said)."""
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(sys, "stdin", io.StringIO(answer)):
            code, out, err = run(repository(Path(tmp)), "matched")
        return code, out.splitlines(), err

    def test_the_tests_a_filterset_matches_are_each_a_binary_s_id_and_a_name_after_a_tab(self):
        def case(status):
            return {"ignored": False, "filter-match": {"status": status}}

        listing = {
            "rust-suites": {
                "a::b": {"binary-id": "a::b", "testcases": {"slow": case("matches"), "quick": case("mismatch")}},
                "carry": {"binary-id": "carry", "testcases": {"tests::a_row": case("matches")}},
                "none": {"binary-id": "none", "testcases": {"x": case("mismatch")}},
            }
        }
        self.assertEqual(self.matched(json.dumps(listing)), (0, ["a::b\tslow", "carry\ttests::a_row"], ""))

    def test_an_answer_that_is_no_listing_is_an_error_and_not_no_test(self):
        for answer in ["", "not json", "[]", '{"rust-suites":[]}', '{"rust-suites":{"a":{"binary-id":"a"}}}']:
            code, out, err = self.matched(answer)
            self.assertEqual((code, out), (1, []), answer)
            self.assertIn("is not the JSON listing it is read as", err, answer)


REQUESTS = """
[group.sources]
why = "Guards that read every source."
paths = ["crates/"]
rust = ["binary_id(=r) & test(=silent::tests::defaults)", "binary_id(=r) & test(=names::tests::numbers)"]
requests = { rust = ["silent::tests::defaults"] }

[group.page-sources]
why = "The page's guards."
paths = ["client/"]
page = ["src/guard/page-sources.test.ts"]
requests = { page = ["the page > takes no default"] }

[group.other]
why = "Another group."
paths = ["crates/"]
rust = ["test(=silent::tests::defaults)", "test(=other::slow)"]
requests = { rust = ["silent::tests::defaults", "other::slow"] }
"""

REQUEST_FILES = ["crates/a.rs", "client/src/guard/page-sources.test.ts"]


class Requests(unittest.TestCase):
    """The tests a group lists to run beside a fast request."""

    def requested(self, kind: str, groups: str = REQUESTS):
        with tempfile.TemporaryDirectory() as tmp:
            return run(repository(Path(tmp), groups, REQUEST_FILES), "requests", kind)

    def test_the_names_of_a_kind_are_each_a_line_once_in_the_file_s_order(self):
        self.assertEqual(self.requested("rust"), (0, "silent::tests::defaults\nother::slow\n", ""))
        self.assertEqual(self.requested("page"), (0, "the page > takes no default\n", ""))

    def test_a_file_that_lists_none_of_a_kind_prints_nothing_for_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(run(repository(Path(tmp)), "requests", "rust"), (0, "", ""))

    def test_a_kind_that_is_none_is_refused_by_the_command_line(self):
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            self.requested("python")

    def test_the_key_is_checked_for_its_form_and_for_naming_a_test_its_group_holds(self):
        base = 'why = "a"\npaths = []\nrust = ["binary_id(=r) & test(=a::b)"]\npage = ["src/a.test.ts"]\n'
        cases = {
            "a key that is no table": ('requests = "a::b"\n', "`requests` is no table"),
            "a kind that is none": ('requests = { python = ["a"] }\n', "`requests` has no key python"),
            "a list that is none": ('requests = { rust = "a::b" }\n', "`requests.rust` is no list"),
            "an empty name": ('requests = { rust = [""] }\n', "`requests.rust` is no list"),
            "a name twice": ('requests = { rust = ["a::b", "a::b"] }\n', "`requests.rust` names a test twice"),
            "a Rust test the group does not hold": ('requests = { rust = ["a::c"] }\n', "the test a::c of `requests.rust`"),
            "a Rust test held only by a part of a name": ('requests = { rust = ["a"] }\n', "the test a of `requests.rust`"),
        }
        for case, (key, said) in cases.items():
            groups = f"[group.g]\n{base}{key}"
            with tempfile.TemporaryDirectory() as tmp:
                code, out, err = run(repository(Path(tmp), groups, ["src/a.test.ts"]), "check")
            self.assertEqual((code, out), (1, ""), case)
            self.assertIn(said, err, case)
        with tempfile.TemporaryDirectory() as tmp:
            groups = '[group.g]\nwhy = "a"\npaths = []\nrust = ["test(=a)"]\nrequests = { page = ["a > b"] }\n'
            code, _, err = run(repository(Path(tmp), groups, []), "check")
        self.assertEqual(code, 1)
        self.assertIn("`requests.page` names a test, and the group has no page file", err)

    def test_a_key_that_holds_what_its_group_holds_passes_the_check(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(run(repository(Path(tmp), REQUESTS, REQUEST_FILES), "check")[::2], (0, ""))


def tool(name: str):
    """A script of `ci/`, read as a module."""
    path = Path(__file__).resolve().parent.parent / "ci" / f"{name}.py"
    found = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(found)
    found.loader.exec_module(module)
    return module


class Repository(unittest.TestCase):
    """The repository's own file: each test it lists to run beside a request is a test the tools find in the sources,
    which they stop on where it is not (a test renamed would then stop every request)."""

    root = Path(__file__).resolve().parent.parent

    def test_each_rust_test_the_groups_list_is_a_test_of_the_workspace(self):
        listed = script.requested(script.load(self.root), "rust")
        self.assertTrue(listed, "the file lists no Rust test to run beside a request")
        rust = tool("fast_rust_tests")
        request = rust.Request(listed, rust.workspace_programs(self.root), rust.Reader())
        self.assertEqual((request.unheld, request.not_rust), ([], []))
        self.assertEqual(sorted(request.held), sorted(listed))

    def test_each_page_test_the_groups_list_is_a_test_of_a_page_file_of_its_group(self):
        page = tool("fast_page_tests")
        for name, group in script.load(self.root).items():
            listed = script.requests(name, group)["page"]
            tests = []
            for file in group.get("page", []):
                text = (self.root / "client" / file).read_text(encoding="utf-8")
                tests += page.tests_of(text, file)
            request = page.Request(listed, tests)
            self.assertEqual(request.unheld, [], name)
        self.assertTrue(script.requested(script.load(self.root), "page"), "the file lists no page test to run")


class Check(unittest.TestCase):
    def fault(self, groups: str, files=FILES):
        """What `check` says of a repository with these groups, as (exit code, what it said)."""
        with tempfile.TemporaryDirectory() as tmp:
            code, out, err = run(repository(Path(tmp), groups, files), "check")
        self.assertEqual(out, "")
        return code, err

    def test_a_file_whose_groups_are_right_and_name_what_exists_passes(self):
        self.assertEqual(self.fault(GROUPS), (0, ""))

    def test_each_wrong_form_is_refused_naming_the_group_and_the_fault(self):
        base = 'why = "a"\npaths = []\nrust = ["test(=a)"]\n'
        cases = {
            "no why": ('[group.g]\npaths = []\nrust = ["test(=a)"]\n', "group g: `why` is missing or empty"),
            "an empty why": ('[group.g]\nwhy = "  "\npaths = []\nrust = ["a"]\n', "`why` is missing or empty"),
            "no paths": ('[group.g]\nwhy = "a"\nrust = ["a"]\n', "`paths` is missing"),
            "paths that are no list": ('[group.g]\nwhy = "a"\npaths = "flow/"\nrust = ["a"]\n', "`paths` is no list"),
            "no test": ('[group.g]\nwhy = "a"\npaths = []\n', "it holds no test"),
            "an empty list of tests": ('[group.g]\nwhy = "a"\npaths = []\nrust = []\npage = []\n', "it holds no test"),
            "a rust that is no list": ('[group.g]\nwhy = "a"\npaths = []\nrust = "test(=a)"\n', "`rust` is no list"),
            "an empty filterset": ('[group.g]\nwhy = "a"\npaths = []\nrust = [""]\n', "`rust` is no list"),
            "a filterset with a line break": ('[group.g]\nwhy = "a"\npaths = []\nrust = ["a\\nb"]\n', "has a line break"),
            "a key that is none of the group's": (f"[group.g]\n{base}pages = []\n", "no key pages"),
            "a page file out of client": ('[group.g]\nwhy = "a"\npaths = []\npage = ["../a.ts"]\n', "not a path from `client/`"),
            "a table that is no group": (f"[group.g]\n{base}\n[other]\nx = 1\n", "only a table `group` is read"),
            "no group": ("", "no group is named"),
            "a file that is no TOML": ("[group", "cannot be read"),
        }
        for case, (groups, said) in cases.items():
            code, err = self.fault(groups)
            self.assertEqual(code, 1, case)
            self.assertIn(said, err, case)

    def test_a_path_or_a_page_file_that_is_not_in_the_repository_is_refused(self):
        code, err = self.fault(GROUPS, files=[f for f in FILES if f != "Cargo.lock"])
        self.assertEqual(code, 1)
        self.assertIn("group situations: the file Cargo.lock of `paths` is not in the repository", err)
        code, err = self.fault(GROUPS, files=[f for f in FILES if not f.startswith("flow/")])
        self.assertIn("the directory flow/ of `paths` is not in the repository", err)
        code, err = self.fault(GROUPS, files=[f for f in FILES if "b.browser" not in f])
        self.assertIn("the page file src/console/b.browser.test.tsx is not in client/", err)

    def test_a_directory_named_as_a_file_and_a_file_named_as_a_directory_are_refused(self):
        groups = '[group.g]\nwhy = "a"\npaths = ["flow"]\nrust = ["a"]\n'
        code, err = self.fault(groups)
        self.assertEqual(code, 1)
        self.assertIn("the file flow of `paths`", err)
        groups = '[group.g]\nwhy = "a"\npaths = ["Cargo.lock/"]\nrust = ["a"]\n'
        self.assertIn("the directory Cargo.lock/ of `paths`", self.fault(groups)[1])


if __name__ == "__main__":
    unittest.main()
