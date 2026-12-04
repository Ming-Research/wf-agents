#!/usr/bin/env python3
"""Tests of `whole_rebuild.py`: the parts that need no Cargo. Each case reads the script as a module and calls one of
its functions on a small workspace, a small file or the records of a made-up build; the wrappers are run for real, on
Python in place of rustc and of the linker. Run it with `python3 ci/whole_rebuild_test.py` from any directory (it
needs a python with `tomllib`, from 3.11).
"""

import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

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


def compile_record(unit, args, manifest_dir, child, wrapper=0.01, package=None):
    return {"role": "compile", "unit": unit, "args": args, "manifest_dir": manifest_dir, "package": package,
            "child": child, "wrapper": wrapper, "status": 0}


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
        result = wr.account(self.records(), self.MEMBERS, cargo_seconds=8.0)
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

    def test_a_link_outside_every_compile_is_refused(self):
        with self.assertRaises(wr.Failure):
            wr.account(self.records() + [link_record("nobody", 0.1)], self.MEMBERS, 8.0)

    def test_a_test_program_with_no_link_through_the_tools_linker_is_refused(self):
        records = [r for r in self.records() if not (r["role"] == "link" and r["unit"] == "t")]
        with self.assertRaises(wr.Failure) as raised:
            wr.account(records, self.MEMBERS, 8.0)
        self.assertIn("did not go through the tool's linker", str(raised.exception))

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
                pass

            def build(self, measured):
                builds.append(measured)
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


class Wrappers(unittest.TestCase):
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
