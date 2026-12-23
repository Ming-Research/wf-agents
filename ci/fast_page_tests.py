#!/usr/bin/env -S python3 -I
"""Answers one request of a fast check for the tests of a web page tested with Vitest: given the names of some tests,
it finds the test file of each by reading the sources, runs only those files with only the named tests and the tests
before each of them in its file selected, writes what became of each test as JUnit XML, and says where its time went. It carries out principles 1 and 8 of
`docs/fast-checks.md` for the page, as `ci/fast_rust_tests.py` does for the Rust tests. It names nothing of the
project it runs in: it reads Vitest's own conventions, and Vitest's configuration decides the rest.

    fast_page_tests.py --results DIR [--tests FILE] [--also FILE] [--root DIR] [NAME ...]
    fast_page_tests.py --list [--against FILE] [--root DIR]

    --tests FILE      the names of the tests, one a line; `-` reads them from the standard input
    --also FILE       a file of names, one a line, of tests the project runs beside any request that names a page
                      test: they are run, and reported, where at least one name given is a test of the page, and not
                      otherwise; a name given that is also here runs once. A name here that no page test has is a
                      fault of the file and stops the tool
    --results DIR     the directory the JUnit file `page.xml` (and `page-not-found.xml`) is written to; it is made where
                      missing, and must hold neither already
    --root DIR        the directory Vitest runs in, which holds its configuration and `node_modules/vitest`; by
                      default the nearest directory from the current one up that holds `node_modules/vitest`
    --list            prints every test the sources hold, with its file, the kind of its name and the name, and runs
                      nothing
    --against FILE    with --list: reads the JUnit a Vitest run wrote (`--reporter=junit`) and says how each test of it
                      is found in the sources, and which it does not find, exiting with 1 where it misses one

How a name is found (principle 8). A test is named as Vitest names it: the titles of its describes, from the outermost,
and its own title, joined by ` > `. The tool reads every test file, as Vitest's default `include` finds them (a file
named `*.test.*` or `*.spec.*`, of `.js`, `.ts`, `.jsx` or `.tsx`, with `.c` or `.m` before the extension or not),
outside `node_modules` and `.git`. In each it finds the calls of `describe`, `suite`, `it` and `test`, with their
modifiers (`.skip`, `.only`, `.each(...)`, `.skipIf(...)` and the others), the names a file imports them under from
`vitest`, and the tests `test.extend` makes; a name the file declares itself or imports from another module is not
Vitest's. Each call's first argument is its title, and the describe calls a test call stands in are its describes. The
reading steps over comments, strings, template literals, regular expressions and, in a `.jsx` or `.tsx` file, JSX.
Each test then has a name, or a pattern of names where the name is built as the tests run:

- A title written as a string, or as strings joined by `+`, is matched as it is written, escapes read.
- A template literal with `${...}` in it: what each `${...}` gives may be any text.
- A title of `.each` or `.for`: each `%s`, `%d`, `%i`, `%f`, `%j`, `%o`, `%O`, `%c`, `%#` and `%$`, and each `$name`,
  may be any text, and `%%` is `%`.
- A title of any other form, such as a variable: any text.
- A call inside a function that is not a describe's own (a function declared and called elsewhere, or one given to
  `forEach`): the describes above the function are not known, so any describes may stand before the ones inside it.

A name that a test of a file has as written, or that a test's pattern matches, has that file. A name no test of any file
has or matches is said, and nothing is run or written for it: the engine reads a name with no result as one that no test
has. The tool also looks, among the names the sources write out in full, for the closest to it, up to 3
(`near_names`), and writes them with the name to `page-not-found.xml`, as the root element's properties: `unfound` with
the name as its value, then one `near` with a test's name as its value for each test found. The engine says them to
whoever asked for the name. A name that has an `unfound` and no `near` after it is one the sources hold nothing close to.
What the reading cannot see: a test whose call is in a file that is not a test file (a helper the test file
imports), a call through another name than those above, and a project whose `include` names files outside Vitest's
default pattern, or a type parameter list that does not begin `<T,` or `<T extends` in a `.tsx` file. A JSX element
left open at the end of a file is a fault it says. `--list --against` shows what it misses.

How the tests are run (principle 1). One run of Vitest, from `node_modules/vitest/vitest.mjs`, is given the files that
hold the names, and selects by `--testNamePattern` the named tests and, for each named test, the tests of its file whose
calls stand before its call in the source: Vitest matches the pattern against a test's titles joined by a space, so a
test whose titles join to the same words as a selected one runs as well, and a test before it whose name is built as the
tests run, or that a named test is an instance of, is selected by the pattern of its name, which may select tests after
the named one too. Vitest runs the tests
of a file in the order of the file, in one process, and the first test of the process pays for the file's start: the
same test read 219 to 358 ms run alone and 72 ms in its place in its file (`research/page-test-position-measured.md`).
The engine judges the time of a test new to the project against the project's limit by what this tool reads, so each
named test runs where it ran in the whole check. The tests before it are reported as Vitest reports them, and the
engine says of a test that was not named only what did not pass. The tests run beside a request (`--also`) are not
named tests: they run alone, and no test before them is selected. Vitest's configuration puts each file in its project,
and Vitest starts the browser only for a file of a browser project. Vitest takes a file's path as a part of a path, so a
test file whose path holds the path of another runs too, its tests unselected.

What it writes. Vitest's JUnit reporter writes `DIR/page.xml`: each file is a test suite named by its path from the
root, and each test a test case named as above, the tests not selected as skipped. A file that did not load, which
Vitest writes as a test case named by the file, is written instead as a test suite with no test case and an error, as
a unit not built is written, so that the engine says of its named tests that they were not built rather than that no
test has them. Where Vitest wrote no file, each file given to it is written so, with how Vitest ended. Where nothing
ran, `page.xml` holds `<testsuites/>`.

How the time is counted. Every time is single-thread seconds, the processor time of the tool and of everything it
started. On Linux the tool takes in the processes its programs leave behind (`PR_SET_CHILD_SUBREAPER`): the browser
leaves some as it closes, and their time would be lost. Each Node process records its own processor time as it ends,
by a module the tool gives Node to load first (`NODE_OPTIONS=--require`); one that Vitest stops with SIGTERM records it
then, and still ends by that signal. The pieces: finding the tests (the tool's own time until Vitest starts); Vitest's
own work (its main process: starting, reading the configuration, transforming the files, reporting, and driving the
browser); the test processes (loading the test files and running the tests in Node); other programs, as the browser
and esbuild, which Vite starts to transform the files (what is left); and the tool's own work after the finding.

The seconds file. Besides `page.xml` the tool writes `DIR/page.seconds.csv`, which the engine reads to judge each step by
the history of the same step: the header `command,step,unit,seconds`, then a row, with no unit, for each piece of the
time that does not depend on which tests were named: `finding`, `vitest`, `rest` and `own`, a piece that did not run
having none. The piece of the test processes is not in it; each test's own time is in the JUnit.

The status file. Beside it the tool writes `DIR/page.status.csv`, with the header `command,step,unit,status` and a row for
each row of the seconds file, saying whether the step ended well: `ok`, or `failed` where it stopped or exited otherwise.
`finding` always ended well; the other steps ended well where Vitest ended with 0 and every file loaded. The engine counts
the seconds of a step the file says ended well even where the job failed, and leaves out those of a step that did not.

Why not Vitest alone: `vitest list` loads every test file to list its tests, which principle 8 rules out, and Vitest
says its time as wall-clock time.

It exits with 0 when every test asked for ran, every test that ran passed and every file given to Vitest loaded, with 1
when a test failed, one asked for was skipped or not run, or a file did not load, and with 2 when it could not run, saying why. It needs Python 3, Node, and the page's dependencies
installed, with the browser a browser project uses.
"""

import argparse
import bisect
import ctypes
import json
import os
import re
import resource
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
from pathlib import Path

# Vitest's default `include`: `**/*.{test,spec}.?(c|m)[jt]s?(x)`; and its default `exclude`.
TEST_FILE = re.compile(r".+\.(?:test|spec)\.[cm]?[jt]sx?")
SKIPPED_DIRECTORIES = {"node_modules", ".git"}
# The names Vitest gives its functions of tests, and the modifiers they take.
DESCRIBES = {"describe", "suite"}
TESTS = {"it", "test"}
MODIFIERS = {"skip", "only", "todo", "concurrent", "sequential", "fails", "shuffle", "each", "for", "skipIf", "runIf"}
# The modifiers that take arguments of their own before the call's.
WITH_ARGUMENTS = {"each", "for", "skipIf", "runIf"}
# The words after which a `/` begins a regular expression and a `<` may begin JSX, as after an operator.
KEYWORDS_BEFORE_A_VALUE = {
    "return", "typeof", "instanceof", "in", "of", "new", "delete", "void", "throw", "case", "do", "else", "yield",
    "await", "extends",
}
# The words before `(...) {` whose block is no function's body.
CONTROL = {"if", "for", "while", "switch", "catch", "with", "return", "await", "typeof", "in", "of", "else"}
# The name of the variable the module Node loads first writes its record to.
LOG_VAR = "FAST_PAGE_TESTS_LOG"
PR_SET_CHILD_SUBREAPER = 36


class Failure(Exception):
    """Why the tool could not answer the request, said as it is printed."""


# ---- Reading the sources ---------------------------------------------------------------------------------------------

# What the reader stops at in code, after white space and comments. A `word` is an identifier, a number or a keyword
# with the member accesses that follow it, such as `it.each` or `a.b.c`.
CODE = re.compile(
    r"""
    (?:\s+|//[^\n]*|/\*[\s\S]*?(?:\*/|\Z))*
    (?:
      (?P<word>[\w$\u0080-\uffff.]+)
    | (?P<string>'(?:[^'\\\n]|\\[\s\S])*'|"(?:[^"\\\n]|\\[\s\S])*")
    | (?P<tick>`)
    | (?P<arrow>=>)
    | (?P<punct>[(){}\[\],;])
    | (?P<slash>/)
    | (?P<lt><)
    | (?P<op>[^\s\w$\u0080-\uffff.'"`(){}\[\],;/<=]+|[='"])
    )?
    """,
    re.VERBOSE,
)
REGEX_BODY = re.compile(r"/(?:[^/\\\[\n]|\\.|\[(?:[^\]\\\n]|\\.)*\])+/[A-Za-z]*")
TEMPLATE_TEXT = re.compile(r"(?:[^`\\$]|\\[\s\S]|\$(?!\{))*")
JSX_START = re.compile(r"[\w$\u0080-\uffff>]")
JSX_NAME = re.compile(r"[\w$\u0080-\uffff][\w$\u0080-\uffff.:\-]*")
JSX_TEXT = re.compile(r"[^<{]*")
# A list of type parameters of a generic arrow function, which in a `.tsx` file begins as `<T,` or `<T extends`.
TYPE_PARAMETERS = re.compile(r"<\s*(?:const\s+)?[\w$\u0080-\uffff]+\s*(?:,|extends(?![\w$-])(?!\s*=))")
# A generic signature in a type, `<T>(`, as a function type or a call signature: nothing tells it from the start of an
# element whose text begins with `(`, but that an element is closed: it is read as one only where `</T` follows.
TYPE_SIGNATURE = re.compile(r"<\s*(?:const\s+)?([\w$\u0080-\uffff]+)\s*>\s*\(")
# White space and comments, which may stand between the parts of a JSX tag.
TRIVIA = re.compile(r"(?:\s+|//[^\n]*|/\*[\s\S]*?(?:\*/|\Z))*")
ESCAPE = re.compile(r"\\(u\{[0-9A-Fa-f]+\}|u[0-9A-Fa-f]{4}|x[0-9A-Fa-f]{2}|\r\n|[\s\S])")
SIMPLE_ESCAPES = {"n": "\n", "t": "\t", "r": "\r", "b": "\b", "f": "\f", "v": "\v", "0": "\0"}


def cook(raw: str) -> str:
    """The text a string or a template's part gives, its escapes read."""

    def one(match):
        e = match.group(1)
        if e[0] == "u" and len(e) > 1:
            return chr(int(e[2:-1] if e[1] == "{" else e[1:], 16))
        if e[0] == "x" and len(e) == 3:
            return chr(int(e[1:], 16))
        if e in ("\n", "\r\n", "\r", "\u2028", "\u2029"):
            return ""
        return SIMPLE_ESCAPES.get(e, e)

    return ESCAPE.sub(one, raw)


class Unclosed(Exception):
    """A JSX element that reaches the end of its file unclosed, or that another element's closing tag closes: the reader
    took something for JSX that is not, and would take every test after it for text. It holds where the element
    begins."""


class Token:
    """A token the reader keeps: `word`, `string` (its text), `template` (the texts between its `${...}`), `arrow`,
    `punct`, `op`, or `value` (a regular expression or JSX), with where it begins."""

    __slots__ = ("kind", "value", "pos")

    def __init__(self, kind, value, pos):
        self.kind, self.value, self.pos = kind, value, pos


class Lexer:
    """Reads one file's code into tokens; `tsx` says whether JSX may stand where a value does."""

    def __init__(self, text: str, tsx: bool):
        self.text, self.tsx = text, tsx

    def code(self, pos: int, tokens, until_brace: bool) -> int:
        """Reads code from `pos`, appending its tokens to `tokens` where it is a list, until the text ends or, where
        `until_brace`, until the `}` that closes the code; returns where it stopped, after that `}`."""
        text, depth = self.text, 0
        value_before = False  # whether the token before was a value, after which `/` divides and `<` compares
        while True:
            m = CODE.match(text, pos)
            kind = m.lastgroup
            if kind is None:
                return len(text)
            start, pos = m.start(kind), m.end()
            if kind == "word":
                word = m.group(kind)
                value_before = not (word in KEYWORDS_BEFORE_A_VALUE or word.endswith("."))
                if tokens is not None:
                    tokens.append(Token("word", word, start))
            elif kind == "string":
                value_before = True
                if tokens is not None:
                    tokens.append(Token("string", cook(m.group(kind)[1:-1]), start))
            elif kind == "tick":
                pos, parts = self.template(pos)
                value_before = True
                if tokens is not None:
                    tokens.append(Token("template", parts, start))
            elif kind == "slash" and not value_before and (r := REGEX_BODY.match(text, start)):
                pos, value_before = r.end(), True
                if tokens is not None:
                    tokens.append(Token("value", "regex", start))
            elif (kind == "lt" and self.tsx and not value_before and JSX_START.match(text, pos)
                  and not TYPE_PARAMETERS.match(text, start)):
                signature, end = TYPE_SIGNATURE.match(text, start), None
                # A signature is not tried as an element with no closing tag to find: each try reads to the end of the
                # file and the signatures within it are tried again, which doubles the time with each one.
                if not signature or self.closed_after(signature[1], pos):
                    try:
                        end = self.jsx(start)
                    except Unclosed:
                        if not signature:
                            raise
                value_before = end is not None
                if end is not None:
                    pos = end
                if tokens is not None:
                    tokens.append(Token("value", "jsx", start) if end is not None else Token("op", "<", start))
            elif kind == "punct":
                p = m.group(kind)
                if p == "{":
                    depth += 1
                elif p == "}":
                    if until_brace and depth == 0:
                        return pos
                    depth -= 1
                value_before = p in ")]"
                if tokens is not None:
                    tokens.append(Token("punct", p, start))
            else:
                value_before = False
                if tokens is not None:
                    tokens.append(Token("arrow" if kind == "arrow" else "op", m.group(kind), start))

    def template(self, pos: int) -> tuple:
        """Reads a template literal from after its first backtick: where it ends, and its parts, the text between the
        `${...}`, each read."""
        text, parts = self.text, []
        while True:
            end = TEMPLATE_TEXT.match(text, pos).end()
            parts.append(cook(text[pos:end]))
            if end >= len(text):
                return len(text), parts
            if text[end] == "`":
                return end + 1, parts
            pos = self.code(end + 2, None, True)

    def closed_after(self, name: str, pos: int) -> bool:
        """Whether a closing tag of this name stands after `pos`."""
        closing = r"<\s*/" + TRIVIA.pattern + re.escape(name) + r"(?![\w$\u0080-\uffff.:\-])"
        return re.compile(closing).search(self.text, pos) is not None

    def type_arguments(self, pos: int) -> int:
        """Reads the type arguments of a tag's name from their `<`, and returns where they end."""
        depth = 0
        while True:
            m = CODE.match(self.text, pos)
            kind = m.lastgroup
            if kind is None:
                return len(self.text)
            start, pos = m.start(kind), m.end()
            if kind == "lt":
                depth += 1
            elif kind == "tick":
                pos, _ = self.template(pos)
            elif kind == "op":
                for at, c in enumerate(m[kind], start):
                    if c == ">":
                        depth -= 1
                        if depth == 0:
                            return at + 1

    def jsx(self, pos: int) -> int:
        """Reads a JSX element from its `<`, and returns where it ends."""
        text, begins = self.text, pos
        pos = TRIVIA.match(text, pos + 1).end()
        if text.startswith(">", pos):
            return self.children(pos + 1, begins, "")
        name = JSX_NAME.match(text, pos)
        if not name:
            return pos
        pos = TRIVIA.match(text, name.end()).end()
        if text.startswith("<", pos):
            pos = self.type_arguments(pos)
        while pos < len(text):
            pos = TRIVIA.match(text, pos).end()
            if text.startswith("/>", pos):
                return pos + 2
            c = text[pos : pos + 1]
            if c == ">":
                return self.children(pos + 1, begins, name.group())
            if c == "{":
                pos = self.code(pos + 1, None, True)
                continue
            attribute = JSX_NAME.match(text, pos)
            if not attribute:
                return pos + 1
            pos = TRIVIA.match(text, attribute.end()).end()
            if not text.startswith("=", pos):
                continue
            pos = TRIVIA.match(text, pos + 1).end()
            c = text[pos : pos + 1]
            if c in ("'", '"'):
                close = text.find(c, pos + 1)
                pos = len(text) if close < 0 else close + 1
            elif c == "{":
                pos = self.code(pos + 1, None, True)
            elif c == "<":
                pos = self.jsx(pos)
        raise Unclosed(begins)

    def children(self, pos: int, begins: int, name: str) -> int:
        """Reads the children of the JSX element of this name, up to and with its closing tag; returns where they
        end."""
        text = self.text
        while True:
            pos = JSX_TEXT.match(text, pos).end()
            if pos >= len(text):
                raise Unclosed(begins)
            if text[pos] == "{":
                pos = self.code(pos + 1, None, True)
                continue
            after = TRIVIA.match(text, pos + 1).end()
            if text.startswith("/", after):
                close = TRIVIA.match(text, after + 1).end()
                closing = JSX_NAME.match(text, close)
                if closing:
                    close = TRIVIA.match(text, closing.end()).end()
                if not text.startswith(">", close) or (closing[0] if closing else "") != name:
                    raise Unclosed(begins)
                return close + 1
            pos = self.jsx(pos)


def tokens_of(text: str, tsx: bool) -> list:
    tokens = []
    Lexer(text, tsx).code(0, tokens, False)
    return tokens


# A piece of a title: a text as written, or ANY, which stands for any text.
ANY = None
FORMAT = re.compile(r"%%|%[sdifjoOc#$]|\$[A-Za-z_$][\w$.]*")
# How a name is built, from the plainest: as written; or as the tests run, by `${...}`, by `.each`, by an expression,
# or by where the call is.
KINDS = ("written", "template", "each", "expression", "place")


def formatted(text: str) -> list:
    """The pieces of a title of `.each` or `.for`: each format and `$name` stands for any text, `%%` for `%`."""
    pieces, last = [], 0
    for m in FORMAT.finditer(text):
        pieces.append(text[last : m.start()])
        pieces.append("%" if m.group() == "%%" else ANY)
        last = m.end()
    pieces.append(text[last:])
    return pieces


def title_of(tokens: list, each: bool) -> tuple:
    """The pieces of a title from the tokens of a call's first argument, and how the title is built."""
    pieces, kind, operand = [], "written", True
    for t in tokens:
        if operand and t.kind == "string":
            pieces += formatted(t.value) if each else [t.value]
        elif operand and t.kind == "template":
            for i, part in enumerate(t.value):
                if i:
                    pieces.append(ANY)
                    kind = "template"
                pieces += formatted(part) if each else [part]
        elif not operand and t.kind == "op" and t.value == "+":
            operand = True
            continue
        else:
            return [ANY], "expression"
        operand = False
    if operand:
        return [ANY], "expression"
    if each and kind == "written":
        kind = "each"
    return pieces, kind


class Call:
    """A call of `describe` or of a test: whether it is a describe, whether its title is formatted (`.each`, `.for`),
    the tokens of its first argument, where it begins, and, for a test, its describes from the outermost and whether
    they are all known."""

    def __init__(self, describe: bool, each: bool, pos: int):
        self.describe, self.each, self.pos = describe, each, pos
        self.argument = []
        self.chain, self.known = [], True

    def title(self) -> tuple:
        return title_of(self.argument, self.each)


class Frame:
    """A bracket open where the reader is (`(`, `[` or `{`), or the body of an arrow function written without braces
    (`=>`): the call it is the arguments of, whether it is a function's body, the call that function is the argument
    of, and the token before it with, for the arguments of a modifier, the callee that waits for its call."""

    __slots__ = ("bracket", "call", "function", "argument_of", "before")

    def __init__(self, bracket, call=None, function=False, argument_of=None, before=None):
        self.bracket, self.call, self.function = bracket, call, function
        self.argument_of, self.before = argument_of, before


DECLARING = {"const", "let", "var", "function", "class"}


def callee_names(tokens: list) -> tuple:
    """The names that call describes and tests in a file, from its tokens: Vitest's own, but one the file declares or
    imports from another module as a name of its own; the names the file imports them under from `vitest`; and those
    `test.extend` gives."""
    own, aliases, extended = set(), [], []
    for i, t in enumerate(tokens):
        if t.kind != "word":
            continue
        after = tokens[i + 1 : i + 4]
        if t.value in DECLARING and after and after[0].kind == "word":
            own.add(after[0].value)
            if len(after) == 3 and after[1].value == "=" and after[2].kind == "word":
                first, *rest = after[2].value.split(".")
                if rest == ["extend"]:
                    extended.append((first, after[0].value))
        elif t.value == "import":
            end = next((j for j in range(i + 1, len(tokens)) if tokens[j].kind == "string" or tokens[j].value == ";"),
                       len(tokens))
            if end == len(tokens) or tokens[end].kind != "string":
                continue
            vitest = tokens[end].value == "vitest"
            group = []
            for u in tokens[i + 1 : end] + [Token("punct", ",", 0)]:
                if u.kind == "word" and u.value not in ("type", "from"):
                    group.append(u.value)
                elif u.kind == "punct" and u.value in ",}" and group:
                    if vitest and len(group) == 3 and group[1] == "as":
                        aliases.append((group[0], group[2]))
                    elif not vitest:
                        own.add(group[-1])
                    group = []
    describes, tests = DESCRIBES - own, TESTS - own
    for name, alias in aliases:
        (describes if name in DESCRIBES else tests if name in TESTS else set()).add(alias)
    for name, made in extended:
        if name in tests:
            tests.add(made)
    return describes, tests


def callee(word: str, describes: set, tests: set):
    """What a word calls, where it names a describe or a test with modifiers: [whether a describe, whether its title is
    formatted, how many modifiers' arguments come before the call]; else None."""
    first, *rest = word.split(".")
    if not (first in describes or first in tests) or not all(m in MODIFIERS for m in rest):
        return None
    return [first in describes, bool({"each", "for"} & set(rest)), sum(m in WITH_ARGUMENTS for m in rest)]


def calls_of(text: str, tsx: bool) -> list:
    """The test calls of one file, each with its describes."""
    tokens = tokens_of(text, tsx)
    describes, tests = callee_names(tokens)
    stack, found = [], []
    pending = None  # the callee just read, as `callee` gives it, which waits for its call
    function_at = None  # the depth at which a `function` keyword waits for its body
    collecting = None  # the call whose first argument is being read, with its frame
    closed_before = None  # the token before the `(` that the last `)` closed
    previous = None
    for i, t in enumerate(tokens):
        if collecting is not None:
            call, frame = collecting
            if t.kind == "punct" and stack and stack[-1] is frame and t.value in ",)":
                collecting = None
            else:
                call.argument.append(t)
        waiting, pending = pending, None
        if t.kind == "word":
            first, *rest = t.value.split(".")
            if waiting is not None and waiting[2] == 0 and first == "" and all(m in MODIFIERS for m in rest):
                # More modifiers after the arguments of one, as in `it.skipIf(x).each(...)`.
                pending = [waiting[0], waiting[1] or bool({"each", "for"} & set(rest)),
                           sum(m in WITH_ARGUMENTS for m in rest)]
            else:
                pending = callee(t.value, describes, tests)
            if t.value == "function":
                function_at = len(stack)
        elif t.kind == "template" and waiting is not None and waiting[2] > 0:
            # The table of `it.each` written as a tagged template.
            pending = [waiting[0], waiting[1], waiting[2] - 1]
        elif t.kind == "arrow":
            following = tokens[i + 1] if i + 1 < len(tokens) else None
            if not (following is not None and following.kind == "punct" and following.value == "{"):
                stack.append(Frame("=>", function=True, argument_of=argument_of(stack)))
        elif t.kind == "punct" and t.value in "([{":
            p, call, modifier = t.value, None, None
            if p == "(" and waiting is not None:
                if waiting[2] > 0:
                    modifier = [waiting[0], waiting[1], waiting[2] - 1]
                else:
                    call = Call(waiting[0], waiting[1], t.pos)
                    call.chain, call.known = chain_of(stack)
                    found.append(call)
            function = False
            if p == "{":
                if previous is not None and previous.kind == "arrow":
                    function = True
                elif function_at == len(stack):
                    function, function_at = True, None
                elif previous is not None and previous.kind == "punct" and previous.value == ")":
                    # A method's body: `name(...) {`, where the name is no keyword of a block.
                    before = closed_before
                    function = (before is not None and before.kind == "word"
                                and before.value.split(".")[-1] not in CONTROL)
            frame = Frame(p, call=call, function=function, argument_of=argument_of(stack) if function else None,
                          before=(previous, modifier))
            stack.append(frame)
            if call is not None:
                collecting = (call, frame)
        elif t.kind == "punct":
            while stack and stack[-1].bracket == "=>":
                stack.pop()
            if t.value in ")]}" and stack:
                frame = stack.pop()
                if t.value == ")":
                    closed_before, modifier = frame.before
                    # After the arguments of a modifier, the callee waits for its call again.
                    pending = modifier
        previous = t
    return [c for c in found if not c.describe]


def argument_of(stack: list):
    """The call whose arguments the place at the top of `stack` is directly in, if any."""
    return stack[-1].call if stack and stack[-1].bracket == "(" else None


def chain_of(stack: list) -> tuple:
    """The describes a call at the top of `stack` stands in, from the outermost, and whether they are all known: they
    are not where a function stands between, one that is not a describe's own."""
    chain = []
    for frame in reversed(stack):
        if frame.function:
            if frame.argument_of is not None and frame.argument_of.describe:
                continue
            return list(reversed(chain)), False
        if frame.call is not None and frame.call.describe:
            chain.append(frame.call)
    return list(reversed(chain)), True


class Test:
    """A test as its file's source gives it: the file, from the root; the line; how its name is built; and its name,
    or the pattern its names match."""

    def __init__(self, file: str, line: int, kind: str, pieces: list, known: bool):
        self.file, self.line, self.kind = file, line, kind
        self.pieces, self.known = pieces, known
        self.name, self.pattern = None, None
        if kind == "written":
            self.name = "".join(pieces)
        else:
            text = "".join(re.escape(p) if p is not ANY else ".*" for p in pieces)
            self.pattern = re.compile(("(?:.* > )?" if not known else "") + text, re.DOTALL)

    def shown(self) -> str:
        return self.name if self.name is not None else self.pattern.pattern

    def selection(self) -> str:
        """The part of `--testNamePattern` that selects this test: its name as Vitest matches it, the titles joined by a
        space, or, where the name is built as the tests run, the pattern of the names it may have."""
        if self.name is not None:
            return escape_pattern(self.name)
        text = "".join("[\\s\\S]*" if p is ANY else escape_pattern(p) for p in self.pieces)
        return text if self.known else "(?:[\\s\\S]* )?" + text


SEPARATOR = " > "


def tests_of(text: str, file: str) -> list:
    """The tests of one test file's text."""
    tsx = file.endswith(("x", "X"))
    starts = [m.end() for m in re.finditer("\n", text)]
    found = []
    try:
        calls = calls_of(text, tsx)
    except Unclosed as why:
        line = bisect.bisect_right(starts, why.args[0]) + 1
        raise Failure(f"{file}:{line}: what begins here as a JSX element has no closing tag of its own, so the "
                      "tests after it cannot be found")
    for call in calls:
        pieces, kind = [], "written"
        for part in [*call.chain, call]:
            title, how = part.title()
            if pieces:
                pieces.append(SEPARATOR)
            pieces += title
            if kind == "written":
                kind = how
        if not call.known:
            kind = "place"
        found.append(Test(file, bisect.bisect_right(starts, call.pos) + 1, kind, pieces, call.known))
    return found


def test_files(root: Path) -> list:
    """The test files under `root`, as Vitest's default `include` and `exclude` find them, by their paths from it."""
    found = []
    for directory, subdirectories, files in os.walk(root):
        subdirectories[:] = sorted(d for d in subdirectories if d not in SKIPPED_DIRECTORIES)
        for name in sorted(files):
            if TEST_FILE.fullmatch(name):
                found.append(Path(directory, name).relative_to(root).as_posix())
    return found


def every_test(root: Path) -> list:
    tests = []
    for file in test_files(root):
        try:
            text = (root / file).read_text(encoding="utf-8", errors="replace")
        except OSError as why:
            raise Failure(f"{root / file} cannot be read: {why}")
        tests += tests_of(text, file)
    return tests


class Request:
    """What the tool makes of the names: the files that hold each, how each was found, the names no test has, and the
    tests that run before the named ones in their files."""

    def __init__(self, names: list, tests: list):
        written = {}
        for t in tests:
            if t.name is not None:
                written.setdefault(t.name, []).append(t)
        built = [t for t in tests if t.name is None]
        self.files, self.unheld, self.built = {}, [], {}
        named, by_name = [], set()
        for name in names:
            holders = list(written.get(name, []))
            matched = [t for t in built if t.pattern.fullmatch(name)]
            files = sorted({t.file for t in holders + matched})
            if files:
                self.files[name] = files
                named += holders + matched
                by_name |= {id(t) for t in holders}
                if matched and not holders:
                    self.built[name] = sorted({t.kind for t in matched})
            else:
                self.unheld.append(name)
        # The tests the sources call before a named test in its file, which Vitest runs before it, in the order of the
        # sources, and each test whose name is built as the tests run that a name matches: the instances of its call
        # that stand before the named one are tests of the same call. A test that a name selects by its written name is
        # not among them.
        by_file = {}
        for t in tests:
            by_file.setdefault(t.file, []).append(t)
        earlier = {id(t) for t in named if id(t) not in by_name}
        for t in named:
            for before in by_file[t.file]:
                if before is t:
                    break
                earlier.add(id(before))
        self.before = [t for t in tests if id(t) in earlier and id(t) not in by_name]

    def every_file(self) -> list:
        return sorted({f for files in self.files.values() for f in files})


def escape_pattern(text: str) -> str:
    """`text` as a JavaScript regular expression matches it, against titles that Vitest joins by a space."""
    return re.sub(r"[\\^$.*+?()\[\]{}|/]", r"\\\g<0>", text.replace(SEPARATOR, " "))


def name_pattern(names: list, before: list = ()) -> str:
    """The pattern of `--testNamePattern` that selects the tests of `names` and the tests `before` them: Vitest matches
    it, as a JavaScript regular expression, against a test's titles joined by a space. Tests are selected by name and not
    by `file:line`: research/page-test-position-measured.md says why."""
    return "^(?:" + "|".join([escape_pattern(n) for n in names] + [t.selection() for t in before]) + ")$"


# ---- Running Vitest and counting the time ----------------------------------------------------------------------------

# The module Node loads first in each of its processes: it appends the process's own processor time to the log as the
# process ends, once; a process that ends by SIGTERM records it then and, where nothing else listens for the signal,
# ends by it as it would have.
HOOK = r"""
const fs = require("fs");
if (require("worker_threads").isMainThread && process.env[LOG_VAR]) {
  let done = false;
  const record = () => {
    if (done) return;
    done = true;
    const u = process.cpuUsage();
    const line = JSON.stringify({ pid: process.pid, script: process.argv[1] || "", cpu: (u.user + u.system) / 1e6 });
    try { fs.appendFileSync(process.env[LOG_VAR], line + "\n"); } catch {}
  };
  process.on("exit", record);
  const onTerm = () => {
    record();
    process.removeListener("SIGTERM", onTerm);
    if (process.listenerCount("SIGTERM") === 0) process.kill(process.pid, "SIGTERM");
  };
  process.on("SIGTERM", onTerm);
}
"""


def own_seconds() -> float:
    usage = resource.getrusage(resource.RUSAGE_SELF)
    return usage.ru_utime + usage.ru_stime


def children_seconds() -> float:
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def take_in_orphans() -> bool:
    """Makes the tool the parent of the processes its programs leave behind, where the system allows it."""
    if not sys.platform.startswith("linux"):
        return False
    try:
        return ctypes.CDLL(None, use_errno=True).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) == 0
    except (OSError, AttributeError):
        return False


def reap_orphans(within: float) -> int:
    """Waits for the processes left behind to end, so that their time is counted, for at most `within` seconds; returns
    how many still run."""
    deadline = time.monotonic() + within
    while True:
        try:
            pid, _ = os.waitpid(-1, os.WNOHANG)
        except ChildProcessError:
            return 0
        if pid:
            continue
        if time.monotonic() > deadline:
            return len([p for p in Path("/proc").iterdir() if p.name.isdigit() and parent_of(p) == os.getpid()])
        time.sleep(0.02)


def parent_of(proc: Path):
    try:
        return int((proc / "stat").read_text().rsplit(")", 1)[1].split()[1])
    except (OSError, IndexError, ValueError):
        return None


def account(records: list, vitest: str, own: float, children: float, finding: float) -> dict:
    """The pieces of a request's time: from the records of the Node processes, the tool's own processor time (`own`),
    that of everything it started (`children`), and its own until Vitest started (`finding`)."""
    main = sum(r["cpu"] for r in records if os.path.realpath(r["script"]) == vitest)
    workers = sum(r["cpu"] for r in records if os.path.realpath(r["script"]) != vitest)
    pieces = {
        "finding": finding,
        "vitest": main,
        "workers": workers,
        "rest": children - main - workers,
        "own": own - finding,
    }
    return {"pieces": pieces, "total": own + children, "processes": len(records)}


# The name of the file in the results directory that holds the seconds of the steps, and its header.
SECONDS_FILE = "page.seconds.csv"
SECONDS_HEADER = "command,step,unit,seconds"
# The name of the file beside it that says whether each step of it ended well, and its header.
STATUS_FILE = "page.status.csv"
STATUS_HEADER = "command,step,unit,status"
# The pieces of the time that are the same kind of work whatever tests a request names. The piece `workers` is left out:
# loading the files and running the tests depends on which were named, and each test's own time is in the JUnit.
SECONDS_PIECES = ("finding", "vitest", "rest", "own")


def seconds_csv(result: dict) -> str:
    """The text of the seconds file: a row for each step a request can be compared by with another that named other
    tests, none with a unit, from the pieces the table prints; a step that did not run, whose seconds are none, has no
    row. A piece got by taking the processes counted away from the whole can come out a little under nothing, as processor
    time is counted in ticks of the kernel: it is written as nothing, since the engine's reader refuses a file with a
    number under nothing as a whole, and a step that ran is not left out for it."""
    lines = [SECONDS_HEADER]
    lines += [f"page,{step},,{max(0.0, result['pieces'][step]):.4f}" for step in steps_written(result)]
    return "\n".join(lines) + "\n"


def steps_written(result: dict) -> list:
    """The steps of the seconds file, in its order: those whose piece is not none."""
    return [step for step in SECONDS_PIECES if result["pieces"][step] != 0.0]


def status_csv(result: dict, ended: bool) -> str:
    """The text of the status file: a row for each row of the seconds file, saying whether the step ended well. The finding
    of the tests ended before Vitest started and always did; the steps that are Vitest's run and what it started ended well
    where Vitest ended with 0 and every file loaded (`ended`), and did not where it stopped, failed a test or left a file
    unloaded, since the seconds of a run that stopped are the time it took to stop."""
    lines = [STATUS_HEADER]
    for step in steps_written(result):
        lines.append(f"page,{step},,{'ok' if ended or step == 'finding' else 'failed'}")
    return "\n".join(lines) + "\n"


def time_table(result: dict, left: int) -> str:
    p = result["pieces"]
    rows = [
        ("finding the tests", p["finding"]),
        ("Vitest's own work (its main process)", p["vitest"]),
        ("the test processes (loading the files, the tests)", p["workers"]),
        ("other programs, as the browser and esbuild", p["rest"]),
        ("the tool's own work after the finding", p["own"]),
        ("total", result["total"]),
    ]
    lines = ["Where the time went, in single-thread seconds (processor time):"]
    lines += [f"  {label:<52} {seconds:>7.2f}" for label, seconds in rows]
    lines.append(f"Node processes that recorded their time: {result['processes']}.")
    if left:
        lines.append(f"{left} processes left behind still ran after Vitest ended, and their time is not counted.")
    return "\n".join(lines)


# ---- What became of the tests ----------------------------------------------------------------------------------------


def unloaded_xml(files: list) -> str:
    """The JUnit text of files that did not load: for each, a test suite with no test case and an error that says
    why."""
    suites = ET.Element("testsuites")
    for file, why in files:
        suite = ET.SubElement(suites, "testsuite", name=file, tests="0", errors="1")
        ET.SubElement(suite, "error", message="not loaded").text = why
    return ET.tostring(suites, encoding="unicode") + "\n"


def mend(path: Path) -> list:
    """Writes each file that Vitest's JUnit at `path` says did not load, a test case named by the file, as a test suite
    with no test case and an error, in place; returns those files."""
    tree = ET.parse(path)
    unloaded = []
    for suite in tree.getroot().iter("testsuite"):
        cases = suite.findall("testcase")
        if len(cases) == 1 and cases[0].get("name") == suite.get("name") and cases[0].find("failure") is not None:
            failure = cases[0].find("failure")
            why = (failure.text or "").strip() or failure.get("message") or "the file did not load"
            suite.remove(cases[0])
            for key in ("tests", "failures", "skipped"):
                suite.set(key, "0")
            suite.set("errors", "1")
            ET.SubElement(suite, "error", message="not loaded").text = why
            unloaded.append(suite.get("name"))
    if unloaded:
        tree.write(path, encoding="unicode", xml_declaration=False)
    return unloaded


def outcomes(path: Path) -> dict:
    """What became of each test in the JUnit file at `path`: by its name, (its file, the outcome) of each test so
    named."""
    found = {}
    for suite in ET.parse(path).getroot().iter("testsuite"):
        for case in suite.iter("testcase"):
            if case.find("failure") is not None or case.find("error") is not None:
                outcome = "failed"
            elif case.find("skipped") is not None:
                outcome = "skipped"
            else:
                outcome = "passed"
            found.setdefault(case.get("name"), []).append((suite.get("name"), outcome))
    return found


# ---- A request -------------------------------------------------------------------------------------------------------


def read_names(lines) -> list:
    """The names given, each trimmed, without empty lines, each once, in order."""
    names = []
    for line in lines:
        name = line.strip()
        if name and name not in names:
            names.append(name)
    return names


NEAREST = 3
# The least share of the words of a name's last part that a test's last part must have for it to be close to it.
CLOSE = 0.5


def words_of(text: str) -> set:
    """The words of a name's last part: runs of letters and digits, `_` between them."""
    return set(re.findall(r"[^\W_]+", text))


def near_names(asked: str, held, separator: str = SEPARATOR) -> list:
    """The names in `held` closest to `asked`, at most `NEAREST`. First those that equal it or differ from it only by
    parts before it, as a test moved into a describe or out of one: the one with the fewest parts of difference first,
    then by name. Where there are none, those whose last part shares at least `CLOSE` of its words with the last part of
    `asked`, taking the words as a share of all the words of either: the closest first, then by name."""
    parts = asked.split(separator)

    def tail_of(other: list, whole: list) -> bool:
        return whole[len(whole) - len(other):] == other

    by_path = []
    for name in set(held):
        mine = name.split(separator)
        if tail_of(parts, mine) or tail_of(mine, parts):
            by_path.append((abs(len(mine) - len(parts)), name))
    if by_path:
        return [name for _, name in sorted(by_path)[:NEAREST]]
    wanted = words_of(parts[-1])
    by_words = []
    for name in set(held):
        words = words_of(name.split(separator)[-1])
        share = len(wanted & words) / len(wanted | words) if wanted | words else 0.0
        if share >= CLOSE:
            by_words.append((-share, name))
    return [name for _, name in sorted(by_words)[:NEAREST]]


def not_found_xml(entries: list) -> str:
    """The JUnit file of the names that no test has, each with the names closest to it: `entries` holds a name and its
    near names, and the root element's properties hold, for each, an `unfound` and then a `near` for each near name."""
    suites = ET.Element("testsuites")
    properties = ET.SubElement(suites, "properties")
    for asked, near in entries:
        ET.SubElement(properties, "property", name="unfound", value=asked)
        for name in near:
            ET.SubElement(properties, "property", name="near", value=name)
    return ET.tostring(suites, encoding="unicode") + "\n"


def vitest_root(start: Path) -> Path:
    for directory in [start, *start.parents]:
        if (directory / "node_modules" / "vitest" / "vitest.mjs").is_file():
            return directory
    raise Failure(f"no node_modules/vitest is in {start} or a directory above it: the page's dependencies are needed")


def answer(root: Path, names: list, results: Path, logs: Path, added: list = (), where: str = "") -> int:
    tests = every_test(root)
    request = Request(names, tests)
    # The tests the project runs beside any request that names a page test, which nobody named: they run once, and a
    # name that no test has is a fault of the project's list, not of the request.
    extra = []
    if request.files:
        beside = Request([name for name in added if name not in names], tests)
        if beside.unheld:
            raise Failure(
                f"{where}, the names to run beside a request, holds names no page test has: " + ", ".join(beside.unheld)
            )
        request.files.update(beside.files)
        request.built.update(beside.built)
        extra = list(beside.files)
    for name in request.unheld:
        print(f"No page test has this name: {name}")
    if request.before:
        print(f"Tests selected to run before the named ones, each in its place in its file: {len(request.before)}")
    for name, files in request.files.items():
        how = f" (a name built as the tests run: {', '.join(request.built[name])})" if name in request.built else ""
        print(f"{name}: in {', '.join(files)}{how}")
    finding = own_seconds()

    results.mkdir(parents=True, exist_ok=True)
    page = results / "page.xml"
    if request.unheld:
        # Every name the sources write out is read for a name only where no test has it, so a request that names only
        # tests there are costs nothing.
        every = {t.name for t in tests if t.name is not None}
        near = [(name, near_names(name, every)) for name in request.unheld]
        for name, close in near:
            print(f"  closest to {name}: {', '.join(close) if close else 'none'}")
        try:
            (results / "page-not-found.xml").write_text(not_found_xml(near), encoding="utf-8")
        except OSError as why:
            raise Failure(f"the names that no test has cannot be written to {results / 'page-not-found.xml'}: {why}")
    files = request.every_file()
    records, vitest, unloaded, bad, left = [], "", [], False, 0
    if files:
        vitest = os.path.realpath(root / "node_modules" / "vitest" / "vitest.mjs")
        hook = logs / "record.cjs"
        hook.write_text(HOOK.replace("LOG_VAR", json.dumps(LOG_VAR)), encoding="utf-8")
        log = logs / "processes.log"
        env = dict(os.environ)
        env[LOG_VAR] = str(log)
        quoted = '"' + str(hook).replace("\\", "\\\\").replace('"', '\\"') + '"'
        env["NODE_OPTIONS"] = (env.get("NODE_OPTIONS", "") + f" --require {quoted}").strip()
        command = [
            "node", vitest, "run", *files, f"--testNamePattern={name_pattern(list(request.files), request.before)}",
            "--passWithNoTests", "--reporter=default", "--reporter=junit", f"--outputFile.junit={page}",
        ]
        orphans = take_in_orphans()
        print("$ " + " ".join(command[:2] + ["run", *files, "--testNamePattern=..."]), flush=True)
        try:
            code = subprocess.run(command, cwd=root, env=env, stdin=subprocess.DEVNULL).returncode
        except OSError as why:
            raise Failure(f"node cannot be started: {why}")
        left = reap_orphans(10.0) if orphans else 0
        if log.exists():
            records = [json.loads(line) for line in log.read_text(encoding="utf-8").splitlines() if line]
        if page.is_file():
            try:
                unloaded = mend(page)
            except ET.ParseError as why:
                why = f"not run: Vitest's JUnit cannot be read: {why}"
                page.write_text(unloaded_xml([(f, why) for f in files]), encoding="utf-8")
                unloaded = files
        else:
            why = f"not run: Vitest ended with {code} and wrote no results; the log says why"
            page.write_text(unloaded_xml([(f, why) for f in files]), encoding="utf-8")
            unloaded = files
        bad = code != 0 or bool(unloaded)
    else:
        page.write_text("<testsuites/>\n", encoding="utf-8")

    found = outcomes(page) if files else {}
    print("\nWhat became of each name:")
    # A test a file holds that did not run, skipped or not there as the run built its names, passed nothing.
    missed = False
    for name in names + extra:
        if name in request.unheld:
            said = "no page test has it"
        elif name in found:
            said = ", ".join(f"{outcome} in {file}" for file, outcome in found[name])
            missed = missed or any(outcome == "skipped" for _, outcome in found[name])
        elif any(f in unloaded for f in request.files[name]):
            said = f"not loaded ({', '.join(f for f in request.files[name] if f in unloaded)})"
        else:
            said = "no test of the files run has it"
            missed = True
        print(f"  {name}: {said}")
    print()
    spent = account(records, vitest, own_seconds(), children_seconds(), finding)
    print(time_table(spent, left))
    try:
        (results / SECONDS_FILE).write_text(seconds_csv(spent), encoding="utf-8")
    except OSError as why:
        raise Failure(f"the seconds of the steps cannot be written to {results / SECONDS_FILE}: {why}")
    try:
        (results / STATUS_FILE).write_text(status_csv(spent, not bad), encoding="utf-8")
    except OSError as why:
        raise Failure(f"the statuses of the steps cannot be written to {results / STATUS_FILE}: {why}")
    return 1 if bad or missed else 0


def list_tests(root: Path, against) -> int:
    tests = every_test(root)
    if against is None:
        for t in tests:
            print(f"{t.file}:{t.line}\t{t.kind}\t{t.shown()}")
        return 0
    try:
        listed = [(suite.get("name"), case.get("name"))
                  for suite in ET.parse(against).getroot().iter("testsuite") for case in suite.iter("testcase")]
    except (OSError, ET.ParseError) as why:
        raise Failure(f"the results cannot be read from {against}: {why}")
    by_file = {}
    for t in tests:
        by_file.setdefault(t.file, []).append(t)
    counts = {k: 0 for k in KINDS}
    missed = []
    for file, name in listed:
        own = by_file.get(file, [])
        written = [t for t in own if t.name == name]
        matched = written or [t for t in own if t.name is None and t.pattern.fullmatch(name)]
        if matched:
            counts[min((t.kind for t in matched), key=KINDS.index)] += 1
        else:
            missed.append(f"{file}\t{name}")
    ran = {file for file, _ in listed}
    named = set(listed)
    # A file the run left out, as a nightly group's, holds tests the run could not report, which are no extra.
    extra = [f"{t.file}:{t.line}\t{t.name}" for t in tests
             if t.name is not None and t.file in ran and (t.file, t.name) not in named]
    print(f"Vitest ran {len(listed)} tests. Found in the sources:")
    for kind in KINDS:
        print(f"  {kind:<12} {counts[kind]}")
    print(f"  not found    {len(missed)}")
    for line in missed:
        print(f"    {line}")
    print(f"Names written in the sources that the run does not report: {len(extra)}")
    for line in extra:
        print(f"    {line}")
    return 1 if missed else 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0], formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument("names", nargs="*", help="the names of the tests")
    parser.add_argument("--tests", help="a file of names, one a line; - for the standard input")
    parser.add_argument("--also", help="a file of names of tests run beside a request that names a page test")
    parser.add_argument("--results", help="the directory the JUnit file is written to")
    parser.add_argument("--root", help="the directory Vitest runs in")
    parser.add_argument("--list", action="store_true", help="print every test the sources hold")
    parser.add_argument("--against", help="with --list: the JUnit of a Vitest run, to say what the reading misses")
    options = parser.parse_args(argv)
    try:
        root = Path(options.root).resolve() if options.root else vitest_root(Path.cwd())
        if options.list:
            return list_tests(root, options.against)
        if not options.results:
            raise Failure("--results names no directory to write the results to")
        results = Path(options.results)
        for written in ("page.xml", "page-not-found.xml"):
            if (results / written).exists():
                raise Failure(f"{results / written} is there already, and would be read as this request's")
        lines = list(options.names)
        if options.tests == "-":
            lines += sys.stdin.read().splitlines()
        elif options.tests:
            try:
                lines += Path(options.tests).read_text(encoding="utf-8").splitlines()
            except (OSError, UnicodeDecodeError) as why:
                raise Failure(f"the names cannot be read from {options.tests}: {why}")
        added = []
        if options.also:
            try:
                added = read_names(Path(options.also).read_text(encoding="utf-8").splitlines())
            except (OSError, UnicodeDecodeError) as why:
                raise Failure(f"the names to run beside a request cannot be read from {options.also}: {why}")
        with tempfile.TemporaryDirectory(prefix="fast-page-tests-") as logs:
            return answer(root, read_names(lines), results, Path(logs), added, options.also or "")
    except Failure as why:
        print(f"fast_page_tests.py: {why}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
