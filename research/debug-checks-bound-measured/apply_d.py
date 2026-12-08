"""apply_any.py on the head of arch-catch-up-one-in-three (measurement only, never merged): every site but the catch-up
check found by its text; the catch-up check, now under the count of its turns, timed inside that condition, and every
catch-up it may hold counted."""
import os, re
HERE = os.path.dirname(os.path.abspath(__file__))
src = open(os.path.join(HERE, "apply_any.py")).read()
src = src.replace('for f, line, site, how in ns["SITES"]:', 'ns["SITES"] = [s for s in ns["SITES"] if s[2] != 1]\nfor f, line, site, how in ns["SITES"]:', 1)
exec(compile(src, "apply_any.py", "exec"), {"__name__": "__main__", "__file__": os.path.join(HERE, "apply_any.py")})
p = "crates/decide/src/index/kept.rs"
s = open(p).read()
a = "    if caught_up && records.holds_every_entry() {\n        #[cfg(debug_assertions)]\n        if kept.catch_ups % CHECKED_ONE_IN == 1 {\n"
assert s.count(a) == 1
s = s.replace(a, "    if caught_up && records.holds_every_entry() {\n        crate::timing::count(97);\n        #[cfg(debug_assertions)]\n        if kept.catch_ups % CHECKED_ONE_IN == 1 {\n            let _site = crate::timing::Phase::start(1);\n", 1)
open(p, "w").write(s)
print("applied the catch-up check under its turns")
