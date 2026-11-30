//! The tests of random histories: catching the panic of a failing history, and the report of the histories that failed,
//! which says each place a property broke in one line and shows one history, the shortest, whole.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::thread;

use crate::difference::cut;

/// The most bytes a report holds.
const REPORT_LIMIT: usize = 4_000;

/// The most places where a property broke that a report says one by one.
const PLACES: usize = 8;

/// The most bytes of the line that says one place.
const PLACE_LIMIT: usize = 200;

/// The most bytes of the failure message that is said whole.
const MESSAGE_LIMIT: usize = 1_500;

/// The most bytes of one step of the history that is said whole.
const STEP_LIMIT: usize = 200;

/// How many seeds of a place are named.
const SEEDS_NAMED: usize = 5;

/// What the heading of the steps takes at most.
const HEADING: usize = 100;

type Hook = dyn Fn(&PanicHookInfo<'_>) + Send + Sync + 'static;

thread_local! {
    /// Whether this thread is inside [`Panics::catch`].
    static CATCHING: Cell<bool> = const { Cell::new(false) };
    /// Where the panic this thread last caught was.
    static PLACE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The one hold on the process's panic hook at a time.
static HOLD: Mutex<()> = Mutex::new(());

/// The panic hook that was there when the hold was taken, to which every panic outside [`Panics::catch`] goes, and
/// which is put back when the hold ends.
static ORIGINAL: RwLock<Option<Box<Hook>>> = RwLock::new(None);

/// What a caught panic said and where it was.
pub struct Panicked {
    /// The file and line of the panic, as the compiler gave them.
    pub place: String,
    /// What the panic said.
    pub message: String,
}

/// The panic hook of the process, held while a test catches the panics of its histories: a panic caught by
/// [`Panics::catch`] prints nothing, and any other panic goes to the hook that was there. Held by one test at a time,
/// and put back as it was when dropped.
pub struct Panics {
    _hold: MutexGuard<'static, ()>,
}

impl Panics {
    /// Takes the hold, waiting for the test that has it.
    pub fn hold() -> Self {
        // default: a lock poisoned by a test that panicked still guards what it guarded, which is all the hook needs.
        Self::install(HOLD.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Puts the hook in place of the one there, while `hold` is held.
    fn install(hold: MutexGuard<'static, ()>) -> Self {
        // default: a lock poisoned by a test that panicked still guards what it guarded, which is all the hook needs.
        *ORIGINAL.write().unwrap_or_else(PoisonError::into_inner) = Some(panic::take_hook());
        panic::set_hook(Box::new(|info| {
            if CATCHING.with(Cell::get) {
                // default: a panic that gives no location is told as an unknown place, which only labels the message.
                let place = info.location().map_or_else(
                    || "an unknown place".to_string(),
                    |at| format!("{}:{}", at.file(), at.line()),
                );
                PLACE.with(|cell| *cell.borrow_mut() = Some(place));
            // default: a lock poisoned by a test that panicked still guards what it guarded, which is all the hook
            // needs.
            } else if let Some(original) = ORIGINAL.read().unwrap_or_else(PoisonError::into_inner).as_ref() {
                original(info);
            }
        }));
        Self { _hold: hold }
    }

    /// Runs `f` and gives what it returns, or what it panicked with and where, on whichever thread it is called.
    pub fn catch<T>(&self, f: impl FnOnce() -> T) -> Result<T, Panicked> {
        PLACE.with(|cell| cell.borrow_mut().take());
        let outer = CATCHING.with(|catching| catching.replace(true));
        let caught = panic::catch_unwind(AssertUnwindSafe(f));
        CATCHING.with(|catching| catching.set(outer));
        caught.map_err(|payload| {
            let message = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|text| (*text).to_string()))
                // default: a panic that carried neither kind of text is told as such in the message.
                .unwrap_or_else(|| "a panic that carried no text".to_string());
            let place = PLACE
                .with(|cell| cell.borrow_mut().take())
                // default: a panic with no place recorded is told as an unknown place, which only labels the message.
                .unwrap_or_else(|| "an unknown place".to_string());
            Panicked { place, message }
        })
    }
}

impl Drop for Panics {
    fn drop(&mut self) {
        // Setting the hook is itself a panic on a thread that is panicking, so another thread puts it back.
        if thread::panicking() {
            thread::scope(|scope| {
                scope.spawn(put_the_hook_back);
            });
        } else {
            put_the_hook_back();
        }
    }
}

/// Gives the process the hook that was there before the hold.
fn put_the_hook_back() {
    // default: a lock poisoned by a test that panicked still guards what it guarded, which is all the hook needs.
    let original = ORIGINAL.write().unwrap_or_else(PoisonError::into_inner).take();
    drop(panic::take_hook());
    if let Some(original) = original {
        panic::set_hook(original);
    }
}

/// A number of histories, said in the singular if it is one.
fn histories(number: usize) -> String {
    if number == 1 {
        "1 history".to_string()
    } else {
        format!("{number} histories")
    }
}

/// One history that failed: its seed, what property it broke, what it said, and the steps it took.
struct Case {
    seed: u64,
    property: String,
    message: String,
    steps: Arc<[String]>,
}

/// The histories of a test that failed.
#[derive(Default)]
pub struct Cases {
    cases: Vec<Case>,
}

impl Cases {
    /// A history of `seed` broke `property`, saying `message`, after the steps `steps`. A history that broke several
    /// properties is added once for each, with the same steps.
    pub fn add(&mut self, seed: u64, property: &str, message: &str, steps: impl Into<Arc<[String]>>) {
        self.cases.push(Case {
            seed,
            property: property.to_string(),
            message: message.to_string(),
            steps: steps.into(),
        });
    }

    /// A history of `seed` panicked: the property it broke is the place of the panic.
    pub fn add_panic(&mut self, seed: u64, panicked: &Panicked, steps: impl Into<Arc<[String]>>) {
        self.add(seed, &panicked.place, &panicked.message, steps);
    }

    /// Whether no history failed.
    pub fn is_empty(&self) -> bool {
        self.cases.is_empty()
    }

    /// What to panic with if some of the `total` histories failed: one line for each place, as many as fit; the whole
    /// message of the shortest history that failed, once; and the last steps of that history that fit; in all at most
    /// 4,000 bytes.
    pub fn report(&self, total: u64) -> Option<String> {
        let shortest = self.cases.iter().min_by_key(|case| case.steps.len())?;
        let mut places: Vec<(&str, Vec<&Case>)> = Vec::new();
        for case in &self.cases {
            match places.iter().position(|place| place.0 == case.property.as_str()) {
                Some(at) => places[at].1.push(case),
                None => places.push((case.property.as_str(), vec![case])),
            }
        }
        let failed: BTreeSet<u64> = self.cases.iter().map(|case| case.seed).collect();
        let mut text = format!(
            "{} of {total} histories failed, at {} {}:\n",
            failed.len(),
            places.len(),
            if places.len() == 1 { "place" } else { "places" }
        );
        for (property, cases) in places.iter().take(PLACES) {
            let mut seeds: Vec<u64> = Vec::new();
            for case in cases {
                if !seeds.contains(&case.seed) {
                    seeds.push(case.seed);
                }
            }
            let then = if cases.iter().any(|case| std::ptr::eq(*case, shortest)) {
                format!("the shortest, seed {}, is shown below", shortest.seed)
            } else {
                // default: a case with no message has no first line to show.
                cases[0].message.lines().next().unwrap_or("").to_string()
            };
            let named = &seeds[..seeds.len().min(SEEDS_NAMED)];
            let line = format!("{property}: {}, seeds {named:?}; {then}", histories(seeds.len()));
            text.push_str(&cut(&line, PLACE_LIMIT));
            text.push('\n');
        }
        if places.len() > PLACES {
            text.push_str(&format!("{} more places left out\n", places.len() - PLACES));
        }
        text.push_str(&format!(
            "\nseed {}, at {}:\n{}\n",
            shortest.seed,
            shortest.property,
            cut(&shortest.message, MESSAGE_LIMIT)
        ));
        let room = REPORT_LIMIT.saturating_sub(text.len() + HEADING);
        let mut kept: Vec<String> = Vec::new();
        let mut used = 0;
        for step in shortest.steps.iter().rev() {
            let step = cut(step, STEP_LIMIT);
            if used + step.len() + 1 > room {
                break;
            }
            used += step.len() + 1;
            kept.push(step);
        }
        kept.reverse();
        if !kept.is_empty() {
            text.push_str(&format!(
                "\nthe steps of seed {}, the last {} of {}:\n{}",
                shortest.seed,
                kept.len(),
                shortest.steps.len(),
                kept.join("\n")
            ));
        }
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(count: usize) -> Vec<String> {
        (0..count).map(|i| format!("step {i} {}", "s".repeat(300))).collect()
    }

    /// 40 seeds that fail at three places, with logs of unequal lengths and failure messages of 3,000 bytes.
    fn forty() -> Cases {
        let mut cases = Cases::default();
        for seed in 0..40_u64 {
            let place = format!("tests/{}.rs:{}", ["a", "b", "c"][(seed % 3) as usize], 10 + seed % 3);
            let message = format!("FAILED-{seed} {}\n{}", "m".repeat(3_000), "second line");
            cases.add(seed, &place, &message, steps(300 + ((seed * 7) % 40) as usize));
        }
        cases
    }

    #[test]
    fn no_history_that_failed_is_no_report() {
        assert!(Cases::default().report(40).is_none());
        assert!(Cases::default().is_empty());
    }

    #[test]
    fn histories_that_failed_at_three_places_make_a_line_for_each_and_one_history_whole() {
        let cases = forty();
        let report = cases.report(48).expect("some failed");
        assert!(report.len() <= REPORT_LIMIT, "{} bytes", report.len());
        assert!(
            report.starts_with("40 of 48 histories failed, at 3 places:\n"),
            "{report}"
        );
        assert!(
            report.contains("tests/a.rs:10: 14 histories, seeds [0, 3, 6, 9, 12]; "),
            "{report}"
        );
        assert!(
            report.contains("tests/b.rs:11: 13 histories, seeds [1, 4, 7, 10, 13]; FAILED-1 "),
            "{report}"
        );
        // The shortest history has 300 steps: only seed 0 has `seed * 7 % 40` of 0.
        assert!(report.contains("; the shortest, seed 0, is shown below\n"), "{report}");
        assert!(report.matches("FAILED-0 ").count() == 1, "{report}");
        assert!(report.contains(" more bytes cut]\n"), "{report}");
        // The last steps are said and the first are not.
        assert!(report.contains("step 299 "), "{report}");
        assert!(!report.contains("step 0 "), "{report}");
        assert!(report.contains("the steps of seed 0, the last "), "{report}");
        assert!(report.contains(" of 300:\n"), "{report}");
    }

    #[test]
    fn many_places_are_counted_and_the_report_stays_within_its_bound() {
        let mut cases = Cases::default();
        for seed in 0..12_u64 {
            cases.add(seed, &format!("tests/x.rs:{seed}"), &"w".repeat(5_000), steps(1_000));
        }
        let report = cases.report(12).expect("all failed");
        assert!(report.len() <= REPORT_LIMIT, "{} bytes", report.len());
        assert!(report.contains("at 12 places:"), "{report}");
        assert!(report.contains("4 more places left out\n"), "{report}");
        assert!(report.contains("tests/x.rs:7: 1 history"), "{report}");
        assert!(!report.contains("tests/x.rs:8: "), "{report}");
    }

    #[test]
    fn a_history_that_broke_two_properties_is_one_failed_history() {
        let mut cases = Cases::default();
        let steps: Arc<[String]> = steps(3).into();
        cases.add(5, "one", "first", Arc::clone(&steps));
        cases.add(5, "two", "second", steps);
        let report = cases.report(10).expect("one failed");
        assert!(
            report.starts_with("1 of 10 histories failed, at 2 places:\n"),
            "{report}"
        );
        assert!(report.contains("two: 1 history, seeds [5]; second\n"), "{report}");
        assert!(
            report.contains("one: 1 history, seeds [5]; the shortest, seed 5, is shown below\n"),
            "{report}"
        );
    }

    #[test]
    fn a_panic_is_caught_with_what_it_said_and_where_it_was() {
        let panics = Panics::hold();
        let caught = panics.catch(|| panic!("broken at {}", 3)).expect_err("it panicked");
        assert!(caught.message == "broken at 3", "{}", caught.message);
        assert!(caught.place.contains("cases.rs:"), "{}", caught.place);
        let caught = panics.catch(|| panic!("plain")).expect_err("it panicked");
        assert!(caught.message == "plain", "{}", caught.message);
        let caught = panics.catch(|| panic::panic_any(5_u32)).expect_err("it panicked");
        assert!(caught.message == "a panic that carried no text", "{}", caught.message);
        assert!(panics.catch(|| 7).ok() == Some(7));
    }

    #[test]
    fn panics_caught_on_several_threads_each_say_their_own() {
        let panics = Panics::hold();
        let said: Vec<String> = thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|i| {
                    let panics = &panics;
                    scope.spawn(move || panics.catch(|| panic!("thread {i}")).expect_err("it panicked").message)
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().expect("the thread ends"))
                .collect()
        });
        assert!(said == ["thread 0", "thread 1", "thread 2", "thread 3"]);
    }

    /// The tests that replace the process's hook run one at a time, so that each finds the hook as the last left it.
    static HOOK_TESTS: Mutex<()> = Mutex::new(());

    /// Puts a hook that writes every panic it gets into the text given in place of the one there, and gives that one
    /// back. Called while [`HOLD`] is held.
    fn record_panics() -> (Arc<Mutex<String>>, Box<Hook>) {
        let original = panic::take_hook();
        let seen = Arc::new(Mutex::new(String::new()));
        let sink = Arc::clone(&seen);
        panic::set_hook(Box::new(move |info| {
            sink.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push_str(&format!("{info}\n"));
        }));
        (seen, original)
    }

    /// A panic of this thread while it is marked as inside `catch`: the hook of a hold would keep it from the hook
    /// that was there, and so shows whether a hold is in place.
    fn a_panic_marked_as_caught() {
        CATCHING.with(|catching| catching.set(true));
        let _ = panic::catch_unwind(|| panic!("marked as caught"));
        CATCHING.with(|catching| catching.set(false));
    }

    fn said(seen: &Mutex<String>) -> String {
        seen.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    #[test]
    fn a_panic_outside_catch_goes_to_the_hook_that_was_there_and_the_hook_is_put_back() {
        let _alone = HOOK_TESTS.lock().unwrap_or_else(PoisonError::into_inner);
        let hold = HOLD.lock().unwrap_or_else(PoisonError::into_inner);
        let (seen, original) = record_panics();
        let panics = Panics::install(hold);
        thread::scope(|scope| {
            scope
                .spawn(|| {
                    let _ = panic::catch_unwind(|| panic!("outside the catch"));
                })
                .join()
                .expect("the thread ends");
        });
        let caught = panics.catch(|| panic!("inside the catch")).expect_err("it panicked");
        assert!(caught.message == "inside the catch", "{}", caught.message);
        a_panic_marked_as_caught();
        drop(panics);
        let hold = HOLD.lock().unwrap_or_else(PoisonError::into_inner);
        a_panic_marked_as_caught();
        panic::set_hook(original);
        drop(hold);
        let seen = said(&seen);
        assert!(seen.contains("outside the catch"), "{seen}");
        assert!(!seen.contains("inside the catch"), "{seen}");
        // Held, the marked panic is kept from the hook; once dropped, it reaches it: exactly once of the two.
        assert!(seen.matches("marked as caught").count() == 1, "{seen}");
    }

    #[test]
    fn the_hook_is_put_back_when_a_hold_ends_by_a_panic() {
        let _alone = HOOK_TESTS.lock().unwrap_or_else(PoisonError::into_inner);
        let hold = HOLD.lock().unwrap_or_else(PoisonError::into_inner);
        let (seen, original) = record_panics();
        drop(hold);
        let ended = panic::catch_unwind(|| {
            let _panics = Panics::hold();
            panic!("while held");
        });
        assert!(ended.is_err());
        let hold = HOLD.lock().unwrap_or_else(PoisonError::into_inner);
        a_panic_marked_as_caught();
        panic::set_hook(original);
        drop(hold);
        let seen = said(&seen);
        assert!(seen.contains("while held"), "{seen}");
        assert!(seen.contains("marked as caught"), "{seen}");
    }

    #[test]
    fn a_panic_caught_goes_into_the_report_as_the_place_it_was_at() {
        let panics = Panics::hold();
        let caught = panics.catch(|| panic!("went wrong")).expect_err("it panicked");
        let mut cases = Cases::default();
        cases.add_panic(2, &caught, steps(2));
        let report = cases.report(3).expect("one failed");
        assert!(
            report.contains(&format!("{}: 1 history, seeds [2]; ", caught.place)),
            "{report}"
        );
        assert!(report.contains("went wrong"), "{report}");
    }
}
