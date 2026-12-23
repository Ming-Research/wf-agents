//! A change of a file of the project's expected values, made by a round of the build: its return is sent back where it
//! says not why, and the datum the test review is given holds the file with the reason once it does.

use decide::run::Unmet;
use decide::{BlockId, Seq};
use work::{Back, Given};

use crate::real::{EXPECTED_FILE, Fake, On, Real};

// A build that changes a file of the project's expected values and says not why is sent back for it, naming the file,
// and the return that says why is taken, with the reason kept with it; the test review's datum then says the file with
// the reason, and no more than once. Well under a second alone, on the fake agent; it catches a change of an expected
// file that goes through with no word of why, and a reason that is not handed on.
#[tokio::test]
async fn a_build_that_changes_an_expected_value_is_sent_back_until_it_says_why_and_the_datum_says_the_reason() {
    let fake = Fake {
        build_changes_expected_values: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Expected, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    // The datum is written as the build's run takes the return that says why, which is all this looks at.
    let written = |real: &Real| {
        let kept = real.work(work);
        let datum = |(block, _): &(BlockId, Seq)| block.as_str() == "expected_files";
        kept.contents.keys().any(datum)
    };
    real.until(written).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    // The first return left the file changed and said not why: it was sent back for it, naming the file.
    let unexplained = Unmet::UnexplainedExpected {
        path: EXPECTED_FILE.to_string(),
    };
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![unexplained])));
    let calls = real.calls();
    let builds: Vec<_> = calls.iter().filter(|call| call.of("Build")).collect();
    let sent_back = format!(
        "- `{EXPECTED_FILE}` holds expected values of the project's tests. The work's branch changes it, and nothing \
         says why: say in `expected_changes` why the new value is what the code should give, or take the change back."
    );
    assert!(builds[1].stdin.contains(&sent_back), "{}", builds[1].stdin);
    // The second said why, and was taken, the reason kept with it.
    let Some(Back::Returned { expected, .. }) = kept.back.get(&(build, 2)).map(|b| &**b) else {
        panic!("the second return was not kept: {:?}", kept.back.get(&(build, 2)));
    };
    assert_eq!(expected.len(), 1, "{expected:?}");
    assert_eq!(expected[EXPECTED_FILE].why, "The plan says the new value.");
    // The datum says the file with the reason, once.
    let said: Vec<std::sync::Arc<str>> = (kept.contents.iter())
        .filter(|((block, _), _)| block.as_str() == "expected_files")
        .map(|(_, content)| content.read().expect("the text is held"))
        .collect();
    let line = format!("{EXPECTED_FILE} (+3 -0 words): The plan says the new value.");
    assert_eq!(said, [std::sync::Arc::from(line.as_str())]);
}

// A reason the build gave in a return that was sent back for something else stands for the same change in the return
// after it, which does not say it again: the reason is read from the work's records, as acceptance 4 of the item says.
// Reference: the item's background, "the work says why, and the reviewer judges", and the sent-back words of the flow,
// which name `expected_changes` only for a file nothing says why of. It catches a reason that is kept only with the
// return it was given in, and so asked for again; the unit tests give it only with a hand-made record of the work. It
// needs two returns of one build round, which is why it is a test of its own.
#[tokio::test]
async fn a_reason_given_in_a_return_sent_back_for_something_else_stands_in_the_return_after_it() {
    let fake = Fake {
        build_changes_expected_values: true,
        build_explains_the_expected_values: true,
        build_leaves_an_edit: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Expected, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    let returns = |real: &Real| -> Vec<Back> {
        let kept = real.work(work);
        let Some(started) = kept.records.started.iter().find(|s| s.cell.as_str() == "build") else {
            return Vec::new();
        };
        let ours = kept.back.iter().filter(|((run, _), _)| *run == started.run);
        ours.map(|(_, back)| Back::clone(back)).collect()
    };
    real.until(|real| returns(real).len() >= 2).await;
    let backs = returns(&real);
    let [
        Back::Returned { found: first, .. },
        Back::Returned {
            found: second,
            expected,
            ..
        },
        ..,
    ] = &backs[..]
    else {
        panic!("the build's first two returns were not kept: {backs:?}");
    };
    // The first return said why and left an edit uncommitted: it was sent back for that alone.
    let left = Unmet::Uncommitted {
        changes: " M greeting.txt".to_string(),
    };
    assert_eq!(first, &vec![left]);
    // The second said nothing of the file and was sent back for nothing; the reason of the first stands, and is kept
    // with it.
    assert_eq!(second, &Vec::<Unmet>::new());
    assert_eq!(expected.len(), 1, "{expected:?}");
    assert_eq!(expected[EXPECTED_FILE].why, "The plan says the new value.");
    let calls = real.calls();
    let builds: Vec<_> = calls.iter().filter(|call| call.of("Build")).collect();
    assert!(builds.len() >= 2, "the build ran again after the first was sent back");
    let asked = "holds expected values of the project";
    assert!(!builds[1].stdin.contains(asked), "{}", builds[1].stdin);
    // The datum says the file with the reason once, the second return having the same change as the first.
    let kept = real.work(work);
    let said: Vec<std::sync::Arc<str>> = (kept.contents.iter())
        .filter(|((block, _), _)| block.as_str() == "expected_files")
        .map(|(_, content)| content.read().expect("the text is held"))
        .collect();
    let line = format!("{EXPECTED_FILE} (+3 -0 words): The plan says the new value.");
    assert_eq!(said, [std::sync::Arc::from(line.as_str())]);
}
