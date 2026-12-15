#!/usr/bin/env python3
"""Reads the groups of tests in `.config/nightly.toml`, which run every night and, before a merge, only where the change
touches what they read. The full workflow (`.github/workflows/ci.yml`) runs it; nothing else does.

    nightly_groups.py check                    judges the file: the form of each group, and that each path and page
                                               file it names exists in the repository
    nightly_groups.py skip --compare FILE      says which tests a merge's run leaves out, from the files GitHub lists
                                               for the change (its `compare` answer, in FILE)
    nightly_groups.py skip --all               the same for the nightly run, which leaves none out
    nightly_groups.py selectors                each nextest filterset of the file, one a line
    nightly_groups.py page-files               each page test file of the file, one a line
    nightly_groups.py matched                  the tests `cargo nextest list --message-format json` (read from the
                                               standard input) says its filterset matches, a line each: the test
                                               binary's id, a tab and the test's name
    nightly_groups.py requests rust|page       the names of the tests that the groups list to run beside a fast
                                               request that names a test of that kind, a line each

`--root DIR` names the repository's root, which is the directory above this file where it is not given.

`skip` prints two lines for the step that runs it to put in the workflow's outputs: `rust_skip=`, a nextest filterset
that matches every test of the groups the change does not touch (empty where there is none), and `page_skip=`, a JSON
list of the page's test files, from `client/`, of those groups (empty where there is none). A change touches a group
where a file it lists, or the old name of a file it renames, is a path of the group or inside one that ends in `/`; a
change that touches `.config/` or `.github/workflows/` touches every group. Where GitHub's answer cannot be read, lists
no file, or lists 300 files, which is as many as it lists, what the change touches is not known, and it touches every
group, as the workflow's `scope` job runs every job where it cannot tell. A file that cannot be read, or is wrong in
form, is an error: it exits with 1 and says why.

`page-files` and `matched` give the workflow the tests of the groups, which it uploads in the files `*nightly-tests.txt`
beside the JUnit of the run, so that the check before a merge, which reads them, judges the time of a test new to the
project that is of a group not as it judges any other (`crates/carry/src/host/github/results.rs`). A test is told there
as the unit the JUnit names it in, here the binary's id for a Rust test and the file for a page test, and its name; a
page file is a unit alone, since all its tests are in the group.

`requests` is a group's own list of tests, a part of the group, that a fast request (`.github/workflows/fast.yml`) also
runs where it names a test of the same kind: `requests = { rust = [...], page = [...] }`, each a name as `run_tests`
names a test. A Rust name is a test the group's `rust` holds by an exact `test(=NAME)`; a page name is a test of one of
the group's `page` files. The workflow gives the names to `ci/fast_rust_tests.py` and `ci/fast_page_tests.py`, which run
them beside the request and stop where a name is no test, so that a test renamed shows at the change that renames it
(the tests of this file check the repository's own names against the tools' reading of the sources).
"""

import argparse
import json
import sys
from pathlib import Path

try:
    import tomllib
except ImportError as why:
    sys.exit(f"nightly_groups.py: this python has no tomllib, which reads .config/nightly.toml: {why}")

FILE = ".config/nightly.toml"
KEYS = {"why", "paths", "rust", "page", "requests"}
# The kinds of test a group lists to run beside a fast request, the keys of `requests`.
KINDS = ("rust", "page")
GOVERNING = (".config/", ".github/workflows/")
# The most files GitHub lists for a change.
LISTED_AT_MOST = 300


class Fault(Exception):
    """What is wrong with the file, said as it is reported."""


def load(root: Path) -> dict:
    """The groups of the file, by name, in the order of the file; a `Fault` where it cannot be read or is wrong."""
    path = root / FILE
    try:
        document = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as why:
        raise Fault(f"{FILE} cannot be read: {why}")
    extra = sorted(set(document) - {"group"})
    if extra:
        raise Fault(f"{FILE}: only a table `group` is read, and it has {', '.join(extra)}")
    groups = document.get("group")
    if not isinstance(groups, dict) or not groups:
        raise Fault(f"{FILE}: no group is named under `[group.<name>]`")
    for name, group in groups.items():
        form(name, group)
    return groups


def strings(name: str, key: str, value) -> list:
    if not isinstance(value, list) or not all(isinstance(s, str) and s.strip() for s in value):
        raise Fault(f"{FILE}: group {name}: `{key}` is no list of strings that are not empty")
    for s in value:
        if "\n" in s or "\r" in s:
            raise Fault(f"{FILE}: group {name}: an item of `{key}` has a line break: {s!r}")
    return value


def form(name: str, group) -> None:
    """The form of one group, with no look at the repository: a `Fault` where it is wrong."""
    if not isinstance(group, dict):
        raise Fault(f"{FILE}: group {name} is no table")
    extra = sorted(set(group) - KEYS)
    if extra:
        raise Fault(f"{FILE}: group {name}: no key {', '.join(extra)}, only {', '.join(sorted(KEYS))}")
    why = group.get("why")
    if not isinstance(why, str) or not why.strip():
        raise Fault(f"{FILE}: group {name}: `why` is missing or empty")
    if "paths" not in group:
        raise Fault(f"{FILE}: group {name}: `paths` is missing (an empty list says the group runs only at night)")
    strings(name, "paths", group["paths"])
    rust = strings(name, "rust", group.get("rust", []))
    page = strings(name, "page", group.get("page", []))
    if not rust and not page:
        raise Fault(f"{FILE}: group {name}: it has no `rust` filterset and no `page` file, so it holds no test")
    for file in page:
        if file.startswith("/") or ".." in Path(file).parts:
            raise Fault(f"{FILE}: group {name}: the page file {file} is not a path from `client/`")
    requests(name, group)


def requests(name: str, group: dict) -> dict:
    """The tests a group lists to run beside a fast request, by kind, each name once; a `Fault` where the key is wrong in
    form or names a test the group does not hold."""
    value = group.get("requests", {})
    if not isinstance(value, dict):
        raise Fault(f"{FILE}: group {name}: `requests` is no table of `rust` and `page`")
    extra = sorted(set(value) - set(KINDS))
    if extra:
        raise Fault(f"{FILE}: group {name}: `requests` has no key {', '.join(extra)}, only {', '.join(KINDS)}")
    names = {kind: strings(name, f"requests.{kind}", value.get(kind, [])) for kind in KINDS}
    for kind, listed in names.items():
        if len(set(listed)) != len(listed):
            raise Fault(f"{FILE}: group {name}: `requests.{kind}` names a test twice")
    held = group.get("rust", [])
    for test in names["rust"]:
        if not any(f"test(={test})" in filterset for filterset in held):
            raise Fault(
                f"{FILE}: group {name}: the test {test} of `requests.rust` is not one a filterset of `rust` holds "
                "by `test(=...)`"
            )
    if names["page"] and not group.get("page"):
        raise Fault(f"{FILE}: group {name}: `requests.page` names a test, and the group has no page file that holds it")
    return names


def check(root: Path) -> None:
    """`load`, and that each path and page file the groups name is in the repository."""
    for name, group in load(root).items():
        for path in group["paths"]:
            at = root / path
            if not (at.is_dir() if path.endswith("/") else at.is_file()):
                kind = "directory" if path.endswith("/") else "file"
                raise Fault(f"{FILE}: group {name}: the {kind} {path} of `paths` is not in the repository")
        for file in group.get("page", []):
            if not (root / "client" / file).is_file():
                raise Fault(f"{FILE}: group {name}: the page file {file} is not in client/")


def requested(groups: dict, kind: str) -> list:
    """The tests of this kind the groups list to run beside a fast request, in the file's order, each once."""
    found = []
    for name, group in groups.items():
        for test in requests(name, group)[kind]:
            if test not in found:
                found.append(test)
    return found


def changed(compare: Path):
    """The files a change touches, by GitHub's answer for it, or None where it cannot be told from it."""
    try:
        files = json.loads(compare.read_text(encoding="utf-8"))["files"]
        if not isinstance(files, list) or not 0 < len(files) < LISTED_AT_MOST:
            return None
        return [p for f in files for p in (f["filename"], f.get("previous_filename")) if p is not None]
    except (OSError, ValueError, KeyError, TypeError):
        return None


def touches(path: str, listed: str) -> bool:
    return path.startswith(listed) if listed.endswith("/") else path == listed


def left_out(groups: dict, files) -> tuple:
    """The filterset and the page files of the groups the files do not touch; no list of files (None) touches every group."""
    everything = files is None or any(touches(p, g) for p in files for g in GOVERNING)
    rust, page = [], []
    for group in groups.values():
        if everything or any(touches(p, listed) for p in files for listed in group["paths"]):
            continue
        rust += group.get("rust", [])
        page += group.get("page", [])
    return " | ".join(f"({r})" for r in rust), page


def matched(listing: dict) -> list:
    """The tests a `cargo nextest list --message-format json` answer says match the filterset it was given: each as the
    binary's id, a tab and the test's name, in the order of the answer. A `ValueError` where the answer is not that."""
    suites = listing.get("rust-suites")
    if not isinstance(suites, dict):
        raise ValueError("no `rust-suites` in the answer")
    lines = []
    for suite in suites.values():
        for name, test in suite["testcases"].items():
            if test["filter-match"]["status"] == "matches":
                lines.append(f"{suite['binary-id']}\t{name}")
    return lines


def main(argv: list) -> int:
    parser = argparse.ArgumentParser(prog="nightly_groups.py")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check")
    commands.add_parser("selectors")
    commands.add_parser("page-files")
    commands.add_parser("matched")
    commands.add_parser("requests").add_argument("kind", choices=KINDS)
    skip = commands.add_parser("skip")
    where = skip.add_mutually_exclusive_group(required=True)
    where.add_argument("--compare", type=Path)
    where.add_argument("--all", action="store_true")
    args = parser.parse_args(argv)
    try:
        if args.command == "check":
            check(args.root)
        elif args.command == "selectors":
            for group in load(args.root).values():
                for selector in group.get("rust", []):
                    print(selector)
        elif args.command == "page-files":
            for group in load(args.root).values():
                for file in group.get("page", []):
                    print(file)
        elif args.command == "requests":
            for test in requested(load(args.root), args.kind):
                print(test)
        elif args.command == "matched":
            try:
                lines = matched(json.load(sys.stdin))
            except (ValueError, KeyError, TypeError, AttributeError) as why:
                raise Fault(f"the answer of `cargo nextest list` is not the JSON listing it is read as: {why!r}")
            for line in lines:
                print(line)
        else:
            groups = load(args.root)
            rust, page = left_out(groups, None if args.all else changed(args.compare))
            print(f"rust_skip={f'not ({rust})' if rust else ''}")
            print(f"page_skip={json.dumps(page) if page else ''}")
    except Fault as fault:
        print(f"nightly_groups.py: {fault}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
