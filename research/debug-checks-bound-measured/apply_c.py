"""After apply_any.py on the head of arch-latest-version-copy (measurement only, never merged): the copies kept with the
index counted, with their entries and the most kept at once, and the latest-version check's readings of them, by
whether a copy was made for them, a kept one read, or one made outside the kept ones."""
def edit(path, a, b):
    s = open(path).read()
    assert s.count(a) == 1, (path, a)
    open(path, "w").write(s.replace(a, b, 1))

T = "crate::timing::"
edit("crates/decide/src/index/kept.rs",
     "            let copy = self.records.before(at);\n",
     f"            let copy = self.records.before(at);\n            {T}count(90);\n            {T}count_n(91, copy.entry_places().count() as u64);\n")
edit("crates/decide/src/index/kept.rs",
     "        Arc::clone(copy)\n    }\n",
     f"        let copy = Arc::clone(copy);\n        {T}max_of(96, kept.len() as u64);\n        copy\n    }}\n")
edit("crates/decide/src/view.rs",
     "        let copy = checked.copy_before(at);\n",
     f"        let made = {T}calls(90);\n        let copy = checked.copy_before(at);\n        {T}count(94);\n        if {T}calls(90) > made {{\n            {T}count(92);\n        }}\n")
edit("crates/decide/src/view.rs",
     "        return copied_places(records, block, before).last().copied();\n",
     f"        {T}count(95);\n        return copied_places(records, block, before).last().copied();\n")
print("applied the count of the copies")
