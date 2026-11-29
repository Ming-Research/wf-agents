"""The hook the trials give `codex exec` (t1, t4): logs each event's standard input to the file named by its first
argument, refuses a shell command that names `forbidden-marker` or begins with `cargo build`, and after a tool gives the
code word PELICAN-7 as context.

Whom it serves: the trials t1 and t4. It goes with the other scripts of this directory.
"""

import json
import re
import sys


def main():
    raw = sys.stdin.read()
    try:
        data = json.loads(raw)
    except ValueError:
        data = {"unreadable": raw[:500]}
    with open(sys.argv[1], "a") as log:
        log.write(json.dumps(data) + "\n")
    event = data.get("hook_event_name")
    text = json.dumps(data.get("tool_input") or {})
    command = ""
    tool_input = data.get("tool_input")
    if isinstance(tool_input, dict):
        command = str(tool_input.get("command") or tool_input.get("cmd") or "")
    elif isinstance(tool_input, str):
        command = tool_input
    if event == "PreToolUse" and ("forbidden-marker" in text or re.match(r"\s*cargo build", command)):
        print(json.dumps({"hookSpecificOutput": {
            "hookEventName": "PreToolUse", "permissionDecision": "deny",
            "permissionDecisionReason": "Refused by the trial hook."}}))
    elif event == "PostToolUse":
        print(json.dumps({"hookSpecificOutput": {
            "hookEventName": "PostToolUse", "additionalContext": "The code word is PELICAN-7."}}))


main()
