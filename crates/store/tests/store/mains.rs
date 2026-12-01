//! The main dependency of each item, which the store keeps itself in every write (module `mains` of the store).
//!
//! Random sequences of writes, each through the store: an item added depending on some of those there, a dependency
//! added, taken away or made the main one, an item cancelled or reopened; and the store opened anew now and then. After
//! every write the store gives exactly one main dependency of each item some item depends on, of an item that depends
//! on it, of a cancelled item only where every item that depends on it is cancelled or goes round, and none of any other
//! item; and it is the one the rules give, followed here a write at a time as they are said: the first dependency on an
//! item is its main one; one made the main one takes the place of the one before, and stays, though it goes round; where
//! the main one is taken away, or its item is cancelled, the one of those left that goes round no other, then of an item
//! not cancelled, then of the item's own project, then made first, then of the lowest number takes its place, and the
//! main one stays where every item that depends on the item is cancelled; and a dependency added, or an item reopened,
//! takes the place of a main one whose item is cancelled by the same choice. A dependency goes round where its item
//! reaches the item depended on through another that depends on it and is of the same project. Each case the property
//! is there to reach is counted, and the test fails where one was not reached.
//!
//! A file as the store made it before it kept main dependencies, is opened with the main
//! dependency of each item marked by the same choice.

use store::{First, ItemChange, ItemNumber, Mains};

use super::opening::{SCHEMA_1, all_migrations, done, done_before, migrate_before};
use super::*;

/// How many sequences are run.
const SEEDS: u64 = 30;

/// How many writes each sequence makes.
const STEPS: usize = 80;

/// The projects the items are of.
const PROJECTS: [&str; 2] = ["one", "two"];

/// A small deterministic generator (xorshift), so that a seed gives the same sequence every time.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(0x2545_F491_4F6C_DD1D)
                | 1,
        )
    }

    fn below(&mut self, n: usize) -> usize {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x % n as u64) as usize
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> Option<T> {
        (!of.is_empty()).then(|| of[self.below(of.len())])
    }
}

/// A write of a sequence, as its failure prints it.
#[derive(Clone, Debug)]
enum Write {
    Add { project: &'static str, on: Vec<u64> },
    DependsOn { item: u64, on: u64 },
    NoLongerDependsOn { item: u64, on: u64 },
    Main { item: u64, on: u64 },
    Cancel(u64),
    Reopen(u64),
}

/// How many times each case the property is there to reach was reached.
#[derive(Debug, Default)]
struct Reached {
    /// An item came to have its first dependency, which became its main one.
    first: usize,
    /// A dependency was made the main one in place of another.
    chosen: usize,
    /// The main one was taken away, and another took its place.
    taken_away: usize,
    /// The last dependency on an item was taken away, which leaves it no main one.
    none_left: usize,
    /// The main one's item was cancelled, and the dependency of an item not cancelled took its place.
    cancelled_moved: usize,
    /// The main one's item was cancelled, and it stayed, every item that depends on the item being cancelled.
    cancelled_stayed: usize,
    /// A dependency was added on an item whose main one's item is cancelled, and took its place.
    over_a_cancelled_one: usize,
    /// An item was reopened, and its dependency took the place of a main one whose item is cancelled.
    reopened: usize,
    /// One of an item of the item's own project was chosen over one made before it of an item of another project.
    own_project_first: usize,
    /// A dependency was chosen over one that would have been before it but goes round.
    round_passed_over: usize,
    /// A dependency that goes round was made the main one, and stayed.
    round_stayed: usize,
}

/// The items as the rules are followed here, apart from the store.
#[derive(Default)]
struct Model {
    project: BTreeMap<u64, &'static str>,
    cancelled: BTreeSet<u64>,
    /// When each dependency was made, by the item that depends and the item depended on.
    made: BTreeMap<(u64, u64), u64>,
    /// Of each item some item depends on, the item whose dependency on it is the main one.
    main: BTreeMap<u64, u64>,
}

impl Model {
    /// The items that depend on `on`, each with when its dependency was made.
    fn dependents(&self, on: u64) -> Vec<(u64, u64)> {
        (self.made.iter())
            .filter(|((_, of), _)| *of == on)
            .map(|((item, _), made)| (*item, *made))
            .collect()
    }

    /// What `item` reaches: the items it depends on, and those they depend on, and so on.
    fn reaches(&self, item: u64) -> BTreeSet<u64> {
        let mut seen = BTreeSet::new();
        let mut left = vec![item];
        while let Some(next) = left.pop() {
            for (_, on) in self.made.keys().filter(|(d, _)| *d == next) {
                if seen.insert(*on) {
                    left.push(*on);
                }
            }
        }
        seen
    }

    /// Whether the dependency of `item` on `on` goes round: `item` is of the project of `on` and reaches `on` through
    /// another item of that project that depends on `on`.
    fn goes_round(&self, on: u64, item: u64) -> bool {
        let own = |other: u64| self.project[&other] == self.project[&on];
        let reached = self.reaches(item);
        own(item)
            && (self.dependents(on).iter()).any(|(other, _)| *other != item && own(*other) && reached.contains(other))
    }

    /// Of the items that depend on `on`, the one whose dependency the rules choose as the main one.
    fn chosen(&self, on: u64, reached: &mut Reached) -> Option<u64> {
        let key = |&(item, made): &(u64, u64)| {
            let other = self.project[&item] != self.project[&on];
            (self.cancelled.contains(&item), other, made, item)
        };
        let all = self.dependents(on);
        let by: Vec<(u64, u64)> = (all.iter().copied())
            .filter(|(item, _)| !self.goes_round(on, *item))
            .collect();
        let best = key(by.iter().min_by_key(|dependency| key(dependency))?);
        if (by.iter().map(key)).any(|k| k.0 == best.0 && k.1 && k.2 < best.2) {
            reached.own_project_first += 1;
        }
        if all.iter().map(key).min().is_some_and(|k| k.3 != best.3) {
            reached.round_passed_over += 1;
        }
        Some(best.3)
    }

    /// The item depends on `on` from now on, made at `at`.
    fn link(&mut self, item: u64, on: u64, at: u64) {
        self.made.insert((item, on), at);
    }

    /// `on` came to be depended on by one more item: the first dependency on it is its main one, and a main one whose
    /// item is cancelled gives its place.
    fn linked(&mut self, on: u64, reached: &mut Reached) {
        match self.main.get(&on).copied() {
            None => {
                let main = self.chosen(on, reached).expect("an item depends on it");
                self.main.insert(on, main);
                reached.first += 1;
            }
            Some(main) if self.cancelled.contains(&main) => {
                let chosen = self.chosen(on, reached).expect("an item depends on it");
                self.main.insert(on, chosen);
                reached.over_a_cancelled_one += 1;
            }
            Some(_) => {}
        }
    }

    /// What the store leaves whatever was written: each item that is depended on has a main one, which stays while its
    /// item is not cancelled or every item that depends on it is, and is chosen again otherwise; an item that is
    /// depended on no more has none.
    fn restored(&mut self) {
        let depended: BTreeSet<u64> = self.made.keys().map(|(_, on)| *on).collect();
        self.main.retain(|on, _| depended.contains(on));
        for on in depended {
            let dependents = self.dependents(on);
            let every_one_cancelled = dependents.iter().all(|(item, _)| self.cancelled.contains(item));
            let stays = self.main.get(&on).is_some_and(|main| {
                dependents.iter().any(|(item, _)| item == main)
                    && (every_one_cancelled || !self.cancelled.contains(main))
            });
            if !stays {
                let chosen = self.chosen(on, &mut Reached::default()).expect("an item depends on it");
                self.main.insert(on, chosen);
            }
        }
    }

    fn write(&mut self, write: &Write, number: u64, at: u64, reached: &mut Reached) {
        match write {
            Write::Add { project, on } => {
                self.project.insert(number, *project);
                for on in on {
                    self.link(number, *on, at);
                }
                for on in on {
                    self.linked(*on, reached);
                }
            }
            Write::DependsOn { item, on } => {
                self.link(*item, *on, at);
                self.linked(*on, reached);
            }
            Write::NoLongerDependsOn { item, on } => {
                self.made.remove(&(*item, *on));
                if self.main.get(on) == Some(item) {
                    match self.chosen(*on, reached) {
                        Some(main) => {
                            self.main.insert(*on, main);
                            reached.taken_away += 1;
                        }
                        None => {
                            self.main.remove(on);
                            reached.none_left += 1;
                        }
                    }
                }
            }
            Write::Main { item, on } => {
                if self.main.insert(*on, *item) != Some(*item) {
                    reached.chosen += 1;
                    if self.goes_round(*on, *item) {
                        reached.round_stayed += 1;
                    }
                }
            }
            Write::Cancel(item) => {
                self.cancelled.insert(*item);
                let mained: Vec<u64> = (self.main.iter())
                    .filter(|(_, m)| *m == item)
                    .map(|(on, _)| *on)
                    .collect();
                for on in mained {
                    let open = self.dependents(on).iter().any(|(d, _)| !self.cancelled.contains(d));
                    if open {
                        let main = self.chosen(on, reached).expect("an item depends on it");
                        if main != *item {
                            reached.cancelled_moved += 1;
                        }
                        self.main.insert(on, main);
                    } else {
                        reached.cancelled_stayed += 1;
                    }
                }
            }
            Write::Reopen(item) => {
                self.cancelled.remove(item);
                let on: Vec<u64> = (self.made.keys())
                    .filter(|(d, _)| d == item)
                    .map(|(_, on)| *on)
                    .collect();
                for on in on {
                    if self.cancelled.contains(&self.main[&on]) {
                        let main = self.chosen(on, reached).expect("an item depends on it");
                        self.main.insert(on, main);
                        reached.reopened += 1;
                    }
                }
            }
        }
    }

    /// A write the driver would let through, as the store is given it: none of an item that is cancelled.
    fn some_write(&self, rng: &mut Rng, items: u64) -> Option<Write> {
        let all: Vec<u64> = (1..=items).collect();
        let open: Vec<u64> = all.iter().copied().filter(|i| !self.cancelled.contains(i)).collect();
        let edges: Vec<(u64, u64)> = (self.made.keys())
            .copied()
            .filter(|(d, _)| !self.cancelled.contains(d))
            .collect();
        match rng.below(10) {
            0 | 1 => {
                let on: BTreeSet<u64> = (0..rng.below(3)).filter_map(|_| rng.pick(&all)).collect();
                let project = PROJECTS[rng.below(PROJECTS.len())];
                Some(Write::Add {
                    project,
                    on: on.into_iter().collect(),
                })
            }
            2 | 3 => {
                let item = rng.pick(&open)?;
                let on = rng.pick(&all[..item as usize - 1])?;
                (!self.made.contains_key(&(item, on))).then_some(Write::DependsOn { item, on })
            }
            4 => rng.pick(&edges).map(|(item, on)| Write::NoLongerDependsOn { item, on }),
            5 | 6 => rng.pick(&edges).map(|(item, on)| Write::Main { item, on }),
            7 | 8 => rng.pick(&open).map(Write::Cancel),
            _ => {
                let cancelled: Vec<u64> = self.cancelled.iter().copied().collect();
                rng.pick(&cancelled).map(Write::Reopen)
            }
        }
    }

    fn mains(&self) -> Mains {
        (self.main.iter())
            .map(|(on, main)| (ItemNumber(*on), ItemNumber(*main)))
            .collect()
    }
}

/// The main dependencies the store gives, checked against the items it gives: one of each item some item depends on,
/// of an item that depends on it, of a cancelled item only where every other item that depends on it is cancelled or
/// goes round (`goes_round`, as the model says it), and none of any other.
fn checked(store: &Store, cancelled: &BTreeSet<u64>, goes_round: &dyn Fn(u64, u64) -> bool, said: &str) -> Mains {
    let mains = store
        .mains()
        .unwrap_or_else(|fault| panic!("{said}: the store refuses its mains: {fault:?}"));
    let mut by: BTreeMap<ItemNumber, Vec<ItemNumber>> = BTreeMap::new();
    for item in store.items().expect("the items are read") {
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
        assert!(
            !is_cancelled(main) || (dependents.iter()).all(|other| is_cancelled(other) || goes_round(on.0, other.0)),
            "{said}: the main dependency of {on} is that of {main}, which is cancelled, while another is not"
        );
    }
    mains
}

fn one_sequence(seed: u64, reached: &mut Reached) {
    let mut rng = Rng::new(seed);
    let db = Db::new();
    let mut store = db.open();
    let mut model = Model::default();
    // The work of each item, by its number, as the engine's loop grows it, with its number in the store.
    let mut works: BTreeMap<u64, (WorkNumber, Driver)> = BTreeMap::new();
    let mut written: Vec<Write> = Vec::new();
    let mut at = START;
    for step in 0..STEPS {
        let items = works.len() as u64;
        let write = match items {
            0 => Some(Write::Add {
                project: PROJECTS[0],
                on: Vec::new(),
            }),
            _ => model.some_write(&mut rng, items),
        };
        let Some(write) = write else {
            continue;
        };
        at += 1000;
        written.push(write.clone());
        let said = format!("seed {seed}, step {step}, after {written:?}");
        let one = |item: u64, change: ItemChange| [(ItemNumber(item), change)];
        let kept = match &write {
            Write::Add { project, on } => {
                let new = First {
                    title: format!("item {}", items + 1),
                    level: Some("2".to_string()),
                    project: Some(project.to_string()),
                    depends_on: on.iter().copied().map(ItemNumber).collect(),
                    tags: Vec::new(),
                    continues: None,
                };
                store
                    .add(&new, "judged", Time(at), &Work::default(), &[], None)
                    .map(|(item, work)| {
                        assert_eq!(item, ItemNumber(items + 1), "{said}");
                        works.insert(item.0, (work, Driver::new()));
                    })
            }
            Write::DependsOn { item, on } => {
                let made = one(*item, ItemChange::DependsOn(ItemNumber(*on)));
                store.change(Time(at), Some("it uses that one"), &made, &[])
            }
            Write::NoLongerDependsOn { item, on } => {
                let made = one(*item, ItemChange::NoLongerDependsOn(ItemNumber(*on)));
                store.change(Time(at), Some("it no longer uses that one"), &made, &[])
            }
            Write::Main { item, on } => {
                let made = one(*item, ItemChange::Main(ItemNumber(*on)));
                store.change(Time(at), Some("it stands under this one"), &made, &[])
            }
            Write::Cancel(item) | Write::Reopen(item) => {
                let (work, d) = works.get_mut(item).expect("the item has a work");
                d.on(match write {
                    Write::Cancel(_) => Event::Cancelled {
                        why: Some("no longer wanted".into()),
                    },
                    _ => Event::Reopened {
                        why: "wanted again".into(),
                    },
                });
                store.change(Time(at), Some("as the owner said"), &[], &[(*work, &d.work)])
            }
        };
        kept.unwrap_or_else(|fault| panic!("{said}: the store refuses the write: {fault:?}"));
        model.write(&write, items + 1, at, reached);
        model.restored();
        // Now and then the store is opened anew on the file, and gives what it kept.
        if rng.below(8) == 0 {
            store = db.open();
        }
        let mains = checked(&store, &model.cancelled, &|on, item| model.goes_round(on, item), &said);
        assert_eq!(
            mains,
            model.mains(),
            "{said}: the main dependencies are not those the rules give"
        );
    }
}

#[test]
fn every_item_some_item_depends_on_has_exactly_one_main_dependency_as_the_rules_give_whatever_is_written() {
    let mut reached = Reached::default();
    for seed in 0..SEEDS {
        one_sequence(seed, &mut reached);
    }
    let Reached {
        first,
        chosen,
        taken_away,
        none_left,
        cancelled_moved,
        cancelled_stayed,
        over_a_cancelled_one,
        reopened,
        own_project_first,
        round_passed_over,
        round_stayed,
    } = reached;
    let counts = [
        first,
        chosen,
        taken_away,
        none_left,
        cancelled_moved,
        cancelled_stayed,
        over_a_cancelled_one,
        reopened,
        own_project_first,
        round_passed_over,
        round_stayed,
    ];
    assert!(counts.iter().all(|n| *n > 0), "a case was never reached: {reached:?}");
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
// cancelled one too. Opened, a file of then marks each item's main dependency by the store's own choice: of an item not
// cancelled before a cancelled one, of the item's own project before another, made first, of the lowest number.
#[test]
fn a_file_before_main_dependencies_were_kept_is_opened_with_the_main_dependency_of_each_item_marked() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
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
    }
    let store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    let cancelled = BTreeSet::from([2, 8, 9]);
    // No item of the file goes round, as no item of it depends on another through a third.
    let mains = checked(&store, &cancelled, &|_, _| false, "as the file was opened");
    let expected: Mains = [(1, 3), (4, 6), (7, 8), (10, 11), (13, 15)]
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
        .add(&first("first", "2", &[]), "judged", Time(10), &nothing, &[], None)
        .unwrap();
    store
        .add(
            &first("second", "2", &[ItemNumber(1)]),
            "judged",
            Time(20),
            &nothing,
            &[],
            None,
        )
        .unwrap();
    let before = (store.items().unwrap(), store.mains().unwrap());
    assert_eq!(
        store.change(
            Time(30),
            Some("x"),
            &[(ItemNumber(2), ItemChange::Main(ItemNumber(9)))],
            &[]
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
// is to stand under 3, though the dependency of 2 on it was made first.
#[test]
fn an_item_is_never_chosen_the_main_dependency_by_an_item_that_reaches_it_through_another() {
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1, 3]),
        item_of(3, "one", 30, &[1]),
    ];
    let none = BTreeSet::new();
    assert_eq!(
        store::settled(&items, &none, &mains_of(&[])),
        mains_of(&[(1, 3), (3, 2)])
    );
    // With 3 cancelled, the one that goes round is still not chosen: 3 is, though it is cancelled and 2 is not.
    let cancelled = BTreeSet::from([ItemNumber(3)]);
    assert_eq!(
        store::settled(&items, &cancelled, &mains_of(&[(1, 3), (3, 2)])),
        mains_of(&[(1, 3), (3, 2)])
    );
    assert_eq!(
        store::settled(&items, &cancelled, &mains_of(&[])),
        mains_of(&[(1, 3), (3, 2)]),
        "the one that does not go round is chosen though it is cancelled"
    );
    // One that was made the main one stays, though it goes round: the store keeps what it is given, and the driver
    // refuses what would give it.
    let kept = mains_of(&[(1, 2), (3, 2)]);
    assert_eq!(store::settled(&items, &none, &kept), kept);
    assert_eq!(store::detours(&items, &kept), [detour(1, 2, 3)]);
    assert_eq!(store::detours(&items, &mains_of(&[(1, 3), (3, 2)])), []);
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
    assert_eq!(store::detours(&items, &mains_of(&[(1, 5)])), [detour(1, 5, 4)]);
    assert_eq!(store::detours(&items, &mains_of(&[(1, 2)])), [detour(1, 2, 4)]);
    assert_eq!(store::detours(&items, &mains_of(&[(1, 4)])), []);
    // Nothing is chosen that goes round: of 2, 3, 4 and 5 only 4 goes round no other.
    let chosen = store::settled(&items, &BTreeSet::new(), &mains_of(&[]));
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
    assert_eq!(store::detours(&items, &mains_of(&[(1, 2)])), []);
    assert_eq!(
        store::settled(&items, &none, &mains_of(&[]))[&ItemNumber(1)],
        ItemNumber(2)
    );
    // A dependent of another project is no detour, though it reaches an item of the project that depends on 1.
    let items = [
        item_of(1, "one", 10, &[]),
        item_of(2, "one", 20, &[1]),
        item_of(3, "two", 30, &[1, 2]),
    ];
    assert_eq!(store::detours(&items, &mains_of(&[(1, 3)])), []);
    // An item only an item of another project depends on stands where that one is.
    let items = [item_of(1, "one", 10, &[]), item_of(2, "two", 20, &[1])];
    assert_eq!(
        store::settled(&items, &none, &mains_of(&[]))[&ItemNumber(1)],
        ItemNumber(2)
    );
}

// The store keeps the main dependency it is given, though it goes round, and moves it only where its dependency is
// taken away or its item is cancelled; unrelated writes leave it, and the store opens with it.
#[test]
fn a_stored_main_dependency_that_goes_round_is_kept_until_it_is_taken_away() {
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
                &[],
                None,
            )
            .expect("the item is added");
    }
    let change = |store: &mut Store, at: u64, item: u64, change: ItemChange| {
        store
            .change(Time(at), Some("why"), &[(ItemNumber(item), change)], &[])
            .expect("the change is kept");
    };
    // 2 comes to depend on 3, which depends on 1: 2, the main dependency of 1, goes round 3.
    change(&mut store, 100, 2, ItemChange::DependsOn(ItemNumber(3)));
    assert_eq!(store.mains().unwrap(), mains_of(&[(1, 2), (3, 2)]));
    let detours = store::detours(&store.items().unwrap(), &store.mains().unwrap());
    assert_eq!(detours, [detour(1, 2, 3)]);
    change(&mut store, 110, 3, ItemChange::Title("again".into()));
    drop(store);
    let mut store = db.open();
    assert_eq!(store.mains().unwrap(), mains_of(&[(1, 2), (3, 2)]));
    // Taken away from 2, it goes to 3, which goes round no other.
    change(&mut store, 120, 2, ItemChange::NoLongerDependsOn(ItemNumber(1)));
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
            store::detours(&items, &mains_of(&[(1, 2)])),
            [detour(1, 2, 3)],
            "through an item of project {through}"
        );
        assert_eq!(store::detours(&items, &mains_of(&[(1, 3)])), []);
        assert_eq!(
            store::settled(&items, &BTreeSet::new(), &mains_of(&[]))[&ItemNumber(1)],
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
    assert_eq!(store::detours(&items, &mains_of(&[(1, 4)])), [detour(1, 4, 2)]);
    assert_eq!(store::detours(&items, &mains_of(&[(1, 2)])), []);
    assert_eq!(store::detours(&items, &mains_of(&[(1, 3)])), []);
    assert_eq!(
        store::settled(&items, &BTreeSet::new(), &mains_of(&[]))[&ItemNumber(1)],
        ItemNumber(2)
    );
}
