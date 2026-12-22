//! `fork`: a question put to a fork of the session of a round, and the words that say what it answered.

use std::net::SocketAddr;

use hyper::Method;
use web::works::{ForkAsked, ForkCacheState, ForkInstead, ForkLaterPage, ForkPage, ForkPreviewPage};

use super::{encoded, send};

/// Asks a fork of the session of a round.
pub(super) async fn ask_fork(
    address: SocketAddr,
    work: u64,
    run: u64,
    round: Option<usize>,
    (question, into): (String, String),
) -> Result<String, String> {
    let path = format!("/api/v1/works/{work}/runs/{run}/forks");
    let asked = ForkAsked {
        round,
        question,
        into,
        paged_later_rounds: true,
    };
    let page: ForkPage = send(address, Method::POST, &path, Some(&asked))
        .await
        .map_err(fork_refusal)?;
    Ok(forked_said(&page, address.port()))
}

/// Asks what a fork of a round would find, which asks no fork and costs nothing.
pub(super) async fn ask_preview(
    address: SocketAddr,
    work: u64,
    run: u64,
    round: Option<usize>,
) -> Result<String, String> {
    let mut path = format!("/api/v1/works/{work}/runs/{run}/forks");
    if let Some(round) = round {
        path.push_str(&format!("?round={round}"));
    }
    let page: ForkPreviewPage = send::<_, ()>(address, Method::GET, &path, None).await?;
    Ok(previewed_said(&page))
}

/// What a fork would find, in words, saying which facts are not known.
pub fn previewed_said(page: &ForkPreviewPage) -> String {
    let mut out = format!("Round {} of run {} can be forked.\n", page.round, page.run);
    match page.held {
        Some(held) => out.push_str(&format!("Its session held {held} tokens.\n")),
        None => out.push_str("What its session held is not known.\n"),
    }
    out.push_str(&match &page.cache {
        ForkCacheState::Alive => "The cache still holds it.\n".to_string(),
        ForkCacheState::Expired { minutes } => format!("The cache let it go {minutes} minutes ago.\n"),
        ForkCacheState::Removed { account } => format!(
            "A fork would run under another account, as `{account}` was removed, and the cache is kept by account.\n"
        ),
        ForkCacheState::AtLimit { account } => format!(
            "A fork would run under another account, as `{account}` is at its usage limit, and the cache is kept by \
             account.\n"
        ),
        ForkCacheState::Pinned { account } => format!(
            "A fork would run under another account than `{account}`, as the item is pinned to another, and the cache is \
             kept by account.\n"
        ),
        ForkCacheState::Unknown => "Whether the cache still holds it is not known.\n".to_string(),
    });
    let dollars = |micros: u64| format!("{:.4}", micros as f64 / 1e6);
    out.push_str(&match page.estimate_usd_micros {
        Some((low, high)) if low == high => format!("A fork may cost ${}, plus its answer.\n", dollars(high)),
        Some((low, high)) => format!(
            "A fork may cost ${} to ${}, plus its answer.\n",
            dollars(low),
            dollars(high)
        ),
        None => "What a fork may cost is not known.\n".to_string(),
    });
    out.push_str(&format!("`--into` may name: {}.\n", page.blocks.join(", ")));
    out.push_str("A fork does not hold the results of what the round asked the engine for.\n");
    out
}

fn fork_refusal(why: String) -> String {
    if why.starts_with("The fork asked cannot be read: unknown field `pagedLaterRounds`") {
        "The engine does not support paging omitted rounds. Upgrade the engine before asking the fork again."
            .to_string()
    } else {
        why
    }
}

/// Reads a page of omitted rounds without asking the fork again.
pub(super) async fn ask_later(address: SocketAddr, mark: &str) -> Result<String, String> {
    let path = format!("/api/v1/fork-later/{}", encoded(mark));
    let later: ForkLaterPage = send::<_, ()>(address, Method::GET, &path, None).await?;
    Ok(later_said(&later, address.port()))
}

/// The most of each field of a fork's return that is said, in characters: the whole is kept on the engine's machine, in
/// the file the words name.
const FORK_FIELD: usize = 4_000;

/// What a fork answered, in words: each field of its return that holds something, by its key, each cut at
/// [`FORK_FIELD`] characters, saying where it is kept whole; else what its program said; then what it cost; that the
/// program compacted the session before the fork's first call, and that its first request held under half of what the
/// round ended with ([`driver::cache::began_short`]), each where it holds; the share of the session its first request
/// read from the cache, with how long its cache had expired where it read under half of it ([`driver::cache::missed`])
/// and the cache had; where the session went on past the round asked of, that the fork began at that round's end; and
/// where the account the session ran under was removed, or it ran under none, that the fork ran under the account in
/// use instead.
pub fn forked_said(page: &ForkPage, port: u16) -> String {
    let mut out = String::new();
    let cut = |text: &str| -> String {
        match text.chars().count() > FORK_FIELD {
            true => format!(
                "{}… (cut; whole in {})",
                text.chars().take(FORK_FIELD).collect::<String>(),
                page.kept
            ),
            false => text.to_string(),
        }
    };
    // default: an answer that is no JSON gives no fields, and the fork's own text is said instead.
    let answer: Option<serde_json::Value> = page.answer.as_deref().and_then(|a| serde_json::from_str(a).ok());
    let mut fields = Vec::new();
    if let Some(answer) = &answer {
        gather("", answer, &mut fields);
    }
    let usable = service::fork_written(page.answer.as_deref(), &page.into).is_some();
    match fields.is_empty() {
        true => out.push_str(&format!("The fork said:\n{}\n", cut(page.text.trim()))),
        false => {
            for (key, text) in fields {
                out.push_str(&format!("{key}:\n{}\n", cut(&text)));
            }
        }
    }
    if !usable {
        out.push_str(&format!("\nThe fork gave no usable answer in `{}`.\n", page.into));
    }
    out.push_str(&format!("\nIt cost ${:.4}.\n", page.usd_micros as f64 / 1e6));
    if page.left > 0 {
        let processes = if page.left == 1 { "process" } else { "processes" };
        out.push_str(&format!(
            "Its program left {} {processes} running in its group as it ended, which were stopped.\n",
            page.left
        ));
    }
    // What was measured of how the fork began, each said where it holds and with no cause beside it.
    if page.compacted_first {
        out.push_str(
            "The program compacted the session before the fork's first call, so the fork answered from a summary of \
             what the round held.\n",
        );
    }
    if let (Some(first), Some(held)) = (page.first_context, page.held)
        && driver::cache::began_short(first, held)
    {
        out.push_str(&format!(
            "Its first request held {first} of the {held} tokens the round ended with, under half: the fork did not \
             hold what the round held, and its answer may not be what the round would give.\n"
        ));
    }
    let share = match (page.read, page.first_context, page.held) {
        (Some(read), Some(_), Some(held)) if held > 0 => Some((read.min(held) * 100 / held, read, held)),
        _ => None,
    };
    match (share, page.expired) {
        (Some((share, read, held)), Some(minutes)) if driver::cache::missed(read, held) => out.push_str(&format!(
            "Its first request read only {share}% of the session from the cache ({read} of the {held} tokens it held): the \
             session's cache had expired {minutes} minutes before.\n"
        )),
        (Some((share, read, held)), _) => out.push_str(&format!(
            "Its first request read {share}% of the session from the cache ({read} of the {held} tokens it held).\n"
        )),
        (None, _) => out.push_str(
            "What its first request held or read from the cache, or what the session held, is not known.\n",
        ),
    }
    out.push_str(&later_said(&page.omitted, port));
    let ran = &page.account;
    match &page.instead {
        Some(ForkInstead::Removed { account }) => out.push_str(&format!(
            "The session ran under the account {account}, which was removed: the fork ran under the account in use, \
             {ran}, whose cache holds nothing of the session.\n"
        )),
        Some(ForkInstead::NoAccount) => out.push_str(&format!(
            "The session ran under no account: the fork ran under the account in use, {ran}, whose cache holds \
             nothing of the session.\n"
        )),
        Some(ForkInstead::AtLimit { account }) => out.push_str(&format!(
            "The session ran under the account {account}, which is at its usage limit: the fork ran under the account \
             in use, {ran}, whose cache holds nothing of the session.\n"
        )),
        None => {}
    }
    let kept = if usable { "answer" } else { "output" };
    out.push_str(&format!("The {kept} is kept in {}.\n", page.kept));
    out
}

fn later_said(page: &ForkLaterPage, port: u16) -> String {
    if page.rounds.is_empty() {
        return String::new();
    }
    let rounds: Vec<_> = page
        .rounds
        .iter()
        .map(|(run, round)| format!("run {run} round {round}"))
        .collect();
    let (run, round) = page.round;
    let mut said = format!(
        "It began at the end of run {run} round {round}, the session's later rounds left out: {}.\n",
        rounds.join(", ")
    );
    if let Some(next) = &page.next {
        let noun = if page.remaining == 1 { "round" } else { "rounds" };
        said.push_str(&format!(
            "{} more {noun}. Continue with `wf-agents fork-later {next} --port {port}`.\n",
            page.remaining
        ));
    }
    said
}

/// Each field of a return that holds text, by its key, its path through the return joined by dots.
fn gather(at: &str, value: &serde_json::Value, out: &mut Vec<(String, String)>) {
    let key = |k: &str| {
        if at.is_empty() {
            k.to_string()
        } else {
            format!("{at}.{k}")
        }
    };
    match value {
        serde_json::Value::Object(map) => map.iter().for_each(|(k, v)| gather(&key(k), v, out)),
        serde_json::Value::Array(items) => {
            let texts: Vec<String> = items.iter().filter_map(|i| i.as_str().map(str::to_string)).collect();
            if texts.len() == items.len() && !texts.is_empty() {
                out.push((at.to_string(), texts.join("\n")));
            } else {
                items
                    .iter()
                    .enumerate()
                    .for_each(|(n, v)| gather(&key(&(n + 1).to_string()), v, out));
            }
        }
        serde_json::Value::String(text) if !text.trim().is_empty() => out.push((at.to_string(), text.clone())),
        serde_json::Value::Bool(_) | serde_json::Value::Number(_) => out.push((at.to_string(), value.to_string())),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forked_said(page: &ForkPage) -> String {
        super::forked_said(page, 7470)
    }

    fn page() -> ForkPage {
        ForkPage {
            into: "found".to_string(),
            answer: Some(
                r#"{"outcome":{"dealt_with":[],"observations":["Read two ways."],"outputs":{"found":"Two ways."}}}"#
                    .to_string(),
            ),
            text: String::new(),
            usd_micros: 41_000,
            read: Some(9_000),
            first_context: Some(10_000),
            compacted_first: false,
            held: Some(10_000),
            expired: None,
            omitted: ForkLaterPage {
                round: (7, 1),
                rounds: Vec::new(),
                remaining: 0,
                next: None,
            },
            kept: "/k/7-1.fork.1.answer".to_string(),
            account: "work".to_string(),
            instead: None,
            left: 0,
        }
    }

    #[test]
    fn a_forks_answer_is_said_field_by_field_with_its_cost_and_the_share_of_the_session_read_from_the_cache() {
        assert_eq!(
            forked_said(&page()),
            "outcome.observations:\nRead two ways.\noutcome.outputs.found:\nTwo ways.\n\nIt cost $0.0410.\nIts first \
             request read 90% of the session from the cache (9000 of the 10000 tokens it held).\nThe answer is kept in \
             /k/7-1.fork.1.answer.\n"
        );
        // A low share of the session read from the cache claims no cause: the cache may have expired.
        let under = ForkPage {
            read: Some(3_000),
            ..page()
        };
        let said_under = forked_said(&under);
        assert!(
            said_under.contains(
                "Its first request read 30% of the session from the cache (3000 of the 10000 tokens it held).\n"
            ),
            "{said_under}"
        );
        assert!(
            !said_under.contains("did not begin") && !said_under.contains("under half"),
            "{said_under}"
        );
        // The one test of a low share: under half. A fork that read 60% read the session, one that read 40% read little
        // of it, and half is not under; none says why.
        let said = |read| {
            forked_said(&ForkPage {
                read: Some(read),
                ..page()
            })
        };
        assert!(said(6_000).contains("Its first request read 60% of the session from the cache"));
        assert!(said(4_000).contains("Its first request read 40% of the session from the cache"));
        assert!(said(5_000).contains("Its first request read 50% of the session from the cache"));
        let expired = ForkPage {
            read: Some(0),
            expired: Some(42),
            ..page()
        };
        assert!(forked_said(&expired).contains("the session's cache had expired 42 minutes before."));
        let unknown = ForkPage { held: None, ..page() };
        assert!(
            forked_said(&unknown).contains(
                "What its first request held or read from the cache, or what the session held, is not known."
            )
        );
        // A page from an engine that told no first prompt is no page of a first prompt that held enough.
        let older = ForkPage {
            first_context: None,
            ..page()
        };
        assert!(forked_said(&older).contains("is not known."));
        let removed = ForkPage {
            instead: Some(ForkInstead::Removed {
                account: "home".to_string(),
            }),
            ..page()
        };
        assert!(forked_said(&removed).contains(
            "The session ran under the account home, which was removed: the fork ran under the account in use, work"
        ));
        let none = ForkPage {
            instead: Some(ForkInstead::NoAccount),
            ..page()
        };
        assert!(
            forked_said(&none)
                .contains("The session ran under no account: the fork ran under the account in use, work, whose cache")
        );
        let limited = ForkPage {
            instead: Some(ForkInstead::AtLimit {
                account: "home".to_string(),
            }),
            ..page()
        };
        assert!(forked_said(&limited).contains(
            "The session ran under the account home, which is at its usage limit: the fork ran under the account in \
             use, work"
        ));
        assert!(!forked_said(&page()).contains("the fork ran under the account in use"));
        // What its program left running, stopped as it ended, is said with its cost, and nothing where it left none.
        let left = ForkPage { left: 2, ..page() };
        assert!(forked_said(&left).contains(
            "It cost $0.0410.\nIts program left 2 processes running in its group as it ended, which were stopped.\n"
        ));
        assert!(!forked_said(&page()).contains("running in its group"));
    }

    // What was measured of how a fork began is said where it holds, with no cause beside a low share of the cache: that
    // the program compacted the session before the fork's first call, and that the first request held under half of what
    // its round ended with. A fork that held what its round held and read none of it from the cache says only the share.
    // Fails where either is said where it does not hold, is not said where it holds, or a cache that had not expired is
    // told as a fork that began otherwise.
    #[test]
    fn a_fork_is_said_to_have_compacted_or_held_under_half_of_its_round_only_where_it_did() {
        let compacted =
            "The program compacted the session before the fork's first call, so the fork answered from a summary";
        let under =
            |first: u64| format!("Its first request held {first} of the 10000 tokens the round ended with, under half");
        let said = |first_context: u64, compacted_first: bool| {
            forked_said(&ForkPage {
                read: Some(0),
                first_context: Some(first_context),
                compacted_first,
                ..page()
            })
        };
        // None of the three that is a fault: a first prompt that held what the round held, whatever the cache read.
        let plain = said(10_100, false);
        assert!(!plain.contains(compacted) && !plain.contains("under half"), "{plain}");
        assert!(
            plain.contains("Its first request read 0% of the session from the cache (0 of the 10000 tokens it held)."),
            "{plain}"
        );
        // Under half of what the round ended with.
        let short = said(700, false);
        assert!(short.contains(&under(700)), "{short}");
        assert!(!short.contains(compacted), "{short}");
        // At half, a first prompt is not under it.
        assert!(!said(5_000, false).contains("under half"));
        // Compacted before the first call, with the first prompt as long as before.
        let summary = said(10_100, true);
        assert!(summary.contains(compacted), "{summary}");
        assert!(!summary.contains("under half"), "{summary}");
        // Both, in that order, before what the cache read.
        let both = said(700, true);
        let at = |what: &str| both.find(what).unwrap_or(usize::MAX);
        assert!(
            at(compacted) < at(&under(700)) && at(&under(700)) < at("Its first request read"),
            "{both}"
        );
        // The round's context not known: no first prompt is judged short.
        let unknown = forked_said(&ForkPage {
            held: None,
            first_context: Some(1),
            ..page()
        });
        assert!(!unknown.contains("under half"), "{unknown}");
    }

    // The notice says when no usable answer was given, after showing any fields the fork wrote. Blank text, another
    // block, or a value other than text cannot answer the question.
    #[test]
    fn a_fork_that_wrote_nothing_in_the_block_it_was_asked_for_is_said_to_have_written_nothing() {
        let said = |answer: Option<&str>| {
            forked_said(&ForkPage {
                answer: answer.map(str::to_string),
                ..page()
            })
        };
        let nothing = "The fork gave no usable answer in `found`.";
        assert!(!said(None).is_empty() && said(None).contains(nothing));
        assert!(!forked_said(&page()).contains(nothing));
        for outputs in [
            r#"{}"#,
            r#"{"found":"  "}"#,
            r#"{"found":3}"#,
            r#"{"notes":"Elsewhere."}"#,
        ] {
            let answer = format!(r#"{{"outcome":{{"dealt_with":[],"observations":["Read."],"outputs":{outputs}}}}}"#);
            let said = said(Some(&answer));
            assert!(said.contains(&format!("\n{nothing}\n")), "{outputs}: {said}");
        }
    }

    // A return with both kinds can hold text in the requested block, but it gives no usable answer.
    #[test]
    fn a_fork_returning_both_kinds_shows_its_fields_and_cost_but_has_no_usable_answer() {
        let mut page = page();
        page.answer = Some(r#"{"outcome":{"outputs":{"found":"Mixed text."}},"tools":{"query":[]}}"#.to_string());
        let said = forked_said(&page);
        assert!(said.contains("The fork gave no usable answer in `found`."), "{said}");
        assert!(said.contains("outcome.outputs.found:\nMixed text."), "{said}");
        assert!(said.contains("It cost $0.0410."), "{said}");
        assert!(
            said.contains(&format!("The output is kept in {}.", page.kept)),
            "{said}"
        );
    }

    #[test]
    fn a_long_field_is_cut_saying_where_it_is_whole_and_the_later_rounds_the_fork_left_out_are_named() {
        let mut omitted = page().omitted;
        omitted.rounds = vec![(8, 1), (8, 2)];
        let long = ForkPage {
            answer: Some(serde_json::json!({ "outcome": { "observations": ["x".repeat(5_000)] } }).to_string()),
            omitted,
            ..page()
        };
        let said = forked_said(&long);
        assert!(
            said.contains(&format!(
                "{}… (cut; whole in /k/7-1.fork.1.answer)",
                "x".repeat(FORK_FIELD)
            )),
            "{said}"
        );
        assert!(
            said.contains(
                "It began at the end of run 7 round 1, the session's later rounds left out: run 8 round 1, run 8 \
                 round 2."
            ),
            "{said}"
        );
        // No return: what the program said is said.
        let text = ForkPage {
            answer: None,
            text: "It said this.".to_string(),
            ..page()
        };
        assert!(forked_said(&text).starts_with("The fork said:\nIt said this.\n"));
    }

    #[test]
    fn omitted_rounds_name_the_remaining_count_and_the_port_until_the_last_page() {
        let mut first = page();
        assert!(later_said(&first.omitted, 7000).is_empty());
        first.omitted.rounds = (1..=20).map(|round| (8, round)).collect();
        assert!(!later_said(&first.omitted, 7000).contains("fork-later"));
        first.omitted.remaining = 21;
        first.omitted.next = Some("1-7-1-100-20".to_string());
        let said = super::forked_said(&first, 7000);
        assert!(said.contains("21 more rounds. Continue with `wf-agents fork-later 1-7-1-100-20 --port 7000`."));
        assert!(said.contains("run 8 round 20."));
        let second = ForkLaterPage {
            round: first.omitted.round,
            rounds: (21..=40).map(|round| (8, round)).collect(),
            remaining: 1,
            next: Some("1-7-1-100-40".to_string()),
        };
        assert!(
            later_said(&second, 7000)
                .contains("1 more round. Continue with `wf-agents fork-later 1-7-1-100-40 --port 7000`.")
        );
        let last = ForkLaterPage {
            rounds: vec![(8, 41)],
            remaining: 0,
            next: None,
            ..second
        };
        assert_eq!(
            later_said(&last, 7000),
            "It began at the end of run 7 round 1, the session's later rounds left out: run 8 round 41.\n"
        );
    }

    #[test]
    fn a_preview_is_said_with_what_is_not_known() {
        let page = ForkPreviewPage {
            run: 7,
            round: 2,
            held: Some(12_000),
            cache: ForkCacheState::Expired { minutes: 5 },
            estimate_usd_micros: Some((100_000, 200_000)),
            blocks: vec!["found".to_string(), "notes".to_string()],
        };
        assert_eq!(
            previewed_said(&page),
            "Round 2 of run 7 can be forked.\nIts session held 12000 tokens.\nThe cache let it go 5 minutes ago.\n\
             A fork may cost $0.1000 to $0.2000, plus its answer.\n`--into` may name: found, notes.\n\
             A fork does not hold the results of what the round asked the engine for.\n"
        );
        let unknown = previewed_said(&ForkPreviewPage {
            held: None,
            cache: ForkCacheState::Unknown,
            estimate_usd_micros: None,
            ..page
        });
        assert!(unknown.contains("What its session held is not known."), "{unknown}");
        assert!(
            unknown.contains("Whether the cache still holds it is not known."),
            "{unknown}"
        );
        assert!(unknown.contains("What a fork may cost is not known."), "{unknown}");
    }

    #[tokio::test]
    async fn the_cli_tells_the_user_to_upgrade_an_old_engine_without_asking_again() {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("a port is free");
        let address = listener.local_addr().expect("the port is known");
        let request = ask_fork(address, 3, 7, Some(1), ("Why?".to_string(), "found".to_string()));
        tokio::pin!(request);
        let refuse = async {
            let (stream, _) = listener.accept().await.expect("the CLI connects");
            let mut stream = BufReader::new(stream);
            let mut lines = String::new();
            loop {
                let before = lines.len();
                assert_ne!(stream.read_line(&mut lines).await.expect("the request header"), 0);
                if &lines[before..] == "\r\n" {
                    break;
                }
            }
            assert!(lines.starts_with("POST /api/v1/works/3/runs/7/forks HTTP/1.1\r\n"));
            let length = lines
                .lines()
                .find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    key.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().expect("the length"))
                })
                .expect("the client sends a length");
            let mut body = vec![0; length];
            stream.read_exact(&mut body).await.expect("the request body");
            let asked: serde_json::Value = serde_json::from_slice(&body).expect("the request is JSON");
            assert_eq!(asked["pagedLaterRounds"], true);
            let body = r#"{"error":"The fork asked cannot be read: unknown field `pagedLaterRounds`, expected one of `round`, `question`, `into` at line 1 column 62."}"#;
            let response = format!(
                "HTTP/1.1 400 Bad Request\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            stream
                .get_mut()
                .write_all(response.as_bytes())
                .await
                .expect("the old engine's reply");
        };
        tokio::select! {
            () = refuse => {},
            result = &mut request => panic!("the CLI returned before it read the refusal: {result:?}"),
        }
        tokio::select! {
            result = &mut request => assert_eq!(result.expect_err("the fork is refused"),
                "The engine does not support paging omitted rounds. Upgrade the engine before asking the fork again."),
            _ = listener.accept() => panic!("the CLI must send only the request the old engine refused"),
        }
    }
}
