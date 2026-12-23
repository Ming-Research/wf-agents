//! A section of a round's message replaced by another version, in the words the repository's flow gives.

use context::message::Version;
use context::resend::{Replacement, Unreplaced, Words, replace};

// One section, asked for twice with two versions. The reference is the words of the refusal for `Several`
// (`section_several` in `flow/agents/tools/fork.toml`: "More than one heading of the message shows ..."), which are not
// true of a message with one such heading. Fails where the doubled request is told as a doubled section.
#[test]
fn a_section_asked_twice_is_not_told_as_two_headings() {
    let words = Words::read(
        include_str!("../../../../flow/agents/message/given.toml"),
        include_str!("../../../../flow/agents/message/results.toml"),
    )
    .expect("the flow's words read");
    let asked = |number| {
        let version = Version {
            number,
            content: format!("Text {number}."),
            ..Version::default()
        };
        Replacement {
            block: "plan".to_string(),
            shown: 1,
            text: words.section("plan", false, &version),
        }
    };
    assert_ne!(
        replace("## `plan`, version 1\n", &words, &[asked(2), asked(3)]),
        Err(Unreplaced::Several {
            block: "plan".to_string(),
            shown: 1
        })
    );
}
