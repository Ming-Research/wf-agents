//! A request of the tool `act` read into the driver's acts ([`read`]): each act's keys into the act of the batch it
//! names, an add's `as` naming its item for the acts after it; and a request that cannot be read said with every
//! reason, each by the act it is of, and nothing of it read.

use super::*;
use crate::Level;
use driver::batch::Refusal;

/// The engine's project, which an observation of a fault of the flow or the engine is of.
const ENGINE: &str = "the-engine";

/// The tool `act` as the repository's file says it, with two levels, `1` the one an item is added at where it is given
/// none, and a title held to five words.
fn acting() -> Acting {
    let file = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../flow/agents/tools/act.toml"));
    let tool: Tool = toml::from_str(file).expect("the file of act reads");
    let levels = ["1", "2"].map(|name| Level {
        name: name.to_string(),
        desc: format!("Work of level {name}"),
    });
    let levels = Levels::new(levels, "1", None, None)
        .expect("the levels are made")
        .with_title_max(5);
    Acting { tool, levels }
}

/// A request of these acts, for the reason `Tidy.`.
fn request(acts: &str) -> String {
    format!(r#"{{"why": "Tidy.", "acts": [{acts}]}}"#)
}

/// The driver's acts the request is read into; fails where it is refused.
fn acts(input: &str) -> Vec<BatchAct> {
    match read(&acting(), input, ENGINE) {
        Ok(read) => read.acts,
        Err(said) => panic!("the request is refused: {said}"),
    }
}

/// What the request is refused with; fails where it is read.
fn refused(input: &str) -> String {
    match read(&acting(), input, ENGINE) {
        Ok(read) => panic!("the request is read: {:?}", read.acts),
        Err(said) => said,
    }
}

/// An item the driver holds, by its number.
fn item(n: u64) -> Named {
    Named::Item(ItemNumber(n))
}

#[test]
fn an_architect_can_publish_and_withdraw_a_notice_without_naming_an_item() {
    let publish = request(r#"{"publish_notice":"Batch changes before requesting CI."}"#);
    let withdraw = request(r#"{"withdraw_notice":1}"#);

    assert_eq!(
        acts(&publish),
        [BatchAct::PublishNotice("Batch changes before requesting CI.".into())]
    );
    assert_eq!(acts(&withdraw), [BatchAct::WithdrawNotice(1)]);
    for act in [
        r#"{"publish_notice":" "}"#,
        r#"{"withdraw_notice":0}"#,
        r#"{"publish_notice":"Hello.","project":"other"}"#,
    ] {
        assert!(!refused(&request(act)).is_empty());
    }
}

/// A change of the item of this number.
fn change(n: u64, change: Changing) -> BatchAct {
    BatchAct::Change { item: item(n), change }
}

/// What is said on a pull request closed with these words, in the tool's words.
fn comment(words: &str) -> String {
    said(&acting().tool, "comment", &[("comment", words)])
}

#[test]
fn a_change_accepts_only_a_well_formed_unambiguous_insert() {
    let insert = r#""insert":{"block":"background","version":1,"after_line":2,"text":"More."}"#;
    assert_eq!(acts(&request(&format!(r##"{{"change":"#3",{insert}}}"##))).len(), 1);
    let invalid = "insert needs a block, a positive version and line number, and nonblank text";
    for (bad, why) in [
        (insert.replace("\"after_line\":2", "\"after_line\":0"), invalid),
        (insert.replace("\"version\":1", "\"version\":1,\"unknown\":1"), invalid),
        (insert.replace("More.", "  "), invalid),
        (
            format!(r#"{insert},"write":{{"background":"Other."}}"#),
            "write and insert both name `background`",
        ),
    ] {
        let result = refused(&request(&format!(r##"{{"change":"#3",{bad}}}"##)));
        assert!(result.contains(why), "{result}");
    }
    let result = refused(&request(&format!(
        r##"{{"add":"Greeting","flow":"engineer","under":["#1"],{insert}}}"##
    )));
    assert!(result.contains("`add` takes no `insert`"), "{result}");
}

#[test]
fn an_archived_act_definition_does_not_accept_insert() {
    let mut acting = acting();
    acting.tool.request["properties"]["acts"]["items"]["properties"]
        .as_table_mut()
        .unwrap()
        .remove("insert");
    acting
        .tool
        .texts
        .retain(|key, _| !key.starts_with("insert_") && key != "invalid_insert");
    let input =
        request(r##"{"change":"#3","insert":{"block":"background","version":1,"after_line":1,"text":"More."}}"##);
    let refused = read(&acting, &input, ENGINE)
        .err()
        .expect("an archived act cannot insert");
    assert!(refused.contains("`change` takes no `insert`"), "{refused}");
}

// An add reads every key it takes into the item it adds, followed for the owner: its title, level, flow, the items it
// stands under, what is written for it, its tags and what it continues. An add that gives no level is at the levels'
// default. An act after an add names its item by the add's `as`, as the place of the add among the batch's adds. Fails
// where a key is dropped or read into another field.
#[test]
fn an_add_reads_each_key_into_the_item_it_adds_and_a_later_act_names_that_item_by_its_as() {
    let input = request(concat!(
        r##"{"add": "Greet the user", "as": "a", "level": "2", "flow": "engineer", "under": ["#3"], "##,
        r##""write": {"background": "Why it is wanted."}, "tags": ["greeting"], "continues": {"pull": 12}}, "##,
        r##"{"add": "Say goodbye", "flow": "study", "under": ["a"], "continues": {"branch": "old"}}, "##,
        r##"{"resume": "a"}"##,
    ));
    assert_eq!(
        acts(&input),
        [
            BatchAct::Add(Adding {
                title: "Greet the user".to_string(),
                level: "2".to_string(),
                flow: "engineer".to_string(),
                under: vec![item(3)],
                tags: vec!["greeting".to_string()],
                continues: Some(Continues::Pull(12)),
                writes: vec![FirstWrite {
                    block: BlockId::from("background"),
                    content: "Why it is wanted.".to_string(),
                    value: None,
                }],
                follow: true,
            }),
            BatchAct::Add(Adding {
                title: "Say goodbye".to_string(),
                level: "1".to_string(),
                flow: "study".to_string(),
                under: vec![Named::Added(0)],
                continues: Some(Continues::Branch("old".to_string())),
                follow: true,
                ..Adding::default()
            }),
            BatchAct::Resume { item: Named::Added(0) },
        ]
    );
}

// Observations taken into an item the same batch adds name it by the add's `as`, as the place of the add among the
// batch's adds, so that an item is made and takes in what it holds in one batch. Fails where the label is read as no
// item, or as another add.
#[test]
fn observations_are_taken_into_an_item_the_same_batch_adds_by_its_as() {
    let input = request(concat!(
        r##"{"add": "Speed up the greeting", "as": "a", "flow": "engineer", "under": ["#1"]}, "##,
        r##"{"observations": ["O12", "O13"], "take_into": "a"}"##,
    ));
    let acts = acts(&input);
    assert_eq!(
        acts[1..],
        [
            BatchAct::TakeIn {
                observation: 12,
                item: Named::Added(0),
            },
            BatchAct::TakeIn {
                observation: 13,
                item: Named::Added(0),
            },
        ]
    );
}

// A change reads each key into its own change of the item, all of them one act of the request: the title, the level,
// each tag given and each taken off, each item it comes to depend on and no longer depends on, its main dependency,
// what it continues (`{}` for nothing), each text written, and last its end as merged outside the engine, which takes
// no text after it. Fails where a key is dropped, read as another, or the end comes before a text.
#[test]
fn a_change_reads_each_key_into_its_own_change_of_the_item_its_end_last() {
    let input = request(concat!(
        r##"{"change": "#5", "title": "Greet by name", "level": "2", "tags": ["a", "b"], "untags": ["c"], "##,
        r##""depends_on": ["#6"], "no_longer_depends_on": ["#7"], "main": "#6", "continues": {}, "##,
        r##""write": {"background": "Now by name."}, "merged_outside": 31}"##,
    ));
    let read = read(&acting(), &input, ENGINE).expect("the request is read");
    assert_eq!(
        read.acts,
        [
            change(5, Changing::Title("Greet by name".to_string())),
            change(5, Changing::Level("2".to_string())),
            change(5, Changing::Tagged("a".to_string())),
            change(5, Changing::Tagged("b".to_string())),
            change(5, Changing::Untagged("c".to_string())),
            change(5, Changing::DependsOn(item(6))),
            change(5, Changing::NoLongerDependsOn(item(7))),
            change(5, Changing::Main(item(6))),
            change(5, Changing::Continues(None)),
            BatchAct::Write {
                item: item(5),
                block: BlockId::from("background"),
                content: "Now by name.".to_string(),
            },
            change(5, Changing::MergedOutside(31)),
        ]
    );
    assert_eq!(
        read.origin, [0; 11],
        "every act of the batch is of the request's one act"
    );
}

// The acts on one item each read into their own act of the batch, of the item they name: a hold with its reason, an
// unhold, a resume, a go on, a cancel, a reopen and a follow. Fails where one is read as another.
#[test]
fn a_hold_unhold_resume_go_on_cancel_reopen_and_follow_each_read_into_their_own_act() {
    let input = request(concat!(
        r##"{"hold": "#2", "reason": "It waits for the design."}, {"unhold": "#3"}, "##,
        r##"{"resume": "#5"}, {"go_on": "#9"}, {"cancel": "#6"}, {"reopen": "#7"}, {"follow": "#8"}"##,
    ));
    assert_eq!(
        acts(&input),
        [
            change(2, Changing::Hold(Some("It waits for the design.".to_string()))),
            change(3, Changing::Hold(None)),
            BatchAct::Resume { item: item(5) },
            BatchAct::GoOn { item: item(9) },
            change(6, Changing::Cancel),
            change(7, Changing::Reopen),
            BatchAct::Follow { item: item(8) },
        ]
    );
}

// An order moves an item among what its `parent` depends on, before a named one, first or last, and is a change of the
// parent. A hold says its reason, an order its parent, and an order one place: a hold with no reason would put an item
// on hold that no one can say why, and an order with two places or none moves the item nowhere certain. Fails where a
// place is read as another, or where such an act is read.
#[test]
fn an_order_reads_its_parent_and_its_one_place_and_a_hold_needs_a_reason() {
    let input = request(concat!(
        r##"{"order": "#4", "parent": "#2", "before": "#3"}, "##,
        r##"{"order": "#5", "parent": "#2", "first": true}, "##,
        r##"{"order": "#6", "parent": "#2", "last": true}"##,
    ));
    let moved = |n, to| change(2, Changing::Order { moved: item(n), to });
    assert_eq!(
        acts(&input),
        [
            moved(4, Spot::Before(item(3))),
            moved(5, Spot::First),
            moved(6, Spot::Last)
        ]
    );
    let order_place = said(&acting().tool, "order_place", &[]);
    for place in [
        r#""first": true, "last": true"#,
        r##""before": "#3", "first": true"##,
        r#""first": false"#,
    ] {
        let said = refused(&request(&format!(r##"{{"order": "#4", "parent": "#2", {place}}}"##)));
        assert!(said.contains(&order_place), "{place}: {said}");
    }
    let no_parent = refused(&request(r##"{"order": "#4", "first": true}"##));
    assert!(no_parent.contains("`order` needs `parent`"), "{no_parent}");
    let no_reason = refused(&request(r##"{"hold": "#4"}"##));
    assert!(no_reason.contains("`hold` needs `reason`"), "{no_reason}");
}

// An order of a layer names the item whose layer it is and the items of it in the order they are to stand in, one act
// with all of them, a change of the item; one that names no item, names a thing that is no item, has a key it does not
// take or gives its items as no list is refused with why. Fails where the items are read in another order or the
// parent is read as one of them, or where an order of nothing, or one of no item, is read.
#[test]
fn an_order_of_a_layer_reads_the_item_and_its_items_in_their_order_and_refuses_none_or_what_is_no_list() {
    let input = request(r##"{"order_layer": "#2", "items": ["#5", "#3", "#4"]}"##);
    assert_eq!(
        acts(&input),
        [change(2, Changing::OrderLayer(vec![item(5), item(3), item(4)]))]
    );
    // An item an earlier add of the batch made is named by its `as`.
    let input = request(concat!(
        r##"{"add": "Greet the user", "as": "a", "flow": "engineer", "under": ["#2"]}, "##,
        r##"{"order_layer": "#2", "items": ["a", "#3"]}"##,
    ));
    let acts = acts(&input);
    assert_eq!(acts[1], change(2, Changing::OrderLayer(vec![Named::Added(0), item(3)])));
    for bad in [r##"{"order_layer": "#2"}"##, r##"{"order_layer": "#2", "items": []}"##] {
        let said = refused(&request(bad));
        assert!(said.contains("`order_layer` needs `items`"), "{bad}: {said}");
    }
    for bad in [
        r##"{"order_layer": "#2", "items": "#3"}"##,
        r##"{"order_layer": "#2", "items": [3]}"##,
    ] {
        let said = refused(&request(bad));
        assert!(
            said.contains("`items`") && said.contains("does not take"),
            "{bad}: {said}"
        );
    }
    let said = refused(&request(r##"{"order_layer": "#2", "items": ["#3", "nothing"]}"##));
    assert!(said.contains("\"nothing\" names no item"), "{said}");
    let said = refused(&request(r##"{"order_layer": "#2", "items": ["#3"], "first": true}"##));
    assert!(said.contains("`order_layer` takes no `first`"), "{said}");
}

#[test]
fn an_item_message_without_a_recipient_is_refused() {
    let input = request(r##"{"talk": "#2", "after": 0, "text": "Please check the application rules."}"##);
    let reason = refused(&input);
    assert!(reason.contains("`talk` needs `to`"), "{reason}");
}

#[test]
fn an_item_message_addresses_one_role_and_only_the_owner_can_receive_a_wait() {
    let owner = acts(&request(
        r##"{"talk":"#2","to":"owner","after":0,"text":"Check the result."}"##,
    ));
    let engineer = acts(&request(
        r##"{"talk":"#2","to":"engineer","after":0,"text":"Check the result."}"##,
    ));
    assert_eq!(owner.len(), 1);
    assert_eq!(engineer.len(), 1);
    assert_ne!(owner, engineer, "the recipient was lost");
    let _ = acts(&request(
        r##"{"talk":"#2","to":"owner","after":0,"text":"Decide.","wait":"#2/decide/3"}"##,
    ));
    for to in [r#""""#, r#"" ""#, r#"["owner","engineer"]"#] {
        let bad = format!(r##"{{"talk":"#2","to":{to},"after":0,"text":"Check."}}"##);
        let why = refused(&request(&bad));
        assert!(why.contains("`to`"), "{why}");
    }
    let why = refused(&request(
        r##"{"talk":"#2","to":"engineer","after":0,"text":"Decide.","wait":"#2/decide/3"}"##,
    ));
    assert!(why.contains("wait") && why.contains("owner"), "{why}");
}

// Fails where `fyi` is lost, so that a message that asks for nothing is sent as one that does, or is taken where it
// says no.
#[test]
fn an_item_message_marked_as_asking_for_nothing_reads_into_its_own_act() {
    let said = |fyi: &str| {
        acts(&request(&format!(
            r##"{{"talk":"#2","to":"engineer","after":4,"text":"It moved."{fyi}}}"##
        )))
    };
    assert_eq!(
        said(r#","fyi":true"#),
        [BatchAct::Fyi {
            item: item(2),
            to: work::talk::Who::Line("engineer".to_string()),
            after: 4,
            text: "It moved.".to_string(),
        }]
    );
    assert_eq!(said(r#","fyi":false"#), said(""));
    let why = refused(&request(
        r##"{"talk":"#2","to":"engineer","after":0,"text":"It moved.","fyi":"yes"}"##,
    ));
    assert!(why.contains("`fyi`"), "{why}");
}

// The acts of questions, talks, other projects, observations and pull requests each read into their own act: a remark
// and an answer, each of a version of a question; a talk after the message read; an item question with two choices;
// words to another project's
// architect, and a request of the overseer, named by its own name; an observation of the project's, and one of the
// engine's project where it says so; observations taken into an item, one act each, and deleted; and a pull request
// closed with the act's `comment` said on it, or the batch's reason where it gives none. Fails where one is read as
// another, or a number, a flag or words are lost.
#[test]
fn the_acts_of_questions_talks_observations_and_pull_requests_each_read_into_their_own_act() {
    let input = request(concat!(
        r##"{"remark": "#2", "question": "scope", "version": 3, "text": "Take the first."}, "##,
        r##"{"answer": "#2", "question": "split", "version": 1, "option": 2}, "##,
        r##"{"talk": "#2", "to": "owner", "after": 4, "text": "Done."}, "##,
        r##"{"ask_item": "#2", "choice": {"ask": "Which study should we start?", "options": ["##,
        r##"{"does": "Study one case", "follows": "The first question is answered."}, "##,
        r##"{"does": "Study two cases", "follows": "Both cases get an answer."}], "##,
        r##""recommends": 2, "why": "A comparison would help."}}, "##,
        r##"{"withdraw_question": "#2", "message": 7, "reason": "The other answer settled it."}, "##,
        r##"{"tell": "two", "text": "Your item waits."}, "##,
        r##"{"tell": "overseer", "text": "Install the linker."}, "##,
        r##"{"observe": "Slow start", "text": "It took a minute.", "tags": ["speed"], "engine": true}, "##,
        r##"{"observe": "Slow page", "text": "It took a second.", "engine": false}, "##,
        r##"{"observations": ["O12", "O13"], "take_into": "#2"}, "##,
        r##"{"observations": ["O14"], "delete": true}, "##,
        r##"{"close_pull": 21, "comment": "Replaced."}, {"close_pull": 22}"##,
    ));
    assert_eq!(
        acts(&input),
        [
            BatchAct::Remark {
                reservation: None,
                awaits: None,
                item: item(2),
                question: "scope".to_string(),
                version: 3,
                text: "Take the first.".to_string(),
            },
            BatchAct::Answer {
                item: item(2),
                question: "split".to_string(),
                version: 1,
                option: 2,
            },
            BatchAct::Talk {
                to: work::talk::Who::Owner,
                wait: None,
                item: item(2),
                after: 4,
                text: "Done.".to_string(),
            },
            BatchAct::AskItem {
                item: item(2),
                question: work::talk::ItemQuestion {
                    version: 1,
                    ask: "Which study should we start?".to_string(),
                    options: vec![
                        work::Way {
                            does: "Study one case".to_string(),
                            follows: "The first question is answered.".to_string(),
                        }
                        .into(),
                        work::Way {
                            does: "Study two cases".to_string(),
                            follows: "Both cases get an answer.".to_string(),
                        }
                        .into(),
                    ],
                    recommends: 2,
                    why: "A comparison would help.".to_string(),
                    pause: None,
                },
            },
            BatchAct::WithdrawItemQuestion {
                item: item(2),
                message: 7,
                reason: "The other answer settled it.".to_string(),
            },
            BatchAct::Tell {
                to: Hearer::Architect("two".to_string()),
                words: "Your item waits.".to_string(),
            },
            BatchAct::Tell {
                to: Hearer::Overseer,
                words: "Install the linker.".to_string(),
            },
            BatchAct::Observe(Observing {
                title: "Slow start".to_string(),
                tags: vec!["speed".to_string()],
                text: "It took a minute.".to_string(),
                of: Some(ENGINE.to_string()),
            }),
            BatchAct::Observe(Observing {
                title: "Slow page".to_string(),
                tags: Vec::new(),
                text: "It took a second.".to_string(),
                of: None,
            }),
            BatchAct::TakeIn {
                observation: 12,
                item: item(2),
            },
            BatchAct::TakeIn {
                observation: 13,
                item: item(2),
            },
            BatchAct::Delete { observation: 14 },
            BatchAct::ClosePull {
                pull: 21,
                said: comment("Replaced."),
            },
            BatchAct::ClosePull {
                pull: 22,
                said: comment("Tidy."),
            },
        ]
    );
}

#[test]
fn the_item_choice_is_held_to_the_byte_bound_of_the_tool() {
    let most = acting()
        .tool
        .question_bytes
        .expect("the repository bounds item questions");
    let act = serde_json::json!({
        "ask_item": "#2",
        "choice": {
            "ask": "读".repeat(most / 3),
            "options": [
                { "does": "Study one", "follows": "The study is small." },
                { "does": "Study both", "follows": "Both cases are covered." }
            ],
            "recommends": 1,
            "why": "One case is enough."
        }
    });
    let said = refused(&request(&act.to_string()));
    assert!(
        said.contains(&format!(
            "the item question and its options may take at most {most} bytes"
        )),
        "{said}"
    );
}

// An item choice says what each option does as it is chosen: lift the item's hold, cancel it, or keep it on hold.
// Fails where an option's action is read as another, or the request is refused.
#[test]
fn an_item_choice_states_each_effect_on_the_items_hold() {
    use work::talk::ChoiceAction;
    let input = request(
        r##"{
        "ask_item": "#1357",
        "choice": {
            "ask": "Will you still need to open backups made before the migration change?",
            "options": [
                {"does": "I will not need them", "follows": "Start removing the compatibility code.", "action": "unhold"},
                {"does": "I may still need them", "follows": "Cancel this removal.", "action": "cancel"},
                {"does": "I need to check", "follows": "Keep the item on hold.", "action": "keep_on_hold"}
            ],
            "recommends": 3,
            "why": "Only the owner can check copies kept elsewhere."
        }
    }"##,
    );
    let acts = acts(&input);
    let [
        BatchAct::AskItem {
            item: Named::Item(ItemNumber(1357)),
            question,
        },
    ] = acts.as_slice()
    else {
        panic!("expected an exact request for item 1357: {acts:?}");
    };
    let actions: Vec<_> = question.options.iter().map(|option| option.action).collect();
    assert_eq!(
        actions,
        [ChoiceAction::Unhold, ChoiceAction::Cancel, ChoiceAction::KeepOnHold]
    );
}

// An item choice that holds keys it does not take is refused with every one of them named, as a request is, and not
// at the first as a derived reader would. Fails where a key is left unsaid, or where the choice is read.
#[test]
fn an_item_choice_names_every_key_it_does_not_take() {
    let input = request(
        r##"{
        "ask_item": "#1357",
        "choice": {
            "ask": "Which way?",
            "options": [
                {"does": "Left", "follows": "Go left."},
                {"does": "Right", "follows": "Go right."}
            ],
            "recommends": 1,
            "why": "It is shorter.",
            "extra_one": 1,
            "extra_two": 2
        }
    }"##,
    );
    let said = refused(&input);
    assert!(
        said.contains("it holds keys it does not take: extra_one, extra_two"),
        "{said}"
    );
}

// A request that is no batch is said as one, with what the reading found, and nothing of it is read: no JSON, a batch
// with no reason, no list of acts or a list that is no list, and one with a key a batch does not take, which is named.
#[test]
fn a_request_that_is_no_batch_is_said_with_what_the_reading_found() {
    let tool = acting().tool;
    let unreadable = |error: &str| said(&tool, "unreadable", &[("error", error)]);
    assert_eq!(
        refused(r#"{"why": "Tidy.", "acts": [], "more": 1}"#),
        unreadable("it holds keys it does not take: more")
    );
    let said_before_the_error = unreadable("");
    let before = said_before_the_error.trim_end_matches('.');
    for input in [
        "not a batch",
        r#"{"why": "Tidy."}"#,
        r#"{"acts": []}"#,
        r#"{"why": "Tidy.", "acts": {}}"#,
    ] {
        let said = refused(input);
        assert!(
            said.starts_with(before) && said.len() > before.len() + 1,
            "{input}: {said}"
        );
    }
}

// Every act of a request that cannot be read is said at once, each by its place counted from one and its name (`?`
// where it names no act, or more than one), with why: a key the act does not take, a key it needs and lacks, a value of
// a kind the key does not take, a name of no item, an `as` that cannot name an item or that an earlier add gave, a
// title or a level the installation's levels refuse, a `continues` of both kinds, a name of no observation,
// observations neither taken in nor deleted, words of no words, and a `why` on an act, which is the batch's reason
// alone. Nothing of the request is read. Fails where a fault is passed over, said as another, or said at the wrong
// act.
#[test]
fn every_act_that_cannot_be_read_is_said_at_once_by_its_place_with_why() {
    let acting = acting();
    let tool = &acting.tool;
    let input = request(concat!(
        r##"{"resume": "#2", "cancel": "#2"}, {"title": "Greet"}, {"follow": "#2", "level": "2"}, "##,
        r##"{"hold": "#2"}, {"talk": "#2", "to": "owner", "text": "Hi."}, {"add": "Greet", "flow": "engineer"}, "##,
        r##"{"add": "Greet", "under": ["#1"]}, {"change": "#2", "level": 3}, {"resume": "2"}, "##,
        r##"{"add": "Greet", "as": "#a", "flow": "engineer", "under": ["#1"]}, "##,
        r##"{"add": "Greet", "as": "b", "flow": "engineer", "under": ["#1"]}, "##,
        r##"{"add": "Greet", "as": "b", "flow": "engineer", "under": ["#1"]}, "##,
        r##"{"add": "One two three four five six", "flow": "engineer", "under": ["#1"]}, "##,
        r##"{"add": "Greet", "level": "9", "flow": "engineer", "under": ["#1"]}, "##,
        r##"{"change": "#2", "continues": {"branch": "old", "pull": 1}}, "##,
        r##"{"observations": ["OO12"], "delete": true}, {"observations": ["O12"]}, "##,
        r##"{"tell": "two", "text": " "}, {"close_pull": "PR12"}, "##,
        r##"{"observe": "Slow", "text": "It is slow.", "engine": "yes"}, "##,
        r##"{"close_pull": 12, "why": "It is old."}"##,
    ));
    let why = |name: &str, places: &[(&str, &str)]| said(tool, name, places);
    let missing = |act: &str, key: &str| why("missing", &[("act", act), ("key", key)]);
    let title = acting
        .levels
        .title_fits("One two three four five six")
        .expect_err("six words are too many");
    let level = acting.levels.of_item(Some("9")).expect_err("9 is no level");
    let each = [
        ("?", why("two_acts", &[("acts", "`resume`, `cancel`")])),
        ("?", why("no_act", &[])),
        ("follow", why("not_taken", &[("act", "follow"), ("keys", "`level`")])),
        ("hold", missing("hold", "reason")),
        ("talk", missing("talk", "after")),
        ("add", missing("add", "under")),
        ("add", missing("add", "flow")),
        ("change", why("not_a_value", &[("key", "level"), ("value", "3")])),
        ("resume", why("no_item", &[("name", "2")])),
        ("add", why("bad_label", &[("label", "#a")])),
        ("add", why("label_twice", &[("label", "b")])),
        ("add", why("title", &[("why", &title)])),
        ("add", why("level", &[("why", &level)])),
        ("change", why("continues", &[])),
        ("observations", why("no_observation", &[("name", "OO12")])),
        ("observations", why("take_or_delete", &[])),
        ("tell", missing("tell", "text")),
        (
            "close_pull",
            why("not_a_value", &[("key", "close_pull"), ("value", "\"PR12\"")]),
        ),
        (
            "observe",
            why("not_a_value", &[("key", "engine"), ("value", "\"yes\"")]),
        ),
        (
            "close_pull",
            why("not_taken", &[("act", "close_pull"), ("keys", "`why`")]),
        ),
    ];
    // The second add that gives the `as` `b` is the one refused; the first is read.
    let at: Vec<usize> = (1..=10).chain(12..=21).collect();
    assert_eq!(at.len(), each.len());
    let lines: Vec<String> = (at.iter().zip(&each))
        .map(|(n, (act, why))| said(tool, "at", &[("n", &n.to_string()), ("act", act), ("why", why)]))
        .collect();
    assert_eq!(refused(&input), refusals(tool, &lines));
}

// An answer takes no reason of its own: the batch's reason is the reason of each act that keeps one, so a `text` on it is
// refused, naming the key; and the name the act had before, `answer_split`, names no act. Fails where either is read.
#[test]
fn an_answer_takes_no_reason_of_its_own_and_its_old_name_names_no_act() {
    let acting = acting();
    let tool = &acting.tool;
    let input = request(concat!(
        r##"{"answer": "#2", "question": "q", "version": 1, "option": 1, "text": "Agreed."}, "##,
        r##"{"answer_split": "#2", "question": "q", "version": 1, "option": 1}"##,
    ));
    let why = |name: &str, places: &[(&str, &str)]| said(tool, name, places);
    let lines = [
        ("answer", why("not_taken", &[("act", "answer"), ("keys", "`text`")])),
        ("?", why("no_act", &[])),
    ];
    let lines: Vec<String> = (lines.iter().enumerate())
        .map(|(at, (act, why))| said(tool, "at", &[("n", &(at + 1).to_string()), ("act", act), ("why", why)]))
        .collect();
    assert_eq!(refused(&input), refusals(tool, &lines));
}

// The words of one `tell` are read up to the bound the tool's file gives, and a longer one refuses the batch, saying
// how long it was and the bound, so that what one architect says to another stays within what the other's round is
// given of it. Fails where words past the bound are read, or where words at it are refused.
#[test]
fn a_tell_past_the_bound_of_its_words_refuses_the_batch_and_one_at_it_is_read() {
    let acting = acting();
    let most = acting.tool.tell_bytes.expect("the file of act bounds a tell");
    let tell = |bytes: usize| request(&format!(r##"{{"tell": "two", "text": "{}"}}"##, "a".repeat(bytes)));
    assert_eq!(
        acts(&tell(most)),
        [BatchAct::Tell {
            to: Hearer::Architect("two".to_string()),
            words: "a".repeat(most),
        }]
    );
    let long = said(
        &acting.tool,
        "long_tell",
        &[("bytes", &(most + 1).to_string()), ("most", &most.to_string())],
    );
    let line = said(&acting.tool, "at", &[("n", "1"), ("act", "tell"), ("why", &long)]);
    assert_eq!(refused(&tell(most + 1)), refusals(&acting.tool, &[line]));
}

// The owner's page says a `tell` to the overseer in its own words, telling it from one to a project's architect by the
// overseer's name, which it keeps beside its words (`client/src/console/overseer.json`): this holds that name to the
// engine's own, so that the two cannot drift apart. Fails where they differ.
#[test]
fn the_page_keeps_the_name_the_overseer_is_told_by() {
    let file = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../client/src/console/overseer.json"
    ));
    let kept: String = serde_json::from_str(file).expect("the page's name of the overseer reads");
    assert_eq!(kept, work::OVERSEER);
}

// The owner's page names each act the engine takes in its own words, and its tests hold those words to the list of acts
// the page keeps beside them (`client/src/console/acts.json`), which this holds to the engine's own list, so that an act
// added to the engine and not to the page fails here, and then there. Fails where the two lists differ, in an act or in
// its place.
#[test]
fn the_page_keeps_the_list_of_the_acts_the_engine_takes() {
    let file = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../client/src/console/acts.json"
    ));
    let kept: Vec<String> = serde_json::from_str(file).expect("the page's list of acts reads");
    let taken: Vec<&str> = ACTS.iter().map(|(name, _)| *name).collect();
    assert_eq!(kept, taken);
}

// An architect told that a block is not its to write is told in the words of the tool's file, with the block's name, and
// those words are the file's alone: the engine holds no sentence of its own. Fails where the sentence is not read from
// `act.toml`, or leaves the block out.
#[test]
fn a_write_refused_as_not_the_architects_is_said_in_the_words_of_the_tools_file() {
    let acting = acting();
    let tool = &acting.tool;
    let input = request(r##"{"change": "#2", "write": {"outside_step": "Done."}}"##);
    let read = read(&acting, &input, ENGINE).expect("the request is read");
    let batched = Batched {
        refused: vec![driver::batch::Refusal {
            at: Some(0),
            why: BatchRefused::OutOfReach(OutOfReach::NotYours(BlockId::from("outside_step"))),
        }],
        ..Batched::default()
    };
    let why = said(tool, "not_yours", &[("block", "outside_step")]);
    assert!(why.contains("`outside_step`"), "the file's words name the block: {why}");
    let line = said(tool, "at", &[("n", "1"), ("act", "change"), ("why", &why)]);
    // The one act is refused, so the result ends with the sentence that says the reasons are the batch's.
    let expected = format!("{}\n{}", refusals(tool, &[line]), relative());
    assert_eq!(result(&acting, &read, &batched), expected);
}

/// The request of an answer, then a remark, on one question of #5, read.
fn answer_then_remark() -> Read {
    let input = request(concat!(
        r##"{"answer": "#5", "question": "fair-scope", "version": 3, "option": 1}, "##,
        r##"{"remark": "#5", "question": "fair-scope", "version": 3, "text": "Chosen."}"##,
    ));
    read(&acting(), &input, ENGINE).expect("the request is read")
}

/// A refusal of the act at this place of the batch, for a reason that needs no item.
fn refusal(at: Option<usize>) -> Refusal {
    Refusal {
        at,
        why: BatchRefused::OutOfReach(OutOfReach::NotARoot),
    }
}

/// The sentence of the tool's file that says every reason is judged on what the batch's acts leave.
fn relative() -> String {
    said(&acting().tool, "relative", &[])
}

// A request that carries an `account` key is not read, whatever act carries it and whatever else it holds, and says
// whose the account is. The reading takes no switch of the owner's, so the refusal is the same with answering on or off.
// Fails where the key is read as a pin, or said as one more key an act does not take.
#[test]
fn a_request_carrying_an_account_is_refused_in_the_words_that_say_the_account_is_the_owners() {
    let words = "an item's account is the owner's and no act changes it; a work paused for a safety refusal stays paused \
                 for the owner";
    for act in [
        r##"{"change": "#5", "account": "other"}"##,
        r##"{"change": "#5", "account": null}"##,
        r##"{"change": "#5", "title": "Say goodbye", "account": "other", "hold_before_merge": true}"##,
        r##"{"add": "Compare", "flow": "trial", "under": ["#1"], "account": "other"}"##,
    ] {
        let said = refused(&request(act));
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines.len(), 2, "{said}");
        assert!(lines[1].ends_with(&format!(": {words}.")), "{said}");
    }
    // A key no act takes beside it is still said as such, after the words about the account.
    let said = refused(&request(r##"{"change": "#5", "account": "other", "colour": "red"}"##));
    assert!(
        said.contains(words) && said.contains("`change` takes no `colour`"),
        "{said}"
    );
}

// A `resume` the driver refuses because the provider's safety check refused a round of the item's work is said in the
// tool's words: the item, and that the owner or the overseer lets it on. Fails where the refusal is said in no words of
// the file, or without the item.
#[test]
fn a_resume_refused_for_a_safety_pause_says_who_lets_the_item_on() {
    let input = request(r##"{"resume": "#5"}"##);
    let read = read(&acting(), &input, ENGINE).expect("the request is read");
    let batched = Batched {
        refused: vec![Refusal {
            at: Some(0),
            why: BatchRefused::OutOfReach(OutOfReach::SafetyHold(ItemNumber(5))),
        }],
        ..Batched::default()
    };
    let said = result(&acting(), &read, &batched);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines[1],
        "- act 1, `resume`: #5 is paused because the provider's safety check refused a round: only the owner or the \
         overseer lets it on."
    );
}

// A batch refused at its second act says that each reason is judged on the items as the batch's acts would leave them,
// and names the first act as not made though no reason names it, so that a reason that says a question is answered is
// not read as the question's state when the answer it speaks of is the batch's own. Fails where either line is left
// out, or where the act named is not the one no reason names.
#[test]
fn a_batch_refused_at_one_act_says_its_reasons_are_the_batchs_and_names_the_acts_not_made() {
    let batched = Batched {
        refused: vec![refusal(Some(1))],
        ..Batched::default()
    };
    let said = result(&acting(), &answer_then_remark(), &batched);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], "Nothing was done, as the batch was refused:");
    assert!(lines[1].starts_with("- act 2, `remark`: "), "{said}");
    assert_eq!(lines[2], relative());
    assert_eq!(lines[3], "- not made, though not refused: 1 `answer`.");
    assert_eq!(lines.len(), 4, "{said}");
}

// A refusal of what the whole batch leaves names no act, so every act of the request is not made and is named. Fails
// where an act is left out of the line.
#[test]
fn a_batch_refused_as_a_whole_names_every_act_as_not_made() {
    let batched = Batched {
        refused: vec![refusal(None)],
        ..Batched::default()
    };
    let said = result(&acting(), &answer_then_remark(), &batched);
    assert!(
        said.ends_with("- not made, though not refused: 1 `answer`, 2 `remark`."),
        "{said}"
    );
    assert!(said.contains(&relative()), "{said}");
}

// A batch of which every act is refused has no act left to name as not made, and still says its reasons are the
// batch's. Fails where the line of acts is said with none.
#[test]
fn a_batch_with_every_act_refused_says_its_reasons_are_the_batchs_and_names_no_act() {
    let batched = Batched {
        refused: vec![refusal(Some(0)), refusal(Some(1))],
        ..Batched::default()
    };
    let said = result(&acting(), &answer_then_remark(), &batched);
    assert!(said.ends_with(&relative()), "{said}");
    assert!(!said.contains("not made"), "{said}");
}

// A batch that was made says neither: its result is as it was. Fails where either line is added to it.
#[test]
fn a_batch_made_says_neither_the_relative_sentence_nor_the_acts_not_made() {
    let said = result(&acting(), &answer_then_remark(), &Batched::default());
    assert_eq!(said, "Every act was made.");
}

// A request refused as it is read was never judged act by act: its other acts were read but not tried, so neither line
// is said, and it does not call them "not refused". Fails where either line is added to a refusal of the reading.
#[test]
fn a_request_refused_as_it_is_read_says_neither_line() {
    let said = refused(&request(concat!(
        r##"{"answer": "#5", "question": "fair-scope", "version": 3, "option": 1}, "##,
        r##"{"resume": "#5", "cancel": "#5"}"##,
    )));
    assert!(
        said.starts_with("Nothing was done, as the batch was refused:"),
        "{said}"
    );
    assert!(!said.contains(&relative()), "{said}");
    assert!(!said.contains("not made"), "{said}");
}

// A question really answered before the batch gives the same reason words for the remark, and the answer act is not
// among the acts not made: here the batch holds the remark alone. Fails where the line names an act the batch does not
// hold.
#[test]
fn a_reason_of_a_question_answered_earlier_is_told_the_same_with_no_answer_among_the_acts_not_made() {
    let input = request(r##"{"remark": "#5", "question": "fair-scope", "version": 3, "text": "Chosen."}"##);
    let read = read(&acting(), &input, ENGINE).expect("the request is read");
    let batched = Batched {
        refused: vec![refusal(Some(0))],
        ..Batched::default()
    };
    let said = result(&acting(), &read, &batched);
    assert!(said.contains("- act 1, `remark`: "), "{said}");
    assert!(!said.contains("answer"), "{said}");
    assert!(!said.contains("not made"), "{said}");
}

#[test]
fn a_remark_can_record_that_a_project_rule_reserves_the_question_for_the_owner() {
    let input = request(concat!(
        r##"{"remark": "#5", "question": "scope", "version": 3, "reserved_for_owner": "project_rule", "##,
        r##""text": "The project policy reserves changes to its language specification for the owner. This choice changes the rule for return values."}"##,
    ));
    let parsed = acts(&input);
    assert!(matches!(
        parsed.as_slice(),
        [BatchAct::Remark {
            item: target,
            question,
            version: 3,
            text,
            reservation: Some(work::remark::Reservation::ProjectRule),
            awaits: None,
        }]
            if *target == item(5) && question == "scope" && text.contains("return values")
    ));
}

#[test]
fn an_unknown_reservation_kind_refuses_the_remark() {
    let input = request(
        r##"{"remark": "#5", "question": "scope", "version": 3, "text": "Waiting for a report.", "reserved_for_owner": "awaiting_report"}"##,
    );
    assert!(
        refused(&input).contains("`reserved_for_owner` holds"),
        "the kind itself must be refused"
    );
}

// The refusal names each contributing request act once, even when one was read into several driver acts.
#[test]
fn a_go_on_refusal_names_the_contributing_request_acts_once_in_order() {
    let acting = acting();
    let input = request(concat!(
        r##"{"follow": "#5"}, "##,
        r##"{"change": "#5", "depends_on": ["#6", "#7"]}, "##,
        r##"{"change": "#5", "depends_on": ["#8"]}, "##,
        r##"{"go_on": "#5"}"##,
    ));
    let read = read(&acting, &input, ENGINE).expect("the request is read");
    let batched = Batched {
        refused: vec![driver::batch::Refusal {
            at: Some(4),
            why: BatchRefused::OutOfReach(OutOfReach::LimitRemovedInBatch {
                item: ItemNumber(5),
                cell: "write".into(),
                acts: vec![3, 1, 2],
            }),
        }],
        ..Batched::default()
    };
    assert_eq!(
        result(&acting, &read, &batched),
        "Nothing was done, as the batch was refused:\n\
         - act 4, `go_on`: #5 would no longer wait at its limit at write after acts 2, 3 in this batch.\n\
         Each reason is judged on the items as this batch's acts would leave them, not as they stand now.\n\
         - not made, though not refused: 1 `follow`, 2 `change`, 3 `change`."
    );
}

// When one change from a request act was refused, none of that request act's changes is named in a go_on refusal.
#[test]
fn a_go_on_refusal_omits_a_request_act_with_a_refused_change() {
    let acting = acting();
    let input = request(concat!(
        r##"{"change": "#5", "no_longer_depends_on": ["#6", "#7"]}, "##,
        r##"{"change": "#5", "no_longer_depends_on": ["#8"]}, "##,
        r##"{"go_on": "#5"}"##,
    ));
    let read = read(&acting, &input, ENGINE).expect("the request is read");
    let results = [vec![0, 2], vec![0]].map(|acts| {
        let batched = Batched {
            refused: vec![
                driver::batch::Refusal {
                    at: Some(1),
                    why: BatchRefused::Failed(Failed::NotChanged {
                        asked: 1,
                        refused: vec![driver::NotMade {
                            at: 0,
                            item: ItemNumber(5),
                            why: driver::changes::Refused::Unchangeable(driver::Unchangeable::NotDependent(
                                ItemNumber(7),
                            )),
                        }],
                    }),
                },
                driver::batch::Refusal {
                    at: Some(3),
                    why: BatchRefused::OutOfReach(OutOfReach::LimitRemovedInBatch {
                        item: ItemNumber(5),
                        cell: "write".into(),
                        acts,
                    }),
                },
            ],
            ..Batched::default()
        };
        let text = result(&acting, &read, &batched);
        assert!(
            text.lines()
                .nth(1)
                .is_some_and(|line| line.starts_with("- act 1, `change`:"))
        );
        text.lines().nth(2).expect("the go_on refusal").to_string()
    });
    assert_eq!(
        results,
        [
            "- act 3, `go_on`: #5 would no longer wait at its limit at write after act 2 in this batch.",
            "- act 3, `go_on`: #5 waits at no limit that you let it go on past.",
        ]
    );
}

// The acts' words for a `main` written the wrong way round say on which item it is set, in words that are no command
// line, as the tool's key is `main`. Fails where the refusal does not say it, or says `main=`.
#[test]
fn a_main_written_the_wrong_way_round_is_refused_with_the_item_it_is_set_on() {
    let acting = acting();
    let input = request(r##"{"change": "#5", "main": "#7"}"##);
    let read = read(&acting, &input, ENGINE).expect("the request is read");
    let batched = Batched {
        refused: vec![driver::batch::Refusal {
            at: Some(0),
            why: BatchRefused::Failed(Failed::NotChanged {
                asked: 1,
                refused: vec![driver::NotMade {
                    at: 0,
                    item: ItemNumber(5),
                    why: driver::changes::Refused::Unchangeable(driver::Unchangeable::MainNotDependent {
                        on: ItemNumber(7),
                        reversed: true,
                    }),
                }],
            }),
        }],
        ..Batched::default()
    };
    let said = result(&acting, &read, &batched);
    assert!(
        said.contains("#5 does not depend on #7; #7 depends on #5, so `main` is set on #7, to #5"),
        "{said}"
    );
    assert!(!said.contains("main="), "{said}");
}

// A withdrawal that names no message, or gives a reason of no words, is refused with why, and nothing of it is read:
// the owner is shown the reason, and the message says which question. Fails where either is passed to the driver.
#[test]
fn a_withdrawal_without_a_message_or_a_reason_is_refused() {
    let no_message = refused(&request(r##"{"withdraw_question": "#2", "reason": "Settled."}"##));
    assert!(no_message.contains("needs `message`"), "{no_message}");
    let no_reason = refused(&request(
        r##"{"withdraw_question": "#2", "message": 3, "reason": " "}"##,
    ));
    assert!(no_reason.contains("needs `reason`"), "{no_reason}");
}

#[test]
fn a_remark_can_say_what_a_question_awaits() {
    for (words, awaits) in [
        ("overseer", work::remark::Awaits::Overseer),
        ("two", work::remark::Awaits::Project("two".to_string())),
        ("#12", work::remark::Awaits::Item(12)),
    ] {
        let input = request(&format!(
            r##"{{"remark": "#5", "question": "scope", "version": 3, "text": "I asked first.", "awaits": "{words}"}}"##
        ));
        let parsed = acts(&input);
        assert!(
            matches!(parsed.as_slice(), [BatchAct::Remark { awaits: Some(read), .. }] if *read == awaits),
            "{parsed:?}"
        );
    }
    let input = request(r##"{"remark": "#5", "question": "scope", "version": 3, "text": "Wait.", "awaits": "#x"}"##);
    assert!(refused(&input).contains("`awaits` holds"), "no item number is read");
}
