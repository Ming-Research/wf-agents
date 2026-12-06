//! A pull request the architect of the project closes, with its reason said on it: closed once, whatever is asked again
//! after a stop, and left as it is where it merged, was closed already or is none of GitHub's.

use super::*;

// An open pull request is closed with the words said on it, made so that GitHub acts on nothing in them: no mention
// notifies anyone. Asked again, as after a stop between the close and its record, it is found closed and said closed,
// with nothing said or closed twice. Fails where the close is made twice or the words reach GitHub as they were
// written.
#[tokio::test]
async fn an_open_pull_request_is_closed_once_with_its_words_made_neutral() {
    let hub = Hub::new();
    let old = hub.github().pull_of("old", "main", State::Open, false);
    let said = "Closed by the architect: replaced, as @someone said.";
    let closed = hub.host.close_pull(old, said).await;
    assert_eq!(closed, Ok(service::PullClosed::Closed));
    let closes = hub.github().closed_with();
    assert_eq!(closes.len(), 1, "{closes:?}");
    assert_eq!(closes[0].0, old);
    assert!(
        !closes[0].1.contains("@someone"),
        "a mention reaches GitHub: {}",
        closes[0].1
    );
    assert_eq!(hub.host.close_pull(old, said).await, Ok(service::PullClosed::Closed));
    assert_eq!(hub.github().closed_with().len(), 1, "the close is made again");
}

// A pull request that merged, one closed by a person, and a number GitHub has no pull request of are each said so, and
// none is closed or said anything on. Fails where any of them is asked to close.
#[tokio::test]
async fn a_merged_closed_or_missing_pull_request_is_said_so_and_left_as_it_is() {
    let hub = Hub::new();
    let merged = hub.github().pull_of("merged", "main", State::Merged, false);
    let closed = hub.github().pull_of("closed", "main", State::Closed, false);
    let said = "Closed by the architect: replaced.";
    assert_eq!(hub.host.close_pull(merged, said).await, Ok(service::PullClosed::Merged));
    assert_eq!(hub.host.close_pull(closed, said).await, Ok(service::PullClosed::Closed));
    assert_eq!(
        hub.host.close_pull(closed + 100, said).await,
        Ok(service::PullClosed::NoSuch)
    );
    assert_eq!(hub.github().closed_with(), []);
}
