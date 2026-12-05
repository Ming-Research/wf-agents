#!/usr/bin/env python3
"""Puts together `AGENTS.md` beside this script, which an architect session started in this directory reads: the
architect's rules and what it reports, the installation's settings an architect works by, the project's constitution,
the principles of its design tree and the tree's rules, and the rules every agent of the engine works by.

The architect's own files are read as they stand beside this script. What the engine gives its agents is read as the
project's main branch holds it, the branch the engine takes its flows from, so that the architect is given what the
engine's agents are given whatever this checkout is on. The settings are read from the engine serving on the loopback
address, which must be running. Run it from any directory, again whenever one of these changes."""

import argparse
import json
import subprocess
import sys
import tomllib
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE / "AGENTS.md"
# The architect's own files, in the order they are given.
OWN = [HERE / "rules.md", HERE / "notes.md"]
# The settings an architect works by, as prefixes of their names; a project's are added as its own.
SETTINGS = ["owner.", "agents.slots", "agents.work_budget_usd", "agents.levels.", "items."]
PROJECT_SETTINGS = ["main", "github.repository"]
# The architect's notebook, by its path within the directory of the installation's settings file.
NOTEBOOK = Path("architect") / "notebook.md"
# The rules of the design tree, which the engine gives every agent as words of its own (`agents/session.toml`).
TREE_RULES = "flow/agents/tree_rules.md"
# The design tree's format, which names the directory of the principles within the tree (`agents/tree.toml`).
TREE_FORMAT = "flow/agents/tree.toml"


def fail(why: str) -> None:
    sys.exit(f"assemble.py: {why}")


def run(command: list[str], cwd: Path | None = None) -> str:
    done = subprocess.run(command, cwd=cwd, capture_output=True, text=True)
    if done.returncode != 0:
        fail(f"`{' '.join(command)}` failed: {done.stderr.strip()}")
    return done.stdout


def settings(port: int) -> tuple[dict, Path]:
    # The settings by their names, and the file the engine reads them from.
    url = f"http://127.0.0.1:{port}/api/v1/settings"
    try:
        with urllib.request.urlopen(url, timeout=10) as answer:
            page = json.load(answer)
    except OSError as error:
        fail(f"the engine's settings could not be read from {url} ({error}): is the engine running?")
    if page.get("unreadable"):
        fail(f"the engine cannot read its settings file: {page['unreadable']}")
    values = {}
    # The settings of each project are under the project, not among the installation's own tables.
    tables = page["tables"] + [table for project in page.get("projects", []) for table in project["tables"]]
    for table in tables:
        for key in table["keys"]:
            written = key["written"] if key["written"] is not None else key["running"]
            if written is not None:
                values[f"{table['name']}.{key['key']}"] = tomllib.loads(f"v = {written}")["v"]
    return values, Path(page["file"])


def project_of(values: dict, root: Path) -> str:
    for name, repo in values.items():
        if name.startswith("projects.") and name.endswith(".repo") and Path(repo).resolve() == root:
            return name[len("projects.") : -len(".repo")]
    fail(f"no project of the installation has its repository at {root}")


def on_main(root: Path, ref: str, path: str) -> str:
    return run(["git", "-C", str(root), "show", f"{ref}:{path}"])


def toml_value(value) -> str:
    return json.dumps(value, ensure_ascii=False)


def named(text: str, names: list[str], values: dict) -> str:
    # Each setting the text names between backticks has its value beside its name, as the engine gives it.
    for name in dict.fromkeys(names):
        if name in values:
            text = text.replace(f"`{name}`", f"`{name}` ({values[name]})")
    return text


def architects(values: dict) -> list[str]:
    # The settings an architect works by, by their names.
    return [name for name in values if any(name.startswith(prefix) for prefix in SETTINGS)]


def installation(values: dict, project: str, settings_file: Path) -> str:
    keys = architects(values)
    keys += [f"projects.{project}.{key}" for key in PROJECT_SETTINGS if f"projects.{project}.{key}" in values]
    lines = [f"{name} = {toml_value(values[name])}" for name in keys]
    # The architect's notebook is in the directory of the settings file, as the architect's rules say.
    notebook = settings_file.parent / NOTEBOOK
    made = "" if notebook.is_file() else " It has not been made yet: the session makes it."
    return (
        f"# The installation's settings\n\nThey are read from `{settings_file}`.\n\n```toml\n"
        + "\n".join(lines)
        + f"\n```\n\nThe architect's notebook is `{notebook}`.{made}"
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--port", type=int, default=7470, help="the port the engine serves on (default 7470)")
    port = parser.parse_args().port

    root = Path(run(["git", "-C", str(HERE), "rev-parse", "--show-toplevel"]).strip()).resolve()
    values, settings_file = settings(port)
    project = project_of(values, root)
    remote = values.get(f"projects.{project}.github.remote", "origin")
    main_branch = values[f"projects.{project}.main"]
    run(["git", "-C", str(root), "fetch", "-q", remote, main_branch])
    ref = f"{remote}/{main_branch}"

    declaration = tomllib.loads(on_main(root, ref, "wf-agents.toml"))
    session = tomllib.loads(on_main(root, ref, "flow/agents/session.toml"))
    rule_sets = tomllib.loads(on_main(root, ref, "flow/agents/rules/rules.toml"))
    names = tomllib.loads(on_main(root, ref, "flow/agents/installation.toml"))["names"]
    heading = session["heading"]

    def part(path: str, text: str) -> str:
        return heading.format(path=path, text=text.strip())

    general = f"flow/agents/rules/{rule_sets['general']['file']}"
    constitution = declaration["files"]["constitution"]["path"]
    kinds = tomllib.loads(on_main(root, ref, TREE_FORMAT))["format"]["kinds"]
    principles = declaration["tree"] + next(k["dir"] for k in kinds if k["kind"] == "principle")
    listed = run(["git", "-C", str(root), "ls-tree", "-r", "--name-only", ref, principles]).split()
    own_names = names + architects(values)
    parts = [
        *(part(str(own.relative_to(root)), named(own.read_text(), own_names, values)) for own in OWN),
        installation(values, project, settings_file),
        part(constitution, on_main(root, ref, constitution)),
        *(part(path, on_main(root, ref, path)) for path in sorted(listed) if path.endswith(".md")),
        part(TREE_RULES, on_main(root, ref, TREE_RULES)),
        part(general, named(on_main(root, ref, general), names, values)),
    ]
    head = f"<!-- Made by assemble.py from {ref} and the engine's settings: run it again rather than edit this file. -->"
    OUT.write_text(head + "\n\n" + "\n\n".join(parts) + "\n")
    print(f"wrote {OUT} ({len(OUT.read_text())} characters) from {ref}")


if __name__ == "__main__":
    main()
