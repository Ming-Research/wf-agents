//! The commands on the messages between the overseer and a project's architect: `overseer-messages`, which reads them,
//! and `tell`, by which the overseer tells the architect something. The overseer is the session outside the engine that
//! does for the projects' architects what they cannot.

use std::net::SocketAddr;

use hyper::Method;
use service::Actor;
use web::overseer_messages::{NewOverseerWords, OverseerMessage, OverseerMessagesPage, OverseerWordsAdded, Side};

use super::said::{utc, who};
use super::talks::TALK_MESSAGE;
use super::{encoded, send, work_number};

/// The project's messages with the overseer: the page of them the command asks for, read as one page from the engine,
/// which never gives them whole.
pub(super) async fn ask_messages(
    address: SocketAddr,
    project: String,
    from: Option<u64>,
    limit: usize,
    whole: bool,
) -> Result<String, String> {
    let page: OverseerMessagesPage = send(address, Method::GET, &page_path(&project, from, limit), None::<&()>).await?;
    Ok(messages_said(&page, from, limit, whole))
}

/// The page of the project's messages the command asks for: its latest `limit` messages, or, from a message on, the
/// `limit` messages that end `limit` after it, the messages being numbered from one with no gap; those of them before
/// that message, where the messages end sooner, are left out as they are said.
fn page_path(project: &str, from: Option<u64>, limit: usize) -> String {
    let count = limit as u64;
    let path = format!("/api/v1/projects/{}/overseer-messages", encoded(project));
    match from {
        // A message numbered 0 is none: from it is from the first.
        Some(from) => format!("{path}?before={}&count={count}", from.max(1).saturating_add(count)),
        None => format!("{path}?count={count}"),
    }
}

/// The overseer tells the project's architect these words, as having read the project's messages up to `after`.
pub(super) async fn ask_tell(address: SocketAddr, project: String, after: u64, text: String) -> Result<String, String> {
    let asked = NewOverseerWords { after, text };
    let path = format!("/api/v1/projects/{}/overseer-messages", encoded(&project));
    let added: OverseerWordsAdded = send(address, Method::POST, &path, Some(&asked)).await?;
    Ok(told_said(&project, after, &added))
}

/// What `tell` says of the words it added: that they were told, and how many requests of the architect stand unread
/// after what the teller had read, with the command that reads them.
fn told_said(project: &str, after: u64, added: &OverseerWordsAdded) -> String {
    let told = format!(
        "Told the architect of {project}, as message {} of its messages with the overseer.",
        added.n
    );
    match added.unread {
        Some(0) => told,
        Some(unread) => format!(
            "{told} {unread} of the architect's requests after message {after} are unread, which these words do not \
             answer: wf-agents overseer-messages {project} --from {}",
            after.saturating_add(1)
        ),
        None => format!("{told} Whether it has requests you have not read could not be told."),
    }
}

/// How many messages, in words.
fn messages_of(count: u64) -> String {
    match count {
        1 => "1 message".to_string(),
        n => format!("{n} messages"),
    }
}

/// Who said a message: the architect, with the work, run and call that asked; or the overseer, with who said its words
/// and the latest message it had read.
fn said_by(message: &OverseerMessage) -> String {
    match (message.side, &message.by, message.after) {
        (Side::Architect, Actor::Architect { work, run, call, .. }, _) => {
            format!("the architect, {} run {} call {}", work_number(*work), run.0, call.0)
        }
        (Side::Architect, by, _) => format!("the architect, made by {}", who(Some(by))),
        (Side::Overseer, by, Some(after)) => format!("the overseer, by {}, read up to {after}", who(Some(by))),
        (Side::Overseer, by, None) => format!("the overseer, by {}, read up to no message", who(Some(by))),
    }
}

/// A project's messages with the overseer, from the page of them the engine gave for what was asked: from the one named
/// on, or the latest `limit`, the oldest first, each with its number, who said it, when, whether it is answered, and
/// its text indented, at most [`TALK_MESSAGE`] characters of it unless `whole`, with where the whole is where some is
/// left out; and what is left out, with the command that gives it, as the latest number says.
fn messages_said(page: &OverseerMessagesPage, from: Option<u64>, limit: usize, whole: bool) -> String {
    let project = &page.project;
    let head = format!("The messages between the overseer and the architect of {project}:");
    let latest = page.latest;
    if latest == 0 {
        return format!("{head} none yet.");
    }
    // The page holds the latest messages below what was asked for, the latest first: those before the message named
    // are left out, and so is any past the limit.
    let mut held: Vec<&OverseerMessage> = (page.messages.iter())
        .filter(|m| from.is_none_or(|from| m.n >= from))
        .collect();
    held.reverse();
    let shown = &held[held.len().saturating_sub(limit)..];
    let mut lines = vec![format!(
        "{head} {}; the overseer has read up to message {}.",
        messages_of(latest),
        page.read
    )];
    let earlier = match shown.first() {
        Some(first) => first.n - 1,
        // default: where nothing is shown, every message before the one named is earlier, or every one where none is.
        None => from.map_or(latest, |from| from.saturating_sub(1).min(latest)),
    };
    if earlier > 0 {
        lines.push(format!(
            "{} earlier, left out: wf-agents overseer-messages {project} --from 1",
            messages_of(earlier)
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
        let answered = match (message.side, message.answered) {
            (Side::Overseer, _) => "",
            (Side::Architect, true) => ", answered",
            (Side::Architect, false) => ", not answered",
        };
        lines.push(format!(
            "Message {}, {}, {}{answered}:",
            message.n,
            said_by(message),
            utc(message.at)
        ));
        let text = message.text.trim();
        let length = text.chars().count();
        if whole || length <= TALK_MESSAGE {
            lines.extend(text.lines().map(|line| format!("  {line}")));
        } else {
            let kept: String = text.chars().take(TALK_MESSAGE).collect();
            lines.extend(kept.lines().map(|line| format!("  {line}")));
            lines.push(format!(
                "  … (cut: {TALK_MESSAGE} of {length} characters; the whole message: \
                 `wf-agents overseer-messages {project} --from {} --limit 1 --whole`)",
                message.n
            ));
        }
    }
    if let Some(last) = shown.last()
        && last.n < latest
    {
        lines.push(format!(
            "{} later, left out: wf-agents overseer-messages {project} --from {}",
            messages_of(latest - last.n),
            last.n + 1
        ));
    }
    // The words answer what they say they read: the hint names the latest message shown, so that a request left out of
    // the page is not answered unread. Where messages past what the overseer read come before those shown, as where
    // the latest twenty are shown, some may be requests not answered: the hint says how to read them, and answers none.
    let unread_left_out = match shown.first() {
        Some(first) => first.n > page.read + 1,
        None => latest > page.read,
    };
    let from = page.read + 1;
    match shown.last().map(|last| last.n) {
        _ if unread_left_out => lines.push(format!(
            "Messages from {from} on, past what the overseer read, are not all shown, and may hold requests not \
             answered: `wf-agents overseer-messages {project} --from {from}` reads them before any answer."
        )),
        Some(n) if n == latest => lines.push(format!(
            "The latest message is {latest}: `wf-agents tell {project} --after {latest} --text TEXT` tells the \
             architect something as having read up to it."
        )),
        Some(n) => lines.push(format!(
            "The latest message shown is {n} of {latest}: `wf-agents tell {project} --after {n} --text TEXT` tells the \
             architect something as having read up to it; read the later ones before answering them."
        )),
        None => lines.push(format!(
            "No message is shown: read them before `wf-agents tell {project} --after N --text TEXT` answers any."
        )),
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request of the architect of `wf`, made by W3's run 5 call `n` at this time.
    fn request(n: u64, at: u64, text: &str, answered: bool) -> OverseerMessage {
        OverseerMessage {
            n,
            at,
            side: Side::Architect,
            by: serde_json::from_value(serde_json::json!({
                "Architect": { "project": "wf", "work": 3, "run": 5, "call": n }
            }))
            .expect("an architect's actor reads"),
            after: None,
            text: text.to_string(),
            answered,
        }
    }

    /// The overseer's words, said by the session `overseer` as having read up to `after`.
    fn words(n: u64, at: u64, after: u64, text: &str) -> OverseerMessage {
        OverseerMessage {
            n,
            at,
            side: Side::Overseer,
            by: Actor::Session("overseer".to_string()),
            after: Some(after),
            text: text.to_string(),
            answered: true,
        }
    }

    // The messages are said the oldest first, each with who said it (the architect's work, run and call, or the
    // overseer's session and how far it read), when, whether a request is answered, and its words; then how to tell the
    // architect something as having read the latest. Fails where a message is said out of order, a request's answer is
    // not said, or the command that answers is missing.
    #[test]
    fn the_messages_are_said_oldest_first_with_who_said_each_and_the_command_that_answers() {
        let page = OverseerMessagesPage {
            project: "wf".to_string(),
            latest: 3,
            read: 1,
            messages: vec![
                request(3, 3_000, "Raise the limit.", false),
                words(2, 2_000, 1, "Installed."),
                request(1, 1_000, "Install the linker.", true),
            ],
        };
        assert_eq!(
            messages_said(&page, None, 20, false),
            "The messages between the overseer and the architect of wf: 3 messages; the overseer has read up to \
             message 1.\n\
             Message 1, the architect, W3 run 5 call 1, 1970-01-01 00:00 UTC, answered:\n  Install the linker.\n\
             Message 2, the overseer, by the session overseer, read up to 1, 1970-01-01 00:00 UTC:\n  Installed.\n\
             Message 3, the architect, W3 run 5 call 3, 1970-01-01 00:00 UTC, not answered:\n  Raise the limit.\n\
             The latest message is 3: `wf-agents tell wf --after 3 --text TEXT` tells the architect something as \
             having read up to it."
        );
    }

    // A message past the bound is cut there, saying how long it is and the command that gives it whole; asked whole,
    // it is given whole. A page that holds fewer than the project has says how many earlier are left out and how to get
    // them. Fails where a long message is given whole unasked, or what is left out is not said.
    #[test]
    fn a_long_message_is_cut_with_the_command_for_the_whole_and_what_is_left_out_is_said() {
        let long = "a".repeat(TALK_MESSAGE + 5);
        let page = OverseerMessagesPage {
            project: "wf".to_string(),
            latest: 4,
            read: 0,
            messages: vec![request(4, 4_000, &long, false)],
        };
        let said = messages_said(&page, None, 1, false);
        assert!(
            said.contains("3 messages earlier, left out: wf-agents overseer-messages wf --from 1"),
            "{said}"
        );
        assert!(
            said.contains(&format!(
                "(cut: {TALK_MESSAGE} of {} characters; the whole message: `wf-agents overseer-messages wf --from 4 \
                 --limit 1 --whole`)",
                TALK_MESSAGE + 5
            )),
            "{said}"
        );
        assert!(!said.contains(&long), "the whole message was given unasked");
        assert!(
            messages_said(&page, None, 1, true).contains(&long),
            "the whole message was not given"
        );
        let none = OverseerMessagesPage {
            project: "wf".to_string(),
            latest: 0,
            read: 0,
            messages: Vec::new(),
        };
        assert_eq!(
            messages_said(&none, None, 20, false),
            "The messages between the overseer and the architect of wf: none yet."
        );
    }

    // Where later messages are left out of what is shown, the command that answers names the latest message shown, so
    // that requests left out are not answered unread. Fails where it names the latest of all.
    #[test]
    fn the_command_that_answers_names_the_latest_message_shown_where_later_ones_are_left_out() {
        let page = OverseerMessagesPage {
            project: "wf".to_string(),
            latest: 3,
            read: 0,
            messages: vec![request(1, 1_000, "Install the linker.", false)],
        };
        let said = messages_said(&page, Some(1), 1, false);
        assert!(
            said.contains("2 messages later, left out: wf-agents overseer-messages wf --from 2"),
            "{said}"
        );
        assert!(
            said.ends_with(
                "The latest message shown is 1 of 3: `wf-agents tell wf --after 1 --text TEXT` tells the architect \
                 something as having read up to it; read the later ones before answering them."
            ),
            "{said}"
        );
        assert!(!said.contains("--after 3"), "{said}");
    }

    // Where the page leaves out messages past what the overseer read, before those it shows, as the latest twenty
    // leave out requests made before them, the closing words say they may hold requests not answered and how to read
    // them, and give no command that would answer them unread. Fails where they give `--after` the latest.
    #[test]
    fn requests_not_answered_before_the_messages_shown_are_said_left_out_with_how_to_read_them() {
        let page = OverseerMessagesPage {
            project: "wf".to_string(),
            latest: 25,
            read: 2,
            messages: (6..=25).rev().map(|n| request(n, n * 1_000, "Ask.", false)).collect(),
        };
        let said = messages_said(&page, None, 20, false);
        assert!(
            said.ends_with(
                "Messages from 3 on, past what the overseer read, are not all shown, and may hold requests not \
                 answered: `wf-agents overseer-messages wf --from 3` reads them before any answer."
            ),
            "{said}"
        );
        assert!(!said.contains("--after 25"), "{said}");
    }

    // The overseer's words say how far it had read, and the command has no default for it; the messages are given
    // twenty where no limit is asked, and never more than a hundred, what one page holds. Fails where `tell` takes no
    // `--after`, or the reading command has another default or takes a limit past a hundred.
    #[test]
    fn tell_says_how_far_it_read_and_the_messages_are_given_twenty_at_most_a_hundred() {
        use clap::Parser;
        let read = |args: &[&str]| crate::Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()));
        assert!(read(&["tell", "wf", "--after", "0", "--text", "Hi."]).is_ok());
        assert!(read(&["tell", "wf", "--text", "Hi."]).is_err());
        let Ok(crate::Cli {
            command: crate::Command::OverseerMessages { limit, .. },
        }) = read(&["overseer-messages", "wf"])
        else {
            panic!("the reading command is not read");
        };
        assert_eq!(limit, 20);
        assert!(read(&["overseer-messages", "wf", "--limit", "100"]).is_ok());
        assert!(read(&["overseer-messages", "wf", "--limit", "101"]).is_err());
    }

    // The page asked of the engine is the latest `limit`, or the `limit` from a message on, with the project's name as
    // a path carries it. Fails where a page past the one named is asked, or a name is not encoded.
    #[test]
    fn the_page_asked_is_the_latest_or_from_a_message_with_the_project_encoded() {
        assert_eq!(
            page_path("wf", None, 20),
            "/api/v1/projects/wf/overseer-messages?count=20"
        );
        assert_eq!(
            page_path("a b", Some(3), 5),
            "/api/v1/projects/a%20b/overseer-messages?before=8&count=5"
        );
    }

    // `tell` says how many requests of the architect stand unread after what the teller had read, with the command that
    // reads them from the next message, and nothing of it where none do. Fails where the count or the command is left
    // out or wrong.
    #[test]
    fn what_tell_says_names_the_unread_requests_and_the_command_that_reads_them() {
        let said = |unread| told_said("wf", 7, &OverseerWordsAdded { n: 12, unread });
        assert_eq!(
            said(Some(0)),
            "Told the architect of wf, as message 12 of its messages with the overseer."
        );
        assert_eq!(
            said(Some(2)),
            "Told the architect of wf, as message 12 of its messages with the overseer. 2 of the architect's requests \
             after message 7 are unread, which these words do not answer: wf-agents overseer-messages wf --from 8"
        );
    }
}
