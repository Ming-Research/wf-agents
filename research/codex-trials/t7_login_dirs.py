"""t7: login directories: a session found in another directory, found through a link, and four calls at once in one
login directory (criteria.md, t7).

Whom it serves: the owner and the engineers of the Codex items. It goes with the other scripts of this directory.
Run as `CODEX_TRIAL_HOME=<A> CODEX_TRIAL_OTHER_HOME=<B> python3 -I t7_login_dirs.py <empty directory>`, or with
`--selfcheck`. B gets only ordinary calls, one at a time, with `--ephemeral`; the session file copied into it is removed
after the call. A is the directory the concurrent calls may harm.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
import strict  # noqa: E402
import t8_real_round  # noqa: E402

GROUP = "t7"
STATE = Path(tempfile.gettempdir()) / "codex-trials-t8-state.json"
LOGIN_WORDS = ("401", "refresh", "log in", "login", "token", "unauthorized", "sign")


def judge(facts, record_verdict=True):
    say = common.Says(record_verdict)
    cross = facts["cross"]
    say(GROUP, "t7.sessions_cross", "YES" if cross["exit"] == 0 and cross["message"] else "NO",
               "exit %s, message %r, cached fraction %s; the id is %s in the other directory afterwards" % (
                   cross["exit"], cross["message"], cross["fraction"], "still found" if cross["residue"] else "not found"))
    link = facts["link"]
    found = "no rollout found" not in link["text"] and bool(link["text"])
    control = "no rollout found" in facts["control"]["text"]
    say(GROUP, "t7.session_found", "YES" if found and control else ("UNKNOWN" if not control else "NO"),
        "through a link to A's sessions: %r; with no link: %r" % (link["text"][:160], facts["control"]["text"][:160]))
    c = facts["concurrent"]
    bad = [t for t in c["error_texts"] if any(w in t.lower() for w in LOGIN_WORDS)]
    clean = c["status_ok"] and not bad and c["exits"] == [0] * len(c["exits"])
    # a login is only at risk while it is refreshed; without a refresh in the calls the answer is not known
    say(GROUP, "t7.concurrent_login", "NO" if not clean else ("YES" if c["changed"] else "UNKNOWN"),
        "%d calls, exits %s; login status after: %r; login errors %s; auth.json %s (the login was last refreshed %s hours "
        "before the calls)" % (len(c["exits"]), c["exits"], c["status"], bad[:2],
                               "was rewritten, so a refresh took place" if c["changed"] else "was not rewritten: no refresh took place",
                               c.get("refresh_age_hours")))
    say(GROUP, "t7.window_source", "YES" if c["windows_read"] and all(c["windows_read"]) else "NO",
        "both windows' used_percent and resets_at in the session file of each call: %s" % c["windows_read"])
    return say.out


def window_read(record):
    s = record.get("session") or {}
    return s.get("primary_used_percent") is not None and s.get("secondary_used_percent") is not None


def main():
    if "--selfcheck" in sys.argv:
        wrong = {"cross": {"exit": 1, "message": None, "fraction": None, "residue": True},
                 "link": {"text": "no rollout found"}, "control": {"text": "no rollout found"},
                 "concurrent": {"error_texts": ["401 Unauthorized"], "status_ok": False, "exits": [1, 0],
                                "status": "Not logged in", "changed": True, "windows_read": [False]}}
        common.selfcheck("t7_login_dirs", lambda f, record_verdict: judge(f, record_verdict), [wrong])
        return
    base = common.empty_dir(sys.argv[1])
    home_a = common.home()
    home_b = common.home("CODEX_TRIAL_OTHER_HOME")
    state = json.loads(STATE.read_text())
    thread, clone = state["thread_id"], state["clone"]
    system, _, form = t8_real_round.parts()
    schema = base / "strict-form.json"
    schema.write_text(json.dumps(strict.to_strict(form)))
    summary = json.loads((common.RESULTS / "t8" / "summary.json").read_text())
    model = summary["model"]
    # the session's own model and effort, so that only the directory differs
    effort = ["-c", 'model_reasoning_effort="%s"' % summary["effort"]] if summary.get("effort") else []
    same = ["--json", "--skip-git-repo-check", "-c", 'sandbox_mode="read-only"', "-c",
            "developer_instructions=" + json.dumps(system), "-c", "project_doc_max_bytes=0", "--output-schema", str(schema)]
    previous = common.last_input({"session": common.session_facts(home_a, thread)})

    # a session made in A, copied into B and resumed there
    source = common.find_session(home_a, thread)
    target = home_b / source.relative_to(home_a)
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, target)
    try:
        record = common.run(GROUP, "cross-resume", ["exec", "resume", "--ephemeral", "--ignore-user-config", "-m", model]
                            + effort + same + [thread, "Reply with the single word OK."], home_dir=home_b, cwd=clone, timeout=300)
    finally:
        if target.exists():
            target.unlink()
    residue = subprocess.run(["grep", "-rlF", thread, str(home_b)], capture_output=True, text=True).stdout.split()
    cross = {"exit": record["exit"], "message": record["last_message"], "fraction": common.cached_fraction(record, previous),
             "residue": [Path(p).name for p in residue]}

    if "--only-cross" in sys.argv:
        facts = json.loads((common.RESULTS / GROUP / "facts.json").read_text())
        facts["cross"] = cross
        common.save(GROUP, "facts", facts)
        judge(facts)
        return

    # found through a link, in a home with no login, against the same home with no link
    linked = base / "linked-home"
    (linked).mkdir()
    os.symlink(str(home_a / "sessions"), str(linked / "sessions"))
    bare = base / "bare-home"
    bare.mkdir()
    texts = {}
    for name, h in (("link", linked), ("control", bare)):
        r = common.run(GROUP, "found-" + name, ["exec", "resume", "--ephemeral", "--ignore-user-config"] + same
                       + [thread, "hi"], home_dir=h, cwd=clone, timeout=120)
        texts[name] = {"text": " ".join(r["error_messages"] + [r["stderr"]]).strip(), "exit": r["exit"]}

    # four calls at once in A, two rounds
    digest_before = common.digest_of(home_a / "auth.json")
    age_before = common.refresh_age_hours(home_a)
    records, lock = [], threading.Lock()

    def one(round_no, i):
        work = base / ("conc-%d-%d" % (round_no, i))
        work.mkdir()
        r = common.run(GROUP, "concurrent-%d-%d" % (round_no, i),
                       ["exec", "--json", "-s", "read-only", "--skip-git-repo-check", "-C", str(work), common.one_word_prompt()],
                       home_dir=home_a, timeout=180)
        with lock:
            records.append(r)

    for round_no in range(2):
        threads = [threading.Thread(target=one, args=(round_no, i)) for i in range(4)]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
    status = subprocess.run(["codex", "login", "status"], capture_output=True, text=True, env=dict(os.environ, CODEX_HOME=str(home_a)))
    concurrent = {"exits": [r["exit"] for r in records],
                  "error_texts": [" ".join(r["error_messages"] + [r["stderr"]]) for r in records if r["exit"] != 0],
                  "status": (status.stdout + status.stderr).strip()[:80], "status_ok": status.returncode == 0,
                  "changed": common.digest_of(home_a / "auth.json") != digest_before,
                  "windows_read": [window_read(r) for r in records], "refresh_age_hours": age_before}
    facts = {"cross": cross, "link": texts["link"], "control": texts["control"], "concurrent": concurrent}
    common.save(GROUP, "facts", facts)
    judge(facts)
    common.verdict(GROUP, "t7.cache_across_accounts", "UNKNOWN",
                   "both directories are logged in to one account, so a change to another account is not shown")
    common.verdict(GROUP, "t7.login_lifetime", "UNKNOWN", "how long a login lasts cannot be seen within a work")


if __name__ == "__main__":
    main()
