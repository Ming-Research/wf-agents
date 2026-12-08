"""Turns off the debug checks at the sites given as path:line, in the working tree: a `#[cfg(debug_assertions)]` on a
check becomes `#[cfg(any())]`, which is never true, and a `debug_assert!` becomes an assertion in a closure never
called. Measurement only, never merged.

Usage: off.py <path:line>..."""
import sys, collections
by = collections.defaultdict(list)
for site in sys.argv[1:]:
    path, line = site.rsplit(":", 1)
    by[path].append(int(line))
for path, lines in by.items():
    text = open(path).read().split("\n")
    for n in lines:
        l = text[n - 1]
        if "#[cfg(debug_assertions)]" in l:
            text[n - 1] = l.replace("#[cfg(debug_assertions)]", "#[cfg(any())]")
        elif "debug_assert!(" in l:
            text[n - 1] = l.replace("debug_assert!(", "let _ = || assert!(", 1) + " // default: turned off for a measurement"
        else:
            sys.exit(f"{path}:{n} is no debug check: {l}")
    open(path, "w").write("\n".join(text))
    print(path, lines)
