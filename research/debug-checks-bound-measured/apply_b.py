"""After apply_any.py on the head of arch-checks-fixed-costs (measurement only, never merged): the parts of the catch-up
check (build, comparison, whole check, and their own parts), of the next-place check, and of the told, latest-version
and stalled checks, each a phase where its check runs it."""
def edit(path, pairs):
    s = open(path).read()
    for a, b, scope in pairs:
        start = s.index(scope) if scope else 0
        k = s.index(a, start)
        assert s.count(a, start) >= 1, (path, a)
        s = s[:k] + b + s[k + len(a):]
    open(path, "w").write(s)

T = "crate::timing::"
check = "let _site = crate::timing::Phase::start(1);"
edit("crates/decide/src/index/kept.rs", [
    ("            let whole = Index::of(records);\n",
     f"            let whole = {{ let _s = {T}Phase::start(44); Index::of(records) }};\n"
     f"            {{ let _s = {T}Phase::start(83); probe_eq(&kept.index, &whole); }}\n", check),
    ("                kept.index == whole,\n", f"                {{ let _s = {T}Phase::start(45); kept.index == whole }},\n", check),
    ("                    *checked == check(records, &whole),\n",
     f"                    {{ let _s = {T}Phase::start(46); *checked == check(records, &whole) }},\n", check),
])
s = open("crates/decide/src/index/kept.rs").read()
s = s.replace("/// The index of the records built anew, with how many entries it read: every one.\nfn anew(", '''/// Measurement only: the comparison of two indexes field by field, each group of fields a phase of its own, every
/// field compared as `PartialEq for Index` compares it.
fn probe_eq(a: &Index, b: &Index) -> bool {
    macro_rules! group {
        ($site:expr, $($field:ident),*) => {{
            let _s = crate::timing::Phase::start($site);
            true $(&& a.$field == b.$field)*
        }};
    }
    let cells = {
        let _s = crate::timing::Phase::start(76);
        super::alike_but_nothing(&a.cells, &b.cells, &super::CellAt::default())
    };
    let all = [
        group!(73, latest, orderly, asked_in_order, own_letting_on, landed),
        group!(74, runs),
        group!(75, did),
        cells,
        group!(77, blocks),
        group!(78, halts, open_halts),
        group!(79, questions, unanswered),
        group!(80, pauses, everything, marks, marked_unread),
    ];
    all.iter().all(|same| *same)
}

/// The index of the records built anew, with how many entries it read: every one.
fn anew(''', 1)
assert "fn probe_eq" in s
open("crates/decide/src/index/kept.rs", "w").write(s)

of = "    pub(crate) fn of(records: &Records) -> Index {"
edit("crates/decide/src/index.rs", [
    ("""        let mut index = Index {
            latest: kept::latest_of_every_entry(records),
            runs: Runs::of(records),
            ..Index::default()
        };
""", f"""        let p = {T}sub(44, 56);
        let latest = kept::latest_of_every_entry(records);
        drop(p);
        let p = {T}sub(44, 57);
        let runs = Runs::of(records);
        drop(p);
        let p = {T}sub(44, 58);
        let mut index = Index {{
            latest,
            runs,
            ..Index::default()
        }};
""", of),
    ("        // A person's and the outside's writes go in first,", f"        drop(p);\n        let p = {T}sub(44, 59);\n        // A person's and the outside's writes go in first,", of),
    ("        // What each cell keeps of what its runs that finished did,", f"        drop(p);\n        let p = {T}sub(44, 60);\n        // What each cell keeps of what its runs that finished did,", of),
    ("        let mut let_go: BTreeMap<CellId, Vec<Seq>> = BTreeMap::new();", f"        drop(p);\n        let p = {T}sub(44, 61);\n        let mut let_go: BTreeMap<CellId, Vec<Seq>> = BTreeMap::new();", of),
    ("        let mut asked: BTreeMap<String, questions::Entries> = BTreeMap::new();", f"        drop(p);\n        let p = {T}sub(44, 62);\n        let mut asked: BTreeMap<String, questions::Entries> = BTreeMap::new();", of),
    ("        let mut pauses: Vec<usize> = (0..records.pauses.len()).collect();", f"        drop(p);\n        let p = {T}sub(44, 63);\n        let mut pauses: Vec<usize> = (0..records.pauses.len()).collect();", of),
    ("        index.orderly = orderly(records, &index);", f"        drop(p);\n        let p = {T}sub(44, 64);\n        index.orderly = orderly(records, &index);", of),
    ("        index.asked_in_order = asked_in_order(records);\n        index\n", f"        index.asked_in_order = asked_in_order(records);\n        drop(p);\n        index\n", of),
])
chk = "pub(crate) fn check(records: &Records, index: &Index) -> Result<(), RecordFault> {"
edit("crates/decide/src/index.rs", [
    (chk + "\n", chk + f"\n    let phase = {T}sub(46, 65);\n", None),
    ("    let mut finished = BTreeSet::new();\n", f"    drop(phase);\n    let phase = {T}sub(46, 66);\n    let mut finished = BTreeSet::new();\n", chk),
    ("    let halted = |halt: &HaltId|", f"    drop(phase);\n    let phase = {T}sub(46, 67);\n    let halted = |halt: &HaltId|", chk),
    ("    // Whether a place is taken twice, by every place sorted once;", f"    drop(phase);\n    let phase = {T}sub(46, 68);\n    // Whether a place is taken twice, by every place sorted once;", chk),
    ("    for p in records.put_in.tail_from(0) {\n", f"    drop(phase);\n    let phase = {T}sub(46, 69);\n    for p in records.put_in.tail_from(0) {{\n", chk),
    ("    for a in records.answers.tail_from(0) {\n", f"    drop(phase);\n    let phase = {T}sub(46, 70);\n    for a in records.answers.tail_from(0) {{\n", chk),
    ("    // A reopen and the cancel before it come in turn", f"    drop(phase);\n    let phase = {T}sub(46, 71);\n    // A reopen and the cancel before it come in turn", chk),
    ("    Ok(())\n", "    drop(phase);\n    Ok(())\n", chk),
])
W = "decide::timing::"
edit("crates/work/src/lib.rs", [
    ("let own = own_lists!(self, latest_of_every_entry,);", f"let own = {{ let _s = {W}Phase::start(48); own_lists!(self, latest_of_every_entry,) }};", "Phase::start(12);"),
    ("self.records.latest_place().max(own)", f"{{ let _s = {W}Phase::start(47); self.records.latest_place() }}.max(own)", "Phase::start(12);"),
])
# The latest-version check: the copy before the place, and the reading of its versions.
edit("crates/decide/src/view.rs", [
    ("    let copied = before.map(|before| records.before(before));\n",
     f"    let p = {T}sub(6, 84);\n    let copied = before.map(|before| records.before(before));\n    drop(p);\n    let _p = {T}sub(6, 85);\n",
     "fn copied_places(records: &Records, block: &BlockId, before: Option<Seq>) -> Vec<Seq> {"),
])
# The stalled check: the copy of the records with the finish, and the walk on it; the told check: the copy now, and
# the reading of what the run was told.
edit("crates/decide/src/walk.rs", [
    ("                    let mut with = records.clone();\n                    with.push_finished(finish.clone());\n                    assert!(\n                        decision == decide_in(flow, &with, Room::FREE),",
     f"                    let p = {T}sub(10, 86);\n                    let mut with = records.clone();\n                    with.push_finished(finish.clone());\n                    drop(p);\n                    assert!(\n                        {{ let _s = {T}sub(10, 87); decision == decide_in(flow, &with, Room::FREE) }},",
     "Phase::start(10);"),
    ("                let copy_now = before.map(|before| {",
     f"                let p = {T}sub(11, 88);\n                let copy_now = before.map(|before| {{", "Phase::start(11);"),
    ("                let walk = match &copy_now {", f"                drop(p);\n                let walk = match &copy_now {{", "Phase::start(11);"),
    ("                let copied = walk.ix().run(run).map(|r| told_on(flow, &walk, &began, &r));",
     f"                let copied = {{ let _s = {T}sub(11, 89); walk.ix().run(run).map(|r| told_on(flow, &walk, &began, &r)) }};", "Phase::start(11);"),
])
print("applied the parts' probe")
