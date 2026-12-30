use std::collections::BTreeMap;

use store::First;
use work::Time;

use super::*;

fn n(numbers: &[u64]) -> Vec<ItemNumber> {
    numbers.iter().copied().map(ItemNumber).collect()
}

/// How far an item's work has gone, as far as a change of the item is judged: its last cell has no run open, one is
/// open with no round under way and no merge request sent, one is open with a round under way, one is open with a merge
/// request sent that has no answer, or it has ended (a work whose merge request landed has ended as merged).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gone {
    Going,
    Merging,
    MergeUnderWay,
    MergeInDoubt,
    Ended(End),
}

impl Gone {
    /// Whether a run of the last cell is open.
    fn merging(self) -> bool {
        matches!(self, Gone::Merging | Gone::MergeUnderWay | Gone::MergeInDoubt)
    }

    /// Whether the merge may be on main: the request has no answer.
    fn may_have_landed(self) -> bool {
        matches!(self, Gone::MergeInDoubt)
    }
}

fn planned(number: u64, on: &[u64], gone: Gone) -> Planned {
    let first = First {
        title: format!("item {number}"),
        level: Some("2".to_string()),
        project: Some("one".to_string()),
        depends_on: n(on),
        tags: vec!["engine".to_string()],
        continues: None,
    };
    Planned {
        item: Item::new(ItemNumber(number), Time(0), first, Vec::new()),
        merging: gone.merging(),
        reserved: false,
        merge_under_way: gone == Gone::MergeUnderWay,
        merge_may_have_landed: gone.may_have_landed(),
        ended: match gone {
            Gone::Ended(end) => Some(end),
            _ => None,
        },
        letting_go: false,
        placed: false,
        starts: true,
        root_level: None,
        main_dependent: None,
    }
}

/// The items 1 to 5, none ended or merging: 2 depends on 1, 3 on 2, 4 on 1 and 3, and 5 on nothing.
fn graph() -> BTreeMap<ItemNumber, Planned> {
    [(1, n(&[])), (2, n(&[1])), (3, n(&[2])), (4, n(&[1, 3])), (5, n(&[]))]
        .into_iter()
        .map(|(item, on)| {
            let on: Vec<u64> = on.iter().map(|i| i.0).collect();
            (ItemNumber(item), planned(item, &on, Gone::Going))
        })
        .collect()
}

fn with(mut items: BTreeMap<ItemNumber, Planned>, number: u64, gone: Gone) -> BTreeMap<ItemNumber, Planned> {
    let p = items.get_mut(&ItemNumber(number)).expect("the item is there");
    p.merging = gone.merging();
    p.merge_under_way = gone == Gone::MergeUnderWay;
    p.merge_may_have_landed = gone.may_have_landed();
    p.ended = match gone {
        Gone::Ended(end) => Some(end),
        _ => None,
    };
    items
}

fn one(items: &BTreeMap<ItemNumber, Planned>, number: u64, asked: Asked) -> Result<bool, Refused> {
    match judge(items, &[(ItemNumber(number), asked)]) {
        Ok(changed) => Ok(changed[0]),
        Err(mut refused) => Err(refused.remove(0).why),
    }
}

fn judged(number: u64, gone: Gone, change: ItemChange) -> Result<bool, Refused> {
    one(&with(graph(), number, gone), number, Asked::Item(change))
}

fn unchangeable(why: Unchangeable) -> Result<bool, Refused> {
    Err(Refused::Unchangeable(why))
}

#[test]
fn a_circle_is_refused_with_the_way_round_it() {
    let circle = |way: &[u64]| unchangeable(Unchangeable::Circle(n(way)));
    assert_eq!(
        judged(1, Gone::Going, ItemChange::DependsOn(ItemNumber(4))),
        circle(&[4, 1])
    );
    assert_eq!(
        judged(2, Gone::Going, ItemChange::DependsOn(ItemNumber(3))),
        circle(&[3, 2])
    );
    assert_eq!(
        judged(2, Gone::Going, ItemChange::DependsOn(ItemNumber(4))),
        circle(&[4, 3, 2])
    );
    assert_eq!(
        judged(5, Gone::Going, ItemChange::DependsOn(ItemNumber(5))),
        circle(&[5])
    );
    assert_eq!(judged(5, Gone::Going, ItemChange::DependsOn(ItemNumber(4))), Ok(true));
    assert_eq!(judged(3, Gone::Going, ItemChange::DependsOn(ItemNumber(5))), Ok(true));
}

#[test]
fn what_the_item_is_already_is_no_change_and_no_refusal() {
    assert_eq!(judged(2, Gone::Going, ItemChange::Title("item 2".into())), Ok(false));
    assert_eq!(judged(2, Gone::Going, ItemChange::Level("2".into())), Ok(false));
    assert_eq!(judged(4, Gone::Going, ItemChange::DependsOn(ItemNumber(3))), Ok(false));
    assert_eq!(judged(4, Gone::Going, ItemChange::Tagged("engine".into())), Ok(false));
}

#[test]
fn the_root_of_a_project_takes_its_level_and_no_other() {
    let mut items = graph();
    items.get_mut(&ItemNumber(1)).unwrap().root_level = Some("3".to_string());
    let level = |level: &str| one(&items, 1, Asked::Item(ItemChange::Level(level.into())));
    assert_eq!(level("2"), unchangeable(Unchangeable::RootLevel("3".to_string())));
    assert_eq!(level("1"), unchangeable(Unchangeable::RootLevel("3".to_string())));
    assert_eq!(level("3"), Ok(true), "the root level, an item put right");
    // The same level change of another item, or of a flow that holds its items to none, is taken.
    assert_eq!(one(&items, 4, Asked::Item(ItemChange::Level("2".into()))), Ok(false));
    assert_eq!(one(&items, 4, Asked::Item(ItemChange::Level("1".into()))), Ok(true));
}

#[test]
fn a_started_work_takes_a_dependency_a_title_a_level_and_tags_and_gives_a_dependency_up() {
    assert_eq!(judged(4, Gone::Going, ItemChange::DependsOn(ItemNumber(5))), Ok(true));
    assert_eq!(
        judged(4, Gone::Going, ItemChange::NoLongerDependsOn(ItemNumber(3))),
        Ok(true)
    );
    assert_eq!(judged(4, Gone::Going, ItemChange::Title("less".into())), Ok(true));
    assert_eq!(judged(4, Gone::Going, ItemChange::Level("3".into())), Ok(true));
    assert_eq!(judged(4, Gone::Going, ItemChange::Tagged("page".into())), Ok(true));
    assert_eq!(judged(4, Gone::Going, ItemChange::Untagged("engine".into())), Ok(true));
    // A circle is refused for it as for any item.
    assert_eq!(
        judged(1, Gone::Going, ItemChange::DependsOn(ItemNumber(4))),
        unchangeable(Unchangeable::Circle(n(&[4, 1])))
    );
}

#[test]
fn a_work_merging_takes_no_dependency_on_an_item_that_has_not_ended_and_all_else() {
    let merging = |on: u64| unchangeable(Unchangeable::Merging(ItemNumber(on)));
    assert_eq!(
        judged(4, Gone::Merging, ItemChange::DependsOn(ItemNumber(5))),
        merging(5)
    );
    // An item that depends on it already is no change; one that has ended holds nothing.
    assert_eq!(
        judged(4, Gone::Merging, ItemChange::DependsOn(ItemNumber(3))),
        Ok(false)
    );
    let items = with(with(graph(), 4, Gone::Merging), 5, Gone::Ended(End::Cancelled));
    assert_eq!(
        one(&items, 4, Asked::Item(ItemChange::DependsOn(ItemNumber(5)))),
        Ok(true)
    );
    let items = with(with(graph(), 4, Gone::Merging), 5, Gone::Ended(End::Merged));
    assert_eq!(
        one(&items, 4, Asked::Item(ItemChange::DependsOn(ItemNumber(5)))),
        Ok(true)
    );
    assert_eq!(
        judged(4, Gone::Merging, ItemChange::NoLongerDependsOn(ItemNumber(3))),
        Ok(true)
    );
    assert_eq!(judged(4, Gone::Merging, ItemChange::Title("less".into())), Ok(true));
    // Once its run is over, it is no work that merges: it takes the item, as any started work does.
    assert_eq!(judged(4, Gone::Going, ItemChange::DependsOn(ItemNumber(5))), Ok(true));
}

fn continuing(number: u64, placed: bool, starts: bool, what: Option<Continues>) -> Result<bool, Refused> {
    let mut items = graph();
    let planned = items.get_mut(&ItemNumber(number)).expect("the item is there");
    planned.placed = placed;
    planned.starts = starts;
    one(&items, number, Asked::Item(ItemChange::Continues(what)))
}

fn branch(name: &str) -> Option<Continues> {
    Some(Continues::Branch(name.to_string()))
}

#[test]
fn an_item_comes_to_continue_a_branch_or_a_pull_request_and_to_continue_nothing_again() {
    assert_eq!(continuing(2, false, true, branch("old")), Ok(true));
    assert_eq!(continuing(2, false, true, Some(Continues::Pull(226))), Ok(true));
    // An item that continues nothing is not changed by being made to continue nothing.
    assert_eq!(continuing(2, false, true, None), Ok(false));
    let mut items = graph();
    let judged = judge(
        &items,
        &[
            (ItemNumber(2), Asked::Item(ItemChange::Continues(branch("old")))),
            (ItemNumber(2), Asked::Item(ItemChange::Continues(branch("old")))),
            (ItemNumber(2), Asked::Item(ItemChange::Continues(None))),
        ],
    );
    assert_eq!(judged, Ok(vec![true, false, true]));
    items.get_mut(&ItemNumber(2)).expect("the item is there").item.continues = branch("old");
    assert_eq!(one(&items, 2, Asked::Item(ItemChange::Continues(None))), Ok(true));
}

#[test]
fn what_an_item_continues_changes_until_its_branch_is_made_and_not_after() {
    // A work that started a run, as one whose start was refused has, is not yet placed.
    let mut items = with(graph(), 2, Gone::Going);
    assert_eq!(
        one(&items, 2, Asked::Item(ItemChange::Continues(branch("old")))),
        Ok(true)
    );
    items.get_mut(&ItemNumber(2)).expect("the item is there").placed = true;
    assert_eq!(
        one(&items, 2, Asked::Item(ItemChange::Continues(branch("old")))),
        unchangeable(Unchangeable::Placed)
    );
    assert_eq!(
        one(&items, 2, Asked::Item(ItemChange::Continues(None))),
        unchangeable(Unchangeable::Placed)
    );
}

#[test]
fn an_item_whose_flow_has_no_start_cannot_continue_anything_and_can_be_made_to_continue_nothing() {
    assert_eq!(continuing(2, false, false, branch("old")), Err(Refused::NoStart));
    assert_eq!(continuing(2, false, false, None), Ok(false));
}

#[test]
fn a_name_that_is_no_branch_is_refused() {
    for name in [
        "", "-x", "a b", "a\tb", "a:b", "a?b", "a*b", "a[b", "a~b", "a^b", "a\\b", "a..b", "a//b", "/a", "a/", ".a",
        "a.", "a.lock", "a@{b", "@",
    ] {
        assert_eq!(
            continuing(2, false, true, branch(name)),
            Err(Refused::BadContinues(Continues::Branch(name.to_string()))),
            "{name:?}"
        );
    }
    assert_eq!(
        continuing(2, false, true, Some(Continues::Pull(0))),
        Err(Refused::BadContinues(Continues::Pull(0)))
    );
    for name in ["work-226-0a1b2c3d", "feature/x", "a.b", "v1_2", "ünï"] {
        assert_eq!(continuing(2, false, true, branch(name)), Ok(true), "{name:?}");
    }
}

/// Whether git takes `refs/heads/<name>` as the name of a reference: `git check-ref-format`, which is what decides the
/// names a branch may have.
fn git_takes(name: &str) -> bool {
    std::process::Command::new("git")
        .args(["check-ref-format", &format!("refs/heads/{name}")])
        .status()
        .expect("git runs")
        .success()
}

#[test]
fn no_name_git_refuses_for_a_branch_is_taken_for_one_an_item_continues() {
    let mut taken_wrongly = Vec::new();
    for name in [
        // A part of the name, between slashes, may not begin with a dot or end with `.lock`.
        "a/.b",
        "a/./b",
        "a/.hidden/c",
        "a.lock/b",
        "a/b.lock/c",
        "a/.lock/b",
        // The names git takes, which an item may continue.
        "feature/x",
        "a./b",
        "a/@",
        "a@b",
        "a{b",
        "a\u{a0}b",
        "work-226-0a1b2c3d",
    ] {
        let taken = continuing(2, false, true, branch(name)) == Ok(true);
        if taken && !git_takes(name) {
            taken_wrongly.push(name);
        }
    }
    assert!(
        taken_wrongly.is_empty(),
        "names git refuses for a branch, that an item may continue: {taken_wrongly:?}"
    );
    for name in ["feature/x", "a./b", "a@b", "a{b", "a\u{a0}b", "work-226-0a1b2c3d"] {
        assert!(git_takes(name), "{name}: the reference of this test is wrong");
        assert_eq!(continuing(2, false, true, branch(name)), Ok(true), "{name}");
    }
}

#[test]
fn an_ended_work_takes_no_change_of_what_it_continues() {
    for end in [End::Merged, End::Cancelled, End::MergedOutside] {
        let items = with(graph(), 5, Gone::Ended(end));
        assert_eq!(
            one(&items, 5, Asked::Item(ItemChange::Continues(branch("old")))),
            unchangeable(Unchangeable::Ended(end))
        );
    }
}

#[test]
fn an_ended_work_takes_no_change_and_no_second_cancel() {
    for end in [End::Merged, End::Cancelled, End::MergedOutside] {
        let ended = unchangeable(Unchangeable::Ended(end));
        assert_eq!(judged(5, Gone::Ended(end), ItemChange::Title("other".into())), ended);
        assert_eq!(judged(5, Gone::Ended(end), ItemChange::Level("1".into())), ended);
        assert_eq!(judged(5, Gone::Ended(end), ItemChange::Tagged("page".into())), ended);
        assert_eq!(
            judged(5, Gone::Ended(end), ItemChange::NoLongerDependsOn(ItemNumber(1))),
            ended
        );
        assert_eq!(one(&with(graph(), 5, Gone::Ended(end)), 5, Asked::Cancel), ended);
        assert_eq!(
            one(&with(graph(), 5, Gone::Ended(end)), 5, Asked::MergedOutside(9)),
            ended
        );
    }
}

#[test]
fn a_cancel_is_refused_while_a_round_of_the_last_cell_is_under_way_or_its_merge_may_be_on_main() {
    let cancel = |gone| one(&with(graph(), 5, gone), 5, Asked::Cancel);
    assert_eq!(cancel(Gone::MergeUnderWay), unchangeable(Unchangeable::MergeUnderWay));
    // The merge request the engine sent has no answer: the merge may be on main.
    assert_eq!(cancel(Gone::MergeInDoubt), unchangeable(Unchangeable::MergeInDoubt));
    // A run of the last cell open with no round under way and no merge request that may have landed (its round failed
    // before it sent one, or its request was answered as not landed, and the work is paused or waits to try again) is
    // cancelled.
    assert_eq!(cancel(Gone::Merging), Ok(true));
    assert_eq!(cancel(Gone::Going), Ok(true));
    // An item that has ended answers that it has, whatever its last cell was doing.
    for end in [End::Merged, End::Cancelled, End::MergedOutside] {
        let mut items = with(graph(), 5, Gone::Ended(end));
        items
            .get_mut(&ItemNumber(5))
            .expect("the item is there")
            .merge_under_way = true;
        assert_eq!(one(&items, 5, Asked::Cancel), unchangeable(Unchangeable::Ended(end)));
    }
}

#[test]
fn an_item_is_merged_outside_the_engine_unless_a_round_of_its_merge_is_under_way() {
    let merged = |gone, pull| one(&with(graph(), 5, gone), 5, Asked::MergedOutside(pull));
    assert_eq!(merged(Gone::Going, 9), Ok(true));
    // A run of the last cell open with no round under way is no reason to refuse it: a merge that failed and waits to
    // try again, or that the owner is to let go on, is merged outside as any other.
    assert_eq!(merged(Gone::Merging, 9), Ok(true));
    // A request with no answer may be the very pull request the owner names: the owner's word is the one to go by.
    assert_eq!(merged(Gone::MergeInDoubt, 9), Ok(true));
    assert_eq!(
        merged(Gone::MergeUnderWay, 9),
        unchangeable(Unchangeable::MergeUnderWay)
    );
    assert_eq!(merged(Gone::Going, 0), Err(Refused::BadPull));
}

#[test]
fn a_title_of_no_words_and_a_tag_that_is_no_name_are_refused() {
    for gone in [Gone::Going, Gone::Merging] {
        for title in ["", " \t "] {
            assert_eq!(
                judged(2, gone, ItemChange::Title(title.into())),
                Err(Refused::BlankTitle)
            );
        }
        for tag in ["", "two words", "a,b", &"x".repeat(TAG_CHARS + 1)] {
            assert_eq!(
                judged(2, gone, ItemChange::Tagged(tag.to_string())),
                Err(Refused::BadTag(tag.to_string()))
            );
        }
        assert_eq!(judged(2, gone, ItemChange::Tagged("x".repeat(TAG_CHARS))), Ok(true));
    }
}

#[test]
fn an_item_there_is_not_one_not_depended_on_and_a_tag_not_carried_are_refused() {
    assert_eq!(
        judged(2, Gone::Going, ItemChange::DependsOn(ItemNumber(9))),
        Err(Refused::NoSuchItem(ItemNumber(9)))
    );
    assert_eq!(one(&graph(), 9, Asked::Cancel), Err(Refused::NoSuchItem(ItemNumber(9))));
    assert_eq!(
        judged(2, Gone::Going, ItemChange::NoLongerDependsOn(ItemNumber(5))),
        unchangeable(Unchangeable::NotDependent(ItemNumber(5)))
    );
    assert_eq!(
        judged(2, Gone::Going, ItemChange::Untagged("page".into())),
        unchangeable(Unchangeable::NotTagged("page".into()))
    );
    assert_eq!(
        judged(4, Gone::Going, ItemChange::NoLongerDependsOn(ItemNumber(1))),
        Ok(true)
    );
}

#[test]
fn an_item_is_cancelled_whatever_depends_on_it() {
    // 2 and 4 depend on 1; 3 on 2: the items that depend on 1 hold nothing back.
    assert_eq!(one(&graph(), 1, Asked::Cancel), Ok(true));
    // Nor does one whose last cell has a run open.
    let items = with(graph(), 4, Gone::Merging);
    assert_eq!(one(&items, 3, Asked::Cancel), Ok(true));
    // Cancelled together, in either order, they are all cancelled.
    for changes in [
        [(ItemNumber(1), Asked::Cancel), (ItemNumber(2), Asked::Cancel)],
        [(ItemNumber(2), Asked::Cancel), (ItemNumber(1), Asked::Cancel)],
    ] {
        assert_eq!(judge(&graph(), &changes), Ok(vec![true, true]));
    }
    // What depends on the cancelled item still does.
    let mut items = graph();
    made(&mut items, ItemNumber(1), &Asked::Cancel).expect("the item is held");
    assert_eq!(items[&ItemNumber(2)].item.depends_on, n(&[1]));
    assert_eq!(items[&ItemNumber(4)].item.depends_on, n(&[1, 3]));
}

#[test]
fn an_item_comes_to_depend_on_a_cancelled_one_and_no_circle_is_closed_through_it() {
    let items = with(graph(), 5, Gone::Ended(End::Cancelled));
    assert_eq!(
        one(&items, 3, Asked::Item(ItemChange::DependsOn(ItemNumber(5)))),
        Ok(true)
    );
    // Added in the same change after the cancel, it is let through too.
    let changes = [
        (ItemNumber(5), Asked::Cancel),
        (ItemNumber(3), Asked::Item(ItemChange::DependsOn(ItemNumber(5)))),
    ];
    assert_eq!(judge(&graph(), &changes), Ok(vec![true, true]));
    // 2 depends on 1: with 2 cancelled, 1 still may not come to depend on it.
    let items = with(graph(), 2, Gone::Ended(End::Cancelled));
    assert_eq!(
        one(&items, 1, Asked::Item(ItemChange::DependsOn(ItemNumber(2)))),
        unchangeable(Unchangeable::Circle(n(&[2, 1])))
    );
}

#[test]
fn a_cancelled_item_is_reopened_and_then_takes_changes() {
    let items = with(graph(), 5, Gone::Ended(End::Cancelled));
    assert_eq!(one(&items, 5, Asked::Reopen), Ok(true));
    // Reopened first, it takes a change in the same breath.
    let changes = [
        (ItemNumber(5), Asked::Reopen),
        (ItemNumber(5), Asked::Item(ItemChange::Title("again".into()))),
    ];
    assert_eq!(judge(&items, &changes), Ok(vec![true, true]));
    // Changed first, it is refused, as an ended item is.
    let changes = [
        (ItemNumber(5), Asked::Item(ItemChange::Title("again".into()))),
        (ItemNumber(5), Asked::Reopen),
    ];
    assert_eq!(
        judge(&items, &changes),
        Err(vec![NotMade {
            at: 0,
            item: ItemNumber(5),
            why: Refused::Unchangeable(Unchangeable::Ended(End::Cancelled)),
        }])
    );
}

#[test]
fn only_a_cancelled_item_is_reopened_and_not_while_it_lets_go_of_what_it_held() {
    assert_eq!(
        one(&graph(), 5, Asked::Reopen),
        unchangeable(Unchangeable::NotCancelled)
    );
    let merged = with(graph(), 5, Gone::Ended(End::Merged));
    assert_eq!(one(&merged, 5, Asked::Reopen), unchangeable(Unchangeable::NotCancelled));
    let mut letting_go = with(graph(), 5, Gone::Ended(End::Cancelled));
    letting_go.get_mut(&ItemNumber(5)).expect("5").letting_go = true;
    assert_eq!(
        one(&letting_go, 5, Asked::Reopen),
        unchangeable(Unchangeable::LettingGo)
    );
}

#[test]
fn an_item_is_reopened_onto_a_cancelled_one_and_under_a_started_work_but_not_under_one_that_merged_or_is_merging() {
    // 3 depends on 2: with both cancelled, 3 is reopened, and does not wait for 2.
    let items = with(
        with(graph(), 3, Gone::Ended(End::Cancelled)),
        2,
        Gone::Ended(End::Cancelled),
    );
    assert_eq!(one(&items, 3, Asked::Reopen), Ok(true));
    // 2 reopened first, 3, reopened after it, waits for it before its work goes on from where it was.
    let changes = [(ItemNumber(2), Asked::Reopen), (ItemNumber(3), Asked::Reopen)];
    assert_eq!(judge(&items, &changes), Ok(vec![true, true]));
    // 3 reopened first, 2 reopened after it: 3 waits for 2 where it stands.
    let changes = [(ItemNumber(3), Asked::Reopen), (ItemNumber(2), Asked::Reopen)];
    assert_eq!(judge(&items, &changes), Ok(vec![true, true]));
    // 2 cancelled under 3, which has started and is not merging: 3 waits for it again.
    let items = with(with(graph(), 2, Gone::Ended(End::Cancelled)), 3, Gone::Going);
    assert_eq!(one(&items, 2, Asked::Reopen), Ok(true));
    // 3 merging with 2 cancelled: reopened, 2 would be depended on by a work that merges as its run finishes.
    let items = with(with(graph(), 2, Gone::Ended(End::Cancelled)), 3, Gone::Merging);
    assert_eq!(
        one(&items, 2, Asked::Reopen),
        unchangeable(Unchangeable::MergingDependants(n(&[3])))
    );
    // Cancelled first, in the same change, 3 holds 2 back no more.
    let changes = [(ItemNumber(3), Asked::Cancel), (ItemNumber(2), Asked::Reopen)];
    assert_eq!(judge(&items, &changes), Ok(vec![true, true]));
    // 4 depends on 3: merged without waiting for it, it keeps 3 from becoming undone again.
    let items = with(
        with(graph(), 3, Gone::Ended(End::Cancelled)),
        4,
        Gone::Ended(End::Merged),
    );
    assert_eq!(
        one(&items, 3, Asked::Reopen),
        unchangeable(Unchangeable::MergedDependants(n(&[4])))
    );
}

#[test]
fn changes_asked_together_are_made_all_or_none_and_every_refusal_is_said() {
    let changes = [
        (ItemNumber(5), Asked::Item(ItemChange::Title("five".into()))),
        (ItemNumber(1), Asked::Cancel),
        (ItemNumber(2), Asked::Item(ItemChange::Title(" ".into()))),
        (ItemNumber(5), Asked::Item(ItemChange::Tagged("page".into()))),
    ];
    assert_eq!(
        judge(&graph(), &changes),
        Err(vec![NotMade {
            at: 2,
            item: ItemNumber(2),
            why: Refused::BlankTitle,
        }])
    );
    // Each is judged against what those before it make: two that make a circle only together are refused.
    let changes = [
        (ItemNumber(5), Asked::Item(ItemChange::DependsOn(ItemNumber(1)))),
        (ItemNumber(1), Asked::Item(ItemChange::DependsOn(ItemNumber(5)))),
    ];
    assert_eq!(
        judge(&graph(), &changes),
        Err(vec![NotMade {
            at: 1,
            item: ItemNumber(1),
            why: Refused::Unchangeable(Unchangeable::Circle(n(&[5, 1]))),
        }])
    );
}

#[test]
fn a_reopen_asked_with_the_cancel_that_ended_the_item_is_refused_for_the_letting_go_the_cancel_begins() {
    let changes = [(ItemNumber(5), Asked::Cancel), (ItemNumber(5), Asked::Reopen)];
    assert_eq!(
        judge(&graph(), &changes),
        Err(vec![NotMade {
            at: 1,
            item: ItemNumber(5),
            why: Refused::Unchangeable(Unchangeable::LettingGo),
        }])
    );
}

/// The items of [`graph`], with the main dependency of each item depended on: that of 2 on 1, of 3 on 2 and of 4 on 3.
fn with_mains() -> BTreeMap<ItemNumber, Planned> {
    let mut items = graph();
    for (of, main) in [(1, 2), (2, 3), (3, 4)] {
        let p = items.get_mut(&ItemNumber(of)).expect("the item is there");
        p.main_dependent = Some(ItemNumber(main));
    }
    items
}

/// Item `item`'s dependency on 1 made 1's main one.
fn main_on_1(item: u64) -> (ItemNumber, Asked) {
    (ItemNumber(item), Asked::Item(ItemChange::Main(ItemNumber(1))))
}

#[test]
fn a_dependency_is_made_the_main_one_and_is_no_change_where_it_is_the_main_one_already() {
    let items = with_mains();
    // 4 depends on 1, whose main dependency is that of 2.
    assert_eq!(one(&items, 4, main_on_1(4).1), Ok(true));
    assert_eq!(one(&items, 2, main_on_1(2).1), Ok(false));
    // An item it does not depend on, and one there is not, are refused; an item that ended takes this change and no
    // other, as it only moves where the tree draws the item depended on.
    let unmade = Unchangeable::MainNotDependent {
        on: ItemNumber(1),
        reversed: false,
    };
    assert_eq!(one(&items, 5, main_on_1(5).1), unchangeable(unmade.clone()));
    // 1 does not depend on 4, but 4 depends on 1: the two were written the wrong way round.
    assert_eq!(
        one(&items, 1, Asked::Item(ItemChange::Main(ItemNumber(4)))),
        unchangeable(Unchangeable::MainNotDependent {
            on: ItemNumber(4),
            reversed: true,
        })
    );
    assert_eq!(
        one(&items, 4, Asked::Item(ItemChange::Main(ItemNumber(9)))),
        Err(Refused::NoSuchItem(ItemNumber(9)))
    );
    for end in [End::Merged, End::Cancelled, End::MergedOutside] {
        let ended = with(with_mains(), 4, Gone::Ended(end));
        assert_eq!(one(&ended, 4, main_on_1(4).1), Ok(true));
        assert_eq!(
            one(&ended, 4, Asked::Item(ItemChange::Title("again".into()))),
            unchangeable(Unchangeable::Ended(end))
        );
        assert_eq!(one(&ended, 5, main_on_1(5).1), unchangeable(unmade.clone()));
    }
    // Made the main one in turn, each is judged against the one before: the second time is no change.
    assert_eq!(
        judge(&items, &[main_on_1(4), main_on_1(4), main_on_1(2), main_on_1(2)]),
        Ok(vec![true, false, true, false])
    );
    // A dependency added and made the main one together: both are changes.
    let added = (ItemNumber(5), Asked::Item(ItemChange::DependsOn(ItemNumber(1))));
    assert_eq!(judge(&items, &[added, main_on_1(5)]), Ok(vec![true, true]));
    // Once a change before it takes the main one away, which is the main one is the store's to say, and making it so
    // again is a change.
    let gone = (ItemNumber(2), Asked::Item(ItemChange::NoLongerDependsOn(ItemNumber(1))));
    let again = (ItemNumber(2), Asked::Item(ItemChange::DependsOn(ItemNumber(1))));
    assert_eq!(judge(&items, &[gone, again, main_on_1(2)]), Ok(vec![true, true, true]));
    let cancelled = (ItemNumber(2), Asked::Cancel);
    assert_eq!(judge(&items, &[cancelled, main_on_1(4)]), Ok(vec![true, true]));
    // So is making it so again after any change that can move the main one: a dependency on the item made, a cancel or
    // a reopen of the item, and a cancel of another item that depends on it.
    let depends = (ItemNumber(5), Asked::Item(ItemChange::DependsOn(ItemNumber(1))));
    assert_eq!(judge(&items, &[depends, main_on_1(2)]), Ok(vec![true, true]));
    let cancels_it = (ItemNumber(1), Asked::Cancel);
    assert_eq!(judge(&items, &[cancels_it, main_on_1(2)]), Ok(vec![true, true]));
    let reopened = with(with_mains(), 1, Gone::Ended(End::Cancelled));
    let reopens_it = (ItemNumber(1), Asked::Reopen);
    assert_eq!(judge(&reopened, &[reopens_it, main_on_1(2)]), Ok(vec![true, true]));
    let cancels_another = (ItemNumber(4), Asked::Cancel);
    assert_eq!(judge(&items, &[cancels_another, main_on_1(2)]), Ok(vec![true, true]));
    // A change that cannot move it leaves it known: making it so again is still no change.
    let titled = (ItemNumber(4), Asked::Item(ItemChange::Title("again".into())));
    assert_eq!(judge(&items, &[titled, main_on_1(2)]), Ok(vec![true, false]));
}

#[test]
fn an_items_open_children_are_those_whose_main_dependency_is_on_it_and_have_not_ended() {
    // 1, 2 and 3 are drawn under 9, and 4 under 8; 2 has ended.
    let mains: Mains = [(1, 9), (2, 9), (3, 9), (4, 8)]
        .into_iter()
        .map(|(child, parent)| (ItemNumber(child), ItemNumber(parent)))
        .collect();
    let children = open_children(&mains, |item| item != ItemNumber(2));
    assert_eq!(children, BTreeMap::from([(ItemNumber(9), 2), (ItemNumber(8), 1)]));
    let none = open_children(&mains, |_| false);
    assert!(none.is_empty(), "an item with no open child has none counted");
}

#[test]
fn an_act_is_warned_of_past_the_warning_and_refused_past_the_most_only_where_it_raises_a_count() {
    let limits = Children { warn: 10, most: 15 };
    let count = |pairs: &[(u64, usize)]| -> BTreeMap<ItemNumber, usize> {
        pairs.iter().map(|(item, n)| (ItemNumber(*item), *n)).collect()
    };
    let crowded = |item: u64, children: usize, limit: usize| Crowded {
        item: Some(ItemNumber(item)),
        children,
        limit,
    };
    // Up to the warning nothing is said; past it, warned; up to the most still done; past it, refused.
    for (after, said) in [
        (10, Ok(vec![])),
        (11, Ok(vec![crowded(1, 11, 10)])),
        (15, Ok(vec![crowded(1, 15, 10)])),
        (16, Err(vec![crowded(1, 16, 15)])),
    ] {
        assert_eq!(
            crowding(&count(&[(1, 9)]), &count(&[(1, after)]), limits, None),
            said,
            "{after}"
        );
    }
    // An item left past a limit with no more than it had, or fewer, is neither warned of nor refused.
    assert_eq!(
        crowding(&count(&[(1, 20)]), &count(&[(1, 20)]), limits, None),
        Ok(vec![])
    );
    assert_eq!(
        crowding(&count(&[(1, 20)]), &count(&[(1, 17)]), limits, None),
        Ok(vec![])
    );
    assert_eq!(
        crowding(&count(&[(1, 12)]), &count(&[(1, 11)]), limits, None),
        Ok(vec![])
    );
    // An item that had none counts from none.
    assert_eq!(
        crowding(&count(&[]), &count(&[(2, 11)]), limits, None),
        Ok(vec![crowded(2, 11, 10)])
    );
    // A refusal names every item past the most, and a warning past it says nothing of those past the warning only.
    assert_eq!(
        crowding(
            &count(&[(1, 9), (2, 9)]),
            &count(&[(1, 16), (2, 11), (3, 17)]),
            limits,
            None
        ),
        Err(vec![crowded(1, 16, 15), crowded(3, 17, 15)])
    );
    // The item the act adds is said as none.
    assert_eq!(
        crowding(&count(&[]), &count(&[(7, 16)]), limits, Some(ItemNumber(7))),
        Err(vec![Crowded {
            item: None,
            children: 16,
            limit: 15
        }])
    );
}

/// A small generator of numbers, so that the property below is tried on the same many cases on every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}

/// Items 1 to 6, each depending on some of those before it, each going, merging, merged or cancelled, as a store may
/// hold them: an item merged, or merging as its last run finishes, has what it depends on ended, merged or cancelled.
fn some_items(dice: &mut Dice) -> BTreeMap<ItemNumber, Planned> {
    let mut items: BTreeMap<ItemNumber, Planned> = BTreeMap::new();
    for number in 1..=6 {
        let on: Vec<u64> = (1..number).filter(|_| dice.roll(3) == 0).collect();
        let ends: Vec<Option<End>> = on.iter().map(|o| items[&ItemNumber(*o)].ended).collect();
        let all_ended = ends.iter().all(Option::is_some);
        let gone = match dice.roll(4) {
            0 => Gone::Going,
            1 if all_ended => Gone::Merging,
            1 => Gone::Going,
            2 if all_ended => Gone::Ended(End::Merged),
            _ => Gone::Ended(End::Cancelled),
        };
        items.insert(ItemNumber(number), planned(number, &on, gone));
    }
    items
}

/// A change of some item, any kind.
fn some_change(dice: &mut Dice) -> (ItemNumber, Asked) {
    let item = ItemNumber(dice.roll(6) + 1);
    let on = ItemNumber(dice.roll(6) + 1);
    let asked = match dice.roll(7) {
        0 | 1 => Asked::Cancel,
        2 => Asked::Reopen,
        3 => Asked::Item(ItemChange::DependsOn(on)),
        4 => Asked::Item(ItemChange::NoLongerDependsOn(on)),
        5 => Asked::Item(ItemChange::Main(on)),
        _ => Asked::Item(ItemChange::Title("t".into())),
    };
    (item, asked)
}

/// The relations the changes keep: no merged item comes to depend on more than it did; and no work that merges as its
/// last run finishes, before the changes and after them and not cancelled, comes to depend on an item that has not
/// ended, nor does an item it depended on that had ended come not to have ended.
fn keeps(before: &BTreeMap<ItemNumber, Planned>, after: &BTreeMap<ItemNumber, Planned>) {
    for (number, was) in before.iter().filter(|(_, p)| p.ended == Some(End::Merged)) {
        let now = &after[number];
        assert_eq!(now.ended, Some(End::Merged), "a merged item is merged no longer");
        assert_eq!(
            now.item.depends_on, was.item.depends_on,
            "a merged item came to depend on another"
        );
    }
    let merging = |p: &Planned| p.merging && p.ended.is_none();
    for (number, was) in before
        .iter()
        .filter(|(number, p)| merging(p) && merging(&after[*number]))
    {
        for on in &after[number].item.depends_on {
            if !was.item.depends_on.contains(on) {
                assert!(
                    after[on].ended.is_some(),
                    "{number:?} merging came to depend on {on:?}, which has not ended"
                );
            }
        }
        for on in &was.item.depends_on {
            if before[on].ended.is_some() {
                assert!(
                    after[on].ended.is_some(),
                    "{number:?} merging on {on:?} ended, which has not ended any more"
                );
            }
        }
    }
}

/// Whatever is asked, in any order, one at a time or together, the changes the judge lets through keep the
/// relations; and changes asked together are let through exactly when each, asked in turn after those before it, is.
#[test]
fn no_accepted_changes_leave_a_merged_item_or_a_merging_work_on_what_has_not_ended() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for _ in 0..400 {
        let mut items = some_items(&mut dice);
        for _ in 0..12 {
            let asked: Vec<(ItemNumber, Asked)> = (0..dice.roll(3) + 1).map(|_| some_change(&mut dice)).collect();
            let before = items.clone();
            // Asked in turn, one at a time, what each makes is made.
            let mut in_turn = items.clone();
            let mut each = Vec::new();
            for (item, asked) in &asked {
                let judged = judge(&in_turn, &[(*item, asked.clone())]);
                if let Ok(changed) = &judged
                    && changed[0]
                {
                    made(&mut in_turn, *item, asked).expect("the item is held");
                }
                each.push(judged.is_ok());
            }
            match judge(&items, &asked) {
                Ok(changed) => {
                    assert!(
                        each.iter().all(|ok| *ok),
                        "together let through, one by one refused: {asked:?}"
                    );
                    for ((item, asked), changed) in asked.iter().zip(changed) {
                        if changed {
                            made(&mut items, *item, asked).expect("the item is held");
                        }
                    }
                    assert_eq!(
                        items.values().map(|p| (&p.item, p.ended)).collect::<Vec<_>>(),
                        in_turn.values().map(|p| (&p.item, p.ended)).collect::<Vec<_>>(),
                        "together they made otherwise than in turn"
                    );
                }
                Err(_) => assert!(
                    !each.iter().all(|ok| *ok),
                    "together refused, one by one let through: {asked:?}"
                ),
            }
            keeps(&before, &items);
        }
    }
}

/// The items of [`graph`] as the store holds them, with these main dependencies by the item depended on.
fn held(mains: &[(u64, u64)]) -> (Vec<Item>, Mains) {
    let items = graph().into_values().map(|p| p.item).collect();
    let mains = mains
        .iter()
        .map(|(on, main)| (ItemNumber(*on), ItemNumber(*main)))
        .collect();
    (items, mains)
}

#[test]
fn a_main_dependency_asked_for_is_missed_only_where_the_act_leaves_another_or_none() {
    let item = |n: u64| ItemNumber(n);
    let missed = |of: u64, asked: u64, instead: Option<u64>| NotMain {
        of: item(of),
        asked: item(asked),
        instead: instead.map(item),
    };
    let (_, kept) = held(&[(1, 2), (2, 3), (3, 4)]);
    // Held as asked, or not asked for at all: none is missed.
    assert_eq!(not_main(&[(item(1), item(2)), (item(3), item(4))], &kept), []);
    assert_eq!(not_main(&[], &kept), []);
    // Another is left on the item: it is named.
    assert_eq!(not_main(&[(item(1), item(4))], &kept), [missed(1, 4, Some(2))]);
    // An item that nothing depends on any more is left none.
    assert_eq!(not_main(&[(item(9), item(4))], &kept), [missed(9, 4, None)]);
    // Asked for twice on the item, the later is the one that must be held: the earlier was moved on from by the act.
    assert_eq!(not_main(&[(item(1), item(4)), (item(1), item(2))], &kept), []);
    assert_eq!(
        not_main(&[(item(1), item(2)), (item(1), item(4))], &kept),
        [missed(1, 4, Some(2))]
    );
}

// A change made to an item the items do not hold is refused as no such item, where it was left unmade with nothing said.
// Fails where the change is taken as made. Microseconds.
#[test]
fn a_change_made_to_an_item_the_items_do_not_hold_is_refused() {
    let mut items = graph();
    let why = made(&mut items, ItemNumber(9), &Asked::Cancel).expect_err("the change is refused");
    assert_eq!(why, Refused::NoSuchItem(ItemNumber(9)));
    assert_eq!(items, graph());
    made(&mut items, ItemNumber(2), &Asked::Cancel).expect("an item it holds is changed");
    assert_eq!(items[&ItemNumber(2)].ended, Some(End::Cancelled));
}

/// The items of these numbers, each with what it depends on.
fn stand(rows: &[(u64, &[u64])]) -> Vec<Item> {
    rows.iter()
        .map(|(number, on)| planned(*number, on, Gone::Going).item)
        .collect()
}

/// The items of these numbers as [`stand`] gives them, each of the project it is given with.
fn stand_in(rows: &[(u64, &str, &[u64])]) -> Vec<Item> {
    rows.iter()
        .map(|(number, project, on)| {
            let mut item = planned(*number, on, Gone::Going).item;
            item.project = Some(project.to_string());
            item
        })
        .collect()
}

/// How the works of these items ended; the others have not.
fn over(ended: &[(u64, End)]) -> Ends {
    ended
        .iter()
        .map(|(number, end)| (ItemNumber(*number), Some(*end)))
        .collect()
}

// An item stands at a root where nothing depends on it, and an item that has not ended where nothing that has not ended
// depends on it. Fails where an item that has ended is held to the same, or an item that only an item that has ended
// depends on is taken for one that has a parent.
#[test]
fn an_item_that_has_not_ended_needs_a_parent_that_has_not_ended_and_one_that_has_ended_any_parent() {
    // No item is on a flow whose items stand at a root.
    let none = BTreeSet::new();
    // 2 depends on 1, 3 on 2: 3 stands at the root.
    let items = stand(&[(1, &[]), (2, &[1]), (3, &[2])]);
    assert_eq!(orphaned(&items, &Ends::new(), &none), BTreeSet::from([ItemNumber(3)]));
    // 3 cancelled: it stands at the root all the same, with no parent, and 2 is left with no parent that has not ended.
    assert_eq!(
        orphaned(&items, &over(&[(3, End::Cancelled)]), &none),
        BTreeSet::from([ItemNumber(2), ItemNumber(3)])
    );
    // 2 cancelled: 1 has a parent, but not one that has not ended, which an item that has not ended needs.
    assert_eq!(
        orphaned(&items, &over(&[(2, End::Cancelled)]), &none),
        BTreeSet::from([ItemNumber(1), ItemNumber(3)])
    );
    // 1 merged as well: it has ended, so that a parent that has ended is one.
    assert_eq!(
        orphaned(&items, &over(&[(1, End::Merged), (2, End::Cancelled)]), &none),
        BTreeSet::from([ItemNumber(3)])
    );
}

// The one definition of an item at a root takes any numbers: the owner's `wait` reads it by the numbers of the page.
// Fails where it depends on the type of the numbers.
#[test]
fn the_items_at_a_root_are_found_of_any_numbers_and_an_item_nothing_has_is_one() {
    let items: [Node<'_, u8, &str>; 3] = [
        (1, "p", &[], false, false),
        (2, "p", &[1], false, false),
        (3, "p", &[], true, false),
    ];
    assert_eq!(parentless(&items), BTreeSet::from([2, 3]));
    assert_eq!(parentless::<u8, &str>(&[]), BTreeSet::new());
}

// The parents of an item are the items of its own project that depend on it: an item that only items of other projects
// depend on stands at a root, where its own project's page draws it, whether it has ended or not. Fails where an item of
// another project is taken for a parent, or an item a parent of its own project depends on is taken for a root.
#[test]
fn only_an_item_of_its_own_project_is_a_parent_of_an_item() {
    // 1 and 2 are of project "f" and 3 of "w", which depends on both; 2 depends on 1.
    let items: [Node<'_, u8, &str>; 4] = [
        (1, "f", &[], false, false),
        (2, "f", &[1], false, false),
        (3, "w", &[1, 2], false, false),
        (4, "w", &[3], false, false),
    ];
    // 2 has only 3, of another project, over it: it stands at a root of "f". 1 has 2, of its own. 3 has 4.
    assert_eq!(parentless(&items), BTreeSet::from([2, 4]));
    // The same where every item has ended: one that has ended needs a parent of its own project all the same.
    let ended: [Node<'_, u8, &str>; 4] = [
        (1, "f", &[], true, false),
        (2, "f", &[1], true, false),
        (3, "w", &[1, 2], true, false),
        (4, "w", &[3], true, false),
    ];
    assert_eq!(parentless(&ended), BTreeSet::from([2, 4]));
    // Items kept with no project are of one project, as any other.
    let unnamed: [Node<'_, u8, Option<&str>>; 2] = [(1, None, &[], false, false), (2, None, &[1], false, false)];
    assert_eq!(parentless(&unnamed), BTreeSet::from([2]));
}

// An item is cancelled for the main dependency as the store reads it: where the act leaves it ended as cancelled, and
// where its cancel stands and its work has not ended, which no act changes. Another end, or none, is not cancelled.
// Fails where either source is left out, or an end that is not a cancel is taken.
#[test]
fn an_item_is_cancelled_where_the_act_leaves_it_cancelled_or_its_cancel_stands_with_its_work_going() {
    let mut ended = over(&[(1, End::Cancelled), (2, End::Merged), (3, End::MergedOutside)]);
    ended.insert(ItemNumber(4), None);
    ended.insert(ItemNumber(5), None);
    let standing = BTreeSet::from([ItemNumber(5)]);
    assert_eq!(
        cancelled(&ended, &standing),
        BTreeSet::from([ItemNumber(1), ItemNumber(5)])
    );
    assert_eq!(cancelled(&ended, &BTreeSet::new()), BTreeSet::from([ItemNumber(1)]));
}

// An act is refused for what it leaves at a root and did not before it: an item that stood at a root already is left
// alone, and so is an item the act moves from one parent to another. Fails where an item at a root before is named, or
// an item with a parent in the end is.
#[test]
fn only_an_item_left_at_a_root_by_an_act_and_not_before_it_is_new_to_it() {
    // No item is on a flow whose items stand at a root.
    let none = BTreeSet::new();
    let before = stand(&[(1, &[]), (2, &[1]), (3, &[1]), (4, &[])]);
    let nothing = Ends::new();
    let orphan = |item: u64, unfinished: bool| Orphan {
        item: Some(ItemNumber(item)),
        unfinished,
    };
    // 2 and 3 depend on 1; 2 no longer does, and 3 still does: 1 keeps a parent. 2 and 4 stood at a root before.
    let after = stand(&[(1, &[]), (2, &[]), (3, &[1]), (4, &[])]);
    assert_eq!(new_orphans((&before, &nothing), (&after, &nothing), &none, None), []);
    // 3 no longer depends on 1 either: 1 is left with none.
    let after = stand(&[(1, &[]), (2, &[]), (3, &[]), (4, &[])]);
    assert_eq!(
        new_orphans((&before, &nothing), (&after, &nothing), &none, None),
        [orphan(1, true)]
    );
    // 2 and 3 depend on 4 in its place, in the same act: 1 has no parent but 4 has two, and the act is judged by that.
    let after = stand(&[(1, &[]), (2, &[4]), (3, &[4]), (4, &[1])]);
    assert_eq!(new_orphans((&before, &nothing), (&after, &nothing), &none, None), []);
    // 2 and 3 cancelled with 1 left as it was: 1 has a parent that has ended, and has not ended itself.
    let cancelled = over(&[(2, End::Cancelled), (3, End::Cancelled)]);
    assert_eq!(
        new_orphans((&before, &nothing), (&before, &cancelled), &none, None),
        [orphan(1, true)]
    );
    // 1 cancelled too: it has ended, and a parent that has ended is one.
    let cancelled = over(&[(1, End::Cancelled), (2, End::Cancelled), (3, End::Cancelled)]);
    assert_eq!(new_orphans((&before, &nothing), (&before, &cancelled), &none, None), []);
}

// An act that leaves an item with only parents of other projects leaves it at a root, as one with none: the three items
// of 2026-12-03 stood under an item of another project, which they were taken to have a parent in. Fails where an item
// of another project is a parent to the act, or where an item that stood so before the act is named.
#[test]
fn an_act_that_leaves_an_item_with_only_parents_of_other_projects_leaves_it_at_a_root() {
    // No item is on a flow whose items stand at a root.
    let none = BTreeSet::new();
    let nothing = Ends::new();
    let orphan = |item: u64| Orphan {
        item: Some(ItemNumber(item)),
        unfinished: true,
    };
    // 1 of "f" has 2 of "f" over it, and 3 of "w" depends on both.
    let before = stand_in(&[(1, "f", &[]), (2, "f", &[1]), (3, "w", &[1, 2])]);
    assert_eq!(
        orphaned(&before, &nothing, &none),
        BTreeSet::from([ItemNumber(2), ItemNumber(3)])
    );
    // 2 no longer depends on 1: 3 does, but it is of another project, so 1 stands at a root of "f".
    let after = stand_in(&[(1, "f", &[]), (2, "f", &[]), (3, "w", &[1, 2])]);
    assert_eq!(
        new_orphans((&before, &nothing), (&after, &nothing), &none, None),
        [orphan(1)]
    );
    // 2, which stood at a root of "f" already, is not new to the act.
    assert!(!new_orphans((&before, &nothing), (&after, &nothing), &none, None).contains(&orphan(2)));
    // 4 of "f" in its place: 1 has a parent of its project again.
    let after = stand_in(&[(1, "f", &[]), (2, "f", &[4]), (3, "w", &[1, 2]), (4, "f", &[1])]);
    assert_eq!(
        new_orphans((&before, &nothing), (&after, &nothing), &none, Some(ItemNumber(4))),
        []
    );
    // The item an act adds under an item of another project has no parent of its own.
    let before = stand_in(&[(1, "f", &[]), (2, "w", &[])]);
    let added = stand_in(&[(1, "f", &[]), (2, "w", &[3]), (3, "f", &[])]);
    assert_eq!(
        new_orphans((&before, &nothing), (&added, &nothing), &none, Some(ItemNumber(3))),
        [Orphan {
            item: None,
            unfinished: true
        }]
    );
}

// The item an act adds with no parent is said as none, since it has no number yet, and one it adds on a flow whose
// items stand at a root is left alone. Fails where the item is given a number it has not, or is refused as a root it
// stands at rightly.
#[test]
fn the_item_an_act_adds_is_named_as_none_and_one_added_as_a_root_is_left_alone() {
    // No item is on a flow whose items stand at a root.
    let none = BTreeSet::new();
    let before = stand(&[(1, &[])]);
    let nothing = Ends::new();
    let after = stand(&[(1, &[]), (2, &[])]);
    let orphan = Orphan {
        item: None,
        unfinished: true,
    };
    assert_eq!(
        new_orphans((&before, &nothing), (&after, &nothing), &none, Some(ItemNumber(2))),
        [orphan]
    );
    assert_eq!(
        new_orphans(
            (&before, &nothing),
            (&after, &nothing),
            &BTreeSet::from([ItemNumber(2)]),
            Some(ItemNumber(2))
        ),
        []
    );
    // Added under 1, which then depends on it, it has a parent; 1 stood at a root before, and does still.
    let under = stand(&[(1, &[2]), (2, &[])]);
    assert_eq!(
        new_orphans((&before, &nothing), (&under, &nothing), &none, Some(ItemNumber(2))),
        []
    );
}

// An item on a flow whose items stand at a root (`root = true`) stands there rightly: it is none of the items at a root
// with no parent, whatever depends on it, and an act that leaves it with no parent leaves no item at a root. An item
// beside it on another flow is held to a parent as before. Fails where the item of such a flow is counted, as the
// deliverable items at the roots were before a flow said where its items stand, or the other is no longer counted.
#[test]
fn an_item_on_a_flow_whose_items_stand_at_a_root_is_none_of_the_items_at_a_root_with_no_parent() {
    // 1 is on such a flow, and 2 and 3 are not; nothing depends on 1 or 3, and 3 depends on 2.
    let items: [Node<'_, u8, &str>; 3] = [
        (1, "p", &[], false, true),
        (2, "p", &[], false, false),
        (3, "p", &[2], false, false),
    ];
    assert_eq!(parentless(&items), BTreeSet::from([3]));
    // 1 depended on 2 and no longer does: 2 is left with none over it, and 1, which no item depends on, with none
    // either.
    let before = stand(&[(1, &[2]), (2, &[]), (3, &[])]);
    let after = stand(&[(1, &[]), (2, &[]), (3, &[])]);
    let nothing = Ends::new();
    let rooted = BTreeSet::from([ItemNumber(1)]);
    assert_eq!(
        orphaned(&after, &nothing, &rooted),
        BTreeSet::from([ItemNumber(2), ItemNumber(3)])
    );
    assert_eq!(
        new_orphans((&before, &nothing), (&after, &nothing), &rooted, None),
        [Orphan {
            item: Some(ItemNumber(2)),
            unfinished: true
        }]
    );
    // 2 on such a flow as well: the act leaves nothing at a root.
    let rooted = BTreeSet::from([ItemNumber(1), ItemNumber(2)]);
    assert_eq!(new_orphans((&before, &nothing), (&after, &nothing), &rooted, None), []);
}

fn put(order: &[u64], ended: &[u64], wanted: &[u64]) -> Result<Vec<ItemChange>, Refused> {
    layer_moves(&n(order), |item| ended.contains(&item.0), &n(wanted))
}

fn not_the_layer(missing: &[u64], extra: &[u64], twice: &[u64]) -> Result<Vec<ItemChange>, Refused> {
    Err(Refused::Unchangeable(Unchangeable::NotTheLayer {
        missing: n(missing),
        extra: n(extra),
        twice: n(twice),
    }))
}

/// The order of what an item depends on once these moves are made to it, one after another, as the store makes them.
fn after(order: &[u64], moves: &[ItemChange]) -> Vec<u64> {
    let mut item = planned(100, order, Gone::Going).item;
    for change in moves {
        item.is(change);
    }
    item.order.iter().map(|on| on.0).collect()
}

/// The length of the longest run of the numbers that rises, worked out by the slow way, as an oracle for the fast one.
fn longest_run(places: &[usize]) -> usize {
    let mut best = vec![1; places.len()];
    for at in 0..places.len() {
        for before in 0..at {
            if places[before] < places[at] {
                best[at] = best[at].max(best[before] + 1);
            }
        }
    }
    best.into_iter().max().unwrap_or(0)
}

/// Every order of the numbers.
fn orders(numbers: &[u64]) -> Vec<Vec<u64>> {
    match numbers.split_first() {
        None => vec![Vec::new()],
        Some((first, rest)) => orders(rest)
            .into_iter()
            .flat_map(|order| {
                (0..=order.len()).map(move |at| {
                    let mut order = order.clone();
                    order.insert(at, *first);
                    order
                })
            })
            .collect(),
    }
}

// A layer put in the order it stands in makes no move, and an item put at the end or at the front of the rest is one
// move, to the end or before the one it went before. Fails where the layer is moved item by item to the place each is
// given, which moves the items that stood right and keeps a move in the course of each, as 3 moves for [4, 1, 2, 3] put
// as [1, 2, 3, 4].
#[test]
fn a_layer_in_its_order_makes_no_move_and_one_item_out_of_place_makes_one() {
    assert_eq!(put(&[1, 2, 3], &[], &[1, 2, 3]), Ok(vec![]));
    assert_eq!(
        put(&[4, 1, 2, 3], &[], &[1, 2, 3, 4]),
        Ok(vec![ItemChange::Order {
            item: ItemNumber(4),
            to: Place::Last
        }])
    );
    assert_eq!(
        put(&[1, 2, 3, 4], &[], &[4, 1, 2, 3]),
        Ok(vec![ItemChange::Order {
            item: ItemNumber(4),
            to: Place::Before(ItemNumber(1))
        }])
    );
}

// Each order a layer can be put in, with an item between that has ended, leaves the items that have not ended in the
// order asked, by as many moves as the items less the longest run that stands in that order already, none of an item
// that ended, so that each of those stands where it did among the items that did not move. Fails where an order is not
// reached, more moves are made than that, or an item that ended is moved.
#[test]
fn every_order_of_a_layer_is_reached_by_the_fewest_moves_and_no_item_that_ended_is_moved() {
    let order = [1, 2, 3, 4, 5, 6];
    let ended = [2, 5];
    for wanted in orders(&[1, 3, 4, 6]) {
        let moves = put(&order, &ended, &wanted).expect("the order is the layer's");
        let now = [1u64, 3, 4, 6];
        let places: Vec<usize> = wanted
            .iter()
            .map(|item| now.iter().position(|n| n == item).unwrap())
            .collect();
        assert_eq!(moves.len(), wanted.len() - longest_run(&places), "moves for {wanted:?}");
        let made = after(&order, &moves);
        let open: Vec<u64> = made.iter().copied().filter(|item| !ended.contains(item)).collect();
        assert_eq!(open, wanted, "the order made for {wanted:?}");
        let moved: Vec<u64> = moves
            .iter()
            .map(|change| match change {
                ItemChange::Order { item, .. } => item.0,
                other => panic!("a move that is no order: {other:?}"),
            })
            .collect();
        assert!(
            moved.iter().all(|item| !ended.contains(item)),
            "{moved:?} moves an ended item"
        );
        // Each item that ended stands before and after each item that did not move as it did.
        for end in ended {
            for stays in now.iter().filter(|item| !moved.contains(item)) {
                let at = |order: &[u64], item: u64| order.iter().position(|n| *n == item).unwrap();
                assert_eq!(
                    at(&order, end) < at(&order, *stays),
                    at(&made, end) < at(&made, *stays),
                    "{end} and {stays} for {wanted:?}"
                );
            }
        }
    }
}

// The order that puts a layer in order names each item of it that has not ended once: one left out, one that the item
// does not depend on or that has ended, and one named twice are each named in the refusal, with all that is wrong at
// once. Fails where such an order is taken, or the refusal names less or more than is wrong.
#[test]
fn an_order_that_is_not_the_layers_is_refused_naming_what_is_wrong() {
    assert_eq!(put(&[1, 2, 3], &[], &[1, 2]), not_the_layer(&[3], &[], &[]));
    assert_eq!(put(&[1, 2, 3], &[], &[1, 2, 3, 9]), not_the_layer(&[], &[9], &[]));
    assert_eq!(put(&[1, 2, 3], &[2], &[1, 2, 3]), not_the_layer(&[], &[2], &[]));
    assert_eq!(put(&[1, 3], &[], &[1, 1, 3]), not_the_layer(&[], &[], &[1]));
    assert_eq!(
        put(&[3, 1, 2, 5], &[], &[7, 1, 1]),
        not_the_layer(&[2, 3, 5], &[7], &[1])
    );
}

// A layer is put in order as the items stand: an item that has ended takes none, one that is not there is no layer, and
// the moves of a layer are the ones that make it. Fails where an item that has ended takes an order that leaves its
// layer as it is, or an item that is not there is taken.
#[test]
fn the_layer_of_an_item_is_judged_as_the_items_stand() {
    // 4 depends on 1 and 3, in that order.
    assert_eq!(
        order_layer(&graph(), ItemNumber(4), &n(&[3, 1])),
        Ok(vec![ItemChange::Order {
            item: ItemNumber(3),
            to: Place::Before(ItemNumber(1))
        }])
    );
    assert_eq!(order_layer(&graph(), ItemNumber(4), &n(&[1, 3])), Ok(vec![]));
    let merged = with(graph(), 4, Gone::Ended(End::Merged));
    assert_eq!(
        order_layer(&merged, ItemNumber(4), &n(&[1, 3])),
        Err(Refused::Unchangeable(Unchangeable::Ended(End::Merged)))
    );
    assert_eq!(
        order_layer(&graph(), ItemNumber(99), &n(&[1])),
        Err(Refused::NoSuchItem(ItemNumber(99)))
    );
    // An item that has ended is not of the layer: 3 merged leaves 1.
    let three = with(graph(), 3, Gone::Ended(End::Merged));
    assert_eq!(order_layer(&three, ItemNumber(4), &n(&[1])), Ok(vec![]));
    assert_eq!(
        order_layer(&three, ItemNumber(4), &n(&[3, 1])),
        not_the_layer(&[], &[3], &[])
    );
}
