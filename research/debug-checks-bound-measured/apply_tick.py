"""On the head of arch-tick-check-flat (measurement only, never merged): the probe's module, allocator and settings as
apply.py puts them, with no site of its own, and the next-place check timed with its two parts, as apply_p2.py timed
them on the base, so that the same probe counts the check before and after."""
import os, re
HERE = os.path.dirname(os.path.abspath(__file__))
src = open(os.path.join(HERE, "apply.py")).read()
src = re.sub(r"SITES = \[.*?\n\]\n", "SITES = []\n", src, count=1, flags=re.S)
exec(compile(src, "apply.py", "exec"))
p = "crates/work/src/lib.rs"
s = open(p).read()
a = """        #[cfg(debug_assertions)]
        {
            if self.holds_every_entry() {
                let latest = decide::uncounted(|| {
                    let own = own_lists!(self, latest_of_every_entry,);
                    self.records.latest_place().max(own)
                });
"""
assert s.count(a) == 1
b = """        #[cfg(debug_assertions)]
        {
            let _site = decide::timing::Phase::start(12);
            if self.holds_every_entry() {
                let latest = decide::uncounted(|| {
                    let own = { let _s = decide::timing::Phase::start(48); own_lists!(self, latest_of_every_entry,) };
                    { let _s = decide::timing::Phase::start(47); self.records.latest_place() }.max(own)
                });
"""
s = s.replace(a, b, 1)
open(p, "w").write(s)
print("applied the probe of the next-place check")
