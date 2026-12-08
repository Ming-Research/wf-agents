"""After apply.py on H (measurement only, never merged): the catch-up check split into its build, its comparison and its
whole check, each catch-up counted by what it is so that repeats show, and the next-place check `tick` split into the
records' latest place and the walk of the work's own lists, with how many entries those hold."""
def edit(path, pairs):
    s = open(path).read()
    for a, b, scope in pairs:
        start = s.index(scope) if scope else 0
        k = s.index(a, start)
        assert s.count(a, start) >= 1, (path, a)
        s = s[:k] + b + s[k + len(a):]
    open(path, "w").write(s)

check = "let _site = crate::timing::Phase::start(1);"
edit("crates/decide/src/index/kept.rs", [
    ("                    let mut kept = kept;\n",
     "                    let mut kept = kept;\n                    crate::timing::set_from(kept.lists.map(|l| l.len as u64));\n", None),
    ("            let whole = Index::of(records);\n",
     "            crate::timing::catch_up_key(records, kept.checked.get().is_some(), kept.lists.map(|l| l.len as u64));\n"
     "            let whole = { let _s = crate::timing::Phase::start(44); Index::of(records) };\n", check),
    ("                kept.index == whole,\n",
     "                { let _s = crate::timing::Phase::start(45); kept.index == whole },\n", check),
    ("                    *checked == check(records, &whole),\n",
     "                    { let _s = crate::timing::Phase::start(46); *checked == check(records, &whole) },\n", check),
])
own = ["sessions", "filled", "ran", "measured", "left_behind", "said_sessions", "pinged", "forked", "fork_began", "began_on",
       "timed", "short_of_time", "pulls", "merges", "flows", "kept_time", "talked", "remarks", "made_again"]
lens = " + ".join(f"self.{l}.len()" for l in own)
edit("crates/work/src/lib.rs", [
    ("                let latest =\n                    decide::uncounted(|| self.records.latest_place().max(self.own_places(Extent::Whole).max()));\n",
     f"                decide::timing::count_n(53, ({lens}) as u64);\n"
     "                let latest = decide::uncounted(|| {\n"
     "                    let a = { let _s = decide::timing::Phase::start(47); self.records.latest_place() };\n"
     "                    let b = { let _s = decide::timing::Phase::start(48); self.own_places(Extent::Whole).max() };\n"
     "                    a.max(b)\n"
     "                });\n", "decide::timing::Phase::start(12);"),
])
print("applied part 2's probe")
