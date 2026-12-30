//! Adapt the one direct JUnit document to the fast report. There is one timed job for the whole
//! command. A named check gives its own verdict as a testcase in the suite "checks".

use super::*;
use crate::host::github::direct::{Finished, Kind};

// Read this before separating named checks from test cases. A budget can stop either.
fn complete_reach(run: &results::Run) -> bool {
    !run.cases
        .iter()
        .any(|case| matches!(case.outcome, results::Outcome::NotStarted | results::Outcome::Stopped))
}

impl<A: Api> GitHub<A> {
    pub(in crate::host::github) async fn hosted_reach(
        &self,
        fast: &CiFast,
        request: Request<'_>,
        named: &Named,
        listed: Option<FastRuns>,
        stop: &Stop,
    ) -> Result<Option<(String, Option<bool>)>, Failed> {
        let ran = match listed {
            Some(runs) => {
                let base = self.base_of(request.commit).await;
                self.execute_fast_on(fast, request, named, None, None, base, runs, stop)
                    .await?
            }
            None => self.execute_fast(fast, request, named, None, None, stop).await?,
        };
        let Some(ran) = ran else {
            return Ok(None);
        };
        let mut complete = ran.iter().all(|one| {
            one.cut == Cut::Never
                && matches!(one.run.conclusion.as_deref(), None | Some("success" | "failure"))
                && one.jobs.iter().all(|job| match &job.outcome {
                    Outcome::Passed | Outcome::Skipped => true,
                    Outcome::Failed(reason) => reason != "timed_out",
                    _ => false,
                })
                && one.results.as_ref().is_ok_and(complete_reach)
        });
        let passed = ran.iter().all(|one| {
            !one.red()
                && one.run.conclusion.as_deref() != Some("failure")
                && one.results.as_ref().is_ok_and(|run| run.unbuilt.is_empty())
        });
        let words = self
            .tool()?
            .result
            .as_ref()
            .ok_or("the words of run_tests have no [result]")?;
        let mut lines = self.fast_lines(words, request, named, stop, &Reports::of(&ran), None);
        for name in &named.checks {
            if check_came(&ran, name) == CheckCame::NotRun {
                complete = false;
                lines.push(format!("No verdict for {name}."));
            }
        }
        Ok(Some((lines.join("\n\n"), complete.then_some(passed))))
    }

    pub(in crate::host::github) fn direct_report(
        &self,
        request: Request<'_>,
        named: &Named,
        stop: &Stop,
        base: Base,
        budget: u64,
        finished: Finished,
    ) -> Result<(String, Reading), Failed> {
        let Finished {
            kind,
            machine,
            created,
            queued,
            millis,
            status,
            mut results,
        } = finished;
        let mut words = self
            .tool()?
            .result
            .clone()
            .ok_or("the words of run_tests have no [result]")?;
        words.job_untimed = " (no time given)".into();
        words.no_junit = "The direct command gave no readable JUnit results. {why}".into();
        let incomplete = kind != Kind::Run
            && !results
                .as_ref()
                .is_ok_and(|run| complete_reach(run) && run.deferred == Some(0));
        let mut jobs = Vec::new();
        let mut ends = Vec::new();
        // default: a result that cannot be read has no cases, and its reason is said with the whole answer.
        if let Ok(run) = &mut results {
            for case in run.cases.extract_if(.., |case| case.test.unit == "checks") {
                let id = jobs.len() as u64;
                if let Some(said) = case.said {
                    ends.push(StepEnd {
                        job: id,
                        said: Ok(said),
                    });
                }
                jobs.push(Check {
                    id,
                    name: case.test.name,
                    outcome: match case.outcome {
                        results::Outcome::Passed => Outcome::Passed,
                        results::Outcome::Failed => Outcome::Failed("failure".into()),
                        results::Outcome::Skipped => Outcome::Skipped,
                        results::Outcome::NotStarted => Outcome::Broken("not started".into()),
                        results::Outcome::Stopped => Outcome::Broken("time ran out".into()),
                    },
                    took: case.millis.map(|ms| ms / 1000),
                    url: None,
                    cut_after: None,
                    queued: None,
                    labels: Vec::new(),
                    runner: None,
                    created: None,
                    failed_step: None,
                    unsettled: None,
                    steps: Vec::new(),
                });
            }
            if kind == Kind::Run {
                stop.short_of_time(request.asking, budget, short_record(&named.tests, run));
            }
        }
        let cut_off = matches!(status, None | Some(124 | 255));
        let passed = status == Some(0)
            && results.as_ref().is_ok_and(|run| {
                run.unbuilt.is_empty()
                    && run
                        .cases
                        .iter()
                        .all(|c| matches!(c.outcome, results::Outcome::Passed | results::Outcome::Skipped))
                    && results::rows(&named.tests, run)
                        .iter()
                        .all(|row| row.became == results::Became::Passed)
                    && jobs.iter().all(|job| !red_job(job))
                    && named.checks.iter().all(|name| {
                        jobs.iter()
                            .any(|job| &job.name == name && matches!(job.outcome, Outcome::Passed))
                    })
            });
        let read = Reading {
            asking: request.asking.name(),
            source: if kind == Kind::Whole {
                Source::Full
            } else {
                Source::Fast
            },
            commit: request.commit.into(),
            workflow: String::new(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: Some(base),
            steps: Vec::new(),
            jobs: vec![Job {
                name: kind.job().into(),
                millis: Some(millis),
                queued_millis: Some(queued),
                passed: (!cut_off && !incomplete).then_some(passed),
                named_check: false,
                machine: Some(machine.clone()),
                runner: None,
                created_at: Some(created),
                failed_step: None,
                cut_off,
                stopped_step: None,
            }],
            tests: tests_read(&results, None, |_| Some(MachineName::of(&machine))),
            picked: None,
            run: None,
            measured_slice: None,
        }
        .normalised();
        let reports = Reports {
            hosted: &[],
            results: vec![&results],
            jobs: jobs.iter().collect(),
            ends: ends.iter().collect(),
        };
        let mut lines = self.fast_lines(&words, request, named, stop, &reports, Some(&read));
        match status {
            Some(0) => {}
            Some(124) => lines.insert(1, "The direct command reached its time limit and was stopped.".into()),
            None | Some(255) => lines.insert(
                1,
                "The connection ended after the results arrived. The exit status is unknown.".into(),
            ),
            Some(_) => lines.insert(1, "The direct command failed.".into()),
        }
        // default: a result that cannot be read counts no files, and its reason is said with the whole answer.
        if let Ok(run) = &results
            && let Some(files) = run.deferred
        {
            lines.push(format!("Files left for the full build: {files}."));
        }
        Ok((lines.join("\n\n"), read))
    }
}
