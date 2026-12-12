#!/usr/bin/env python3
"""Tests of `measure_test_instructions.py`, the measurement `test-instructions`: its reading of the request's text, the
counter's attribute and what it refuses, the program run under the counter (held to its processor before the exec, its
output, directory and environment, its exit code), the runner that records the command nextest gives a test, and its
three phases run on a checkout made in a temporary directory with stand-ins, short Python scripts, in place of
`fast_rust_tests.py` and the test program. The processor's counter is a stand-in too: no machine that runs this file is
promised one, so what the counter counts is measured on the machine that has it (`research/test-instructions-measured.md`).
Run it with `python3 ci/measure_test_instructions_test.py` from any directory.
"""

import contextlib
import ctypes
import errno
import importlib.util
import io
import json
import os
import platform
import re
import stat
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("measure_test_instructions", HERE / "measure_test_instructions.py")
ti = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ti)

COUNT = 7_654_321


def counter_with(count: int):
    """A stand-in for `perf_open`: a file descriptor that reads as a counter that counted `count`. It logs the process
    it was opened on."""
    opened = []

    def open_counter(pid: int) -> int:
        opened.append(pid)
        read, write = os.pipe()
        os.write(write, struct.pack("<Q", count))
        os.close(write)
        return read

    open_counter.opened = opened
    return open_counter


class Arguments(unittest.TestCase):
    def test_a_list_of_tests_is_read_in_the_order_it_is_given(self):
        self.assertEqual(ti.parse("tests=a::b::c,d"), ["a::b::c", "d"])
        self.assertEqual(ti.parse("  tests=histories::every_history_ends "), ["histories::every_history_ends"])

    def test_each_text_that_does_not_say_one_list_of_tests_is_refused_with_why(self):
        for text, why in [
            ("", "tests is not given"),
            ("   ", "tests is not given"),
            ("tests", "'tests' is not `key=value`"),
            ("test=x", "test is no key of test-instructions'"),
            ("file=a.rs tests=x", "file is no key of test-instructions'"),
            ("tests=x tests=y", "tests is given twice"),
            ("tests=", "tests is given no value"),
            ("tests=a,,b", "tests holds an empty name"),
            ("tests=a,", "tests holds an empty name"),
            ("tests=a::", "'a::' is no test's name"),
            ("tests=a-b", "'a-b' is no test's name"),
            ("tests=1a", "'1a' is no test's name"),
            ("tests=a/b", "'a/b' is no test's name"),
            ("tests=a,b,a", "tests names a twice"),
        ]:
            with self.subTest(text=text):
                with self.assertRaises(ti.Refused) as refused:
                    ti.parse(text)
                self.assertIn(why, str(refused.exception))


class Counter(unittest.TestCase):
    def test_the_counter_asks_for_the_user_space_instructions_of_the_process_and_its_programs_from_its_exec(self):
        asked = []

        def syscall(number, attr, pid, cpu, group, flags):
            asked.append((number, bytes(attr), pid, cpu, group, flags))
            return 9

        self.assertEqual(ti.perf_open(4242, syscall), 9)
        [(number, attr, pid, cpu, group, flags)] = asked
        self.assertEqual((number, pid, cpu, group, flags), (298, 4242, -1, -1, 8))
        kind, size, config, period, sample_type, read_format, bits = struct.unpack_from("<IIQQQQQ", attr)
        self.assertEqual((kind, size, config), (0, 112, 1))
        self.assertEqual((period, sample_type, read_format), (0, 0, 0))
        self.assertEqual(len(attr), 112)
        self.assertEqual(attr[48:], bytes(64), "the rest of the attribute is zero")
        # disabled, inherit, kernel and hypervisor left out, switched on by the exec; nothing else.
        self.assertEqual(bits, (1 << 0) | (1 << 1) | (1 << 5) | (1 << 6) | (1 << 12))

    def test_a_counter_the_system_refuses_is_refused_with_the_error_it_gives(self):
        def syscall(number, attr, pid, cpu, group, flags):
            ctypes.set_errno(13)
            return -1

        with self.assertRaises(ti.Refused) as refused:
            ti.perf_open(1, syscall)
        said = str(refused.exception)
        self.assertIn("could not be opened", said)
        self.assertIn(os.strerror(13), said)
        self.assertIn("error 13", said)
        self.assertIn("perf_event_paranoid is", said)

    def test_a_machine_that_is_not_x86_64_linux_is_refused_before_a_call_is_made(self):
        for system, machine in [("darwin", "arm64"), ("linux", "aarch64")]:
            with self.subTest(system=system, machine=machine):
                with mock.patch.object(ti.sys, "platform", system), \
                        mock.patch.object(ti.platform, "machine", return_value=machine):
                    with self.assertRaises(ti.Refused) as refused:
                        ti.perf_open(1)
                self.assertIn("x86-64 Linux only", str(refused.exception))

    @unittest.skipUnless(sys.platform.startswith("linux") and platform.machine() == "x86_64",
                         "instructions are counted on x86-64 Linux only, and only its kernel can judge the call")
    def test_the_kernel_accepts_the_attribute_and_the_arguments_of_the_real_call(self):
        # The kernel reads the attribute before it looks for the processor's counter: an attribute of the wrong size, a
        # field it does not know or an argument passed wrongly is EINVAL, E2BIG or EFAULT. A machine with no counter
        # for the user, or none at all, refuses with another error, which says the call itself was understood.
        try:
            fd = ti.perf_open(os.getpid())
        except ti.Refused as refused:
            number = re.search(r"\(error (\d+)\)", str(refused.exception))
            self.assertIsNotNone(number, str(refused.exception))
            self.assertNotIn(int(number.group(1)), (errno.EINVAL, errno.E2BIG, errno.EFAULT), str(refused.exception))
        else:
            os.close(fd)

    def test_a_count_is_read_as_eight_bytes_and_a_shorter_read_is_refused(self):
        read, write = os.pipe()
        os.write(write, struct.pack("<Q", 2**40 + 5))
        self.assertEqual(ti.perf_read(read), 2**40 + 5)
        os.write(write, b"abc")
        os.close(write)
        with self.assertRaises(ti.Refused) as refused:
            ti.perf_read(read)
        self.assertIn("3 bytes, not the 8 of a count", str(refused.exception))
        os.close(read)


class Running(unittest.TestCase):
    def run_counted(self, argv, cwd=None, env=None, core=None, counter=None):
        counter = counter or counter_with(COUNT)
        with tempfile.TemporaryFile() as out, mock.patch.object(ti, "perf_open", counter):
            code, count = ti.count_instructions(argv, cwd or os.getcwd(), env or dict(os.environ), core, out.fileno())
            out.seek(0)
            return code, count, out.read().decode(), counter.opened

    def test_the_program_runs_only_once_the_counter_is_open_on_it_and_what_the_counter_read_is_given(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "started"
            seen = []

            def open_counter(pid):
                seen.append(marker.exists())
                return counter_with(COUNT)(pid)

            open_counter.opened = []
            code, count, said, _ = self.run_counted(
                [sys.executable, "-c", f"import pathlib; pathlib.Path({str(marker)!r}).touch(); print('ran')"],
                counter=open_counter)
            self.assertEqual((code, count, said), (0, COUNT, "ran\n"))
            self.assertEqual(seen, [False], "the program had not started when the counter was opened on it")
            self.assertTrue(marker.exists())

    def test_the_counter_is_opened_on_the_forked_process_and_not_on_this_one(self):
        code, _, _, opened = self.run_counted([sys.executable, "-c", "pass"])
        self.assertEqual(code, 0)
        self.assertEqual(len(opened), 1)
        self.assertNotEqual(opened[0], os.getpid())

    def test_the_program_gets_the_directory_the_environment_its_output_and_no_input_it_is_given(self):
        with tempfile.TemporaryDirectory() as tmp:
            code, _, said, _ = self.run_counted(
                [sys.executable, "-c", "import os, sys; print(os.getcwd(), os.environ.get('GIVEN'), sys.stdin.read() == '');"
                                       "print('err', file=sys.stderr)"],
                cwd=tmp, env={"GIVEN": "yes", "PATH": os.environ["PATH"]})
            self.assertEqual(code, 0)
            # Standard output and error go to one file, in the order the program flushes them.
            self.assertCountEqual(said.splitlines(), [f"{Path(tmp).resolve()} yes True", "err"])

    def test_the_exit_code_of_the_program_is_given_whatever_it_is(self):
        for code in [1, 3, 101]:
            with self.subTest(code=code):
                self.assertEqual(self.run_counted([sys.executable, "-c", f"raise SystemExit({code})"])[0], code)
        self.assertEqual(self.run_counted([sys.executable, "-c", "import os, signal; os.kill(os.getpid(), signal.SIGKILL)"])[0],
                         -9)

    def test_a_program_that_cannot_be_started_ends_with_127_and_says_why(self):
        code, _, said, _ = self.run_counted(["/nonexistent/program"])
        self.assertEqual(code, 127)
        self.assertIn("/nonexistent/program could not be started", said)

    def test_the_program_is_held_to_its_processor_before_it_is_started_and_to_none_where_no_core_is_given(self):
        for core in [3, None]:
            with self.subTest(core=core), tempfile.TemporaryDirectory() as tmp:
                pinned = Path(tmp) / "pinned"

                def pin(pid, cores):
                    pinned.write_text(f"{pid} {sorted(cores)}")

                with mock.patch.object(os, "sched_setaffinity", pin, create=True):
                    code, _, said, _ = self.run_counted(
                        [sys.executable, "-c", f"import pathlib; print(pathlib.Path({str(pinned)!r}).exists())"],
                        core=core)
                self.assertEqual((code, said), (0, f"{core is not None}\n"))
                if core is not None:
                    self.assertEqual(pinned.read_text(), "0 [3]")

    def test_a_counter_that_cannot_be_opened_is_refused_and_the_program_never_starts(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "started"

            def refuse(pid):
                raise ti.Refused("the processor's counter of instructions could not be opened")

            with mock.patch.object(ti, "perf_open", refuse), tempfile.TemporaryFile() as out:
                with self.assertRaises(ti.Refused):
                    ti.count_instructions([sys.executable, "-c", f"import pathlib; pathlib.Path({str(marker)!r}).touch()"],
                                          tmp, dict(os.environ), None, out.fileno())
            # The process that waited for the counter has ended, with nothing left to wait for.
            with self.assertRaises(ChildProcessError):
                os.waitpid(-1, os.WNOHANG)
            self.assertFalse(marker.exists())


class Runner(unittest.TestCase):
    def run_as(self, argv, environ):
        """Runs the runner with `os.execv` replaced; the arguments of the exec, or None where there was none."""
        with mock.patch.object(ti.os, "execv") as execv:
            ti.run_as_runner(argv, environ)
        return execv.call_args

    def test_a_test_run_by_name_is_recorded_and_then_run_as_it_was(self):
        with tempfile.TemporaryDirectory() as tmp:
            argv = ["/target/program", "--exact", "git::tests::a_file_is_added", "--nocapture"]
            called = self.run_as(argv, {"FIXED": "1", ti.COMMANDS_VAR: tmp})
            self.assertEqual(called.args, ("/target/program", argv))
            [path] = Path(tmp).iterdir()
            self.assertRegex(path.name, r"^git::tests::a_file_is_added\.[0-9]+\.json$")
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
            record = json.loads(path.read_text())
            self.assertEqual(record, {"argv": argv, "cwd": os.getcwd(),
                                      "env": {"FIXED": "1", ti.COMMANDS_VAR: tmp}})

    def test_a_run_that_names_no_test_is_run_and_records_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            for argv in [["/p", "--list", "--format", "terse"], ["/p", "--exact"], ["/p"]]:
                with self.subTest(argv=argv):
                    self.assertEqual(self.run_as(argv, {ti.COMMANDS_VAR: tmp}).args, ("/p", argv))
            self.assertEqual(list(Path(tmp).iterdir()), [])

    def test_nothing_is_recorded_where_no_directory_is_given_or_the_name_is_not_a_test_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            commands = Path(tmp) / "commands"
            commands.mkdir()
            self.assertEqual(self.run_as(["/p", "--exact", "a::b"], {}).args, ("/p", ["/p", "--exact", "a::b"]))
            self.run_as(["/p", "--exact", "../escape"], {ti.COMMANDS_VAR: str(commands)})
            self.assertEqual(list(commands.iterdir()), [])
            self.assertEqual([p.name for p in Path(tmp).iterdir()], ["commands"], "nothing was written beside it")

    def test_two_runs_of_one_name_are_two_records(self):
        with tempfile.TemporaryDirectory() as tmp:
            with mock.patch.object(ti.os, "getpid", side_effect=[11, 12]), mock.patch.object(ti.os, "execv"):
                for _ in range(2):
                    ti.run_as_runner(["/p", "--exact", "a::b"], {ti.COMMANDS_VAR: tmp})
            self.assertEqual(sorted(p.name for p in Path(tmp).iterdir()), ["a::b.11.json", "a::b.12.json"])


# The stand-in of the fast check logs its call to the file STAND_IN_LOG names, then runs each name it is given as nextest
# does: through Cargo's runner of the platform, which the environment names, with the test program, `--exact`, the name
# and `--nocapture`. STAND_IN_TWICE names the tests a second program holds too, STAND_IN_SKIP the names it runs none of,
# STAND_IN_OTHERS the names it writes to the file `--others` names, and STAND_IN_EXIT the code it ends with.
FAST = """
import json, os, shlex, subprocess, sys
from pathlib import Path
env = os.environ
with open(env["STAND_IN_LOG"], "a") as out:
    out.write(json.dumps({"tool": "fast", "args": sys.argv[1:], "target": env.get("CARGO_TARGET_DIR"),
                          "runner": env.get(env["STAND_IN_RUNNER_VAR"]), "jobs": env.get("CARGO_BUILD_JOBS"),
                          "cwd": os.getcwd()}) + "\\n")
names = [a for a in sys.argv[sys.argv.index("--others") + 2:]]
if env.get("STAND_IN_OTHERS"):
    Path(sys.argv[sys.argv.index("--others") + 1]).write_text(env["STAND_IN_OTHERS"] + "\\n")
for name in names:
    if name in env.get("STAND_IN_SKIP", "").split():
        continue
    programs = [env["STAND_IN_PROGRAM"]] * (2 if name in env.get("STAND_IN_TWICE", "").split() else 1)
    for program in programs:
        subprocess.run(shlex.split(env[env["STAND_IN_RUNNER_VAR"]]) + [program, "--exact", name, "--nocapture"],
                       check=True)
sys.exit(int(env.get("STAND_IN_EXIT", "0")))
"""
# The test program: logs that it ran, with its arguments, and ends with the code in the file STAND_IN_EXIT_FILE names.
PROGRAM = """#!/bin/sh
echo "ran $*" >> "$STAND_IN_LOG"
exit "$(cat "$STAND_IN_EXIT_FILE" 2>/dev/null || echo 0)"
"""
NAMES = ["upper::tests::a", "upper::tests::b"]


class Checkout:
    """A checkout, a candidate holding the stand-in of the fast check, a test program, and a scratch directory."""

    def __init__(self, tmp: Path, side: str = "base", arguments: str = "tests=" + ",".join(NAMES), **extra):
        self.root, self.candidate, self.log = tmp / side, tmp / "candidate-tools", tmp / "log"
        self.root.mkdir(parents=True)
        (self.candidate / "ci").mkdir(parents=True)
        (self.candidate / "ci/fast_rust_tests.py").write_text(FAST)
        self.program = tmp / "program"
        self.program.write_text(PROGRAM)
        self.program.chmod(0o755)
        self.exit_file = tmp / "exit"
        self.pinned = tmp / "pinned"
        self.scratch = tmp / "scratch" / side
        self.rows = tmp / "rows"
        self.rows.touch()
        self.environ = dict(os.environ, MEASURE_SIDE=side, MEASURE_CANDIDATE=str(self.candidate),
                            MEASURE_SCRATCH=str(self.scratch), MEASURE_ARGUMENTS=arguments,
                            MEASURE_ROWS=str(self.rows), STAND_IN_LOG=str(self.log), STAND_IN_PROGRAM=str(self.program),
                            STAND_IN_EXIT_FILE=str(self.exit_file), STAND_IN_RUNNER_VAR=ti.RUNNER_VAR, **extra)

    def run(self, *args: str, counter=None, **environ):
        """Runs the measurement in the checkout with a stand-in counter, and returns its exit code and what it said on its
        standard error. The processors the program is held to are written to the file `pinned`."""
        err = io.StringIO()
        previous = os.getcwd()
        os.chdir(self.root)
        try:
            with mock.patch.object(ti, "perf_open", counter or counter_with(COUNT)), \
                    mock.patch.object(os, "sched_setaffinity", lambda pid, c: self.pinned.write_text(str(sorted(c))), create=True), \
                    contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
                code = ti.main(list(args), dict(self.environ, **environ))
        finally:
            os.chdir(previous)
        return code, err.getvalue()

    def calls(self) -> list:
        lines = self.log.read_text().splitlines() if self.log.exists() else []
        return [json.loads(line) for line in lines if line.startswith("{")]

    def ran(self) -> list:
        lines = self.log.read_text().splitlines() if self.log.exists() else []
        return [line for line in lines if line.startswith("ran ")]

    def written(self) -> list:
        return [tuple(line.split(",")) for line in self.rows.read_text().splitlines()]

    def prepare(self, pieces=" ".join(NAMES), **environ):
        return self.run("prepare", "--profile", "ci", MEASURE_PHASE="prepare", MEASURE_PIECES=pieces, **environ)

    def time(self, piece: str, core: str = "2", **environ):
        return self.run("time", "--profile", "ci", "--core", core, MEASURE_PHASE="time", MEASURE_PIECE=piece, **environ)


class Pieces(unittest.TestCase):
    def test_each_test_the_request_names_is_a_piece_in_the_order_given(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp))
            self.assertEqual(checkout.run("pieces", "--profile", "ci"), (0, ""))
            self.assertEqual(checkout.rows.read_text().splitlines(), NAMES)
            self.assertEqual(checkout.calls(), [], "nothing is built to say them")

    def test_a_request_that_is_refused_is_refused_before_anything_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp), arguments="tests=a,a")
            for phase in ["pieces", "prepare", "time"]:
                with self.subTest(phase=phase):
                    code, said = checkout.run(phase, "--profile", "ci", "--core", "1", MEASURE_PIECE="a",
                                                 MEASURE_PIECES="a")
                    self.assertEqual(code, 1)
                    self.assertIn("test-instructions: tests names a twice", said)
            self.assertEqual((checkout.calls(), checkout.written(), checkout.scratch.exists()), ([], [], False))


class Prepare(unittest.TestCase):
    def test_the_counter_is_tried_then_the_tests_are_built_and_run_once_through_the_runner_that_records_them(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp))
            counter = counter_with(COUNT)
            code, said = checkout.prepare(counter=counter)
            self.assertEqual((code, said), (0, ""))
            self.assertEqual(len(counter.opened), 1, "the counter is tried once, on a program that does nothing")
            [call] = checkout.calls()
            root = str(checkout.root.resolve())
            self.assertEqual(call["args"][:-2], ["--root", root, "--cargo-profile", "ci", "--profile", "ci", "--results",
                                                 call["args"][7], "--others", call["args"][9]])
            self.assertEqual(call["args"][-2:], NAMES)
            self.assertEqual(call["target"], str(checkout.scratch / "tests"))
            self.assertEqual(call["cwd"], root)
            self.assertIsNone(call["jobs"], "an untimed build uses every core")
            self.assertTrue(call["runner"].endswith("measure_test_instructions.py runner"), call["runner"])
            self.assertEqual(checkout.ran(), [f"ran --exact {name} --nocapture" for name in NAMES])
            records = sorted(p.name.rsplit(".", 2)[0] for p in (checkout.scratch / "commands").iterdir())
            self.assertEqual(records, NAMES)

    def test_a_machine_with_no_counter_is_refused_before_anything_is_built(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp))

            def none(pid):
                raise ti.Refused("the processor's counter of instructions could not be opened: Permission denied")

            code, said = checkout.prepare(counter=none)
            self.assertEqual(code, 1)
            self.assertIn("test-instructions: the processor's counter of instructions could not be opened", said)
            self.assertEqual(checkout.calls(), [])

    def test_a_program_that_does_nothing_but_fails_under_the_counter_is_refused_before_anything_is_built(self):
        with tempfile.TemporaryDirectory() as tmp:
            fails = Path(tmp) / "python"
            fails.write_text("#!/bin/sh\nexit 4\n")
            fails.chmod(0o755)
            checkout = Checkout(Path(tmp) / "work")
            with mock.patch.object(ti.sys, "executable", str(fails)):
                code, said = checkout.prepare()
            self.assertEqual(code, 1)
            self.assertIn("a program that does nothing ended with 4 under the counter", said)
            self.assertEqual(checkout.calls(), [])

    def test_a_counter_that_counts_nothing_for_a_program_that_runs_is_refused_before_anything_is_built(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp))
            code, said = checkout.prepare(counter=counter_with(0))
            self.assertEqual(code, 1)
            self.assertIn("counted nothing for a program that runs", said)
            self.assertEqual(checkout.calls(), [])

    def test_only_the_pieces_the_slice_names_are_built_and_recorded(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp))
            self.assertEqual(checkout.prepare(pieces=NAMES[1])[0], 0)
            self.assertEqual(checkout.calls()[0]["args"][-1:], NAMES[1:])
            self.assertEqual(checkout.ran(), [f"ran --exact {NAMES[1]} --nocapture"])

    def test_a_piece_the_request_does_not_name_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp))
            code, said = checkout.prepare(pieces="upper::tests::c")
            self.assertEqual(code, 1)
            self.assertIn("'upper::tests::c' is no piece of this request's", said)

    def test_a_failed_build_a_name_no_program_holds_and_a_name_with_no_command_are_refused_each_saying_why(self):
        for environ, why in [
            ({"STAND_IN_EXIT": "1"}, "fast_rust_tests.py failed with 1 in the base checkout"),
            ({"STAND_IN_OTHERS": NAMES[0]}, f"no test program of the base checkout holds {NAMES[0]}"),
            ({"STAND_IN_SKIP": NAMES[1]}, f"no command of {NAMES[1]} was recorded in the base checkout"),
            ({"STAND_IN_TWICE": NAMES[0]}, f"{NAMES[0]} was run 2 times in the base checkout"),
        ]:
            with self.subTest(environ=environ), tempfile.TemporaryDirectory() as tmp:
                code, said = Checkout(Path(tmp)).prepare(**environ)
                self.assertEqual(code, 1)
                self.assertIn(why, said)

    def test_the_commands_of_an_earlier_slice_are_not_the_commands_of_this_one(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp))
            self.assertEqual(checkout.prepare()[0], 0)
            self.assertEqual(checkout.prepare()[0], 0, "a second slice finds one command of each test, not two")
            self.assertEqual(len(list((checkout.scratch / "commands").iterdir())), 2)


class Time(unittest.TestCase):
    def prepared(self, tmp, **extra) -> Checkout:
        checkout = Checkout(Path(tmp), **extra)
        self.assertEqual(checkout.prepare()[0], 0)
        return checkout

    def test_the_recorded_command_is_run_again_under_the_counter_without_the_fast_check_and_its_millions_are_written(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = self.prepared(tmp)
            counter = counter_with(COUNT)
            before = checkout.ran()
            self.assertEqual(checkout.time(NAMES[0], counter=counter), (0, ""))
            self.assertEqual(checkout.written(), [("instructions", "7.654321")])
            self.assertEqual(checkout.ran(), before + [f"ran --exact {NAMES[0]} --nocapture"])
            self.assertEqual(len(checkout.calls()), 1, "the fast check was not started again")
            self.assertEqual(len(counter.opened), 1)

    def test_the_program_is_held_to_the_core_the_harness_gives(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = self.prepared(tmp)
            self.assertFalse(checkout.pinned.exists(), "nothing is held to a processor while it is built")
            self.assertEqual(checkout.time(NAMES[0], core="5")[0], 0)
            self.assertEqual(checkout.pinned.read_text(), "[5]")

    def test_a_test_that_fails_counts_nothing_or_is_no_piece_is_refused_saying_why(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = self.prepared(tmp)
            checkout.exit_file.write_text("3")
            code, said = checkout.time(NAMES[0])
            self.assertEqual(code, 1)
            self.assertIn(f"{NAMES[0]} ended with 3 in the base checkout", said)
            checkout.exit_file.write_text("0")
            code, said = checkout.time(NAMES[0], counter=counter_with(0))
            self.assertEqual(code, 1)
            self.assertIn("counted no instructions", said)
            code, said = checkout.time("upper::tests::c")
            self.assertEqual(code, 1)
            self.assertIn("is no piece of this request's", said)
            self.assertEqual(checkout.written(), [])

    def test_a_time_with_no_command_recorded_or_no_core_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp))
            code, said = checkout.time(NAMES[0])
            self.assertEqual(code, 1)
            self.assertIn(f"no command of {NAMES[0]} was recorded", said)
            code, said = checkout.run("time", "--profile", "ci", MEASURE_PHASE="time", MEASURE_PIECE=NAMES[0])
            self.assertEqual(code, 1)
            self.assertIn("time is given no --core", said)

    def test_what_the_harness_does_not_give_is_refused_by_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Checkout(Path(tmp))
            del checkout.environ["MEASURE_SIDE"]
            code, said = checkout.run("pieces", "--profile", "ci")
            self.assertEqual(code, 1)
            self.assertIn("the harness gave no MEASURE_SIDE", said)


if __name__ == "__main__":
    unittest.main()
