"""Keep Cargo's watch of db/migrations fresh across hosted checkouts."""

import hashlib
import json
import os
from pathlib import Path


def prepare(directory, record):
    # Cargo watches the directory itself as well as its files, even with
    # checksum freshness. The store accepts a flat directory of SQL files.
    if not directory.is_dir() or directory.is_symlink():
        record.unlink(missing_ok=True)
        return
    files = sorted(directory.iterdir())
    if any(path.is_symlink() or not path.is_file() for path in files):
        record.unlink(missing_ok=True)
        return
    names = {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in files}
    data = json.dumps(names).encode()
    if record.is_file() and record.read_bytes() == data:
        # The record predates the build that saved it. Never use paths from the cache.
        when = record.stat().st_mtime_ns
        for path in [directory, *files]:
            os.utime(path, ns=(path.stat().st_atime_ns, when), follow_symlinks=False)
        print("Reused the build time of unchanged migrations")
    else:
        record.parent.mkdir(parents=True, exist_ok=True)
        record.write_bytes(data)


if __name__ == "__main__":
    prepare(Path("db/migrations"), Path("target/migration-inputs.json"))
