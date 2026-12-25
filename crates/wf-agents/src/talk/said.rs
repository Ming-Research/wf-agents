//! The small words and figures that more than one command says alike: when and how long, money, counts, names
//! of items, and the bounds that cut a text.

use web::works::{Against, Continues, ItemChanged, Spent};

use super::item_number;

/// The longest title a line of `wait` carries; the rest is cut.
const TITLE: usize = 60;

/// What an item continues, in words: `the branch <name>` or `pull request <number>`.
pub(super) fn continues_words(continues: &Continues) -> String {
    match continues {
        Continues::Branch { name } => format!("the branch {name}"),
        Continues::Pull { number } => format!("pull request {number}"),
    }
}

/// What a change of an item did, as a clause.
pub(super) fn item_changed(what: &ItemChanged) -> String {
    match what {
        ItemChanged::Title { title } => format!("titled \"{title}\""),
        ItemChanged::Level { level } => format!("put at level {level}"),
        ItemChanged::DependsOn { item } => format!("came to depend on {}", item_number(*item)),
        ItemChanged::NoLongerDependsOn { item } => format!("no longer depends on {}", item_number(*item)),
        ItemChanged::Main { item } => format!("its dependency on {} made the main one", item_number(*item)),
        ItemChanged::Tagged { tag } => format!("tagged {tag}"),
        ItemChanged::Untagged { tag } => format!("no longer tagged {tag}"),
        ItemChanged::Continues {
            continues: Some(continues),
        } => {
            format!("came to continue {}", continues_words(continues))
        }
        ItemChanged::Continues { continues: None } => "no longer continues anything".to_string(),
        ItemChanged::Account { account: Some(pin) } => {
            format!("pinned to the account {} of the program {}", pin.account, pin.program)
        }
        ItemChanged::Account { account: None } => "no longer pinned to an account".to_string(),
        ItemChanged::HoldsBeforeMerge { holds: true } => {
            "comes to stop before the check that precedes the merge".to_string()
        }
        ItemChanged::HoldsBeforeMerge { holds: false } => {
            "no longer stops before the check that precedes the merge".to_string()
        }
        ItemChanged::QueueFirst { first: true } => "put first in the merge queue".to_string(),
        ItemChanged::QueueFirst { first: false } => "no longer first in the merge queue".to_string(),
        ItemChanged::RepairsMain { failure: Some(_) } => "linked to a failure on main".to_string(),
        ItemChanged::RepairsMain { failure: None } => "unlinked from the failure on main".to_string(),
        ItemChanged::Hold { reason: Some(reason) } => format!("put on hold: {reason}"),
        ItemChanged::Hold { reason: None } => "taken off hold".to_string(),
        ItemChanged::Order {
            item,
            before: Some(before),
            ..
        } => format!("moved {} before {}", item_number(*item), item_number(*before)),
        ItemChanged::Order { item, first: true, .. } => format!("moved {} first", item_number(*item)),
        ItemChanged::Order { item, .. } => format!("moved {} last", item_number(*item)),
    }
}

/// An item's level, in words.
pub(super) fn level(level: Option<&str>) -> String {
    match level {
        Some(level) => format!("level {level}"),
        None => "no level".to_string(),
    }
}

/// An item's project, in words: the name the installation's settings give it.
pub(super) fn project(project: Option<&str>) -> String {
    match project {
        Some(project) => format!("project {project}"),
        None => "no project".to_string(),
    }
}

/// An item as a line of a command that lists items names it: its number and its project, so that items of several
/// projects are told apart where they are listed together. Every such line begins with it.
pub(super) fn item_ref(number: u64, project: Option<&str>) -> String {
    format!("{} ({})", item_number(number), self::project(project))
}

/// How many characters of a section's first paragraph a short text keeps.
pub(super) const PARAGRAPH: usize = 240;

/// How many characters of each free text of a work `show` gives, unless it is asked for the whole.
pub(super) const SHOWN_TEXT: usize = 2_000;

/// A title, cut to what a line of `wait` or `observations` carries.
pub(super) fn cut_title(title: &str) -> String {
    if title.chars().count() > TITLE {
        format!("{}…", title.chars().take(TITLE - 1).collect::<String>())
    } else {
        title.to_string()
    }
}

/// The first line of a text, cut to a paragraph's length.
pub(super) fn first_line(text: &str) -> String {
    // default: an empty text has no first line, and the empty line is what it says.
    let line = text.trim().lines().next().unwrap_or_default();
    if line.chars().count() > PARAGRAPH {
        format!("{}…", line.chars().take(PARAGRAPH).collect::<String>())
    } else {
        line.to_string()
    }
}

/// How much of each free text a clause holds, the words of an agent, a person or the engine's own reasons that have no
/// bound of their own: where a line must stay short, only the first line of it, cut to a paragraph's length, with where
/// more is; where one work is shown, up to [`SHOWN_TEXT`] characters of it, with where the whole is; and the whole of it
/// only where it is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fit {
    /// Every text whole, as `wf-agents show <work> --whole` says it.
    Whole,
    /// Each text as [`excerpt`] gives it, for the work of this number.
    Excerpt(u64),
    /// Each text as [`within`] gives it, for the work of this number.
    Within(u64),
}

impl Fit {
    /// The text as this fit gives it.
    pub(super) fn text(self, text: &str) -> String {
        match self {
            Fit::Whole => text.trim().to_string(),
            Fit::Excerpt(work) => excerpt(text, work),
            Fit::Within(work) => {
                let (text, left) = within(text, work);
                format!("{text}{left}")
            }
        }
    }

    /// The text in quotes, as one line: whole as the characters of it say, and where some is left out, what says so
    /// after the quotes.
    pub(super) fn quoted(self, text: &str) -> String {
        match self {
            Fit::Whole => format!("{text:?}"),
            Fit::Excerpt(_) => format!("\"{}\"", self.text(text)),
            Fit::Within(work) => {
                let (text, left) = within(text, work);
                format!("{text:?}{left}")
            }
        }
    }
}

/// The first line of a text, cut to a paragraph's length; where anything of the text was left out, after it that it was
/// and where more is, which is `wf-agents show` of the work.
pub(super) fn excerpt(text: &str, work: u64) -> String {
    let line = first_line(text);
    if line == text.trim() {
        line
    } else {
        format!("{line} (cut; more in `wf-agents show {work}`)")
    }
}

/// The first [`SHOWN_TEXT`] characters of a text, and where some are left out, after them how many of how many were
/// given and the command that gives the whole.
fn within(text: &str, work: u64) -> (String, String) {
    let text = text.trim();
    let length = text.chars().count();
    if length <= SHOWN_TEXT {
        return (text.to_string(), String::new());
    }
    let left = format!(" (cut: {SHOWN_TEXT} of {length} characters; the whole: `wf-agents show {work} --whole`)");
    (text.chars().take(SHOWN_TEXT).collect(), left)
}

/// A duration in its two largest units, as the owner's page writes one: 2d 03h, 2h 05m, 3m 07s, 41s.
pub(super) fn duration(ms: u64) -> String {
    let s = ms / 1000;
    let (d, h, m, sec) = (s / 86_400, s % 86_400 / 3_600, s % 3_600 / 60, s % 60);
    if d > 0 {
        format!("{d}d {h:02}h")
    } else if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {sec:02}s")
    } else {
        format!("{sec}s")
    }
}

/// Items by their numbers, each as an item's number is written: #5, #5 and #7, #5, #6 and #7.
pub(super) fn numbers(items: &[u64]) -> String {
    let items: Vec<String> = items.iter().map(|item| item_number(*item)).collect();
    match items.as_slice() {
        [] => "none".to_string(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A time in milliseconds since the start of 1970, as the owner reads it: its day and minute in UTC.
pub(super) fn utc(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = engine_log::civil_date(days);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", rest / 3600, rest % 3600 / 60)
}

/// What of a call of a tool went past its line, a clause each: its time, as it took, or has waited for its result so
/// far, and the size of its result.
pub(super) fn call_past(done: bool, time: Option<Against>, size: Option<Against>) -> Vec<String> {
    let mut said = Vec::new();
    if let Some(time) = time.filter(|time| time.past) {
        let took = if done { "took" } else { "has waited for its result for" };
        said.push(time_past(took, &time));
    }
    if let Some(size) = size.filter(|size| size.past) {
        said.push(size_past(&size));
    }
    said
}

/// The size of a result past its line, as a clause.
fn size_past(size: &Against) -> String {
    format!(
        "returned {} bytes, past the line of {} bytes that {}",
        size.value,
        size.line.value,
        given_by(&size.line)
    )
}

/// A cost past its line, as a clause.
pub(super) fn cost_past(cost: &Against) -> String {
    format!(
        "cost {}, past the line of {} that {}",
        dollars(cost.value),
        dollars(cost.line.value),
        given_by(&cost.line)
    )
}

/// A time past its line, as a clause, after what it did: took, or has been under way for.
pub(super) fn time_past(took: &str, time: &Against) -> String {
    format!(
        "{took} {}, past the line of {} that {}",
        duration(time.value),
        duration(time.line.value),
        given_by(&time.line)
    )
}

/// What gave a line, as the end of a sentence.
pub(super) fn given_by(line: &web::works::Line) -> String {
    let of = match line.scope {
        web::works::Scope::Cell => "rounds of its cell",
        web::works::Scope::Flow => "agents' rounds of its flow",
        web::works::Scope::Tool => "calls of its tool",
        web::works::Scope::Line => "rounds of its line",
        web::works::Scope::Days => "past days of its own",
    };
    format!("{} {of} give", line.samples)
}

/// Millionths of a dollar, in dollars and cents.
pub(super) fn dollars(micros: u64) -> String {
    format!("${:.2}", micros as f64 / 1_000_000.0)
}

/// What rounds took, as a clause.
pub(super) fn spent(spent: &Spent) -> String {
    let rounds = if spent.rounds == 1 {
        "1 round".to_string()
    } else {
        format!("{} rounds", spent.rounds)
    };
    let dollars = spent.usd_micros / 1_000_000;
    let micros = spent.usd_micros % 1_000_000;
    let seconds = spent.working_ms / 1000;
    let tenths = spent.working_ms % 1000 / 100;
    // Where some of it is not known, what is said is a part of it, and said so.
    let unknown = match spent.unpriced {
        0 => String::new(),
        n => format!("; {n} of its rounds, pings and forks cost more than that, by how much is not known"),
    };
    format!("${dollars}.{micros:06} in {rounds}, under way for {seconds}.{tenths} s{unknown}")
}

/// Who did something, in words: the owner, a session by its name, the architect of a project by the project's name,
/// or, where it was kept before who did it was kept, that it is not known, which is never said as the owner.
pub(super) fn who(by: Option<&service::Actor>) -> String {
    match by {
        Some(service::Actor::Line { line, work, run, .. }) => {
            format!("the {line} line of {}, run {}", store::WorkNumber(*work), run.0)
        }
        Some(service::Actor::Owner) => "the owner".to_string(),
        Some(service::Actor::Session(name)) => session_name(name),
        Some(service::Actor::Architect { project, .. }) => architect_name(project),
        None => "someone who was not kept".to_string(),
    }
}

pub(super) fn session_name(name: &str) -> String {
    format!("the session {name}")
}

pub(super) fn architect_name(project: &str) -> String {
    format!("the architect of {project}")
}

#[cfg(test)]
mod tests {
    use super::*;

    // What rounds took is said with the part of it that is not known, never as if what is known were all of it.
    #[test]
    fn a_spend_some_of_whose_cost_is_not_known_says_so() {
        let known = Spent {
            usd_micros: 1_500_000,
            working_ms: 3_200,
            rounds: 2,
            ..Spent::default()
        };
        assert_eq!(spent(&known), "$1.500000 in 2 rounds, under way for 3.2 s");
        let part = Spent { unpriced: 1, ..known };
        assert_eq!(
            spent(&part),
            "$1.500000 in 2 rounds, under way for 3.2 s; 1 of its rounds, pings and forks cost more than that, by how \
             much is not known"
        );
    }
}
