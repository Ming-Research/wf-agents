"""Counts the tests of the workspace that reach a read of the files beside the flows (`flow/agents/`).

For: the work of item #948 and its reviewers, to check the counts of `research/tests-slower-since-pr699.md`
('The estimate of Part 1'). Kept with that record, and deleted with it.

Usage: python3 -I reach.py BASE_TREE CANDIDATE_TREE, each the directory that holds `crates/` as a commit has it
(`git archive COMMIT crates | tar -x -C DIR`). It prints one line for each class of tests: how many tests are in it, the
test program, the functions that held a read at the base, and the ones that hold one at the candidate.

The rule. A function is found by its name and its file. A test reaches the functions that it calls, and those they call,
among the functions of the same test program or library (`src`): a name defined in the same file; else a name defined
once in the program; else the definition whose file or module is the one the call's path names (`acts::beside`). A name
that is still ambiguous gives no edge, so a count can miss tests that an ambiguous name reaches; it cannot say how many
times a test reads. The reads are `agents::read`, `agents::from_files` and `acts::beside` at the base, and these with
`repo_flows::beside` and the readers of one file (`agents::pull_request`, `asks`, `cost`) at the candidate.
"""

import collections
import os
import re
import sys

CRATES = [
    "carry", "carry_base", "claude", "codex", "context", "engine", "flow", "web", "wf-agents", "service", "driver",
    "store", "work", "decide", "repo_flows", "repo_rules", "program", "reading", "page", "backup", "engine_log",
    "test_support",
]
CALL = re.compile(r"([A-Za-z_][A-Za-z0-9_]*)\s*(?:::<[^>(]*>)?\s*\(")
FN = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)")
KEYWORDS = {"if", "while", "for", "match", "return", "fn", "let", "loop", "Some", "Ok", "Err", "Box", "vec", "assert"}
BASE_READS = re.compile(r"\bagents::read\s*\(|\bagents::from_files\s*\(|\bacts::beside\s*\(")
CANDIDATE_READS = re.compile(
    r"\bagents::read\s*\(|\bagents::from_files\s*\(|\brepo_flows::beside\s*\(|\bagents::(?:pull_request|asks|cost)\s*\("
)
NAMED_BY_TEST = ("a_", "the_", "with_", "an_", "this_", "what_", "each_", "every_")


def blank(text):
    """The source with its comments and the insides of its strings and characters turned to spaces."""
    out, i, n = [], 0, len(text)
    while i < n:
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
        elif text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            out.append(re.sub(r"[^\n]", " ", text[i:j]))
            i = j
        elif text[i] == "r" and re.match(r'r#*"', text[i:i + 8]) and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            hashes = re.match(r'r(#*)"', text[i:]).group(1)
            end = '"' + hashes
            j = text.find(end, i + 2 + len(hashes))
            j = n if j < 0 else j + len(end)
            out.append(re.sub(r"[^\n]", " ", text[i:j]))
            i = j
        elif text[i] == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            j = min(n, j + 1)
            out.append('"' + re.sub(r"[^\n]", " ", text[i + 1:j - 1]) + '"')
            i = j
        elif text[i] == "'":
            m = re.match(r"'(\\.[^']*|[^\\'])'", text[i:i + 12])
            out.append(" " * len(m.group(0)) if m else "'")
            i += len(m.group(0)) if m else 1
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def functions(path):
    """The functions with a body in a file: name, body and whether a test attribute stands before it."""
    text = blank(open(path, encoding="utf-8", errors="replace").read())
    found = []
    for m in FN.finditer(text):
        i, depth = m.end(), 0
        while i < len(text):
            if text[i] in "([":
                depth += 1
            elif text[i] in ")]":
                depth -= 1
            elif text[i] == ";" and depth <= 0:
                i = -1
                break
            elif text[i] == "{" and depth <= 0:
                break
            i += 1
        if i < 0 or i >= len(text):
            continue
        j, d = i, 0
        while j < len(text):
            d += (text[j] == "{") - (text[j] == "}")
            if d == 0:
                break
            j += 1
        before = text[max(0, m.start() - 400):m.start()]
        attributes = before[max(before.rfind("}"), before.rfind(";"), before.rfind("{")) + 1:]
        found.append({
            "name": m.group(1), "body": text[i:j + 1], "file": path,
            "test": bool(re.search(r"#\[\s*(tokio::|sqlx::)?test\b", attributes)),
        })
    return found


def programs(root, crate):
    """The source files of a crate by test program: `src`, or `tests/<name>`."""
    base = os.path.join(root, "crates", crate)
    files = collections.defaultdict(list)
    for directory, _, names in os.walk(base):
        for name in names:
            if not name.endswith(".rs"):
                continue
            path = os.path.join(directory, name)
            parts = os.path.relpath(path, base).split("/")
            if parts[0] == "src":
                files["src"].append(path)
            elif parts[0] == "tests" and "fixtures" not in parts:
                files["tests/" + (parts[1] if len(parts) > 2 else name[:-3])].append(path)
    return files


def reached(root, crate, reads):
    """For each test of each program of a crate: the functions that hold a read and that the test reaches."""
    result = {}
    for program, files in programs(root, crate).items():
        fns = [f for path in files for f in functions(path)]
        by_name = collections.defaultdict(list)
        for k, f in enumerate(fns):
            by_name[f["name"]].append(k)
        edges = []
        for k, f in enumerate(fns):
            out = set()
            for m in CALL.finditer(f["body"]):
                name = m.group(1)
                if name in KEYWORDS or name not in by_name:
                    continue
                defined = by_name[name]
                same = [x for x in defined if fns[x]["file"] == f["file"]]
                if same:
                    out.update(same)
                    continue
                if len(defined) == 1:
                    out.update(defined)
                    continue
                qualifier = re.search(r"([A-Za-z_][A-Za-z0-9_]*)::$", f["body"][max(0, m.start(1) - 40):m.start(1)])
                if qualifier and qualifier.group(1) not in ("crate", "super", "self", "Self"):
                    named = [x for x in defined if qualifier.group(1) in os.path.relpath(fns[x]["file"], root).replace(".rs", "").split("/")]
                    if len(named) == 1:
                        out.update(named)
            out.discard(k)
            edges.append(out)
        holds = [{k} if reads.search(f["body"]) else set() for k, f in enumerate(fns)]
        reach = [set(h) for h in holds]
        changed = True
        while changed:
            changed = False
            for k in range(len(fns)):
                for e in edges[k]:
                    if not reach[e] <= reach[k]:
                        reach[k] |= reach[e]
                        changed = True
        for k, f in enumerate(fns):
            if f["test"]:
                held = sorted({fns[x]["name"] + "@" + os.path.basename(fns[x]["file"]) for x in reach[k]
                               if not fns[x]["name"].startswith(NAMED_BY_TEST)})
                result[(crate + "::" + program, os.path.relpath(f["file"], root), f["name"])] = tuple(held)
    return result


def main(base_root, candidate_root):
    base, candidate = {}, {}
    for crate in CRATES:
        base.update(reached(base_root, crate, BASE_READS))
        candidate.update(reached(candidate_root, crate, CANDIDATE_READS))
    classes = collections.Counter()
    for key, held in base.items():
        if key in candidate and (held or candidate[key]):
            classes[(key[0], held, candidate[key])] += 1
    for (program, held, now), count in sorted(classes.items(), key=lambda item: (item[0][0], -item[1])):
        print(f"{count:4} {program:20} {','.join(held)} -> {','.join(now)}")
    print(f"{len(base)} tests at the base, {len(candidate)} at the candidate")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
