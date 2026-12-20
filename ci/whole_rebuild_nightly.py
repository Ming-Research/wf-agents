#!/usr/bin/env -S python3 -I
"""The nightly measurement of the whole rebuild at each commit main took since the last night it was measured: the
program of `.github/workflows/whole-rebuild.yml`. No program of the build machine does this: Cargo and the tool of
`ci/whole_rebuild.py` measure one commit in one checkout, and the workflow's steps cannot choose the commits, put a
checkout and a build directory through them in order, and say which could not be measured. It names nothing of the
project beyond the workflow's own file, so that another project can copy it.

    whole_rebuild_nightly.py prepare --scratch DIR --out DIR [--since COMMIT] [--branch NAME]
    whole_rebuild_nightly.py measure --scratch DIR --out DIR [--core N]
    whole_rebuild_nightly.py verdict --out DIR

The three commands are three steps of the workflow, and the second is the only one that runs under the machine's gate
(`runner/measure-gate.sh`): the gate holds the machine's other jobs off, so everything that does not need the gate is
done before it.

`prepare` runs without the gate. It chooses the commits to measure, the first parents of main after the head of the
newest run of this workflow that measured, up to the checkout's own head, at most the newest [MOST]; where no run
measured, or its head is not an ancestor of this one, the last [FIRST_NIGHT]; a commit with no parent is never one of
them, since there is no commit before it to build from. A run measured where its step named
`measure` concluded `success`: a run cancelled, one whose `prepare` failed and one whose `measure` failed (the gate not
installed, or this program stopped) did not, so the next night measures from the run before. A run whose `verdict` failed
did measure: the commits it could not measure are said by it once. Then it puts each page the commits need in
`--scratch` (the one the machine kept for that tree of `client/` in `~/page-builds/`, else built), and builds the
workspace of the commit before the first from nothing in a checkout and a build directory of their own, with the tool of
this checkout (`whole_rebuild.py --prepare`). It writes what it chose in `--scratch`, and, where the file named by
`GITHUB_OUTPUT` is set, the number of commits as `commits`. Where it cannot do all that, it writes a JUnit file with
a failed test case `whole rebuild: prepare`, saying why, and ends with 1.

`measure` runs under the gate. For each commit in order it moves the checkout to the commit, puts the commit's page in
it and runs the commit's own `ci/whole_rebuild.py --lowest` in it (so that a change of the measure shows at the commit
that made it), and keeps the single-thread seconds of the whole rebuild. A commit it cannot measure, or whose measured
build compiled a crate from outside the workspace, is a failed test case with the reason, and has no seconds; it goes
on with the next. At the end it writes two files in `--out/whole-rebuild/`, the directory named by the job so that the
engine reads them as that job's: `whole-rebuild.xml` (JUnit: one test case for `prepare` and one for each commit,
`whole rebuild of <commit>`) and `whole-rebuild.seconds.csv`, which the engine reads as the seconds of the steps of a run
(`command,step,unit,seconds` with a column `commit` before them): for each commit measured, the command
`whole-rebuild`, the steps `total` and `cargo` with no unit, and `compiling` and `linking` for each unit, named as
`fast_rust_tests.py` names a compile: the package, the crate and ` (tests)` for a test program. It ends with 0 once every
commit is accounted for, by its seconds or by a failed test case, and the files are written; where it cannot, it ends
otherwise. It never touches the gate.

`verdict` ends with 1, naming them, where a test case of the JUnit file failed, so that the run is red and the
engine's reading of the project's nightly workflows says which commits were not measured; else with 0.

`prepare` reads the workflow's runs from the host's API where `GITHUB_TOKEN` and `GITHUB_REPOSITORY` are set (and
`GITHUB_RUN_ID` is the run it is in, which it passes over), and where `--since` is not given. With neither it cannot
know which nights were measured, and fails as above, not taking the last [FIRST_NIGHT] commits as the night of no earlier
run, which would measure them again under another run's number. It needs Python 3.9 or later.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

WORKFLOW = "whole-rebuild.yml"
# The job's name, and the directory of the artifact its files are in.
JOB = "whole-rebuild"
# The step of the workflow whose success says that a run measured.
MEASURE_STEP = "measure"
COMMAND = "whole-rebuild"
# The tool of this checkout, which builds the first checkout from nothing.
TOOL = Path(__file__).resolve().parent / "whole_rebuild.py"
JUNIT = "whole-rebuild.xml"
SECONDS = "whole-rebuild.seconds.csv"
SECONDS_HEADER = "commit,command,step,unit,seconds"
# The file beside it that says each row of it ended well, and its header.
STATUS = "whole-rebuild.status.csv"
STATUS_HEADER = "commit,command,step,unit,status"
# The commits taken where no earlier run measured, and the most taken in one night.
FIRST_NIGHT = 20
MOST = 100
# The runs of the workflow looked at for the newest one that measured.
RUNS_LOOKED_AT = 30
# How long one commit's measurement may take, in minutes, before it is stopped and said not measured: a commit that
# changes how long a whole rebuild takes by more than this has to be seen.
COMMIT_MINUTES = 20
# How long a tool that was asked to stop has to put its file back, in seconds.
STOP_SECONDS = 60
PREPARE_CASE = "whole rebuild: prepare"


class Failure(Exception):
    """Why a step could not do its work, said as it is printed."""


def run(command, cwd=None, env=None, timeout=None):
    """Runs a command to its end; its exit code, and what it printed (both streams, together). A command not ended by
    `timeout` seconds is asked to stop, and killed where it has not by `STOP_SECONDS`; the code is then `None`."""
    process = subprocess.Popen(
        [str(c) for c in command],
        cwd=cwd,
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        errors="replace",
    )
    try:
        out, _ = process.communicate(timeout=timeout)
        return process.returncode, out
    except subprocess.TimeoutExpired:
        process.terminate()
        try:
            out, _ = process.communicate(timeout=STOP_SECONDS)
        except subprocess.TimeoutExpired:
            process.kill()
            out, _ = process.communicate()
        return None, out


def git(*args, cwd="."):
    code, out = run(["git", *args], cwd=cwd)
    if code != 0:
        raise Failure(f"git {' '.join(args)} failed: {out.strip()[-500:]}")
    return out.strip()


def tail(text, lines=20):
    return "\n".join(text.strip().splitlines()[-lines:])


# ---- The host -------------------------------------------------------------------------------------------------------


class Host:
    """What this program asks GitHub: the runs of the workflow and the jobs of a run."""

    def __init__(self, repository, token, api="https://api.github.com"):
        self.repository, self.token, self.api = repository, token, api.rstrip("/")

    def get(self, path):
        request = urllib.request.Request(
            f"{self.api}/repos/{self.repository}/{path}",
            headers={
                "Authorization": f"Bearer {self.token}",
                "Accept": "application/vnd.github+json",
                "X-GitHub-Api-Version": "2022-11-28",
            },
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as answer:
                return json.load(answer)
        except (urllib.error.URLError, OSError, ValueError) as why:
            raise Failure(f"GitHub did not answer {path}: {why}")


def measured_head(host, branch, now):
    """The head of the newest completed run of this workflow on the branch whose step `measure` succeeded, other than
    the run `now` is in; none where none of the latest runs did."""
    runs = host.get(
        f"actions/workflows/{WORKFLOW}/runs?branch={branch}&status=completed&per_page={RUNS_LOOKED_AT}"
    ).get("workflow_runs", [])
    for found in sorted(runs, key=lambda r: -r["id"]):
        if str(found["id"]) == str(now):
            continue
        for job in host.get(f"actions/runs/{found['id']}/jobs?per_page=100").get("jobs", []):
            for step in job.get("steps", []):
                if step.get("name") == MEASURE_STEP and step.get("conclusion") == "success":
                    return found["head_sha"]
    return None


# ---- The commits ----------------------------------------------------------------------------------------------------


def commits_to_measure(repo, head, since):
    """The first parents of `head` after `since`, oldest first, at most [MOST] of the newest; where `since` is none or is
    not an ancestor of `head`, the last [FIRST_NIGHT]. A commit with no parent is left out: the build it is measured
    from is the build of its parent."""
    ancestor = False
    if since:
        code, _ = run(["git", "merge-base", "--is-ancestor", since, head], cwd=repo)
        ancestor = code == 0
    if ancestor:
        listed = git("rev-list", "--first-parent", f"{since}..{head}", cwd=repo).split()
    else:
        words = ["rev-list", "--first-parent", "--min-parents=1", f"--max-count={FIRST_NIGHT}", head]
        listed = git(*words, cwd=repo).split()
    return list(reversed(listed[:MOST]))


# ---- The pages ------------------------------------------------------------------------------------------------------


def page_of(repo, commit, scratch):
    """The directory the page of the commit's `client/` is kept in under `scratch`, named by that tree."""
    tree = git("rev-parse", f"{commit}:client", cwd=repo)
    return tree, scratch / "pages" / tree


def keep_pages(repo, commits, scratch, home):
    """Puts the page each distinct tree of `client/` needs under `scratch/pages/<tree>`: the one the machine kept in
    `home/page-builds/<tree>`, else built in a checkout of the first commit that has the tree."""
    wanted = {}
    for commit in commits:
        try:
            tree, target = page_of(repo, commit, scratch)
        except Failure:
            continue
        wanted.setdefault(tree, (commit, target))
    for tree, (commit, target) in wanted.items():
        kept = home / "page-builds" / tree
        if (kept / "index.html").is_file():
            shutil.copytree(kept, target)
            continue
        built = scratch / "pagebuild"
        git("worktree", "add", "--detach", "-q", str(built), commit, cwd=repo)
        try:
            for command in (["npm", "ci", "--no-audit", "--no-fund"], ["npm", "run", "build"]):
                code, out = run(command, cwd=built / "client")
                if code != 0:
                    raise Failure(f"{' '.join(command)} failed for the page of {commit[:12]}: {tail(out)}")
            shutil.copytree(built / "client" / "dist", target)
        finally:
            run(["git", "worktree", "remove", "--force", str(built)], cwd=repo)


def put_page(ws, commit, scratch, repo):
    """Puts the page of the commit in the checkout `ws`."""
    _, page = page_of(repo, commit, scratch)
    if not (page / "index.html").is_file():
        raise Failure("the page of the commit's client/ was not built")
    shutil.rmtree(ws / "client" / "dist", ignore_errors=True)
    shutil.copytree(page, ws / "client" / "dist")


# ---- The seconds ----------------------------------------------------------------------------------------------------


def unit_name(unit):
    """The name of what a compile built, as `fast_rust_tests.py` names it: package, crate, and `(tests)` for a test
    program."""
    return f"{unit.get('package') or ''} {unit['crate']}{' (tests)' if unit['kind'] == 'test' else ''}".strip()


def rows_of(result):
    """The steps of one commit's whole rebuild from the tool's JSON: (step, unit, seconds). Each is the seconds of the
    units' own compiles or links, summed where two units have one name; a value under nothing, which counting processor
    time in ticks can give, is written as nothing."""
    crate = result["crates"][0]
    rows = [("total", "", crate["rows"]["total"]["seconds"]), ("cargo", "", crate["rows"]["cargo"]["seconds"])]
    for step, key, taken in (("compiling", "compile", lambda u: True), ("linking", "link_seconds", lambda u: u["links"])):
        seconds = {}
        for unit in crate["units"]:
            if taken(unit):
                seconds[unit_name(unit)] = seconds.get(unit_name(unit), 0.0) + unit[key]
        rows += [(step, name, value) for name, value in sorted(seconds.items())]
    return [(step, unit, max(0.0, value)) for step, unit, value in rows]


def csv_field(text):
    """A value of a CSV line, quoted where it holds a comma, a quote or a line break."""
    return '"' + text.replace('"', '""') + '"' if any(c in text for c in ',"\n') else text


def seconds_csv(measured):
    """The text of the seconds file for `measured`, the (commit, rows) of each commit measured, in order."""
    lines = [SECONDS_HEADER]
    for commit, rows in measured:
        for step, unit, seconds in rows:
            lines.append(",".join(csv_field(v) for v in (commit, COMMAND, step, unit)) + f",{seconds:.4f}")
    return "\n".join(lines) + "\n"


def status_csv(measured):
    """The text of the status file for `measured`: a row for each row of the seconds file, each `ok`, since a commit that
    could not be measured has no seconds, and so no row, and every row is of a commit measured to its end."""
    lines = [STATUS_HEADER]
    for commit, rows in measured:
        for step, unit, _ in rows:
            lines.append(",".join(csv_field(v) for v in (commit, COMMAND, step, unit)) + ",ok")
    return "\n".join(lines) + "\n"


# What XML 1.0 cannot hold (its production `Char`): every control character but tab, line feed and carriage return, the
# surrogates and the two last code points of the plane. A compiler's colour codes are among them.
NOT_XML = re.compile("[^\t\n\r\u0020-\ud7ff\ue000-\ufffd\U00010000-\U0010ffff]")


def junit(cases):
    """The JUnit text for `cases`, each (name, seconds, why): `why` is none for a test case that passed. The characters
    XML cannot hold are left out of a reason: one of them would make the whole file unreadable, and with it every commit's
    case."""
    cases = [(name, seconds, NOT_XML.sub("", why) if why else why) for name, seconds, why in cases]
    suites = ET.Element("testsuites")
    suite = ET.SubElement(
        suites,
        "testsuite",
        name=JOB,
        tests=str(len(cases)),
        failures=str(sum(1 for _, _, why in cases if why)),
    )
    for name, seconds, why in cases:
        case = ET.SubElement(suite, "testcase", name=name, time=f"{seconds:.3f}")
        if why:
            ET.SubElement(case, "failure", message=why.splitlines()[0][:300] if why.strip() else "failed").text = why
    return ET.tostring(suites, encoding="unicode") + "\n"


def write_results(out, cases, measured=None):
    """Writes the JUnit file, and the seconds file where `measured` is given, in the directory of the job."""
    where = out / JOB
    where.mkdir(parents=True, exist_ok=True)
    (where / JUNIT).write_text(junit(cases), encoding="utf-8")
    if measured is not None:
        (where / SECONDS).write_text(seconds_csv(measured), encoding="utf-8")
        (where / STATUS).write_text(status_csv(measured), encoding="utf-8")


# ---- prepare --------------------------------------------------------------------------------------------------------


def environment(scratch):
    return dict(os.environ, CARGO_TARGET_DIR=str(scratch / "target"), CARGO_INCREMENTAL="1")


def prepare(options, host=None):
    scratch, out = Path(options.scratch), Path(options.out)
    repo = Path(options.repo).resolve()
    try:
        head = git("rev-parse", "HEAD", cwd=repo)
        said = os.environ.get("GITHUB_SHA")
        if said and said != head:
            raise Failure(f"the checkout is at {head}, not at {said}, the commit the run is of")
        since = options.since
        if since is None:
            if host is None:
                raise Failure(
                    "it cannot tell which commits an earlier run measured: GITHUB_TOKEN and GITHUB_REPOSITORY are not "
                    "both set, and no --since names where to start"
                )
            since = measured_head(host, options.branch, os.environ.get("GITHUB_RUN_ID"))
        commits = commits_to_measure(repo, head, since)
        plan = {"commits": commits, "head": head, "since": since}
        if commits:
            first_parent = git("rev-parse", f"{commits[0]}^", cwd=repo)
            keep_pages(repo, [first_parent, *commits], scratch, Path(options.home))
            ws = scratch / "ws"
            git("worktree", "add", "--detach", "-q", str(ws), first_parent, cwd=repo)
            put_page(ws, first_parent, scratch, repo)
            code, said = run(
                [sys.executable, "-I", TOOL, "--prepare", "--profile", "ci", "--manifest-path", ws / "Cargo.toml"],
                cwd=ws,
                env=environment(scratch),
            )
            if code != 0:
                raise Failure(f"the build from nothing at {first_parent[:12]} failed with {code}: {tail(said)}")
        scratch.mkdir(parents=True, exist_ok=True)
        (scratch / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    except Failure as why:
        print(f"whole_rebuild_nightly.py: {why}", file=sys.stderr)
        write_results(out, [(PREPARE_CASE, 0.0, str(why))])
        return 1
    print(f"{len(commits)} commits to measure after {since or 'no earlier run'}, up to {head[:12]}.")
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as file:
            file.write(f"commits={len(commits)}\n")
    return 0


# ---- measure --------------------------------------------------------------------------------------------------------


def measure_commit(commit, ws, scratch, repo, core):
    """The rows of the whole rebuild at `commit`, the seconds the measurement took by the clock and the tool's line
    on what bringing the build up to the commit compiled; raises `Failure` saying why it could not be measured."""
    code, said = run(["git", "checkout", "-q", "-f", "--detach", commit], cwd=ws)
    if code != 0:
        raise Failure(f"the checkout of the commit failed: {tail(said)}")
    tool = ws / "ci" / "whole_rebuild.py"
    if not tool.is_file():
        raise Failure("the commit holds no ci/whole_rebuild.py")
    put_page(ws, commit, scratch, repo)
    result = scratch / "result.json"
    result.unlink(missing_ok=True)
    began = time.monotonic()
    code, said = run(
        [
            sys.executable, "-I", tool, "--lowest", "--profile", "ci", "--core", str(core), "--json", result,
            "--manifest-path", ws / "Cargo.toml",
        ],
        cwd=ws,
        env=environment(scratch),
        timeout=COMMIT_MINUTES * 60,
    )
    took = time.monotonic() - began
    if code is None:
        raise Failure(f"its whole rebuild was not measured in {COMMIT_MINUTES} minutes: {tail(said)}")
    if code not in (0, 1):
        raise Failure(f"ci/whole_rebuild.py ended with {code}: {tail(said)}")
    try:
        data = json.loads(result.read_text(encoding="utf-8"))
        crate = data["crates"][0]
        rows = rows_of(data)
    except (OSError, ValueError, KeyError, IndexError) as why:
        raise Failure(f"ci/whole_rebuild.py wrote no results this program reads ({why!r}): {tail(said)}")
    if crate["third_party"]:
        raise Failure("the measured build compiled crates from outside the workspace: " + ", ".join(crate["third_party"]))
    # What the tool says it compiled to bring the build up to the commit, before the measured build.
    caught_up = next((line for line in said.splitlines() if line.startswith("Bringing the build up to date")), "")
    return rows, took, caught_up


def measure(options):
    scratch, out = Path(options.scratch), Path(options.out)
    repo = Path(options.repo).resolve()
    plan = json.loads((scratch / "plan.json").read_text(encoding="utf-8"))
    ws = scratch / "ws"
    cases, measured = [(PREPARE_CASE, 0.0, None)], []
    for commit in plan["commits"]:
        name = f"whole rebuild of {commit}"
        try:
            rows, took, caught_up = measure_commit(commit, ws, scratch, repo, options.core)
        except Failure as why:
            print(f"{commit[:12]}: not measured: {why}", flush=True)
            cases.append((name, 0.0, str(why)))
            continue
        total = next(seconds for step, unit, seconds in rows if step == "total")
        print(f"{commit[:12]}: {total:.2f} s in {len(rows)} rows, {took:.1f} s by the clock. {caught_up}", flush=True)
        measured.append((commit, rows))
        cases.append((name, took, None))
    write_results(out, cases, measured)
    return 0


# ---- verdict --------------------------------------------------------------------------------------------------------


def verdict(options):
    path = Path(options.out) / JOB / JUNIT
    try:
        suites = ET.parse(path).getroot()
    except (OSError, ET.ParseError) as why:
        print(f"whole_rebuild_nightly.py: {path} cannot be read: {why}", file=sys.stderr)
        return 1
    failed = [c.get("name") for c in suites.iter("testcase") if c.find("failure") is not None]
    for name in failed:
        print(f"not measured: {name}", file=sys.stderr)
    return 1 if failed else 0


def parser():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    steps = parser.add_subparsers(dest="step", required=True)
    for name in ("prepare", "measure", "verdict"):
        step = steps.add_parser(name)
        step.add_argument("--out", required=True, help="the directory the results are written under")
        if name != "verdict":
            step.add_argument("--scratch", required=True, help="where the checkout, the build and the pages are kept")
            step.add_argument("--repo", default=".", help="the checkout of the repository")
        if name == "prepare":
            step.add_argument("--since", help="measure after this commit, in place of the head of the last measuring run")
            step.add_argument("--branch", default="main")
            step.add_argument("--home", default=str(Path.home()), help="the home that keeps the built pages")
        if name == "measure":
            step.add_argument("--core", type=int, default=2, help="the processor the measured builds are held to")
    return parser


def main(argv=None):
    options = parser().parse_args(argv)
    if options.step == "verdict":
        return verdict(options)
    if options.step == "measure":
        return measure(options)
    host = None
    if options.since is None and os.environ.get("GITHUB_TOKEN") and os.environ.get("GITHUB_REPOSITORY"):
        host = Host(
            os.environ["GITHUB_REPOSITORY"],
            os.environ["GITHUB_TOKEN"],
            os.environ.get("GITHUB_API_URL", "https://api.github.com"),
        )
    return prepare(options, host)


if __name__ == "__main__":
    sys.exit(main())
