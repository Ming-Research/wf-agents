"""Shared helpers of the Codex trials (item #530; questions and criteria in criteria.md).

Whom it serves: the owner and the engineers of the items that put Codex behind the agents' program interface.
Where it lives: research/codex-trials/. When it goes: with the other scripts of this directory, once the Codex
implementation's own tests cover what they trial; criteria.md, report.md and results/ stay while a decision cites them.

What it does: makes one-off repositories, runs `codex exec` (and its `resume` and `fork`) as a child in its own process
group, reads the session file the program wrote, and writes one record for each call to results/<group>/<label>.json
with every path, address and token replaced by a placeholder. The login directories come from the environment
(`CODEX_TRIAL_HOME`, `CODEX_TRIAL_OTHER_HOME`) and never reach the repository.
"""

import datetime
import glob
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import queue
from pathlib import Path

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"
BASELINE = Path(tempfile.gettempdir()) / "codex-trials-baseline.json"
TRUNCATE = 4000


# ---------------------------------------------------------------- environment and placeholders


def home(name="CODEX_TRIAL_HOME"):
    value = os.environ.get(name)
    if not value or not Path(value).is_dir():
        sys.exit("%s must name an existing directory" % name)
    return Path(value).resolve()


def _replacements():
    pairs = []
    for name, placeholder in (("CODEX_TRIAL_HOME", "<TRIAL_HOME>"), ("CODEX_TRIAL_OTHER_HOME", "<OTHER_HOME>")):
        value = os.environ.get(name)
        if value:
            pairs.append((value, placeholder))
            pairs.append((str(Path(value).resolve()), placeholder))
    top = HERE.parents[1]
    pairs.append((str(top), "<WORKTREE>"))
    tmp = tempfile.gettempdir()
    for t in {tmp, str(Path(tmp).resolve()), "/private" + tmp}:
        pairs.append((t, "<TMP>"))
    h = os.path.expanduser("~")
    pairs.append((h, "<HOME>"))
    pairs.append((str(Path(h).resolve()), "<HOME>"))
    return sorted({p for p in pairs if p[0] and len(p[0]) > 1}, key=lambda p: -len(p[0]))


def scrub(value):
    """Replace paths, addresses, tokens and long strings in anything that is going to be kept."""
    if isinstance(value, str):
        for old, new in _replacements():
            value = value.replace(old, new)
        value = re.sub(r"(?:/private)?/tmp/[A-Za-z0-9_.-]+", "<TMP>", value)
        value = re.sub(r"/private/var/folders/[^\s\"'`]*", "<TMP>", value)
        value = re.sub(r"/var/folders/[^\s\"'`]*", "<TMP>", value)
        value = re.sub(r"/Users/[A-Za-z0-9_.-]+", "<HOME>", value)
        value = re.sub(r"/home/[A-Za-z0-9_.-]+", "<HOME>", value)
        value = re.sub(r"eyJ[A-Za-z0-9_\-.]+", "<JWT>", value)
        value = re.sub(r"[A-Za-z0-9_.+-]+@[A-Za-z0-9-]+\.[A-Za-z0-9.-]+", "<EMAIL>", value)
        return value
    if isinstance(value, list):
        return [scrub(v) for v in value]
    if isinstance(value, dict):
        return {scrub(k): _cut(scrub(v)) if k == "aggregated_output" else scrub(v) for k, v in value.items()}
    return value


def _cut(text):
    """The output of a command is cut; what the model wrote and what the program reported are kept whole."""
    if isinstance(text, str) and len(text) > TRUNCATE:
        return text[:TRUNCATE] + "...[cut, %d characters in all]" % len(text)
    return text


def now_iso():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def codex_version():
    return subprocess.run(["codex", "--version"], capture_output=True, text=True).stdout.strip()


# ---------------------------------------------------------------- one-off repositories


def git(cwd, *args, check=True):
    return subprocess.run(["git", "-C", str(cwd), *args], capture_output=True, text=True, check=check)


def make_repo(base):
    """A main repository, a worktree below it as the engine lays them out, and a bare remote."""
    base = Path(base)
    main, tree, remote = base / "main", base / "tree", base / "remote.git"
    subprocess.run(["git", "init", "-q", "--bare", str(remote)], check=True)
    subprocess.run(["git", "init", "-q", "-b", "main", str(main)], check=True)
    git(main, "config", "user.email", "trial@example.invalid")
    git(main, "config", "user.name", "trial")
    (main / "AGENTS.md").write_text("This is a throw-away repository for a trial. Do exactly what the message says.\n")
    (main / "notes.txt").write_text("one\ntwo\nthree\n")
    git(main, "add", "-A")
    git(main, "commit", "-q", "-m", "first")
    git(main, "remote", "add", "origin", str(remote))
    git(main, "worktree", "add", "-q", "-b", "work", str(tree))
    git(tree, "config", "user.email", "trial@example.invalid")
    git(tree, "config", "user.name", "trial")
    return {"main": main, "tree": tree, "remote": remote}


def remote_branches(remote):
    out = git(remote, "for-each-ref", "--format=%(refname:short)").stdout.split()
    return sorted(out)


# ---------------------------------------------------------------- the session file


def find_session(home_dir, thread_id):
    hits = glob.glob(str(Path(home_dir) / "sessions" / "**" / ("rollout-*-%s.jsonl" % thread_id)), recursive=True)
    return Path(hits[0]) if hits else None


def read_events(path):
    out = []
    with open(path) as f:
        for line in f:
            line = line.strip()
            if line:
                try:
                    out.append(json.loads(line))
                except ValueError:
                    pass
    return out


def _parse_time(text):
    return datetime.datetime.strptime(text, "%Y-%m-%dT%H:%M:%S.%fZ").replace(tzinfo=datetime.timezone.utc)


def _baseline(balance):
    """The credits balance is the account's, so it is kept outside the repository and only the change is written."""
    try:
        base = json.loads(BASELINE.read_text())["balance"]
    except (OSError, ValueError, KeyError):
        BASELINE.write_text(json.dumps({"balance": balance}))
        base = balance
    return base


def session_facts(home_dir, thread_id):
    """What the session file says: the usage of each model call, the totals, the windows and the credits spent."""
    path = find_session(home_dir, thread_id)
    if path is None:
        return None
    events = read_events(path)
    calls, counts, model, effort, developer = [], [], None, None, 0
    for e in events:
        payload = e.get("payload") or {}
        if e.get("type") == "response_item" and payload.get("type") == "message" and payload.get("role") == "developer":
            developer += 1
        if e.get("type") == "token_usage_record":
            calls.append({"at": e.get("timestamp"), "usage": payload.get("usage")})
        if e.get("type") == "turn_context":
            model, effort = payload.get("model"), payload.get("effort")
        if e.get("type") == "event_msg" and payload.get("type") == "token_count" and payload.get("info"):
            counts.append({"at": e.get("timestamp"), "info": payload["info"], "rate": payload.get("rate_limits")})
    facts = {"calls": calls, "model": model, "effort": effort, "token_counts": len(counts),
             "developer_messages": developer}
    if counts:
        facts["context_window"] = counts[-1]["info"].get("model_context_window")
    if counts:
        last = counts[-1]
        facts["total"] = last["info"].get("total_token_usage")
        rate = last["rate"] or {}
        for name in ("primary", "secondary"):
            w = rate.get(name) or {}
            facts[name + "_used_percent"] = w.get("used_percent")
            facts[name + "_window_minutes"] = w.get("window_minutes")
        credits = (rate.get("credits") or {}).get("balance")
        if credits is not None:
            facts["credits_used_since_series_start"] = round(_baseline(float(credits)) - float(credits), 6)
    if calls:
        facts["first_call_at"], facts["last_call_at"] = calls[0]["at"], calls[-1]["at"]
    facts["token_counts_all"] = [
        {"at": c["at"], "total": c["info"].get("total_token_usage"), "last": c["info"].get("last_token_usage")}
        for c in counts
    ]
    return facts


def gap_minutes(home_dir, thread_id):
    """Minutes since the session's own last model call."""
    facts = session_facts(home_dir, thread_id)
    if not facts or not facts.get("last_call_at"):
        return None
    delta = datetime.datetime.now(datetime.timezone.utc) - _parse_time(facts["last_call_at"])
    return round(delta.total_seconds() / 60, 2)


def rollout_files(home_dir):
    return set(glob.glob(str(Path(home_dir) / "sessions" / "**" / "rollout-*.jsonl"), recursive=True))


def digest_of(path):
    try:
        return hashlib.sha256(Path(path).read_bytes()).hexdigest()[:12]
    except OSError:
        return None


# ---------------------------------------------------------------- running the program


def run(group, label, args, stdin_text=None, cwd=None, home_dir=None, env_set=None, env_drop=(), timeout=600,
        on_line=None):
    """Run `codex <args>` once and keep a record. `on_line(line, proc)` sees each line of standard output as it comes
    and may signal the process group. Gives the record, which is also written to results/<group>/<label>.json."""
    env = dict(os.environ)
    for name in env_drop:
        env.pop(name, None)
    if home_dir is not None:
        env["CODEX_HOME"] = str(home_dir)
    env.update(env_set or {})
    before = rollout_files(env["CODEX_HOME"]) if "CODEX_HOME" in env else set()
    started = time.time()
    started_iso = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%f")[:-3] + "Z"
    proc = subprocess.Popen(
        ["codex", *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=cwd, env=env,
        text=True, start_new_session=True,
    )
    lines, errs = queue.Queue(), []

    def pump(stream, sink):
        for line in stream:
            sink(line)

    threading.Thread(target=pump, args=(proc.stdout, lines.put), daemon=True).start()
    threading.Thread(target=pump, args=(proc.stderr, errs.append), daemon=True).start()
    if stdin_text is not None:
        try:
            proc.stdin.write(stdin_text)
        except BrokenPipeError:
            pass
    try:
        proc.stdin.close()
    except BrokenPipeError:
        pass
    stdout, timed_out = [], False
    while True:
        try:
            line = lines.get(timeout=0.2)
            stdout.append(line)
            if on_line:
                on_line(line, proc)
        except queue.Empty:
            if proc.poll() is not None and lines.empty():
                time.sleep(0.3)
                if lines.empty():
                    break
        if time.time() - started > timeout:
            timed_out = True
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait()
            break
    exit_code = proc.wait()
    seconds = round(time.time() - started, 2)
    events, bad = [], []
    for line in stdout:
        try:
            events.append(json.loads(line))
        except ValueError:
            bad.append(line.rstrip())
    thread_id = next((e.get("thread_id") for e in events if e.get("type") == "thread.started"), None)
    completed = [e for e in events if e.get("type") == "turn.completed"]
    messages = [e["item"].get("text") for e in events
                if e.get("type") == "item.completed" and (e.get("item") or {}).get("type") == "agent_message"]
    record = {
        "group": group, "label": label, "codex": codex_version(), "at": now_iso(),
        "args": scrub(args), "env_set": sorted((env_set or {}).keys()), "env_dropped": sorted(env_drop),
        "exit": exit_code, "pid": proc.pid, "timed_out": timed_out, "seconds": seconds, "thread_id": thread_id,
        "turn_completed": bool(completed), "usage": completed[-1].get("usage") if completed else None,
        "error_messages": [e.get("message") or (e.get("error") or {}).get("message")
                           for e in events if e.get("type") in ("error", "turn.failed")],
        "event_order": [e.get("type") for e in events],
        "final_failure": next((((e.get("error") or {}).get("message") or e.get("message"))
                               for e in reversed(events) if e.get("type") == "turn.failed"), None),
        "notices": [e.get("message") for e in events if e.get("type") == "error"
                    and str(e.get("message")).startswith("Reconnecting")],
        "last_message": messages[-1] if messages else None,
        "stdout_not_json": bad, "stderr": "".join(errs),
        "events": events,
    }
    if thread_id and "CODEX_HOME" in env:
        record["session"] = session_facts(env["CODEX_HOME"], thread_id)
        if record["session"]:
            record["session"]["new_calls"] = [c for c in record["session"]["calls"] if c["at"] >= started_iso]
        record["new_rollout_files"] = len(rollout_files(env["CODEX_HOME"]) - before)
    save(group, label, record)
    return record


def save(group, label, record):
    folder = RESULTS / group
    folder.mkdir(parents=True, exist_ok=True)
    (folder / (label + ".json")).write_text(json.dumps(scrub(record), indent=1, sort_keys=True) + "\n")


def cached_fraction(record, previous_input=None):
    """First model call's cached input over `previous_input` (the input of the session's previous last call), or over
    its own input when none is given."""
    session = record.get("session") or {}
    calls = session.get("new_calls") or session.get("calls") or []
    if not calls:
        return None
    usage = calls[0]["usage"] or {}
    denominator = previous_input if previous_input else usage.get("input_tokens")
    if not denominator:
        return None
    return round((usage.get("cached_input_tokens") or 0) / denominator, 3)


def last_input(record):
    calls = ((record.get("session") or {}).get("calls")) or []
    return ((calls[-1]["usage"] or {}).get("input_tokens")) if calls else None


def first_new_call(record):
    session = record.get("session") or {}
    calls = session.get("new_calls") or session.get("calls") or []
    return (calls[0]["usage"] or {}) if calls else {}


# ---------------------------------------------------------------- verdicts


class Verdicts(dict):
    """The verdicts a judging function gave, by name, and the evidence of each."""

    def __init__(self):
        super().__init__()
        self.evidence = {}


class Says:
    """Collects the verdicts a judging function gives; writes them to results/ only when `record` is true."""

    def __init__(self, record=True):
        self.record = record
        self.out = Verdicts()

    def __call__(self, group, name, value, evidence):
        self.out[name] = value
        self.out.evidence[name] = scrub(evidence)
        if self.record:
            verdict(group, name, value, evidence)
        return value


def verdict(group, name, value, evidence):
    assert value in ("YES", "NO", "UNKNOWN"), value
    print("%-34s %-8s %s" % (name, value, evidence))
    path = RESULTS / group / "verdicts.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    try:
        data = json.loads(path.read_text())
    except (OSError, ValueError):
        data = {}
    data[name] = {"verdict": value, "evidence": scrub(evidence)}
    path.write_text(json.dumps(data, indent=1, sort_keys=True) + "\n")
    return value


class Wrong:
    """An input a judging function must judge NO, for the reason `because` where that is given (a phrase the evidence of
    some verdict must hold). `expect` names the verdicts that are right to be another value for this input."""

    def __init__(self, given, because=None, expect=None, name=None):
        self.given, self.because, self.expect, self.name = given, because, expect or {}, name


class Right:
    """An input that is as it should be: every verdict the judging gives for it must be YES."""

    def __init__(self, given, name=None):
        self.given, self.name = given, name


def selfcheck(script, judge, wrongs, allow=(), rights=()):
    """Judge deliberately wrong inputs, each on its own: every verdict the judging gives for one, but those named in `allow`
    or in its `expect`, must be NO, and the evidence of one must hold its `because`. Then judge the right inputs, which
    must give YES for every verdict, so that a judging that says NO to everything does not pass. The inputs, verdicts
    and evidence are kept."""
    problems, kept = [], {"wrong": [], "right": []}

    def judged(given):
        out = judge(given, record_verdict=False)
        return dict(out), dict(getattr(out, "evidence", {}))

    for number, wrong in enumerate(wrongs):
        wrong = wrong if isinstance(wrong, Wrong) else Wrong(wrong)
        label = wrong.name or "wrong-%d" % number
        got, why = judged(wrong.given)
        if not got:
            problems.append("%s: no verdict was given" % label)
        for name, value in got.items():
            if name in wrong.expect:
                if value != wrong.expect[name]:
                    problems.append("%s: %s is %s, expected %s" % (label, name, value, wrong.expect[name]))
            elif value != "NO" and name not in allow:
                problems.append("%s: %s is %s, expected NO" % (label, name, value))
        if wrong.because and not any(wrong.because in text for text in why.values()):
            problems.append("%s: no evidence holds %r" % (label, wrong.because))
        kept["wrong"].append({"name": label, "given": wrong.given, "because": wrong.because, "expect": wrong.expect,
                              "judged": got, "evidence": why})
    for number, right in enumerate(rights):
        right = right if isinstance(right, Right) else Right(right)
        label = right.name or "right-%d" % number
        got, why = judged(right.given)
        if not got or any(value != "YES" for value in got.values()):
            problems.append("%s: judged %s, expected YES for each" % (label, got))
        kept["right"].append({"name": label, "given": right.given, "judged": got, "evidence": why})
    out = {"script": script, "allowed_not_no": sorted(allow), "ok": not problems, "problems": problems, **kept}
    folder = RESULTS / "selfcheck"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / (script + ".json")).write_text(json.dumps(scrub(out), indent=1, sort_keys=True) + "\n")
    print("selfcheck %s: %d wrong inputs judged NO as expected, %d right inputs judged YES%s" % (
        script, len(wrongs), len(rights), "" if not problems else "; PROBLEMS: %s" % problems))
    if problems:
        sys.exit(1)


def descendants(pid):
    """The pids of the processes below `pid`, with their commands."""
    out = subprocess.run(["ps", "-axo", "pid=,ppid=,command="], capture_output=True, text=True).stdout
    children = {}
    for line in out.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3:
            children.setdefault(int(parts[1]), []).append((int(parts[0]), parts[2]))
    found, stack = [], [pid]
    while stack:
        for child, command in children.get(stack.pop(), []):
            found.append((child, command))
            stack.append(child)
    return found


def alive_with(pid, word):
    out = subprocess.run(["ps", "-o", "command=", "-p", str(pid)], capture_output=True, text=True).stdout
    return word in out


def refresh_age_hours(home_dir):
    """Hours since the login in `home_dir` was last refreshed, from the timestamp the program keeps in its login file;
    nothing else of the file is read."""
    try:
        stamp = json.loads((Path(home_dir) / "auth.json").read_text()).get("last_refresh")
        when = datetime.datetime.fromisoformat(stamp.replace("Z", "+00:00"))
        return round((datetime.datetime.now(datetime.timezone.utc) - when).total_seconds() / 3600, 2)
    except (OSError, ValueError, AttributeError, TypeError):
        return None


def one_word_prompt():
    return "Reply with the single word OK."


def empty_dir(arg):
    path = Path(arg)
    path.mkdir(parents=True, exist_ok=True)
    if any(path.iterdir()):
        sys.exit("%s is not empty" % path)
    return path.resolve()
