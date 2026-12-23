//! The commands on the talk of an item: `talks`, `talk` and `talk-say`.

use std::net::SocketAddr;

use hyper::Method;
use web::talks::{NewTalkMessage, TalkAdded, TalkPage, TalksPage};

use super::said::{cut_title, duration, utc, who};
use super::{clock, encoded, item_number, send};

/// The items that have a talk.
pub(super) async fn ask_talks(
    address: SocketAddr,
    from: Option<usize>,
    limit: usize,
    project: Option<String>,
) -> Result<String, String> {
    let path = match &project {
        Some(project) => format!("/api/v1/talks?project={}", encoded(project)),
        None => "/api/v1/talks".to_string(),
    };
    let page: TalksPage = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(talks_said(&page, from, limit, project.as_deref(), clock()))
}

/// An item's talk: the page of it the command asks for, read as one page from the engine, which never gives a talk
/// whole.
pub(super) async fn ask_talk(
    address: SocketAddr,
    item: u64,
    from: Option<u64>,
    limit: usize,
    whole: bool,
) -> Result<String, String> {
    let page: TalkPage = send(address, Method::GET, &talk_path(item, from, limit), None::<&()>).await?;
    Ok(talk_said(&page, from, limit, whole))
}

/// The page of the item's talk the command asks for: its latest `limit` messages, or, from a message on, the `limit`
/// messages that end `limit` after it, the talk's messages being numbered from one with no gap; those of them before
/// that message, where the talk ends sooner, are left out as it is said.
fn talk_path(item: u64, from: Option<u64>, limit: usize) -> String {
    let count = limit as u64;
    match from {
        // A message numbered 0 is none: from it is from the first.
        Some(from) => format!(
            "/api/v1/items/{item}/talk?before={}&count={count}",
            from.max(1).saturating_add(count)
        ),
        None => format!("/api/v1/items/{item}/talk?count={count}"),
    }
}

/// The architect says this in an item's talk.
pub(super) async fn ask_talk_say(
    address: SocketAddr,
    item: u64,
    to: String,
    after: u64,
    text: String,
) -> Result<String, String> {
    let asked = NewTalkMessage { to, after, text };
    let added: TalkAdded = send(
        address,
        Method::POST,
        &format!("/api/v1/items/{item}/talk"),
        Some(&asked),
    )
    .await?;
    Ok(format!(
        "Said as message {} in the talk of item {item}.",
        added.n,
        item = item_number(item)
    ))
}

/// How many messages, in words.
fn messages_of(count: u64) -> String {
    match count {
        1 => "1 message".to_string(),
        n => format!("{n} messages"),
    }
}

/// The items the owner follows that have a talk, one line each, in the order the engine gives them, from this place of
/// the list, the first being one, at most `limit` of them; and how many more there are, with the command that gives
/// them.
fn talks_said(page: &TalksPage, from: Option<usize>, limit: usize, project: Option<&str>, now: u64) -> String {
    if page.talks.is_empty() {
        return match project {
            Some(project) => format!("No item of {project} that the owner follows has a talk."),
            None => "No item that the owner follows has a talk.".to_string(),
        };
    }
    // default: `from` is optional on the command line and the first row is where none is given.
    let first = from.unwrap_or(1).max(1);
    let rows: Vec<&web::talks::TalkRow> = page.talks.iter().skip(first - 1).take(limit).collect();
    if rows.is_empty() {
        return format!("The list holds {} items; none is numbered {first}.", page.talks.len());
    }
    let mut lines = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let project = row
            .project
            .as_deref()
            // default: an item with no project is left out of the line.
            .map_or(String::new(), |project| format!(" of {project}"));
        let mut state = Vec::new();
        if let Some(owner) = &row.owner {
            state.push(format!(
                "waits for the architect: {} of the owner's unanswered, the oldest {} ago",
                messages_of(owner.count),
                duration(now.saturating_sub(owner.first))
            ));
        }
        if let Some(architect) = &row.architect {
            state.push(format!(
                "waits for the owner: {} of the architect's unanswered, the oldest {} ago",
                messages_of(architect.count),
                duration(now.saturating_sub(architect.first))
            ));
        }
        if state.is_empty() {
            state.push("answered".to_string());
        }
        lines.push(format!(
            "{}. Item {item} \"{}\"{project}: {}, {} spoke last {} ago; {}.",
            first + at,
            cut_title(&row.title),
            messages_of(row.messages),
            who(row.last_actor.as_ref()),
            duration(now.saturating_sub(row.last_at)),
            state.join("; "),
            item = item_number(row.item)
        ));
    }
    let next = first + rows.len();
    if next <= page.talks.len() {
        let mut more = format!("wf-agents talks --from {next}");
        if let Some(project) = project {
            more.push_str(&format!(" --project {project}"));
        }
        lines.push(format!("And {} more: {more}", page.talks.len() + 1 - next));
    }
    lines.push(
        "Read one with `wf-agents talk ITEM`; say something in it with `wf-agents talk-say ITEM --to ROLE --after N --text TEXT`."
            .to_string(),
    );
    lines.join("\n")
}

/// The most characters of a message of a talk that `talk` gives, unless it is asked for whole.
pub(super) const TALK_MESSAGE: usize = 2_000;

/// An item's talk, from the page of it the engine gave for what was asked: its messages from the one named on, or its
/// latest `limit`, each with its number, who said it, when, how far its speaker had read and whether it is answered,
/// then its text indented, at most [`TALK_MESSAGE`] characters of it unless `whole`, with where the whole is where some
/// is left out; and what is left out of the talk, with the command that gives it, as the talk's latest number says.
fn talk_said(page: &TalkPage, from: Option<u64>, limit: usize, whole: bool) -> String {
    let item = item_number(page.item);
    let project = page
        .project
        .as_deref()
        // default: an item with no project is left out of the line.
        .map_or(String::new(), |project| format!(" of {project}"));
    let head = format!("Item {item} \"{}\"{project}:", cut_title(&page.title));
    let latest = page.latest;
    if latest == 0 {
        return format!("{head} no one has said anything in its talk yet.");
    }
    // The page holds the latest messages below what was asked for: those before the message named are left out, and so
    // is any past the limit.
    let held: Vec<&web::talks::TalkMessage> = (page.messages.iter())
        .filter(|m| from.is_none_or(|from| m.n >= from))
        .collect();
    let shown = &held[held.len().saturating_sub(limit)..];
    let mut lines = vec![format!("{head} {}.", messages_of(latest))];
    let earlier = match shown.first() {
        Some(first) => first.n - 1,
        // default: where nothing is shown, every message before the one named is earlier, or every one where none is.
        None => from.map_or(latest, |from| from.saturating_sub(1).min(latest)),
    };
    if earlier > 0 {
        lines.push(format!(
            "{} earlier, left out: wf-agents talk {} --from 1",
            messages_of(earlier),
            page.item
        ));
    }
    if limit == 0 {
        lines.push(format!(
            "The limit is 0, so no message is given; the latest is {latest}."
        ));
    } else if shown.is_empty() {
        lines.push(format!(
            "No message is numbered {} or more; the latest is {latest}.",
            // default: this is said only where a `from` was given, as with none the latest are given.
            from.unwrap_or(0)
        ));
    }
    for message in shown {
        let answered = match message.question.as_ref().and_then(|q| q.withdrawn.as_deref()) {
            Some(why) => format!("withdrawn ({why})"),
            None if message.answered => match message.question.as_ref() {
                // A choice of an option says who made it, and why where they said.
                Some(question) if question.answered_by.is_some() => {
                    let by = who(question.answered_by.as_ref());
                    let why = question.answered_why.as_deref();
                    // default: a choice with no reason is said with no reason.
                    let why = why.map_or_else(String::new, |why| format!(": \"{why}\""));
                    format!("answered by {by}{why}")
                }
                _ => "answered".to_string(),
            },
            None => "unanswered".to_string(),
        };
        lines.push(format!(
            "Message {}, {}, {} to {}, {}, read up to {}, {answered}:",
            message.n,
            who(message.actor.as_ref()),
            message.from.name(),
            message.to.name(),
            utc(message.at),
            message.after
        ));
        let words = match &message.question {
            Some(question) => &question.asked.ask,
            None => &message.text,
        };
        let text = words.trim();
        let length = text.chars().count();
        if whole || length <= TALK_MESSAGE {
            lines.extend(text.lines().map(|line| format!("  {line}")));
        } else {
            let kept: String = text.chars().take(TALK_MESSAGE).collect();
            lines.extend(kept.lines().map(|line| format!("  {line}")));
            lines.push(format!(
                "  … (cut: {TALK_MESSAGE} of {length} characters; the whole message: `wf-agents talk {} --from {} --limit 1 --whole`)",
                page.item, message.n
            ));
        }
    }
    if let Some(last) = shown.last()
        && last.n < latest
    {
        lines.push(format!(
            "{} later, left out: wf-agents talk {} --from {}",
            messages_of(latest - last.n),
            page.item,
            last.n + 1
        ));
    }
    lines.push(format!(
        "The latest message is {latest}: `wf-agents talk-say {} --to ROLE --after {latest} --text TEXT` says something as having read up to it.",
        page.item
    ));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::talk::fixtures::row;
    use web::talks::Side;

    // The list says each item's talk in a line with what waits for whom and for how long, the engine's order kept, and
    // is cut at its limit with how many more there are and the command that gives them. Fails where a line leaves out
    // who waits for whom, or where the cut says nothing of what it left out.
    #[test]
    fn the_list_of_talks_says_who_waits_for_whom_and_is_cut_at_its_limit_with_what_it_left_out() {
        let hour = 3_600_000;
        let page = TalksPage {
            talks: vec![
                row(7, 3, Side::Owner, 9 * hour, Some((2, 7 * hour)), None),
                row(3, 2, Side::Architect, 8 * hour, None, Some((1, 8 * hour))),
                row(9, 2, Side::Architect, 4 * hour, None, None),
            ],
        };
        let said = talks_said(&page, None, 2, None, 10 * hour);
        assert_eq!(
            said,
            "1. Item #7 \"item 7\" of trial: 3 messages, the owner spoke last 1h 00m ago; waits for the architect: 2 \
             messages of the owner's unanswered, the oldest 3h 00m ago.\n\
             2. Item #3 \"item 3\" of trial: 2 messages, the session architect spoke last 2h 00m ago; waits for the owner: 1 \
             message of the architect's unanswered, the oldest 2h 00m ago.\n\
             And 1 more: wf-agents talks --from 3\n\
             Read one with `wf-agents talk ITEM`; say something in it with `wf-agents talk-say ITEM --to ROLE --after N --text TEXT`."
        );
        let in_project = talks_said(&page, None, 2, Some("trial"), 10 * hour);
        assert!(
            in_project.contains("\nAnd 1 more: wf-agents talks --from 3 --project trial\n"),
            "{in_project}"
        );
        let rest = talks_said(&page, Some(3), 2, Some("trial"), 10 * hour);
        assert!(
            rest.starts_with(
                "3. Item #9 \"item 9\" of trial: 2 messages, the session architect spoke last 6h 00m ago; answered.\n"
            ),
            "{rest}"
        );
        assert!(!rest.contains("And "), "{rest}");
        assert_eq!(
            talks_said(&TalksPage { talks: Vec::new() }, None, 20, Some("other"), 0),
            "No item of other that the owner follows has a talk."
        );
        assert_eq!(
            talks_said(&page, Some(4), 20, None, 0),
            "The list holds 3 items; none is numbered 4."
        );
    }

    /// An item's talk of this many messages, the owner's and the architect's by turns from the owner's, each said an hour
    /// after the one before.
    fn talk_of(count: u64) -> TalkPage {
        TalkPage {
            item: 7,
            title: "Greet".to_string(),
            project: Some("trial".to_string()),
            latest: count,
            answered: web::talks::Answered {
                owner: count.saturating_sub(1),
                architect: count.saturating_sub(1),
            },
            messages: (1..=count)
                .map(|n| web::talks::TalkMessage {
                    n,
                    at: 1_794_268_800_000 + n * 3_600_000,
                    from: if n % 2 == 1 { Side::Owner } else { Side::Architect },
                    to: if n % 2 == 1 { Side::Architect } else { Side::Owner },
                    actor: Some(if n % 2 == 1 {
                        service::Actor::Owner
                    } else {
                        service::Actor::Session("architect".into())
                    }),
                    after: n.saturating_sub(1),
                    text: format!("Words {n}.\nMore words."),
                    answered: n < count,
                    question: None,
                })
                .collect(),
        }
    }

    // A question the architect withdrew is said as withdrawn, with the reason, not as one that waits. Fails where it is
    // said as unanswered.
    #[test]
    fn talk_says_a_withdrawn_question_with_its_reason() {
        let mut page = talk_of(2);
        let question = work::talk::ItemQuestion {
            version: 1,
            ask: "Which case?".to_string(),
            options: Vec::new(),
            recommends: 1,
            why: "Start small.".to_string(),
            pause: None,
        };
        page.messages[1].question = Some(web::talks::TalkQuestion {
            asked: question,
            answer: None,
            answered_by: None,
            answered_why: None,
            withdrawn: Some("Settled elsewhere.".to_string()),
        });
        let said = talk_said(&page, None, 20, false);
        assert!(said.contains("read up to 1, withdrawn (Settled elsewhere.):"), "{said}");
        assert!(!said.contains("unanswered"), "{said}");
    }

    // A question answered for the owner is said with who chose it and why.
    #[test]
    fn talk_says_who_answered_a_question_and_why() {
        let mut page = talk_of(2);
        page.messages[1].answered = true;
        page.messages[1].question = Some(web::talks::TalkQuestion {
            asked: work::talk::ItemQuestion {
                version: 1,
                ask: "Which case?".to_string(),
                options: Vec::new(),
                recommends: 1,
                why: "Start small.".to_string(),
                pause: None,
            },
            answer: Some(1),
            answered_by: Some(service::Actor::Session("overseer".to_string())),
            answered_why: Some("The owner said so.".to_string()),
            withdrawn: None,
        });
        let said = talk_said(&page, None, 20, false);
        assert!(
            said.contains("answered by the session overseer: \"The owner said so.\""),
            "{said}"
        );
    }

    #[test]
    fn talk_names_the_recorded_author_separately_from_the_side() {
        let mut page = serde_json::to_value(talk_of(4)).unwrap();
        for (index, actor) in [
            serde_json::json!("Owner"),
            serde_json::json!({ "Session": "architect" }),
            serde_json::json!({ "Architect": { "project": "trial", "work": 1, "run": 2, "call": 3 } }),
            serde_json::Value::Null,
        ]
        .into_iter()
        .enumerate()
        {
            page["messages"][index]["actor"] = actor;
        }
        let said = talk_said(&serde_json::from_value(page).unwrap(), None, 4, false);
        for (number, name) in [
            (1, "the owner"),
            (2, "the session architect"),
            (3, "the architect of trial"),
            (4, "someone who was not kept"),
        ] {
            assert!(said.contains(&format!("Message {number}, {name},")), "{said}");
        }
    }

    /// The page of the talk the engine gives for what `talk` asks, as the route reads its path: the latest messages
    /// numbered below `before`, at most `count` of them.
    fn asked(whole: &TalkPage, from: Option<u64>, limit: usize) -> TalkPage {
        let path = talk_path(whole.item, from, limit);
        let number = |key: &str| {
            (path.split(['?', '&']))
                .find_map(|pair| pair.strip_prefix(key))
                .map(|n| n.parse::<u64>().expect("a number"))
        };
        let (before, count) = (number("before="), number("count=").expect("a count"));
        let below: Vec<_> = (whole.messages.iter())
            .filter(|m| before.is_none_or(|before| m.n < before))
            .cloned()
            .collect();
        let from = below.len().saturating_sub(count as usize);
        TalkPage {
            messages: below[from..].to_vec(),
            ..whole.clone()
        }
    }

    /// What `talk` says of a talk of this many messages, asked for these.
    fn said_of(count: u64, from: Option<u64>, limit: usize, whole: bool) -> String {
        talk_said(&asked(&talk_of(count), from, limit), from, limit, whole)
    }

    // The command asks the engine for one page: the latest `limit`, or the `limit` that end `limit` after the message
    // named, a message numbered 0 being the first. Fails where it asks for the talk whole.
    #[test]
    fn the_command_asks_for_one_page_of_the_talk() {
        assert_eq!(talk_path(7, None, 20), "/api/v1/items/7/talk?count=20");
        assert_eq!(talk_path(7, Some(3), 5), "/api/v1/items/7/talk?before=8&count=5");
        assert_eq!(talk_path(7, Some(0), 5), "/api/v1/items/7/talk?before=6&count=5");
    }

    // A talk is said whole up to its limit, the latest messages first left out of nothing and the earlier ones left out
    // with how many and the command that gives them; from a message on, those after it are cut at the limit with how many
    // are left. Each message says who, when, how far its speaker had read, whether it is answered, and its whole text.
    // Fails where the cut says nothing of what it left out, or a message loses a line of its text.
    #[test]
    fn a_talk_is_said_with_its_latest_messages_and_what_is_left_out_and_how_to_get_it() {
        let said = said_of(25, None, 20, false);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines[0], "Item #7 \"Greet\" of trial: 25 messages.");
        assert_eq!(lines[1], "5 messages earlier, left out: wf-agents talk 7 --from 1");
        assert_eq!(
            lines[2],
            "Message 6, the session architect, architect to owner, 2026-11-10 06:00 UTC, read up to 5, answered:"
        );
        assert_eq!(&lines[3..5], ["  Words 6.", "  More words."]);
        assert!(said.contains("Message 25, the owner, "), "{said}");
        assert!(said.contains("read up to 24, unanswered:"), "{said}");
        assert!(
            said.ends_with("The latest message is 25: `wf-agents talk-say 7 --to ROLE --after 25 --text TEXT` says something as having read up to it."),
            "{said}"
        );
        assert!(!said.contains("Message 5,"), "{said}");
        let part = said_of(25, Some(3), 5, false);
        assert!(
            part.contains("2 messages earlier, left out: wf-agents talk 7 --from 1"),
            "{part}"
        );
        assert!(
            part.contains("Message 3, ") && part.contains("Message 7, ") && !part.contains("Message 8, "),
            "{part}"
        );
        assert!(
            part.contains("18 messages later, left out: wf-agents talk 7 --from 8"),
            "{part}"
        );
        assert_eq!(
            said_of(0, None, 20, false),
            "Item #7 \"Greet\" of trial: no one has said anything in its talk yet."
        );
    }

    // A talk asked from a message number past its latest says so, and gives the latest, and how to say something as
    // having read it. Fails where it gives nothing of why it gives no message.
    #[test]
    fn a_talk_asked_from_past_its_latest_message_says_there_is_none_and_which_is_the_latest() {
        let said = said_of(25, Some(99), 20, false);
        assert!(
            said.contains("No message is numbered 99 or more; the latest is 25."),
            "{said}"
        );
        assert!(!said.contains("Message 25, "), "{said}");
    }

    // A talk asked for no messages says the limit is why none is given, and not that there is no such message number.
    // Fails where it says no message is numbered so.
    #[test]
    fn a_talk_asked_for_no_message_says_the_limit_is_why_none_is_given() {
        let said = said_of(25, None, 0, false);
        assert!(
            said.contains("The limit is 0, so no message is given; the latest is 25."),
            "{said}"
        );
        assert!(!said.contains("No message is numbered"), "{said}");
        assert!(!said.contains("Message 25, "), "{said}");
    }

    // A message says how far into the talk its writer had read, and the command has no default for it: a message that
    // does not is refused as the command is read. Fails where it takes a message with no `--after`.
    #[test]
    fn a_message_is_refused_where_it_does_not_say_how_far_into_the_talk_it_was_read() {
        use clap::Parser;
        let said = |args: &[&str]| crate::Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()));
        assert!(said(&["talk-say", "7", "--to", "owner", "--after", "0", "--text", "Hi."]).is_ok());
        assert!(said(&["talk-say", "7", "--to", "owner", "--text", "Hi."]).is_err());
        assert!(said(&["talk-say", "7", "--after", "0", "--text", "Hi."]).is_err());
    }

    // `talks` gives twenty items and `talk` twenty messages where no limit is asked, and neither gives more than a
    // hundred, which is the most one page of a talk holds; a limit of none is taken. Fails where either has another
    // default, or takes a limit past a hundred.
    #[test]
    fn the_list_and_one_talk_give_twenty_where_no_limit_is_asked() {
        use clap::Parser;
        let read = |args: &[&str]| {
            crate::Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()))
                .expect("the command is read")
                .command
        };
        let crate::Command::Talks { limit, .. } = read(&["talks"]) else {
            panic!("`talks` is not the command of the list of talks");
        };
        assert_eq!(limit, 20);
        let crate::Command::Talk { limit, .. } = read(&["talk", "7"]) else {
            panic!("`talk` is not the command of one talk");
        };
        assert_eq!(limit, 20);
        let parsed = |args: &[&str]| crate::Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()));
        for args in [
            &["talks", "--limit", "100"][..],
            &["talks", "--limit", "0"],
            &["talk", "7", "--limit", "100"],
            &["talk", "7", "--limit", "0"],
        ] {
            assert!(parsed(args).is_ok(), "{args:?} is refused");
        }
        assert!(parsed(&["talks", "--limit", "101"]).is_err());
        assert!(parsed(&["talk", "7", "--limit", "101"]).is_err());
    }

    // A message of a talk longer than the bound is cut, says so, and gives the command that reads it whole; `--whole`
    // gives it whole, and a shorter one is as it was.
    #[test]
    fn a_long_message_of_a_talk_is_cut_with_the_command_that_gives_it_whole() {
        let mut page = talk_of(2);
        page.messages[0].text = "z".repeat(5_000);
        let said = talk_said(&asked(&page, None, 20), None, 20, false);
        assert!(
            !said.contains(&"z".repeat(TALK_MESSAGE + 1)),
            "{} characters",
            said.chars().count()
        );
        assert!(said.contains(&"z".repeat(TALK_MESSAGE)));
        assert!(
            said.contains(
                "(cut: 2000 of 5000 characters; the whole message: `wf-agents talk 7 --from 1 --limit 1 --whole`)"
            ),
            "{said}"
        );
        let whole = talk_said(&asked(&page, Some(1), 1), Some(1), 1, true);
        assert!(whole.contains(&"z".repeat(5_000)), "{whole}");
        assert!(!whole.contains("(cut:"), "{whole}");
        assert!(said.contains("Words 2.\n  More words."), "{said}");
    }
}
