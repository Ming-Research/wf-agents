"""Puts the probe of the debug-only code on a checkout of a29c794d9 (measurement only, never merged): every site timed as
a phase of its own or only counted, as SITES says, the counting allocator set as the global allocator, and nextest
keeping what a passing test printed. Sites are found by their line at a29c794d9; edits go from the end of each file to
its start, so that each line is where it was. A `debug_assert!` already turned off (the probe D) is left as it is."""
import collections, os, shutil

# The directory of the probe's files: this one, or the one apply_any.py gives.
HERE = globals().get("HERE") or os.path.dirname(os.path.abspath(__file__))

T = "decide::timing::"
# (file, line, site, how): how is "block" (first line of a `{` block after the attribute), "closure" (first line of
# `uncounted(|| {`), "if" (first line of the `if ... {` after the attribute), "assert" (the statement timed), "count"
# (a count before the line), "fn" (first line of the function's body), "expr" (the expression on the line wrapped).
SITES = [
    ("crates/decide/src/index/kept.rs", 700, 1, "closure"),
    ("crates/decide/src/questions.rs", 86, 2, "block"),
    ("crates/decide/src/view.rs", 185, 3, "block"),
    ("crates/decide/src/view.rs", 640, 4, "block"),
    ("crates/decide/src/view.rs", 675, 5, "block"),
    ("crates/decide/src/view.rs", 692, 6, "block"),
    ("crates/decide/src/view.rs", 714, 7, "block"),
    ("crates/decide/src/view.rs", 737, 8, "block"),
    ("crates/decide/src/walk.rs", 609, 9, "block"),
    ("crates/decide/src/walk.rs", 634, 10, "block"),
    ("crates/decide/src/walk.rs", 775, 11, "if"),
    ("crates/work/src/lib.rs", 426, 12, "block"),
    ("crates/work/src/lib.rs", 570, 13, "block"),
    ("crates/decide/src/index.rs", 1521, 14, "assert"),
    ("crates/decide/src/index.rs", 1558, 15, "assert"),
    ("crates/decide/src/index.rs", 1858, 16, "assert"),
    ("crates/driver/src/history.rs", 1035, 17, "assert"),
    ("crates/driver/src/judged.rs", 560, 18, "count"),
    ("crates/driver/src/news.rs", 506, 19, "assert"),
    ("crates/driver/src/news.rs", 697, 20, "assert"),
    ("crates/driver/src/outage.rs", 615, 21, "assert"),
    ("crates/driver/src/time.rs", 877, 22, "assert"),
    ("crates/driver/src/time.rs", 881, 23, "assert"),
    ("crates/driver/src/time.rs", 885, 24, "assert"),
    ("crates/driver/src/time.rs", 889, 25, "assert"),
    ("crates/store/src/tables.rs", 79, 26, "assert"),
    ("crates/work/src/keyed.rs", 42, 27, "assert"),
    ("crates/decide/src/index.rs", 68, 28, "count"),
    ("crates/decide/src/index.rs", 85, 29, "fn"),
    ("crates/decide/src/index/kept.rs", 148, 30, "expr"),
    ("crates/decide/src/index/kept.rs", 264, 31, "fn"),
]

def path_of(f):
    return "crate::timing::" if f.startswith("crates/decide/") else T

def statement_end(lines, i):
    """The index of the line that ends the statement beginning at line i, by matching parentheses."""
    depth, j, started = 0, i, False
    while j < len(lines):
        in_str = False
        prev = ""
        for c in lines[j]:
            if in_str:
                if c == '"' and prev != "\\":
                    in_str = False
            elif c == '"':
                in_str = True
            elif c == "(":
                depth += 1; started = True
            elif c == ")":
                depth -= 1
            prev = c if not (prev == "\\" and c == "\\") else ""
        if started and depth == 0:
            return j
        j += 1
    raise SystemExit(f"no end of the statement at line {i + 1}")

by_file = collections.defaultdict(list)
for f, line, site, how in SITES:
    by_file[f].append((line, site, how))
for f, sites in by_file.items():
    lines = open(f).read().split("\n")
    P = path_of(f)
    for line, site, how in sorted(sites, reverse=True):
        i = line - 1
        text = lines[i]
        timed = f"let _site = {P}Phase::start({site});"
        if how in ("block", "if", "closure"):
            j = i if how == "closure" else i + 1
            if how == "closure":
                assert "#[cfg(" in text, (f, line, text)
                j = i + 1
                assert "uncounted(|| {" in lines[j], (f, line, lines[j])
            elif how == "block":
                assert "#[cfg(" in text and lines[j].strip() == "{", (f, line, text, lines[j])
            else:
                assert "#[cfg(" in text and lines[j].rstrip().endswith("{"), (f, line, lines[j])
            indent = " " * (len(lines[j]) - len(lines[j].lstrip()) + 4)
            lines.insert(j + 1, indent + timed)
        elif how == "assert":
            if "debug_assert!(" not in text:
                print("left as it is (turned off):", f, line)
                continue
            end = statement_end(lines, i)
            indent = " " * (len(text) - len(text.lstrip()))
            lines[end] = lines[end] + "\n" + indent + "}"
            lines.insert(i, indent + "{\n" + indent + "    " + timed)
        elif how == "count":
            indent = " " * (len(text) - len(text.lstrip()))
            lines.insert(i, indent + f"{P}count({site});")
        elif how == "fn":
            j = i
            while not lines[j].rstrip().endswith("{"):
                j += 1
            indent = " " * (len(lines[j]) - len(lines[j].lstrip()) + 4)
            lines.insert(j + 1, indent + f"{P}count({site});" if site == 29 else indent + timed)
        elif how == "expr":
            a = "befores: Mutex::new(befores(kept_befores).clone()),"
            i = i + 1
            text = lines[i]
            assert a in text, (f, line, text)
            lines[i] = text.replace(a, f"befores: {{ let _site = {P}Phase::start({site}); Mutex::new(befores(kept_befores).clone()) }},")
    open(f, "w").write("\n".join(lines))

s = open("crates/decide/src/index.rs").read()
a = "\n#[cfg(debug_assertions)]\nthread_local! {\n    /// How many readings that count nothing"
assert a in s
s = s.replace(a, """
/// Measurement only, never merged: the depth read of `count_entries`, `calls` times.
#[doc(hidden)]
pub fn calibrate_depth_read(calls: u32) -> u32 {
    let mut within = 0;
    for _ in 0..calls {
        #[cfg(debug_assertions)]
        if UNCOUNTED.with(Cell::get) > 0 {
            within += 1;
        }
    }
    within
}

/// Measurement only, never merged: the loop of [`calibrate_depth_read`] with a comparison of a local in place of the
/// depth read.
#[doc(hidden)]
pub fn calibrate_twin_loop(calls: u32) -> u32 {
    let mut within = 0;
    for _ in 0..calls {
        if within > calls {
            within += 1;
        }
    }
    within
}
""" + a, 1)
open("crates/decide/src/index.rs", "w").write(s)
shutil.copy(os.path.join(HERE, "timing.rs"), "crates/decide/src/timing.rs")
s = open("crates/decide/src/lib.rs").read()
s = s.replace("pub mod flow;\n", "pub mod flow;\n#[doc(hidden)]\npub mod timing;\n\n/// Measurement only, never merged: the counting allocator of the probe.\n#[global_allocator]\nstatic COUNTING: timing::Counting = timing::Counting;\n", 1)
open("crates/decide/src/lib.rs", "w").write(s)
s = open("crates/decide/Cargo.toml").read()
s = s.replace("[dependencies]\nserde.workspace = true\n", "[dependencies]\nlibc.workspace = true\nserde.workspace = true\n", 1)
open("crates/decide/Cargo.toml", "w").write(s)
s = open("crates/third-party/Cargo.toml").read()
a = 'hyper-util = { workspace = true, features = ["tokio"] }\n'
assert a in s
s = s.replace(a, a + "libc.workspace = true\n", 1)
open("crates/third-party/Cargo.toml", "w").write(s)
s = open("Cargo.lock").read()
a = 'name = "decide"\nversion = "0.1.0"\ndependencies = [\n "reading",\n'
assert a in s
s = s.replace(a, 'name = "decide"\nversion = "0.1.0"\ndependencies = [\n "libc",\n "reading",\n', 1)
a = 'name = "third-party"\nversion = "0.1.0"\ndependencies = [\n "axum",\n "clap",\n "flate2",\n "futures-util",\n "http-body-util",\n "hyper",\n "hyper-util",\n'
assert a in s
s = s.replace(a, a + ' "libc",\n', 1)
open("Cargo.lock", "w").write(s)
s = open("Cargo.toml").read()
a = '[workspace.lints.rust]\nunsafe_code = "forbid"\n'
assert a in s
b = 'hyper-util = "0.1.21"\n'
assert b in s
s = s.replace(b, b + '# Measurement only, never merged: the probe counts instructions through it.\nlibc = "0.2.191"\n', 1)
s = s.replace(a, '[workspace.lints.rust]\n# Measurement only, never merged: the probe\'s allocator and counter are unsafe code.\nunsafe_code = "deny"\n', 1)
open("Cargo.toml", "w").write(s)
s = open(".config/nextest.toml").read()
if "store-success-output" not in s:
    s = s.replace('[profile.ci.junit]\npath = "junit.xml"', '[profile.ci.junit]\npath = "junit.xml"\n# Measurement only, never merged: what a passing test printed.\nstore-success-output = true', 1)
open(".config/nextest.toml", "w").write(s)
print("applied")
