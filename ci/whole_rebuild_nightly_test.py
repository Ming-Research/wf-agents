#!/usr/bin/env python3
"""Tests of `whole_rebuild_nightly.py`. Each case runs the program's steps on a temporary git repository whose commits
each hold a stand-in for `ci/whole_rebuild.py` (what it does at a commit is the commit's file `behaviour`), with a
stand-in for `npm` on the path and a stand-in for the host's API, so that no Cargo, node or network is used. Run it with
`python3 ci/whole_rebuild_nightly_test.py` from any directory.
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
import xml.etree.ElementTree as ET
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "whole_rebuild_nightly.py"
spec = importlib.util.spec_from_file_location("whole_rebuild_nightly", SCRIPT)
wn = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wn)

# What the stand-in for `ci/whole_rebuild.py` is. It logs each start (its own path, the commit its checkout is at, its
# arguments and the build directory it was given) to the file `$STUB_LOG`, and does what the commit's file `behaviour`
# says: `ok SECONDS`, `fail` (ends with 2), `third` (a crate from outside the workspace was compiled), `nojson` (ends
# with 0 and writes nothing) or `hang` (runs until it is asked to stop).
TOOL = r'''
import json, os, subprocess, sys, time
from pathlib import Path

args = sys.argv[1:]
root = Path(args[args.index("--manifest-path") + 1]).parent
sha = subprocess.run(["git", "rev-parse", "HEAD"], cwd=root, capture_output=True, text=True).stdout.strip()
page = root / "client" / "dist" / "index.html"
with open(os.environ["STUB_LOG"], "a") as log:
    log.write(json.dumps({
        "tool": __file__, "sha": sha, "args": args, "target": os.environ.get("CARGO_TARGET_DIR"),
        "page": page.read_text().strip() if page.exists() else None,
    }) + "\n")
if "--prepare" in args:
    sys.exit(2 if (root / "prepare-fails").exists() else 0)
words = (root / "behaviour").read_text().split()
if words[0] == "hang":
    time.sleep(60)
if words[0] == "fail":
    print("a build failed\nthe last line")
    sys.exit(2)
if words[0] == "nojson":
    sys.exit(0)
total = float(words[1]) if words[0] == "ok" else 1.0
print(f"Bringing the build up to date with the tool's wrappers compiled 3 crates and test programs (1.0 s of wall-clock time).")
unit = lambda package, crate, kind, compile, links, link: {
    "package": package, "crate": crate, "kind": kind, "compile": compile, "links": links, "link_seconds": link}
result = {"crates": [{
    "rows": {"total": {"seconds": total}, "cargo": {"seconds": 0.25}},
    "third_party": ["serde"] if words[0] == "third" else [],
    "units": [unit("carry", "carry", "test", 1.0, 1, 0.5), unit("carry", "carry", "library", 0.75, 0, 0.0),
              unit("a,b", "all", "test", 0.5, 1, -0.00001)],
}]}
Path(args[args.index("--json") + 1]).write_text(json.dumps(result))
sys.exit(1 if words[0] == "third" else 0)
'''

# Stands in for `npm`: `npm run build` makes `dist/index.html` in the directory it runs in, holding the text of the commit's
# `client/src.txt` so that the page of each commit can be told from another, and every call is logged.
NPM = """#!/bin/sh
echo "$PWD $*" >> "$STUB_LOG.npm"
if [ "$1" = run ]; then mkdir -p dist && cat src.txt > dist/index.html; fi
"""


def git(repo, *args):
    done = subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], cwd=repo, capture_output=True, text=True
    )
    assert done.returncode == 0, done.stderr
    return done.stdout.strip()


class Fixture(unittest.TestCase):
    """A repository whose commits are made by `commit`, a scratch directory, an output directory and the stand-ins."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        self.repo, self.scratch, self.out, self.home = (self.root / n for n in ("repo", "scratch", "out", "home"))
        for path in (self.repo, self.home / "page-builds", self.root / "bin"):
            path.mkdir(parents=True)
        git(self.repo, "init", "-q", "-b", "main")
        (self.root / "tool.py").write_text(TOOL)
        (self.root / "bin" / "npm").write_text(NPM)
        (self.root / "bin" / "npm").chmod(0o755)
        self.log = self.root / "log"
        self.saved = (dict(os.environ), wn.TOOL, wn.COMMIT_MINUTES, wn.FIRST_NIGHT, wn.MOST, wn.STOP_SECONDS)
        os.environ.update(STUB_LOG=str(self.log), PATH=f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}")
        os.environ.pop("GITHUB_SHA", None)
        os.environ.pop("GITHUB_OUTPUT", None)
        wn.TOOL = self.root / "tool.py"
        self.shas = []

    def tearDown(self):
        os.environ.clear()
        os.environ.update(self.saved[0])
        wn.TOOL, wn.COMMIT_MINUTES, wn.FIRST_NIGHT, wn.MOST, wn.STOP_SECONDS = self.saved[1:]
        self.dir.cleanup()

    def commit(self, behaviour="ok 10", client="page", tool=True, prepare_fails=False):
        """A commit on main: its stand-in tool and its behaviour, and the text of its `client/` (a page is built for each
        different one)."""
        (self.repo / "client").mkdir(exist_ok=True)
        (self.repo / "client" / "src.txt").write_text(client)
        (self.repo / "behaviour").write_text(behaviour)
        (self.repo / "Cargo.toml").write_text("")
        (self.repo / "ci").mkdir(exist_ok=True)
        stand_in = self.repo / "ci" / "whole_rebuild.py"
        stand_in.unlink(missing_ok=True)
        if tool:
            stand_in.write_text(TOOL)
        flag = self.repo / "prepare-fails"
        flag.unlink(missing_ok=True)
        if prepare_fails:
            flag.write_text("")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", f"commit {len(self.shas)}")
        self.shas.append(git(self.repo, "rev-parse", "HEAD"))
        return self.shas[-1]

    def options(self, step, **more):
        words = ["--out", str(self.out)]
        if step != "verdict":
            words += ["--scratch", str(self.scratch), "--repo", str(self.repo)]
        if step == "prepare":
            words += ["--home", str(self.home)]
        for key, value in more.items():
            words += [f"--{key}", str(value)]
        return wn.parser().parse_args([step, *words])

    def logged(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()] if self.log.exists() else []

    def results(self):
        cases = {
            c.get("name"): (c.find("failure").text if c.find("failure") is not None else None)
            for c in ET.parse(self.out / "whole-rebuild" / "whole-rebuild.xml").getroot().iter("testcase")
        }
        csv = (self.out / "whole-rebuild" / "whole-rebuild.seconds.csv")
        return cases, csv.read_text().splitlines() if csv.exists() else None


class Commits(Fixture):
    def test_the_commits_after_the_last_measured_head_come_oldest_first_up_to_head(self):
        for n in range(5):
            self.commit(f"ok {n}")
        got = wn.commits_to_measure(self.repo, self.shas[4], self.shas[1])
        self.assertEqual(got, self.shas[2:])
        self.assertEqual(wn.commits_to_measure(self.repo, self.shas[4], self.shas[4]), [])

    def test_where_no_run_measured_or_its_head_is_no_ancestor_the_last_commits_are_taken(self):
        wn.FIRST_NIGHT = 3
        for n in range(5):
            self.commit(f"ok {n}")
        self.assertEqual(wn.commits_to_measure(self.repo, self.shas[4], None), self.shas[2:])
        # A commit of a branch main does not contain: not an ancestor.
        git(self.repo, "checkout", "-q", "-b", "other", self.shas[0])
        self.commit("ok 9", client="other")
        git(self.repo, "checkout", "-q", "main")
        self.assertEqual(wn.commits_to_measure(self.repo, self.shas[4], self.shas[5]), self.shas[2:5])
        self.assertEqual(wn.commits_to_measure(self.repo, self.shas[4], "0" * 40), self.shas[2:5])

    def test_a_commit_with_no_parent_is_never_taken_and_a_short_history_gives_the_rest(self):
        # The first night of a repository of three commits: the first has no commit before it to build from.
        for n in range(3):
            self.commit(f"ok {n}")
        self.assertEqual(wn.commits_to_measure(self.repo, self.shas[2], None), self.shas[1:])
        # And where an earlier run measured the first, nothing before it is asked for.
        self.assertEqual(wn.commits_to_measure(self.repo, self.shas[2], self.shas[0]), self.shas[1:])

    def test_no_more_than_the_newest_most_are_taken(self):
        wn.MOST = 2
        for n in range(6):
            self.commit(f"ok {n}")
        self.assertEqual(wn.commits_to_measure(self.repo, self.shas[5], self.shas[0]), self.shas[4:])


class Runs(unittest.TestCase):
    """Where the last measuring run's head is found."""

    class Host:
        def __init__(self, runs, steps, heads=None):
            self.runs, self.steps, self.heads, self.asked = runs, steps, heads or {}, []

        def get(self, path):
            self.asked.append(path)
            if path.startswith("actions/workflows/"):
                return {"workflow_runs": [{"id": i, "head_sha": self.heads.get(i, f"head{i}")} for i in self.runs]}
            run = int(path.split("/")[2])
            measured = self.steps[run]
            # The steps of the workflow's job: `prepare` ended well unless the step after it was skipped, and the verdict ran
            # only where `measure` succeeded. Steps that succeeded are there beside `measure`, as they are in a real run.
            return {
                "jobs": [
                    {
                        "steps": [
                            {"name": "Prepare", "conclusion": "failure" if measured == "skipped" else "success"},
                            {"name": "measure", "conclusion": measured},
                            {"name": "Say which commits were not measured", "conclusion": "success" if measured == "success" else "skipped"},
                        ]
                    }
                ]
            }

    def test_the_newest_run_whose_measure_step_succeeded_gives_its_head(self):
        # 6 is the run this is, 5 was cancelled, 4 failed before it (measure skipped), 3 had no gate, 2 measured and its
        # verdict failed (which does not matter here), and 1 measured.
        steps = {5: "cancelled", 4: "skipped", 3: "failure", 2: "success", 1: "success"}
        host = self.Host([1, 2, 3, 4, 5, 6], {**steps, 6: "success"})
        self.assertEqual(wn.measured_head(host, "main", "6"), "head2")
        self.assertIn(f"actions/workflows/{wn.WORKFLOW}/runs?branch=main&status=completed&per_page={wn.RUNS_LOOKED_AT}", host.asked)

    def test_none_where_no_latest_run_measured(self):
        host = self.Host([1, 2], {1: "failure", 2: "skipped"})
        self.assertIsNone(wn.measured_head(host, "main", "3"))


class Pages(Fixture):
    def test_each_distinct_tree_of_the_client_has_one_page_the_kept_one_where_the_machine_has_it(self):
        a, b = self.commit("ok 1", client="one"), self.commit("ok 2", client="one")
        c = self.commit("ok 3", client="two")
        kept = self.home / "page-builds" / git(self.repo, "rev-parse", f"{a}:client")
        kept.mkdir()
        (kept / "index.html").write_text("kept")
        wn.keep_pages(self.repo, [a, b, c], self.scratch, self.home)
        pages = sorted(p.name for p in (self.scratch / "pages").iterdir())
        self.assertEqual(pages, sorted([git(self.repo, "rev-parse", f"{a}:client"), git(self.repo, "rev-parse", f"{c}:client")]))
        self.assertEqual((self.scratch / "pages" / kept.name / "index.html").read_text(), "kept")
        built = (self.scratch / "pages" / git(self.repo, "rev-parse", f"{c}:client") / "index.html").read_text()
        self.assertEqual(built.strip(), "two", "built from the commit's own client/")
        # `npm ci` and `npm run build` once, for the one tree that was not kept, in a checkout of the first commit that has it.
        calls = [line.split(" ", 1)[1].strip() for line in Path(f"{self.log}.npm").read_text().splitlines()]
        self.assertEqual(calls, ["ci --no-audit --no-fund", "run build"])
        self.assertEqual(subprocess.run(["git", "worktree", "list"], cwd=self.repo, capture_output=True, text=True).stdout.count("\n"), 1)


class Prepare(Fixture):
    def test_it_builds_the_commit_before_the_first_from_nothing_with_the_tool_of_this_checkout_and_says_how_many(self):
        for n in range(4):
            self.commit(f"ok {n}", client="page")
        out = self.root / "github-output"
        os.environ["GITHUB_OUTPUT"] = str(out)
        os.environ["GITHUB_SHA"] = self.shas[3]
        self.assertEqual(wn.prepare(self.options("prepare", since=self.shas[1])), 0)
        plan = json.loads((self.scratch / "plan.json").read_text())
        self.assertEqual(plan["commits"], self.shas[2:])
        self.assertEqual(out.read_text(), "commits=2\n")
        [started] = self.logged()
        self.assertEqual(started["sha"], self.shas[1], "the checkout is at the commit before the first")
        self.assertEqual(Path(started["tool"]), self.root / "tool.py", "the tool of this checkout")
        self.assertEqual(started["args"][:1], ["--prepare"])
        self.assertIn("--manifest-path", started["args"])
        self.assertEqual(started["target"], str(self.scratch / "target"))

    def test_where_no_commit_is_to_be_measured_nothing_is_built_and_it_says_none(self):
        self.commit()
        out = self.root / "github-output"
        os.environ["GITHUB_OUTPUT"] = str(out)
        self.assertEqual(wn.prepare(self.options("prepare", since=self.shas[0])), 0)
        self.assertEqual(out.read_text(), "commits=0\n")
        self.assertEqual(self.logged(), [])
        self.assertFalse((self.scratch / "ws").exists())

    def test_where_it_cannot_prepare_it_says_why_in_a_failed_case_and_ends_with_1(self):
        # The checkout it builds from nothing is at the commit before the first measured, the first, which says its tool fails.
        self.commit("ok 1", prepare_fails=True)
        self.commit("ok 2")
        self.assertEqual(wn.prepare(self.options("prepare", since=self.shas[0])), 1)
        cases, seconds = self.results()
        [(name, why)] = cases.items()
        self.assertEqual(name, wn.PREPARE_CASE)
        self.assertIn("failed with 2", why)
        self.assertIsNone(seconds)

    def test_a_checkout_that_is_not_the_commit_the_run_is_of_is_refused(self):
        self.commit()
        os.environ["GITHUB_SHA"] = "0" * 40
        self.assertEqual(wn.prepare(self.options("prepare", since=self.shas[0])), 1)
        cases, _ = self.results()
        self.assertIn("not at", cases[wn.PREPARE_CASE])

    def test_the_runs_of_the_host_say_where_to_start_unless_a_commit_is_given(self):
        for n in range(3):
            self.commit(f"ok {n}")
        # The first run measured to the second commit; the later run did not measure.
        host = Runs.Host([1, 2], {1: "success", 2: "failure"}, {1: self.shas[0]})
        self.assertEqual(wn.prepare(self.options("prepare"), host), 0)
        self.assertEqual(json.loads((self.scratch / "plan.json").read_text())["commits"], self.shas[1:])

    def test_with_no_commit_given_and_no_host_it_fails_and_does_not_take_the_last_commits(self):
        for n in range(3):
            self.commit(f"ok {n}")
        self.assertEqual(wn.prepare(self.options("prepare")), 1)
        cases, seconds = self.results()
        [(name, why)] = cases.items()
        self.assertEqual(name, wn.PREPARE_CASE)
        self.assertIn("GITHUB_TOKEN", why)
        self.assertIsNone(seconds)
        self.assertFalse((self.scratch / "plan.json").exists())

    def test_a_commit_given_is_not_looked_for_in_the_runs(self):
        for n in range(3):
            self.commit(f"ok {n}")
        host = Runs.Host([1], {1: "success"})
        self.assertEqual(wn.prepare(self.options("prepare", since=self.shas[1]), host), 0)
        self.assertEqual(host.asked, [])
        self.assertEqual(json.loads((self.scratch / "plan.json").read_text())["commits"], self.shas[2:])


class Measure(Fixture):
    def prepared(self, behaviours, **more):
        self.commit("ok 1")
        for behaviour in behaviours:
            if behaviour == "notool":
                self.commit("ok 3", tool=False)
            else:
                self.commit(behaviour)
        self.assertEqual(wn.prepare(self.options("prepare", since=self.shas[0])), 0)
        self.log.unlink()
        return self.options("measure", **more)

    def test_each_commit_is_measured_by_its_own_tool_in_order_and_one_that_is_not_goes_on_to_the_next(self):
        measure = self.prepared(["ok 10.5", "fail", "third", "nojson", "notool", "ok 11"], core=3)
        self.assertEqual(wn.measure(measure), 0)
        started = self.logged()
        # The commit that holds no tool, the fifth, is not started.
        self.assertEqual([s["sha"] for s in started], [self.shas[1], self.shas[2], self.shas[3], self.shas[4], self.shas[6]])
        ws = self.scratch / "ws"
        self.assertTrue(all(Path(s["tool"]) == ws / "ci" / "whole_rebuild.py" for s in started), "each commit's own tool")
        self.assertIn("--lowest", started[0]["args"])
        self.assertEqual(started[0]["args"][started[0]["args"].index("--core") + 1], "3")
        self.assertEqual(started[0]["args"][started[0]["args"].index("--manifest-path") + 1], str(ws / "Cargo.toml"))
        cases, seconds = self.results()
        self.assertEqual(list(cases), [wn.PREPARE_CASE] + [f"whole rebuild of {sha}" for sha in self.shas[1:]])
        failed = {name.rsplit(" ", 1)[1]: why for name, why in cases.items() if why}
        self.assertEqual(sorted(failed), sorted(self.shas[2:6]))
        self.assertIn("ended with 2: a build failed", failed[self.shas[2]])
        self.assertIn("outside the workspace: serde", failed[self.shas[3]])
        self.assertIn("wrote no results", failed[self.shas[4]])
        self.assertIn("holds no ci/whole_rebuild.py", failed[self.shas[5]])
        # Only the commits measured have seconds.
        self.assertEqual(seconds[0], wn.SECONDS_HEADER)
        self.assertEqual({row.split(",")[0] for row in seconds[1:]}, {self.shas[1], self.shas[6]})
        # Each row of seconds has its status beside, `ok`: a commit that could not be measured has no row of either.
        status = (self.out / "whole-rebuild" / "whole-rebuild.status.csv").read_text().splitlines()
        self.assertEqual(status[0], wn.STATUS_HEADER)
        self.assertEqual([row.rsplit(",", 1)[0] for row in status[1:]], [row.rsplit(",", 1)[0] for row in seconds[1:]])
        self.assertEqual({row.rsplit(",", 1)[1] for row in status[1:]}, {"ok"})

    def test_the_log_says_what_bringing_the_build_up_to_each_commit_compiled(self):
        measure = self.prepared(["ok 10.5", "fail", "ok 11"])
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            self.assertEqual(wn.measure(measure), 0)
        lines = said.getvalue().splitlines()
        # The second commit's failure is said over two lines, the tool's own last two.
        self.assertEqual(len(lines), 4, lines)
        for line, sha in ((lines[0], self.shas[1]), (lines[3], self.shas[3])):
            self.assertTrue(line.startswith(f"{sha[:12]}: "), line)
            self.assertTrue(
                line.endswith(". Bringing the build up to date with the tool's wrappers compiled 3 crates and test programs (1.0 s of wall-clock time)."),
                line,
            )
        self.assertIn("not measured", lines[1], "a commit that was not measured says so, with no catch-up")

    def test_the_seconds_file_has_the_total_cargo_and_each_unit_with_its_compile_and_its_links(self):
        measure = self.prepared(["ok 10.5"])
        self.assertEqual(wn.measure(measure), 0)
        _, seconds = self.results()
        sha = self.shas[1]
        # The header the engine's reader of a nightly run's seconds asks for, written out so that the program's own
        # constant is not the only place that says it.
        self.assertEqual(seconds[0], "commit,command,step,unit,seconds")
        self.assertEqual(
            seconds[1:],
            [
                f"{sha},whole-rebuild,total,,10.5000",
                f"{sha},whole-rebuild,cargo,,0.2500",
                f'{sha},whole-rebuild,compiling,"a,b all (tests)",0.5000',
                f"{sha},whole-rebuild,compiling,carry carry,0.7500",
                f"{sha},whole-rebuild,compiling,carry carry (tests),1.0000",
                # The link that took a hair under nothing is written as nothing; the library has no link.
                f'{sha},whole-rebuild,linking,"a,b all (tests)",0.0000',
                f"{sha},whole-rebuild,linking,carry carry (tests),0.5000",
            ],
        )

    def test_the_page_of_each_commit_is_put_in_the_checkout(self):
        # The tool of each start says which page it found in the checkout. `ok 0` is the commit before the first measured.
        self.commit("ok 0", client="zero")
        self.commit("ok 1", client="one")
        self.commit("ok 2", client="two")
        self.assertEqual(wn.prepare(self.options("prepare", since=self.shas[0])), 0)
        dist = self.scratch / "ws" / "client" / "dist" / "index.html"
        self.assertEqual(dist.read_text().strip(), "zero", "the page of the commit before the first is in the checkout")
        self.assertEqual([s["page"] for s in self.logged()], ["zero"], "the build from nothing finds it")
        self.assertEqual(wn.measure(self.options("measure")), 0)
        self.assertEqual([s["page"] for s in self.logged()], ["zero", "one", "two"], "each commit's tool finds its page")
        self.assertEqual(dist.read_text().strip(), "two")
        cases, _ = self.results()
        self.assertEqual([why for why in cases.values()], [None, None, None])

    def test_a_commit_that_takes_longer_than_its_time_is_stopped_and_said_and_the_next_is_measured(self):
        wn.COMMIT_MINUTES = 0.3 / 60
        measure = self.prepared(["hang", "ok 12"])
        self.assertEqual(wn.measure(measure), 0)
        cases, seconds = self.results()
        [stopped] = [why for name, why in cases.items() if self.shas[1] in name]
        self.assertIn("was not measured in", stopped)
        self.assertEqual({row.split(",")[0] for row in seconds[1:]}, {self.shas[2]})

    def test_where_it_cannot_do_its_work_it_ends_with_an_error_and_writes_no_result(self):
        # Run as the workflow runs it, so that what ends the process is seen: with no plan (its `prepare` did not run), and
        # with nowhere to write the files after the commit was measured.
        def run_measure(out):
            words = ["measure", "--scratch", str(self.scratch), "--out", str(out), "--repo", str(self.repo)]
            return subprocess.run([sys.executable, "-I", str(SCRIPT), *words], capture_output=True, text=True)

        self.commit("ok 1")
        self.commit("ok 2")
        done = run_measure(self.out)
        self.assertNotEqual(done.returncode, 0, "no plan")
        self.assertFalse(self.out.exists(), "nothing was written")
        self.assertEqual(wn.prepare(self.options("prepare", since=self.shas[0])), 0)
        blocked = self.root / "blocked"
        blocked.write_text("a file, not a directory")
        done = run_measure(blocked)
        self.assertNotEqual(done.returncode, 0, "no place to write")
        self.assertEqual(blocked.read_text(), "a file, not a directory")

    def test_where_there_is_nothing_to_measure_both_files_hold_no_commit(self):
        self.commit()
        self.assertEqual(wn.prepare(self.options("prepare", since=self.shas[0])), 0)
        self.assertEqual(wn.measure(self.options("measure")), 0)
        cases, seconds = self.results()
        self.assertEqual(cases, {wn.PREPARE_CASE: None})
        self.assertEqual(seconds, [wn.SECONDS_HEADER])


class Verdict(Fixture):
    def test_a_failed_test_case_makes_the_run_red_and_none_makes_it_pass(self):
        wn.write_results(self.out, [("a", 1.0, None), ("whole rebuild of x", 0.0, "why\nmore")])
        self.assertEqual(wn.verdict(self.options("verdict")), 1)
        wn.write_results(self.out, [("a", 1.0, None)])
        self.assertEqual(wn.verdict(self.options("verdict")), 0)

    def test_a_file_that_cannot_be_read_is_red_too(self):
        self.assertEqual(wn.verdict(self.options("verdict")), 1)

    def test_a_reason_with_characters_xml_cannot_hold_still_gives_a_file_that_reads_and_names_the_commit(self):
        # A compiler's colour codes, a null and a backspace are in the tail of what the tool printed: left in the file they
        # would make all of it unreadable and no commit could be named. Tab, line feed and a letter beyond the first plane stay.
        why = "error: \x1b[31mcould not compile\x1b[0m\x00\x08\tin \U0001f980\nthe last line"
        wn.write_results(self.out, [("whole rebuild: prepare", 0.0, None), ("whole rebuild of x", 0.0, why)])
        cases, _ = self.results()
        self.assertEqual(cases["whole rebuild: prepare"], None)
        self.assertEqual(cases["whole rebuild of x"], "error: [31mcould not compile[0m\tin \U0001f980\nthe last line")
        said = io.StringIO()
        with contextlib.redirect_stderr(said):
            self.assertEqual(wn.verdict(self.options("verdict")), 1)
        self.assertEqual(said.getvalue(), "not measured: whole rebuild of x\n", "the commit is named, not 'cannot be read'")


class Rows(unittest.TestCase):
    def test_two_units_of_one_name_add_up_and_a_value_under_nothing_is_nothing(self):
        crate = {
            "rows": {"total": {"seconds": 5.0}, "cargo": {"seconds": -0.0001}},
            "units": [
                {"package": "p", "crate": "c", "kind": "library", "compile": 1.0, "links": 0, "link_seconds": 0.0},
                {"package": "p", "crate": "c", "kind": "program", "compile": 0.5, "links": 1, "link_seconds": 0.25},
            ],
        }
        self.assertEqual(
            wn.rows_of({"crates": [crate]}),
            [("total", "", 5.0), ("cargo", "", 0.0), ("compiling", "p c", 1.5), ("linking", "p c", 0.25)],
        )


if __name__ == "__main__":
    unittest.main()
