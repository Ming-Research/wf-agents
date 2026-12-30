"""One Linux builder, one SSH channel. All counters come from the kernel."""
import json
import os
import select
import time


def lines(path):
    with open(path, encoding="ascii") as source:
        return source.readlines()


def pressure(kind):
    for line in lines("/proc/pressure/" + kind):
        if line.startswith("full "):
            return int(line.split("total=")[1])
    raise ValueError(kind)


def warm():
    # A transient scope may disappear between listing it and reading its events.
    def failed(error):
        if not isinstance(error, FileNotFoundError):
            raise error

    root = "/sys/fs/cgroup"
    if not os.path.isfile(root + "/cgroup.controllers"):
        return None
    try:
        for parent, dirs, _ in os.walk(root, onerror=failed):
            for name in dirs:
                if name.startswith("wf-direct-warm-") and name.endswith((".scope", ".service")):
                    try:
                        if "populated 1\n" in lines(os.path.join(parent, name, "cgroup.events")):
                            return True
                    except FileNotFoundError:
                        continue
        return False
    except OSError:
        return None


home = os.path.expanduser("~")


def disk():
    # btrfs gives its files a device number that no counter has. Ask for the mounted device's own.
    found = "", None
    for line in lines("/proc/self/mountinfo"):
        fields = line.split()
        mount, source = fields[4], fields[fields.index("-") + 2]
        inside = mount == "/" or home == mount or home.startswith(mount + "/")
        if inside and len(mount) >= len(found[0]):
            found = mount, source
    return os.stat(found[1]).st_rdev


device = disk()


def counters():
    stat = lines("/proc/stat")
    threads = sum(line.startswith("cpu") for line in stat) - 1
    cpu = list(map(int, stat[0].split()[1:9]))  # Guest time is already in user and nice.
    total = sum(cpu)
    busy = total - cpu[3] - cpu[4] - cpu[7]
    for line in lines("/proc/diskstats"):
        fields = line.split()
        if (int(fields[0]), int(fields[1])) == (os.major(device), os.minor(device)):
            return (time.monotonic_ns() // 1000, total, busy, pressure("memory"),
                    pressure("io"), int(fields[5]), int(fields[9])), threads
    raise ValueError("home device")


before, _ = counters()
due = time.monotonic() + 2
while not select.select([0], [], [], max(0, due - time.monotonic()))[0]:
    due = time.monotonic() + 2
    current, threads = counters()
    elapsed, ticks, busy, stalled, wait, read, written = [
        a - b for a, b in zip(current, before)
    ]
    before = current
    if min(busy, stalled, wait, read, written) < 0 or ticks <= 0:
        continue
    memory = {row[0]: int(row[1]) * 1024 for row in map(str.split, lines("/proc/meminfo"))}
    space = os.statvfs(home)
    load = float(lines("/proc/loadavg")[0].split()[0])
    print(json.dumps([
        threads, min(10000, busy * 10000 // ticks),
        memory["MemTotal:"] - memory["MemAvailable:"], memory["MemTotal:"],
        stalled * 100 >= elapsed, min(10000, wait * 10000 // elapsed),
        read * 512000000 // elapsed, written * 512000000 // elapsed,
        space.f_bavail * space.f_frsize, warm(), round(load * 100)
    ]), flush=True)
