//! A datum whose versions each name an item (`names_item`), as the owner's words in the talks of a project's items do:
//! which of the versions a round is given are new to its cell and name which item, each item once
//! ([`context::named_items`]), and the round's message, which gives each of them with the item whole after it
//! ([`context::with_items`]). What the item is given as is the loop's to work out as it hands the round out; here it is
//! a text that stands for it.

use std::collections::BTreeMap;

use context::text::fenced;
use decide::{BlockId, Outsider, Pauser, Seq};
use engine::Event;
use support::{Given, Sim, carry};

use crate::support;

/// The flow of a project's architect, as far as these tests need it: `keep`, on the line `main`, is run by the owner's
/// words in the talks of the project's items and by what other projects' architects said, each defined by the
/// repository's file beside the flows and given as its latest twenty entries. Only the first names an item in each.
fn keeper() -> flow::Compiled {
    let flow = "name = \"keeper\"\norder = [\"keep\"]\ndata = [\"talks\", \"architects\"]\n\n\
                [limits]\nruns = 1000\nreturns = 1000\ncalls = 1000\nleaves = 1000\n";
    let mut files = test_support::texts(&[("lines/main.toml", ""), ("blocks/kept.toml", "shown = true\n")]);
    for datum in ["talks", "architects"] {
        let path = support::root().join(format!("data/{datum}.toml"));
        let text = std::fs::read_to_string(&path).expect("the file beside the flows is read");
        files.insert(format!("../data/{datum}.toml"), text);
    }
    let keep = "title = \"Keep the items\"\nkind = \"agent\"\neffort = \"high\"\nline = \"main\"\n\
                task = \"Keep the items.\"\nwatches = [\"talks\", \"architects\"]\noutputs = [\"kept\"]\n\n\
                [kinds]\ntalks = { latest_entries = 20 }\narchitects = { latest_entries = 20 }\n";
    let source = flow::Source {
        flow: flow.to_string(),
        cells: [("keep".to_string(), keep.to_string())].into(),
        files,
    };
    let has = flow::Has {
        sources: ["talks".to_string(), "architects".to_string()].into(),
        ..flow::Has::default()
    };
    flow::compile(&source, &has).expect("the flow of the architect compiles")
}

/// The entry that tells of the owner's message of this number in the talk of this item, in the words of the
/// repository's file of the record (`flow/data/talks.toml`).
fn told(message: u64, item: &str) -> String {
    format!("The owner wrote message {message} in the talk of {item}.")
}

/// What the architect of another project said, in the words of the repository's file of the record
/// (`flow/data/architects.toml`).
const SAID: &str = "The architect of two:\n\nTake #7 first.";

/// The version of the owner's words at this place.
fn talks(at: Seq) -> (BlockId, Seq) {
    (BlockId::from("talks"), at)
}

/// A work of the architect, paused while the owner speaks twice in the talk of #7 and once in that of #9 and another
/// project's architect says something; let on, `keep` is given all four at once. Gives the work and that round.
fn spoken() -> (Sim, Given) {
    let mut sim = support::sim_of(keeper(), support::words());
    sim.take(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    sim.wrote("talks", &told(1, "#7"), None, Outsider::Outside);
    sim.wrote("talks", &told(2, "#7"), None, Outsider::Outside);
    sim.wrote("talks", &told(1, "#9"), None, Outsider::Outside);
    sim.wrote("architects", SAID, None, Outsider::Outside);
    sim.take(Event::Resumed);
    let round = sim.round().expect("the keeping is entered");
    (sim, round)
}

// Of the entries new to the cell, each item is named once, at the latest entry that names it, which comes after what
// each before it said; what another project's architect said, whose file names no item, names none. Once the cell has
// dealt with them, its next round names only the item of the entry new to it since. Fails where an item is named at an
// entry that is not the latest naming it, twice, by a datum that names no item, or again for an entry dealt with.
#[test]
fn each_item_the_new_entries_name_is_named_once_at_the_latest_entry_and_not_again_once_dealt_with() {
    let (mut sim, round) = spoken();
    let at = sim.versions("talks");
    assert_eq!(at.len(), 3);
    assert_eq!(
        context::named_items(&sim.flow, &sim.work, round.run, round.number),
        BTreeMap::from([(talks(at[1]), "#7".to_string()), (talks(at[2]), "#9".to_string())])
    );
    carry(&mut sim, &[]);
    sim.wrote("talks", &told(2, "#9"), None, Outsider::Outside);
    let round = sim.round().expect("the keeping is entered again");
    let at = sim.versions("talks");
    assert_eq!(
        context::named_items(&sim.flow, &sim.work, round.run, round.number),
        BTreeMap::from([(talks(at[3]), "#9".to_string())])
    );
}

// The round's message gives each new entry that names an item with the item whole after it, in the entry's own fence,
// and the item once; an entry before the latest that names the same item, and what another project's architect said,
// are given as they are. The records keep each entry as it was written. Fails where an item is given twice, after an
// entry that is not the latest naming it, apart from its entry, or where the store's entry takes the item in.
#[test]
fn a_round_is_sent_each_new_entry_with_its_item_after_it_once_and_other_entries_as_they_are() {
    let (sim, round) = spoken();
    let named = context::named_items(&sim.flow, &sim.work, round.run, round.number);
    let items: BTreeMap<(BlockId, Seq), String> = (named.iter())
        .map(|(version, item)| {
            (
                version.clone(),
                format!("The item {item}, whole, as the loop worked it out."),
            )
        })
        .collect();
    let mut given_as = BTreeMap::new();
    context::with_items(&sim.work, &mut given_as, &items);
    let changes = sim.changes(&round);
    let carried = context::Carried {
        about: context::sim::FOR,
        main: None,
        compared: &sim.compared,
        changes: &changes,
        against: &BTreeMap::new(),
        given_as: &given_as,
        added: &BTreeMap::new(),
        named: &sim.named,
        results: &BTreeMap::new(),
    };
    let entered = context::enter(
        &sim.flow,
        &sim.words,
        &sim.work,
        round.run,
        round.number,
        &carried,
        sim.begins(&round),
    )
    .expect("the round is entered");
    let text = &entered.text;
    let with = |entry: String, item: &str| {
        fenced(&format!(
            "{entry}\n\nThe item {item}, whole, as the loop worked it out."
        ))
    };
    for given in [
        fenced(&told(1, "#7")),
        with(told(2, "#7"), "#7"),
        with(told(1, "#9"), "#9"),
        fenced(SAID),
    ] {
        assert_eq!(text.matches(&given).count(), 1, "{given} in {text}");
    }
    for item in ["#7", "#9"] {
        let whole = format!("The item {item}, whole");
        assert_eq!(text.matches(&whole).count(), 1, "{item} once in {text}");
    }
    let at = sim.versions("talks");
    assert_eq!(
        sim.content("talks", at[1]),
        told(2, "#7"),
        "the records keep the entry alone"
    );
}
