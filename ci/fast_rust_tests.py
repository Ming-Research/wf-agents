#!/usr/bin/env -S python3 -I
"""Answers one request of a fast check for the Rust tests of a workspace: given the names of some tests, it builds only
the test programs that hold them, runs only those tests with cargo-nextest, writes what became of each as JUnit XML,
and says where its time went. It carries out principles 1 and 8 of `docs/fast-checks.md`. It names nothing of the
project it runs in, so another Rust workspace arranged as that document says can copy it unchanged.

    fast_rust_tests.py --results DIR [--tests FILE] [--also FILE] [--others FILE] [--prepare COMMAND] [--json FILE]
                       [NAME ...]
    fast_rust_tests.py --list [--against FILE]

    --tests FILE          the names of the tests, one a line; `-` reads them from the standard input
    --results DIR         the directory the JUnit files are written to; it is made where missing and must hold no file
    --also FILE           a file of names, one a line, of tests the project runs beside any request that names a Rust
                          test: they are run, and reported, where at least one name given is a test of the workspace,
                          and not otherwise; a name given that is also here runs once. A name here that no program
                          holds is a fault of the file and stops the tool
    --others FILE         the file the names that are no Rust test's, or that no test program holds, are written to, one
                          a line, before anything is built, for whatever runs the tests of another language
    --prepare COMMAND     a command run once before anything is built, with the names of the packages whose test
                          programs are built after it, for what the project's build needs beside Cargo; where it fails,
                          each of those programs is said as not built
    --test-stop SECONDS   stops a test that runs longer, and reports it as failed under its own name
    --cargo-profile NAME  the Cargo profile the tests are built with, as nextest's option of that name takes it
    --profile NAME        nextest's profile, as nextest's option of that name takes it
    --root DIR            the workspace's root; by default the directory of the nearest Cargo.toml with a
                          `[workspace]` table, from the current directory up
    --json FILE           writes where the time went to FILE as well, for a measurement to read: the pieces and the
                          total the table prints, each in single-thread seconds, and what was compiled
    --list                prints every test the sources hold, with the test program that holds it, and builds nothing;
                          `cargo nextest list` gives the same, so that the two can be compared
    --against FILE        with --list: reads the JUnit a nextest run wrote and prints each test of it that the sources'
                          reading does not find, exiting with 1 where there is one

How a name is found (principle 8). A test is named as nextest names it, without its test program: the modules from the
program's root file down, and the function, joined by `::`, such as `git::tests::a_file_is_added` for a test in a
library, or `histories::every_history_ends` for a test in `tests/all/histories.rs`. The tool reads each member's
`Cargo.toml` for its test programs, as Cargo finds them: the library, each binary and each file or directory of
`tests/`, with the tables `[lib]`, `[[bin]]` and `[[test]]` and the settings `autobins`, `autotests`, `test` and
`harness`. In each program it follows the name's modules from the root file, through `mod` blocks and `mod` declared
in a file of its own (with `#[path]`), and looks for a function with a test attribute (`#[test]`, `#[tokio::test]`, or
any attribute whose path ends in `test`) in the last module. It reads only the files on the way, and builds nothing.
A file that `include!` with a literal path brings into a module is read as part of it.
What it cannot see: a test made by a macro, a module declared by a macro, a file included by a path a macro makes (as
`concat!`), and a module or a test that a `#[cfg]` leaves out on this machine, which it takes as present. A program with `harness = false`, and examples and benches, are not
read.

A name of letters, digits, `_` and `::` that no program holds is said, and nothing is run or written for it: the
engine reads a name with no result as one that no test has. A name of another form is no Rust test's, and is said so.
For each name of the first kind the tool also looks for the tests of the sources that have the closest names, up to 3
(`near_names`), and writes them with the name to `rust-not-found.xml`, as the root element's properties: `unfound` with
the name as its value, then one `near` with a test's name as its value for each test found. The engine says them to
whoever asked for the name. A name that has an `unfound` and no `near` after it is one the sources hold nothing close to.
A name that two programs hold runs in each, and is said: nothing else in the name tells them apart.

How the tests are built and run (principle 1). The programs are put in as few runs of nextest as Cargo's options
allow: Cargo takes one set of target options (`--lib`, `--bin NAME`, `--test NAME`) for every package of a run, so
the packages that need the same set share one run. Each run selects only the named tests of each program, by
nextest's `binary_id(=...) & test(=...)`. Cargo inherits the same build settings as the workflow that warms its cache. Where a run's build fails, each of its programs is built alone, by `cargo test --no-run`, to learn
which compile; those are run, and each of the others is written as a test suite with no test case and an error, named
as nextest names the program, with the compiler's first error, or the error of a crate it depends on.

What it writes. Each run of nextest writes JUnit XML at the path its profile names, under nextest's store directory
(`store.dir`, by default `target/nextest`, under the workspace's root wherever Cargo's target directory is), which the
tool moves to `DIR/rust-N.xml`. The programs that did not build are in `DIR/rust-unbuilt.xml`, and so are the programs
of a run that ended as one that ran (0 or 100) but left no JUnit file, each with an error saying so: what became of
their tests is not known, and is not said as tests not run. Where nothing ran, `DIR/rust.xml`
holds `<testsuites/>`, so that the directory always holds a file. The stop (`--test-stop`) is given to nextest in a
tool configuration file (`--tool-config-file`) as the profile's `slow-timeout` with `terminate-after = 1`; where the
project's own `.config/nextest.toml` sets `slow-timeout` for the profile, that one would win, and the tool refuses the
request. Where that file names no JUnit path for the profile, the tool configuration names `junit.xml`.

How the time is counted. Every time is single-thread seconds, the processor time of the tool and of everything it
waited for. Three wrappers log what they run: the compiler wrapper (`RUSTC_WRAPPER`, which runs the workspace's own
wrapper where it has one) logs each rustc; the linker wrapper, a program of the linker's name put first on the PATH,
logs each link; and the Cargo wrapper, which nextest is given as `CARGO`, logs each run of Cargo. Each logs its
program's processor time with everything that program waited for, and its own. The pieces: finding the tests (the tool's
own time until the runs begin); the preparing command (`--prepare`); Cargo's own work (every run of Cargo less its
compiles, with Cargo's queries of rustc and the build scripts it ran); compiling (every rustc less its links); linking;
nextest and the tests (nextest's own work, its listing of the tests and the tests); and the tool's own work after the
finding. The wrappers' own time is said apart and left out, so the pieces add up to the total. A test that runs the
linker is counted as a link.

The wrappers change nothing Cargo compares to judge what it has built: Cargo compiles every crate again when the
linker it gives rustc changes, but not when the compiler wrapper or the PATH does. So the tool runs in any build
directory, however it was built. Where the linker is configured by a path, it cannot be wrapped this way, and its
links are counted with compiling. The wrappers are kept in `<target directory>/fast-rust-tests/`.

The seconds file. Besides the JUnit files the tool writes `DIR/rust.seconds.csv`, which the engine reads to judge each
step by the history of the same step: the header `command,step,unit,seconds`, then a row for each step that a request
can be compared by with another that named other tests: `finding`, `preparing`, `cargo`, `compiling` (a row for each
crate compiled, as the table names it, its seconds less the links rustc started for it), `linking` (a row for each
file linked, by its package and its name without Cargo's hash) and `own`; a step with no unit has one row, with the
unit empty; a step that did not run has no row. The rows of a step add up to the seconds the table gives it. The piece `tests` is not in it: what the tests
take depends on which were named, and each test's own time is in the JUnit.

The status file. Beside it the tool writes `DIR/rust.status.csv`, with the header `command,step,unit,status` and a row for
each row of the seconds file, saying whether the step ended well: `ok`, or `failed` where it stopped or exited otherwise.
The steps that build (`preparing`, `cargo`, `compiling`, `linking`) ended well where every program asked for was built,
and failed where one was not, since the seconds of a build that stopped are the time it took to stop. A test that failed
is no failure of a step: the tests are not a step of the file. The engine counts the seconds of a step the file says ended
well even where the job failed at a test, and leaves out those of a step that did not.

Why not Cargo and nextest alone: nextest finds a test by building and listing every program of the packages it is
given, which principle 8 rules out, and Cargo's `--timings` gives each unit's wall-clock time, not its processor time,
and does not part a link from its compile.

It exits with 0 when every test asked for ran, every test that ran passed and every program needed was built, with 1
when a test failed, was stopped or was not run (as one marked `#[ignore]`), a program did not build or a run left no
JUnit file, and with 2 when it could not run, saying why. It needs
Python 3.11 or later (`tomllib`), cargo and cargo-nextest.
"""

import argparse
import ast
import json
import os
import re
import resource
import shlex
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

try:
    import tomllib
except ImportError as why:
    sys.exit(f"fast_rust_tests.py: this python has no tomllib, which reads Cargo's manifests: {why}")

# The directory, under the workspace's target directory, that holds the wrappers.
OWN_DIR = "fast-rust-tests"
# The names the wrappers read from the environment.
LOG_VAR = "FAST_RUST_TESTS_LOG"
LINKER_VAR = "FAST_RUST_TESTS_LINKER"
CARGO_VAR = "FAST_RUST_TESTS_CARGO"
INNER_VAR = "FAST_RUST_TESTS_RUSTC_WRAPPER"
# A name a Rust test can have: identifiers joined by `::`.
RUST_NAME = re.compile(r"[^\W\d]\w*(?:::[^\W\d]\w*)*")


class Failure(Exception):
    """Why the tool could not answer the request, said as it is printed."""


# ---- The workspace's test programs -----------------------------------------------------------------------------------


class Program:
    """One test program: the library's, a binary's, or one of `tests/`."""

    def __init__(self, package: str, directory: Path, kind: str, name: str, root: Path):
        self.package, self.directory, self.kind, self.name, self.root = package, directory, kind, name, root

    def selector(self) -> tuple:
        """Cargo's target options that select the program."""
        return ("--lib",) if self.kind == "lib" else (f"--{self.kind}", self.name)

    def binary_id(self) -> str:
        """The name nextest gives the program."""
        if self.kind == "lib":
            return self.package
        if self.kind == "bin":
            return f"{self.package}::bin/{self.name}"
        return f"{self.package}::{self.name}"


def read_toml(path: Path) -> dict:
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as why:
        raise Failure(f"{path} cannot be read: {why}")


def workspace_root(start: Path) -> Path:
    """The directory of the nearest Cargo.toml with a `[workspace]` table, from `start` up; else of the nearest one."""
    nearest = None
    for directory in [start, *start.parents]:
        manifest = directory / "Cargo.toml"
        if manifest.is_file():
            nearest = nearest or directory
            if "workspace" in read_toml(manifest):
                return directory
    if nearest is None:
        raise Failure(f"no Cargo.toml is in {start} or a directory above it")
    return nearest


def member_directories(root: Path, manifest: dict) -> list:
    """The directories of the workspace's members, from the root's manifest, in order."""
    found = [root] if "package" in manifest else []
    workspace = manifest.get("workspace", {})
    excluded = {(root / e).resolve() for e in workspace.get("exclude", [])}
    for pattern in workspace.get("members", []):
        for directory in sorted(root.glob(pattern)):
            if (directory / "Cargo.toml").is_file() and directory.resolve() not in excluded and directory not in found:
                found.append(directory)
    return found


def targets_of(directory: Path, tables: list, auto: bool, found_auto: dict, default_path) -> list:
    """The targets of one kind, as (name, root file, its table): those Cargo finds by itself where `auto`, each kept
    unless a table of the same name takes its place, and those the tables declare."""
    declared = {}
    for table in tables:
        name = table.get("name")
        if not name:
            continue
        path = table.get("path")
        declared[name] = (directory / path if path else default_path(name), table)
    found = {n: (p, {}) for n, p in found_auto.items()} if auto else {}
    found.update(declared)
    return [(n, p, t) for n, (p, t) in sorted(found.items())]


def package_programs(directory: Path, manifest: dict) -> list:
    """The test programs of the package whose manifest is `manifest`, as Cargo finds them."""
    package = manifest.get("package", {})
    name = package.get("name")
    if not name:
        raise Failure(f"{directory / 'Cargo.toml'} names no package")
    programs = []

    lib = manifest.get("lib", {})
    lib_root = directory / lib.get("path", "src/lib.rs")
    tested = lib.get("test", True) and lib.get("harness", True)
    if (lib or package.get("autolib", True)) and lib_root.is_file() and tested:
        programs.append(Program(name, directory, "lib", lib.get("name", name), lib_root))

    def first_file(*paths):
        return next((p for p in paths if p.is_file()), paths[0])

    auto_bins = {}
    if (directory / "src/main.rs").is_file():
        auto_bins[name] = directory / "src/main.rs"
    bin_dir = directory / "src/bin"
    if bin_dir.is_dir():
        for entry in sorted(bin_dir.iterdir()):
            if entry.suffix == ".rs" and entry.is_file():
                auto_bins[entry.stem] = entry
            elif (entry / "main.rs").is_file():
                auto_bins[entry.name] = entry / "main.rs"
    bins = targets_of(
        directory,
        manifest.get("bin", []),
        package.get("autobins", True),
        auto_bins,
        lambda n: first_file(
            *([directory / "src/main.rs"] if n == name else []),
            directory / f"src/bin/{n}.rs",
            directory / f"src/bin/{n}/main.rs",
        ),
    )

    auto_tests = {}
    test_dir = directory / "tests"
    if test_dir.is_dir():
        for entry in sorted(test_dir.iterdir()):
            if entry.suffix == ".rs" and entry.is_file():
                auto_tests[entry.stem] = entry
            elif (entry / "main.rs").is_file():
                auto_tests[entry.name] = entry / "main.rs"
    tests = targets_of(
        directory,
        manifest.get("test", []),
        package.get("autotests", True),
        auto_tests,
        lambda n: first_file(directory / f"tests/{n}.rs", directory / f"tests/{n}/main.rs"),
    )

    for kind, found in (("bin", bins), ("test", tests)):
        for target, root, table in found:
            if root.is_file() and table.get("test", True) and table.get("harness", True):
                programs.append(Program(name, directory, kind, target, root))
    return programs


def workspace_programs(root: Path) -> list:
    """Every test program of the workspace at `root`, by its members in order."""
    manifest = read_toml(root / "Cargo.toml")
    programs = []
    for directory in member_directories(root, manifest):
        programs += package_programs(directory, read_toml(directory / "Cargo.toml"))
    return programs


# ---- Reading Rust sources --------------------------------------------------------------------------------------------

# What the reader stops at in a source file: comments, strings and characters, which it steps over, the braces and
# semicolons that end items, attributes, and the keywords `mod` and `fn`.
LITERALS = r"""
      (?P<line>//[^\n]*)
    | (?P<block>/\*)
    | (?<![\w\#])b?r(?P<raw>\#*)"
    | (?<![\w\#])(?P<string>b?")
    | (?<![\w\#])(?P<char>b?'(?:[^'\\\n]|\\(?:u\{[0-9A-Fa-f_]{1,8}\}|x[0-9A-Fa-f]{2}|[^\n]))')
"""
SCAN = re.compile(
    LITERALS
    + r"""
    | (?P<punct>[{};])
    | (?P<attribute>\#\s*(?P<inner>!)?\s*\[)
    | (?<![\w\#])(?P<word>mod|fn|include)\b
    """,
    re.VERBOSE,
)
# What the reader stops at inside an attribute: the same literals, and the brackets.
ATTRIBUTE_PART = re.compile(LITERALS + r"| (?P<open>\[) | (?P<close>\])", re.VERBOSE)
STRING_END = re.compile(r'(?:[^"\\]|\\.)*"', re.DOTALL)
BLOCK_PART = re.compile(r"/\*|\*/")
IDENT = r"(?:r\#)?[^\W\d]\w*"
MOD_ITEM = re.compile(rf"\s*({IDENT})\s*([;{{])")
FN_NAME = re.compile(rf"\s*({IDENT})")
# An `include!` of a file named by a literal path with no escape, as a module's items are written elsewhere.
INCLUDE_ITEM = re.compile(r'\s*!\s*[(\[{]\s*"([^"\\]*)"\s*,?\s*[)\]}]')
TEST_ATTRIBUTE = re.compile(r"(?:\w+\s*::\s*)*test\s*(?:\(.*)?", re.DOTALL)
PATH_ATTRIBUTE = re.compile(r'path\s*=\s*"((?:[^"\\]|\\.)*)"', re.DOTALL)


class Module:
    """A module as its source shows it: the file it is written in, whether children declared in a file of their own
    are looked for beside that file (`mod_rs`, as for `lib.rs`, `main.rs`, `mod.rs` and a file named by `#[path]`),
    the `mod` blocks from the file's top down to it, the test functions it holds, its child modules by name, each a
    `Module` written in a block or a `Declared` one, and the files `include!` brings into it."""

    def __init__(self, file: Path, mod_rs: bool, inline: tuple):
        self.file, self.mod_rs, self.inline = file, mod_rs, inline
        self.tests = []
        self.children = {}
        self.includes = []


class Declared:
    """A module declared as `mod name;`, with the path its `#[path]` attribute gives, if any."""

    def __init__(self, name: str, path):
        self.name, self.path = name, path


def end_of_literal(text: str, match) -> int:
    """Where the comment, string or character that `match` begins ends: the end of the text where it does not."""
    kind = match.lastgroup
    if kind == "string":
        end = STRING_END.match(text, match.end())
        return end.end() if end else len(text)
    if kind == "raw":
        close = text.find('"' + match.group("raw"), match.end())
        return close + 1 + len(match.group("raw")) if close >= 0 else len(text)
    if kind == "block":
        depth, pos = 1, match.end()
        while depth:
            part = BLOCK_PART.search(text, pos)
            if not part:
                return len(text)
            depth += 1 if part.group() == "/*" else -1
            pos = part.end()
        return pos
    return match.end()


def end_of_attribute(text: str, start: int) -> int:
    """Where the attribute whose `[` ends at `start` ends, after its `]`."""
    depth, pos = 1, start
    while depth:
        part = ATTRIBUTE_PART.search(text, pos)
        if not part:
            return len(text)
        if part.lastgroup == "open":
            depth += 1
        elif part.lastgroup == "close":
            depth -= 1
        pos = end_of_literal(text, part)
    return pos


def parse(text: str, file: Path, mod_rs: bool) -> Module:
    """The modules of one source file: its top module, with the `mod` blocks in it and the test functions of each.
    Only items directly in a module count: a function or a `mod` inside a function, an `impl`, a macro's body or any
    other block is not one the test harness sees."""
    top = Module(file, mod_rs, ())
    stack = [top]  # the blocks open at the current place: a Module, or None for any other block
    attributes = []  # the outer attributes read since the last item ended
    pos = 0
    while True:
        match = SCAN.search(text, pos)
        if not match:
            return top
        kind, pos = match.lastgroup, match.end()
        if kind in ("line", "block", "raw", "string", "char"):
            pos = end_of_literal(text, match)
        elif kind == "attribute":
            end = end_of_attribute(text, pos)
            if not match.group("inner"):
                attributes.append(text[pos : end - 1].strip())
            pos = end
        elif kind == "punct":
            token = match.group("punct")
            if token == "{":
                stack.append(None)
            elif token == "}" and len(stack) > 1:
                stack.pop()
            attributes = []
        elif kind == "word" and stack[-1] is not None:
            module = stack[-1]
            if match.group("word") == "mod":
                item = MOD_ITEM.match(text, pos)
                if item:
                    name, opens = item.group(1), item.group(2)
                    if opens == ";":
                        path = next((p.group(1) for a in attributes if (p := PATH_ATTRIBUTE.fullmatch(a))), None)
                        module.children.setdefault(name, []).append(Declared(name, path))
                    else:
                        child = Module(file, mod_rs, module.inline + (name,))
                        module.children.setdefault(name, []).append(child)
                        stack.append(child)
                    pos = item.end()
                    attributes = []
            elif match.group("word") == "include":
                item = INCLUDE_ITEM.match(text, pos)
                if item:
                    module.includes.append(file.parent / item.group(1))
                    pos = item.end()
                    attributes = []
            else:
                item = FN_NAME.match(text, pos)
                if item:
                    if any(TEST_ATTRIBUTE.fullmatch(a) for a in attributes):
                        module.tests.append(item.group(1))
                    pos = item.end()
                attributes = []


def files_of(module: Module, declared: Declared) -> list:
    """The files a declared module may be in, each with whether it is `mod_rs`, in the order rustc tries them."""
    here = module.file.parent
    beside = here if module.mod_rs else here / module.file.stem
    if declared.path is not None:
        base = beside.joinpath(*module.inline) if module.inline else here
        return [(base / declared.path, True)]
    base = beside.joinpath(*module.inline)
    name = declared.name.removeprefix("r#")
    return [(base / f"{name}.rs", False), (base / name / "mod.rs", True)]


class Reader:
    """Reads source files once each and follows modules through them."""

    def __init__(self):
        self.parsed = {}

    def module(self, file: Path, mod_rs: bool):
        key = (file, mod_rs)
        if key not in self.parsed:
            try:
                text = file.read_text(encoding="utf-8", errors="replace")
            except OSError:
                self.parsed[key] = None
            else:
                self.parsed[key] = parse(text, file, mod_rs)
        return self.parsed[key]

    def parts(self, module: Module, seen: frozenset = frozenset()) -> list:
        """`module` and every file `include!` brings into it, each read once."""
        parts = [module]
        for file in module.includes:
            if file not in seen and file.is_file():
                read = self.module(file, True)
                if read is not None:
                    parts += self.parts(read, seen | {file})
        return parts

    def children(self, module: Module, name: str) -> list:
        """The modules named `name` in `module`: each written in a block, and each declared one whose file exists."""
        found = []
        for child in module.children.get(name, []):
            if isinstance(child, Module):
                found.append(child)
                continue
            for file, mod_rs in files_of(module, child):
                if file.is_file():
                    read = self.module(file, mod_rs)
                    if read is not None:
                        found.append(read)
                    break
        return found

    def holds(self, program: Program, name: str) -> bool:
        """Whether the sources of `program` hold a test named `name`."""
        *path, function = name.split("::")
        modules = [m for m in [self.module(program.root, True)] if m is not None]
        for segment in path:
            modules = [c for m in modules for p in self.parts(m) for c in self.children(p, segment)]
        return any(function in p.tests for m in modules for p in self.parts(m))

    def every_test(self, program: Program) -> list:
        """Every test the sources of `program` hold, by its name."""
        found = []

        def walk(module, prefix, seen):
            for part in self.parts(module):
                found.extend(prefix + t for t in part.tests)
                for name in part.children:
                    for child in self.children(part, name):
                        key = (child.file, child.inline)
                        if key not in seen:
                            walk(child, prefix + name.removeprefix("r#") + "::", seen | {key})

        top = self.module(program.root, True)
        if top is not None:
            walk(top, "", {(top.file, top.inline)})
        return found


# ---- A request -------------------------------------------------------------------------------------------------------


def read_names(lines) -> list:
    """The names given, each trimmed, without empty lines, each once, in order."""
    names = []
    for line in lines:
        name = line.strip()
        if name and name not in names:
            names.append(name)
    return names


NEAREST = 3
# The least share of the words of a name's last part that a test's last part must have for it to be close to it.
CLOSE = 0.5


def words_of(text: str) -> set:
    """The words of a name's last part: runs of letters and digits, `_` between them."""
    return set(re.findall(r"[^\W_]+", text))


def near_names(asked: str, held, separator: str = "::") -> list:
    """The names in `held` closest to `asked`, at most `NEAREST`. First those that equal it or differ from it only by
    parts before it, as a test moved into a module or out of one: the one with the fewest parts of difference first,
    then by name. Where there are none, those whose last part shares at least `CLOSE` of its words with the last part of
    `asked`, taking the words as a share of all the words of either: the closest first, then by name."""
    parts = asked.split(separator)

    def tail_of(other: list, whole: list) -> bool:
        return whole[len(whole) - len(other):] == other

    by_path = []
    for name in set(held):
        mine = name.split(separator)
        if tail_of(parts, mine) or tail_of(mine, parts):
            by_path.append((abs(len(mine) - len(parts)), name))
    if by_path:
        return [name for _, name in sorted(by_path)[:NEAREST]]
    wanted = words_of(parts[-1])
    by_words = []
    for name in set(held):
        words = words_of(name.split(separator)[-1])
        share = len(wanted & words) / len(wanted | words) if wanted | words else 0.0
        if share >= CLOSE:
            by_words.append((-share, name))
    return [name for _, name in sorted(by_words)[:NEAREST]]


def not_found_xml(entries: list) -> str:
    """The JUnit file of the names that no test has, each with the names closest to it: `entries` holds a name and its
    near names, and the root element's properties hold, for each, an `unfound` and then a `near` for each near name."""
    suites = ET.Element("testsuites")
    properties = ET.SubElement(suites, "properties")
    for asked, near in entries:
        ET.SubElement(properties, "property", name="unfound", value=asked)
        for name in near:
            ET.SubElement(properties, "property", name="near", value=name)
    return ET.tostring(suites, encoding="unicode") + "\n"


class Request:
    """What the tool makes of the names: the programs that hold each, the names no program holds, the names that are
    no Rust test's, and those two together in the order given (`others`)."""

    def __init__(self, names: list, programs: list, reader: Reader):
        self.held = {}
        self.unheld, self.not_rust, self.others = [], [], []
        for name in names:
            if not RUST_NAME.fullmatch(name):
                self.not_rust.append(name)
                self.others.append(name)
                continue
            holders = [p for p in programs if reader.holds(p, name)]
            if holders:
                self.held[name] = holders
            else:
                self.unheld.append(name)
                self.others.append(name)

    def wanted(self) -> dict:
        """Each program that holds a named test, with the names it holds."""
        wanted = {}
        for name, holders in self.held.items():
            for program in holders:
                wanted.setdefault(program, []).append(name)
        return wanted


def plan_runs(wanted: dict) -> list:
    """The runs of nextest that run the names `wanted` gives for each program, each as (packages, target options,
    {program: names}). Cargo takes one set of target options for every package of a run, so there is one run for each
    set that some packages need, in a stable order."""
    by_package = {}
    for program, names in wanted.items():
        by_package.setdefault(program.package, {})[program] = names
    by_options = {}
    for package, programs in by_package.items():
        options = tuple(sorted(program.selector() for program in programs))
        by_options.setdefault(options, {})[package] = programs
    runs = []
    for options, packages in sorted(by_options.items()):
        chosen = {p: n for programs in packages.values() for p, n in programs.items()}
        runs.append((sorted(packages), [o for option in options for o in option], chosen))
    return runs


def filterset(chosen: dict) -> str:
    """The nextest filterset that selects exactly the named tests of each program."""
    parts = []
    for program, names in sorted(chosen.items(), key=lambda item: item[0].binary_id()):
        tests = " | ".join(f"test(={n})" for n in names)
        parts.append(f"(binary_id(={program.binary_id()}) & ({tests}))")
    return " | ".join(parts)


# ---- Nextest's settings and Cargo's target directory -----------------------------------------------------------------


def nextest_settings(root: Path, profile: str, stop) -> tuple:
    """Where nextest writes the JUnit file of `profile`, and the text of the tool configuration file the tool gives it:
    the stop, and a JUnit path where the project's configuration names none. Nextest writes the file under its store
    directory, `store.dir` of its configuration, by default `target/nextest`, which its configuration reference puts
    under the workspace's root: Cargo's target directory does not move it."""
    config_path = root / ".config" / "nextest.toml"
    config = read_toml(config_path) if config_path.is_file() else {}
    settings = config.get("profile", {}).get(profile, {})
    lines = []
    if stop is not None:
        if "slow-timeout" in settings:
            raise Failure(
                f"{config_path} sets slow-timeout for the profile {profile}, which would take the place of the stop"
            )
        lines += [f"[profile.{profile}]", f'slow-timeout = {{ period = "{stop}s", terminate-after = 1 }}', ""]
    junit = settings.get("junit", {}).get("path")
    if not junit:
        junit = "junit.xml"
        lines += [f"[profile.{profile}.junit]", f'path = "{junit}"', ""]
    store = root / config.get("store", {}).get("dir", "target/nextest")
    return store / profile / junit, "\n".join(lines)


def config_files(root: Path, environ: dict) -> list:
    """Cargo's configuration files for a build in `root`, in its order of precedence, read."""
    paths = []
    for directory in [root, *root.parents]:
        paths += [directory / ".cargo" / "config.toml", directory / ".cargo" / "config"]
    home = Path(environ.get("CARGO_HOME") or Path.home() / ".cargo")
    paths += [home / "config.toml", home / "config"]
    configs, seen = [], set()
    for path in paths:
        if path.is_file() and path.resolve() not in seen:
            seen.add(path.resolve())
            configs.append((path, read_toml(path)))
    return configs


def target_directory(root: Path, environ: dict, configs: list) -> Path:
    """Cargo's target directory: the environment's, else the first configuration file's, else `target`."""
    for variable in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"):
        if environ.get(variable):
            return root / environ[variable]
    for path, config in configs:
        directory = config.get("build", {}).get("target-dir")
        if directory:
            return path.parent.parent / directory
    return root / "target"


def linker_variable(triple: str) -> str:
    return "CARGO_TARGET_" + re.sub(r"[-.]", "_", triple.upper()) + "_LINKER"


def configured_linker(triple: str, environ: dict, configs: list) -> str:
    """The linker Cargo would give rustc for `triple`: the environment's, else the first configuration file's, else
    `cc`. A path in a file that holds a slash is relative to the directory above the one that holds the file."""
    if environ.get(linker_variable(triple)):
        return environ[linker_variable(triple)]
    for path, config in configs:
        linker = config.get("target", {}).get(triple, {}).get("linker")
        if linker:
            if "/" in linker and not os.path.isabs(linker):
                linker = str(path.parent.parent / linker)
            return linker
    return "cc"


def host_triple(root: Path, environ: dict) -> str:
    rustc = environ.get("RUSTC") or "rustc"
    done = subprocess.run([rustc, "-vV"], cwd=root, capture_output=True, text=True, env=environ)
    found = re.search(r"^host: (\S+)$", done.stdout, re.MULTILINE)
    if done.returncode != 0 or not found:
        raise Failure(f"`{rustc} -vV` does not say the host: {done.stderr.strip()}")
    return found.group(1)


# ---- The wrappers and the time ---------------------------------------------------------------------------------------

# One script serves the three wrappers: the header written before it sets ROLE and the names of the variables it reads.
# Each runs its program, waits for it with `wait4`, which gives the processor time of the program and of everything it
# waited for, and appends one line to the log, a Python literal, with its own processor time beside. It imports nothing
# but `os`, `resource` and `sys`, to start quickly.
WRAPPER = r'''
import os, resource, sys


def main():
    args = sys.argv[1:]
    env = dict(os.environ)
    record = {"role": ROLE}
    if ROLE == "rustc":
        # The workspace's own compiler wrapper, where it has one, still runs rustc.
        command = ([env[INNER_VAR]] if env.get(INNER_VAR) else []) + args
        # Cargo asks rustc what it is and what it makes without a crate (`-vV`) or with the crate `___`.
        if "--crate-name" in args and "___" not in args:
            record.update(role="compile", crate=args[args.index("--crate-name") + 1], test="--test" in args,
                          package=env.get("CARGO_PKG_NAME"), manifest_dir=env.get("CARGO_MANIFEST_DIR"))
        else:
            record["role"] = "query"
    elif ROLE == "linker":
        # rustc starts the linker for one crate and gives it the file to write after `-o`; Cargo's variables are still
        # set.
        record.update(role="link", package=env.get("CARGO_PKG_NAME"), crate=env.get("CARGO_CRATE_NAME"),
                      output=args[args.index("-o") + 1] if "-o" in args[:-1] else None)
        command = [env.get(LINKER_VAR)] + args
    else:
        command = [env.get(CARGO_VAR)] + args
        # Cargo takes `CARGO` for its own path, and the build must see the environment a run of Cargo alone sees.
        env.pop("CARGO", None)
        record["command"] = next((a for a in args if not a.startswith("-")), "")
    if not command or not command[0]:
        sys.exit("fast_rust_tests.py's %s wrapper: the environment does not name the program to run" % ROLE)
    pid = os.posix_spawnp(command[0], command, env)
    _, status, usage = os.wait4(pid, 0)
    code = os.waitstatus_to_exitcode(status)
    own = resource.getrusage(resource.RUSAGE_SELF)
    record.update(child=usage.ru_utime + usage.ru_stime, wrapper=own.ru_utime + own.ru_stime, status=code)
    log = env.get(LOG_VAR)
    if log:
        fd = os.open(log, os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o644)
        try:
            os.write(fd, (repr(record) + "\n").encode("utf-8"))
        finally:
            os.close(fd)
    sys.exit(code if code >= 0 else 128 - code)


main()
'''


def write_wrapper(path: Path, role: str) -> Path:
    """Writes the wrapper of `role` to `path`, only where it differs, so that its time stamp stays."""
    text = f"#!{sys.executable} -IS\nROLE = {role!r}\nLOG_VAR = {LOG_VAR!r}\nLINKER_VAR = {LINKER_VAR!r}\n"
    text += f"CARGO_VAR = {CARGO_VAR!r}\nINNER_VAR = {INNER_VAR!r}\n{WRAPPER}"
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.is_file() or path.read_text(encoding="utf-8") != text:
        path.write_text(text, encoding="utf-8")
    path.chmod(0o755)
    return path


def account(records: list, own: float, children: float, finding: float, queries: float, prepared: float = 0.0) -> dict:
    """The pieces of a request's time, from the wrappers' records; the tool's own processor time (`own`); that of
    everything it waited for (`children`); its own until the runs began (`finding`); that of the programs it asked
    itself, such as rustc for the host (`queries`), which is the tool's own work; and that of the command `--prepare`
    names (`prepared`)."""
    by_role = {}
    for r in records:
        by_role.setdefault(r["role"], []).append(r)

    def total(role, field):
        return sum(r[field] for r in by_role.get(role, []))

    wrappers = sum(r["wrapper"] for r in records)
    pieces = {
        "finding": finding,
        "preparing": prepared,
        "cargo": total("cargo", "child") - total("compile", "child") - total("compile", "wrapper")
        - total("query", "wrapper"),
        "compiling": total("compile", "child") - total("link", "child") - total("link", "wrapper"),
        "linking": total("link", "child"),
        "tests": children - queries - prepared - total("cargo", "child") - total("cargo", "wrapper"),
        "own": own - finding + queries,
    }
    return {
        "pieces": pieces,
        "total": own + children - wrappers,
        "wrappers": wrappers,
        "wrapper_runs": len(records),
        "cargo_runs": [r["command"] for r in by_role.get("cargo", [])],
        "compiles": by_role.get("compile", []),
        "links": len(by_role.get("link", [])),
        "link_records": by_role.get("link", []),
    }


def time_table(result: dict, root: Path) -> str:
    """Where the time went, as the tool prints it."""
    p = result["pieces"]
    root_real = os.path.realpath(root)
    inside, outside = [], []
    for c in result["compiles"]:
        within = os.path.realpath(c.get("manifest_dir") or "").startswith(root_real + os.sep)
        label = f"{c.get('package')} {c['crate']}{' (tests)' if c['test'] else ''}"
        (inside if within else outside).append(label)
    runs = result["cargo_runs"]
    rows = [
        ("finding the tests", p["finding"]),
        ("the preparing command", p["preparing"]),
        (f"Cargo's own work ({len(runs)} runs: {', '.join(runs)})", p["cargo"]),
        (f"compiling ({len(result['compiles'])} crates)", p["compiling"]),
        (f"linking ({result['links']} links)", p["linking"]),
        ("nextest and the tests", p["tests"]),
        ("the tool's own work after the finding", p["own"]),
        ("total", result["total"]),
    ]
    lines = ["Where the time went, in single-thread seconds (processor time):"]
    lines += [f"  {label:<52} {seconds:>7.2f}" for label, seconds in rows]
    def named(labels):
        shown = ", ".join(labels[:20])
        return shown + (f" and {len(labels) - 20} more" if len(labels) > 20 else "") + "."

    if inside:
        lines.append("Compiled: " + named(inside))
    if outside:
        lines.append("Compiled from outside the workspace, which an up-to-date build directory never needs: "
                     + named(outside))
    lines.append(f"The measuring itself, {result['wrapper_runs']} runs of the wrappers, took "
                 f"{result['wrappers']:.2f} s more, which the total leaves out.")
    return "\n".join(lines)


def time_json(result: dict) -> dict:
    """Where the time went, as `--json` writes it: the same pieces and total as the table, each in single-thread
    seconds, a piece that took none as 0; the wrappers' own time, which the total leaves out; and what was compiled and
    linked."""
    return {
        "pieces": dict(result["pieces"]),
        "total": result["total"],
        "wrappers": result["wrappers"],
        "cargo_runs": list(result["cargo_runs"]),
        "compiled": [
            {"package": c.get("package"), "crate": c["crate"], "test": c["test"], "seconds": c["child"]}
            for c in result["compiles"]
        ],
        "links": result["links"],
    }


# The name of the file in the results directory that holds the seconds of the steps, and its header.
SECONDS_FILE = "rust.seconds.csv"
SECONDS_HEADER = "command,step,unit,seconds"
# The name of the file beside it that says whether each step of it ended well, and its header.
STATUS_FILE = "rust.status.csv"
STATUS_HEADER = "command,step,unit,status"
# The steps that build: they did not end well where a program asked for was not built.
BUILDING_STEPS = ("preparing", "cargo", "compiling", "linking")
# The pieces of the time that are the same kind of work whatever tests a request names, in the order the file lists
# them. The piece `tests` is left out: what the tests take depends on which were named, and each test's own time is in
# the JUnit file.
SECONDS_PIECES = ("finding", "preparing", "cargo", "compiling", "linking", "own")
# The hash Cargo puts after a file's name in `deps/`, which changes with each build.
FILE_HASH = re.compile(r"-[0-9a-f]{16}$")


def compile_unit(record: dict) -> str:
    """The name of what a compile built: its package, its crate, and `(tests)` where it is the crate's test build."""
    return f"{record.get('package') or ''} {record['crate']}{' (tests)' if record['test'] else ''}".strip()


def link_unit(record: dict) -> str:
    """The name of what a link wrote: its package and the file it wrote, without the hash Cargo adds to it."""
    output = record.get("output")
    stem = FILE_HASH.sub("", Path(output).name) if output else (record.get("crate") or "")
    return f"{record.get('package') or ''} {stem}".strip()


def compiling_by_unit(result: dict) -> dict:
    """The seconds of the compiling piece for each crate compiled: what each compile took with everything it waited
    for, less the links rustc started for it. A link is the crate's by the package and crate Cargo names in the linker's
    environment; it is taken from the crate's test build first, then from its other builds, and one no compile claims is
    taken from the largest. The seconds add up to the piece."""
    units = {}
    for record in result["compiles"]:
        units[compile_unit(record)] = units.get(compile_unit(record), 0.0) + record["child"]
    compiled = {}
    for record in result["compiles"]:
        compiled.setdefault((record.get("package"), record["crate"]), []).append(compile_unit(record))
    for link in result["link_records"]:
        owed = link["child"] + link["wrapper"]
        own = compiled.get((link.get("package"), link.get("crate")), [])
        for name in sorted(set(own), key=lambda unit: (not unit.endswith("(tests)"), unit)) + sorted(
            units, key=lambda unit: -units[unit]
        ):
            taken = min(owed, units[name])
            units[name] -= taken
            owed -= taken
            if owed <= 0:
                break
    return units


def seconds_rows(result: dict) -> list:
    """The rows of the seconds file: the step, the unit it worked on (none for a step that has none) and the
    single-thread seconds, from the pieces the table prints. A step with units has one row for each, and they add up to
    the step's seconds. A step that did not run, whose seconds are none, has no row, so that it is not read as a step that
    took no time. A piece got by taking records away from another can come out a little under nothing, as processor time
    is counted in ticks of the kernel: it is written as nothing, since the engine's reader refuses a file with a number
    under nothing as a whole, and a step that ran is not left out for it."""
    pieces = result["pieces"]
    rows = []
    for step in SECONDS_PIECES:
        if step == "compiling":
            units = compiling_by_unit(result)
            rows += [(step, name, seconds) for name, seconds in sorted(units.items())]
            rest = pieces[step] - sum(units.values())
            if rest > 1e-9:
                rows.append((step, "", rest))
        elif step == "linking":
            units = {}
            for link in result["link_records"]:
                units[link_unit(link)] = units.get(link_unit(link), 0.0) + link["child"]
            rows += [(step, name, seconds) for name, seconds in sorted(units.items())]
            rest = pieces[step] - sum(units.values())
            if rest > 1e-9:
                rows.append((step, "", rest))
        elif pieces[step] != 0.0:
            rows.append((step, "", max(0.0, pieces[step])))
    return rows


def seconds_csv(result: dict) -> str:
    """The text of the seconds file."""
    lines = [SECONDS_HEADER]
    for step, unit, seconds in seconds_rows(result):
        lines.append(",".join(csv_field(value) for value in ("rust", step, unit)) + f",{seconds:.4f}")
    return "\n".join(lines) + "\n"


def status_csv(result: dict, built: bool) -> str:
    """The text of the status file: a row for each row of the seconds file, `ok` where the step ended well and `failed`
    where it did not. A step that builds ended well where every program asked for was built (`built`); the steps that
    only find the tests or are the tool's own work ended well wherever the tool got to write the file."""
    lines = [STATUS_HEADER]
    for step, unit, _ in seconds_rows(result):
        ended = built or step not in BUILDING_STEPS
        lines.append(",".join(csv_field(value) for value in ("rust", step, unit)) + f",{'ok' if ended else 'failed'}")
    return "\n".join(lines) + "\n"


def csv_field(text: str) -> str:
    """A value of a CSV line, quoted where it holds a comma, a quote or a line break."""
    return '"' + text.replace('"', '""') + '"' if any(c in text for c in ',"\n') else text


# ---- What became of the tests ----------------------------------------------------------------------------------------


def unbuilt_xml(unbuilt: list) -> str:
    """The JUnit file of the programs not built: for each, a test suite named as nextest names it, with no test case
    and an error that says why."""
    suites = ET.Element("testsuites")
    for binary_id, why in unbuilt:
        suite = ET.SubElement(suites, "testsuite", name=binary_id, tests="0", errors="1")
        ET.SubElement(suite, "error", message="not built").text = why
    return ET.tostring(suites, encoding="unicode") + "\n"


LIBRARY_KINDS = {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"}


def why_unbuilt(messages: list, program: Program) -> str:
    """Why `program` did not build, from the JSON messages of `cargo test --no-run` for it alone: the compiler's first
    error in the program itself, else the first error of a crate it depends on, named."""
    own, other = None, None
    for m in messages:
        if m.get("reason") != "compiler-message" or m.get("message", {}).get("level") != "error":
            continue
        text = m["message"].get("rendered") or m["message"].get("message", "")
        target = m.get("target", {})
        kinds = set(target.get("kind", []))
        kind = "lib" if kinds & LIBRARY_KINDS else next(iter(kinds), "")
        same_package = Path(m.get("manifest_path", "")).parent.resolve() == program.directory.resolve()
        if same_package and kind == program.kind and (kind == "lib" or target.get("name") == program.name):
            own = own or text
        elif other is None:
            other = f"not built: the {kind} {target.get('name')}, which it uses, did not compile:\n{text}"
    return own or other or "not built: Cargo failed with no error of the compiler; the log says why"


def outcomes(paths: list) -> dict:
    """What became of each test in the JUnit files at `paths`: by its name, (the program, the outcome) of each test of
    that name."""
    found = {}
    for path in paths:
        for suite in ET.parse(path).getroot().iter("testsuite"):
            for case in suite.iter("testcase"):
                failure = case.find("failure")
                if failure is not None and failure.get("type") == "test timeout":
                    outcome = "stopped"
                elif failure is not None or case.find("error") is not None:
                    outcome = "failed"
                elif case.find("skipped") is not None:
                    outcome = "skipped"
                else:
                    outcome = "passed"
                found.setdefault(case.get("name"), []).append((suite.get("name"), outcome))
    return found


# ---- Running ---------------------------------------------------------------------------------------------------------


def children_seconds() -> float:
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def own_seconds() -> float:
    usage = resource.getrusage(resource.RUSAGE_SELF)
    return usage.ru_utime + usage.ru_stime


class Session:
    """Cargo and nextest as the tool runs them: in the workspace's root, through the wrappers. `queries` is the processor time of what the tool asked itself (rustc, for the host)."""

    def __init__(self, root: Path, environ: dict, logs: Path):
        self.root = root
        configs = config_files(root, environ)
        self.target = target_directory(root, environ, configs)
        own = self.target / OWN_DIR
        path = environ.get("PATH", "")
        cargo = shutil.which("cargo", path=path)
        if not cargo:
            raise Failure("cargo is not on the PATH")
        self.nextest_program = shutil.which("cargo-nextest", path=path)
        self.log = logs / "wrappers.log"
        self.env = dict(environ)
        self.env.update(
            {
                "RUSTC_WRAPPER": str(write_wrapper(own / "rustc", "rustc")),
                INNER_VAR: environ.get("RUSTC_WRAPPER", ""),
                CARGO_VAR: cargo,
                LOG_VAR: str(self.log),
            }
        )
        self.env.pop("CARGO", None)
        self.cargo = str(write_wrapper(own / "cargo", "cargo"))
        # Cargo gives rustc the linker it is configured with, and compiles every crate again when that changes, but
        # not when the compiler wrapper or the PATH changes. So the linker is wrapped by a program of its name put
        # first on the PATH, where rustc looks for a linker named without a directory.
        before = children_seconds()
        linker = configured_linker(host_triple(root, environ), environ, configs)
        self.queries = children_seconds() - before
        real = shutil.which(linker, path=path) if "/" not in linker else None
        if real:
            write_wrapper(own / "linker" / linker, "linker")
            self.env["PATH"] = str(own / "linker") + os.pathsep + path
            self.env[LINKER_VAR] = real
        else:
            print(f"The linker {linker} is named by its path, so its links are counted with compiling.", flush=True)

    def cargo_run(self, arguments: list, capture=False):
        """Runs Cargo with `arguments`, and returns its exit code and, where `capture`, its standard output."""
        print("$ cargo " + " ".join(arguments), flush=True)
        done = subprocess.run(
            [self.cargo, *arguments], cwd=self.root, env=self.env, stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE if capture else None, text=True,
        )
        return done.returncode, done.stdout

    def nextest(self, arguments: list) -> int:
        """Runs `cargo nextest run` with `arguments`, giving nextest the Cargo wrapper as Cargo."""
        if not self.nextest_program:
            raise Failure("cargo-nextest is not on the PATH")
        command = [self.nextest_program, "nextest", "run", "--locked", *arguments]
        print("$ cargo " + " ".join(command[1:]), flush=True)
        env = dict(self.env, CARGO=self.cargo)
        return subprocess.run(command, cwd=self.root, env=env, stdin=subprocess.DEVNULL).returncode

    def records(self) -> list:
        if not self.log.exists():
            return []
        return [ast.literal_eval(line) for line in self.log.read_text(encoding="utf-8").splitlines() if line]


class Answer:
    """The runs of one request and what they wrote: the JUnit files, the programs not built, the programs whose run
    ended but left no JUnit file, and whether any test failed or any program has no result."""

    def __init__(self, session: Session, options, results: Path, junit: Path, common: list):
        self.session, self.options, self.results, self.junit, self.common = session, options, results, junit, common
        self.written, self.unbuilt, self.lost, self.bad = [], [], [], False

    def run(self, packages: list, targets: list, chosen: dict) -> int:
        """One run of nextest; its JUnit file is moved to the results. Nextest writes the file at the end of every run,
        one that ran no test too, and ends such a run with 0 or 100; so a run that ends so and leaves no file where the
        tool looks is a fault, and is said as one."""
        self.junit.unlink(missing_ok=True)
        selection = [a for p in packages for a in ("-p", p)] + targets
        code = self.session.nextest(self.common + selection + ["-E", filterset(chosen)])
        if self.junit.is_file():
            path = self.results / f"rust-{len(self.written) + 1}.xml"
            shutil.move(self.junit, path)
            self.written.append(path)
        elif code in (0, 100):
            why = (f"nextest ended with {code}, as it does only after a run, but its JUnit file is not at "
                   f"{self.junit}, where this tool looks for it, so what became of the tests is not known")
            print(f"Fault: {why}.", flush=True)
            self.lost += [(p.binary_id(), why) for p in chosen]
            self.bad = True
        if code not in (0, 100, 101):
            why = f"not run: nextest ended with {code}; the log says why"
            self.unbuilt += [(p.binary_id(), why) for p in chosen]
        self.bad |= code != 0
        return code

    def run_all(self, wanted: dict):
        for packages, targets, chosen in plan_runs(wanted):
            if self.run(packages, targets, chosen) == 101:
                self.after_failed_build(chosen)

    def after_failed_build(self, chosen: dict):
        """A run's build failed, and nextest ran none of its tests: each program is built alone, to learn which
        compile, and the tests of those that do are run."""
        built = {}
        for program, names in chosen.items():
            arguments = ["test", "--no-run", "--locked", "--message-format", "json"]
            if self.options.cargo_profile:
                arguments += ["--profile", self.options.cargo_profile]
            status, out = self.session.cargo_run(arguments + ["-p", program.package, *program.selector()], capture=True)
            if status == 0:
                built[program] = names
                continue
            messages = []
            for line in out.splitlines():
                try:
                    messages.append(json.loads(line))
                except ValueError:
                    pass
            self.unbuilt.append((program.binary_id(), why_unbuilt(messages, program)))
        print("Not built: " + ", ".join(b for b, _ in self.unbuilt), flush=True)
        for packages, targets, again in plan_runs(built):
            self.run(packages, targets, again)

    def write(self):
        if self.unbuilt or self.lost:
            path = self.results / "rust-unbuilt.xml"
            path.write_text(unbuilt_xml(self.unbuilt + self.lost), encoding="utf-8")
            self.written.append(path)
        if not self.written:
            (self.results / "rust.xml").write_text("<testsuites/>\n", encoding="utf-8")


def answer(options, root: Path, names: list, results: Path, logs: Path, added: list = ()) -> int:
    reader = Reader()
    programs = workspace_programs(root)
    request = Request(names, programs, reader)
    # The tests the project runs beside any request that names a Rust test, which nobody named: they run once, and a
    # name that no program holds is a fault of the project's list, not of the request.
    extra = []
    if request.held:
        beside = Request([name for name in added if name not in names], programs, reader)
        gone = beside.not_rust + beside.unheld
        if gone:
            raise Failure(
                f"{options.also}, the names to run beside a request, holds names no Rust test of this workspace has: "
                + ", ".join(gone)
            )
        request.held.update(beside.held)
        extra = list(beside.held)
    if options.others:
        try:
            Path(options.others).write_text("".join(f"{name}\n" for name in request.others), encoding="utf-8")
        except OSError as why:
            raise Failure(f"the names that are no Rust test's cannot be written to {options.others}: {why}")
    for name in request.not_rust:
        print(f"Not a Rust test's name, so not looked for: {name}")
    for name in request.unheld:
        print(f"No test program of the workspace holds a test of this name: {name}")
    for name, holders in request.held.items():
        also = " (two or more programs hold it, and it runs in each)" if len(holders) > 1 else ""
        print(f"{name}: in {', '.join(p.binary_id() for p in holders)}{also}")
    finding = own_seconds()

    results.mkdir(parents=True, exist_ok=True)
    if request.unheld:
        # The sources are read for every name only where a name is held by no program, so a request that names only tests
        # there are costs nothing.
        every = {name for program in programs for name in reader.every_test(program)}
        near = [(name, near_names(name, every)) for name in request.unheld]
        for name, close in near:
            print(f"  closest to {name}: {', '.join(close) if close else 'none'}")
        try:
            (results / "rust-not-found.xml").write_text(not_found_xml(near), encoding="utf-8")
        except OSError as why:
            raise Failure(f"the names that no test has cannot be written to {results / 'rust-not-found.xml'}: {why}")
    session = None
    done = Answer(None, options, results, None, [])
    prepared = 0.0
    if request.held and options.prepare:
        packages = sorted({program.package for program in request.wanted()})
        command = shlex.split(options.prepare) + packages
        print("$ " + " ".join(command), flush=True)
        before = children_seconds()
        code = subprocess.run(command, cwd=root, stdin=subprocess.DEVNULL).returncode
        prepared = children_seconds() - before
        if code != 0:
            why = f"not built: `{options.prepare}` failed with {code} before it; the log says why"
            print(f"The preparing command `{options.prepare}` failed with {code} before it; nothing is built.", flush=True)
            done.unbuilt += [(program.binary_id(), why) for program in request.wanted()]
            done.bad = True
    if request.held and not done.unbuilt:
        session = Session(root, dict(os.environ), logs)
        profile = options.profile or "default"
        junit, tool_config = nextest_settings(root, profile, options.test_stop)
        tool_file = logs / "nextest.toml"
        tool_file.write_text(tool_config, encoding="utf-8")
        common = ["--no-fail-fast", "--no-tests=pass", "--tool-config-file", f"fast-rust-tests:{tool_file}"]
        if options.cargo_profile:
            common += ["--cargo-profile", options.cargo_profile]
        if options.profile:
            common += ["--profile", options.profile]
        done = Answer(session, options, results, junit, common)
        done.run_all(request.wanted())
    done.write()

    found = outcomes([p for p in done.written if p.name.startswith("rust-") and p.name != "rust-unbuilt.xml"])
    unbuilt, lost = dict(done.unbuilt), dict(done.lost)
    print("\nWhat became of each name:")
    for name in names + extra:
        if name in request.not_rust:
            said = "not a Rust test's name"
        elif name in request.unheld:
            said = "no test program holds it"
        elif name in found:
            said = ", ".join(f"{outcome} in {program}" for program, outcome in found[name])
        else:
            missing = [p.binary_id() for p in request.held[name] if p.binary_id() in unbuilt]
            unread = [p.binary_id() for p in request.held[name] if p.binary_id() in lost]
            if missing:
                said = f"not built ({', '.join(missing)})"
            elif unread:
                said = f"not known: its JUnit file was not found ({', '.join(unread)})"
            else:
                # A test the sources hold that nextest did not run, as one `#[ignore]` marks: it passed nothing.
                said = "not run"
                done.bad = True
        print(f"  {name}: {said}")
    print()
    records = session.records() if session else []
    queries = session.queries if session else 0.0
    spent = account(records, own_seconds(), children_seconds(), finding, queries, prepared)
    print(time_table(spent, root))
    try:
        (results / SECONDS_FILE).write_text(seconds_csv(spent), encoding="utf-8")
    except OSError as why:
        raise Failure(f"the seconds of the steps cannot be written to {results / SECONDS_FILE}: {why}")
    try:
        (results / STATUS_FILE).write_text(status_csv(spent, not done.unbuilt), encoding="utf-8")
    except OSError as why:
        raise Failure(f"the statuses of the steps cannot be written to {results / STATUS_FILE}: {why}")
    if options.json:
        try:
            Path(options.json).write_text(json.dumps(time_json(spent), indent=1) + "\n", encoding="utf-8")
        except OSError as why:
            raise Failure(f"where the time went cannot be written to {options.json}: {why}")
    return 1 if done.bad else 0


def list_tests(root: Path, against=None) -> int:
    """Prints every test the sources hold with its program; with `against`, the JUnit of a nextest run, says instead the
    tests of that run the sources' reading does not find, and exits with 1 where there are any."""
    reader = Reader()
    held = {(program.binary_id(), name) for program in workspace_programs(root) for name in reader.every_test(program)}
    if against is None:
        for binary, name in sorted(held):
            print(f"{binary} {name}")
        return 0
    try:
        ran = [(suite.get("name"), case.get("name"))
               for suite in ET.parse(against).getroot().iter("testsuite") for case in suite.iter("testcase")]
    except (OSError, ET.ParseError) as why:
        raise Failure(f"the results cannot be read from {against}: {why}")
    missed = sorted(set(ran) - held)
    print(f"nextest ran {len(ran)} tests; not found in the sources: {len(missed)}")
    for binary, name in missed:
        print(f"    {binary} {name}")
    return 1 if missed else 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0], formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument("names", nargs="*", help="the names of the tests")
    parser.add_argument("--tests", help="a file of names, one a line; - for the standard input")
    parser.add_argument("--results", help="the directory the JUnit files are written to")
    parser.add_argument("--also", help="a file of names of tests run beside a request that names a Rust test")
    parser.add_argument("--others", help="the file the names that no Rust test has are written to")
    parser.add_argument("--prepare", help="a command run before anything is built, given the packages built")
    parser.add_argument("--test-stop", type=int, help="the seconds after which a test is stopped")
    parser.add_argument("--cargo-profile", help="the Cargo profile the tests are built with")
    parser.add_argument("--profile", help="nextest's profile")
    parser.add_argument("--root", help="the workspace's root")
    parser.add_argument("--json", help="a file to write where the time went to")
    parser.add_argument("--list", action="store_true", help="print every test the sources hold")
    parser.add_argument("--against", help="with --list: the JUnit of a nextest run, to say what the reading misses")
    options = parser.parse_args(argv)
    try:
        root = Path(options.root).resolve() if options.root else workspace_root(Path.cwd())
        if options.list:
            return list_tests(root, options.against)
        with tempfile.TemporaryDirectory(prefix="fast-rust-tests-") as logs:
            if options.test_stop is not None and options.test_stop < 1:
                raise Failure(f"--test-stop is not a whole number of seconds above 0: {options.test_stop}")
            if not options.results:
                raise Failure("--results names no directory to write the results to")
            results = Path(options.results)
            if results.is_dir() and any(results.iterdir()):
                raise Failure(f"{results} is not empty, and results left there would be read as this request's")
            lines = list(options.names)
            if options.tests == "-":
                lines += sys.stdin.read().splitlines()
            elif options.tests:
                try:
                    lines += Path(options.tests).read_text(encoding="utf-8").splitlines()
                except (OSError, UnicodeDecodeError) as why:
                    raise Failure(f"the names cannot be read from {options.tests}: {why}")
            added = []
            if options.also:
                try:
                    added = read_names(Path(options.also).read_text(encoding="utf-8").splitlines())
                except (OSError, UnicodeDecodeError) as why:
                    raise Failure(f"the names to run beside a request cannot be read from {options.also}: {why}")
            return answer(options, root, read_names(lines), results, Path(logs), added)
    except Failure as why:
        print(f"fast_rust_tests.py: {why}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
