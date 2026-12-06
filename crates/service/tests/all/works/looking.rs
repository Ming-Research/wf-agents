//! A cell reads views of the items by the tool `look`, which the loop answers itself through what works out the views
//! (`service::Views`), since only the loop holds the driver they are worked out from. The views here are the test's,
//! which say what they were asked; the page's are tested with the page's code (crate `web`, `routes::look`).

use std::sync::{Arc, Mutex};

use decide::HaltId;
use service::{Act, Script, Scripted};
use store::WorkNumber;
use work::{Ask, Halt, Time, Work};

use crate::works::{Forks, Trial, trial_script_text};

/// The trial's script, the build asking for views by this request where it asks the CI.
fn script_asking(request: &str) -> Script {
    let ci = r#"asks = [{ tool = "ci", input = "the work's branch" }]"#;
    let text = trial_script_text();
    assert!(text.contains(ci), "the trial's build asks the CI");
    Script::read(&text.replace(ci, &format!("asks = [{{ tool = \"look\", input = '{request}' }}]")))
        .expect("the script reads")
}

/// A call the views were asked: the work that asked, its project, the time and the request.
type Call = (WorkNumber, Option<String>, Time, String);

/// Views that say what each call asked of them, and keep it.
#[derive(Default)]
struct Asked {
    calls: Mutex<Vec<Call>>,
}

impl service::Views for Asked {
    fn look(&self, driver: &driver::Driver, now: Time, asking: (WorkNumber, Option<&str>), input: &str) -> String {
        let (work, project) = asking;
        let held = driver.work(work).is_some();
        let call = (work, project.map(str::to_string), now, input.to_string());
        self.calls.lock().expect("the calls").push(call);
        format!("Views of {input} for {work}, of {project:?}, which the driver holds: {held}.")
    }
}

/// The call of the tool `look` the work made, and its result where it has one.
fn look_call(work: &Work) -> (HaltId, Option<String>) {
    let call = (work.halts.iter())
        .find_map(|(call, what)| {
            matches!(what, Halt::Asked(Ask::Tool { name, .. }) if name == service::LOOK).then_some(*call)
        })
        .expect("the work asked for the tool look");
    (call, work.results.get(&call).cloned())
}

// Reads: a cell's call of `look` is answered by the loop through the views, at once and once, with the request as the
// cell made it, the asking work's number and its item's project, and the loop's time, reading the driver the loop
// holds; no carrier of the tools is handed it, which the trial's check of what was handed out holds, and the work goes
// on to its end. Fails where the call goes to the tools, which have no such tool, where the views are asked for another
// work or project, or where the call is answered twice.
#[tokio::test(start_paused = true)]
async fn a_cells_call_of_look_is_answered_by_the_loop_through_the_views_for_the_asking_work_and_its_project() {
    let request = r#"[{"item": 2}]"#;
    let views = Arc::new(Asked::default());
    let forks = Forks {
        views: Some(views.clone()),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script_asking(request), (None, None), Scripted::halts(), forks);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    trial.drive(work).await;
    let (_, result) = look_call(&trial.work(work));
    let project = (trial.service.driver().work(work))
        .and_then(|kept| kept.item.project.clone())
        .expect("the item has a project");
    assert_eq!(
        result.as_deref(),
        Some(
            format!(
                "Views of {request} for {work}, of {:?}, which the driver holds: true.",
                Some(&project)
            )
            .as_str()
        )
    );
    let calls = views.calls.lock().expect("the calls").clone();
    assert_eq!(calls.len(), 1, "the call is answered once");
    let (asking, of, _, input) = &calls[0];
    assert_eq!(
        (*asking, of.as_deref(), input.as_str()),
        (work, Some(project.as_str()), request)
    );
}
