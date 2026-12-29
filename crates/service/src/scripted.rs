//! The test carriers: agents, engine acts and tools that do what a [`Script`] says, each round and each tool taking
//! the time the script gives it, and saying as it goes where it stands where the script says so (the CI run an act
//! runs as), so that the pages show works under way.
//!
//! What they return depends on nothing but the round or the call, so that what was under way when the process stopped
//! is answered again as it would have been. They answer each round and each call once: a round they hold is ended by
//! whichever of its end and its stop comes first, and a call by whichever of its result and its withdrawing. A round
//! the script makes fail they say failed, keeping nothing of it: the round the engine gives again once the work is let
//! on is a new round, which they carry out as the script says of it.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use decide::{HaltId, RunId};
use driver::{Along, Found};
use engine::Came;
use store::WorkNumber;

use crate::Projects;
use crate::carriers::{
    CallReply, Carriers, Heard, KeptTokens, Network, OpenPull, Outside, PullMerged, PullMergedSaid, Round, RoundReply,
    Rounds, Token, ToolCall, Tools,
};
use crate::script::{Ends, Planned, Script};

/// Agents, engine acts and tools that follow a script.
#[derive(Clone)]
pub struct Scripted {
    inner: Arc<Inner>,
}

struct Inner {
    script: Script,
    held: Mutex<Held>,
}

/// What the carriers were given in this process: each round and each call, with its reply while it is not yet
/// answered.
#[derive(Default)]
struct Held {
    rounds: BTreeMap<(WorkNumber, RunId, usize), Option<RoundReply>>,
    calls: BTreeMap<(WorkNumber, HaltId), Option<CallReply>>,
}

impl Scripted {
    pub fn new(script: Script) -> Self {
        Scripted {
            inner: Arc::new(Inner {
                script,
                held: Mutex::new(Held::default()),
            }),
        }
    }

    /// The project the engine's own observations are of, in the carriers of the tests.
    pub const ENGINE_PROJECT: &'static str = "engine";

    /// The carriers of every kind, all following the script, with as many slots for each of these projects as it says.
    pub fn carriers(&self, projects: &Projects) -> Carriers {
        // default: a script with no `slots` has the test carriers' default count, `SLOTS`, which its words say.
        let slots = self.inner.script.slots.unwrap_or(crate::script::SLOTS);
        Carriers {
            agents: Arc::new(self.clone()),
            acts: Arc::new(self.clone()),
            tools: Arc::new(self.clone()),
            slots: (projects.names().iter())
                .map(|project| (project.clone(), slots))
                .collect(),
            engine_project: Scripted::ENGINE_PROJECT.to_string(),
            children: None,
            root_level: None,
            run_pages: Default::default(),
            outside: Arc::new(self.clone()),
            host: Some(Arc::new(self.clone())),
            tokens: Arc::new(KeptTokens::new()),
            account_programs: crate::Swap::new(vec![crate::AccountProgram {
                name: "claude".to_string(),
                adding: "Paste the token the program made for the account.".to_string(),
                life_ms: Some(crate::YEAR_MS),
                login_command: None,
                usage_by_token: true,
                usage_by_login: true,
                pricing: crate::Pricing {
                    written_short: 1.25,
                    written_long: 2.0,
                    output: Some(5.0),
                    read_most: 0.1,
                    reports_cost: true,
                },
            }]),
            halts: Scripted::halts(),
            fork_tool: None,
            conversation_tool: None,
            item_text_tool: None,
            views: None,
            acting: None,
        }
    }

    /// The words a halt the engine ends itself has for its result, for the tests: of the shape those beside this
    /// repository's flows have and unlike them, so that a result in them is read from them and from no text of the code.
    pub fn halts() -> flow::agents::Halts {
        flow::agents::Halts {
            withdrawn: "Dropped before its result.".to_string(),
            waited: "Waited long enough; the round goes again.".to_string(),
            no_such_tool: "{name} is no tool; the tools are {tools}.".to_string(),
        }
    }

    /// What the round returns: the script's entry for it, as the cell's nth run in its work.
    fn planned(&self, round: &Round) -> Planned {
        // Runs are named in the order they started.
        let started = round.kept.records.started.iter();
        let nth = (started.clone())
            .filter(|s| s.cell == round.cell.id && s.run <= round.run)
            .count();
        let basis = (started.clone().find(|s| s.run == round.run)).map(|s| s.basis.clone());
        // default: the test carrier takes the basis of a run with no start record as empty, and a run without a start
        // is refused by the engine (`Refused::RunLacks`) before it gets a round.
        let basis = basis.unwrap_or_default();
        self.inner
            .script
            .round(&round.flow, &round.cell, nth, round.number, &basis)
    }
}

impl Inner {
    fn held(&self) -> MutexGuard<'_, Held> {
        // What is held stays whole whatever panicked while it was held: each change is one insert or take.
        // default: a poisoned lock is taken as it is, since each change to what it holds is one insert or take and it
        // stays whole.
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Rounds for Scripted {
    // The script's host says its pull requests by the project they are in.
    fn open_pulls(
        &self,
        project: &str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Vec<OpenPull>>, String>> + Send + '_>> {
        let open = (self.inner.script.pulls.iter())
            .filter(|pull| pull.project == project)
            .map(|pull| OpenPull {
                own_main: false,
                branch_work: None,
                number: pull.number,
                title: pull.title.clone(),
                url: format!("https://host.example/pull/{}", pull.number),
                branch: pull.branch.clone(),
                draft: pull.draft,
                updated: pull.updated,
            })
            .collect();
        Box::pin(async move { Ok(Some(open)) })
    }

    // The script's host says which pull requests are merged, by the project they are in, and which are open.
    fn pull_merged(&self, project: &str, number: u64) -> Pin<Box<dyn Future<Output = PullMergedSaid> + Send + '_>> {
        let script = &self.inner.script;
        let said = if let Some(merged) = (script.merged.iter()).find(|m| m.project == project && m.number == number) {
            match &merged.into {
                None => PullMerged::Merged,
                Some(branch) => PullMerged::NotMerged(format!("it merged into {branch}, not into main")),
            }
        } else if (script.pulls.iter()).any(|p| p.project == project && p.number == number) {
            PullMerged::NotMerged(format!("pull request {number} is still open"))
        } else {
            PullMerged::NotMerged(format!("the host has no pull request {number}"))
        };
        Box::pin(async move { Ok(said) })
    }

    fn give(&self, round: Round, reply: RoundReply) {
        let planned = self.planned(&round);
        let key = (round.work, round.run, round.number);
        let saying = reply.saying(round.number);
        {
            let mut held = self.inner.held();
            if held.rounds.contains_key(&key) {
                return;
            }
            held.rounds.insert(key, Some(reply));
        }
        let inner = self.inner.clone();
        tokio::spawn(async move {
            // Where it stands as it goes: the CI run, where its entry says.
            if let Some(at) = &planned.at {
                saying.say(Some(Along::Runs {
                    at: at.clone(),
                    queued_for: None,
                }));
            }
            tokio::time::sleep(Duration::from_millis(planned.ms)).await;
            let reply = inner.held().rounds.get_mut(&key).and_then(Option::take);
            if let Some(reply) = reply {
                end(reply, planned);
            }
        });
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        let planned = self.planned(&round);
        let key = (round.work, round.run, round.number);
        let reply = {
            let mut held = self.inner.held();
            match held.rounds.get_mut(&key) {
                Some(slot) => slot.take(),
                // Given before the process started again: its end is this.
                None => {
                    held.rounds.insert(key, None);
                    Some(reply)
                }
            }
        };
        if let Some(reply) = reply {
            match planned.stops_ms {
                0 => reply.ended(Came::stopped(), planned.spent),
                ms => {
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_millis(ms)).await;
                        reply.ended(Came::stopped(), planned.spent);
                    });
                }
            }
        }
    }
}

/// Ends the round as the script plans it: what comes back, or its failure.
fn end(reply: RoundReply, planned: Planned) {
    match planned.ends {
        Ends::Came(came) => reply.ended(*came, planned.spent),
        Ends::Fails { why, failure, resets } => reply.failed_as(failure, resets, None, why, planned.spent),
    }
}

/// The network a script runs on is always reached.
impl Network for Scripted {
    fn reached(&self) -> bool {
        true
    }
}

/// The outside of the agents' rounds a script runs on is always well, under every account and every token: what the
/// script makes a round fail of passes once the engine checks it.
impl Outside for Scripted {
    fn check(&self, _: Option<crate::Account>) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        Box::pin(async { Found::Well.into() })
    }

    fn check_token(&self, _: &str, _: Token) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        Box::pin(async { Found::Well.into() })
    }
}

impl Tools for Scripted {
    fn call(&self, call: ToolCall, reply: CallReply) {
        let (answer, ms) = self.inner.script.tool(&call.name, &call.input);
        let at = (self.inner.script.tools.get(&call.name)).and_then(|tool| tool.at.clone());
        let key = (call.work, call.call);
        let saying = reply.saying();
        {
            let mut held = self.inner.held();
            if held.calls.contains_key(&key) {
                return;
            }
            held.calls.insert(key, Some(reply));
        }
        let inner = self.inner.clone();
        tokio::spawn(async move {
            if let Some(at) = at {
                saying.say(Some(Along::Runs { at, queued_for: None }));
            }
            tokio::time::sleep(Duration::from_millis(ms)).await;
            let reply = inner.held().calls.get_mut(&key).and_then(Option::take);
            if let Some(reply) = reply {
                reply.done(answer);
            }
        });
    }

    fn withdraw(&self, call: ToolCall, reply: CallReply) {
        let key = (call.work, call.call);
        let reply = {
            let mut held = self.inner.held();
            match held.calls.get_mut(&key) {
                Some(slot) => slot.take(),
                None => {
                    held.calls.insert(key, None);
                    Some(reply)
                }
            }
        };
        if let Some(reply) = reply {
            reply.done(Scripted::halts().withdrawn);
        }
    }
}
