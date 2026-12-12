#!/usr/bin/env -S python3 -I
"""The measurement `test-instructions` (`measure/test-instructions`, which runs this command): how many instructions
each named Rust test retires in user space, in the checkout it is run in, as the fast check runs the test. It is run by
the measure workflow's harness (`ci/measure.py`), which gives it what it reads in its environment, and names nothing of
the project it runs in; `measure/test-instructions` gives what is the project's and the machine's.

    measure_test_instructions.py pieces
    measure_test_instructions.py prepare --profile NAME
    measure_test_instructions.py time --profile NAME --core N
    measure_test_instructions.py runner BINARY ARGS...

What it is asked for: `MEASURE_ARGUMENTS`, the request's text, one word `tests=NAME,NAME`: each NAME a test as the fast
check takes it (`ci/fast_rust_tests.py`), without its test program. It refuses, saying why and before it builds
anything, a word that is not `key=value`, a key other than `tests`, the key twice, no `tests`, an empty value or name, a
name of anything but identifiers joined by `::`, and a name given twice.

What it measures. Each named test is a piece, its name the piece's name, and the metric `instructions` is the
instructions its process, with every program that process started and that has ended, retires in user space, in millions.
The count is the processor's own (`perf_event_open`, the generic event of instructions, with the kernel and the
hypervisor left out), opened for the test's process after it is forked and switched on at its `exec`, so that what runs
before the test's own program, this tool's start included, is not counted. A processor with no such event, or a machine
that gives a user no counter, is refused with the error the system gives: the tool counts on a machine of x86-64 Linux
only.

`pieces` writes the names. `prepare` first opens a counter on a program that does nothing, so that a machine that has
none fails before anything is built; then builds, with the fast check (`fast_rust_tests.py`), and runs once, untimed,
the named tests, each through this tool as Cargo's runner of the machine's own platform, which records the command
nextest gave the test (its program, arguments, directory and environment) in the side's scratch directory (`MEASURE_SCRATCH`)
and runs it as it was. A test that failed, a name no test program holds, a name that two programs hold (the record could
not say which the piece is), or a name with no recorded command is refused. `time` runs the recorded command of the piece
`MEASURE_PIECE` directly, held to the processor `--core`, with no Cargo and no nextest, under the counter, and writes
`instructions,N` to `MEASURE_ROWS`; a test that fails or counts nothing is refused.

It exits with 0 when it measured, and with 1 when it refused or a tool failed, saying why.
"""

import argparse
import ctypes
import json
import os
import platform
import re
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

# The environment variable of Cargo that names the runner of the tests of x86-64 Linux, the platform this counts on.
RUNNER_VAR = "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER"
# The directory, in the environment of the build, that the runner records the commands in.
COMMANDS_VAR = "TEST_INSTRUCTIONS_COMMANDS"
# The metric the piece measures, which the declaration names.
METRIC = "instructions"
# A test as the fast check names it: identifiers joined by `::`.
TEST = re.compile(r"[A-Za-z_][A-Za-z0-9_]*(::[A-Za-z_][A-Za-z0-9_]*)*")
# How much of a failed tool's output is shown.
TAIL = 40

# `perf_event_open`'s number on x86-64 Linux, the size of the `perf_event_attr` of the kernel's fifth version (112 bytes),
# the generic hardware events' type and the event of retired instructions.
SYSCALL_PERF_EVENT_OPEN = 298
ATTR_SIZE = 112
TYPE_HARDWARE = 0
EVENT_INSTRUCTIONS = 1
# The attribute's flag bits: disabled, inherit by the programs the process starts, kernel and hypervisor left out, and
# switched on by the process's next `exec`.
FLAG_DISABLED = 1 << 0
FLAG_INHERIT = 1 << 1
FLAG_EXCLUDE_KERNEL = 1 << 5
FLAG_EXCLUDE_HV = 1 << 6
FLAG_ENABLE_ON_EXEC = 1 << 12
# The file descriptor the kernel gives is closed on an `exec`.
PERF_FLAG_FD_CLOEXEC = 1 << 3


class Refused(Exception):
    pass


def parse(text: str) -> list:
    """The names of the tests the request `text` asks for."""
    given = {}
    for word in text.split():
        key, equals, value = word.partition("=")
        if not equals:
            raise Refused(f"{word!r} is not `key=value`")
        if key != "tests":
            raise Refused(f"{key} is no key of test-instructions': tests")
        if key in given:
            raise Refused(f"{key} is given twice")
        if not value:
            raise Refused(f"{key} is given no value")
        given[key] = value
    if "tests" not in given:
        raise Refused("tests is not given: the names of the tests to count, `tests=NAME,NAME`")
    names = given["tests"].split(",")
    for name in names:
        if not name:
            raise Refused(f"tests holds an empty name: {given['tests']!r}")
        if not TEST.fullmatch(name):
            raise Refused(f"{name!r} is no test's name: identifiers joined by `::`")
    twice = sorted({name for name in names if names.count(name) > 1})
    if twice:
        raise Refused(f"tests names {', '.join(twice)} twice")
    return names


def syscall_of_libc():
    """The system call of the C library, as `perf_event_open` takes its arguments: the number, the attribute's bytes
    and four whole numbers."""
    libc = ctypes.CDLL(None, use_errno=True)

    def call(number, attr, pid, cpu, group, flags):
        buffer = (ctypes.c_char * len(attr)).from_buffer(attr)
        return libc.syscall(ctypes.c_long(number), buffer, ctypes.c_long(pid), ctypes.c_long(cpu),
                            ctypes.c_long(group), ctypes.c_long(flags))

    return call


def perf_open(pid: int, syscall=None) -> int:
    """A counter of the user-space instructions of the process `pid` and of the programs it starts, switched on at the
    process's next `exec`; its file descriptor. Refused with the error the system gives where it cannot be opened."""
    if syscall is None:
        if not (sys.platform.startswith("linux") and platform.machine() == "x86_64"):
            raise Refused(f"instructions are counted on x86-64 Linux only, not on {sys.platform} {platform.machine()}")
        syscall = syscall_of_libc()
    attr = bytearray(ATTR_SIZE)
    flags = FLAG_DISABLED | FLAG_INHERIT | FLAG_EXCLUDE_KERNEL | FLAG_EXCLUDE_HV | FLAG_ENABLE_ON_EXEC
    struct.pack_into("<IIQQQQQ", attr, 0, TYPE_HARDWARE, ATTR_SIZE, EVENT_INSTRUCTIONS, 0, 0, 0, flags)
    fd = syscall(SYSCALL_PERF_EVENT_OPEN, attr, pid, -1, -1, PERF_FLAG_FD_CLOEXEC)
    if fd < 0:
        number = ctypes.get_errno()
        try:
            paranoid = Path("/proc/sys/kernel/perf_event_paranoid").read_text(encoding="utf-8").strip()
        except OSError as why:
            paranoid = f"not readable: {why.strerror}"
        raise Refused(f"the processor's counter of instructions could not be opened: {os.strerror(number)} (error "
                      f"{number}); perf_event_paranoid is {paranoid}")
    return fd


def perf_read(fd: int) -> int:
    """What the counter `fd` counted."""
    data = os.read(fd, 8)
    if len(data) != 8:
        raise Refused(f"the counter gave {len(data)} bytes, not the 8 of a count")
    return struct.unpack("<Q", data)[0]


def count_instructions(argv: list, cwd: str, env: dict, core, out) -> tuple:
    """Runs `argv` in `cwd` with `env`, its output written to the file descriptor `out`, held to the processor `core`
    where one is given, and returns its exit code and the instructions it retired in user space.

    The program is run by a forked process that waits for the counter to be opened on it, then holds itself to the core
    and executes the program: the counter is switched on by that `exec`, so that the first program that runs under it is
    the one asked for, and nothing of this tool's own work is counted."""
    release_read, release_write = os.pipe()
    pid = os.fork()
    if pid == 0:
        status = 127
        try:
            os.close(release_write)
            if os.read(release_read, 1) == b"x":
                if core is not None:
                    os.sched_setaffinity(0, {core})
                os.dup2(os.open(os.devnull, os.O_RDONLY), 0)
                os.dup2(out, 1)
                os.dup2(out, 2)
                os.chdir(cwd)
                os.execve(argv[0], argv, env)
        except BaseException as why:
            os.write(2, f"test-instructions: {argv[0]} could not be started: {why}\n".encode())
        finally:
            os._exit(status)
    os.close(release_read)
    try:
        fd = perf_open(pid)
    except BaseException:
        os.close(release_write)
        os.waitpid(pid, 0)
        raise
    os.write(release_write, b"x")
    os.close(release_write)
    _, ended = os.waitpid(pid, 0)
    try:
        count = perf_read(fd)
    finally:
        os.close(fd)
    return os.waitstatus_to_exitcode(ended), count


def run_as_runner(argv: list, environ: dict) -> None:
    """Cargo's runner: records the command nextest gives a test, where `COMMANDS_VAR` names a directory, then runs it as
    it was. `argv` is the test's program and its arguments; a run that names no test (`--exact NAME`) records nothing."""
    directory = environ.get(COMMANDS_VAR)
    if directory and "--exact" in argv[:-1]:
        name = argv[argv.index("--exact") + 1]
        if TEST.fullmatch(name):
            record = {"argv": argv, "cwd": os.getcwd(), "env": dict(environ)}
            path = os.path.join(directory, f"{name}.{os.getpid()}.json")
            fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
            with os.fdopen(fd, "w", encoding="utf-8") as out:
                json.dump(record, out)
    os.execv(argv[0], argv)


def tail_of(file) -> str:
    """The end of what a tool wrote to the open file `file`."""
    file.seek(0)
    return "\n".join(file.read().decode("utf-8", "replace").splitlines()[-TAIL:])


class Measurement:
    def __init__(self, options, environ: dict):
        def given(name):
            value = environ.get(name)
            if not value:
                raise Refused(f"the harness gave no {name}")
            return value

        self.root = Path.cwd().resolve()
        self.side = given("MEASURE_SIDE")
        self.candidate = Path(given("MEASURE_CANDIDATE"))
        self.scratch = Path(given("MEASURE_SCRATCH"))
        self.environ = environ
        self.profile = options.profile
        self.tests = parse(environ.get("MEASURE_ARGUMENTS", ""))
        self.commands = self.scratch / "commands"

    def piece(self, name: str) -> str:
        """`name`, where it is a piece the request's text asks for; refused otherwise."""
        if name not in self.tests:
            raise Refused(f"{name!r} is no piece of this request's: it measures {', '.join(self.tests)}")
        return name

    def probe(self) -> None:
        """Counts a program that does nothing, so that a machine with no counter is refused before anything is built."""
        with tempfile.TemporaryFile() as out:
            code, count = count_instructions([sys.executable, "-I", "-c", "pass"], str(self.root), dict(self.environ),
                                             None, out.fileno())
            if code != 0:
                raise Refused(f"a program that does nothing ended with {code} under the counter: {tail_of(out)}")
        if count <= 0:
            raise Refused("the counter counted nothing for a program that runs: its instructions are not counted here")

    def build(self, names: list) -> None:
        """Builds and runs the tests `names` once, each through the runner that records its command."""
        if self.commands.exists():
            for old in self.commands.iterdir():
                old.unlink()
        self.commands.mkdir(parents=True, exist_ok=True)
        env = dict(self.environ, CARGO_TARGET_DIR=str(self.scratch / "tests"), CARGO_INCREMENTAL="1")
        env.pop("CARGO_BUILD_JOBS", None)
        env[RUNNER_VAR] = f"{sys.executable} -I {Path(__file__).resolve()} runner"
        env[COMMANDS_VAR] = str(self.commands)
        with tempfile.TemporaryDirectory(prefix="test-instructions-") as tmp:
            others = Path(tmp) / "others"
            command = [sys.executable, "-I", str(self.candidate / "ci" / "fast_rust_tests.py"), "--root",
                       str(self.root), "--cargo-profile", self.profile, "--profile", self.profile, "--results",
                       str(Path(tmp) / "results"), "--others", str(others)] + names
            done = subprocess.run(command, cwd=self.root, env=env, stdin=subprocess.DEVNULL, capture_output=True,
                                  text=True)
            print(done.stdout + done.stderr, end="", flush=True)
            if done.returncode != 0:
                tail = "\n".join((done.stdout + done.stderr).splitlines()[-TAIL:])
                raise Refused(f"fast_rust_tests.py failed with {done.returncode} in the {self.side} checkout; the end "
                              f"of its output:\n{tail}")
            unheld = others.read_text(encoding="utf-8").split() if others.exists() else []
            if unheld:
                raise Refused(f"no test program of the {self.side} checkout holds {', '.join(unheld)}: nothing would "
                              "be counted for it")

    def recorded(self, name: str) -> dict:
        """The command nextest gave the test `name`; refused where none or more than one was recorded."""
        found = sorted(self.commands.glob(f"{name}.*.json")) if self.commands.is_dir() else []
        if not found:
            raise Refused(f"no command of {name} was recorded in the {self.side} checkout: the runner was not given "
                          "the test")
        if len(found) > 1:
            raise Refused(f"{name} was run {len(found)} times in the {self.side} checkout, once by each test program "
                          "that holds it: the piece does not say which to count")
        return json.loads(found[0].read_text(encoding="utf-8"))

    def prepare(self, names: list) -> None:
        self.scratch.mkdir(parents=True, exist_ok=True)
        self.probe()
        self.build(names)
        for name in names:
            self.recorded(name)
        if self.side == "candidate":
            cmd = self.recorded("store::round_trip::a_write_said_to_a_cell_loads_back_said_to_it")
            # CI strips symbols. Search the disassembly for the unique bound and loop body.
            with tempfile.TemporaryFile(mode="w+t", encoding="utf-8") as out:
                subprocess.run(["objdump", "-d", "--no-show-raw-insn", "--section=.text", cmd["argv"][0]],
                               stdout=out, check=True)
                out.seek(0)
                bodies = []
                instruction = re.compile(r"^ *([0-9a-f]+):[ 	]+([a-z]+)[ 	]*(.*)$")
                recent = []
                for line in out:
                    match = instruction.match(line)
                    if not match:
                        continue
                    recent.append(match.groups())
                    recent = recent[-6:]
                    if len(recent) != 6 or "$0x17d7840,%rax" not in recent[0][2]:
                        continue
                    ops = [row[1] for row in recent]
                    if ops[0] in ("mov", "movabs") and ops[1:] == ["dec", "nop", "nop", "jne", "ret"]:
                        if recent[1][2] == "%rax" and recent[4][2].split()[0] == recent[1][0]:
                            bodies.append(tuple(recent[1:5]))
            if len(bodies) != 1:
                raise Refused(f"objdump found {len(bodies)} copies of the calibration loop")
            count = 25_000_000 * len(bodies[0])
            (self.scratch / "loop_prediction").write_text(str(count))
        subprocess.run(
            ["cc", "-x", "assembler", "-nostdlib", "-static", "-o", str(self.scratch / "exit-only"), "-"],
            input=".global _start\n.text\n_start: xor %edi, %edi\nmov $60, %eax\nsyscall\n",
            text=True,
            check=True,
        )

    def time(self, piece: str, core: int) -> list:
        """The metrics of `piece`, as (metric, value), where the value is millions of instructions."""
        record = self.recorded(piece)
        def sample(argv):
            started = time.monotonic()
            with tempfile.TemporaryFile() as out:
                code, count = count_instructions(argv, record["cwd"], record["env"], core, out.fileno())
                if code != 0 or count <= 0:
                    raise Refused(f"{piece}: {argv[0]} ended with {code}, counted {count}: {tail_of(out)}")
            return count / 1e6, time.monotonic() - started

        count, took = sample(record["argv"])
        repeat, repeat_took = sample(record["argv"])
        exit_only, _ = sample([str(self.scratch / "exit-only")])
        python, _ = sample([sys.executable, "-I", "-c", "pass"])
        predicted = self.scratch / "loop_prediction"
        loop = int(predicted.read_text()) / 1e6 if predicted.exists() else 0
        return [(METRIC, count), ("repeat", repeat), ("count_seconds", took), ("repeat_seconds", repeat_took),
                ("exit_only", exit_only), ("python_start", python), ("loop_prediction", loop)]


def main(argv=None, environ=None) -> int:
    argv = sys.argv[1:] if argv is None else argv
    environ = dict(os.environ if environ is None else environ)
    if argv[:1] == ["runner"]:
        run_as_runner(argv[1:], environ)
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("phase", choices=["pieces", "prepare", "time"])
    parser.add_argument("--profile", required=True, help="the Cargo profile, and nextest's, the fast check uses")
    parser.add_argument("--core", type=int, help="the processor the counted program is held to")
    options = parser.parse_args(argv)

    def given(name):
        value = environ.get(name)
        if not value:
            raise Refused(f"the harness gave no {name}")
        return value

    try:
        measurement = Measurement(options, environ)
        if options.phase == "pieces":
            written = measurement.tests
        elif options.phase == "prepare":
            measurement.prepare([measurement.piece(name) for name in given("MEASURE_PIECES").split()])
            return 0
        else:
            if options.core is None:
                raise Refused("time is given no --core")
            piece = measurement.piece(given("MEASURE_PIECE"))
            written = [f"{metric},{value!r}" for metric, value in measurement.time(piece, options.core)]
        with open(given("MEASURE_ROWS"), "a", encoding="utf-8") as out:
            out.writelines(f"{line}\n" for line in written)
        return 0
    except Refused as why:
        print(f"test-instructions: {why}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
