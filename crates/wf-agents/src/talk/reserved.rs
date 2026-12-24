//! `reserved`: the questions the architect left to the owner, and the words that say each.

use std::net::SocketAddr;

use hyper::Method;
use web::reserved::{Listed, Reserved};

use super::said::{cut_title, duration, first_line, item_ref};
use super::{clock, encoded, send, work_number};

/// Gives the questions left to the owner that the owner has not answered, from after this place where one is named.
pub(super) async fn ask_reserved(address: SocketAddr, after: Option<String>) -> Result<String, String> {
    let path = match &after {
        Some(after) => format!("/api/v1/reserved?after={}", encoded(after)),
        None => "/api/v1/reserved".to_string(),
    };
    let listed: Listed = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(reserved(&listed, after.is_some(), clock()))
}

/// A few lines for each question, then how many more there are and the command that gives them.
fn reserved(listed: &Listed, went_on: bool, now: u64) -> String {
    if listed.questions.is_empty() {
        return if went_on {
            "No question left to the owner comes after that place.".to_string()
        } else {
            "No question left to the owner waits for an answer.".to_string()
        };
    }
    let mut lines: Vec<String> = listed.questions.iter().map(|question| said(question, now)).collect();
    if let Some(last) = listed.questions.last().filter(|_| listed.more > 0) {
        // A question's name is any text: within the shell's single quotes, each of its own is closed, escaped and opened.
        let after = last.cursor().to_string().replace('\'', r"'\''");
        lines.push(format!(
            "And {} more: wf-agents reserved --after '{after}'",
            listed.more
        ));
    }
    lines.join("\n")
}

/// Whether a question holds its work, in words.
pub(super) fn holding(holds: Option<bool>) -> &'static str {
    match holds {
        Some(true) => "holding the work",
        Some(false) => "not holding the work",
        None => "whether it holds the work cannot be read",
    }
}

fn said(question: &Reserved, now: u64) -> String {
    let Reserved {
        of,
        project,
        question: name,
        version,
        since,
        holds,
        said,
    } = question;
    // The line holds the reason's first line alone, and the choices and the advice are not here: where all of it is.
    let first = first_line(said);
    let cut = if first == said.trim() { "" } else { " (cut)" };
    format!(
        "Item {item} \"{title}\", work {work}: {name} (version {version}), {}, asked {} ago. The architect: {first}{cut} \
         Whole: `wf-agents show {} questions`",
        holding(*holds),
        duration(now.saturating_sub(*since)),
        of.work,
        item = item_ref(of.item, project.as_deref()),
        title = cut_title(&of.title),
        work = work_number(of.work),
    )
}

#[cfg(test)]
mod tests {
    use web::attention::Of;

    use super::*;

    fn question(name: &str, holds: bool) -> Reserved {
        Reserved {
            of: Of {
                work: 3,
                item: 3,
                title: "Prepare".to_string(),
            },
            project: Some("wf".to_string()),
            question: name.to_string(),
            version: 2,
            since: 1_000,
            holds: Some(holds),
            said: "Yours to choose.\nTake the first.".to_string(),
        }
    }

    #[test]
    fn each_question_left_to_the_owner_is_said_with_whether_it_holds_its_work() {
        let listed = Listed {
            questions: vec![question("scope", false), question("bench", true)],
            more: 2,
        };
        let item = item_ref(3, Some("wf"));
        let work = work_number(3);
        let said = "The architect: Yours to choose. (cut) Whole: `wf-agents show 3 questions`";
        assert_eq!(
            reserved(&listed, false, 61_000),
            format!(
                "Item {item} \"Prepare\", work {work}: scope (version 2), not holding the work, asked 1m 00s ago. {said}\n\
                 Item {item} \"Prepare\", work {work}: bench (version 2), holding the work, asked 1m 00s ago. {said}\n\
                 And 2 more: wf-agents reserved --after '1000/3/bench'"
            )
        );
    }

    // A reason of one line says where the choices and the advice are too.
    #[test]
    fn a_reason_given_whole_still_says_where_the_question_is() {
        let mut one = question("scope", false);
        one.said = "Yours to choose.".to_string();
        let listed = Listed {
            questions: vec![one],
            more: 0,
        };
        assert!(
            reserved(&listed, false, 61_000).ends_with("Yours to choose. Whole: `wf-agents show 3 questions`"),
            "{}",
            reserved(&listed, false, 61_000)
        );
    }

    // POSIX shell, "Single-Quotes": a single quote cannot stand within single quotes, so it is closed, escaped and
    // opened again.
    #[test]
    fn the_command_that_goes_on_quotes_a_name_for_the_shell() {
        let listed = Listed {
            questions: vec![question("owner's-scope", false)],
            more: 1,
        };
        let said = reserved(&listed, false, 61_000);
        assert!(
            said.ends_with(r"And 1 more: wf-agents reserved --after '1000/3/owner'\''s-scope'"),
            "{said}"
        );
    }

    #[test]
    fn a_question_whose_hold_cannot_be_read_is_not_said_to_hold_nothing() {
        let mut one = question("scope", false);
        one.holds = None;
        let listed = Listed {
            questions: vec![one],
            more: 0,
        };
        let said = reserved(&listed, false, 61_000);
        assert!(
            said.contains("scope (version 2), whether it holds the work cannot be read, asked 1m 00s ago."),
            "{said}"
        );
    }

    #[test]
    fn with_no_question_left_to_the_owner_it_says_so() {
        let none = Listed {
            questions: Vec::new(),
            more: 0,
        };
        assert_eq!(
            reserved(&none, false, 0),
            "No question left to the owner waits for an answer."
        );
        assert_eq!(
            reserved(&none, true, 0),
            "No question left to the owner comes after that place."
        );
    }
}
