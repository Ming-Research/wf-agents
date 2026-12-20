"""Run the full Rust lint for both the merge check and its fast recheck."""

import csv
import os
import runpy
import subprocess
import sys
from pathlib import Path


COMMAND = "rust-workspace-lint"


def run(*command: str) -> int:
    print(" ".join(command), flush=True)
    return subprocess.run(command).returncode


def lint(root: Path, results: Path | None) -> int:
    # Use the checked commit's page preparation and count its CPU time in the same process.
    helpers = runpy.run_path(str(root / "ci/fast_lint.py"))
    clock = helpers["Clock"]()
    # The steps that did not end well, by name: one that exited with other than 0, or that the tool could not run.
    stopped = set()

    def timed(name: str, call) -> int:
        status = 2
        try:
            with clock.piece(name):
                status = call()
            return status
        finally:
            if status:
                stopped.add(name)

    try:
        status = timed("format", lambda: run("cargo", "fmt", "--all", "--check"))
        if status:
            return status

        status = timed("page build", lambda: helpers["page_for"](root, ["page"], sys.stdout))
        if status:
            return status

        return timed(
            "clippy",
            lambda: run("cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"),
        )
    except helpers["Failure"] as why:
        print(f"{COMMAND}: {why}", file=sys.stderr)
        return 2
    finally:
        if results is not None:
            results.mkdir(parents=True, exist_ok=True)
            with (results / f"{COMMAND}.seconds.csv").open("w", encoding="utf-8", newline="") as output:
                writer = csv.writer(output, lineterminator="\n")
                writer.writerow(("command", "step", "unit", "seconds"))
                writer.writerows((COMMAND, name, "", f"{max(0.0, s):.4f}") for name, s in clock.pieces)
            # Beside it, whether each step ended well, so that the engine leaves out the seconds of one that stopped.
            with (results / f"{COMMAND}.status.csv").open("w", encoding="utf-8", newline="") as output:
                writer = csv.writer(output, lineterminator="\n")
                writer.writerow(("command", "step", "unit", "status"))
                writer.writerows(
                    (COMMAND, name, "", "failed" if name in stopped else "ok") for name, _ in clock.pieces
                )


if __name__ == "__main__":
    results = os.environ.get("LINT_RESULTS")
    sys.exit(lint(Path.cwd(), Path(results) if results else None))
