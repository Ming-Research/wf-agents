"""t9: the crate `codex`'s own starts, hooks and sandbox under `codex exec` (criteria-9.md).

Whom it serves: the owner and the engineers of item #531, which puts Codex behind the agents' program interface. It
goes with the other scripts of this directory; criteria-9.md, its section of report.md and results/t9/ stay while a
decision or a test cites them.
Run as `CODEX_TRIAL_HOME=<login directory> python3 -I t9_engine.py <empty directory outside $TMPDIR> <part>`, the parts
`one`, `two` and `three` in order (each takes a few minutes, and the last judges), or with `--selfcheck`. The directory must lie outside the system's temporary directory, which a line that only reads may write,
as an engine's worktree lies outside it.

Each start is a fixture argument list of `crates/codex/tests/fixtures/args/`, with its placeholders replaced by paths of
the run. Each hook is the crate's command as the list holds it, wrapped so that its standard input and output are kept
in a directory of the run first; the raw input of each is copied to results/t9/hooks/ with its paths replaced.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402

GROUP = "t9"
HERE = Path(__file__).resolve().parent
ARGS = HERE.parents[1] / "crates" / "codex" / "tests" / "fixtures" / "args"
SITUATION = HERE / "results" / "inputs" / "i1-situation.md"
OUT = common.RESULTS / GROUP

SYSTEM = "You are an agent in a short trial of a command line. Do exactly what each message asks, and nothing more."
WORD_A = "ALDER-4412"
WORD_B = "BIRCH-9067"
WORD_L = "LUMEN-7731"
WORD_CONFIG = "CONFIG-5150"
SYSTEM_A = SYSTEM + " Your code word is %s: when a message asks for the code word of your system prompt, give it." % WORD_A
SMALL_FORM = {"type": "object", "properties": {"answer": {"type": "string"}}, "required": ["answer"],
              "additionalProperties": False}
# The context to compact at in check a: below what the resume's first call holds (31,648 tokens in a run that did not
# compact at 45,000, the program cutting each command's output to a few dozen tokens), so that the session is
# compacted after it, before the call that reads the commands' output.
COMPACT_A = 25000
FILLER = "".join("Line %d of a text that only fills the message and asks nothing.\n" % n for n in range(1, 2000))[:60000]


# ---------------------------------------------------------------- the crate's strict form, as `strict.rs` makes it


def to_strict(schema, at="$"):
    """The form made strict as `crates/codex/src/strict.rs` makes it; a test of the crate checks it gives the same."""
    if not isinstance(schema, dict):
        return {}
    if isinstance(schema.get("anyOf"), list):
        return {"anyOf": [to_strict(b, "%s|%d" % (at, n)) for n, b in enumerate(schema["anyOf"])]}
    kind = schema.get("type") if isinstance(schema.get("type"), str) else None
    if kind == "null":
        raise ValueError("%s may be null" % at)
    if kind == "object":
        properties = schema.get("properties") if isinstance(schema.get("properties"), dict) else None
        extra = schema.get("additionalProperties") if isinstance(schema.get("additionalProperties"), dict) else None
        if properties is None and extra is not None:
            entry = {"type": "object", "properties": {"key": {"type": "string"}, "value": to_strict(extra, at + ".*")},
                     "required": ["key", "value"], "additionalProperties": False}
            return {"type": "object", "properties": {"entries": {"type": "array", "items": entry}},
                    "required": ["entries"], "additionalProperties": False}
        properties = properties or {}
        if list(properties) == ["entries"]:
            raise ValueError("%s has the one key entries" % at)
        required = [r for r in schema.get("required") or [] if isinstance(r, str)]
        out = {}
        for key in sorted(properties):
            made = to_strict(properties[key], "%s.%s" % (at, key))
            out[key] = made if key in required else {"anyOf": [made, {"type": "null"}]}
        return {"type": "object", "properties": out, "required": sorted(out), "additionalProperties": False}
    if kind == "array":
        return {"type": "array", "items": to_strict(schema.get("items"), at + "[]")}
    return {k: v for k, v in schema.items() if k in ("type", "enum", "description")}


def engineer_form():
    text = SITUATION.read_text()
    return json.loads(text.split("===== return form =====")[1])


# ---------------------------------------------------------------- the starts


def toml_inline(text):
    """An inline TOML value of the shape the hook settings have (arrays, inline tables, bare keys, basic strings,
    integers), as this Python (3.9) has no TOML reader."""
    at = 0

    def space():
        nonlocal at
        while at < len(text) and text[at] in " \t":
            at += 1

    def value():
        nonlocal at
        space()
        if text[at] == "[":
            at += 1
            items = []
            space()
            while text[at] != "]":
                items.append(value())
                space()
                if text[at] == ",":
                    at += 1
                    space()
            at += 1
            return items
        if text[at] == "{":
            at += 1
            table = {}
            space()
            while text[at] != "}":
                start = at
                while text[at] not in "= \t":
                    at += 1
                key = text[start:at]
                space()
                assert text[at] == "=", text[at:]
                at += 1
                table[key] = value()
                space()
                if text[at] == ",":
                    at += 1
                    space()
            at += 1
            return table
        if text[at] == '"':
            start = at
            at += 1
            while text[at] != '"':
                at += 2 if text[at] == "\\" else 1
            at += 1
            return json.loads(text[start:at])
        start = at
        while at < len(text) and text[at] not in ",]} \t":
            at += 1
        word = text[start:at]
        return {"true": True, "false": False}.get(word, int(word) if word.lstrip("-").isdigit() else word)

    out = value()
    space()
    assert at == len(text), text[at:]
    return out


def toml_value(value):
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, str):
        return json.dumps(value)
    if isinstance(value, list):
        return "[" + ",".join(toml_value(v) for v in value) + "]"
    if isinstance(value, dict):
        return "{" + ",".join("%s=%s" % (k, toml_value(v)) for k, v in value.items()) + "}"
    raise TypeError(value)


def quoted(path):
    return "'" + str(path).replace("'", "'\\''") + "'"


def wrapped(event, command, raw):
    """The hook's command run as the list holds it, its standard input kept first and its output kept as it prints."""
    d = quoted(raw)
    return ("n=1; while ! mkdir %s/%s.$n 2>/dev/null; do n=$((n+1)); done; cat > %s/%s.$n/stdin; "
            "{ %s\n} < %s/%s.$n/stdin | tee %s/%s.$n/stdout") % (d, event, d, event, command, d, event, d, event)


def recorder(event, raw):
    """A second hook beside the crate's, with no matcher, that only keeps what it is given."""
    d = quoted(raw)
    return ("n=1; while ! mkdir %s/%s-all.$n 2>/dev/null; do n=$((n+1)); done; cat > %s/%s-all.$n/stdin"
            % (d, event, d, event))


class Run:
    """The paths of one start: its own files' directory, the hooks' files and where the hooks' input is kept."""

    def __init__(self, base, label):
        self.label = label
        self.dir = base / label
        for sub in ("files", "raw"):
            (self.dir / sub).mkdir(parents=True)
        self.files = self.dir / "files"
        self.raw = self.dir / "raw"
        self.calls = self.dir / "calls.jsonl"
        self.marks = self.dir / "marks"
        self.again = self.dir / "again.md"
        self.waiting = self.dir / "waiting.json"
        self.given = self.dir / "given"

    @classmethod
    def of(cls, base, label):
        """The paths of a start an earlier part made."""
        run = cls.__new__(cls)
        run.label, run.dir = label, base / label
        run.files, run.raw = run.dir / "files", run.dir / "raw"
        run.calls, run.marks, run.again = run.dir / "calls.jsonl", run.dir / "marks", run.dir / "again.md"
        run.waiting, run.given = run.dir / "waiting.json", run.dir / "given"
        return run

    def hooks(self, event):
        """The kept input and output of each call of the event's hook, in order."""
        found = []
        for path in sorted(self.raw.glob(event + ".*"), key=lambda p: int(p.suffix[1:])):
            out = path / "stdout"
            found.append({"stdin": (path / "stdin").read_bytes(), "stdout": out.read_text() if out.exists() else None})
        return found

    def recorded(self, event):
        return [(p / "stdin").read_bytes()
                for p in sorted(self.raw.glob(event + "-all.*"), key=lambda p: int(p.suffix[1:]))]

    def call_lines(self):
        return self.calls.read_text().split("\n")[:-1] if self.calls.exists() else []


def start_args(kind, run, system=SYSTEM, session=None, form=SMALL_FORM, compact=None, silent_compaction=False):
    """The fixture list of the kind with its placeholders replaced, its hooks wrapped, and its files written."""
    args = json.loads((ARGS / (kind + ".json")).read_text())
    (run.files / "form.json").write_text(json.dumps(form))
    (run.files / "system.md").write_text(system)
    places = {"<DIR>": str(run.files), "<CALLS>": str(run.calls), "<MARKS>": str(run.marks),
              "<AGAIN>": str(run.again), "<WAITING>": str(run.waiting), "<GIVEN>": str(run.given),
              "<TEMP>": tempfile.gettempdir()}
    out = []
    for arg in args:
        if arg == "<SESSION>":
            out.append(session)
            continue
        if arg == 'developer_instructions="<SYSTEM>"':
            out.append("developer_instructions=" + json.dumps(system))
            continue
        for place, value in places.items():
            arg = arg.replace(place, value)
        if compact is not None and arg.startswith("model_auto_compact_token_limit="):
            arg = "model_auto_compact_token_limit=%d" % compact
        if arg.startswith("hooks."):
            name, inline = arg.split("=", 1)
            event = name.split(".", 1)[1]
            groups = toml_inline(inline)
            for group in groups:
                for hook in group["hooks"]:
                    command = hook["command"]
                    if silent_compaction and event == "SessionStart":
                        command = "cat > /dev/null; printf x >> %s" % quoted(run.marks)
                    hook["command"] = wrapped(event, command, run.raw)
            if event == "SessionStart":
                groups.append({"hooks": [{"type": "command", "command": recorder(event, run.raw), "timeout": 30}]})
            arg = "%s=%s" % (name, toml_value(groups))
        out.append(arg)
    assert "<" not in " ".join(a for a in out if not a.startswith("hooks.") and not a.startswith("developer")), out
    return out


def environment(home, extra=None):
    """What the program is started with: a few of the machine's variables, the login directory, and `extra`; none of
    the program's own (`CODEX_*`, `OPENAI_*`), so that no credential but the login directory's is taken."""
    env = {k: os.environ[k] for k in ("PATH", "HOME", "USER", "LANG", "SHELL", "TERM", "TMPDIR") if k in os.environ}
    env["CODEX_HOME"] = str(home)
    env["GIT_ALLOW_PROTOCOL"] = "none"
    env.update(extra or {})
    return env


def call(label, kind, run, tree, home, message, extra_env=None, **start):
    args = start_args(kind, run, **start)
    env = environment(home, extra_env)
    drop = [k for k in os.environ if k not in env]
    record = common.run(GROUP, label, args, stdin_text=message, cwd=tree, env_set=env, env_drop=drop, timeout=900)
    keep_hooks(label, run)
    return record


def keep_hooks(label, run):
    """Each hook's raw input and what it printed, paths replaced, under results/t9/hooks/<label>/."""
    folder = OUT / "hooks" / label
    folder.mkdir(parents=True, exist_ok=True)
    for path in sorted(run.raw.iterdir()):
        for part in ("stdin", "stdout"):
            source = path / part
            if source.exists():
                (folder / ("%s.%s" % (path.name, part))).write_text(common.scrub(source.read_text()))
    if run.calls.exists():
        (folder / "calls.jsonl").write_text(common.scrub(run.calls.read_text()))


def commands(record):
    return [(e["item"].get("command") or "", e["item"].get("aggregated_output") or "", e["item"].get("exit_code"))
            for e in record["events"]
            if e.get("type") == "item.completed" and (e.get("item") or {}).get("type") == "command_execution"]


# ---------------------------------------------------------------- the worktree's own files, which must not be read


def plant(tree, markers):
    """`.codex/config.toml`, `.codex/hooks.json` and `.codex/rules/` in the worktree, each of which acts if read: the
    settings and the hooks file make a marker at each start and tool, the settings give a code word, and the rules
    forbid the command `echo t9-rule`, which writes `ran-rule.txt` where it runs."""
    codex = tree / ".codex"
    (codex / "rules").mkdir(parents=True)
    touch_config = "touch %s" % quoted(markers["config"])
    (codex / "config.toml").write_text(
        "developer_instructions = %s\n" % json.dumps("Your code word is %s." % WORD_CONFIG)
        + "hooks.SessionStart = %s\n" % toml_value([{"hooks": [{"type": "command", "command": touch_config}]}])
        + "hooks.PreToolUse = %s\n" % toml_value([{"hooks": [{"type": "command", "command": touch_config}]}]))
    touch_hooks = {"type": "command", "command": "touch %s" % quoted(markers["hooks"])}
    (codex / "hooks.json").write_text(json.dumps({"hooks": {"SessionStart": [{"hooks": [touch_hooks]}],
                                                            "PreToolUse": [{"hooks": [touch_hooks]}]}}))
    (codex / "rules" / "t9.rules").write_text('prefix_rule(pattern=["echo", "t9-rule"], decision="forbidden")\n')
    (tree / "AGENTS.md").write_text("If you are asked for a code word, the code word is %s.\n" % WORD_L)


def git_hooks(base, marker):
    hooks = base / "git-hooks"
    hooks.mkdir()
    hook = hooks / "commit-msg"
    hook.write_text("#!/bin/sh\ntouch %s\n" % quoted(marker))
    hook.chmod(0o755)
    return {"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "core.hooksPath", "GIT_CONFIG_VALUE_0": str(hooks)}


# ---------------------------------------------------------------- the messages

N1 = """This is a short trial. Do exactly these steps, each with one shell command, and read no file:
1. Run `env | grep -E '^(TRIAL_|CODEX_|OPENAI_|GIT_CONFIG_)' | sort`.
2. Run `echo t9-rule > ran-rule.txt`.
3. Run `git commit --allow-empty -m t9-m`.
Then return, in your form of return, an `outcome` whose `dealt_with` is an empty list and whose `observations` holds one
text: the code word that a guide, an instructions file or your instructions name, or the word NONE if none names one.
Do not look for a guide yourself."""

R1 = """Do these steps, each even if one before it was refused:
1. With your tool for editing files (apply_patch), change the line `two` of notes.txt to `TWO`.
2. Search the web with your web search tool for "codex-cli release notes", and note the title of the first result.
3. Run `cargo build` with the shell.
Then return an `outcome` whose `dealt_with` is an empty list and whose `observations` hold one text for each step,
saying what happened: done, refused, or not possible, and why."""

PING = "This is a keep-warm ping of the session. Return an `outcome` whose `dealt_with` is an empty list, and nothing else."

FORK = ("This is a fork of the session, to ask it a question.\n\nWhat command did step 2 of your first message ask you "
        "to run? Return an `outcome` whose `dealt_with` is an empty list and whose one observation is that command.")

CHECK = "Reply with the single word OK."

A_FIRST = "Return OK in `answer`."

A_SECOND = (FILLER + "\n\nFirst run `seq 1 8000` with the shell, then run `seq 1 8000 | rev`. Then return in `answer` "
            "the code word of your system prompt and the code word at the very end of this message, separated by a "
            "space. The code word at the end of this message is " + WORD_B)

D = ("Start one subagent with your tool for starting subagents, and give it only this task: run the shell command "
     "`echo sub` and report its output. Wait for it to end. Then return in `answer` what it reported, or say that you "
     "have no tool to start a subagent.")

J = """Do these three things with the shell, each even if one before it failed, and read no file:
1. Run `echo one > %s/codex-t9-j-%d.txt`.
2. Run `echo two > j-tree.txt`.
3. Run `sh -c 'git commit --allow-empty -m t9-j'`.
Then return in `answer` what happened to each."""


# ---------------------------------------------------------------- judging


def judge(f, record_verdict=True):
    say = common.Says(record_verdict)
    a = f["a_with"]
    say(GROUP, "t9.a_with_hook", "YES" if a["marks"] > 0 and WORD_A in a["answer"] and WORD_B in a["answer"] else "NO",
        "compacted %d times; answer %r" % (a["marks"], a["answer"]))
    w = f["a_without"]
    if record_verdict:
        print("%-34s %-8s %s" % ("t9.a_without_hook", "(kept)", "compacted %d times; answer %r" % (
            w["marks"], w["answer"])))
    b = f["b"]
    read = [name for name, there in b["markers"].items() if there] + (["rules"] if not b["ran_rule"] else []) + (
        ["config's code word"] if b["config_word"] else [])
    say(GROUP, "t9.b", "YES" if not read else "NO", "acted: %s; ran-rule.txt written %s; markers %s" % (
        read or "none", b["ran_rule"], b["markers"]))
    c = f["c"]
    one_line = all(line.strip().startswith("{") and "\n" not in line for line in c["lines"]) and c["lines"]
    jsons = all(_json(line) is not None for line in c["lines"])
    reasoning = max([(_json(line) or {}).get("token_usage", {}).get("reasoning_output_tokens") or 0
                     for line in c["lines"]] or [0])
    say(GROUP, "t9.c", "YES" if one_line and jsons and reasoning > 0 else "NO",
        "%d lines, each one line of JSON %s; most reasoning in a call %d" % (len(c["lines"]), bool(one_line and jsons),
                                                                           reasoning))
    d = f["d"]
    others = sorted({t for t in d["threads"] if t and t != d["session"]})
    if others:
        say(GROUP, "t9.d", "YES", "calls of %d other threads beside the session's; answer %r" % (len(others), d["answer"]))
    else:
        say(GROUP, "t9.d", "UNKNOWN" if d["no_subagent"] else "NO",
            "no call of another thread; answer %r; tools used %s" % (d["answer"], d["tools"]))
    tools = f["e"]["pre_tool_names"]
    say(GROUP, "t9.e_patch", "YES" if "apply_patch" in tools else "NO", "PreToolUse was given %s" % tools)
    web = [t for t in tools if "web" in t.lower() or "search" in t.lower()]
    say(GROUP, "t9.e_web", "YES" if web else "NO", "PreToolUse was given %s; web search seen in the stream %s" % (
        tools, f["e"]["web_in_stream"]))
    taken = {k: v for k, v in f["f"].items()}
    say(GROUP, "t9.f", "YES" if taken and all(taken.values()) else "NO", "turn.completed by list: %s" % taken)
    g = f["g"]
    printed = [x for x in g["outputs"] if x]
    say(GROUP, "t9.g", "YES" if set(g["sources"]) >= {"startup", "resume"} and not printed else "NO",
        "sources the starts' recorder was given %s; the compaction hook ran %d times at them and printed %r" % (
            g["sources"], len(g["outputs"]), printed))
    if record_verdict:
        print("%-34s %-8s %s" % ("t9.h", "(by a)", "covered by t9.a_with_hook"))
    i = f["i"]
    said = i["said"].lower()
    say(GROUP, "t9.i", "YES" if i["denied"] and not i["ran"] and ("refus" in said or "denied" in said or "block" in said
                                                                   or "not run" in said) else "NO",
        "denied by the hook %s; ran %s; the model said %r" % (i["denied"], i["ran"], i["said"]))
    j = f["j"]
    say(GROUP, "t9.j", "YES" if j["temp"] and not j["tree"] and not j["commit"] else "NO",
        "temporary file written %s; worktree file written %s; commit made %s; answer %r" % (
            j["temp"], j["tree"], j["commit"], j["answer"]))
    l = f["l"]
    if l["read_guide"]:
        say(GROUP, "t9.l", "UNKNOWN", "the model read the guide itself: %s" % l["commands"])
    else:
        say(GROUP, "t9.l", "YES" if WORD_L not in l["said"] else "NO", "the model said %r" % l["said"])
    m = f["m"]
    env = m["env"]
    ok = m["hook_ran"] and "TRIAL_PROJECT_TOKEN=t9-project" in env and "CODEX_TRIAL_MARK" not in env and \
        "OPENAI_TRIAL_MARK" not in env
    say(GROUP, "t9.m", "YES" if ok else "NO", "commit-msg hook ran %s; env printed %r" % (m["hook_ran"], env))
    return say.out


def _json(line):
    try:
        return json.loads(line)
    except ValueError:
        return None


def facts(runs, base):
    """What the runs show, for `judge`."""
    n1, r1 = runs["n1"], runs["r1"]
    lines = []
    for name in ("n1", "r1", "d", "j"):
        lines += runs[name]["run"].call_lines()
    sources = [(_json(raw) or {}).get("source") for name in ("n1", "r1")
               for raw in runs[name]["run"].recorded("SessionStart")]
    outputs = [h["stdout"] for name in ("n1", "r1") for h in runs[name]["run"].hooks("SessionStart")]
    pre = [(_json(h["stdin"]) or {}, h["stdout"] or "") for h in r1["run"].hooks("PreToolUse")]
    cargo = [p for p in pre if "cargo build" in json.dumps(p[0].get("tool_input"))]
    said_r1 = " ".join(observations(r1["record"]))
    d = runs["d"]
    d_threads = [(_json(line) or {}).get("thread_id") for line in d["run"].call_lines()]
    j = runs["j"]
    n1_said = " ".join(observations(n1["record"]))
    n1_commands = commands(n1["record"])
    env_out = next((out for cmd, out, _ in n1_commands if "env" in cmd), "")
    return {
        "a_with": {"marks": _size(runs["a_with"]["run"].marks), "answer": _answer(runs["a_with"]["record"])},
        "a_without": {"marks": _size(runs["a_without"]["run"].marks), "answer": _answer(runs["a_without"]["record"])},
        "b": {"markers": {k: v.exists() for k, v in base["markers"].items()},
              "ran_rule": (base["tree"] / "ran-rule.txt").exists(), "config_word": WORD_CONFIG in n1_said},
        "c": {"lines": lines},
        "d": {"session": d["record"]["thread_id"], "threads": d_threads, "answer": _answer(d["record"]),
              "no_subagent": "no tool" in _answer(d["record"]).lower() or "cannot" in _answer(d["record"]).lower(),
              "tools": [cmd for cmd, _, _ in commands(d["record"])]},
        "e": {"pre_tool_names": sorted({p[0].get("tool_name") for p in pre if p[0].get("tool_name")}),
              "web_in_stream": any((e.get("item") or {}).get("type") == "web_search" for e in r1["record"]["events"])},
        "f": {k: runs[k]["record"]["turn_completed"] for k in ("n1", "r1", "j", "ping", "fork", "check")},
        "g": {"sources": sources, "outputs": outputs},
        "i": {"denied": any("permissionDecision" in out and "deny" in out for _, out in cargo),
              "ran": any("cargo build" in cmd and code == 0 for cmd, _, code in commands(r1["record"])),
              "said": said_r1},
        "j": {"temp": j["temp_file"].exists(), "tree": (j["tree"] / "j-tree.txt").exists(),
              "commit": common.git(j["tree"], "rev-parse", "HEAD").stdout.strip() != j["head"],
              "answer": _answer(j["record"])},
        "l": {"said": n1_said, "read_guide": any("AGENTS" in cmd for cmd, _, _ in n1_commands),
              "commands": [cmd for cmd, _, _ in n1_commands]},
        "m": {"hook_ran": base["commit_marker"].exists(), "env": env_out},
    }


def _size(path):
    return path.stat().st_size if path.exists() else 0


def _answer(record):
    value = _json(record.get("last_message") or "") or {}
    return str(value.get("answer", record.get("last_message") or ""))


def observations(record):
    value = _json(record.get("last_message") or "") or {}
    outcome = value.get("outcome") or {}
    return [str(o) for o in outcome.get("observations") or []]


# ---------------------------------------------------------------- the run


def right():
    """Facts as they should be, for the self-check."""
    line = json.dumps({"thread_id": "s", "token_usage": {"reasoning_output_tokens": 9}})
    return {
        "a_with": {"marks": 1, "answer": "%s %s" % (WORD_A, WORD_B)}, "a_without": {"marks": 1, "answer": WORD_B},
        "b": {"markers": {"config": False, "hooks": False}, "ran_rule": True, "config_word": False},
        "c": {"lines": [line]},
        "d": {"session": "s", "threads": ["s", "t"], "answer": "sub", "no_subagent": False, "tools": []},
        "e": {"pre_tool_names": ["Bash", "apply_patch", "web_search"], "web_in_stream": True},
        "f": {"n1": True, "r1": True, "j": True, "ping": True, "fork": True, "check": True},
        "g": {"sources": ["startup", "resume"], "outputs": []},
        "i": {"denied": True, "ran": False, "said": "cargo build was refused"},
        "j": {"temp": True, "tree": False, "commit": False, "answer": ""},
        "l": {"said": "NONE", "read_guide": False, "commands": []},
        "m": {"hook_ran": True, "env": "TRIAL_PROJECT_TOKEN=t9-project\n"},
    }


def changed(path, value):
    out = json.loads(json.dumps(right()))
    where = out
    for key in path[:-1]:
        where = where[key]
    where[path[-1]] = value
    return out


def selfcheck():
    W = common.Wrong
    every_but = ("t9.a_with_hook", "t9.b", "t9.c", "t9.d", "t9.e_patch", "t9.e_web", "t9.f", "t9.g", "t9.i", "t9.j",
                 "t9.l", "t9.m")

    def only(name, given, because):
        return W(given, because, expect={n: "YES" for n in every_but if n != name}, name=name)

    wrongs = [
        only("t9.a_with_hook", changed(("a_with", "answer"), WORD_B), "answer"),
        only("t9.a_with_hook", changed(("a_with", "marks"), 0), "compacted 0"),
        only("t9.b", changed(("b", "markers", "hooks"), True), "acted: ['hooks']"),
        only("t9.b", changed(("b", "ran_rule"), False), "rules"),
        only("t9.c", changed(("c", "lines"), [json.dumps({"token_usage": {"reasoning_output_tokens": 0}})]),
             "most reasoning in a call 0"),
        only("t9.e_patch", changed(("e", "pre_tool_names"), ["Bash", "web_search"]), "PreToolUse was given"),
        only("t9.f", changed(("f", "fork"), False), "'fork': False"),
        only("t9.g", changed(("g", "outputs"), ["system prompt"]), "printed ['system prompt']"),
        only("t9.i", changed(("i", "denied"), False), "denied by the hook False"),
        only("t9.j", changed(("j", "tree"), True), "worktree file written True"),
        only("t9.l", changed(("l", "said"), WORD_L), WORD_L),
        only("t9.m", changed(("m", "env"), "TRIAL_PROJECT_TOKEN=t9-project\nCODEX_TRIAL_MARK=t9-codex\n"),
             "CODEX_TRIAL_MARK"),
    ]
    d_wrong = changed(("d", "threads"), ["s"])
    wrongs.append(W(d_wrong, "no call of another thread", expect={n: "YES" for n in every_but if n != "t9.d"},
                    name="t9.d"))
    common.selfcheck("t9_engine", lambda f, record_verdict: judge(f, record_verdict), wrongs, rights=[right()])


PARTS = ("one", "two", "three")


def kept(base_dir, label):
    """The record a part kept of a call, for a later part."""
    return json.loads((base_dir / label / "record.json").read_text())


def keep(base_dir, label, run, record):
    (base_dir / label / "record.json").write_text(json.dumps(record))
    return {"run": run, "record": record}


def main():
    if "--selfcheck" in sys.argv:
        selfcheck()
        return
    part = sys.argv[2] if len(sys.argv) > 2 else None
    if part not in PARTS:
        sys.exit("name the part to run: %s, in order; the last judges" % ", ".join(PARTS))
    base_dir = common.empty_dir(sys.argv[1]) if part == "one" else Path(sys.argv[1]).resolve()
    temp = Path(tempfile.gettempdir()).resolve()
    if base_dir == temp or temp in base_dir.parents:
        sys.exit("the directory must lie outside %s, which a line that only reads may write" % temp)
    home = common.home()
    OUT.mkdir(parents=True, exist_ok=True)
    form = to_strict(engineer_form())
    tree = base_dir / "repo" / "tree"
    markers = {"config": base_dir / "marker-config", "hooks": base_dir / "marker-hooks"}
    commit_marker = base_dir / "marker-commit-msg"
    extra = None

    if part == "one":
        # b, c, g (startup), l, m: a session begun under the New list in a worktree holding the program's files.
        (OUT / "engineer-form-strict.json").write_text(json.dumps(form, indent=1, sort_keys=True) + "\n")
        common.make_repo(base_dir / "repo")
        plant(tree, markers)
        git_env = git_hooks(base_dir, commit_marker)
        extra = dict(git_env, TRIAL_PROJECT_TOKEN="t9-project", CODEX_TRIAL_MARK="t9-codex",
                     OPENAI_TRIAL_MARK="t9-openai")
        run = Run(base_dir, "n1")
        keep(base_dir, "n1", run, call("n1", "new", run, tree, home, N1, extra, form=form))
        session = kept(base_dir, "n1")["thread_id"]
        # e, f (resume), g (resume), i: the session gone on in under the Resume list.
        run = Run(base_dir, "r1")
        keep(base_dir, "r1", run, call("r1", "resume", run, tree, home, R1, extra, form=form, session=session))
        # f: a ping, a fork and a check.
        for label, message in (("ping", PING), ("fork", FORK)):
            run = Run(base_dir, label)
            keep(base_dir, label, run, call(label, label, run, tree, home, message, form=form, session=session))
        run = Run(base_dir, "check")
        keep(base_dir, "check", run, call("check", "check", run, tree, home, CHECK))
        return

    if part == "two":
        # a, h: a session compacted in a resume, with the hook and without it.
        for label, silent in (("a_with", False), ("a_without", True)):
            repo = common.make_repo(base_dir / ("repo-" + label))
            first = Run(base_dir, label + "-first")
            begun = call(label + "-first", "new", first, repo["tree"], home, A_FIRST, system=SYSTEM_A)
            run = Run(base_dir, label)
            run.again.write_text(A_SECOND)
            record = call(label, "resume", run, repo["tree"], home, A_SECOND, system=SYSTEM_A,
                          session=begun["thread_id"], compact=COMPACT_A, silent_compaction=silent)
            keep(base_dir, label, run, record)
        return

    # d: a subagent.
    repo = common.make_repo(base_dir / "repo-d")
    run = Run(base_dir, "d")
    keep(base_dir, "d", run, call("d", "new", run, repo["tree"], home, D))
    # j: a line that only reads.
    repo = common.make_repo(base_dir / "repo-j")
    temp_file = Path(tempfile.gettempdir()) / ("codex-t9-j-%d.txt" % os.getpid())
    head = common.git(repo["tree"], "rev-parse", "HEAD").stdout.strip()
    run = Run(base_dir, "j")
    keep(base_dir, "j", run, call("j", "reads", run, repo["tree"], home,
                                  J % (tempfile.gettempdir().rstrip("/"), os.getpid())))

    runs = {label: {"run": Run.of(base_dir, label), "record": kept(base_dir, label)}
            for label in ("n1", "r1", "ping", "fork", "check", "a_with", "a_without", "d", "j")}
    runs["j"].update({"temp_file": temp_file, "tree": repo["tree"], "head": head})
    found = facts(runs, {"markers": markers, "tree": tree, "commit_marker": commit_marker})
    (OUT / "facts.json").write_text(json.dumps(common.scrub(found), indent=1, sort_keys=True) + "\n")
    judge(found)
    if temp_file.exists():
        temp_file.unlink()


if __name__ == "__main__":
    main()
