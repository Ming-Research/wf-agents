//! The main dependency of each item, which the store keeps itself in every write (module `mains` of the store).
//!
//! Each rule of the choice is shown through the store, one small case each: the first dependency on an item is its main
//! one; one made the main one takes the place of the one before, and stays in that write, though it goes round; where
//! the main one is taken away, goes round and was not chosen by the write, or another that goes round no other comes
//! before it in the order, the one of those left that goes round no other, then the first in the order, then made
//! first, then of the lowest number takes its place. The order is the same for every item, cancelled or not: a
//! dependency of an item of the item's own project, and then one of an item not cancelled. So an item of another
//! project is the main dependency only where no item of the item's own depends on it; a main one whose item is
//! cancelled stays where every item of its project that depends on the item is cancelled, and a dependency added, or
//! an item reopened, takes its place by the same choice. A dependency goes round where its item reaches the item
//! depended on through another that depends on it and is of the same project, by way of items not cancelled. The choice
//! itself is shown apart from the store on items made for each case (`store::settled` and `store::detours`).
//!
//! A file as the store made it before it kept main dependencies, is opened with the main dependency of each item marked
//! by the same choice; and a store that kept a main dependency by the order before a cancelled item had its own is
//! brought right by its next write.

use store::{First, ItemChange, ItemNumber, Mains};

use super::opening::{all_migrations, done, done_before, first_schema_in, migrate_before};
use super::*;

/// The main dependencies the store gives, checked against the items it gives: one of each item some item depends on,
/// of an item that depends on it; of an item of another project only where no item of the item's own project depends
/// on it, and of a cancelled item only where every other item of the project of the main one that depends on it is
/// cancelled or goes round (`goes_round`, as the model says it), whether the item depended on is cancelled or not; and
/// none of any other.
fn checked(store: &Store, cancelled: &BTreeSet<u64>, goes_round: &dyn Fn(u64, u64) -> bool, said: &str) -> Mains {
    let mains = store
        .mains()
        .unwrap_or_else(|fault| panic!("{said}: the store refuses its mains: {fault:?}"));
    let items = store.items().expect("the items are read");
    let project: BTreeMap<ItemNumber, Option<String>> =
        (items.iter()).map(|item| (item.number, item.project.clone())).collect();
    let mut by: BTreeMap<ItemNumber, Vec<ItemNumber>> = BTreeMap::new();
    for item in &items {
        for on in &item.depends_on {
            by.entry(*on).or_default().push(item.number);
        }
    }
    assert_eq!(
        mains.keys().collect::<Vec<_>>(),
        by.keys().collect::<Vec<_>>(),
        "{said}: the items with a main dependency"
    );
    let is_cancelled = |item: &ItemNumber| cancelled.contains(&item.0);
    for (on, dependents) in &by {
        let main = &mains[on];
        assert!(
            dependents.contains(main),
            "{said}: the main dependency of {on} is {main}'s"
        );
        let own = |item: &ItemNumber| project[item] == project[on];
        assert!(
            own(main) || !dependents.iter().any(own),
            "{said}: the main dependency of {on} is that of {main}, of another project, while an item of its own \
             depends on it"
        );
        assert!(
            !is_cancelled(main)
                || (dependents.iter())
                    .all(|other| own(other) != own(main) || is_cancelled(other) || goes_round(on.0, other.0)),
            "{said}: the main dependency of {on} is that of {main}, which is cancelled, while another of the same \
             project is not"
        );
    }
    mains
}

/// Items kept in a store in memory, each item's work grown by the engine's loop, each write a second after the one
/// before.
struct Kept {
    store: Store,
    works: BTreeMap<u64, (WorkNumber, Driver)>,
    at: u64,
}

impl Kept {
    fn new() -> Self {
        Self::over(Store::in_memory().expect("the store opens"))
    }

    /// Items kept in this store, which holds none yet.
    fn over(store: Store) -> Self {
        Self {
            store,
            works: BTreeMap::new(),
            at: START,
        }
    }

    /// Adds an item of this project depending on these items; gives its number.
    fn add(&mut self, project: &str, on: &[u64]) -> u64 {
        self.at += 1000;
        let new = First {
            project: Some(project.to_string()),
            ..first("an item", "2", &on.iter().copied().map(ItemNumber).collect::<Vec<_>>())
        };
        let (item, work) = (self
            .store
            .add(&new, "judged", Time(self.at), &Work::default(), Dependents::default()))
        .expect("the item is added");
        self.works.insert(item.0, (work, Driver::new()));
        item.0
    }

    /// Makes these changes of items in one write.
    fn change(&mut self, changes: &[(u64, ItemChange)]) {
        self.at += 1000;
        let changes: Vec<(ItemNumber, ItemChange)> = (changes.iter())
            .map(|(item, change)| (ItemNumber(*item), change.clone()))
            .collect();
        (self
            .store
            .change(Time(self.at), Some("as the owner said"), &changes, &[], None))
        .expect("the change is kept");
    }

    /// The item's work takes this, and is saved, as the engine saves what happens to a work.
    fn ends(&mut self, item: u64, event: Event) {
        let (work, d) = self.works.get_mut(&item).expect("the item has a work");
        d.on(event);
        self.store.save(*work, &d.work).expect("the work is saved");
    }

    fn cancel(&mut self, item: u64) {
        let why = Some("no longer wanted".to_string());
        self.ends(item, Event::Cancelled { why });
    }

    fn reopen(&mut self, item: u64) {
        let why = "wanted again".to_string();
        self.ends(item, Event::Reopened { why });
    }

    /// The main dependency of each item some item depends on, as the store gives them.
    fn mains(&self) -> Mains {
        self.store.mains().expect("the store gives its main dependencies")
    }
}

// The first dependency on an item, made as an item is added or by a change, is its main one, and a dependency made
// after it leaves it. Fails where a later dependency takes the place, or where an item depended on by a change has
// none. Milliseconds, in memory.
#[test]
fn the_first_dependency_on_an_item_is_its_main_one_and_one_made_after_it_leaves_it() {
    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("one", &[one]);
    assert_eq!(k.mains(), mains_of(&[(one, two)]));
    let three = k.add("one", &[one]);
    let four = k.add("one", &[]);
    k.change(&[(four, ItemChange::DependsOn(ItemNumber(one)))]);
    assert_eq!(k.mains(), mains_of(&[(one, two)]));
    k.change(&[(four, ItemChange::DependsOn(ItemNumber(three)))]);
    assert_eq!(k.mains(), mains_of(&[(one, two), (three, four)]));
}

// A dependency made the main one takes the place of the one before and stays through a write that leaves it; taken
// away, the earliest made of those left takes its place, and once none is left the item has no main dependency. Fails
// where the one made the main one does not stay, where another than the earliest made is chosen, or where an item
// nothing depends on keeps one. Milliseconds, in memory.
#[test]
fn a_main_dependency_made_stays_until_taken_away_and_then_the_earliest_made_of_those_left_takes_its_place() {
    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("one", &[one]);
    let three = k.add("one", &[one]);
    let four = k.add("one", &[one]);
    k.change(&[(three, ItemChange::Main(ItemNumber(one)))]);
    assert_eq!(k.mains(), mains_of(&[(one, three)]));
    k.change(&[(two, ItemChange::Title("again".into()))]);
    assert_eq!(k.mains(), mains_of(&[(one, three)]));
    k.change(&[(three, ItemChange::NoLongerDependsOn(ItemNumber(one)))]);
    assert_eq!(k.mains(), mains_of(&[(one, two)]));
    k.change(&[(two, ItemChange::NoLongerDependsOn(ItemNumber(one)))]);
    assert_eq!(k.mains(), mains_of(&[(one, four)]));
    k.change(&[(four, ItemChange::NoLongerDependsOn(ItemNumber(one)))]);
    assert_eq!(k.mains(), mains_of(&[]));
}

// Of the dependencies left, one of the item's own project is chosen over one made before it of another project; then
// the one made first, over one of a lower number made after; and of two made at once, the lower number. Fails where a
// rule of the choice is left out or comes in another order. Milliseconds, in memory.
#[test]
fn of_the_dependencies_left_the_own_project_then_the_first_made_then_the_lowest_number_takes_the_place() {
    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("one", &[one]);
    let _other = k.add("two", &[one]);
    let four = k.add("one", &[one]);
    k.change(&[(two, ItemChange::NoLongerDependsOn(ItemNumber(one)))]);
    assert_eq!(k.mains(), mains_of(&[(one, four)]), "the item's own project first");

    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("one", &[]);
    let three = k.add("one", &[one]);
    let four = k.add("one", &[one]);
    k.change(&[(two, ItemChange::DependsOn(ItemNumber(one)))]);
    k.change(&[(three, ItemChange::NoLongerDependsOn(ItemNumber(one)))]);
    assert_eq!(
        k.mains(),
        mains_of(&[(one, four)]),
        "the first made, though of a higher number"
    );

    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("one", &[]);
    let three = k.add("one", &[]);
    let four = k.add("one", &[one]);
    k.change(&[
        (three, ItemChange::DependsOn(ItemNumber(one))),
        (two, ItemChange::DependsOn(ItemNumber(one))),
    ]);
    k.change(&[(four, ItemChange::NoLongerDependsOn(ItemNumber(one)))]);
    assert_eq!(
        k.mains(),
        mains_of(&[(one, two)]),
        "of two made at once, the lower number"
    );
}

// A dependency that goes round is passed over when one is chosen, though it was made first: 3 depends on 1 and comes to
// depend on 4, which depends on 1. Fails where the choice takes no account of what goes round. Milliseconds, in memory.
#[test]
fn a_dependency_that_goes_round_is_passed_over_when_one_is_chosen() {
    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("one", &[one]);
    let three = k.add("one", &[one]);
    let four = k.add("one", &[]);
    k.change(&[(four, ItemChange::DependsOn(ItemNumber(one)))]);
    k.change(&[(three, ItemChange::DependsOn(ItemNumber(four)))]);
    k.change(&[(two, ItemChange::NoLongerDependsOn(ItemNumber(one)))]);
    assert_eq!(k.mains(), mains_of(&[(one, four), (four, three)]));
}

// Of an item not cancelled, the main dependency of a cancelled item moves to one of an item not cancelled, and stays
// where every item that depends on the item is cancelled; a dependency added then takes its place. Fails where a
// cancelled main one stays beside one that is not cancelled, where it moves with nowhere to go, or where a dependency
// added leaves a cancelled one. Milliseconds, in memory.
#[test]
fn a_main_dependency_whose_item_is_cancelled_moves_to_one_not_cancelled_and_stays_where_every_one_is() {
    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("one", &[one]);
    let three = k.add("one", &[one]);
    k.cancel(two);
    assert_eq!(k.mains(), mains_of(&[(one, three)]));
    k.cancel(three);
    assert_eq!(k.mains(), mains_of(&[(one, three)]), "every one is cancelled");
    let four = k.add("one", &[one]);
    assert_eq!(
        k.mains(),
        mains_of(&[(one, four)]),
        "a dependency added takes the place"
    );
}

// An item reopened takes the place of a main dependency whose item is cancelled: 3 is cancelled first, then 2, the
// main one, which stays as every item that depends on 1 is cancelled; 3 reopened takes its place. Fails where a reopen
// leaves the cancelled one. Milliseconds, in memory.
#[test]
fn an_item_reopened_takes_the_place_of_a_main_dependency_whose_item_is_cancelled() {
    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("one", &[one]);
    let three = k.add("one", &[one]);
    k.cancel(three);
    k.cancel(two);
    assert_eq!(k.mains(), mains_of(&[(one, two)]));
    k.reopen(three);
    assert_eq!(k.mains(), mains_of(&[(one, three)]));
}

// An item stands under an item of its own project, cancelled or not, rather than under an item of another project
// that is not cancelled, and a cancel or a reopen of the item or of what depends on it does not move it away: 2 of its
// project and then 3 of another depend on 1; 2 is cancelled, 1 is cancelled, 1 is reopened, and 1 stays under 2. Fails
// where an item is left, or moved, under an item of another project while one of its own depends on it. Milliseconds,
// in memory.
#[test]
fn an_item_stands_under_an_item_of_its_own_project_cancelled_or_not_over_an_open_one_of_another() {
    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("one", &[one]);
    let _three = k.add("two", &[one]);
    k.cancel(two);
    assert_eq!(
        k.mains(),
        mains_of(&[(one, two)]),
        "its own project first, though cancelled"
    );
    k.cancel(one);
    assert_eq!(k.mains(), mains_of(&[(one, two)]), "cancelled, its own project first");
    k.reopen(one);
    assert_eq!(k.mains(), mains_of(&[(one, two)]), "reopened, its own project first");
}

// The item of #264 of Halo-wf: depended on first by an item of another project, then by an item of its own project, both
// not cancelled. The item of its own project takes the place of the one of the other project, which a dependency of
// another project is only where none of the item's own project depends on it, whether the item of its own project is
// cancelled or not, and the item that is not cancelled comes first among those of its own project, whether the item
// depended on is cancelled or not. Fails where the main dependency stays with the item of another project, an item of
// its own project is passed over for one of another, or an item cancelled stays under a cancelled item of its own
// project while one not cancelled depends on it. Milliseconds, in memory.
#[test]
fn an_item_of_its_own_project_takes_the_place_of_the_main_dependency_of_another_project_not_cancelled() {
    let mut k = Kept::new();
    let x = k.add("one", &[]);
    let other = k.add("two", &[x]);
    assert_eq!(
        k.mains(),
        mains_of(&[(x, other)]),
        "no item of its own project depends on it"
    );
    let own = k.add("one", &[x]);
    assert_eq!(k.mains(), mains_of(&[(x, own)]), "its own project takes the place");
    k.cancel(own);
    assert_eq!(
        k.mains(),
        mains_of(&[(x, own)]),
        "cancelled, its own project still comes first"
    );
    let later = k.add("one", &[x]);
    assert_eq!(
        k.mains(),
        mains_of(&[(x, later)]),
        "of its own project, one not cancelled comes first"
    );
    k.cancel(x);
    k.cancel(later);
    k.reopen(own);
    assert_eq!(
        k.mains(),
        mains_of(&[(x, own)]),
        "cancelled itself, it too moves to its own project's item that is not cancelled"
    );
}

// A cancelled item that only an item of another project depends on stays under it, and goes under an item of its own
// project that comes to depend on it: 2 of another project depends on 1, which is cancelled; 3 of its project is added
// depending on 1. Fails where the cancel moves the main one with nowhere better to go, or the item added does not take
// the place. Milliseconds, in memory.
#[test]
fn an_item_of_its_own_project_that_comes_to_depend_on_a_cancelled_item_takes_the_place_of_one_of_another() {
    let mut k = Kept::new();
    let one = k.add("one", &[]);
    let two = k.add("two", &[one]);
    k.cancel(one);
    assert_eq!(k.mains(), mains_of(&[(one, two)]));
    let three = k.add("one", &[one]);
    assert_eq!(k.mains(), mains_of(&[(one, three)]));
}

// A store that kept the main dependency of a cancelled item by the order before, on an item of another project while a
// cancelled item of its own depended on it, is brought right by its next write, though the write touches no dependency:
// the row the order before kept is put in the file by hand, and a title changed moves it, at the time of that write.
// Fails where a write settles again only the items it touches. Milliseconds, on a file.
#[test]
fn a_main_dependency_kept_by_the_order_before_is_brought_right_by_the_next_write() {
    let db = Db::new();
    let mut k = Kept::over(db.open());
    let one = k.add("one", &[]);
    let two = k.add("one", &[one]);
    let three = k.add("two", &[one]);
    k.cancel(two);
    k.cancel(one);
    assert_eq!(k.mains(), mains_of(&[(one, two)]));
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute(
        "INSERT INTO mains (on_item, item, at) VALUES (?1, ?2, NULL)",
        rusqlite::params![one, three],
    )
    .expect("the row of the order before is kept");
    assert_eq!(k.mains(), mains_of(&[(one, three)]), "as the order before kept it");
    k.change(&[(three, ItemChange::Title("again".into()))]);
    assert_eq!(k.mains(), mains_of(&[(one, two)]));
    let (item, at): (Option<u64>, Option<u64>) = (file.query_row(
        "SELECT item, at FROM mains WHERE on_item = ?1 ORDER BY n DESC LIMIT 1",
        [one],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ))
    .expect("the latest row of 1 is read");
    assert_eq!((item, at), (Some(two), Some(k.at)));
}

// A store that kept the main dependency of an item beside a cancelled item that another item reached it through, as the
// rule before did, is brought right by its next write: 1 is depended on by 2 and 3, and 3 depends on 2, so 3 goes round
// 2 while 2 is not cancelled, and 2 is the main one; 2 is cancelled, and 3 takes the place, which the file loses as the
// row the rule before kept (2) is put in it by hand, and a title changed moves it to 3 again, at the time of that write.
// Fails where a write settles only what it touches, or a cancelled item still counts as a step of the way.
#[test]
fn a_main_dependency_kept_beside_a_cancelled_item_a_dependent_goes_round_is_brought_right_by_the_next_write() {
    let db = Db::new();
    let mut k = Kept::over(db.open());
    let one = k.add("one", &[]);
    let two = k.add("one", &[one]);
    let three = k.add("one", &[one, two]);
    assert_eq!(k.mains(), mains_of(&[(one, two), (two, three)]), "3 goes round 2");
    k.cancel(two);
    assert_eq!(
        k.mains(),
        mains_of(&[(one, three), (two, three)]),
        "3 goes round nothing"
    );
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute(
        "INSERT INTO mains (on_item, item, at) VALUES (?1, ?2, NULL)",
        rusqlite::params![one, two],
    )
    .expect("the row of the rule before is kept");
    assert_eq!(
        k.mains(),
        mains_of(&[(one, two), (two, three)]),
        "as the rule before kept it"
    );
    k.change(&[(three, ItemChange::Title("again".into()))]);
    assert_eq!(k.mains(), mains_of(&[(one, three), (two, three)]));
    let (item, at): (Option<u64>, Option<u64>) = (file.query_row(
        "SELECT item, at FROM mains WHERE on_item = ?1 ORDER BY n DESC LIMIT 1",
        [one],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ))
    .expect("the latest row of 1 is read");
    assert_eq!((item, at), (Some(three), Some(k.at)));
}

// A store that kept the main dependency of an item on an item of another project, beside one of its own, as the rule
// before did, is brought right by its next write, though the write touches no dependency: 1 is depended on by 2 of
// another project and then 3 of its own, and 3 is the main one; the row the rule before kept (2) is put in the file by
// hand, and a title changed moves it to 3 again, at the time of that write. Fails where a write settles only what it
// touches, or an item of another project is kept the main dependency while one of the item's own depends on it.
// Milliseconds, on a file.
#[test]
fn a_main_dependency_of_another_project_kept_beside_one_of_its_own_is_brought_right_by_the_next_write() {
    let db = Db::new();
    let mut k = Kept::over(db.open());
    let one = k.add("one", &[]);
    let two = k.add("two", &[one]);
    let three = k.add("one", &[one]);
    assert_eq!(k.mains(), mains_of(&[(one, three)]), "its own project comes first");
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute(
        "INSERT INTO mains (on_item, item, at) VALUES (?1, ?2, NULL)",
        rusqlite::params![one, two],
    )
    .expect("the row of the rule before is kept");
    assert_eq!(k.mains(), mains_of(&[(one, two)]), "as the rule before kept it");
    k.change(&[(two, ItemChange::Title("again".into()))]);
    assert_eq!(k.mains(), mains_of(&[(one, three)]));
    let (item, at): (Option<u64>, Option<u64>) = (file.query_row(
        "SELECT item, at FROM mains WHERE on_item = ?1 ORDER BY n DESC LIMIT 1",
        [one],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ))
    .expect("the latest row of 1 is read");
    assert_eq!((item, at), (Some(three), Some(k.at)));
}

/// Keeps an item of number `number` in a file made before main dependencies were kept, of its project, added at `added` depending on `on`, with
/// its work of the same number.
fn kept_at_37(file: &Connection, number: u64, project: &str, added: u64, on: &[u64]) {
    file.execute(
        "INSERT INTO items (number, title, added, level, project) VALUES (?1, ?2, ?3, '2', ?4)",
        rusqlite::params![number, format!("item {number}"), added, project],
    )
    .expect("an item is kept");
    file.execute(
        "INSERT INTO works (number, item, flow, added) VALUES (?1, ?1, 'judged', ?2)",
        rusqlite::params![number, added],
    )
    .expect("its work is kept");
    for on in on {
        file.execute(
            "INSERT INTO depends (item, on_item) VALUES (?1, ?2)",
            rusqlite::params![number, on],
        )
        .expect("a dependency is kept");
    }
}

/// Keeps the `n`th change of an item, made at `at`.
fn changed_at_37(file: &Connection, item: u64, n: u64, at: u64, change: &str) {
    file.execute(
        "INSERT INTO item_changes (item, n, at, change, why) VALUES (?1, ?2, ?3, ?4, 'as it was')",
        rusqlite::params![item, n, at, change],
    )
    .expect("a change is kept");
}

// The store before it kept main dependencies drew an item under the item of the lowest number that depends on it, a
// cancelled one too. Opened, a file of then marks each item's main dependency by the store's own choice: one of an item
// of the item's own project before another, then of an item not cancelled before a cancelled one, then made first, of
// the lowest number.
#[test]
fn a_file_before_main_dependencies_were_kept_is_opened_with_the_main_dependency_of_each_item_marked() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        first_schema_in(&file);
        migrate_before(&file, "202611261700");
        assert_eq!(done(&db.path), done_before("202611261700"));
        // 2, cancelled, was added depending on 1; 3, open, came to depend on 1 later.
        kept_at_37(&file, 1, "one", 10, &[]);
        kept_at_37(&file, 2, "one", 20, &[1]);
        kept_at_37(&file, 3, "one", 30, &[]);
        changed_at_37(&file, 3, 1, 50, r#"{"DependsOn":1}"#);
        file.execute("INSERT INTO cancelled (work, at) VALUES (2, 1)", [])
            .expect("its cancel is kept");
        // 5, of another project, and then 6 were added depending on 4.
        kept_at_37(&file, 4, "one", 40, &[]);
        kept_at_37(&file, 5, "two", 45, &[4]);
        kept_at_37(&file, 6, "one", 60, &[4]);
        // 8 and 9, both cancelled, depend on 7.
        kept_at_37(&file, 7, "one", 70, &[]);
        kept_at_37(&file, 8, "one", 80, &[7]);
        kept_at_37(&file, 9, "one", 90, &[7]);
        file.execute("INSERT INTO cancelled (work, at) VALUES (8, 1), (9, 1)", [])
            .expect("their cancels are kept");
        // 11, cancelled and reopened since, and then 12 depend on 10.
        kept_at_37(&file, 10, "one", 100, &[]);
        kept_at_37(&file, 11, "one", 110, &[10]);
        kept_at_37(&file, 12, "one", 120, &[10]);
        file.execute("INSERT INTO cancelled (work, at) VALUES (11, 1)", [])
            .expect("its cancel is kept");
        file.execute(
            "INSERT INTO reopened (work, at, why) VALUES (11, 2, 'wanted again')",
            [],
        )
        .expect("its reopen is kept");
        // 14 was added depending on 13, gave it up, and came to depend on it again after 15 was added depending on it.
        kept_at_37(&file, 13, "one", 130, &[]);
        kept_at_37(&file, 14, "one", 140, &[13]);
        changed_at_37(&file, 14, 1, 150, r#"{"NoLongerDependsOn":13}"#);
        kept_at_37(&file, 15, "one", 160, &[13]);
        changed_at_37(&file, 14, 2, 170, r#"{"DependsOn":13}"#);
        // Nothing depends on 16.
        kept_at_37(&file, 16, "one", 180, &[]);
        // 18, open and of another project, and then 19, cancelled and of its project, depend on 17, cancelled.
        kept_at_37(&file, 17, "one", 190, &[]);
        kept_at_37(&file, 18, "two", 200, &[17]);
        kept_at_37(&file, 19, "one", 210, &[17]);
        file.execute("INSERT INTO cancelled (work, at) VALUES (17, 1), (19, 1)", [])
            .expect("their cancels are kept");
        // 21, 22 and 23 depend on 20. The earliest, 21, also reaches 22 through 24. The path from 22 to 23
        // passes through 25, which is cancelled, so 22 is the first that reaches no other dependent of 20.
        kept_at_37(&file, 20, "one", 220, &[]);
        kept_at_37(&file, 21, "one", 230, &[20]);
        kept_at_37(&file, 22, "one", 240, &[20]);
        kept_at_37(&file, 23, "one", 250, &[20]);
        kept_at_37(&file, 24, "one", 260, &[22]);
        kept_at_37(&file, 25, "one", 270, &[23]);
        changed_at_37(&file, 21, 1, 280, r#"{"DependsOn":24}"#);
        changed_at_37(&file, 22, 1, 290, r#"{"DependsOn":25}"#);
        file.execute("INSERT INTO cancelled (work, at) VALUES (25, 1)", [])
            .expect("the intervening item is cancelled");
    }
    let store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    let cancelled = BTreeSet::from([2, 8, 9, 17, 19, 25]);
    let mains = checked(
        &store,
        &cancelled,
        &|on, item| (on, item) == (20, 21),
        "as the file was opened",
    );
    let expected: Mains = [
        (1, 3),
        (4, 6),
        (7, 8),
        (10, 11),
        (13, 15),
        (17, 19),
        (20, 22),
        (22, 24),
        (23, 25),
        (24, 21),
        (25, 22),
    ]
    .into_iter()
    .map(|(on, main)| (ItemNumber(on), ItemNumber(main)))
    .collect();
    assert_eq!(mains, expected);
    // Each was marked once, with no time, which the store did not keep.
    let file = Connection::open(&db.path).expect("the database opens");
    let rows: Vec<(u64, Option<u64>, Option<u64>)> = (file.prepare("SELECT on_item, item, at FROM mains ORDER BY n"))
        .expect("the main dependencies are read")
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the main dependencies are read")
        .collect::<Result<_, _>>()
        .expect("the main dependencies are read");
    let marked: Vec<(u64, Option<u64>, Option<u64>)> =
        (expected.iter()).map(|(on, main)| (on.0, Some(main.0), None)).collect();
    assert_eq!(rows, marked);
}

// A change that makes a dependency the main one, or comes to depend on an item, names an item the store has.
#[test]
fn a_dependency_made_the_main_one_of_an_item_the_store_does_not_have_is_refused_and_nothing_is_kept() {
    let mut store = Store::in_memory().expect("the store opens");
    let nothing = Work::default();
    store
        .add(
            &first("first", "2", &[]),
            "judged",
            Time(10),
            &nothing,
            Dependents::default(),
        )
        .unwrap();
    store
        .add(
            &first("second", "2", &[ItemNumber(1)]),
            "judged",
            Time(20),
            &nothing,
            Dependents::default(),
        )
        .unwrap();
    let before = (store.items().unwrap(), store.mains().unwrap());
    assert_eq!(
        store.change(
            Time(30),
            Some("x"),
            &[(ItemNumber(2), ItemChange::Main(ItemNumber(9)))],
            &[],
            None
        ),
        Err(store::Fault::NoSuchDependency(ItemNumber(9)))
    );
    assert_eq!((store.items().unwrap(), store.mains().unwrap()), before);
}

/// An item of this project, added at `added`, depending on these items.
fn item_of(number: u64, project: &str, added: u64, on: &[u64]) -> store::Item {
    let first = First {
        title: format!("item {number}"),
        level: Some("2".to_string()),
        project: Some(project.to_string()),
        depends_on: on.iter().copied().map(ItemNumber).collect(),
        tags: Vec::new(),
        continues: None,
    };
    store::Item::new(ItemNumber(number), Time(added), first, Vec::new())
}

fn detour(of: u64, main: u64, through: u64) -> store::Detour {
    store::Detour {
        of: ItemNumber(of),
        main: ItemNumber(main),
        through: ItemNumber(through),
    }
}

fn mains_of(pairs: &[(u64, u64)]) -> Mains {
    pairs
        .iter()
        .map(|(on, main)| (ItemNumber(*on), ItemNumber(*main)))
        .collect()
}

// 2 depends on 1 and on 3, and 3 depends on 1: 2 reaches 1 through 3, and would stand beside 3, which waits for 1, so 1
// is to stand under 3, though the dependency of 2 on it was made first. With 3 cancelled, 3 is no step of a way and no
// item to stand beside, so 2 goes round nothing, and 1 stands under 2, an item not cancelled, over 3, which is
// cancelled. A main one that goes round is left by the write unless the write chose it.
#[test]
fn an_item_is_never_chosen_the_main_dependency_by_an_item_that_reaches_it_through_another() {
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1, 3]),
        item_of(3, "one", 30, &[1]),
    ];
    let none = BTreeSet::new();
    assert_eq!(
        store::settled(&items, &none, &mains_of(&[]), &[]),
        mains_of(&[(1, 3), (3, 2)])
    );
    let cancelled = BTreeSet::from([ItemNumber(3)]);
    assert_eq!(
        store::settled(&items, &cancelled, &mains_of(&[(1, 3), (3, 2)]), &[]),
        mains_of(&[(1, 2), (3, 2)]),
        "2 goes round no other, as 3 is cancelled, and is not cancelled"
    );
    assert_eq!(
        store::settled(&items, &cancelled, &mains_of(&[]), &[]),
        mains_of(&[(1, 2), (3, 2)])
    );
    assert_eq!(store::detours(&items, &cancelled, &mains_of(&[(1, 2), (3, 2)])), []);
    // One that goes round is moved, unless the write chose it, which the store keeps as it is given, and the driver
    // refuses what would give it.
    let kept = mains_of(&[(1, 2), (3, 2)]);
    assert_eq!(
        store::settled(&items, &none, &kept, &[]),
        mains_of(&[(1, 3), (3, 2)]),
        "moved by a write that did not choose it"
    );
    assert_eq!(
        store::settled(&items, &none, &kept, &[(ItemNumber(1), ItemNumber(2))]),
        kept
    );
    assert_eq!(store::detours(&items, &none, &kept), [detour(1, 2, 3)]);
    assert_eq!(store::detours(&items, &none, &mains_of(&[(1, 3), (3, 2)])), []);
}

// 2 depends on 1, 3 and 4; 3 depends on 1; 4 depends on 1 and 5; 5 depends on 1. 2 reaches 3, 4 and, through 4, 5; of
// them 3 and 5 reach no other dependent of 1, and 1 is to stand under the lower, 3. With 3 cancelled it is no item to
// stand beside, and 2 reaches 4 and 5 only: 1 is to stand under 5, an item not cancelled, so that no detour names a
// cancelled item.
#[test]
fn the_item_to_stand_under_is_never_one_that_is_cancelled() {
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1, 3, 4]),
        item_of(3, "one", 30, &[1]),
        item_of(4, "one", 40, &[1, 5]),
        item_of(5, "one", 50, &[1]),
    ];
    let none = BTreeSet::new();
    assert_eq!(store::detours(&items, &none, &mains_of(&[(1, 2)])), [detour(1, 2, 3)]);
    let cancelled = BTreeSet::from([ItemNumber(3)]);
    assert_eq!(
        store::detours(&items, &cancelled, &mains_of(&[(1, 2)])),
        [detour(1, 2, 5)]
    );
    assert_eq!(
        store::detours(&items, &cancelled, &mains_of(&[(1, 4)])),
        [detour(1, 4, 5)]
    );
    assert_eq!(store::detours(&items, &cancelled, &mains_of(&[(1, 5)])), []);
}

// 5 depends on 1 and 2, 2 on 1 and 3, 3 on 1 and 4, 4 on 1: of the items 5 reaches that depend on 1, 2, 3 and 4, 2 and 3
// reach another, so 1 is to stand under 4, which reaches none, and not under 2, the lowest.
#[test]
fn the_item_to_stand_under_is_one_that_reaches_no_other_dependent() {
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1, 3]),
        item_of(3, "one", 30, &[1, 4]),
        item_of(4, "one", 40, &[1]),
        item_of(5, "one", 50, &[1, 2]),
    ];
    assert_eq!(
        store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 5)])),
        [detour(1, 5, 4)]
    );
    assert_eq!(
        store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 2)])),
        [detour(1, 2, 4)]
    );
    assert_eq!(store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 4)])), []);
    // Nothing is chosen that goes round: of 2, 3, 4 and 5 only 4 goes round no other.
    let chosen = store::settled(&items, &BTreeSet::new(), &mains_of(&[]), &[]);
    assert_eq!(chosen[&ItemNumber(1)], ItemNumber(4));
}

// The page draws each project's tree apart: an item of another project stands in another tree, so it is no item beside
// which an item of the project would stand, and an item of the project that reaches it is not made to go round it.
#[test]
fn only_the_dependents_of_the_items_own_project_stand_beside_one_another() {
    let none = BTreeSet::new();
    // 3, of another project, depends on 1; 2 depends on 1 and 3.
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1, 3]),
        item_of(3, "two", 30, &[1]),
    ];
    assert_eq!(store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 2)])), []);
    assert_eq!(
        store::settled(&items, &none, &mains_of(&[]), &[])[&ItemNumber(1)],
        ItemNumber(2)
    );
    // A dependent of another project is no detour, though it reaches an item of the project that depends on 1.
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1]),
        item_of(3, "two", 30, &[1, 2]),
    ];
    assert_eq!(store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 3)])), []);
    // An item only an item of another project depends on stands where that one is.
    let items = [item_of(1, "one", 10, &[]), item_of(2, "two", 20, &[1])];
    assert_eq!(
        store::settled(&items, &none, &mains_of(&[]), &[])[&ItemNumber(1)],
        ItemNumber(2)
    );
}

// The store keeps the main dependency a write chooses, though it goes round, and moves it at the next write: 2 comes to
// depend on 3, which depends on 1, and 2, the main dependency of 1, goes round 3, so 1 goes to 3 in the write that made
// it go round; 2 is chosen the main one again, and stays while the write is the one that chose it, and an unrelated
// write moves it to 3 again, as the store opens with it. Fails where a main dependency that goes round is kept by a
// write that did not choose it, or moved by the write that chose it.
#[test]
fn a_main_dependency_that_goes_round_is_kept_only_by_the_write_that_chose_it() {
    let db = Db::new();
    let mut store = db.open();
    let nothing = Work::default();
    for (number, on) in [(1, vec![]), (2, vec![ItemNumber(1)]), (3, vec![ItemNumber(1)])] {
        store
            .add(
                &first(&format!("item {number}"), "2", &on),
                "judged",
                Time(10 * number),
                &nothing,
                Dependents::default(),
            )
            .expect("the item is added");
    }
    let change = |store: &mut Store, at: u64, item: u64, change: ItemChange| {
        store
            .change(Time(at), Some("why"), &[(ItemNumber(item), change)], &[], None)
            .expect("the change is kept");
    };
    let detours = |store: &Store| store::detours(&store.items().unwrap(), &BTreeSet::new(), &store.mains().unwrap());
    assert_eq!(store.mains().unwrap(), mains_of(&[(1, 2)]));
    // 2 comes to depend on 3, which depends on 1: 2 goes round 3, and is not kept by the write that makes it.
    change(&mut store, 100, 2, ItemChange::DependsOn(ItemNumber(3)));
    assert_eq!(store.mains().unwrap(), mains_of(&[(1, 3), (3, 2)]));
    assert_eq!(detours(&store), []);
    // Chosen, it stays, going round.
    change(&mut store, 110, 2, ItemChange::Main(ItemNumber(1)));
    assert_eq!(store.mains().unwrap(), mains_of(&[(1, 2), (3, 2)]));
    assert_eq!(detours(&store), [detour(1, 2, 3)]);
    // A write that chooses nothing moves it, and the store opens with it moved.
    change(&mut store, 120, 3, ItemChange::Title("again".into()));
    assert_eq!(store.mains().unwrap(), mains_of(&[(1, 3), (3, 2)]));
    drop(store);
    let store = db.open();
    assert_eq!(store.mains().unwrap(), mains_of(&[(1, 3), (3, 2)]));
}

// 2 depends on 1 and on 4, 4 on 3 and 3 on 1: 2 reaches 3, which depends on 1, through 4, which does not depend on 1,
// whatever project 4 is of.
#[test]
fn an_item_reaches_another_through_items_that_do_not_depend_on_the_item_depended_on() {
    for through in ["one", "two"] {
        let items = [
            item_of(1, "one", 10, &[]),
            item_of(2, "one", 20, &[1, 4]),
            item_of(3, "one", 30, &[1]),
            item_of(4, through, 40, &[3]),
        ];
        assert_eq!(
            store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 2)])),
            [detour(1, 2, 3)],
            "through an item of project {through}"
        );
        assert_eq!(store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 3)])), []);
        assert_eq!(
            store::settled(&items, &BTreeSet::new(), &mains_of(&[]), &[])[&ItemNumber(1)],
            ItemNumber(3),
            "through an item of project {through}"
        );
    }
}

// 4 depends on 1, 2 and 3, and 2 and 3 depend on 1 and reach nothing else: 4 reaches both, and 1 is to stand under the
// lowest of them, 2. Of 2 and 3, neither goes round, and the earliest made is chosen.
#[test]
fn the_item_to_stand_under_is_the_lowest_of_those_that_reach_no_other_dependent() {
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1]),
        item_of(3, "one", 30, &[1]),
        item_of(4, "one", 40, &[1, 2, 3]),
    ];
    assert_eq!(
        store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 4)])),
        [detour(1, 4, 2)]
    );
    assert_eq!(store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 2)])), []);
    assert_eq!(store::detours(&items, &BTreeSet::new(), &mains_of(&[(1, 3)])), []);
    assert_eq!(
        store::settled(&items, &BTreeSet::new(), &mains_of(&[]), &[])[&ItemNumber(1)],
        ItemNumber(2)
    );
}

// The order of the choice, on items made for it, is the same whether the item depended on is cancelled or not: 2 of the
// item's project and 3 of another depend on 1, and then 4 of its project. Whatever is cancelled, 2 is chosen over 3,
// as it is of the item's own project, though it is cancelled and 3 is not; and 4, of its own project and not
// cancelled, over 2. Fails where the order is not one for every item, or the project does not come before whether the
// dependent is cancelled.
#[test]
fn the_order_of_the_choice_is_the_own_project_and_then_not_cancelled_for_an_item_cancelled_or_not() {
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1]),
        item_of(3, "two", 30, &[1]),
    ];
    let cancelled = |numbers: &[u64]| numbers.iter().copied().map(ItemNumber).collect::<BTreeSet<_>>();
    let none = mains_of(&[]);
    for of_cancelled in [&[1, 2][..], &[2], &[1], &[]] {
        assert_eq!(
            store::settled(&items, &cancelled(of_cancelled), &none, &[]),
            mains_of(&[(1, 2)]),
            "cancelled: {of_cancelled:?}"
        );
    }
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1]),
        item_of(3, "two", 30, &[1]),
        item_of(4, "one", 40, &[1]),
    ];
    for of_cancelled in [&[1, 2][..], &[2], &[1, 3], &[]] {
        let wanted = if of_cancelled.contains(&2) {
            mains_of(&[(1, 4)])
        } else {
            mains_of(&[(1, 2)])
        };
        assert_eq!(
            store::settled(&items, &cancelled(of_cancelled), &none, &[]),
            wanted,
            "cancelled: {of_cancelled:?}"
        );
    }
}

// A main dependency kept stays only where no dependency that goes round no other comes before it in the order, whether
// the item depended on is cancelled or not: of 1 cancelled, one on 3, of another project, moves to 2, of its own
// project, and then to 4, of its own and not cancelled, where 2 is cancelled; one on 2, cancelled, moves to 4, and one
// on 4 stays; and where only items of other projects depend on 1, one stays whichever it is. Of 1 not cancelled, the
// same holds. Fails where a kept one is not held to the order, so that an item is left under an item of another project
// while one of its own depends on it, or under a cancelled item while one not cancelled of its own project does.
#[test]
fn a_kept_main_dependency_stays_only_where_none_comes_before_it_for_an_item_cancelled_or_not() {
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1]),
        item_of(3, "two", 30, &[1]),
        item_of(4, "one", 40, &[1]),
    ];
    for cancelled in [
        BTreeSet::from([ItemNumber(1), ItemNumber(2)]),
        BTreeSet::from([ItemNumber(2)]),
    ] {
        for (kept, main) in [(3, 4), (2, 4), (4, 4)] {
            assert_eq!(
                store::settled(&items, &cancelled, &mains_of(&[(1, kept)]), &[]),
                mains_of(&[(1, main)]),
                "kept {kept}, cancelled {cancelled:?}"
            );
        }
    }
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1]),
        item_of(3, "two", 30, &[1]),
    ];
    let none = BTreeSet::new();
    assert_eq!(
        store::settled(&items, &none, &mains_of(&[(1, 3)]), &[]),
        mains_of(&[(1, 2)]),
        "of 1 not cancelled, one of another project moves to one of its own"
    );
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "two", 20, &[1]),
        item_of(3, "three", 30, &[1]),
    ];
    for cancelled in [BTreeSet::from([ItemNumber(1)]), BTreeSet::new()] {
        for main in [2, 3] {
            assert_eq!(
                store::settled(&items, &cancelled, &mains_of(&[(1, main)]), &[]),
                mains_of(&[(1, main)])
            );
        }
    }
}

// A dependency that goes round is passed over before the order of a cancelled item is looked at: 2 depends on 1 and 3,
// 3 on 1, both of 1's project, and 4 of another project on 1; 1 is cancelled and 3 is not. 2 goes round 3, so 3 is
// chosen, over 4; a kept one on 2, going round, is moved to 3 unless the write chose it. Fails where the choice takes
// one that goes round, or puts the item under another project's item while one of its own that goes round no other is
// there.
#[test]
fn a_dependency_that_goes_round_is_passed_over_by_the_order_of_a_cancelled_item() {
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1, 3]),
        item_of(3, "one", 30, &[1]),
        item_of(4, "two", 40, &[1]),
    ];
    let cancelled = BTreeSet::from([ItemNumber(1)]);
    let of_one = |kept: &[(u64, u64)], asked: &[(u64, u64)]| {
        let asked: Vec<(ItemNumber, ItemNumber)> =
            asked.iter().map(|(a, b)| (ItemNumber(*a), ItemNumber(*b))).collect();
        store::settled(&items, &cancelled, &mains_of(kept), &asked)[&ItemNumber(1)]
    };
    assert_eq!(of_one(&[], &[]), ItemNumber(3));
    assert_eq!(of_one(&[(1, 4)], &[]), ItemNumber(3));
    assert_eq!(of_one(&[(1, 2)], &[]), ItemNumber(3));
    assert_eq!(of_one(&[(1, 2)], &[(1, 2)]), ItemNumber(2));
}

// A cancelled item is no step of a way and no item to stand beside: 2 depends on 1 and 3, 3 on 1 and 4, 4 on 1. 2
// reaches 3 and 4, and 1 is to stand under 4, which reaches none. With 4 cancelled, 2 reaches 3 only, and 1 is to
// stand under 3, not under 4. With 3 and 4 both cancelled, 2 reaches none, goes round nothing, and 1 stands under 2,
// which is not cancelled. Fails where a cancelled item is a step of a way or an item to stand beside.
#[test]
fn a_cancelled_item_is_no_step_of_a_way_and_no_item_to_stand_beside() {
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1, 3]),
        item_of(3, "one", 30, &[1, 4]),
        item_of(4, "one", 40, &[1]),
    ];
    let none = BTreeSet::new();
    assert_eq!(
        store::settled(&items, &none, &mains_of(&[]), &[])[&ItemNumber(1)],
        ItemNumber(4)
    );
    let four = BTreeSet::from([ItemNumber(4)]);
    assert_eq!(store::detours(&items, &four, &mains_of(&[(1, 2)])), [detour(1, 2, 3)]);
    assert_eq!(
        store::settled(&items, &four, &mains_of(&[]), &[])[&ItemNumber(1)],
        ItemNumber(3)
    );
    let both = BTreeSet::from([ItemNumber(3), ItemNumber(4)]);
    assert_eq!(store::detours(&items, &both, &mains_of(&[(1, 2)])), []);
    assert_eq!(
        store::settled(&items, &both, &mains_of(&[]), &[])[&ItemNumber(1)],
        ItemNumber(2)
    );
}

/// A seeded generator of numbers, so that a case that fails comes again by its seed.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Random {
        let mut random = Random(seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) | 1);
        for _ in 0..4 {
            random.below(2);
        }
        random
    }

    /// A number below `n`, which is more than none.
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % n
    }
}

/// A graph of items as the store would be given it, with what a write leaves to the choice of main dependencies: the
/// dependencies by their dependent and the item depended on, each with when it was made; each item's project; the
/// items cancelled; the main dependencies kept before the write (some of them stale: of an item that does not depend
/// on it); and the main dependencies the write chose.
#[derive(Debug)]
struct Graph {
    count: u64,
    made: BTreeMap<(u64, u64), u64>,
    project: BTreeMap<u64, &'static str>,
    cancelled: BTreeSet<u64>,
    kept: BTreeMap<u64, u64>,
    asked: Vec<(u64, u64)>,
}

impl Graph {
    /// A graph of three to eight items with no cycle: an item depends only on those before it in a random order of the
    /// numbers, so that the order of the numbers says nothing of the order of the dependencies.
    fn new(seed: u64) -> Graph {
        let mut random = Random::new(seed);
        let count = 3 + random.below(6);
        let mut order: Vec<u64> = (1..=count).collect();
        order.sort_by_key(|number| (random.below(1000), *number));
        let density = 15 + random.below(50);
        let two = random.below(3);
        let cancels = 1 + random.below(3);
        let mut made = BTreeMap::new();
        let mut project = BTreeMap::new();
        let mut cancelled = BTreeSet::new();
        for (at, dependent) in order.iter().enumerate() {
            project.insert(*dependent, if two > 0 && random.below(3) == 0 { "two" } else { "one" });
            if random.below(cancels + 1) == 0 {
                cancelled.insert(*dependent);
            }
            for on in &order[..at] {
                if random.below(100) < density {
                    // Added with it, at one of few times so that some tie, or come to later.
                    let time = if random.below(3) == 0 {
                        100 + 10 * random.below(5)
                    } else {
                        10 * (1 + *dependent % 3)
                    };
                    made.insert((*dependent, *on), time);
                }
            }
        }
        let mut graph = Graph {
            count,
            made,
            project,
            cancelled,
            kept: BTreeMap::new(),
            asked: Vec::new(),
        };
        let by = graph.by();
        for (of, dependents) in &by {
            let pick =
                |random: &mut Random| dependents[usize::try_from(random.below(dependents.len() as u64)).unwrap()];
            match random.below(10) {
                0 => {}
                1 => {
                    graph.kept.insert(*of, 1 + random.below(count));
                }
                _ => {
                    graph.kept.insert(*of, pick(&mut random));
                }
            }
            if random.below(6) == 0 {
                graph.asked.push((*of, pick(&mut random)));
            }
        }
        graph
    }

    /// The dependents of each item depended on, in the order of their numbers.
    fn by(&self) -> BTreeMap<u64, Vec<u64>> {
        let mut by: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (dependent, on) in self.made.keys() {
            by.entry(*on).or_default().push(*dependent);
        }
        by.values_mut().for_each(|dependents| dependents.sort());
        by
    }

    /// The items as the store reads them: the first dependencies of an item are those made with its addition, and
    /// the rest come by changes at their times.
    fn items(&self) -> Vec<store::Item> {
        (1..=self.count)
            .map(|number| {
                let added = 10 * (1 + number % 3);
                let on = |later: bool| -> Vec<(ItemNumber, u64)> {
                    (self.made.iter())
                        .filter(|((dependent, _), made)| *dependent == number && (**made != added) == later)
                        .map(|((_, on), made)| (ItemNumber(*on), *made))
                        .collect()
                };
                let first = First {
                    title: format!("item {number}"),
                    level: Some("2".to_string()),
                    project: Some(self.project[&number].to_string()),
                    depends_on: on(false).into_iter().map(|(on, _)| on).collect(),
                    tags: Vec::new(),
                    continues: None,
                };
                let mut later = on(true);
                later.sort_by_key(|(_, made)| *made);
                let changes = (later.into_iter())
                    .map(|(on, made)| store::Change {
                        at: Time(made),
                        what: ItemChange::DependsOn(on),
                        why: None,
                        by: None,
                    })
                    .collect();
                store::Item::new(ItemNumber(number), Time(added), first, changes)
            })
            .collect()
    }

    fn cancelled(&self) -> BTreeSet<ItemNumber> {
        self.cancelled.iter().copied().map(ItemNumber).collect()
    }

    /// What a write that kept these leaves to `store::settled`: the kept ones with the chosen ones set over them.
    fn wanted(&self) -> Mains {
        let mut wanted = self.kept.clone();
        wanted.extend(self.asked.iter().copied());
        wanted
            .iter()
            .map(|(of, main)| (ItemNumber(*of), ItemNumber(*main)))
            .collect()
    }

    fn asked(&self) -> Vec<(ItemNumber, ItemNumber)> {
        (self.asked.iter())
            .map(|(of, main)| (ItemNumber(*of), ItemNumber(*main)))
            .collect()
    }
}

/// What the choice of main dependencies is, worked out by the module's words alone, and by other means than the
/// module: the ways between the items not cancelled are closed over by Warshall's method, in place of a walk.
struct Oracle<'a> {
    graph: &'a Graph,
    by: BTreeMap<u64, Vec<u64>>,
    /// The pairs of items not cancelled of which the first reaches the second through items not cancelled.
    reach: BTreeSet<(u64, u64)>,
}

impl<'a> Oracle<'a> {
    fn new(graph: &'a Graph) -> Oracle<'a> {
        let open = |item: &u64| !graph.cancelled.contains(item);
        let mut reach: BTreeSet<(u64, u64)> = (graph.made.keys())
            .filter(|(dependent, on)| open(dependent) && open(on))
            .copied()
            .collect();
        for k in 1..=graph.count {
            for i in 1..=graph.count {
                for j in 1..=graph.count {
                    if reach.contains(&(i, k)) && reach.contains(&(k, j)) {
                        reach.insert((i, j));
                    }
                }
            }
        }
        Oracle {
            graph,
            by: graph.by(),
            reach,
        }
    }

    /// The dependents of `of` of the project of `of`: the items that stand beside one another under the item `of`
    /// stands under.
    fn siblings(&self, of: u64) -> Vec<u64> {
        (self.by.get(&of).into_iter().flatten())
            .filter(|dependent| self.graph.project[*dependent] == self.graph.project[&of])
            .copied()
            .collect()
    }

    /// The item `main`, a dependent of `of`, is to stand beside, though it reaches the item depended on through it:
    /// the lowest-numbered of those it reaches that reaches none of the others.
    fn through(&self, of: u64, main: u64) -> Option<u64> {
        let siblings = self.siblings(of);
        if !siblings.contains(&main) {
            return None;
        }
        (siblings.iter().copied())
            .filter(|other| self.reach.contains(&(main, *other)))
            .filter(|other| !siblings.iter().any(|third| self.reach.contains(&(*other, *third))))
            .min()
    }

    /// What the dependent `dependent` of `of` stands as by the order, each false where it is met: being of a project
    /// other than `of`'s, then being cancelled.
    fn key(&self, of: u64, dependent: u64) -> (bool, bool) {
        (
            self.graph.project[&dependent] != self.graph.project[&of],
            self.graph.cancelled.contains(&dependent),
        )
    }

    /// The main dependency of each item depended on, as the module says a write leaves them.
    fn settled(&self) -> BTreeMap<u64, u64> {
        let mut wanted = self.graph.kept.clone();
        wanted.extend(self.graph.asked.iter().copied());
        let mut mains = BTreeMap::new();
        for (of, dependents) in &self.by {
            let best = (dependents.iter().copied())
                .filter(|dependent| self.through(*of, *dependent).is_none())
                .map(|dependent| self.key(*of, dependent))
                .min()
                .expect("some dependent goes round none");
            let stays = (wanted.get(of).copied()).filter(|main| {
                dependents.contains(main)
                    && (self.graph.asked.contains(&(*of, *main)) || self.through(*of, *main).is_none())
                    && self.key(*of, *main) <= best
            });
            let take = || {
                (dependents.iter().copied())
                    .filter(|dependent| self.through(*of, *dependent).is_none())
                    .min_by_key(|dependent| {
                        (
                            self.key(*of, *dependent),
                            self.graph.made[&(*dependent, *of)],
                            *dependent,
                        )
                    })
            };
            mains.insert(*of, stays.or_else(take).expect("some dependent goes round none"));
        }
        mains
    }
}

fn plain(mains: &Mains) -> BTreeMap<u64, u64> {
    mains.iter().map(|(of, main)| (of.0, main.0)).collect()
}

// The choice of main dependencies, over many graphs of items with a random set cancelled, main dependencies kept
// before (some stale) and main dependencies a write chose, is what the module says, which a second working of it
// gives by other means (Warshall's closure of the ways in place of a walk, and the rules written out again). Each
// graph is worked from its seed alone. Fails where the choice differs from the module's words on any such graph: a
// cancelled item taken for a step of a way or for an item to stand beside, a main dependency that goes round kept
// where the write did not choose it, one the write chose moved, or the rules of the order broken.
#[test]
fn the_choice_of_main_dependencies_is_what_the_module_says_on_random_graphs() {
    for seed in 0..1000 {
        let graph = Graph::new(seed);
        let said = format!("seed {seed}: {graph:?}");
        let items = graph.items();
        let oracle = Oracle::new(&graph);
        let settled = store::settled(&items, &graph.cancelled(), &graph.wanted(), &graph.asked());
        assert_eq!(plain(&settled), oracle.settled(), "{said}");
    }
}

// What the choice leaves is held to the rules alone, with no second working of it: an item depended on has a main
// dependency, of an item that depends on it; one that goes round is only one the write chose, and is named through an
// item not cancelled, of the project, that depends on the item and the main one reaches; a write that chooses nothing
// leaves none that goes round and, worked again over what it left, leaves it all as it was. Fails where the choice
// leaves a main dependency that goes round that the write did not choose, a detour through a cancelled item, an item
// depended on with none, or a result that moves again when nothing was written.
#[test]
fn what_the_choice_leaves_holds_to_the_rules_on_random_graphs() {
    for seed in 0..1000 {
        let graph = Graph::new(seed);
        let said = format!("seed {seed}: {graph:?}");
        let (items, cancelled) = (graph.items(), graph.cancelled());
        let by = graph.by();
        let settled = store::settled(&items, &cancelled, &graph.wanted(), &graph.asked());
        let settled_plain = plain(&settled);
        assert_eq!(
            settled_plain.keys().collect::<Vec<_>>(),
            by.keys().collect::<Vec<_>>(),
            "{said}"
        );
        let oracle = Oracle::new(&graph);
        for (of, main) in &settled_plain {
            assert!(by[of].contains(main), "{said}: the main dependency of {of} is {main}'s");
            // Wherever an item of the project of `of` depends on it, its main dependency is of that project: the page
            // draws an item some item of its own project depends on under one, never at the top of its tree.
            assert!(
                graph.project[main] == graph.project[of]
                    || !by[of].iter().any(|other| graph.project[other] == graph.project[of]),
                "{said}: the main dependency of {of} is {main}'s, of another project, while an item of its own depends on it"
            );
            // And no dependent that goes round no other comes before it: of the project of `of` first, and of those
            // one not cancelled first, for an item cancelled or not.
            for other in &by[of] {
                assert!(
                    oracle.through(*of, *other).is_some() || oracle.key(*of, *main) <= oracle.key(*of, *other),
                    "{said}: {other} comes before the main dependency of {of}, {main}"
                );
            }
        }
        let detours = store::detours(&items, &cancelled, &settled);
        for detour in &detours {
            let (of, main, through) = (detour.of.0, detour.main.0, detour.through.0);
            assert!(
                graph.asked.contains(&(of, main)),
                "{said}: {detour:?} was not chosen by the write"
            );
            assert!(
                !graph.cancelled.contains(&through),
                "{said}: {detour:?} names a cancelled item"
            );
            assert!(
                by[&of].contains(&through),
                "{said}: {detour:?}: {through} does not depend on {of}"
            );
            assert_eq!(graph.project[&through], graph.project[&of], "{said}: {detour:?}");
            assert!(
                oracle.reach.contains(&(main, through)),
                "{said}: {detour:?}: {main} reaches no {through}"
            );
        }
        // Worked again with nothing chosen, over what it left.
        let again = store::settled(&items, &cancelled, &settled, &[]);
        assert_eq!(
            store::detours(&items, &cancelled, &again),
            [],
            "{said}: still goes round"
        );
        if detours.is_empty() {
            assert_eq!(again, settled, "{said}: moved again with nothing written");
        }
        let third = store::settled(&items, &cancelled, &again, &[]);
        assert_eq!(third, again, "{said}: the second working is not steady");
    }
}

// `store::detours` names, for any main dependencies it is given, exactly those that reach another dependent of the
// item's project through items not cancelled, each through the lowest-numbered such dependent that reaches no other;
// a main dependency of an item that does not depend on the item, or of an item that no item depends on, is no detour.
// Fails where it names one the second working does not, or leaves one out, or names another `through`.
#[test]
fn the_detours_named_are_those_the_module_says_on_random_graphs() {
    for seed in 0..1000 {
        let graph = Graph::new(seed);
        let said = format!("seed {seed}: {graph:?}");
        let mut random = Random::new(seed + 1_000_000);
        let mut mains = BTreeMap::new();
        for of in 1..=graph.count {
            if random.below(4) > 0 {
                mains.insert(of, 1 + random.below(graph.count));
            }
        }
        let oracle = Oracle::new(&graph);
        let expected: Vec<store::Detour> = (mains.iter())
            .filter_map(|(of, main)| Some(detour(*of, *main, oracle.through(*of, *main)?)))
            .collect();
        let given: Mains = mains
            .iter()
            .map(|(of, main)| (ItemNumber(*of), ItemNumber(*main)))
            .collect();
        assert_eq!(
            store::detours(&graph.items(), &graph.cancelled(), &given),
            expected,
            "{said}"
        );
    }
}
