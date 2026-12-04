//! The commands on the plan: `changes`, `candidates`, `search` and `graph`.

use std::net::SocketAddr;

use hyper::Method;
use web::plan::{Candidates, Field, Graph, Hits, Node, PlanChange, PlanChanges, Row, Standing};

use super::said::{item_changed, item_ref, level, utc, who};
use super::{encoded, item_number, send};

/// What changed in the plan since the mark.
pub(super) async fn ask_changes(address: SocketAddr, since: Option<String>) -> Result<String, String> {
    let path = match &since {
        Some(mark) => format!("/api/v1/plan/changes?since={}", encoded(mark)),
        None => "/api/v1/plan/changes".to_string(),
    };
    let changes: PlanChanges = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(plan_changes(&changes, since.is_some()))
}

/// The items that could be let on now.
pub(super) async fn ask_candidates(address: SocketAddr) -> Result<String, String> {
    let candidates: Candidates = send(address, Method::GET, "/api/v1/plan/candidates", None::<&()>).await?;
    Ok(candidates_said(&candidates))
}

/// Where the text is mentioned.
pub(super) async fn ask_search(address: SocketAddr, text: String, limit: usize) -> Result<String, String> {
    let path = format!("/api/v1/plan/search?text={}&limit={limit}", encoded(&text));
    let hits: Hits = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(hits_said(&hits, &text))
}

/// What the item waits for and what waits for it.
pub(super) async fn ask_graph(
    address: SocketAddr,
    item: u64,
    way: Option<&'static str>,
    depth: usize,
) -> Result<String, String> {
    let mut path = format!("/api/v1/plan/graph/{item}?depth={depth}");
    if let Some(way) = way {
        path.push_str(&format!("&way={way}"));
    }
    let graph: Graph = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(graph_said(&graph, depth, way))
}

/// Changes of the plan made together: at one time, for one reason, by one maker, each said.
struct Group<'a> {
    time: u64,
    why: Option<&'a str>,
    by: Option<&'a service::Actor>,
    said: Vec<String>,
}

/// What changed in the plan since the mark, a line for each group of changes made together, oldest first, then how
/// many more there are, and how to ask again from here.
pub(super) fn plan_changes(answer: &PlanChanges, marked: bool) -> String {
    let mut lines = Vec::new();
    if answer.lines.is_empty() {
        lines.push(match marked {
            true => "Nothing changed in the plan since the mark.".to_string(),
            false => "The plan has no items.".to_string(),
        });
    }
    // Changes made together share a time, a reason and a maker, and are said on one line.
    let mut groups: Vec<Group<'_>> = Vec::new();
    for line in &answer.lines {
        let what = match &line.what {
            PlanChange::Added {
                level: at,
                depends_on,
                tags,
            } => {
                let after = match depends_on.is_empty() {
                    true => String::new(),
                    false => {
                        let on: Vec<String> = depends_on.iter().map(|on| item_number(*on)).collect();
                        format!(", after {}", on.join(", "))
                    }
                };
                let tags = match tags.is_empty() {
                    true => String::new(),
                    false => format!(", tagged {}", tags.join(", ")),
                };
                format!(
                    "{} added as \"{}\" at {}{after}{tags}",
                    item_ref(line.item, line.project.as_deref()),
                    line.title,
                    level(at.as_deref())
                )
            }
            PlanChange::Changed { change } => format!(
                "{} {}",
                item_ref(line.item, line.project.as_deref()),
                item_changed(change)
            ),
            PlanChange::Cancelled => format!("{} cancelled", item_ref(line.item, line.project.as_deref())),
            PlanChange::MergedOutside { pull } => format!(
                "{} merged outside the engine by pull request {pull}",
                item_ref(line.item, line.project.as_deref())
            ),
            PlanChange::Reopened => format!("{} reopened", item_ref(line.item, line.project.as_deref())),
            PlanChange::Written { block } => format!(
                "{} had its {block} rewritten",
                item_ref(line.item, line.project.as_deref())
            ),
        };
        match groups.last_mut() {
            Some(group)
                if group.time == line.time && group.why == line.why.as_deref() && group.by == line.by.as_ref() =>
            {
                group.said.push(what)
            }
            _ => groups.push(Group {
                time: line.time,
                why: line.why.as_deref(),
                by: line.by.as_ref(),
                said: vec![what],
            }),
        }
    }
    for group in groups {
        // default: a group with no reason leaves it out.
        let why = (group.why).map_or_else(String::new, |why| format!(", because \"{why}\""));
        lines.push(format!(
            "{}: {}, by {}{why}.",
            utc(group.time),
            group.said.join("; "),
            who(group.by)
        ));
    }
    if answer.left_out > 0 {
        lines.push(format!("And {} more, given again from this mark.", answer.left_out));
    }
    lines.push(format!("Next: wf-agents changes --since {}", answer.mark));
    lines.join("\n")
}

/// An item in a row: its number, title, level and tags, and how its work stands.
pub(super) fn row(row: &Row) -> String {
    let tags = match row.tags.is_empty() {
        true => String::new(),
        false => format!(", tagged {}", row.tags.join(", ")),
    };
    format!(
        "{} \"{}\" at {}{tags}, {}",
        item_ref(row.item, row.project.as_deref()),
        row.title,
        level(row.level.as_deref()),
        match row.standing {
            Standing::Merged => "merged",
            Standing::Cancelled => "cancelled",
            Standing::Paused => "paused",
            Standing::Held => "held by the engine for a person",
            Standing::Going => "going on",
            Standing::Fault => "unable to go on",
        }
    )
}

/// The items that could be let on now, the first of them a line each, and how many more there are.
pub(super) fn candidates_said(candidates: &Candidates) -> String {
    let mut lines = vec![format!(
        "{} of {} slots taken; {} {} could be let on now{}",
        candidates.taken,
        candidates.slots,
        candidates.total,
        if candidates.total == 1 { "item" } else { "items" },
        if candidates.total == 0 {
            "."
        } else {
            ", those more items wait for first:"
        }
    )];
    for candidate in &candidates.rows {
        let waited = match candidate.waited_by {
            0 => "nothing waits for it".to_string(),
            1 => "1 open item waits for it".to_string(),
            n => format!("{n} open items wait for it"),
        };
        let begun = match candidate.started {
            true => "goes on where it was paused",
            false => "begins",
        };
        lines.push(format!(
            "  {}; {waited}; let on, it {begun}: wf-agents resume {}",
            row(&candidate.row),
            candidate.row.work
        ));
    }
    let more = candidates.total.saturating_sub(candidates.rows.len());
    if more > 0 {
        lines.push(format!("  And {more} more, which fewer items wait for."));
    }
    if candidates.waiting > 0 {
        let (items, waits) = match candidates.waiting {
            1 => ("item is", "its pause waits"),
            _ => ("items are", "their pauses wait"),
        };
        lines.push(format!(
            "{} paused {items} not among them: {waits} for items that have neither merged nor been cancelled \
             (`wf-agents list` says which).",
            candidates.waiting
        ));
    }
    lines.join("\n")
}

/// Where a text is mentioned, a line each, and how many more places there are.
pub(super) fn hits_said(hits: &Hits, text: &str) -> String {
    if hits.hits.is_empty() {
        return format!("Nothing mentions {text:?}.");
    }
    let mut lines = Vec::new();
    for hit in &hits.hits {
        let field = match &hit.field {
            Field::Title => "title".to_string(),
            Field::Block { block } => block.clone(),
            Field::Why { time } => format!("why, at {}", utc(*time)),
        };
        let again = match hit.again {
            0 => String::new(),
            n => format!(" ({n} more there)"),
        };
        lines.push(format!(
            "{} \"{}\", {field}: {}{again}",
            item_ref(hit.item, hit.project.as_deref()),
            hit.title,
            hit.snippet
        ));
    }
    if hits.more > 0 {
        lines.push(format!(
            "And {} more places: give a longer text, or --limit {}.",
            hits.more,
            hits.hits.len() + hits.more
        ));
    }
    lines.join("\n")
}

/// What an item waits for and what waits for it, as two trees of lines, indented a step for each item between.
pub(super) fn graph_said(graph: &Graph, depth: usize, way: Option<&str>) -> String {
    let mut lines = vec![row(&graph.item)];
    // Up is what it depends on, what it waits for; down what depends on it, what waits for it.
    if way != Some("down") {
        match graph.up.is_empty() {
            true => lines.push("It depends on no item.".to_string()),
            false => {
                lines.push("It depends on:".to_string());
                graph_nodes(&mut lines, &graph.up, 1);
            }
        }
    }
    if way != Some("up") {
        match graph.down.is_empty() {
            true => lines.push("No item depends on it.".to_string()),
            false => {
                lines.push("What depends on it:".to_string());
                graph_nodes(&mut lines, &graph.down, 1);
            }
        }
    }
    if graph.left_out > 0 {
        lines.push(format!(
            "And {} more past the depth of {depth}: walk from an item above, or give a greater --depth.",
            graph.left_out
        ));
    }
    lines.join("\n")
}

/// The nodes of a walk under one, indented a step further.
fn graph_nodes(lines: &mut Vec<String>, nodes: &[Node], indent: usize) {
    for node in nodes {
        let pad = "  ".repeat(indent);
        let tail = match (node.again, node.beyond) {
            (true, _) => ", shown above".to_string(),
            (false, 0) => String::new(),
            (false, n) => format!(", and {n} more past it"),
        };
        let main = match node.main {
            true => ", by the main dependency",
            false => "",
        };
        lines.push(format!("{pad}{}{main}{tail}", row(&node.row)));
        graph_nodes(lines, &node.next, indent + 1);
    }
}
