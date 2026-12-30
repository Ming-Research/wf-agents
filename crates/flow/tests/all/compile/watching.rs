//! What runs a cell, by its data (design document `data-and-context`, 5 to 12, 17): the data it watches, a version of
//! which new to it runs it, and those it only reads, each given to it in its kind; what every agent cell of the flow
//! watches and reads, said once in `flow.toml`; the data each cell or each line has its own of, beside the flows; the
//! cell the engine asks in (34); and what the item's card shows. A cell's file names nothing of the forms written before
//! this one.

use std::num::NonZeroU32;

use decide::{BlockId, CellId};
use flow::FaultKind::*;
use flow::{
    CardEntry, CardPart, CardSection, CellSpec, Compiled, FLOW_FILE, Has, InputKind, Listed, Source, Taken, Watched,
};

use crate::support::{at, compiled, edit, faults, faults_with, has, set, unknown_key, unreadable, valid};

use super::dialogues::{engineer, has as engineers_has};

/// What the planning cell of the small flow watches.
const PLAN_TAKES: &str = "watches = [\"request\", \"opinions\"]";

/// What the answering cell of the small flow watches.
const ANSWER_TAKES: &str = "watches = [\"comments\", \"plan\"]";

fn cell<'a>(compiled: &'a Compiled, id: &str) -> &'a CellSpec {
    (compiled.cells.iter()).find(|c| c.id.as_str() == id).expect("the cell")
}

fn watched(name: &str, does: Option<&str>) -> Watched {
    Watched {
        name: name.to_string(),
        blocks: vec![name.into()],
        does: does.map(str::to_string),
        list: Listed::Watches,
    }
}

/// What the cell is given, each block with its kind, in order.
fn given(spec: &CellSpec) -> Vec<(String, InputKind)> {
    spec.given.iter().map(|g| (g.block.to_string(), g.kind)).collect()
}

/// The blocks whose new version runs the cell, each once, in order: those of what it watches, as the walk takes them.
fn runs_on(spec: &CellSpec) -> Vec<&str> {
    let mut blocks: Vec<&str> = Vec::new();
    for block in spec.watches.iter().flat_map(|w| w.blocks.iter().map(BlockId::as_str)) {
        if !blocks.contains(&block) {
            blocks.push(block);
        }
    }
    blocks
}

/// The small flow, its planning cell taking this in place of what it watches.
fn plan_takes(takes: &str) -> Source {
    edit(valid(), "cells/plan.toml", PLAN_TAKES, takes)
}

/// What the engine has for the small flow, and besides the sources of the owner's answers and of the item's
/// conversation.
pub(super) fn has_all() -> Has {
    let mut has = has();
    for source in ["answer", "conversation"] {
        has.sources.insert(source.to_string());
    }
    has
}

/// The definition compiled against [`has_all`].
pub(super) fn compiled_all(source: &Source) -> Compiled {
    flow::compile(source, &has_all())
        .unwrap_or_else(|faults| panic!("the definition should compile: {}", test_support::short(&faults)))
}

/// The text of the owner's messages to each line, a datum each line has its own of: a record of entries of the item's
/// conversation that turns to the cells it runs and is put into a round under way, as the repository's is.
pub(super) const OWNER_MESSAGES: &str = "name = \"{line}_owner_messages\"\nfrom = \"conversation\"\nrecords_entries = true\n\
                                         interrupts = true\nput_in = true\n";

/// The small flow with the questions each cell asks the owner, a datum each cell has its own of that turns to the cells
/// it runs as the repository's does, and the owner's messages to each line ([`OWNER_MESSAGES`]); its answering cell, on
/// the line `engineer`, writes its own questions and watches them and its line's owner messages.
pub(super) fn answer_asks() -> Source {
    let source = set(
        valid(),
        "../data/of_a_cell/questions.toml",
        "name = \"{cell}_questions\"\nfrom = \"answer\"\nrecords_entries = true\ninterrupts = true\nshown = true\n\
         what = \"What {cell} asks the owner.\"\n",
    );
    let source = set(source, "../data/of_a_line/owner_messages.toml", OWNER_MESSAGES);
    let takes = "watches = [\"comments\", \"plan\", \"answer_questions\", \"engineer_owner_messages\"]";
    let source = edit(source, "cells/answer.toml", ANSWER_TAKES, takes);
    let source = edit(
        source,
        "cells/answer.toml",
        "outputs = [\"reply\"]",
        "outputs = [\"reply\", \"answer_questions\"]",
    );
    edit(
        source,
        "cells/answer.toml",
        "plan = \"last_and_latest\"",
        "plan = \"last_and_latest\"\nanswer_questions = \"all\"\nengineer_owner_messages = { new_entries = 3 }",
    )
}

#[test]
fn a_cell_runs_on_what_it_watches_and_is_given_what_it_reads_and_watches_each_in_its_kind() {
    let compiled = compiled(&plan_takes("watches = [\"request\"]\nreads = [\"opinions\"]"));
    let plan = cell(&compiled, "plan");
    assert_eq!(plan.watches, [watched("request", None)]);
    assert_eq!(runs_on(plan), ["request"]);
    let walked = &compiled.flow.cells()[0];
    assert_eq!(walked.runs_on, [BlockId::from("request")]);
    assert_eq!(
        given(plan),
        [
            ("opinions".to_string(), InputKind::LastAndLatest),
            ("request".to_string(), InputKind::LastAndLatest)
        ]
    );
    // What it reads, it reads: the opinions have a reader.
    let opinions = &compiled.blocks[&BlockId::from("opinions")];
    assert!(opinions.readers.cells.contains(&CellId::from("plan")));
}

#[test]
fn what_a_cell_does_when_a_datum_it_watches_is_new_is_said_by_the_datum_s_name() {
    let mut source = plan_takes("watches = [\"request\"]\nreads = [\"opinions\"]");
    let plan = source.cells.get_mut("plan").expect("the planning cell");
    plan.push_str("\n[do]\nrequest = \"Plan again from what changed.\"\n");
    let compiled = compiled(&source);
    let plan = cell(&compiled, "plan");
    assert_eq!(
        plan.watches,
        [watched("request", Some("Plan again from what changed."))]
    );
}

#[test]
fn a_group_watched_runs_the_cell_on_each_of_its_blocks_given_each_in_its_kind() {
    let mut source = plan_takes("watches = [\"asked_for\"]");
    source
        .flow
        .push_str("\n[groups]\nasked_for = [\"request\", \"opinions\"]\n");
    let compiled = compiled(&source);
    let plan = cell(&compiled, "plan");
    let group = Watched {
        name: "asked_for".to_string(),
        blocks: vec!["request".into(), "opinions".into()],
        does: None,
        list: Listed::Watches,
    };
    assert_eq!(plan.watches, [group]);
    assert_eq!(runs_on(plan), ["request", "opinions"]);
    assert_eq!(
        given(plan),
        [
            ("request".to_string(), InputKind::LastAndLatest),
            ("opinions".to_string(), InputKind::LastAndLatest)
        ]
    );
}

// A cell's file names what it watches and what it reads, and nothing of the forms written before them: a key of theirs
// is a key the format does not have, refused as any other is.
#[test]
fn a_key_of_a_form_before_watches_is_none_of_a_cell_s_file() {
    for (key, text) in [
        ("triggered_by", "triggered_by = [\"on_plan\"]"),
        ("context", "context = [\"plan\"]"),
        ("runs_on", "runs_on = [\"plan\"]"),
        ("run", "run = { plan = { why = \"To design it.\" } }"),
        ("given", "given = [\"plan\"]"),
        ("give", "give = { plan = { kind = \"latest\" } }"),
        ("inputs", "inputs = [\"plan\"]"),
        ("input", "input = { plan = { kind = \"latest\" } }"),
    ] {
        let source = edit(
            valid(),
            "cells/design.toml",
            "outputs = [\"design\"]",
            &format!("outputs = [\"design\"]\n{text}"),
        );
        unknown_key(&source, "cells/design.toml", key);
    }
}

// A flow's files are read into their shapes by one reader, so that each key of them the format does not have is named by
// one compile, each as a fault of its file with its path: two in a cell's file and one in the flow's own. A compile that
// stopped at the first would say them one a time. Fails where a key is left out, said twice, or said as another fault.
#[test]
fn every_key_of_the_files_of_a_flow_that_its_format_does_not_have_is_named_by_one_compile() {
    let mut source = edit(
        valid(),
        "cells/design.toml",
        "outputs = [\"design\"]",
        "outputs = [\"design\"]\nfirst = 1\nsecond = 2",
    );
    source.flow = format!("third = 3\n{}", source.flow);
    let found = faults(&source);
    let unknown = |file: &str, key: &str| {
        let what = Unreadable {
            message: format!("unknown field `{key}`"),
        };
        at(file, key, what)
    };
    assert_eq!(found.len(), 3, "{}", test_support::short(&found));
    for expected in [
        unknown("cells/design.toml", "first"),
        unknown("cells/design.toml", "second"),
        unknown(FLOW_FILE, "third"),
    ] {
        assert!(
            found.contains(&expected),
            "{expected:?} is not said: {}",
            test_support::short(&found)
        );
    }
}

#[test]
fn a_cell_watches_and_reads_only_declared_data_each_once() {
    let unknown = plan_takes("watches = [\"request\", \"nowhere\"]\nreads = [\"opinions\"]");
    let what = NoSuchBlock {
        block: "nowhere".to_string(),
    };
    assert_eq!(faults(&unknown), [at("cells/plan.toml", "watches[1]", what)]);
    let twice = plan_takes("watches = [\"request\", \"request\"]\nreads = [\"opinions\"]");
    let what = Twice {
        name: "request".to_string(),
    };
    assert_eq!(faults(&twice), [at("cells/plan.toml", "watches[1]", what)]);
    // A datum it watches it is given already: reading it as well names it twice.
    let both = plan_takes("watches = [\"request\"]\nreads = [\"opinions\", \"request\"]");
    let what = Twice {
        name: "request".to_string(),
    };
    assert_eq!(faults(&both), [at("cells/plan.toml", "reads[1]", what)]);
}

#[test]
fn an_agent_cell_that_watches_nothing_is_refused() {
    let source = plan_takes("reads = [\"request\", \"opinions\"]");
    assert_eq!(faults(&source), [at("cells/plan.toml", "watches", RunByNothing)]);
}

#[test]
fn each_datum_an_agent_cell_is_given_has_its_kind_and_each_kind_is_of_a_datum_it_is_given() {
    let lacking = plan_takes("watches = [\"request\", \"design\"]\nreads = [\"opinions\"]");
    let what = NoKind {
        block: "design".to_string(),
    };
    assert_eq!(faults(&lacking), [at("cells/plan.toml", "watches[1]", what)]);
    let source = plan_takes("watches = [\"request\"]\nreads = [\"opinions\"]");
    let extra = edit(
        source,
        "cells/plan.toml",
        "opinions = \"last_and_latest\"",
        "opinions = \"last_and_latest\"\ndesign = \"latest\"",
    );
    let what = NotGiven {
        block: "design".to_string(),
    };
    assert_eq!(faults(&extra), [at("cells/plan.toml", "kinds.design", what)]);
}

#[test]
fn what_a_cell_does_is_said_of_a_datum_it_watches() {
    let mut source = plan_takes("watches = [\"request\"]\nreads = [\"opinions\"]");
    let plan = source.cells.get_mut("plan").expect("the planning cell");
    plan.push_str("\n[do]\nopinions = \"Read the opinions.\"\n");
    let what = NotWatched {
        block: "opinions".to_string(),
    };
    assert_eq!(faults(&source), [at("cells/plan.toml", "do.opinions", what)]);
}

// What every agent cell takes is read and given, and runs no cell: `[every_agent]` has no `watches` and no `do`.
#[test]
fn what_every_agent_cell_takes_is_only_read() {
    let mut source = plan_takes("watches = [\"request\"]\nreads = [\"opinions\"]");
    source
        .flow
        .push_str("\n[every_agent]\nwatches = [\"request\"]\n\n[every_agent.kinds]\nrequest = \"latest\"\n");
    unknown_key(&source, FLOW_FILE, "watches");
}

// Nor does `[every_agent]` say what a cell does when a datum is new: it runs no cell, so there is nothing to do.
#[test]
fn what_every_agent_cell_takes_has_no_say_of_what_to_do() {
    let mut source = plan_takes("watches = [\"request\"]\nreads = [\"opinions\"]");
    source.flow.push_str("\n[every_agent.do]\nrequest = \"Read it.\"\n");
    unknown_key(&source, FLOW_FILE, "do");
}

#[test]
fn an_engine_cell_watches_and_is_given_nothing_nor_told_what_to_do() {
    let mut source = edit(
        valid(),
        "cells/check.toml",
        "watches = [\"main\", \"design\"]",
        "watches = [\"main\", \"design\"]\nreads = [\"request\"]",
    );
    let check = source.cells.get_mut("check").expect("the check");
    check.push_str("\n[do]\ndesign = \"Check it.\"\n");
    let given = EngineIsGiven {
        block: "request".to_string(),
    };
    assert_eq!(
        faults(&source),
        [
            at("cells/check.toml", "reads[0]", given),
            at("cells/check.toml", "do.design", EngineHasTask)
        ]
    );
}

#[test]
fn a_datum_watched_that_no_writer_can_write_where_the_cell_runs_is_refused() {
    // The check runs only where the judge chose no, the design is written only where it chose yes, and the judge, the
    // one writer of the choice, runs only where it has chosen no.
    let source = edit(
        valid(),
        "cells/check.toml",
        "watches = [\"main\", \"design\"]",
        "when = { needs_design = \"no\" }\nwatches = [\"design\", \"main\"]",
    );
    let source = edit(
        source,
        "cells/judge.toml",
        "watches = [\"plan\"]",
        "when = { needs_design = \"no\" }\nwatches = [\"plan\"]",
    );
    let what = NeverNew {
        watched: "design".to_string(),
        block: "design".to_string(),
        needs: "needs_design = \"no\"".to_string(),
        writers: vec![("design".to_string(), "needs_design = \"yes\"".to_string())],
    };
    assert_eq!(faults(&source), [at("cells/check.toml", "watches[0]", what)]);
}

#[test]
fn a_datum_a_cell_has_its_own_of_takes_its_kind_from_what_every_agent_cell_takes_where_its_file_gives_none() {
    let mut source = answer_asks();
    let answer = source.cells.get_mut("answer").expect("the answering cell");
    *answer = answer.replace("answer_questions = \"all\"\n", "");
    // Its questions, of which neither its file nor every agent cell takes a kind, have none.
    let what = NoKind {
        block: "answer_questions".to_string(),
    };
    assert_eq!(
        faults_with(&source, &has_all()),
        [at("cells/answer.toml", "watches[2]", what)]
    );
    source.flow.push_str(
        "\n[every_agent]\nreads = [\"{each}_questions\"]\n\n[every_agent.kinds]\n\"{each}_questions\" = \"all\"\n",
    );
    let compiled = compiled_all(&source);
    let given = given(cell(&compiled, "answer"));
    assert!(
        given.contains(&("answer_questions".to_string(), InputKind::All)),
        "{given:?}"
    );
}

// What every agent cell reads is named once, is a datum of the flow, and has the kind it is read in; a kind for a name it
// does not read is refused beside the kind.
#[test]
fn what_every_agent_cell_reads_is_refused_where_a_name_is_twice_unknown_without_a_kind_or_a_kind_has_no_name() {
    let given = |text: &str| {
        let mut source = valid();
        source.flow.push_str(text);
        faults(&source)
    };
    let twice =
        given("\n[every_agent]\nreads = [\"request\", \"request\"]\n\n[every_agent.kinds]\nrequest = \"latest\"\n");
    assert_eq!(
        twice,
        [at(
            FLOW_FILE,
            "every_agent.reads[1]",
            Twice {
                name: "request".to_string()
            }
        )]
    );
    let unknown = given("\n[every_agent]\nreads = [\"nowhere\"]\n\n[every_agent.kinds]\nnowhere = \"latest\"\n");
    assert_eq!(
        unknown,
        [at(
            FLOW_FILE,
            "every_agent.reads[0]",
            NoSuchData {
                name: "nowhere".to_string()
            }
        )]
    );
    let no_kind = given("\n[every_agent]\nreads = [\"request\"]\n");
    assert_eq!(
        no_kind,
        [at(
            FLOW_FILE,
            "every_agent.reads[0]",
            NoKind {
                block: "request".to_string()
            }
        )]
    );
    let not_read = given("\n[every_agent]\n\n[every_agent.kinds]\nrequest = \"latest\"\n");
    assert_eq!(
        not_read,
        [at(
            FLOW_FILE,
            "every_agent.kinds.request",
            NotGiven {
                block: "request".to_string()
            }
        )]
    );
}

#[test]
fn what_every_agent_cell_reads_is_given_it_first_and_to_no_engine_cell() {
    let mut source = plan_takes("watches = [\"opinions\"]");
    let source = {
        let plan = source.cells.get_mut("plan").expect("the planning cell");
        *plan = plan.replace("request = \"last_and_latest\"\n", "");
        source
            .flow
            .push_str("\n[every_agent]\nreads = [\"request\"]\n\n[every_agent.kinds]\nrequest = \"latest\"\n");
        source
    };
    let compiled = compiled(&source);
    assert_eq!(
        given(cell(&compiled, "plan")),
        [
            ("request".to_string(), InputKind::Latest),
            ("opinions".to_string(), InputKind::LastAndLatest)
        ]
    );
    assert_eq!(runs_on(cell(&compiled, "plan")), ["opinions"]);
    // Every agent cell is given it; an engine cell is given nothing.
    assert_eq!(
        given(cell(&compiled, "judge"))[0],
        ("request".to_string(), InputKind::Latest)
    );
    assert!(cell(&compiled, "check").given.is_empty());
}

// What the page shows as the files write it: of each cell, what its own file reads, a group by its name, and what it
// watches; of the flow, `[every_agent]` with the data each name stands for.
#[test]
fn what_a_cell_reads_and_what_every_agent_cell_takes_are_kept_as_written() {
    let mut source = answer_asks();
    source.flow.push_str(
        "\n[every_agent]\nreads = [\"{each}_questions\"]\n\n[every_agent.kinds]\n\"{each}_questions\" = \"all\"\n",
    );
    let all = compiled_all(&source);
    let every = &all.every_agent;
    assert_eq!(
        every.reads,
        [Taken {
            name: "{each}_questions".to_string(),
            blocks: vec!["answer_questions".into()]
        }]
    );
    assert_eq!(every.kinds["{each}_questions"], InputKind::All);
    // The judge's own file watches what runs it, and takes nothing by every agent cell's list as a run.
    let judge = cell(&all, "judge");
    assert_eq!(
        judge
            .watches
            .iter()
            .map(|w| (w.name.as_str(), w.list))
            .collect::<Vec<_>>(),
        [("plan", Listed::Watches)]
    );
    assert!(judge.reads.is_empty());
    // A group a cell reads is kept by its name, with its blocks.
    let mut grouped = plan_takes("watches = [\"request\"]\nreads = [\"heard\"]");
    grouped.flow.push_str("\n[groups]\nheard = [\"opinions\"]\n");
    let read = compiled(&grouped);
    assert_eq!(
        cell(&read, "plan").reads,
        [Taken {
            name: "heard".to_string(),
            blocks: vec!["opinions".into()]
        }]
    );
    assert_eq!(read.every_agent, flow::EveryAgent::default());
}

#[test]
fn what_every_agent_cell_takes_is_the_engine_s_data_the_flow_names_each_in_its_kind() {
    let mut unknown = plan_takes("watches = [\"request\"]\nreads = [\"opinions\"]");
    unknown
        .flow
        .push_str("\n[every_agent]\nreads = [\"nowhere\"]\n\n[every_agent.kinds]\nnowhere = \"latest\"\n");
    let what = NoSuchData {
        name: "nowhere".to_string(),
    };
    assert_eq!(faults(&unknown), [at(FLOW_FILE, "every_agent.reads[0]", what)]);
    let mut lacking = plan_takes("watches = [\"opinions\"]");
    let plan = lacking.cells.get_mut("plan").expect("the planning cell");
    *plan = plan.replace("request = \"last_and_latest\"\n", "");
    lacking.flow.push_str("\n[every_agent]\nreads = [\"request\"]\n");
    let what = NoKind {
        block: "request".to_string(),
    };
    assert_eq!(faults(&lacking), [at(FLOW_FILE, "every_agent.reads[0]", what)]);
}

#[test]
fn a_datum_each_cell_has_its_own_of_is_made_for_the_cell_whose_id_its_name_holds() {
    let compiled = compiled_all(&answer_asks());
    let questions = &compiled.blocks[&BlockId::from("answer_questions")];
    assert_eq!(questions.file, "../data/of_a_cell/questions.toml");
    assert_eq!(questions.writers.outside.as_deref(), Some("answer"));
    assert_eq!(questions.what.as_deref(), Some("What answer asks the owner."));
    let answer = cell(&compiled, "answer");
    assert_eq!(
        runs_on(answer),
        ["comments", "plan", "answer_questions", "engineer_owner_messages"]
    );
    // Every agent cell reads each cell's questions, those of each cell that has its own.
    let mut source = answer_asks();
    source.flow.push_str(
        "\n[every_agent]\nreads = [\"{each}_questions\"]\n\n[every_agent.kinds]\n\"{each}_questions\" = \"all\"\n",
    );
    let compiled = compiled_all(&source);
    assert_eq!(
        given(cell(&compiled, "plan"))[0],
        ("answer_questions".to_string(), InputKind::All)
    );
}

// A paused work answers the owner's messages and holds an answer (decision
// a-held-back-work-holds-an-answer-and-answers-messages): both turn to the cell, but only the owner's messages to a
// line are what a paused work answers, and they and other agents' messages, not an answer, are put into a round under
// way. Fails where the owner's messages lose either mark, the agents' gain the owner's, or an answer is put in.
#[test]
fn only_the_owners_messages_to_a_line_are_what_a_paused_work_answers_and_both_kinds_of_message_are_put_in() {
    let agents = "name = \"{line}_agent_messages\"\nfrom = \"conversation\"\nrecords_entries = true\nput_in = true\n";
    let source = set(answer_asks(), "../data/of_a_line/agent_messages.toml", agents);
    let source = edit(
        source,
        "cells/answer.toml",
        "\"engineer_owner_messages\"]",
        "\"engineer_owner_messages\", \"engineer_agent_messages\"]",
    );
    let source = edit(
        source,
        "cells/answer.toml",
        "engineer_owner_messages = { new_entries = 3 }",
        "engineer_owner_messages = { new_entries = 3 }\nengineer_agent_messages = { new_entries = 3 }",
    );
    let compiled = compiled_all(&source);
    let flow = &compiled.flow;
    let [questions, owner, agents] =
        ["answer_questions", "engineer_owner_messages", "engineer_agent_messages"].map(BlockId::from);
    assert!(flow.interrupts(&questions) && flow.interrupts(&owner) && !flow.interrupts(&agents));
    assert!(!flow.is_words(&questions) && !flow.is_words(&agents));
    assert!(flow.is_words(&owner));
    assert!(!flow.is_words(&BlockId::from("request")));
    assert!(flow.puts_in(&owner) && flow.puts_in(&agents) && !flow.puts_in(&questions));
}

// A messages task handles each of its line's queues and nothing else (decision
// a-line-that-stops-applying-handles-its-messages-read-only). A line whose cells ask the owner nothing takes no
// messages of the owner's (principle who-asks-can-be-spoken-to), and its messages task watches other agents' alone;
// where a cell of the line takes the owner's messages too, a task that leaves them out is refused. Fails where a
// messages task must watch the owner's messages on every line, or may leave a queue of its line unhandled.
#[test]
fn a_messages_task_watches_each_queue_its_line_takes_and_the_owners_only_where_the_line_takes_them() {
    let agents = "name = \"{line}_agent_messages\"\nfrom = \"conversation\"\nrecords_entries = true\nput_in = true\n";
    let source = set(valid(), "../data/of_a_line/agent_messages.toml", agents);
    let source = set(source, "../data/of_a_line/owner_messages.toml", OWNER_MESSAGES);
    let judge_takes = "watches = [\"plan\", \"review_agent_messages\"]";
    let source = edit(source, "cells/judge.toml", "watches = [\"plan\"]", judge_takes);
    let queue = "review_agent_messages = { new_entries = 3 }";
    let source = edit(
        source,
        "cells/judge.toml",
        "plan = \"last_and_latest\"",
        &format!("plan = \"last_and_latest\"\n{queue}"),
    );
    let task = format!(
        "title = \"Handle outstanding messages\"\nkind = \"agent\"\nline = \"review\"\n\
         messages_only = true\ntask = \"Handle the messages your line accepted.\"\n\
         watches = [\"review_agent_messages\"]\n\n[kinds]\n{queue}\n"
    );
    let source = set(source, "cells/pending.toml", &task);
    let source = edit(
        source,
        FLOW_FILE,
        "\"check\", \"merge\"]",
        "\"pending\", \"check\", \"merge\"]",
    );
    let compiled = compiled_all(&source);
    assert!(compiled.flow.messages_only(&CellId::from("pending")));
    assert!(!compiled.blocks.contains_key(&BlockId::from("review_owner_messages")));
    // The judge takes the owner's messages as well: the task that does not handle them is refused.
    let source = edit(
        source,
        "cells/judge.toml",
        judge_takes,
        "watches = [\"plan\", \"review_agent_messages\", \"review_owner_messages\"]",
    );
    let source = edit(
        source,
        "cells/judge.toml",
        queue,
        &format!("{queue}\nreview_owner_messages = {{ new_entries = 3 }}"),
    );
    assert_eq!(
        faults_with(&source, &has_all()),
        [at("cells/pending.toml", "messages_only", InvalidMessagesTask)]
    );
}

#[test]
fn a_cell_that_asks_the_owner_asks_in_its_own_questions_watched_on_its_line_by_a_cell_the_owner_speaks_to() {
    // Another cell's questions are not a cell's to write.
    let source = plan_takes("watches = [\"request\"]\nreads = [\"opinions\"]");
    let mut source = edit(
        source,
        "cells/plan.toml",
        "outputs = [\"plan\"]",
        "outputs = [\"plan\", \"answer_questions\"]",
    );
    for (path, text) in answer_asks().files.into_iter().filter(|(p, _)| p.contains("of_a_")) {
        source.files.insert(path, text);
    }
    let answer = answer_asks().cells["answer"].clone();
    source.cells.insert("answer".to_string(), answer);
    let what = NotItsOwn {
        block: "answer_questions".to_string(),
    };
    assert_eq!(
        faults_with(&source, &has_all()),
        [at("cells/plan.toml", "outputs[1]", what)]
    );
    // Its own questions watched by no cell of its line: the owner's answer would run no cell.
    let unwatched = edit(
        answer_asks(),
        "cells/answer.toml",
        "watches = [\"comments\", \"plan\", \"answer_questions\", \"engineer_owner_messages\"]",
        "watches = [\"comments\", \"plan\", \"engineer_owner_messages\"]\nreads = [\"answer_questions\"]",
    );
    let what = AsksWithNoAnswer {
        block: "answer_questions".to_string(),
    };
    assert_eq!(
        faults_with(&unwatched, &has_all()),
        [at("cells/answer.toml", "outputs[1]", what)]
    );
    // Asking where no cell that watches its questions watches its line's owner messages: the owner's messages about
    // its question would reach no cell that the answer runs.
    let mute = edit(
        answer_asks(),
        "cells/answer.toml",
        "watches = [\"comments\", \"plan\", \"answer_questions\", \"engineer_owner_messages\"]",
        "watches = [\"comments\", \"plan\", \"answer_questions\"]",
    );
    let mute = edit(
        mute,
        "cells/answer.toml",
        "\nengineer_owner_messages = { new_entries = 3 }",
        "",
    );
    let what = AsksAndCannotBeSpokenTo {
        block: "answer_questions".to_string(),
    };
    assert_eq!(
        faults_with(&mute, &has_all()),
        [at("cells/answer.toml", "outputs[1]", what)]
    );
}

// A cell's questions may be watched by another cell of its line in its place (decision
// a-cell-that-asks-has-its-own-questions): the answer runs that cell, which the owner must be able to speak to; a cell
// of another line that watches them answers nothing for it. Fails where a watcher on the line is not taken, its being
// spoken to is not checked, or a watcher of another line is taken.
#[test]
fn a_cell_s_questions_may_be_watched_by_another_cell_of_its_line_that_the_owner_speaks_to() {
    // The answering cell no longer watches its questions; the design cell, on its line, watches them and its line's
    // owner messages.
    let source = edit(
        answer_asks(),
        "cells/answer.toml",
        "watches = [\"comments\", \"plan\", \"answer_questions\", \"engineer_owner_messages\"]",
        "watches = [\"comments\", \"plan\"]",
    );
    let source = edit(
        source,
        "cells/answer.toml",
        "answer_questions = \"all\"\nengineer_owner_messages = { new_entries = 3 }",
        "",
    );
    // The design cell, on the answering cell's line, watching its questions and, where it is spoken to, the line's
    // owner messages; its table of kinds is the last of its file.
    let on_line = |line: &str, spoken: bool| {
        let (watches, kinds) = match spoken {
            true => (
                "[\"plan\", \"answer_questions\", \"engineer_owner_messages\"]",
                "answer_questions = \"all\"\nengineer_owner_messages = { new_entries = 3 }\n",
            ),
            false => ("[\"plan\", \"answer_questions\"]", "answer_questions = \"all\"\n"),
        };
        let design = edit(source.clone(), "cells/design.toml", "[\"plan\"]", watches);
        let mut design = edit(design, "cells/design.toml", "\"engineer\"", &format!("\"{line}\""));
        design.cells.get_mut("design").expect("the design cell").push_str(kinds);
        design
    };
    compiled_all(&on_line("engineer", true));
    let what = AsksAndCannotBeSpokenTo {
        block: "answer_questions".to_string(),
    };
    assert_eq!(
        faults_with(&on_line("engineer", false), &has_all()),
        [at("cells/answer.toml", "outputs[1]", what)]
    );
    let what = AsksWithNoAnswer {
        block: "answer_questions".to_string(),
    };
    assert_eq!(
        faults_with(&on_line("review", false), &has_all()),
        [at("cells/answer.toml", "outputs[1]", what)]
    );
}

#[test]
fn the_engine_asks_in_a_cell_that_can_change_the_work_and_be_spoken_to() {
    let source = edit(
        answer_asks(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"main\"]\nengine_asks_in = \"answer\"",
    );
    assert_eq!(compiled_all(&source).engine_asks_in, Some(CellId::from("answer")));
    // The judge watches no owner's messages: it cannot be spoken to.
    let judge = edit(
        source.clone(),
        FLOW_FILE,
        "engine_asks_in = \"answer\"",
        "engine_asks_in = \"judge\"",
    );
    let what = CannotBeAskedIn {
        cell: "judge".to_string(),
    };
    assert_eq!(faults_with(&judge, &has_all()), [at(FLOW_FILE, "engine_asks_in", what)]);
    let nobody = edit(
        source,
        FLOW_FILE,
        "engine_asks_in = \"answer\"",
        "engine_asks_in = \"nobody\"",
    );
    let what = NoCellFile {
        cell: "nobody".to_string(),
    };
    assert_eq!(
        faults_with(&nobody, &has_all()),
        [at(FLOW_FILE, "engine_asks_in", what)]
    );
}

#[test]
fn the_item_s_card_shows_data_of_the_flow_in_the_order_it_names_them() {
    let source = edit(
        valid(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"main\"]\ncard = [\"request\", \"plan\"]",
    );
    assert_eq!(
        compiled(&source).card,
        [
            CardEntry::Datum(BlockId::from("request")),
            CardEntry::Datum(BlockId::from("plan"))
        ]
    );
    let unknown = edit(
        valid(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"main\"]\ncard = [\"request\", \"nowhere\"]",
    );
    let what = NoSuchBlock {
        block: "nowhere".to_string(),
    };
    assert_eq!(faults(&unknown), [at(FLOW_FILE, "card[1]", what)]);
    // A datum named twice is refused at its second naming.
    let twice = edit(
        valid(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"main\"]\ncard = [\"request\", \"plan\", \"request\"]",
    );
    let what = Twice {
        name: "request".to_string(),
    };
    assert_eq!(faults(&twice), [at(FLOW_FILE, "card[2]", what)]);
}

// Beside data, the card names the parts the page shows of every work, each by its mark and a word, in the order it
// names them; a marked name that is none of those parts is refused with a fault of its own, as are the parts the page
// shows no more, and a part's word without its mark is read as a datum. Fails where a part is refused, its place in
// the order is lost, an unknown or retired part compiles or is refused as no datum, or an unmarked word is taken for a
// part.
#[test]
fn the_item_s_card_names_the_parts_the_page_shows_of_every_work_beside_data() {
    let card = |names: &str| {
        let to = format!("data = [\"request\", \"main\"]\ncard = [{names}]");
        edit(valid(), FLOW_FILE, "data = [\"request\", \"main\"]", &to)
    };
    assert_eq!(
        compiled(&card("\"@did\", \"request\", \"@talk\"")).card,
        [
            CardEntry::Part(CardPart::Did),
            CardEntry::Datum(BlockId::from("request")),
            CardEntry::Part(CardPart::Talk)
        ]
    );
    for retired in CardPart::RETIRED {
        let what = NoSuchCardPart {
            name: retired.to_string(),
        };
        assert_eq!(
            faults(&card(&format!("\"request\", \"{retired}\""))),
            [at(FLOW_FILE, "card[1]", what)]
        );
    }
    let what = NoSuchCardPart {
        name: "@later".to_string(),
    };
    assert_eq!(
        faults(&card("\"request\", \"@later\"")),
        [at(FLOW_FILE, "card[1]", what)]
    );
    let what = NoSuchBlock {
        block: "talk".to_string(),
    };
    assert_eq!(faults(&card("\"talk\"")), [at(FLOW_FILE, "card[0]", what)]);
}

// The card may name a section: a table of a title, as the page shows it, the data drawn under it, the first the one it
// shows and each later one inside it, and whether it starts folded. It compiles in its place among the names, its data
// in order. A section with no title, or no data, is refused; so is a part in a section, which is no datum; a datum not
// of the flow; a datum the card names twice, in a section or beside it; and a line's owner or agent messages, in a
// section or beside it, which the page draws as messages of the item's conversation. Fails where a
// section loses its place, title, data or fold, or one the page could not draw compiles.
#[test]
fn the_item_s_card_names_sections_each_a_title_and_the_data_drawn_under_it() {
    let card = |entries: &str| {
        let to = format!("data = [\"request\", \"main\"]\ncard = [{entries}]");
        edit(valid(), FLOW_FILE, "data = [\"request\", \"main\"]", &to)
    };
    let section = |title: &str, data: &[&str], folded: bool| {
        CardEntry::Section(CardSection {
            title: title.to_string(),
            data: data.iter().map(|d| BlockId::from(*d)).collect(),
            folded,
        })
    };
    assert_eq!(
        compiled(&card(
            "\"@talk\", { title = \"The plan\", data = [\"plan\", \"request\"] }, { title = \"Notes\", data = [\"design\"], folded = true }"
        ))
        .card,
        [
            CardEntry::Part(CardPart::Talk),
            section("The plan", &["plan", "request"], false),
            section("Notes", &["design"], true),
        ]
    );
    let refused = |entries: &str| faults(&card(entries));
    assert_eq!(
        refused("{ title = \" \", data = [\"plan\"] }"),
        [at(FLOW_FILE, "card[0].title", SectionUntitled)]
    );
    let what = EmptySection {
        title: "The plan".to_string(),
    };
    assert_eq!(
        refused("{ title = \"The plan\", data = [] }"),
        [at(FLOW_FILE, "card[0].data", what)]
    );
    let what = PartInSection {
        name: "@talk".to_string(),
    };
    assert_eq!(
        refused("{ title = \"The plan\", data = [\"plan\", \"@talk\"] }"),
        [at(FLOW_FILE, "card[0].data[1]", what)]
    );
    let what = NoSuchBlock {
        block: "nowhere".to_string(),
    };
    assert_eq!(
        refused("{ title = \"The plan\", data = [\"nowhere\"] }"),
        [at(FLOW_FILE, "card[0].data[0]", what)]
    );
    let spoken = |entries: &str| {
        let to = format!("data = [\"request\", \"main\"]\ncard = [{entries}]");
        faults_with(
            &edit(answer_asks(), FLOW_FILE, "data = [\"request\", \"main\"]", &to),
            &has_all(),
        )
    };
    let what = || ConversationOnCard {
        block: "engineer_owner_messages".to_string(),
    };
    assert_eq!(
        spoken("\"engineer_owner_messages\""),
        [at(FLOW_FILE, "card[0]", what())]
    );
    assert_eq!(
        spoken("{ title = \"The answer\", data = [\"answer_questions\", \"engineer_owner_messages\"] }"),
        [at(FLOW_FILE, "card[0].data[1]", what())]
    );
    // The engineer's flow has the owner's and other agents' messages to each of its lines.
    let on_card = |entries: &str| {
        let to = format!("card = [{entries}]");
        let source = edit(engineer(), FLOW_FILE, "card = [\"background\", \"plan_owner\"]", &to);
        faults_with(&source, &engineers_has())
    };
    let what = |block: &str| ConversationOnCard {
        block: block.to_string(),
    };
    assert_eq!(
        on_card("\"background\", \"engineer_owner_messages\""),
        [at(FLOW_FILE, "card[1]", what("engineer_owner_messages"))]
    );
    assert_eq!(
        on_card("{ title = \"Messages\", data = [\"background\", \"engineer_agent_messages\"] }"),
        [at(FLOW_FILE, "card[0].data[1]", what("engineer_agent_messages"))]
    );
    let what = Twice {
        name: "plan".to_string(),
    };
    assert_eq!(
        refused("\"plan\", { title = \"The plan\", data = [\"request\", \"plan\"] }"),
        [at(FLOW_FILE, "card[1].data[1]", what)]
    );
    // Two sections of one title could not be told apart on the page.
    let what = Twice {
        name: "The plan".to_string(),
    };
    assert_eq!(
        refused("{ title = \"The plan\", data = [\"plan\"] }, { title = \"The plan\", data = [\"request\"] }"),
        [at(FLOW_FILE, "card[1].title", what)]
    );
}

// A datum each cell has its own of is named by what its file writes, which holds `{cell}`: a file that writes no name,
// or one that holds no `{cell}`, would make the same datum for every cell, so it is refused in its own file, saying
// which placeholder it lacks.
#[test]
fn the_name_a_file_of_a_datum_of_a_cell_s_own_writes_holds_what_stands_for_whose_own_it_is() {
    let questions = "../data/of_a_cell/questions.toml";
    for text in ["from = \"answer\"\n", "name = \"questions\"\nfrom = \"answer\"\n"] {
        let what = MissingPlaceholder {
            placeholder: "{cell}".to_string(),
        };
        let source = set(valid(), questions, text);
        assert_eq!(
            faults_with(&source, &has_all()),
            [at(questions, "name", what)],
            "{text}"
        );
    }
}

// Two files that write one name make one datum twice: the second, by the order of the paths, is refused naming the first.
#[test]
fn two_files_of_data_of_a_cell_s_own_that_write_one_name_are_refused_on_the_second() {
    let questions = "../data/of_a_cell/questions.toml";
    let asked = "../data/of_a_cell/whats_asked.toml";
    let source = set(valid(), questions, "name = \"{cell}_asked\"\nfrom = \"answer\"\n");
    let source = set(source, asked, "name = \"{cell}_asked\"\nfrom = \"answer\"\n");
    let what = DefinedTwice {
        name: "{cell}_asked".to_string(),
        also: questions.to_string(),
    };
    assert_eq!(faults_with(&source, &has_all()), [at(asked, "name", what)]);
}

// An engine cell has no kinds: it is given nothing, so a kind of a datum it watches is refused beside the datum.
#[test]
fn an_engine_cell_that_names_a_kind_of_what_it_watches_is_refused_at_the_kind() {
    let mut source = valid();
    source
        .cells
        .get_mut("check")
        .expect("the check")
        .push_str("\n[kinds]\nmain = \"latest\"\n");
    let what = EngineIsGiven {
        block: "main".to_string(),
    };
    assert_eq!(faults(&source), [at("cells/check.toml", "kinds.main", what)]);
}

// A cell is asked in only if it can change the work and be spoken to: the owner's answer and messages would reach no one
// if it were a cell of the engine, or one of a line that only reads.
#[test]
fn the_engine_asks_in_no_cell_of_the_engine_and_none_of_a_line_that_only_reads() {
    let source = edit(
        answer_asks(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"main\"]\nengine_asks_in = \"check\"",
    );
    let what = CannotBeAskedIn {
        cell: "check".to_string(),
    };
    assert_eq!(
        faults_with(&source, &has_all()),
        [at(FLOW_FILE, "engine_asks_in", what)]
    );
    let source = edit(
        answer_asks(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"main\"]\nengine_asks_in = \"answer\"",
    );
    assert!(compiled_all(&source).engine_asks_in.is_some());
    let reading = set(source, "lines/engineer.toml", "reads_only = true");
    let what = CannotBeAskedIn {
        cell: "answer".to_string(),
    };
    assert_eq!(
        faults_with(&reading, &has_all()),
        [at(FLOW_FILE, "engine_asks_in", what)]
    );
}

/// The answering cell of [`answer_asks`] given its questions and its line's owner messages, and the comments and the
/// plan it watches, in these kinds as written, in place of those it is given them in.
fn answer_given(questions: &str, owner: &str, comments: &str, plan: &str) -> Source {
    let kinds = "comments = \"last_and_latest\"\nplan = \"last_and_latest\"\n\
                 answer_questions = \"all\"\nengineer_owner_messages = { new_entries = 3 }";
    let given = format!(
        "comments = {comments}\nplan = {plan}\nanswer_questions = {questions}\nengineer_owner_messages = {owner}"
    );
    edit(answer_asks(), "cells/answer.toml", kinds, &given)
}

// A record of entries, as a cell's questions, may be given as its latest entries, so many as its cell's file says,
// and a cell's questions as those that stand open and those answered since the cell last worked from them (design
// document `data-and-context`, 17). A line's owner messages are a record of entries too, given only as its new entries.
#[test]
fn a_record_of_entries_is_taken_as_its_latest_entries_and_a_cells_questions_as_those_open_and_newly_answered() {
    let latest = "\"last_and_latest\"";
    let source = answer_given("\"open_and_newly_answered\"", "{ new_entries = 3 }", latest, latest);
    let taken = given(cell(&compiled_all(&source), "answer"));
    let open = ("answer_questions".to_string(), InputKind::OpenAndNewlyAnswered);
    assert!(taken.contains(&open), "{taken:?}");
    let questions = answer_given("{ latest_entries = 5 }", "{ new_entries = 3 }", latest, latest);
    let taken = given(cell(&compiled_all(&questions), "answer"));
    let five = InputKind::LatestEntries(NonZeroU32::new(5).expect("five is not zero"));
    assert!(taken.contains(&("answer_questions".to_string(), five)), "{taken:?}");
}

// The latest entries of what is no record of entries, and the open and newly answered questions of what is no cell's
// questions, a line's owner messages among them, are refused, each where its kind is written, and a line's owner
// messages given otherwise than as their new entries are refused where the cell names what it watches; a count of none
// cannot be read.
#[test]
fn the_latest_entries_of_what_is_no_record_and_the_open_questions_of_what_are_no_questions_are_refused() {
    let open = "\"open_and_newly_answered\"";
    let source = answer_given("\"all\"", open, "{ latest_entries = 3 }", open);
    let file = "cells/answer.toml";
    let no_questions = |block: &str| NotQuestions {
        block: block.to_string(),
    };
    let no_record = |block: &str| NotARecord {
        block: block.to_string(),
    };
    assert_eq!(
        faults_with(&source, &has_all()),
        [
            at(file, "kinds.comments", no_record("comments")),
            at(
                file,
                "kinds.engineer_owner_messages",
                no_questions("engineer_owner_messages")
            ),
            at(file, "kinds.plan", no_questions("plan")),
            at(
                file,
                "watches",
                Unreadable {
                    message:
                        "take `engineer_owner_messages` on its own line only, as new entries where a cell watches it, \
                              else as latest entries"
                            .to_string(),
                },
            ),
        ]
    );
    let none = edit(
        valid(),
        file,
        "comments = \"last_and_latest\"",
        "comments = { latest_entries = 0 }",
    );
    let message = unreadable(&none, file);
    assert!(message.contains("nonzero"), "{message}");
}

/// The valid definition with the kind of what the answering cell is given of its comments written as `kind`.
fn comments_given_as(kind: &str) -> Source {
    edit(
        valid(),
        "cells/answer.toml",
        "comments = \"last_and_latest\"",
        &format!("comments = {kind}"),
    )
}

// A counted kind is a table of exactly one of the two counts: a table of both counts or of none, and a count's name
// written bare, are each refused where the kind is written, with what the kind may be. Every case is checked before
// one is said, so that a run shows each that is wrong.
#[test]
fn a_counted_kind_of_both_counts_or_none_or_a_count_s_name_alone_is_refused_where_it_is_written() {
    let one_count = "exactly one of `latest_entries` and `new_entries`";
    let wrong: Vec<String> = [
        ("{ latest_entries = 3, new_entries = 3 }", one_count),
        ("{}", one_count),
        (
            "\"latest_entries\"",
            "an input kind name or a table with one entry count",
        ),
    ]
    .into_iter()
    .filter_map(|(kind, said)| {
        let message = unreadable(&comments_given_as(kind), "cells/answer.toml");
        (!message.contains(said)).then(|| format!("{kind}: {message}"))
    })
    .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// A key beside the count of a counted kind is named as one the format does not have, as in any other table.
#[test]
fn a_key_beside_the_count_of_a_counted_kind_is_named_as_one_the_format_does_not_have() {
    let source = comments_given_as("{ latest_entries = 3, extra = 1 }");
    unknown_key(&source, "cells/answer.toml", "extra");
}

// What every agent cell reads takes the two kinds on the data they fit, and is refused them on another, where
// `[every_agent.kinds]` writes the kind.
#[test]
fn what_every_agent_cell_reads_takes_the_latest_entries_and_the_open_questions_only_of_the_data_they_fit() {
    let every = |kinds: &str| {
        let mut source = answer_asks();
        source
            .flow
            .push_str("\n[every_agent]\nreads = [\"{each}_questions\", \"request\"]\n");
        source.flow.push_str("\n[every_agent.kinds]\n");
        source.flow.push_str(kinds);
        source
    };
    let fits = every("\"{each}_questions\" = \"open_and_newly_answered\"\nrequest = \"latest\"\n");
    let taken = given(cell(&compiled_all(&fits), "plan"));
    let open = ("answer_questions".to_string(), InputKind::OpenAndNewlyAnswered);
    assert!(taken.contains(&open), "{taken:?}");
    let refused = |kind: &str| {
        let unfit = every(&format!("\"{{each}}_questions\" = \"all\"\nrequest = {kind}\n"));
        faults_with(&unfit, &has_all())
    };
    let request = NotARecord {
        block: "request".to_string(),
    };
    assert_eq!(
        refused("{ latest_entries = 2 }"),
        [at(FLOW_FILE, "every_agent.kinds.request", request)]
    );
    let request = NotQuestions {
        block: "request".to_string(),
    };
    assert_eq!(
        refused("\"open_and_newly_answered\""),
        [at(FLOW_FILE, "every_agent.kinds.request", request)]
    );
    // The open and answered questions are taken and refused as the open and newly answered ones are.
    let fits = every("\"{each}_questions\" = \"open_and_answered\"\nrequest = \"latest\"\n");
    let taken = given(cell(&compiled_all(&fits), "plan"));
    let answered = ("answer_questions".to_string(), InputKind::OpenAndAnswered);
    assert!(taken.contains(&answered), "{taken:?}");
    let request = NotQuestions {
        block: "request".to_string(),
    };
    assert_eq!(
        refused("\"open_and_answered\""),
        [at(FLOW_FILE, "every_agent.kinds.request", request)]
    );
}

#[test]
fn project_notices_only_allow_the_latest_input_kind() {
    let mut shared = engineer();
    shared.flow = shared
        .flow
        .replace("project_notice = \"latest\"", "project_notice = \"all\"");
    let faults = faults_with(&shared, &engineers_has());
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].field, "every_agent.kinds.project_notice");

    let mut own = engineer();
    let cell = own.cells.get_mut("I1").expect("the implementation cell");
    *cell = cell.replace("reads = [", "reads = [\"project_notice\", ");
    cell.push_str("\nproject_notice = \"last_and_latest\"\n");
    let faults = faults_with(&own, &engineers_has());
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].field, "kinds.project_notice");
}

// The notice plan says a notice is read-only and cannot make a round due.
#[test]
fn a_project_notice_cannot_be_watched_directly_or_through_a_group() {
    for watched in ["project_notice", "briefing"] {
        let mut source = engineer();
        if watched == "briefing" {
            source.flow = source
                .flow
                .replace("[groups]\n", "[groups]\nbriefing = [\"project_notice\"]\n");
        }
        let cell = source.cells.get_mut("I1").expect("the implementation cell");
        *cell = cell.replace("watches = [\n", &format!("watches = [\n  \"{watched}\",\n"));
        cell.push_str("\nproject_notice = \"latest\"\n");
        let faults = faults_with(&source, &engineers_has());
        assert!(
            faults
                .iter()
                .any(|fault| { fault.field == "watches[0]" && matches!(fault.what, WatchesProjectNotice) }),
            "{watched}: {faults:?}"
        );
    }
}
