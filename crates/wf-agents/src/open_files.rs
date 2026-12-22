//! How many files the engine may hold open at once. Each agent's round under way holds several: the pipes to its
//! program and the file its output is kept in. The system starts the engine as a login item with a limit of 256, which
//! forty rounds that start together went past, so that no other program could be started until some had ended.

use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

/// The files the engine asks to hold open at once: the most macOS lets a process ask for by number (its `OPEN_MAX`).
const WANTED: u64 = 10_240;

/// Raises this process's limit of open files to [`WANTED`], or to the most the system lets it have where that is less,
/// and says why where it cannot. A limit already as high is left. The programs the engine starts are started with the
/// limit it has.
pub fn raise() -> Result<(), String> {
    let has = getrlimit(Resource::Nofile);
    let Some(to) = raised(&has) else {
        return Ok(());
    };
    let asked = Rlimit {
        current: Some(to),
        maximum: has.maximum,
    };
    setrlimit(Resource::Nofile, asked)
        .map_err(|e| format!("the engine's limit of open files cannot be raised to {to}: {e}"))
}

/// What the limit is raised to, or nothing where it is high enough or cannot be higher. No number is no limit.
fn raised(has: &Rlimit) -> Option<u64> {
    let current = has.current?;
    // default: with no most the system lets it have, it gets all it asks for.
    let to = has.maximum.map_or(WANTED, |most| most.min(WANTED));
    (to > current).then_some(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(current: Option<u64>, maximum: Option<u64>) -> Rlimit {
        Rlimit { current, maximum }
    }

    #[test]
    fn a_low_limit_is_raised_as_far_as_the_system_lets_it_and_a_high_one_is_left() {
        assert_eq!(raised(&limit(Some(256), None)), Some(WANTED));
        assert_eq!(raised(&limit(Some(256), Some(4_096))), Some(4_096));
        assert_eq!(raised(&limit(Some(4_096), Some(4_096))), None);
        assert_eq!(raised(&limit(Some(1_048_576), None)), None);
        assert_eq!(raised(&limit(None, None)), None);
    }

    // The system takes the number asked for. Only raises the limit, so that no other test of the process loses by it.
    #[test]
    fn after_the_raise_nothing_is_left_to_raise() {
        raise().expect("the system lets the limit be raised");
        assert_eq!(raised(&getrlimit(Resource::Nofile)), None);
    }
}
