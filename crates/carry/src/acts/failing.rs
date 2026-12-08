//! The kind of cause of an act of the engine's that failed. Where the host's answer tells it, or what the act found,
//! the act says it itself ([`Failed`]): a fault of the host's own or its limit on requests, and CI that never started,
//! only keep the act from running for now, and are waited out and tried again (a round of the act counts them toward no
//! pause); a refusal, a person's doing on what the work holds there and a fault of the configuration pause the work, with
//! why, for the owner. Where nothing tells it, as where a command gave no answer, a failure of the connection itself
//! only keeps the act from running for now as well: it is told by the shape of what git, `gh`, `curl` and the host say
//! where the host gave no answer, never by what the cause was, and is held and asked again after a wait where a look
//! at the act's own host finds it reached, or waited out with every work where the look finds it out of reach; any
//! other pauses the work, as one the act cannot get past. A failure said to be the network's by the act itself is
//! looked at the same way. An act of a host no network reaches, as the local repository, fails for no network.

use decide::run::Failure;
use decide::{Hindrance, Obstacle};
use service::PullUnasked;

use crate::host::Failed;

/// A failure of what a git command or `gh` gave no kind for: where its words are the network's, it only keeps the host
/// from doing what it was asked for now, and what asked is held and asked again after a wait; any other is as it is.
pub(crate) fn told_by_its_words(why: String) -> Failed {
    told(Failed::from(why))
}

/// A failure as [`told_by_its_words`] reads it, where it has no kind and is not held already: a failure that says what
/// it is is left as it is.
pub(crate) fn told(failed: Failed) -> Failed {
    if failed.kind.is_none() && network(&failed.why) {
        return Failed::held(failed.why, Obstacle::Network, None);
    }
    failed
}

/// A failure of the host to say whether a pull request is merged, as whoever asked is told it: one that only keeps the
/// host from answering for now (held, or in passing) carries what keeps it and when it may be asked again where the host
/// says, and any other carries none, as no wait mends it. A failure in passing says no more than that it passes, which
/// is a fault of the host's.
pub(crate) fn unasked(failed: Failed) -> PullUnasked {
    let hindrance = match failed.kind {
        Some(Failure::Held) => failed.hindrance,
        Some(Failure::Passing) => Some(Hindrance {
            obstacle: Obstacle::Fault,
            retry: None,
        }),
        _ => None,
    };
    PullUnasked {
        why: failed.why,
        hindrance,
    }
}

/// The kind of cause of a failed act, with what kept the host from it where that is [`Failure::Held`]: the one the act
/// said, or by the words it failed with, the act's host being looked at only where they are the connection's, or where
/// the act said the host was kept from it by the network (held by [`Obstacle::Network`]): where the look finds the host
/// out of reach, the cause is shared by every work, and is not one of this act's. Where it finds the host reached, a
/// failure of the connection that no act told is held as one the act told. `reached` looks, and gives none where the
/// host is reached by no network.
pub(crate) async fn kind(failed: &Failed, reached: impl AsyncFnOnce() -> Option<bool>) -> (Failure, Option<Hindrance>) {
    if let Some(kind) = failed.kind {
        if let Some(hindrance) = failed.hindrance
            && hindrance.obstacle == Obstacle::Network
            && reached().await == Some(false)
        {
            return (Failure::Offline, None);
        }
        return (kind, failed.hindrance.filter(|_| kind == Failure::Held));
    }
    if !network(&failed.why) {
        return (Failure::Other, None);
    }
    match reached().await {
        Some(true) => (
            Failure::Held,
            Some(Hindrance {
                obstacle: Obstacle::Network,
                retry: None,
            }),
        ),
        Some(false) => (Failure::Offline, None),
        None => (Failure::Other, None),
    }
}

/// Whether what an act failed with is a failure of the connection that passes by itself, as git, ssh, `gh`, `curl` and
/// a host word it. Three shapes tell it whatever the cause says ([`failed_to_connect`]): the host gave no answer.
/// Beside them, a connection refused, reset or closed, a host that does not resolve, a timeout, a server that fails and
/// the like, as ssh and a host say them. Words it does not know are not the network's, so that an act that fails for
/// any other cause (the configuration, a permission, a conflict) is not run again; nor are words that say the host
/// answered with a refusal (a 4xx), whatever else they say.
fn network(why: &str) -> bool {
    const SIGNS: &[&str] = &[
        "open failed",
        "administratively prohibited",
        "stdio forwarding failed",
        "could not resolve host",
        "name or service not known",
        "temporary failure in name resolution",
        "nodename nor servname provided",
        "connection reset",
        "connection refused",
        "connection closed",
        "connection abort",
        "failed to connect",
        "couldn't connect to server",
        "timed out",
        "network is unreachable",
        "network is down",
        "no route to host",
        "broken pipe",
        "remote end hung up",
        "unexpected disconnect",
        "early eof",
        "returned error: 5",
        "exchange_identification",
        "http 502",
        "http 503",
        "http 504",
        // As GitHub's command line says it, and the network library it is built on.
        "error connecting to",
        "check your internet connection",
        "i/o timeout",
        "no such host",
        "tls handshake timeout",
        // A command of git or `gh` the engine stopped for taking too long, as it stalled on the network.
        "did not end within",
    ];
    let lower = why.to_lowercase();
    // The host's own refusal is its answer whatever the words after it say: git ends a refused push with `the remote
    // end hung up unexpectedly`, which is a word of the connection's beside it.
    if answered_with_a_refusal(&lower) {
        return false;
    }
    failed_to_connect(why) || SIGNS.iter().any(|sign| lower.contains(sign))
}

/// The codes `curl` ends with where the connection failed, as its manual gives them (`man curl`, EXIT CODES): a proxy
/// or a host that does not resolve, a connection that cannot be made, a reply that is weird, empty or cut short, a
/// timeout, a handshake that failed, data that could not be sent or received, a connection that did not shut down, and
/// an HTTP/2, HTTP/3, QUIC or proxy handshake that broke. Any other code, one the manual does not give yet and those
/// of what is on the machine (a file it cannot read or write, no memory, a protocol, an engine or a cipher it lacks),
/// is not the connection's: the work is told of it.
const CURL_CONNECTION: &[u32] = &[5, 6, 7, 8, 16, 18, 28, 35, 52, 55, 56, 80, 92, 95, 96, 97];

/// Whether what an act failed with says the request got no answer from the host, by the shape of the words and not by
/// the cause they give: git says `unable to access '<web address>': <cause>` where it could not talk to the host, and
/// `RPC failed; <cause>` where the talk broke off; `gh`, built in Go, says `<Verb> "<address>": <cause>` where it got
/// no response; and `curl`, which the engine asks for the App's token and which ends well whatever the host's status,
/// says `curl: (<code>) <cause>` where it got none, the code being one of the connection's ([`CURL_CONNECTION`]). A
/// cause is not the connection's where it is about a certificate, which no wait mends.
fn failed_to_connect(why: &str) -> bool {
    const GO_VERBS: &[&str] = &["Get", "Post", "Put", "Patch", "Delete", "Head", "Options"];
    let mut causes: Vec<&str> = Vec::new();
    // git: the cause is what follows the address, to the end of the line. The address is a web address: git says the
    // same words of a file of the machine it cannot open (`warn_on_fopen_errors`), which is no failure to connect.
    for prefix in ["unable to access 'http://", "unable to access 'https://"] {
        for (at, found) in why.match_indices(prefix) {
            let rest = &why[at + found.len()..];
            causes.extend(rest.split_once("': ").map(|(_, cause)| line_of(cause)));
        }
    }
    for (at, found) in why.match_indices("RPC failed;") {
        causes.push(line_of(&why[at + found.len()..]));
    }
    // Go: a verb of an HTTP request, not the end of another word, and its address in quotes.
    for verb in GO_VERBS {
        for (at, _) in why.match_indices(&format!("{verb} \"http")) {
            let rest = &why[at + verb.len() + 2..];
            if starts_a_word(why, at)
                && let Some((_, cause)) = rest.split_once("\": ")
            {
                causes.push(line_of(cause));
            }
        }
    }
    // curl: its program name, not the end of another word, and the code it ends with.
    for (at, found) in why.match_indices("curl: (") {
        if starts_a_word(why, at)
            && let Some((code, cause)) = why[at + found.len()..].split_once(") ")
            && code.parse::<u32>().is_ok_and(|code| CURL_CONNECTION.contains(&code))
        {
            causes.push(line_of(cause));
        }
    }
    // `cert` is a certificate, and the CA cert `curl` says it cannot read.
    causes.iter().any(|cause| !cause.to_lowercase().contains("cert"))
}

/// Whether the text at this place in the words begins a word: what stands before it is not a letter or a digit.
fn starts_a_word(why: &str, at: usize) -> bool {
    why[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric())
}

/// The rest of the text up to the end of its line.
fn line_of(text: &str) -> &str {
    match text.split_once('\n') {
        Some((line, _)) => line,
        None => text,
    }
}

/// Whether words in lower case say the host answered with a status of the 4xx kind, as curl says it (`The requested URL
/// returned error: 403`) and as git said a failed RPC before it gave curl's words (`RPC failed; result=22, HTTP code =
/// 403`).
fn answered_with_a_refusal(lower: &str) -> bool {
    ["returned error: 4", "http code = 4"].iter().any(|marker| {
        (lower.match_indices(marker))
            .any(|(at, found)| lower[at + found.len()..].starts_with(|c: char| c.is_ascii_digit()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // A connection to the host that fails is the network's; a missing permission, an unknown branch, a fault of the
    // configuration and words it does not know are not, so that an act that fails for those is not run again.
    #[test]
    fn an_act_is_run_again_only_for_a_failure_the_network_gives() {
        assert!(network(
            "channel 0: open failed: administratively prohibited: open failed\nstdio forwarding failed\n\
             ssh_exchange_identification: Connection closed by remote host\nfatal: Could not read from remote repository."
        ));
        assert!(network(
            "ssh: Could not resolve hostname github.com: Name or service not known"
        ));
        assert!(network(
            "fatal: unable to access 'https://github.com/o/r/': Failed to connect to github.com port 443: Connection \
             timed out"
        ));
        assert!(network(
            "error: RPC failed; HTTP 502 curl 22 The requested URL returned error: 502"
        ));
        assert!(network("gh: HTTP 503: Service Unavailable"));
        assert!(network(
            "error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com"
        ));
        assert!(network(
            "Post \"https://api.github.com/graphql\": dial tcp: lookup api.github.com: no such host"
        ));
        assert!(network(
            "gh api GET repos/o/r/pulls did not end within 120 seconds, and was stopped"
        ));
        assert!(!network(
            "git@github.com: Permission denied (publickey).\nfatal: Could not read from remote repository."
        ));
        assert!(!network("fatal: couldn't find remote ref main"));
        assert!(!network(
            "GitHub did not merge the pull request: HTTP 405: At least 1 approving review is required"
        ));
        assert!(!network(""));
    }

    // A call whose command gave no kind and whose words are the network's only keeps the host from doing what it was
    // asked for now: it is held, and asked again. Any other words are as they were, with no kind and nothing held.
    #[test]
    fn a_failure_with_no_kind_is_held_only_where_its_words_are_the_networks() {
        let gone = told_by_its_words("fatal: unable to access: Connection timed out".to_string());
        assert_eq!(
            gone.hindrance,
            Some(Hindrance {
                obstacle: Obstacle::Network,
                retry: None
            })
        );
        assert_eq!(gone.kind, Some(Failure::Held));
        let refused = told_by_its_words("fatal: couldn't find remote ref main".to_string());
        assert_eq!((refused.hindrance, refused.kind), (None, None));
    }

    // The host's refusal to start a workflow is said in the tool's words, which hold what the host said: a refusal whose
    // words are the network's, as the file's words give it, is still held as the network's, and any other is not.
    #[test]
    fn a_refusal_to_run_a_workflow_said_in_the_tools_words_is_still_told_by_what_the_host_said() {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/run_tests.toml"
        ));
        let tool: flow::agents::Tool = toml::from_str(text).expect("the file of run_tests reads");
        let words = tool.run.expect("the file says what it tells of a run").dispatch_refused;
        let said = |why: &str| {
            Failed::from(why.to_string()).said(|why| {
                flow::agents::fill(
                    &words,
                    &[
                        ("workflow", "fast.yml"),
                        ("main", "main"),
                        ("commit", "abc"),
                        ("why", &why),
                    ],
                )
            })
        };
        let gone = told(said("Post \"https://api.github.com\": net/http: TLS handshake timeout"));
        assert_eq!(
            gone.hindrance,
            Some(Hindrance {
                obstacle: Obstacle::Network,
                retry: None
            })
        );
        let refused = told(said("HTTP 422: No ref found for: main"));
        assert_eq!((refused.hindrance, refused.kind), (None, None));
    }

    // A push that git gives up on a connection too slow (the engine's own `http.lowSpeedLimit`) says so beside the lost
    // connection: it is the network's by words the list has already, as the engine's records of 2026-11-23 show it.
    #[test]
    fn a_push_given_up_for_being_too_slow_is_held_as_the_networks() {
        let slow = told_by_its_words(
            "the push of 0123456789abcdef to the branch wf-try/work-81-26e0fade/call/46 on GitHub was refused: error: \
             RPC failed; curl 28 Operation too slow. Less than 1000 bytes/sec transferred the last 60 seconds\n\
             send-pack: unexpected disconnect while reading sideband packet"
                .to_string(),
        );
        assert_eq!(slow.kind, Some(Failure::Held));
        assert_eq!(slow.hindrance.map(|held| held.obstacle), Some(Obstacle::Network));
    }

    // A failure that says what it is, a fault of GitHub's own or a refusal, is left as it is though its words name what the
    // network's do.
    #[test]
    fn a_failure_that_says_what_it_is_is_left_as_it_is_whatever_its_words() {
        let fault = told(Failed::held("HTTP 502: Bad Gateway", Obstacle::Fault, None));
        assert_eq!(fault.hindrance.map(|held| held.obstacle), Some(Obstacle::Fault));
        let refused = told(Failed::refused("HTTP 422: the request timed out"));
        assert_eq!((refused.hindrance, refused.kind), (None, Some(Failure::Other)));
    }

    // A round of an act that GitHub's limit, a fault of its own or no runner keeps from running is held at once, with
    // no look at the host; one the network keeps from running is held where the look reaches the host or looks at
    // none, and waits with every work where the look finds the host out of reach.
    #[tokio::test]
    async fn a_failure_that_keeps_the_host_from_an_act_for_now_is_held_and_one_of_the_network_is_looked_at() {
        let limit = Hindrance {
            obstacle: Obstacle::Limit,
            retry: Some(decide::Retry::In(3600)),
        };
        let limited = Failed::held("HTTP 429: rate limit", limit.obstacle, limit.retry);
        assert_eq!(
            kind(&limited, async || panic!("looked")).await,
            (Failure::Held, Some(limit))
        );
        for obstacle in [Obstacle::Fault, Obstacle::NoRunner] {
            let held = Failed::held("kept", obstacle, None);
            let kept = Some(Hindrance { obstacle, retry: None });
            assert_eq!(kind(&held, async || panic!("looked")).await, (Failure::Held, kept));
        }
        let down = Failed::held("Connection timed out", Obstacle::Network, None);
        let kept = Some(Hindrance {
            obstacle: Obstacle::Network,
            retry: None,
        });
        assert_eq!(kind(&down, async || Some(false)).await, (Failure::Offline, None));
        assert_eq!(kind(&down, async || Some(true)).await, (Failure::Held, kept));
        assert_eq!(kind(&down, async || None).await, (Failure::Held, kept));
    }

    #[tokio::test]
    async fn a_failure_of_the_network_waits_with_every_work_where_the_look_at_the_host_finds_it_gone() {
        let timed_out = Failed::from("fatal: unable to access: Connection timed out".to_string());
        assert_eq!(kind(&timed_out, async || Some(false)).await, (Failure::Offline, None));
        // Where the host is reached it is held and asked again, as a failure the act told itself is, and counts toward
        // no pause.
        assert_eq!(
            kind(&timed_out, async || Some(true)).await,
            (Failure::Held, network_kept())
        );
        // A host no network reaches fails for no network.
        assert_eq!(kind(&timed_out, async || None).await, (Failure::Other, None));
        // Words that are not the network's are not looked at.
        let refused = Failed::from("the pull request goes into next, not into main".to_string());
        assert_eq!(kind(&refused, async || panic!("looked")).await, (Failure::Other, None));
        // What the act said of its cause stands: a refusal whose words name a timeout is no failure of the network.
        let moved = Failed::passing("main has moved".to_string());
        assert_eq!(kind(&moved, async || panic!("looked")).await, (Failure::Passing, None));
        let refused = Failed::refused("GitHub did not merge the pull request: HTTP 422: the request timed out");
        assert_eq!(kind(&refused, async || panic!("looked")).await, (Failure::Other, None));
    }

    /// What keeps the host from an act that the connection failed.
    fn network_kept() -> Option<Hindrance> {
        Some(Hindrance {
            obstacle: Obstacle::Network,
            retry: None,
        })
    }

    // The four failures that paused works while the network came and went, in the words the engine's records give: git
    // could not talk to the host (too slow, a connection cut in the TLS handshake), and `gh` got no response (the
    // connection ended early, the handshake timed out). Each is told by the shape of what was said, not by its cause,
    // and is held and asked again where the host is reached, and waits with every work where it is not.
    #[tokio::test]
    async fn a_failure_of_the_connection_is_held_by_the_shape_of_its_words_whatever_its_cause() {
        let said = [
            "main could not be fetched from GitHub: fatal: unable to access 'https://github.com/o/r.git/': Operation \
             too slow. Less than 1000 bytes/sec transferred the last 60 seconds.",
            "gh api GET repos/o/r/actions/runs/479/jobs?per_page=100 gave no answer (exit status: 1): Get \
             \"https://api.github.com/repos/o/r/actions/runs/479/jobs?per_page=100\": unexpected EOF.",
            "gh api GET repos/o/r/pulls?state=all gave no answer (exit status: 1): Get \
             \"https://api.github.com/repos/o/r/pulls?state=all\": net/http: TLS handshake timeout",
            "main could not be fetched from GitHub: fatal: unable to access 'https://github.com/o/r.git/': LibreSSL \
             SSL_connect: SSL_ERROR_SYSCALL in connection to github.com:443.",
            // A cause no one has listed, in each shape: the shape tells it.
            "gh api POST repos/o/r/dispatches gave no answer (exit status: 1): Post \"https://api.github.com/x\": \
             http2: server sent GOAWAY and closed the connection",
            "fatal: unable to access 'https://github.com/o/r.git/': Recv failure: something not listed",
            "error: RPC failed; curl 56 a cause no list names\nfatal: the remote end said so",
            // git before it gave curl's words said the status beside a code that is not a refusal.
            "error: RPC failed; result=56, HTTP code = 200\nfatal: the remote end hung up unexpectedly",
            // The request for the App's token, as `curl` ends where it got no answer, in the engine's words for it.
            "GitHub gave the engine's GitHub App 7 (github_app.app_id) no token of its installation 9 \
             (github_app.installation_id): curl POST https://api.github.com/app/installations/9/access_tokens gave no \
             answer (exit status: 35): curl: (35) LibreSSL SSL_connect: SSL_ERROR_SYSCALL in connection to \
             api.github.com:443",
            "curl POST https://api.github.com/app/installations/9/access_tokens gave no answer (exit status: 52): \
             curl: (52) Empty reply from server",
            "curl POST https://api.github.com/app/installations/9/access_tokens gave no answer (exit status: 56): \
             curl: (56) Failure when receiving data from the peer",
            // A warning of a file git could not open beside the failure does not hide it.
            "warning: unable to access '/home/o/.config/git/attributes': Permission denied\nfatal: unable to access \
             'https://github.com/o/r.git/': Operation too slow. Less than 1000 bytes/sec transferred the last 60 \
             seconds.",
        ];
        let missed: Vec<&str> = said.iter().copied().filter(|why| !network(why)).collect();
        assert!(missed.is_empty(), "not told as the connection's: {missed:#?}");
        for why in said {
            let failed = Failed::from(why.to_string());
            assert_eq!(
                kind(&failed, async || Some(true)).await,
                (Failure::Held, network_kept()),
                "{why}"
            );
            assert_eq!(
                kind(&failed, async || Some(false)).await,
                (Failure::Offline, None),
                "{why}"
            );
            assert_eq!(told_by_its_words(why.to_string()).kind, Some(Failure::Held), "{why}");
        }
    }

    // A failure that says the host answered with a refusal, or that is about a certificate, a `gh` that failed
    // before it asked anything, and a file of the machine git could not open, are no failure to connect, however they
    // are worded: no wait mends them, and the work is told of them. Each shape is tried with a certificate, a refusal
    // and a request that names no address.
    #[test]
    fn a_failure_the_host_answered_or_a_certificate_or_a_request_never_made_is_not_the_connections() {
        let said = [
            "fatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 403",
            "error: RPC failed; HTTP 403 curl 22 The requested URL returned error: 403",
            "fatal: unable to access 'https://github.com/o/r.git/': SSL certificate problem: unable to get local \
             issuer certificate",
            "gh api GET repos/o/r gave no answer (exit status: 1): Get \"https://api.github.com/repos/o/r\": tls: \
             failed to verify certificate: x509: certificate signed by unknown authority",
            "gh api GET repos/o/r gave no answer (exit status: 1): unknown flag: --foo",
            "gh api GET repos/o/r gave no answer (exit status: 4): To get started with GitHub CLI, please run: gh \
             auth login",
            // The verb ends another word, and the address is not a web address.
            "gh api GET x gave no answer (exit status: 1): reGet \"https://a.b\": gone away",
            "gh api GET x gave no answer (exit status: 1): Get \"/repos/o/r\": gone away",
            // `curl` for the App's token: a refusal it was told, a certificate or a CA cert it cannot use, a request it
            // could not make or what is on the machine (a file, a code the manual does not give), a word that only ends
            // in its name, and a code that is no number.
            "curl POST https://api.github.com/x gave no answer (exit status: 22): curl: (22) The requested URL \
             returned error: 403",
            "curl POST https://api.github.com/x gave no answer (exit status: 60): curl: (60) SSL certificate problem: \
             unable to get local issuer certificate",
            "curl POST https://api.github.com/x gave no answer (exit status: 77): curl: (77) error reading ca cert",
            "curl POST https://api.github.com/x gave no answer (exit status: 3): curl: (3) URL using bad/illegal \
             format or missing URL",
            "curl POST https://api.github.com/x gave no answer (exit status: 53): curl: (53) SSL crypto engine not \
             found",
            "curl POST https://api.github.com/x gave no answer (exit status: 23): curl: (23) Failure writing output to \
             destination",
            "curl POST https://api.github.com/x gave no answer (exit status: 26): curl: (26) Failed to open/read local \
             data from file/application",
            "curl POST https://api.github.com/x gave no answer (exit status: 199): curl: (199) a code a later curl \
             gives",
            "mycurl POST https://api.github.com/x gave no answer (exit status: 52): mycurl: (52) Empty reply from \
             server",
            "curl POST https://api.github.com/x gave no answer (exit status: 52): curl: (five) Empty reply from \
             server",
            // The host's refusal of an RPC, as git says it now and as it said it before, with the line that follows it.
            "error: RPC failed; HTTP 403 curl 22 The requested URL returned error: 403\nfatal: the remote end hung up \
             unexpectedly",
            "error: RPC failed; result=22, HTTP code = 403\nfatal: the remote end hung up unexpectedly",
            // git says the same words of a file of the machine it cannot open, with a path where a web address stands.
            "fatal: unable to access '/srv/work/.git/config': Permission denied",
            "error: unable to access '/srv/work/.gitignore': Too many levels of symbolic links\nfatal: not a \
             repository",
        ];
        let taken: Vec<&str> = said.iter().copied().filter(|why| network(why)).collect();
        assert!(taken.is_empty(), "told as the connection's: {taken:#?}");
        for why in said {
            assert_eq!(told_by_its_words(why.to_string()).kind, None, "{why}");
        }
    }
}
