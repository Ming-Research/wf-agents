//! One command on the machine judges the full workflows named for it. The others run hosted.
use super::super::{Part, Verdict, fast::Judgment};
use super::*;
use driver::mq::UNRUN;
use serde::{Deserialize, Serialize};

/// The latest verdict of the machine, which a restart reads and a promotion names.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Saved {
    call: String,
    commit: String,
    target: String,
    outcome: Outcome,
}

/// What the machine's one reply says of the workflows it was given.
#[derive(Clone, Serialize, Deserialize)]
struct Outcome {
    passed: Vec<String>,
    /// What failed, by name.
    failed: Vec<String>,
    /// The reply in words where anything failed.
    report: Option<String>,
}

/// A name that no call of the mender's can run.
fn unrun(name: &str) -> String {
    format!("{name}{UNRUN}")
}

/// The workflows a reply gives no verdict on, and why.
struct Lacking {
    names: Vec<String>,
    why: String,
}

impl Outcome {
    /// A workflow is judged by the case the command gives in its name. A failure is a verdict whatever else is
    /// missing: the check runs whole again once it is mended. With none, a workflow without its pass is no verdict,
    /// and the command's own reason is said.
    fn read(names: &[String], results: &Result<results::Run, String>, status: Option<i32>) -> Result<Self, Lacking> {
        use results::Outcome::{Failed, Passed};
        let run = match results {
            Ok(run) => run,
            Err(why) => {
                return Err(Lacking {
                    names: names.to_vec(),
                    why: format!("gave no readable answer. {why}"),
                });
            }
        };
        let mut failed: Vec<String> = run.unbuilt.iter().map(|one| unrun(&one.unit)).collect();
        failed.extend(
            (run.cases.iter())
                .filter(|c| c.outcome == Failed)
                .map(|c| c.test.name.clone()),
        );
        let (mut passed, mut missing, mut said) = (Vec::new(), Vec::new(), Vec::new());
        for name in names {
            let case = (run.cases.iter()).find(|c| c.test.unit == "checks" && &c.test.name == name);
            match case {
                // A pass counts only where the command left no file out.
                Some(case) if case.outcome == Passed && run.deferred == Some(0) => passed.push(name.clone()),
                case => {
                    said.push(match case.and_then(|case| case.said.as_ref()) {
                        Some(why) => format!("{name} ({why})"),
                        None => name.clone(),
                    });
                    missing.push(name.clone());
                }
            }
        }
        if failed.is_empty() && !missing.is_empty() {
            return Err(Lacking {
                names: missing,
                why: format!("gave no verdict on {}.", said.join(", ")),
            });
        }
        if failed.is_empty() && status != Some(0) {
            return Err(Lacking {
                names: names.to_vec(),
                why: "failed and named nothing that did.".into(),
            });
        }
        Ok(Self {
            passed,
            failed,
            report: None,
        })
    }
}

pub(in crate::host::github) struct Proof {
    pub workflows: Vec<String>,
    pub machine: String,
    pub call: String,
}

impl<A: Api> GitHub<A> {
    /// These workflows, hosted. Each goes on to its end, so that the mender gets every failure at once.
    async fn hosted(
        &self,
        request: Request<'_>,
        base: &str,
        stop: &Stop,
        workflows: Vec<String>,
    ) -> Result<Option<Judgment>, Failed> {
        if workflows.is_empty() {
            return Ok(Some(Judgment {
                verdict: Verdict::default(),
                runs: vec![],
            }));
        }
        let mut judged = self.judge_to_the_end(workflows, request, base, stop).await?;
        if let Some(Judgment { verdict, .. }) = &mut judged {
            verdict.names = match &verdict.part {
                Some(Part::Named { tests, checks, .. }) => [&tests[..], &checks[..]].concat(),
                Some(Part::Workflows(workflows)) => workflows.clone(),
                _ => Vec::new(),
            };
        }
        Ok(judged)
    }

    pub(in crate::host::github) async fn batch_check(
        &self,
        request: Request<'_>,
        base: &str,
        stop: &Stop,
    ) -> Result<Option<(Judgment, Option<Proof>)>, Failed> {
        let ci = request.given.ci.as_ref();
        // default: a project with no workflows is refused by what judges them.
        let all = ci.map_or_else(Vec::new, |ci| ci.full.workflows.clone());
        let whole = ci.and_then(|c| c.full.whole.as_ref());
        let (Some(whole), Some(machine)) = (whole, &self.tuned().direct) else {
            return Ok(self
                .hosted(request, base, stop, all)
                .await?
                .map(|judged| (judged, None)));
        };
        let names = &whole.workflows;
        let others = all.iter().filter(|name| !names.contains(name)).cloned().collect();
        let hosted: Pending<'_, _> = Box::pin(self.hosted(request, base, stop, others));
        let local: Pending<'_, _> = Box::pin(async {
            let _writer = self.config.machines.writer(request.work).await;
            let mut record = Record::read(&self.direct_dir(request.work))?;
            let key = format!(
                "whole/{}/{}/{base}/{}/{names:?}",
                request.work.0,
                request.asking.call_name(),
                request.commit
            );
            let call = self.call_id(&key, record.call(request.asking, request.commit).unjudged);
            match record.whole.take().filter(|saved| saved.call == call) {
                Some(saved) => Ok(saved),
                None => self.build_whole(request, base, stop, machine, call, record).await,
            }
        });
        let (
            Saved {
                call, target, outcome, ..
            },
            judged,
        ) = tokio::select! {
            biased;
            ()=stop.told()=>return Ok(None),
            result=async{tokio::try_join!(local,hosted)}=>result?,
        };
        let Some(mut judged) = judged else { return Ok(None) };
        let verdict = &mut judged.verdict;
        // What the mender has run goes to the machine, which runs none of the hosted workflows.
        verdict.names.iter_mut().for_each(|name| *name = unrun(name));
        if let Some(report) = outcome.report {
            verdict.failed = Some(match verdict.failed.take() {
                Some(more) => format!("{report}\n{more}"),
                None => report,
            });
        }
        verdict.names.extend(outcome.failed);
        let machine = target.split(':').next().expect("a destination names its machine");
        let proof = (!outcome.passed.is_empty()).then(|| Proof {
            workflows: outcome.passed,
            machine: machine.into(),
            call,
        });
        Ok(Some((judged, proof)))
    }

    async fn build_whole(
        &self,
        request: Request<'_>,
        base: &str,
        stop: &Stop,
        machine: &Direct,
        call: String,
        mut record: Record,
    ) -> Result<Saved, Failed> {
        let ci = request.given.ci.as_ref().expect("whole workflows");
        let whole = ci.full.whole.as_ref().expect("whole workflows");
        let limit = flow::agents::span(&whole.too_long)?;
        let names = &whole.workflows;
        let command = ci.fast.direct.as_deref().ok_or("Missing direct command")?;
        let machines = &self.config.machines;
        let created = machines.now()?.0;
        let waiting = Instant::now();
        let mut input = self.work_input(request.work);
        let label = format!("ssh/{}", machine.ssh);
        let _slot = machines.whole(&label).await;
        if machines.away(&label) {
            return Err(away(machine));
        }
        let queued = waiting.elapsed().as_millis() as u64;
        let started = Instant::now();
        let running = machines.monitor.running(
            &machine.ssh,
            service::machine::Kind::Whole,
            request.work,
            created,
            queued,
        );
        self.refuses_not_by(request.commit).await?;
        let with = Self::network_of(&self.project.repo, None).await?;
        if !self
            .send_build(machine, command, request, &mut record, &input, with)
            .await?
        {
            machines.answered(&label, false);
            return Err(away(machine));
        }
        input["base"] = json!(base);
        input["commit"] = json!(request.commit);
        input["call"] = json!(call);
        input["tests"] = json!([]);
        input["checks"] = json!(names);
        input["seconds"] = json!(limit.as_secs());
        input["test_seconds"] = json!(stop.test_seconds());
        let reply = self
            .ssh
            .command(
                &machine.ssh,
                &remote(command, Kind::Whole.word(), limit),
                format!("{input}\n").as_bytes(),
                limit,
            )
            .await;
        let results = results::direct(reply.stdout, &call, request.commit);
        let reached = !matches!(reply.status, None | Some(255));
        machines.answered(&label, reached || results.is_ok());
        let mut late = None;
        let mut outcome = match Outcome::read(names, &results, reply.status) {
            Ok(outcome) => outcome,
            // The command keeps its reply, so a lost connection asks for the same call again.
            Err(_) if !reached => return Err(away(machine)),
            // A slow machine may finish the next time. What runs out of time twice is the commit's own fault.
            Err(lacking) if reply.status == Some(124) && record.timed_out.as_deref() == Some(request.commit) => {
                late = Some(format!(
                    "The check ran out of its {} s twice on this commit. It {}",
                    limit.as_secs(),
                    lacking.why
                ));
                Outcome {
                    passed: Vec::new(),
                    failed: lacking.names,
                    report: None,
                }
            }
            Err(lacking) => {
                if reply.status == Some(124) {
                    record.timed_out = Some(request.commit.into());
                }
                return self.unjudged(machine, request, &mut record, &lacking.why);
            }
        };
        let finished = Finished {
            kind: Kind::Whole,
            machine: label,
            created,
            queued,
            millis: started.elapsed().as_millis() as u64,
            status: reply.status,
            results,
        };
        let named = Named {
            checks: names.clone(),
            ..Named::default()
        };
        let base = self.base_at(base.into()).await?;
        let (report, reading) = self.direct_report(request, &named, stop, base, limit.as_secs(), finished)?;
        outcome.report = (!outcome.failed.is_empty()).then(|| match late {
            Some(late) => format!("{late}\n{report}"),
            None => report,
        });
        let repository = input["repository"].as_str().expect("repository");
        let saved = Saved {
            call,
            commit: request.commit.into(),
            target: format!("{}:{repository}", machine.ssh),
            outcome,
        };
        let saved = record.whole.insert(saved).clone();
        record.save(&self.direct_dir(request.work))?;
        drop(running);
        stop.timed(reading);
        Ok(saved)
    }

    pub(in crate::host::github) async fn promote(
        &self,
        work: WorkNumber,
        tip: &str,
        publication: &str,
    ) -> Result<(), String> {
        let made: super::super::api::NewCheckRun = serde_json::from_str(publication).map_err(|e| e.to_string())?;
        let text: Value = serde_json::from_str(&made.text).map_err(|e| e.to_string())?;
        if text["version"] != 2 {
            return Ok(());
        }
        let machines = &self.config.machines;
        let _writer = machines.writer(work).await;
        let record = Record::read(&self.direct_dir(work))?;
        let saved = record
            .whole
            .as_ref()
            .filter(|s| {
                s.commit == tip
                    && !s.outcome.passed.is_empty()
                    && text["runs"]
                        .as_array()
                        .is_some_and(|runs| runs.iter().any(|r| r["call"] == s.call))
            })
            .ok_or("Missing passing machine build")?;
        let target = record.targets.get(&saved.target).ok_or("Missing build destination")?;
        let _slot = machines.whole(&format!("ssh/{}", target.machine.ssh)).await;
        // Main may have moved since the push was confirmed, while we waited for the machine.
        if self.api.branch_head(&self.project.main).await.map_err(|e| e.why)? != tip {
            return Ok(());
        }
        let limit = Duration::from_secs(60);
        let input = json!({"repository":target.repository,"installation":self.config.installation.to_string(),"work":work.0,"commit":tip,"call":saved.call});
        let reply = self
            .ssh
            .command(
                &target.machine.ssh,
                &remote(&target.command, "main", limit),
                format!("{input}\n").as_bytes(),
                limit,
            )
            .await;
        if reply.status != Some(0) {
            return Err(format!("The main command failed on {} for {tip}.", target.machine.ssh));
        }
        if let Some(workflow) = self
            .given()
            .ci
            .as_ref()
            .and_then(|ci| ci.full.whole.as_ref())
            .and_then(|w| w.receive.as_deref())
        {
            self.offer_build(target, workflow, input)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(status: i32, cases: &str) -> Result<Outcome, Lacking> {
        let names = ["gate.yml".to_string(), "proof.yml".to_string()];
        let document = format!(
            "<testsuites><properties><property name=\"wf.call\" value=\"1\"/>\
             <property name=\"wf.commit\" value=\"c\"/><property name=\"wf.deferred\" value=\"0\"/></properties>\
             <testsuite name=\"checks\">{cases}</testsuite></testsuites>"
        );
        let document = if cases.is_empty() { String::new() } else { document };
        Outcome::read(&names, &results::direct(document.into(), "1", "c"), Some(status))
    }

    #[test]
    fn a_reply_without_a_failure_or_every_pass_is_no_verdict_and_says_why() {
        let both = "<testcase name=\"gate.yml\"/><testcase name=\"proof.yml\"/>";
        let lacking =
            "<testcase name=\"gate.yml\"/><testcase name=\"proof.yml\"><skipped message=\"no crate\"/></testcase>";
        for (status, cases, why) in [
            (0, "<testcase name=\"gate.yml\"/>", "no verdict on proof.yml."),
            (1, lacking, "no verdict on proof.yml (no crate)."),
            (124, lacking, "no verdict on proof.yml (no crate)."),
            (1, "", "no readable answer"),
            (124, "", "no readable answer"),
            (1, both, "named nothing"),
        ] {
            let said = read(status, cases).err().unwrap().why;
            assert!(said.contains(why), "{said}");
        }
        assert_eq!(read(0, both).ok().unwrap().passed.len(), 2);
    }

    #[test]
    fn a_failure_is_a_verdict_whatever_else_is_missing() {
        for status in [1, 124] {
            let read = read(status, "<testcase name=\"gate.yml\"><failure>bad</failure></testcase>")
                .ok()
                .unwrap();
            assert_eq!(read.failed, ["gate.yml"]);
        }
    }
}
