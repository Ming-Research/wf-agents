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


def admit(request, action):
    # Only the lock holder may read or advance this number. Keep it outside the
    # directory that remove deletes, so a late writer cannot recreate the work.
    path = "{repository}/wf-last-{installation}-{work}".format(**request)
    identity = [request["attempt"], action, request.get("call")]
    try:
        with open(path, encoding="ascii") as previous:
            last = json.load(previous)
        if identity[0] <= last[0]:
            return identity == last
    except FileNotFoundError:
        pass
    with open(path + ".new", "w", encoding="ascii") as out:
        json.dump(identity, out)
    os.replace(path + ".new", path)
    return True


def run():
    program, action, limit = sys.argv[1:]
    line = sys.stdin.buffer.readline()
    request = json.loads(line)
    signal.signal(signal.SIGHUP, signal.SIG_IGN)
    if ctypes.CDLL(None).prctl(36, 1, 0, 0, 0):  # PR_SET_CHILD_SUBREAPER
        raise OSError("cannot take in the command's descendants")
    # One byte per work. After a restart, wait for the old writer to leave.
    with open(request["repository"] + "/wf-lock", "a") as lock:
        fcntl.lockf(lock, fcntl.LOCK_EX, 1, request["work"])
        if select.select([0], [], [], 0)[0]:
            return 1
        if not admit(request, action):
            return 125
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
