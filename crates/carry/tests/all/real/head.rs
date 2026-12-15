//! What a round is given of the work's head: the command that shows the whole change of its latest version, from the
//! main it holds.

use service::Act;

use crate::real::{Fake, On, Real, git_in};

// A review given the work's head is told, once, the command that shows the whole change of the head, from the main the
// head holds, and the command lists what the work changed. Well under a second alone, on the fake agent; it catches a
// head given with no command, or one that names a branch in place of the commits.
#[tokio::test]
async fn a_review_given_the_works_head_is_told_the_command_for_the_whole_change_once() {
    let mut real = Real::open(On::Head, Fake::default(), None, "true");
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| real.calls().iter().any(|call| call.of("Review")))
        .await;
    let calls = real.calls();
    let review = calls
        .iter()
        .find(|call| call.of("Review"))
        .expect("the review was told");
    let said = "The whole change of this version against the main it holds: `git diff ";
    assert_eq!(review.stdin.matches(said).count(), 1, "{}", review.stdin);
    let at = review.stdin.find(said).expect("the command is said") + said.len();
    let command = review.stdin[at..].lines().next().expect("a line").trim_end_matches('`');
    let (base, head) = command.split_once(' ').expect("a base and a head");
    let main = git_in(&real.repo, &["rev-parse", "main"]);
    assert_eq!(base, main, "the main the head holds is the main the work started from");
    let place = real.place(work);
    let shown = git_in(&place.dir, &["diff", "--name-only", base, head]);
    assert_eq!(shown, "built.txt", "{command}");
}
