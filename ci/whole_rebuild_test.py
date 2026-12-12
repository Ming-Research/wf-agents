#!/usr/bin/env python3
"""Tests of `whole_rebuild.py`: the parts that need no Cargo. Each case reads the script as a module and calls one of
its functions on a small workspace, a small file or the records of a made-up build; the wrappers are run for real, on
Python in place of rustc and of the linker, and so is the tool's `Builder`, on a stand-in for Cargo that writes down how
it was started. Run it with `python3 ci/whole_rebuild_test.py` from any directory (it needs a python with `tomllib`,
from 3.11).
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
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parent / "whole_rebuild.py"
spec = importlib.util.spec_from_file_location("whole_rebuild", SCRIPT)
wr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wr)


def package(name, kinds=(("lib",),)):
    """A member's entry of `cargo metadata`, with a target of each kind in `kinds`."""
    return {
        "id": f"path+file:///w/{name}#{name}@0.1.0",
        "name": name,
        "manifest_path": f"/w/{name}/Cargo.toml",
        "targets": [
            {"kind": list(k), "src_path": f"/w/{name}/src/{'lib' if 'bin' not in k else 'main'}.rs"} for k in kinds
        ],
    }


def workspace(members, deps, outside=()):
    """The output of `cargo metadata` for `members` (name to their target kinds) where `deps` gives, for each member,
    (the package it uses, the kind: None, "dev" or "build"); `outside` names third-party packages."""
    packages = [package(n, k) for n, k in members.items()] + [
        {"id": f"registry+{n}", "name": n, "manifest_path": f"/r/{n}/Cargo.toml", "targets": []} for n in outside
    ]
    ids = {p["name"]: p["id"] for p in packages}
    nodes = [
        {"id": ids[n], "deps": [{"pkg": ids[d], "dep_kinds": [{"kind": k}]} for d, k in deps.get(n, [])]}
        for n in members
    ]
    return {
        "workspace_members": [ids[n] for n in members],
        "packages": packages,
        "resolve": {"nodes": nodes},
    }


class Workspace(unittest.TestCase):
    def setUp(self):
        # base <- mid <- top (normal); app is a binary that uses top; tested uses base only in its tests; above_tested
        # uses tested's library, which does not use base; serde is third-party.
        members = {
            "base": [("lib",)],
            "mid": [("lib",)],
            "top": [("proc-macro",)],
            "app": [("bin",)],
            "tested": [("lib",), ("bin",)],
            "above_tested": [("lib",)],
        }
        deps = {
            "mid": [("base", None), ("serde", None)],
            "top": [("mid", "build")],
            "app": [("top", None)],
            "tested": [("base", "dev")],
            "above_tested": [("tested", None)],
        }
        self.members = wr.read_workspace(workspace(members, deps, outside=["serde"]))

    def test_each_member_begins_in_its_library_else_its_binary(self):
        self.assertEqual(sorted(self.members), ["above_tested", "app", "base", "mid", "tested", "top"])
        self.assertEqual(self.members["top"].start, Path("/w/top/src/lib.rs"))
        self.assertEqual(self.members["app"].start, Path("/w/app/src/main.rs"))
        self.assertEqual(self.members["tested"].start, Path("/w/tested/src/lib.rs"))
        self.assertEqual(self.members["mid"].lib_uses, {"base"})

    def test_a_change_reaches_the_users_through_others_and_through_tests_but_not_past_tests(self):
        self.assertEqual(wr.users(self.members, "base"), {"mid", "top", "app", "tested"})
        self.assertEqual(wr.users(self.members, "tested"), {"above_tested"})
        self.assertEqual(wr.users(self.members, "app"), set())

    def test_the_lowest_is_the_member_the_most_use_and_the_first_by_name_of_equals(self):
        self.assertEqual(wr.lowest(self.members), "base")
        two = wr.read_workspace(workspace({"b": [("lib",)], "a": [("lib",)]}, {}))
        self.assertEqual(wr.lowest(two), "a")

    def test_a_member_with_nothing_to_begin_in_is_refused(self):
        with self.assertRaises(wr.Failure):
            wr.read_workspace(workspace({"empty": []}, {}))


class Linker(unittest.TestCase):
    TRIPLE = "x86_64-unknown-linux-gnu"

    def test_the_environment_comes_first_then_the_files_in_order_then_cc(self):
        var = "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER"
        self.assertEqual(wr.linker_variable(self.TRIPLE), var)
        configs = [
            (Path("/w/.cargo/config.toml"), {"target": {self.TRIPLE: {"linker": "tools/ld"}}}),
            (Path("/home/.cargo/config.toml"), {"target": {self.TRIPLE: {"linker": "clang"}}}),
        ]
        self.assertEqual(wr.configured_linker(self.TRIPLE, {var: "mold"}, configs), "mold")
        self.assertEqual(wr.configured_linker(self.TRIPLE, {}, configs), "/w/tools/ld")
        self.assertEqual(wr.configured_linker(self.TRIPLE, {}, configs[1:]), "clang")
        self.assertEqual(wr.configured_linker(self.TRIPLE, {}, []), "cc")


class ChangeAndPutBack(unittest.TestCase):
    def test_the_probe_adds_one_function_with_a_new_name_after_the_last_line(self):
        self.assertEqual(wr.probe(b"fn a() {}", 7), b"fn a() {}\n\n#[allow(dead_code)]\nfn whole_rebuild_probe_7() {}\n")
        self.assertNotEqual(wr.probe(b"x\n", 1), wr.probe(b"x\n", 2))

    def test_the_file_is_back_byte_for_byte_when_the_block_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            path, keep = Path(tmp) / "lib.rs", Path(tmp) / "keep"
            original = b"//! A crate\r\nfn a() {}\n\xff no newline at the end"
            path.write_bytes(original)
            with self.assertRaises(KeyboardInterrupt):
                with wr.changed(path, keep):
                    self.assertIn(b"whole_rebuild_probe_", path.read_bytes())
                    self.assertEqual((keep / "original").read_bytes(), original)
                    raise KeyboardInterrupt
            self.assertEqual(path.read_bytes(), original)
            self.assertEqual(list(keep.iterdir()), [])

    def test_a_later_run_puts_back_what_a_killed_run_left(self):
        with tempfile.TemporaryDirectory() as tmp:
            path, keep = Path(tmp) / "lib.rs", Path(tmp) / "keep"
            path.write_bytes(b"fn a() {}\n")
            script = (
                f"import importlib.util, os, signal\n"
                f"spec = importlib.util.spec_from_file_location('w', {str(SCRIPT)!r})\n"
                f"w = importlib.util.module_from_spec(spec); spec.loader.exec_module(w)\n"
                f"from pathlib import Path\n"
                f"with w.changed(Path({str(path)!r}), Path({str(keep)!r})):\n"
                f"    os.kill(os.getpid(), signal.SIGKILL)\n"
            )
            subprocess.run([sys.executable, "-I", "-c", script])
            self.assertIn(b"whole_rebuild_probe_", path.read_bytes())
            self.assertEqual(wr.put_back_left(keep), path)
            self.assertEqual(path.read_bytes(), b"fn a() {}\n")
            self.assertIsNone(wr.put_back_left(keep))


def compile_record(unit, args, manifest_dir, child, wrapper=0.01, package=None, began=100.0, ended=101.5):
    return {"role": "compile", "unit": unit, "args": args, "manifest_dir": manifest_dir, "package": package,
            "child": child, "wrapper": wrapper, "status": 0, "began": began, "ended": ended}


def link_record(unit, child, wrapper=0.01):
    return {"role": "link", "unit": unit, "output": f"/t/{unit}", "child": child, "wrapper": wrapper, "status": 0}


class Account(unittest.TestCase):
    MEMBERS = {"/w/base", "/w/app"}

    def records(self):
        lib = ["--crate-name", "base", "--edition=2021", "src/lib.rs", "--crate-type", "lib", "-C", "incremental=/t/i"]
        test = ["--crate-name", "base", "--edition=2021", "src/lib.rs", "--test"]
        binary = ["--crate-name", "app", "src/main.rs", "--crate-type", "bin"]
        script = ["--crate-name", "build_script_build", "build.rs", "--crate-type", "bin"]
        outside = ["--crate-name", "serde", "/r/serde/src/lib.rs", "--crate-type", "lib"]
        return [
            {"role": "query", "child": 0.05, "wrapper": 0.01, "status": 0},
            compile_record("l", lib, "/w/base", 1.0),
            compile_record("t", test, "/w/base", 3.0),
            link_record("t", 0.8),
            compile_record("b", binary, "/w/app", 2.0),
            link_record("b", 0.5),
            compile_record("s", script, "/w/app", 0.6),
            link_record("s", 0.1),
            compile_record("o", outside, "/r/serde", 0.7, package="serde"),
        ]

    def test_the_rows_part_compiles_by_kind_and_links_and_add_up_to_the_total(self):
        result = wr.account(self.records(), self.MEMBERS, cargo_seconds=8.0, started=99.0)
        rows = {k: (v.get("count"), round(v["seconds"], 6)) for k, v in result["rows"].items()}
        # Each compile is less its links and the linker wrapper's own time.
        self.assertEqual(rows["library"], (1, 1.0))
        self.assertEqual(rows["test"], (1, 2.19))
        self.assertEqual(rows["program"], (2, round(1.49 + 0.49, 6)))
        self.assertEqual(rows["third-party"], (1, 0.7))
        self.assertEqual(rows["links"], (3, 1.4))
        # Cargo's own work is its time less every compile and the compiler wrapper's own time; the query stays in it.
        self.assertEqual(rows["cargo"], (None, round(8.0 - 7.3 - 0.06, 6)))
        self.assertEqual(round(result["wrappers"], 6), 0.09)
        parts = sum(v["seconds"] for k, v in result["rows"].items() if k != "total")
        self.assertAlmostEqual(parts, result["rows"]["total"]["seconds"])
        self.assertAlmostEqual(result["rows"]["total"]["seconds"], 8.0 - 0.09)
        self.assertEqual(result["third_party"], ["serde"])
        self.assertEqual({u["crate"]: u["incremental"] for u in result["units"]}["base"], True)
        self.assertEqual(sum(u["incremental"] for u in result["units"]), 1)
        # Each compile's times are counted from the build's start; no compile here was asked for its metadata.
        self.assertEqual({(u["began"], u["clock"], u["metadata"]) for u in result["units"]}, {(1.0, 1.5, None)})

    def test_a_link_outside_every_compile_is_refused(self):
        with self.assertRaises(wr.Failure):
            wr.account(self.records() + [link_record("nobody", 0.1)], self.MEMBERS, 8.0, 99.0)

    def test_a_test_program_with_no_link_through_the_tools_linker_is_refused(self):
        records = [r for r in self.records() if not (r["role"] == "link" and r["unit"] == "t")]
        for emit in ([], ["--emit=dep-info,link"], ["--emit", "dep-info,metadata,link"]):
            with self.subTest(emit=emit):
                for r in records:
                    if r.get("unit") == "t":
                        r["args"] = ["--crate-name", "base", "--edition=2021", "src/lib.rs", "--test"] + emit
                with self.assertRaises(wr.Failure) as raised:
                    wr.account(records, self.MEMBERS, 8.0, 99.0)
                self.assertIn("did not go through the tool's linker", str(raised.exception))

    def test_a_test_program_only_checked_as_clippy_checks_it_needs_no_link(self):
        records = [r for r in self.records() if not (r["role"] == "link" and r["unit"] == "t")]
        for r in records:
            if r.get("unit") == "t":
                r["args"] = ["--crate-name", "base", "src/lib.rs", "--test", "--emit=dep-info,metadata"]
        result = wr.account(records, self.MEMBERS, 8.0, 99.0)
        [checked] = [u for u in result["units"] if u["kind"] == "test"]
        self.assertEqual((checked["links"], checked["compile"]), (0, 3.0))

    def test_the_metadata_second_is_counted_from_the_builds_start_and_a_missing_file_is_refused(self):
        lib = ["--crate-name", "base", "src/lib.rs", "--crate-type", "lib", "--emit=dep-info,metadata,link"]
        written = dict(compile_record("l", lib, "/w/base", 1.0), metadata_file="/t/libbase-1.rmeta", metadata=100.25)
        [unit] = wr.account([written], self.MEMBERS, 2.0, 99.0)["units"]
        self.assertEqual((unit["began"], unit["metadata"]), (1.0, 1.25))
        with self.assertRaises(wr.Failure) as raised:
            wr.account([dict(written, metadata=None)], self.MEMBERS, 2.0, 99.0)
        self.assertIn("wrote no file /t/libbase-1.rmeta", str(raised.exception))

    def test_the_build_scripts_cargo_ran_are_named(self):
        output = (
            "     Running `CARGO=/c/cargo CARGO_MANIFEST_DIR=/w/web /w/target/ci/build/web-0123456789abcdef/build-script-build`\n"
            "     Running `/w/target/ci/deps/rustc --crate-name x`\n"
        )
        self.assertEqual(wr.build_scripts_run(output), ["web"])


class Prepare(unittest.TestCase):
    """`--prepare` brings the build directory up to date with the wrappers and stops: no file changed, no measured
    build, and no JSON."""

    def run_prepare(self, argv):
        builds = []
        return self.run_prepare_into(argv, builds), builds

    def run_prepare_into(self, argv, builds):

        class FakeBuilder:
            def __init__(self, *args):
                self.command = ["cargo", "test"]

            def build(self, held):
                builds.append(held)
                rows = {k: {"count": 2, "seconds": 0.0} for k, _ in wr.ROWS}
                return {"rows": dict(rows, cargo={"seconds": 0.0}), "units": [], "wall": 1.0}

        data = workspace({"base": [("lib",)], "top": [("lib",)]}, {"top": [("base", None)]})
        data["workspace_root"] = "/w"
        data["target_directory"] = "/nowhere/target"
        saved = (wr.metadata, wr.Builder, wr.put_back_left)
        wr.metadata, wr.Builder, wr.put_back_left = (lambda manifest: data), FakeBuilder, (lambda keep: None)
        try:
            code = wr.main(argv)
        finally:
            wr.metadata, wr.Builder, wr.put_back_left = saved
        return code

    def test_it_builds_once_on_every_core_and_changes_and_measures_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out.json"
            code, builds = self.run_prepare(["--prepare", "--json", str(out)])
            self.assertFalse(out.exists(), "nothing was measured, so no results are written")
        self.assertEqual(code, 0)
        self.assertEqual(builds, [False], "one build, not held to one core, and none measured")

    def test_without_it_the_same_workspace_is_built_measured_after_the_first_build(self):
        # The control: `--lowest` goes on past the first build, to the second (measured) build, which the fake leaves
        # with nothing compiled, and then to the change of the file, which the fake workspace does not have.
        builds = []
        with self.assertRaises(FileNotFoundError):
            self.run_prepare_into(["--lowest"], builds)
        self.assertEqual(builds, [False, True])


# A stand-in for Cargo: it writes down, a JSON line each, the words it was given, the jobs `CARGO_BUILD_JOBS` gives it,
# and the processors it may run on, where the platform says them. A build (any call but `clean`), where
# STAND_IN_THIRD_PARTY is set, logs to the compiler wrapper's log a compile of the third-party crate `serde`, as the
# wrapper would.
CARGO = """
import json, os, sys, time
cores = sorted(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else None
with open(os.environ["STAND_IN_LOG"], "a") as out:
    out.write(json.dumps({"args": sys.argv[1:], "jobs": os.environ.get("CARGO_BUILD_JOBS"), "cores": cores}) + "\\n")
if sys.argv[1] != "clean" and os.environ.get("STAND_IN_THIRD_PARTY"):
    now = time.time()
    record = {"role": "compile", "unit": "serde", "manifest_dir": "/r/serde", "package": "serde", "child": 0.5,
              "wrapper": 0.01, "status": 0, "began": now, "ended": now + 0.5,
              "args": ["--crate-name", "serde", "/r/serde/src/lib.rs", "--crate-type", "lib"]}
    with open(os.environ["WHOLE_REBUILD_LOG"], "a") as out:
        out.write(json.dumps(record) + "\\n")
"""


class StandIns:
    """A workspace of two members in a temporary directory, `base` and `top`, which uses it, with stand-ins of
    `cargo metadata`, of Cargo and of rustc's `-vV`."""

    def __init__(self, tmp: Path):
        self.tmp, self.log, bin_ = tmp, tmp / "cargo-log", tmp / "bin"
        bin_.mkdir()
        for name, text in (("cargo", CARGO), ("rustc", 'print("rustc 1.99.1\\nhost: x86_64-unknown-linux-gnu")')):
            (bin_ / name).write_text(f"#!{sys.executable}\n{text}")
            (bin_ / name).chmod(0o755)
        self.data = workspace({"base": [("lib",)], "top": [("lib",)]}, {"top": [("base", None)]})
        for p in self.data["packages"]:
            (tmp / "w" / p["name"] / "src").mkdir(parents=True)
            p["manifest_path"] = str(tmp / "w" / p["name"] / "Cargo.toml")
            p["targets"][0]["src_path"] = str(tmp / "w" / p["name"] / "src" / "lib.rs")
            Path(p["targets"][0]["src_path"]).write_text(f"//! The crate {p['name']}.\n")
        self.data["workspace_root"], self.data["target_directory"] = str(tmp / "w"), str(tmp / "target")
        self.environ = {"PATH": f"{bin_}{os.pathsep}{os.environ['PATH']}", "RUSTC": str(bin_ / "rustc"),
                        "CARGO_HOME": str(tmp / "cargo-home"), "STAND_IN_LOG": str(self.log),
                        "STAND_IN_THIRD_PARTY": ""}

    def sources(self) -> dict:
        return {p["name"]: Path(p["targets"][0]["src_path"]).read_bytes() for p in self.data["packages"]}

    def run(self, *argv: str, **environ: str):
        """Runs the tool, and returns its exit code, what it said on its standard error, and Cargo's calls."""
        err = io.StringIO()
        saved = wr.metadata
        wr.metadata = lambda manifest: self.data
        try:
            with mock.patch.dict(os.environ, dict(self.environ, **environ)), \
                    contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
                code = wr.main(list(argv))
        finally:
            wr.metadata = saved
        calls = [json.loads(line) for line in self.log.read_text().splitlines()] if self.log.exists() else []
        self.log.unlink(missing_ok=True)
        return code, err.getvalue(), calls


TESTS = ["test", "--workspace", "--no-run", "--locked", "-v"]


class Builds(unittest.TestCase):
    """The tool's own `Builder` and its cleaning, run on the stand-ins: which builds are held to one job and one core,
    and what the cold build runs."""

    # The core the measured builds are held to, where the platform can hold a process to one.
    CORE = ["--core", "0"] if hasattr(os, "sched_setaffinity") else []

    def test_the_measured_builds_of_lowest_have_one_job_and_the_core_and_the_cold_build_has_neither(self):
        own = sorted(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else None
        held = [0] if self.CORE else own
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(os.environ, {"CARGO_BUILD_JOBS": "3"}):
            w = StandIns(Path(tmp))
            code, said, calls = w.run("--lowest", *self.CORE)
            self.assertEqual(code, 0, said)
            # The build that brings the directory up to date, the one that finds it is, the measured one, the one after.
            self.assertEqual([(c["jobs"], c["cores"]) for c in calls],
                             [(None, own), ("1", held), ("1", held), (None, own)])
            code, said, calls = w.run("--cold")
            self.assertEqual(code, 0, said)
            self.assertEqual([c["args"][0] for c in calls], ["clean", "test"])
            self.assertEqual((calls[1]["jobs"], calls[1]["cores"]), (None, own))

    def test_the_cold_build_cleans_every_member_then_builds_once_and_changes_no_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            w = StandIns(Path(tmp))
            before, out = w.sources(), Path(tmp) / "out.json"
            code, said, calls = w.run("--cold", "--json", str(out))
            self.assertEqual(code, 0, said)
            self.assertEqual([c["args"] for c in calls], [["clean", "--locked", "-p", "base", "-p", "top"], TESTS])
            self.assertEqual(w.sources(), before)
            self.assertFalse((Path(tmp) / "target/whole-rebuild/original").exists(), "no file was kept to put back")
            written = json.loads(out.read_text())
        self.assertEqual(written["crates"], [])
        self.assertEqual(written["command"], ["cargo"] + TESTS)
        self.assertEqual((written["cold"]["units"], written["cold"]["third_party"]), ([], []))
        self.assertGreater(written["cold"]["wall"], 0)

    def test_the_cold_build_takes_no_core_and_runs_nothing_when_given_one(self):
        with tempfile.TemporaryDirectory() as tmp:
            code, said, calls = StandIns(Path(tmp)).run("--cold", "--core", "0")
        self.assertEqual((code, calls), (2, []))
        self.assertIn("--cold builds on every core, so it takes no --core", said)

    def test_a_third_party_crate_the_cold_build_compiled_is_named_and_exits_with_1(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out.json"
            code, said, _ = StandIns(Path(tmp)).run("--cold", "--json", str(out), STAND_IN_THIRD_PARTY="1")
            self.assertEqual(code, 1, said)
            self.assertIn("the cold build compiled the third-party crates serde", said)
            self.assertEqual(json.loads(out.read_text())["cold"]["third_party"], ["serde"])

    def test_the_profile_goes_to_the_build_and_the_clean_and_clippy_is_given_its_arguments(self):
        clippy = ["clippy", "--workspace", "--all-targets", "--locked", "-v"]
        with tempfile.TemporaryDirectory() as tmp:
            w = StandIns(Path(tmp))
            _, said, calls = w.run("--cold", "--profile", "ci")
            self.assertEqual([c["args"] for c in calls],
                             [["clean", "--locked", "--profile", "ci", "-p", "base", "-p", "top"],
                              TESTS + ["--profile", "ci"]], said)
            _, said, calls = w.run("--cold", "--clippy=-D warnings")
            self.assertEqual([c["args"] for c in calls],
                             [["clean", "--locked", "-p", "base", "-p", "top"], clippy + ["--", "-D", "warnings"]],
                             said)
            _, said, calls = w.run("--prepare", "--clippy=")
            self.assertEqual([c["args"] for c in calls], [clippy], said)


class Wrappers(unittest.TestCase):
    def test_a_compile_logs_when_it_began_and_ended_and_when_rustc_wrote_the_metadata_asked_for(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            text = f"ROLE = 'rustc'\nLOG_VAR = {wr.LOG_VAR!r}\nLINKER_VAR = {wr.LINKER_VAR!r}\n"
            (tmp / "rustc").write_text(text + f"UNIT_VAR = {wr.UNIT_VAR!r}\n{wr.WRAPPER}")
            (tmp / "deps").mkdir()
            log = tmp / "log.jsonl"
            # Python stands in for rustc: it writes the metadata where rustc writes it for the extra name -0a1b, then
            # works on for as long as STAND_IN_SLEEP says.
            rustc = ("import os, pathlib, sys, time; d = sys.argv[sys.argv.index('--out-dir') + 1]; "
                     "pathlib.Path(d, 'libdemo-0a1b.rmeta').write_bytes(b''); "
                     "time.sleep(float(os.environ.get('STAND_IN_SLEEP', '0')))")
            args = [sys.executable, "-I", str(tmp / "rustc"), sys.executable, "-c", rustc, "--crate-name", "demo",
                    "--crate-type", "lib", "--out-dir", str(tmp / "deps")]
            env = dict(os.environ, **{wr.LOG_VAR: str(log)})
            subprocess.run(args + ["-C", "extra-filename=-0a1b", "--emit=dep-info,metadata,link"], check=True,
                           env=dict(env, STAND_IN_SLEEP="0.3"))
            subprocess.run(args + ["-C", "extra-filename=-0a1b", "--emit=dep-info,link"], check=True, env=env)
            subprocess.run(args + ["-Cextra-filename=-ffff", "--emit", "dep-info,metadata"], check=True, env=env)
            asked, not_asked, elsewhere = [json.loads(line) for line in log.read_text().splitlines()]
        self.assertEqual(asked["metadata_file"], str(tmp / "deps" / "libdemo-0a1b.rmeta"))
        # The file's time is the coarse clock the file system keeps, a little behind the one the wrapper reads.
        self.assertGreaterEqual(asked["metadata"], asked["began"] - 0.05)
        self.assertGreaterEqual(asked["ended"] - asked["metadata"], 0.25)
        self.assertNotIn("metadata_file", not_asked)
        self.assertEqual((elsewhere["metadata_file"], elsewhere["metadata"]),
                         (str(tmp / "deps" / "libdemo-ffff.rmeta"), None))
        [unit] = wr.account([asked], set(), 1.0, asked["began"] - 2.0)["units"]
        self.assertAlmostEqual(unit["began"], 2.0)
        self.assertGreaterEqual(unit["clock"], 0.3)
        self.assertLess(unit["metadata"] - unit["began"], unit["clock"] - 0.25)

    def test_a_compile_and_the_link_it_starts_are_logged_with_their_times_and_its_exit_code(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            for role in ("rustc", "linker"):
                text = f"ROLE = {role!r}\nLOG_VAR = {wr.LOG_VAR!r}\nLINKER_VAR = {wr.LINKER_VAR!r}\n"
                (tmp / role).write_text(text + f"UNIT_VAR = {wr.UNIT_VAR!r}\n{wr.WRAPPER}")
            log = tmp / "log.jsonl"
            env = dict(os.environ, **{wr.LOG_VAR: str(log), wr.LINKER_VAR: sys.executable})
            linker = [sys.executable, "-I", str(tmp / "linker"), "-c", "pass", "-o", "out"]
            # Python stands in for rustc: it starts the linker, as rustc does, and ends with 3.
            rustc = f"import subprocess, sys; subprocess.run({linker!r}); sys.exit(3)"
            args = [sys.executable, "-I", str(tmp / "rustc"), sys.executable, "-c", rustc, "--crate-name", "demo", "--test"]
            done = subprocess.run(args, env=env)
            self.assertEqual(done.returncode, 3)
            subprocess.run([sys.executable, "-I", str(tmp / "rustc"), sys.executable, "-c", "pass", "-vV"], env=env)
            records = [json.loads(line) for line in log.read_text().splitlines()]
        self.assertEqual([r["role"] for r in records], ["link", "compile", "query"])
        link, compile_, _ = records
        self.assertEqual(link["unit"], compile_["unit"])
        self.assertEqual(link["output"], "out")
        self.assertEqual(compile_["status"], 3)
        self.assertEqual(wr.read_compile(compile_["args"])["name"], "demo")
        # The compile's time holds the link's, and each wrapper's own time is apart from its program's.
        self.assertGreater(compile_["child"], link["child"] + link["wrapper"])
        self.assertTrue(all(r["wrapper"] > 0 for r in records))


if __name__ == "__main__":
    unittest.main()
