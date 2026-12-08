//! The hold before the merge: an item that holds before its merge (`holds_before_merge`) has its work wait for the
//! owner's yes at the check before the merge, after what comes before the check has passed and before the host is asked,
//! so that nothing is built, tested or merged meanwhile.
//!
//! The engine asks the owner once for the work, in the question of `agents/asks.toml` (`[hold]`), which waits for the
//! answer. Where the check asks it, it hands in that question alone: no `checked` and no `check`, so that no cell of an
//! agent is woken to deal with a failed check, and the check is run again by the owner's answer, which changes what the
//! work waits for (`asked`). Once asked, it is not asked again, whether answered or not: a check made again, as where
//! main moved or the work's head changed, goes on. The check is not run while the question waits, so an item that
//! holds no more does not take it back; the owner's answer lets the check go on. Cancelling the item merges nothing.

use flow::agents::AskHold;
use work::{Question, Way, Work};

/// The question the check asks of a work whose item holds before its merge, where the work's records hold none of that
/// name; none where the item does not hold, or it was asked.
pub(crate) fn asking(work: &Work, words: &AskHold, holds: bool) -> Option<Question> {
    // The question of that name is read through the index kept of the work's records, as one read.
    if !holds || decide::questions::question(&work.records, &words.name, None).is_some() {
        return None;
    }
    Some(Question::Asked {
        name: words.name.clone(),
        waits: true,
        recommends: Some(words.merges),
        ask: words.ask.clone(),
        options: (words.options.iter())
            .map(|o| Way {
                does: o.does.clone(),
                follows: o.follows.clone(),
            })
            .collect(),
        about: None,
        reasons: Default::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use decide::{Questioned, RunId, Seq};

    fn words() -> AskHold {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
        flow::agents::read(&root)
            .expect("the words beside the flows are read")
            .asks
            .hold
    }

    fn asked(name: &str) -> Work {
        let mut work = Work::default();
        work.records.push_questions(Questioned {
            name: name.to_string(),
            cell: "I1".into(),
            run: RunId(1),
            engine: true,
            waits: true,
            withdrawn: false,
            at: Seq(1),
        });
        work
    }

    #[test]
    fn an_item_that_holds_is_asked_about_once_and_waits_for_the_answer() {
        let words = words();
        let asked_now = asking(&Work::default(), &words, true);
        assert!(
            matches!(&asked_now, Some(Question::Asked { name, waits: true, recommends: Some(1), options, .. })
                if *name == words.name && options.len() == 1),
            "{asked_now:?}"
        );
        assert_eq!(
            asking(&asked(&words.name), &words, true),
            None,
            "asked once, it is not asked again"
        );
    }

    #[test]
    fn an_item_that_holds_not_is_not_asked_about() {
        assert_eq!(asking(&Work::default(), &words(), false), None);
    }

    #[test]
    fn a_question_of_another_name_does_not_stand_for_it() {
        let words = words();
        assert!(asking(&asked("protected_files"), &words, true).is_some());
    }
}
