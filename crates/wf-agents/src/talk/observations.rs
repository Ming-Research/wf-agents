//! The commands on observations: `observations`, `observe`, `observation-change` and `tags`.

use std::net::SocketAddr;

use hyper::Method;
use web::observations::{
    NewObservation, ObservationAdded, ObservationChangeAsked, ObservationChanges, ObservationsChanged,
    ObservationsPage, TagsPage,
};
use web::plan::Tags;

use super::said::{cut_title, utc};
use super::{encoded, item_number, send, work_number};

/// The tags items and observations carry.
pub(super) async fn ask_tags(address: SocketAddr) -> Result<String, String> {
    let tags: Tags = send(address, Method::GET, "/api/v1/plan/tags", None::<&()>).await?;
    let observed: TagsPage = send(address, Method::GET, "/api/v1/observations/tags", None::<&()>).await?;
    Ok(tags_said(&tags, &observed))
}

/// The observations that are shown.
pub(super) async fn ask_observations(
    address: SocketAddr,
    from: Option<u64>,
    limit: usize,
    showing: Showing,
) -> Result<String, String> {
    let path = observations_path(&showing, from, limit);
    let page: ObservationsPage = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(observations_said(&page, &showing, from))
}

/// Adds an observation.
pub(super) async fn ask_add_observation(address: SocketAddr, observation: NewObservation) -> Result<String, String> {
    let added: ObservationAdded = send(address, Method::POST, "/api/v1/observations", Some(&observation)).await?;
    Ok(format!("Added observation O{}.", added.number))
}

/// Changes observations together, for this reason.
pub(super) async fn ask_change_observations(
    address: SocketAddr,
    why: String,
    changes: Vec<ObservationChangeAsked>,
) -> Result<String, String> {
    let asked = ObservationChanges {
        why,
        changes: changes.clone(),
    };
    let done: ObservationsChanged = send(address, Method::POST, "/api/v1/observations/changes", Some(&asked)).await?;
    Ok(observations_changed(&changes, &done.changed))
}

/// Which observations a list gives: those carrying the tag alone, where one is given; those of the project alone,
/// where one is given; and those an item took in that is not cancelled, only where `all`.
#[derive(Clone, Debug, Default)]
pub struct Showing {
    pub tag: Option<String>,
    pub project: Option<String>,
    pub all: bool,
}

/// The observation an architect adds: its text, from the words given or from a file, its title, its tags, the project
/// it is of and the project that reported it.
pub fn new_observation(
    project: String,
    reported_by: String,
    title: Option<String>,
    tags: Vec<String>,
    text: Option<String>,
    file: Option<&std::path::Path>,
) -> Result<NewObservation, String> {
    let text = match (text, file) {
        (Some(text), None) => text,
        (None, Some(path)) => std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?,
        _ => return Err("An observation is given its text by --text or by --file, one of them.".to_string()),
    };
    Ok(NewObservation {
        text,
        title,
        tags,
        project,
        reported_by,
    })
}

/// The number `wf-agents observations --from` is given, written as an observation is named.
pub fn observation_from(given: &str) -> Result<u64, String> {
    service::observation_number(given).ok_or_else(|| format!("{given:?} is no observation's number"))
}

/// The changes `wf-agents change-observations` is given, each `OBSERVATION:KIND` or `OBSERVATION:KIND=VALUE`, in the
/// order given.
pub fn observation_changes(given: &[String]) -> Result<Vec<ObservationChangeAsked>, String> {
    let usage = |given: &str, why: &str| {
        format!(
            "{given:?} is no change: {why}. A change is OBSERVATION:KIND or OBSERVATION:KIND=VALUE, the observation \
             its number with or without the O, the kind one of title=TEXT, tag=TAG, untag=TAG, taken-in-by=ITEM and \
             delete"
        )
    };
    let mut changes = Vec::new();
    for change in given {
        let Some((observation, rest)) = change.split_once(':') else {
            return Err(usage(change, "it names no observation before a colon"));
        };
        let observation = service::observation_number(observation.trim())
            .ok_or_else(|| usage(change, "what is before the colon is no observation's number"))?;
        let (kind, value) = match rest.split_once('=') {
            Some((kind, value)) => (kind, Some(value.to_string())),
            None => (rest, None),
        };
        let text = |value: Option<String>| value.ok_or_else(|| usage(change, "it needs a value after ="));
        changes.push(match kind {
            "title" => ObservationChangeAsked::Title {
                observation,
                title: text(value)?,
            },
            "tag" => ObservationChangeAsked::Tag {
                observation,
                tag: text(value)?,
            },
            "untag" => ObservationChangeAsked::Untag {
                observation,
                tag: text(value)?,
            },
            "taken-in-by" => {
                let item = (value
                    .as_deref()
                    .map(|v| v.trim().trim_start_matches('#').parse::<u64>()))
                // default: a text that is no number is refused below as a missing one is: `usage` says what the change
                // needs after the `=`.
                .and_then(Result::ok)
                .ok_or_else(|| usage(change, "it needs an item's number after ="))?;
                ObservationChangeAsked::TakenIn { observation, item }
            }
            "delete" => {
                if value.is_some() {
                    return Err(usage(change, "it takes no value"));
                }
                ObservationChangeAsked::Delete { observation }
            }
            _ => return Err(usage(change, "its kind is none of these")),
        });
    }
    Ok(changes)
}

/// What came of each change of observations, a line each, in the order asked.
fn observations_changed(changes: &[ObservationChangeAsked], done: &[bool]) -> String {
    let lines: Vec<String> = (changes.iter().zip(done))
        .map(|(change, done)| match (change, *done) {
            (ObservationChangeAsked::Title { observation, title }, true) => {
                format!("O{observation} is titled \"{title}\".")
            }
            (ObservationChangeAsked::Title { observation, title }, false) => {
                format!("O{observation} was titled \"{title}\" already.")
            }
            (ObservationChangeAsked::Tag { observation, tag }, true) => format!("O{observation} is tagged {tag}."),
            (ObservationChangeAsked::Tag { observation, tag }, false) => {
                format!("O{observation} was tagged {tag} already.")
            }
            (ObservationChangeAsked::Untag { observation, tag }, true) => {
                format!("O{observation} is no longer tagged {tag}.")
            }
            (ObservationChangeAsked::Untag { observation, tag }, false) => {
                format!("O{observation} was not tagged {tag}.")
            }
            (ObservationChangeAsked::TakenIn { observation, item }, true) => {
                format!("O{observation} is taken in by {}.", item_number(*item))
            }
            (ObservationChangeAsked::TakenIn { observation, item }, false) => {
                format!("O{observation} was taken in by {} already.", item_number(*item))
            }
            (ObservationChangeAsked::Delete { observation }, _) => {
                format!("O{observation} is deleted: its text and why stay in the records.")
            }
        })
        .collect();
    lines.join("\n")
}

/// The tags items carry, a line each.
fn tags_said(tags: &Tags, observed: &TagsPage) -> String {
    let mut names: Vec<&str> = (tags.tags.iter().map(|t| t.tag.as_str()))
        .chain(observed.tags.iter().map(|t| t.tag.as_str()))
        .collect();
    names.sort_unstable();
    names.dedup();
    if names.is_empty() {
        return "No item or observation carries a tag.".to_string();
    }
    let lines: Vec<String> = (names.into_iter())
        .map(|name| {
            let mut parts = Vec::new();
            if let Some(tag) = tags.tags.iter().find(|t| t.tag == name) {
                parts.push(format!("{} open of {}", tag.open, tag.items));
            }
            if let Some(tag) = observed.tags.iter().find(|t| t.tag == name) {
                parts.push(format!(
                    "{} not handled of {} observations",
                    tag.unhandled, tag.carrying
                ));
            }
            format!("{name}: {}", parts.join("; "))
        })
        .collect();
    lines.join("\n")
}

/// The path that asks for the observations to show: what is left out and where to begin and how many are asked of the
/// engine, which reads the text of those it gives alone.
fn observations_path(showing: &Showing, from: Option<u64>, limit: usize) -> String {
    let mut asked = vec![format!("limit={limit}")];
    if !showing.all {
        asked.push("unhandled=true".to_string());
    }
    if let Some(tag) = &showing.tag {
        asked.push(format!("tag={}", encoded(tag)));
    }
    if let Some(project) = &showing.project {
        asked.push(format!("project={}", encoded(project)));
    }
    if let Some(from) = from {
        asked.push(format!("from={from}"));
    }
    format!("/api/v1/observations?{}", asked.join("&"))
}

/// The observations given, the newest first, each as a line saying when it was kept and where it came from, a line of
/// what it is of, its title, tags and the item that took it in where there is anything to say, then its whole text
/// indented; and how many more there are, with the command that gives them. An observation an item that is not cancelled
/// took in is left out unless `all`. What was left out is said by the counts of the page, which the engine worked out as
/// it left it out.
fn observations_said(page: &ObservationsPage, showing: &Showing, from: Option<u64>) -> String {
    if page.kept == 0 {
        return "There are no observations.".to_string();
    }
    if page.matching == 0 {
        return "No observation is shown: those taken in by an item are left out unless --all is given.".to_string();
    }
    if page.down == 0 {
        // default: this is said only where a `from` was given, as with none every observation is numbered below it.
        return format!("No observation is numbered O{} or lower.", from.unwrap_or_default());
    }
    let mut lines = Vec::new();
    for o in &page.observations {
        let came = match &o.round {
            Some(r) => format!(
                "item {item} \"{}\", {}, cell {}, run {}, round {}",
                cut_title(&r.item_title),
                work_number(r.work),
                r.cell,
                r.run,
                r.round,
                item = item_number(r.item),
            ),
            // default: an observation reported by no project is said as `no project`, in words.
            None => format!("reported by {}", o.reported_by.as_deref().unwrap_or("no project")),
        };
        lines.push(format!("O{}, kept {}: {came}", o.number, utc(o.kept)));
        let mut facts = Vec::new();
        if o.round.is_none() {
            // default: an observation of no project is said as `no project`, in words.
            facts.push(format!("of {}", o.project.as_deref().unwrap_or("no project")));
        }
        if let Some(title) = &o.title {
            facts.push(format!("title \"{}\"", cut_title(title)));
        }
        if !o.tags.is_empty() {
            facts.push(format!("tags {}", o.tags.join(", ")));
        }
        if let Some(item) = o.taken_in_by {
            let cancelled = if o.handled { "" } else { ", which is cancelled" };
            facts.push(format!("taken in by {}{cancelled}", item_number(item)));
        }
        if !facts.is_empty() {
            lines.push(format!("  {}", facts.join("; ")));
        }
        lines.extend(o.text.trim().lines().map(|line| format!("  {line}")));
    }
    if let Some(next) = page.next {
        let mut more = format!("wf-agents observations --from {next}");
        if let Some(tag) = &showing.tag {
            more.push_str(&format!(" --tag {tag}"));
        }
        if let Some(project) = &showing.project {
            more.push_str(&format!(" --project {project}"));
        }
        if showing.all {
            more.push_str(" --all");
        }
        lines.push(format!(
            "And {} more, older: {more}",
            page.down - page.observations.len()
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use web::observations::Observation;

    /// An observation of the plan's first round of this work, kept at this time.
    fn observation(number: u64, text: &str) -> Observation {
        Observation {
            number,
            text: text.to_string(),
            title: None,
            tags: Vec::new(),
            project: Some("wf-agents".to_string()),
            reported_by: Some("wf-agents".to_string()),
            round: Some(web::observations::Round {
                work: 3,
                item: 2,
                item_title: "Greet the user".to_string(),
                cell: "plan".to_string(),
                run: 4,
                round: 1,
            }),
            engine_work: None,
            kept: 1_800_000_000_000,
            taken_in_by: None,
            handled: false,
        }
    }

    /// An observation an architect added, of this project and reported by that one.
    fn an_added_observation(number: u64, text: &str, project: &str, reported_by: &str) -> Observation {
        Observation {
            round: None,
            project: Some(project.to_string()),
            reported_by: Some(reported_by.to_string()),
            ..observation(number, text)
        }
    }

    #[test]
    fn observations_are_said_whole_a_bounded_few_at_a_time_with_the_number_to_ask_for_the_rest() {
        // The engine gave the two newest of three, and says that one more is left, and the number it begins at.
        let page = ObservationsPage {
            observations: vec![observation(3, "Third.\nIn two lines."), observation(2, "Second.")],
            kept: 3,
            matching: 3,
            down: 3,
            next: Some(1),
        };
        assert_eq!(
            observations_said(&page, &Showing::default(), None),
            "O3, kept 2027-01-15 08:00 UTC: item #2 \"Greet the user\", W3, cell plan, run 4, round 1\n  Third.\n  \
             In two lines.\nO2, kept 2027-01-15 08:00 UTC: item #2 \"Greet the user\", W3, cell plan, run 4, \
             round 1\n  Second.\nAnd 1 more, older: wf-agents observations --from 1"
        );
        // Going down from O2 gives the two that are numbered so or lower, and none is left.
        let down = ObservationsPage {
            observations: vec![observation(2, "Second."), observation(1, "First.")],
            kept: 3,
            matching: 3,
            down: 2,
            next: None,
        };
        let said = observations_said(&down, &Showing::default(), Some(2));
        assert!(said.starts_with("O2, kept ") && said.ends_with("  First."), "{said}");
        assert!(!said.contains("O3") && !said.contains("more"), "{said}");
        let past = ObservationsPage {
            observations: Vec::new(),
            kept: 3,
            matching: 3,
            down: 0,
            next: None,
        };
        assert_eq!(
            observations_said(&past, &Showing::default(), Some(0)),
            "No observation is numbered O0 or lower."
        );
        let none = ObservationsPage {
            observations: Vec::new(),
            kept: 0,
            matching: 0,
            down: 0,
            next: None,
        };
        assert_eq!(
            observations_said(&none, &Showing::default(), None),
            "There are no observations."
        );
    }

    #[test]
    fn the_line_of_an_added_observation_says_who_reported_it_what_it_is_of_and_its_title_tags_and_taker() {
        let mut one = an_added_observation(5, "The merge cell names no tests.", "wf-agents", "compiler");
        one.title = Some("Name the tests".to_string());
        one.tags = vec!["flow".to_string(), "tests".to_string()];
        let page = ObservationsPage {
            observations: vec![one.clone()],
            kept: 1,
            matching: 1,
            down: 1,
            next: None,
        };
        assert_eq!(
            observations_said(&page, &Showing::default(), None),
            "O5, kept 2027-01-15 08:00 UTC: reported by compiler\n  of wf-agents; title \"Name the tests\"; tags \
             flow, tests\n  The merge cell names no tests."
        );
        // An item that is cancelled took it in: it is said, and it is shown without --all.
        one.taken_in_by = Some(12);
        let page = ObservationsPage {
            observations: vec![one],
            kept: 1,
            matching: 1,
            down: 1,
            next: None,
        };
        assert!(
            observations_said(&page, &Showing::default(), None)
                .contains("tags flow, tests; taken in by #12, which is cancelled\n"),
        );
    }

    // What is left out, the bound and where to go down from are asked of the engine, which reads the text of the
    // observations it gives alone: the filters are in the path, a name is written as a path's part, and an observation
    // taken in by an item is left out unless all is asked for.
    #[test]
    fn the_observations_asked_for_carry_their_filters_their_bound_and_where_to_begin_to_the_engine() {
        assert_eq!(
            observations_path(&Showing::default(), None, 20),
            "/api/v1/observations?limit=20&unhandled=true"
        );
        let all = Showing {
            all: true,
            tag: Some("a flow".to_string()),
            project: Some("wf-agents".to_string()),
        };
        assert_eq!(
            observations_path(&all, Some(7), 5),
            "/api/v1/observations?limit=5&tag=a%20flow&project=wf-agents&from=7"
        );
    }

    #[test]
    fn what_the_engine_left_out_of_the_observations_is_asked_for_with_the_same_filters() {
        let page = ObservationsPage {
            observations: vec![observation(4, "Fourth.")],
            kept: 6,
            matching: 4,
            down: 4,
            next: Some(3),
        };
        let showing = Showing {
            all: true,
            tag: Some("flow".to_string()),
            project: Some("wf-agents".to_string()),
        };
        let said = observations_said(&page, &showing, None);
        assert!(
            said.ends_with("And 3 more, older: wf-agents observations --from 3 --tag flow --project wf-agents --all"),
            "{said}"
        );
        // None of what is kept is of the tag: it is said, and the command that would give them is not.
        let nothing = ObservationsPage {
            observations: Vec::new(),
            kept: 6,
            matching: 0,
            down: 0,
            next: None,
        };
        assert!(observations_said(&nothing, &showing, None).starts_with("No observation is shown"));
    }

    #[test]
    fn tags_lists_a_tag_only_observations_carry_beside_the_items_tags() {
        let items = Tags {
            tags: vec![web::plan::TagCount {
                tag: "page".to_string(),
                items: 3,
                open: 2,
            }],
        };
        let observed = TagsPage {
            tags: vec![
                web::observations::TagCount {
                    tag: "flow".to_string(),
                    carrying: 4,
                    unhandled: 1,
                },
                web::observations::TagCount {
                    tag: "page".to_string(),
                    carrying: 1,
                    unhandled: 1,
                },
            ],
        };
        assert_eq!(
            tags_said(&items, &observed),
            "flow: 1 not handled of 4 observations\npage: 2 open of 3; 1 not handled of 1 observations"
        );
        assert_eq!(tags_said(&items, &TagsPage { tags: Vec::new() }), "page: 2 open of 3");
        assert_eq!(
            tags_said(&Tags { tags: Vec::new() }, &TagsPage { tags: Vec::new() }),
            "No item or observation carries a tag."
        );
    }

    #[test]
    fn changes_of_observations_are_read_by_kind_and_a_wrong_one_is_refused() {
        let given = |changes: &[&str]| observation_changes(&changes.iter().map(|c| c.to_string()).collect::<Vec<_>>());
        assert_eq!(
            given(&[
                "O31:taken-in-by=#12",
                "32:title=Fix the test",
                "33:tag=flow",
                "O34:untag=flow",
                "35:delete"
            ]),
            Ok(vec![
                ObservationChangeAsked::TakenIn {
                    observation: 31,
                    item: 12
                },
                ObservationChangeAsked::Title {
                    observation: 32,
                    title: "Fix the test".to_string()
                },
                ObservationChangeAsked::Tag {
                    observation: 33,
                    tag: "flow".to_string()
                },
                ObservationChangeAsked::Untag {
                    observation: 34,
                    tag: "flow".to_string()
                },
                ObservationChangeAsked::Delete { observation: 35 },
            ])
        );
        for wrong in [
            "31",
            "x:delete",
            "31:merge=12",
            "31:delete=1",
            "31:taken-in-by",
            "31:taken-in-by=x",
            "31:tag",
            "OO31:delete",
            "+31:delete",
            "O+31:delete",
        ] {
            assert!(given(&[wrong]).is_err(), "{wrong} was read");
        }
    }

    #[test]
    fn the_number_to_give_observations_from_is_read_with_or_without_the_o() {
        assert_eq!(observation_from("31"), Ok(31));
        assert_eq!(observation_from("O31"), Ok(31));
        assert!(observation_from("OO31").is_err());
        assert!(observation_from("+31").is_err());
    }

    #[test]
    fn an_observation_is_given_its_text_by_words_or_by_a_file_and_never_by_neither_or_both() {
        let new = |text: Option<&str>, file: Option<&str>| {
            let file = file.map(std::path::Path::new);
            new_observation(
                "wf-agents".to_string(),
                "compiler".to_string(),
                None,
                vec!["flow".to_string()],
                text.map(str::to_string),
                file,
            )
        };
        let made = new(Some("Words."), None).expect("words are a text");
        assert_eq!(
            (made.text.as_str(), made.project.as_str(), made.reported_by.as_str()),
            ("Words.", "wf-agents", "compiler")
        );
        assert!(new(None, None).is_err());
        assert!(new(Some("Words."), Some("a-file")).is_err());
        assert!(new(None, Some("/no/such/file")).is_err());
    }
}
