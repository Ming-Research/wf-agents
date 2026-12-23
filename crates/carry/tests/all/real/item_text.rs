//! Reading the historical pair of conclusion sizes through the service, carrier and review program input.

use serde_json::{Value, json};
use service::Act;
use store::ItemNumber;

use super::{Fake, On, Real, ended};

fn stored_text(size: usize) -> String {
    let mut text = "A source with its own fence:\n```\n界\n```\n".to_string();
    let left = size - text.len() - 4;
    text.push_str(&"界".repeat(left / "界".len()));
    text.push_str(&"x".repeat(left % "界".len()));
    text.push_str("  \n\n");
    text
}

fn source(real: &mut Real, home: ItemNumber, first: &str) -> ItemNumber {
    let flow = real.flow.name.clone();
    let item = real.add_placed(&flow, false, vec![home]);
    let work = real.service.driver().work_of_item(item).expect("a source work");
    for content in [first, "A different latest version."] {
        real.act(
            work,
            Act::Write {
                block: "request".into(),
                content: content.to_string(),
                value: None,
                why: None,
            },
        );
    }
    item
}

/// Extract the original bytes using the delivered length and check the following fence independently.
fn slices(message: &str) -> Vec<(usize, &str)> {
    message
        .match_indices("\nText from byte ")
        .map(|(at, prefix)| {
            let (line, rest) = message[at + prefix.len()..].split_once('\n').expect("a length line");
            let (from, size) = line
                .strip_suffix(" bytes:")
                .expect("a byte count")
                .split_once(", ")
                .expect("offset and size");
            let (fence, rest) = rest.split_once('\n').expect("an opening fence");
            let size: usize = size.parse().expect("a byte length");
            let (body, end) = rest.split_at(size);
            assert_eq!(end.strip_prefix('\n').expect("a separator").lines().next(), Some(fence));
            assert!(fence.len() >= 3 && fence.bytes().all(|byte| byte == b'`'));
            assert!(
                !body.contains(fence),
                "the outer fence must be longer than every backtick run in the body"
            );
            (from.parse().expect("a byte offset"), body)
        })
        .collect()
}

/// The trial flow whose review asks `item_text` for the first version of the request of each of two other items, which
/// hold these texts, with the number of the first of them; no work of the flow is added yet.
pub(super) fn asking(first: &str, second: &str) -> (Real, ItemNumber) {
    let mut real = Real::open_as(On::ItemText, Fake::default(), None, "true", |before| {
        let _ = before.project("source");
    });
    let review_project = std::mem::replace(&mut real.project, "source".to_string());
    let home = real.add_placed(repo_flows::HOME, true, Vec::new());
    let a = source(&mut real, home, first);
    let b = source(&mut real, home, second);
    real.project = review_project;
    let requests = json!([
        { "item": a.0, "block": "request", "version": 1 },
        { "item": b.0, "block": "request", "version": 1 },
    ]);
    std::fs::write(
        real.calls.join("item-text-requests"),
        format!("\"item_text\":{requests}\n"),
    )
    .unwrap();
    std::fs::write(real.calls.join("item-text-source"), format!("{}\n", a.0)).unwrap();
    (real, a)
}

#[tokio::test]
async fn the_reviewer_receives_both_item_text_results_and_the_exact_remainder() {
    let first = stored_text(60_674);
    let second = stored_text(36_565);
    let (mut real, a) = asking(&first, &second);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;

    let calls = real.calls();
    let review: Vec<_> = calls.iter().filter(|call| call.of("Review")).collect();
    assert_eq!(review.len(), 3, "one request and two messages with results");
    let initial = slices(&review[1].stdin);
    let [(0, a_start), (0, b_whole)] = initial.as_slice() else {
        panic!("both first results reach the same message")
    };
    assert_eq!(*b_whole, second);
    assert!(a_start.len() < first.len());
    let rest = slices(&review[2].stdin);
    let [(from, a_end)] = rest.as_slice() else {
        panic!("the next message gives the remainder")
    };
    assert_eq!(*from, a_start.len());
    assert_eq!(format!("{a_start}{a_end}"), first);
    let next = review[1]
        .stdin
        .lines()
        .find_map(|line| line.strip_prefix("Continue with `")?.strip_suffix("`."));
    let next: Value = serde_json::from_str(next.expect("a continuation")).expect("a request");
    assert_eq!(
        next,
        json!({ "item": a.0, "block": "request", "version": 1, "from": a_start.len() })
    );
    for message in [&review[1].stdin, &review[2].stdin] {
        let results = message.split("### The tool `item_text`").skip(1);
        let mut total = 0;
        for result in results {
            let body = result.split_once("\n\n").expect("a result body").1;
            let body = body
                .split("\n\nGo on with the task.")
                .next()
                .expect("the result")
                .trim_end();
            assert!(body.len() <= 49_152);
            total += body.len();
        }
        assert!(total <= 100_000);
    }
}
