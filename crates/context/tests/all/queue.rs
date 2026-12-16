//! A record of entries a cell watches and takes as its new entries up to a bound (`new_entries`, design document
//! `data-and-context`, 8 and 17): a round is given the earliest new entries up to the bound, which are those its run was
//! told of, and told how many later ones wait; why it is run names those it was told of by the first, the last and how
//! many; and only the items of the entries given are named. The next run is given the later ones.

use std::collections::BTreeMap;

use context::Entered;
use decide::{BlockId, Outsider, Pauser, Seq};
use engine::{Event, Fill};
use support::{Given, Sim, carry};

use crate::support;

/// The flow of a project's architect, as far as these tests need it: `keep`, on the line `main`, is run by the owner's
/// words in the talks of the project's items, defined by the repository's file beside the flows, and takes them as its
/// new entries, up to `most`.
fn keeper(most: u32) -> flow::Compiled {
    let flow = "name = \"keeper\"\norder = [\"keep\"]\ndata = [\"talks\"]\n\n\
                [limits]\nruns = 1000\nreturns = 1000\ncalls = 1000\nleaves = 1000\n";
    let mut files = test_support::texts(&[("lines/main.toml", ""), ("blocks/kept.toml", "shown = true\n")]);
    let path = support::root().join("data/talks.toml");
    let text = std::fs::read_to_string(&path).expect("the file beside the flows is read");
    files.insert("../data/talks.toml".to_string(), text);
    let keep = format!(
        "title = \"Keep the items\"\nkind = \"agent\"\neffort = \"high\"\nline = \"main\"\n\
         task = \"Keep the items.\"\nwatches = [\"talks\"]\noutputs = [\"kept\"]\n\n\
         [kinds]\ntalks = {{ new_entries = {most} }}\n"
    );
    let source = flow::Source {
        flow: flow.to_string(),
        cells: [("keep".to_string(), keep)].into(),
        files,
    };
    let has = flow::Has {
        sources: ["talks".to_string()].into(),
        ..flow::Has::default()
    };
    flow::compile(&source, &has).expect("the flow of the architect compiles")
}

/// The entry that tells of the owner's first message in the talk of this item, in the words of the repository's file
/// of the record (`flow/data/talks.toml`).
fn told(item: u64) -> String {
    format!("The owner wrote message 1 in the talk of #{item}.")
}

/// A work of the architect, paused while the owner speaks in the talks of these items, one message each; let on, its
/// first round is given. Gives the work and that round.
fn spoken(most: u32, items: &[u64]) -> (Sim, Given) {
    let mut sim = support::sim_of(keeper(most), support::words());
    sim.take(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    for item in items {
        sim.wrote("talks", &told(*item), None, Outsider::Outside);
    }
    sim.take(Event::Resumed);
    let round = sim.round().expect("the keeping is entered");
    (sim, round)
}

/// The versions of the datum the entry fills into the session whole, in order.
fn filled(entered: &Entered, datum: &str) -> Vec<Seq> {
    (entered.fills.iter())
        .filter_map(|fill| match fill {
            Fill::Whole { block, version } if block.as_str() == datum => Some(*version),
            _ => None,
        })
        .collect()
}

/// The line of why the round is run that names the owner's words, with what it says of their versions.
fn why(versions: &str) -> String {
    format!("\n- `talks`{versions}")
}

// Three entries and a bound of two: the first round is given the first two, in a session that holds nothing as in one
// that goes on, is told that one later entry waits, is told of those two as the versions new to it, and is named only
// their items. Dealt with, the next round is given the third alone, and told of nothing waiting. Fails where a round
// is given the latest, an entry not given is named or its item given, or an entry is given twice.
#[test]
fn a_round_is_given_the_earliest_new_entries_up_to_its_bound_and_the_next_the_later_ones() {
    let (mut sim, round) = spoken(2, &[7, 8, 9]);
    let at = sim.versions("talks");
    for anew in [false, true] {
        let entered = sim.enter(&round, anew);
        let text = &entered.text;
        assert_eq!(filled(&entered, "talks"), at[..2].to_vec(), "{text}");
        assert!(text.contains(&told(7)) && text.contains(&told(8)), "{text}");
        assert!(!text.contains(&told(9)), "{text}");
        let later = "One later version of `talks`, new to you, is not given here";
        assert!(text.contains(later), "{text}");
        let named = why(", 2 versions changed their meaning, from version 1 to version 2");
        assert!(text.contains(&named), "{text}");
    }
    assert_eq!(
        context::named_items(&sim.flow, &sim.work, round.run, round.number),
        BTreeMap::from([
            ((BlockId::from("talks"), at[0]), "#7".to_string()),
            ((BlockId::from("talks"), at[1]), "#8".to_string()),
        ])
    );
    carry(&mut sim, &[]);
    let round = sim.round().expect("the keeping is entered again for the entry left");
    let entered = sim.enter(&round, sim.begins(&round));
    let text = &entered.text;
    assert_eq!(filled(&entered, "talks"), vec![at[2]], "{text}");
    assert!(!text.contains("not given here"), "{text}");
    let named = why(", new since version 2, version 3 changed its meaning");
    assert!(text.contains(&named), "{text}");
    assert_eq!(
        context::named_items(&sim.flow, &sim.work, round.run, round.number),
        BTreeMap::from([((BlockId::from("talks"), at[2]), "#9".to_string())])
    );
    carry(&mut sim, &[]);
    assert!(sim.round().is_none(), "every entry is dealt with");
}

// Ten entries and a bound of eight: why the round is run names the eight it was told of by the first, the last and how
// many, and the round is told that two later ones wait. Fails where every version is named one by one, or where the
// later two are named among those that ran it.
#[test]
fn why_a_round_is_run_names_the_entries_it_was_told_of_by_the_first_the_last_and_how_many() {
    let items: Vec<u64> = (1..=10).collect();
    let (sim, round) = spoken(8, &items);
    let entered = sim.enter(&round, sim.begins(&round));
    let text = &entered.text;
    let named = why(", 8 versions changed their meaning, from version 1 to version 8");
    assert!(text.contains(&named), "{text}");
    assert!(
        text.contains("2 later versions of `talks`, new to you, are not given here"),
        "{text}"
    );
    assert_eq!(filled(&entered, "talks").len(), 8, "{text}");
}
