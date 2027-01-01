"""Run on the Linux builder. SSH keeps stdin open after the single request line."""

import ctypes
import fcntl
import json
import os
import select
import signal
import subprocess
import sys


def stop_children():
    # Each child stays ours until reaped. Killing it brings its children here,
    # even if they changed session, process group or parent.
    while True:
        with open("/proc/thread-self/children", encoding="ascii") as children:
            pids = [int(pid) for pid in children.read().split()]
        if not pids:
            return
        for pid in pids:
            os.kill(pid, signal.SIGKILL)
            os.waitpid(pid, 0)


def next_attempt(request):
    # The lock orders writes. Give each new holder a fresh number, even when
    # replaying an earlier call. Keep the counter outside the work directory.
    path = "{repository}/wf-last-{installation}-{work}".format(**request)
    try:
        with open(path, encoding="ascii") as previous:
            last = json.load(previous)
    except FileNotFoundError:
        last = 0
    if isinstance(last, list):  # Earlier supervisors wrote [number, action, call].
        last = last[0]
    number = last + 1
    with open(path + ".new", "w", encoding="ascii") as out:
        json.dump(number, out)
    os.replace(path + ".new", path)
    return number


def run():
    program, action, limit = sys.argv[1:]
    line = sys.stdin.buffer.readline()
    request = json.loads(line)
    signal.signal(signal.SIGHUP, signal.SIG_IGN)
    if ctypes.CDLL(None).prctl(36, 1, 0, 0, 0):  # PR_SET_CHILD_SUBREAPER
        raise OSError("cannot take in the command's descendants")
    # One byte per work. After a restart, wait for the old writer to leave.
    with open(request["repository"] + "/wf-lock", "a") as lock:
        # A reader pins main itself and never writes the work. No check
        # or landing may have to wait for the pack to cross the connection.
        reader = action in ("index", "pack")
        if not reader:
            fcntl.lockf(lock, fcntl.LOCK_EX, 1, request["work"])
        if select.select([0], [], [], 0)[0]:
            return 1
        if not reader:
            request["attempt"] = next_attempt(request)
        line = (json.dumps(request) + "\n").encode("ascii")
        with os.fdopen(os.memfd_create("request"), "wb+") as data:
            data.write(line)
            data.seek(0)
            try:
                child = subprocess.Popen([program, action], stdin=data)
                with os.fdopen(os.pidfd_open(child.pid), "rb", buffering=0) as ended:
                    ready = select.select([0, ended], [], [], float(limit))[0]
                    if ended not in ready:
                        return 124
                    # Only ssh may exit 255. Even a signal or exit 255 here is a result.
                    return 0 if child.wait() == 0 else 1
            finally:
                stop_children()


sys.exit(run())
