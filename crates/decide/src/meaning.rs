//! The two rules by which a write gives its block a meaning of its own, in one place for whoever reads the meaning of a
//! version: the walk, the run's standing and the index that says which versions can give one.

/// Whether a write gives its block a meaning of its own, the one reading of meaning (design document
/// `data-and-context`, 9): of a choice, where this write or the version before has a value, where the value is
/// another than the one before, whatever its writer says, its first version always; of any other block, where it
/// matters, or where its writer did not see the meaning it would keep. `over` is the value of the version before, none
/// where there is none; a first version that does not matter says nothing. A write that `says_nothing` gives none,
/// whatever its writer says ([`says_nothing`]).
pub(crate) fn gives_meaning(
    value: Option<&str>,
    over: Option<Option<&str>>,
    matters: bool,
    saw: bool,
    says_nothing: bool,
) -> bool {
    if says_nothing {
        return false;
    }
    match over {
        Some(before) if value.is_some() || before.is_some() => value != before,
        Some(_) => matters || !saw,
        None => value.is_some() || matters,
    }
}

/// Whether a write that holds nothing, with no value and no content but whitespace, says nothing: it stands where no
/// version is before it, where the one before holds nothing too, and, of a block whose versions are entries added to a
/// record, which replace none, wherever it stands. An empty text over content is a clearing, and says something.
pub(crate) fn says_nothing(empty: bool, over_empty: Option<bool>, adds_entries: bool) -> bool {
    empty && (adds_entries || over_empty.is_none_or(|e| e))
}
