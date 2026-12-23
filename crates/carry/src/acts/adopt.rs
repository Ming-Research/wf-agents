//! The engine's act `adopt`: it writes, as its cell's output, the version of the block its cell watches that its run
//! began from, as it is, and after it the owner's answer it follows, which the test of an answer of its cell's
//! condition reads (decision the-engine-adopts-what-the-owner-said-to-follow). The cell is passed while that answer is
//! not given, so that it holds back no cell after it. The act names no block of its own: the cell's file says what it
//! watches, what it writes and which answer it runs on. It does nothing outside the engine.

use decide::{Answer, Cell, Condition, RunId, Test, TestKind};
use flow::Compiled;
use flow::agents::{Adopt, fill};
use work::{Handed, Question, Work};

use crate::host::Failed;

/// The tests of an answer of the cell's condition, each with the answer it looks for.
fn followed_by<'f>(flow: &'f Compiled, cell: &'f Cell) -> Vec<(&'f Test, &'f Answer)> {
    (cell.applies.iter())
        .filter_map(|key| match key {
            Condition::Test(name) => flow.flow.tests().get(name),
            Condition::Is { .. } => None,
        })
        .filter(|test| test.kind == TestKind::Answered)
        .filter_map(|test| Some((test, test.answer.as_ref()?)))
        .collect()
}

/// What is wrong with a cell of `adopt`, each in words: it watches one block, whose version it writes; it writes one
/// block; and its condition names one test of an answer, which reads the block it watches and no other, so that the
/// answer it follows is one to the question asked about the version it writes. As its condition, and not as a
/// precondition, the test passes the cell while the answer is not given, and holds back no cell after it. That it
/// writes no choice is said with the other acts ([`super::faults`]).
pub(crate) fn faults(flow: &Compiled, cell: &Cell) -> Vec<String> {
    let mut faults = Vec::new();
    if cell.runs_on.len() != 1 {
        faults.push(format!(
            "it must watch one block, the one whose version it writes, and watches {}",
            cell.runs_on.len()
        ));
    }
    if cell.outputs.len() != 1 {
        faults.push(format!("it must write one block, and writes {}", cell.outputs.len()));
    }
    match followed_by(flow, cell).as_slice() {
        [(test, _)] if test.reads != cell.runs_on => {
            let what = "the test of an answer its condition names must read the block it watches and no other";
            faults.push(what.to_string());
        }
        [_] => {}
        tests => faults.push(format!(
            "its condition must name one test of an answer, and names {}",
            tests.len()
        )),
    }
    faults
}

/// What the act hands in for the run, as `agents/acts/adopt.toml` words it: the version of the block its cell watches
/// that the run began from, whole, and after it the owner's answer the test of an answer of its cell's condition reads,
/// by the question's name, the version answered, by its number among the versions of its cell's questions, and the
/// option taken, with what it does. Where the flow or the records do not give that, which the check of the flow and the
/// walk do not let come about, the act adopts nothing: the round fails, and the work waits for the owner with why.
pub(crate) fn adopted(flow: &Compiled, work: &Work, run: RunId, words: &Adopt) -> Result<Vec<Handed>, Failed> {
    let refused = |why: String| Failed::refused(format!("the act adopt adopts nothing: {why}"));
    let records = &work.records;
    let Some(started) = records.started.iter().find(|s| s.run == run) else {
        return Err(refused(format!("the run {} has not started", run.0)));
    };
    let Some(cell) = flow.flow.place(&started.cell).map(|i| &flow.flow.cells()[i]) else {
        return Err(refused(format!("the flow {} has no cell {}", flow.name, started.cell)));
    };
    let ([watched], [output]) = (cell.runs_on.as_slice(), cell.outputs.as_slice()) else {
        return Err(refused(format!(
            "the cell {} does not watch one block and write one",
            cell.id
        )));
    };
    let tests = followed_by(flow, cell);
    let [(test, answer)] = tests.as_slice() else {
        return Err(refused(format!(
            "the condition of the cell {} does not name one test of an answer",
            cell.id
        )));
    };
    let Some(version) = started.basis.get(watched).copied().flatten() else {
        return Err(refused(format!("the run began from no version of {watched}")));
    };
    let kept = work.content(watched, version).map_err(|why| refused(why.to_string()))?;
    let Some(text) = kept else {
        return Err(refused(format!(
            "no content is kept of the version of {watched} the run began from"
        )));
    };
    // The answer is to the question asked about the very version written: what the test reads, as the run began.
    let about: Vec<_> = (test.reads.iter())
        .map(|block| started.basis.get(block).copied().flatten())
        .collect();
    let Some(taken) = decide::questions::followed(records, answer, &about) else {
        let (question, option) = (&answer.question, answer.option);
        return Err(refused(format!(
            "the owner has not answered the question {question} with option {option} about the version of {watched} \
             the run began from"
        )));
    };
    let asked = (records.questions.iter()).find(|q| q.name == answer.question && q.at == taken.version);
    let number = asked.and_then(|q| engine::asked::number_of(flow, records, &q.cell, q.at));
    let does = match asked.and_then(|q| work.question(q)) {
        Some(Question::Asked { options, .. }) => (taken.option as usize)
            .checked_sub(1)
            .and_then(|i| options.get(i))
            .map(|way| way.does.as_str()),
        _ => None,
    };
    let (Some(number), Some(does)) = (number, does) else {
        return Err(refused(format!(
            "the version of the question {} the owner answered, or its option {}, is not kept",
            answer.question, taken.option
        )));
    };
    let (number, option) = (number.to_string(), taken.option.to_string());
    let places = [
        ("text", &text[..]),
        ("question", answer.question.as_str()),
        ("version", number.as_str()),
        ("option", option.as_str()),
        ("does", does),
    ];
    Ok(vec![Handed {
        block: output.clone(),
        content: fill(&words.text, &places),
        matters: true,
        value: None,
    }])
}

#[cfg(test)]
mod tests {
    //! The act on a work taken through the engine's own loop (`engine::handle`), on a flow whose blocks have names of
    //! their own, so that the act is seen to take what it reads and writes from the cell's file: a cell drafts the
    //! rules, and the engine asks the owner, in the drafting cell's questions and in the words the test of the act's
    //! condition gives, whether the work is to follow the draft, not waiting for the answer; the act's cell runs where
    //! the owner answered so about the latest draft, its condition, and writes it as the rules; a last cell keeps by
    //! them and by what happens, and is not held back by the act's cell while that answer is not given.

    use decide::{BlockId, Outsider};
    use engine::{Came, Effect, Event, Spent, Time, handle};
    use flow::{Has, Source, compile};

    use super::*;

    /// The questions block a cell has its own of, written by the engine's source of answers, in these words.
    const QUESTIONS: &str = r#"
from = "answer"
records_entries = true
interrupts = true
shown = true

[writes]
text = "{question}, {version}: {option}, {does}."
asked = "{question}, {version}: {ask}{options}{recommends}{waits}"
asked_anew = "{question}, {version} for {was}: {ask}{options}{recommends}{waits}"
option = " [{option}. {does}]"
recommends = " Recommends {option}."
waits = " Waits."
goes_on = " Goes on."
withdrawn = "{question}, {version}: {was} withdrawn.{reason}"
why = " Why: {why}"
"#;

    /// The words block a cell has its own of, written by the engine's source of the owner's words.
    const WORDS: &str = "from = \"words\"\nrecords_entries = true\ninterrupts = true\n\n\
                         [writes]\nowner = \"The owner: {words}\"\nreply = \"{reply}\"\n";

    /// The drafting cell, which a change the owner asks for runs, and which asks the owner; the act's cell, which runs
    /// where the test `followed` holds, its condition, and writes the draft as the rules; a cell that keeps by the
    /// rules and by what happens, which the owner writes here; and a last cell, which only the closing of the work
    /// runs, which no test writes, so that the work does not end once the cell before it has run.
    fn adopting() -> Compiled {
        let draft = r#"
            title = "Draft"
            kind = "agent"
            line = "main"
            task = "Draft the rules the change asks for."
            watches = ["change", "draft_questions", "draft_words", "main_owner_messages"]
            outputs = ["proposal", "draft_questions", "draft_words"]

            [kinds]
            change = "latest"
            draft_questions = "all"
            draft_words = "all"
            main_owner_messages = { new_entries = 3 }
        "#;
        let adopt = r#"
            title = "Adopt"
            kind = "engine"
            act = "adopt"
            when = { test = "followed" }
            watches = ["proposal"]
            outputs = ["rules"]
        "#;
        let keep = r#"
            title = "Keep"
            kind = "agent"
            line = "main"
            task = "Keep the work by the rules."
            watches = ["rules", "events"]
            outputs = ["notes"]

            [kinds]
            rules = "latest"
            events = "latest"
        "#;
        let end = r#"
            title = "End"
            kind = "agent"
            line = "main"
            task = "Close the work."
            watches = ["closing"]

            [kinds]
            closing = "latest"
        "#;
        let followed = "says = \"The owner said to follow the latest proposal\"\nkind = \"answered\"\n\
                        reads = [\"proposal\"]\nquestion = { name = \"follow\", asked_in = \"draft\", option = 1, \
                        ask = \"Is the work to follow this draft?\", options = [{ does = \"follow\", follows = \
                        \"the draft becomes the rules\" }, { does = \"do not follow\", follows = \
                        \"the draft is written again\" }] }\n";
        let files = [
            ("lines/main.toml", ""),
            ("blocks/change.toml", "from = \"owner\"\n"),
            ("blocks/events.toml", "from = \"owner\"\n"),
            ("blocks/closing.toml", "from = \"owner\"\n"),
            ("blocks/proposal.toml", ""),
            ("blocks/rules.toml", ""),
            ("blocks/notes.toml", "shown = true\n"),
            ("blocks/draft_questions.toml", QUESTIONS),
            ("blocks/draft_words.toml", WORDS),
            (
                "../data/of_a_line/owner_messages.toml",
                include_str!("../../../../flow/data/of_a_line/owner_messages.toml"),
            ),
            ("tests/followed.toml", followed),
        ];
        let source = Source {
            flow: "name = \"adopting\"\norder = [\"draft\", \"adopt\", \"keep\", \"end\"]\n[limits]\nruns = 3\n\
                   returns = 2\ncalls = 3\nleaves = 3\n"
                .to_string(),
            cells: [("draft", draft), ("adopt", adopt), ("keep", keep), ("end", end)]
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            files: files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect(),
        };
        let has = Has {
            sources: ["answer".to_string(), "words".to_string(), "conversation".to_string()].into(),
            acts: ["adopt".to_string()].into(),
            ..Default::default()
        };
        compile(&source, &has)
            .unwrap_or_else(|faults| panic!("the definition does not compile: {}", test_support::short(&faults)))
    }

    /// A work on the flow, taken through the engine's loop.
    struct W {
        flow: Compiled,
        work: Work,
        clock: u64,
    }

    impl W {
        fn new() -> Self {
            W {
                flow: adopting(),
                work: Work::default(),
                clock: 1_800_000_000_000,
            }
        }

        /// Takes the event, which the loop must take, and gives what is to be done.
        fn on(&mut self, event: Event) -> Vec<Effect> {
            let now = Time(self.clock);
            self.clock += 1000;
            handle(&self.flow, &mut self.work, now.into(), event).expect("the event is taken")
        }

        /// The round of the run ends with what came back.
        fn returns(&mut self, run: RunId, came: Came) -> Vec<Effect> {
            self.on(Event::Returned {
                run,
                came,
                spent: Spent::NOTHING,
            })
        }

        /// The owner answers the latest version of the question `follow`, taking the option.
        fn answers(&mut self, option: u64) -> Vec<Effect> {
            let latest = (self.work.records.questions.iter())
                .filter(|q| q.name == "follow")
                .max_by_key(|q| q.at)
                .expect("the question was asked");
            let version = engine::asked::number_of(&self.flow, &self.work.records, &latest.cell, latest.at);
            self.on(Event::Answer {
                question: "follow".to_string(),
                version: version.expect("a version of the cell's questions"),
                option,
                why: None,
            })
        }

        /// The act's round of the run, carried out as the act does it, and handed in.
        fn adopts(&mut self, run: RunId) -> Vec<Effect> {
            let handed = adopted(&self.flow, &self.work, run, &super::super::words().adopt).expect("the act adopts");
            self.returns(run, Came::hands_in(handed))
        }

        /// The latest version of the block a run wrote, as a run started now would begin from it.
        fn latest_written(&self, block: &BlockId) -> Option<decide::Seq> {
            (self.work.records.finished.iter())
                .filter(|f| f.writes.iter().any(|w| &w.block == block))
                .map(|f| f.at)
                .max()
        }

        /// The content of the latest version of the block a run wrote.
        fn latest(&self, block: &str) -> Option<String> {
            let block = BlockId::from(block);
            let at = self.latest_written(&block)?;
            self.work
                .contents
                .get(&(block, at))
                .map(|c| c.read().expect("the text is held").to_string())
        }
    }

    /// The one round the engine gives to be done: its run and its cell.
    fn round(effects: &[Effect]) -> (RunId, String) {
        match effects {
            [Effect::Round { run, cell, .. }] => (*run, cell.0.clone()),
            other => panic!("not one round: {other:?}"),
        }
    }

    /// The drafting cell's return: the proposal, and no question. The engine asks whether to follow it.
    fn drafts(proposal: &str) -> Came {
        Came::hands_in(vec![Handed {
            block: "proposal".into(),
            content: proposal.to_string(),
            matters: true,
            value: None,
        }])
    }

    /// The drafting cell, entered for the owner's answer, deals with it and hands in nothing.
    fn takes_the_answer() -> Came {
        Came::works(vec!["draft_questions".into()], Vec::new())
    }

    /// The owner writes the block.
    fn owner_writes(block: &str, content: &str) -> Event {
        Event::Wrote {
            block: block.into(),
            by: Outsider::Person,
            content: content.to_string(),
            matters: true,
            value: None,
        }
    }

    /// Whether the act's cell would run on what is new to it, its condition holding.
    fn followed(w: &W) -> bool {
        decide::applies(&w.flow.flow, &w.work.records, &"adopt".into())
    }

    /// Whether a run of the act's cell ever started.
    fn adopted_ever(w: &W) -> bool {
        (w.work.records.started.iter()).any(|s| s.cell.as_str() == "adopt")
    }

    /// A work whose drafting cell handed in this proposal, which the engine asked whether to follow: the work does not
    /// wait for the answer, and nothing runs.
    fn drafted(proposal: &str) -> W {
        let mut w = W::new();
        let (run, cell) = round(&w.on(owner_writes("change", "Put the red items first.")));
        assert_eq!(cell, "draft");
        assert_eq!(
            w.returns(run, drafts(proposal)),
            [],
            "the act's cell is passed while the question is not answered"
        );
        w
    }

    // Fails before the act and the test of an answer: the flow does not compile, and nothing writes the rules.
    #[test]
    fn a_draft_the_owner_says_to_follow_is_written_as_the_rules_naming_the_answer() {
        let mut w = drafted("Red items first.");
        // The answer takes the option the question recommends: it runs no cell but the act's, whose condition it makes
        // hold.
        let (run, cell) = round(&w.answers(1));
        assert_eq!(cell, "adopt");
        let (_, cell) = round(&w.adopts(run));
        assert_eq!(cell, "keep", "the rules run the cell that keeps by them");
        assert_eq!(
            w.latest("rules").as_deref(),
            Some(
                "Red items first.\n\nThis follows the owner's answer to the question `follow`, version 1: option 1, \
                 follow."
            )
        );
    }

    #[test]
    fn a_draft_the_owner_says_not_to_follow_is_not_adopted_while_that_answer_stands() {
        let mut w = drafted("Red items first.");
        let (run, cell) = round(&w.answers(2));
        assert_eq!(cell, "draft");
        // Entered for the answer, the drafting cell hands in nothing: the act's cell is passed, and nothing runs.
        assert_eq!(w.returns(run, takes_the_answer()), []);
        assert!(!followed(&w));
        assert!(!adopted_ever(&w), "the act never ran");
        // The owner answers the same version again, now to follow it: the answer changes the option the work goes by,
        // and runs the drafting cell, which hands in nothing, and then the act's.
        let (run, cell) = round(&w.answers(1));
        assert_eq!(cell, "draft");
        let (run, cell) = round(&w.returns(run, takes_the_answer()));
        assert_eq!(cell, "adopt");
        w.adopts(run);
        assert_eq!(
            w.latest("rules").as_deref(),
            Some(
                "Red items first.\n\nThis follows the owner's answer to the question `follow`, version 1: option 1, \
                 follow."
            )
        );
    }

    // The act's cell holds back no cell after it: the cell that keeps by the rules runs while there is no draft, while
    // the question about the draft is not answered, and once the drafting cell has run for the answer not to follow.
    #[test]
    fn a_later_cell_runs_while_no_draft_exists_and_while_the_draft_is_not_answered_to_follow() {
        let mut w = W::new();
        let (run, cell) = round(&w.on(owner_writes("events", "A work merged.")));
        assert_eq!(cell, "keep", "with no draft, the act's cell is passed");
        assert_eq!(w.returns(run, Came::hands_in(Vec::new())), []);
        let (run, cell) = round(&w.on(owner_writes("change", "Put the red items first.")));
        assert_eq!(cell, "draft");
        assert_eq!(w.returns(run, drafts("Red items first.")), []);
        let (run, cell) = round(&w.on(owner_writes("events", "Another work merged.")));
        assert_eq!(cell, "keep", "the question the engine asked holds nothing");
        assert_eq!(w.returns(run, Came::hands_in(Vec::new())), []);
        let (run, cell) = round(&w.answers(2));
        assert_eq!(cell, "draft", "the answer not to follow runs the drafting cell");
        assert_eq!(
            w.on(owner_writes("events", "A third work merged.")),
            [],
            "a round is under way"
        );
        let (_, cell) = round(&w.returns(run, takes_the_answer()));
        assert_eq!(
            cell, "keep",
            "the act's cell is passed, and the later cell runs for what happened"
        );
        assert!(!adopted_ever(&w), "the act never ran");
    }

    #[test]
    fn a_draft_made_anew_for_a_no_and_answered_follow_is_adopted_and_the_one_refused_never_is() {
        let mut w = drafted("Red items first.");
        let (run, _) = round(&w.answers(2));
        // Entered for the no, the drafting cell drafts anew, which the engine asks about anew: the act's cell is
        // passed until the owner answers.
        assert_eq!(w.returns(run, drafts("Blue items first.")), []);
        assert!(!followed(&w));
        let (run, cell) = round(&w.answers(1));
        assert_eq!(cell, "adopt");
        w.adopts(run);
        // The questions of the drafting cell: the ask, the no, the ask anew and the answer to follow; the third is the
        // version answered.
        assert_eq!(
            w.latest("rules").as_deref(),
            Some(
                "Blue items first.\n\nThis follows the owner's answer to the question `follow`, version 3: option 1, \
                 follow."
            )
        );
        let adopted = (w.work.records.started.iter())
            .filter(|s| s.cell.as_str() == "adopt")
            .count();
        assert_eq!(adopted, 1, "the draft refused was never adopted");
    }

    // A draft written after the answer to follow the one before it is a new version, which the engine asks about anew:
    // the answer about the draft before it adopts nothing. Fails where an answer about an earlier draft lets the act
    // adopt a later one.
    #[test]
    fn a_draft_written_after_the_answer_to_follow_the_one_before_is_asked_about_anew_and_not_adopted() {
        let mut w = drafted("Red items first.");
        let (run, _) = round(&w.answers(2));
        assert_eq!(w.answers(1), [], "the drafting cell's round is under way");
        let (run, cell) = round(&w.returns(run, takes_the_answer()));
        assert_eq!(
            cell, "draft",
            "the answer to follow, after the no, runs the drafting cell again"
        );
        // Entered for the answer to follow, the drafting cell writes a new draft all the same.
        let effects = w.returns(
            run,
            Came::works(
                vec!["draft_questions".into()],
                vec![Handed {
                    block: "proposal".into(),
                    content: "Green items first.".to_string(),
                    matters: true,
                    value: None,
                }],
            ),
        );
        assert_eq!(effects, []);
        assert!(!followed(&w), "the act's cell is passed");
        assert_eq!(w.latest("rules"), None);
        let asked = (w.work.records.questions.iter()).filter(|q| q.name == "follow").count();
        assert_eq!(asked, 2, "the new draft is asked about anew");
    }

    #[test]
    fn the_act_adopts_nothing_where_the_owner_did_not_say_to_follow_the_version_its_run_began_from() {
        let mut w = drafted("Red items first.");
        let (run, _) = round(&w.answers(2));
        w.returns(run, takes_the_answer());
        // A run of the act started by hand, which the walk does not start: the act refuses, and says why.
        let adopt = (w.flow.flow.cells().iter())
            .find(|c| c.id.as_str() == "adopt")
            .expect("the act's cell");
        let at = w.work.records.next_place();
        let basis = adopt
            .runs_on
            .iter()
            .chain(&adopt.outputs)
            .map(|b| (b.clone(), w.latest_written(b)))
            .collect();
        w.work.records.push_started(decide::Started {
            run: RunId(99),
            cell: adopt.id.clone(),
            at,
            because: Vec::new(),
            basis,
        });
        let why = adopted(&w.flow, &w.work, RunId(99), &super::super::words().adopt).expect_err("nothing is adopted");
        assert!(why.why.contains("has not answered the question follow"), "{}", why.why);
    }

    #[test]
    fn a_cell_of_the_act_watches_one_block_writes_one_and_has_one_test_of_an_answer_on_it_as_its_condition() {
        let flow = adopting();
        let adopt = (flow.flow.cells().iter())
            .find(|c| c.id.as_str() == "adopt")
            .expect("the act's cell");
        assert_eq!(faults(&flow, adopt), Vec::<String>::new());
        let mut two = adopt.clone();
        two.runs_on.push("change".into());
        two.outputs.push("notes".into());
        assert_eq!(
            faults(&flow, &two),
            [
                "it must watch one block, the one whose version it writes, and watches 2",
                "it must write one block, and writes 2",
                "the test of an answer its condition names must read the block it watches and no other",
            ]
        );
        let mut free = adopt.clone();
        free.applies.clear();
        assert_eq!(
            faults(&flow, &free),
            ["its condition must name one test of an answer, and names 0"]
        );
        // As a precondition, the test would hold the work before the cell, and every cell after it, while the answer
        // is not given.
        let mut held = adopt.clone();
        held.requires = std::mem::take(&mut held.applies);
        assert_eq!(
            faults(&flow, &held),
            ["its condition must name one test of an answer, and names 0"]
        );
    }
}
