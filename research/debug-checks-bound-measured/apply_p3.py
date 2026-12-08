"""After apply.py and apply_p2.py on H (measurement only, never merged): the parts of building an index anew, of the
whole check and of the comparison, each a phase where the catch-up check runs them, and each catch-up counted by a key
read in O(24): the kept index's number, the lengths reached and whether a check is kept, with and without the entries
added."""
def edit(path, pairs):
    s = open(path).read()
    for a, b, scope in pairs:
        start = s.index(scope) if scope else 0
        end = s.index("\n}\n", start) if scope else len(s)
        k = s.index(a, start)
        assert k < end, (path, a, "past its scope")
        s = s[:k] + b + s[k + len(a):]
    open(path, "w").write(s)

of = "    pub(crate) fn of(records: &Records) -> Index {"
T = "crate::timing::"
edit("crates/decide/src/index.rs", [
    ("""        let mut index = Index {
            latest: records.entry_places().max(),
            runs: Runs::of(records),
            ..Index::default()
        };
""", f"""        let p = {T}sub(44, 56);
        let latest = records.entry_places().max();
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
    ("    let places = records.entry_places();\n", f"    drop(phase);\n    let phase = {T}sub(46, 68);\n    let places = records.entry_places();\n", chk),
    ("    for p in records.put_in.tail_from(0) {\n", f"    drop(phase);\n    let phase = {T}sub(46, 69);\n    for p in records.put_in.tail_from(0) {{\n", chk),
    ("    for a in records.answers.tail_from(0) {\n", f"    drop(phase);\n    let phase = {T}sub(46, 70);\n    for a in records.answers.tail_from(0) {{\n", chk),
    ("    // A reopen and the cancel before it come in turn", f"    drop(phase);\n    let phase = {T}sub(46, 71);\n    // A reopen and the cancel before it come in turn", chk),
    ("    Ok(())\n", "    drop(phase);\n    Ok(())\n", chk),
])

kept = "crates/decide/src/index/kept.rs"
edit(kept, [
    ("    holding: BTreeMap<String, CellId>,\n", "    holding: BTreeMap<String, CellId>,\n    /// Measurement only: the number of this state of the index.\n    probe_id: u64,\n", "struct Kept {"),
    ("            holding,\n", "            holding,\n            probe_id: _,\n", "impl Clone for Kept {"),
    ("            holding: holding.clone(),\n", f"            holding: holding.clone(),\n            probe_id: {T}next_id(),\n", "impl Clone for Kept {"),
    ("            holding,\n", f"            holding,\n            probe_id: {T}next_id(),\n", "    fn of(records: &Records) -> Kept {"),
    ("crate::timing::set_from(kept.lists.map(|l| l.len as u64));", "crate::timing::set_from(kept.probe_id, kept.lists.map(|l| l.len as u64));", "fn brought_up("),
    ("                        Some(read) => (kept, read, true),\n", f"                        Some(read) => {{\n                            Arc::make_mut(&mut kept).probe_id = {T}next_id();\n                            (kept, read, true)\n                        }}\n", "fn brought_up("),
    ("            let whole = { let _s = crate::timing::Phase::start(44); Index::of(records) };\n",
     "            let whole = { let _s = crate::timing::Phase::start(44); Index::of(records) };\n"
     f"            {T}catch_up_id_key(kept.lists.map(|l| l.len as u64), kept.checked.get().is_some(), probe_added_hash(records, {T}from_lengths()));\n"
     f"            {{ let _s = {T}Phase::start(83); probe_eq(&kept.index, &whole); }}\n", "fn brought_up("),
])
s = open(kept).read()
s = s.replace("/// The index of the records built anew, with how many entries it read: every one.\nfn anew(", '''/// Measurement only: a hash of the entries added to each list after the lengths given.
fn probe_added_hash(r: &Records, from: [u64; 24]) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    macro_rules! hash_of {
        ($list:expr, $position:expr, $at:expr) => {{
            for e in $list.tail_from(from[$position] as usize) {
                std::hash::Hash::hash(&format!("{e:?}"), &mut h);
            }
            0u8
        }};
    }
    let _all: [u8; 24] = each_list!(r, hash_of);
    std::hash::Hasher::finish(&h)
}

/// Measurement only: the comparison of two indexes field by field, each group of fields a phase of its own, every
/// field compared.
fn probe_eq(a: &Index, b: &Index) -> bool {
    macro_rules! group {
        ($site:expr, $($field:ident),*) => {{
            let _s = crate::timing::Phase::start($site);
            true $(&& a.$field == b.$field)*
        }};
    }
    let all = [
        group!(73, latest, orderly, asked_in_order, own_letting_on, landed),
        group!(74, runs),
        group!(75, did),
        group!(76, cells),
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
open(kept, "w").write(s)
print("applied part 2's second probe")
