//! The check of a waiting work before its turn (decision a-waiting-work-is-checked-on-top-of-the-lot-being-checked).
//! The act `precheck` makes, on main, throw-away commits of the works the driver's ask names beneath the work and then
//! of the work, has the host judge the last by the workflows the project declares for it, and hands in what came of it.
//! Nothing it makes lands. Where the work fails on main itself, or the driver asks for what an earlier run found to be
//! acted on, the check's block says so, at which the work's implementing cell runs. A run whose work takes the turn
//! before it ends is followed by the work's check ([`Inner::follow_run`]), which reads the same runs.

use std::sync::atomic::{AtomicBool, Ordering};

use decide::{BlockId, RunId, run::Failure};
use driver::precheck::{Ask, Kind};
use engine::Came;
use flow::agents::{Precheck as Words, fill};
use service::Round;
use store::WorkNumber;
use tokio::sync::{Mutex, watch};
use work::{Handed, Said};

use super::ahead::{Asked, Making, commit_on};
use super::{Checked, Done, Gate, Inner, Lotted, ReadsMain, check, lot, prose};
use crate::git;
use crate::held::Stop;
use crate::host::{Asking, Branch, Failed, Host, LotEntry, Manifest, Part};

/// The values of the choice the act hands in of each run, which the flow's choice must offer.
const GREEN: &str = "green";
const RED: &str = "red";
const NONE: &str = "none";
pub(super) const VALUES: [&str; 3] = [GREEN, RED, NONE];

impl<H: Host> Inner<H> {
    /// The act `precheck`: judges what the latest version of the driver's block asks, or sends the work back on what was
    /// found before, or, where the block asks nothing, does nothing. It fails only as a failure that only waits does:
    /// any other is said as no verdict, as the run only saves time.
    pub(super) async fn run_precheck(
        &self,
        round: &Round,
        host: &impl Host,
        branch: &Branch<'_>,
        outputs: &[(BlockId, Option<Vec<String>>)],
        stop: &mut Stop,
    ) -> Result<Done, Failed> {
        let asked = driver::precheck::asked(&round.flow, &round.kept).map_err(|why| why.to_string())?;
        let (Some(asked), Some(words)) = (asked, self.words.precheck.as_ref()) else {
            return Ok(Done::HandsIn(Box::new(Came::hands_in(Vec::new()))));
        };
        // The work's check reads the runs a follow names: there is nothing to do here.
        if matches!(asked.kind, Kind::Follow { .. }) {
            return Ok(Done::HandsIn(Box::new(Came::hands_in(Vec::new()))));
        }
        if asked.kind == Kind::Deliver {
            let found = driver::precheck::found(&round.flow, &round.kept).map_err(|why| why.to_string())?;
            // default: with nothing kept of a run that failed, there is nothing to send the work back on.
            let handed = found.map_or_else(Vec::new, |found| prose(outputs, &found));
            return Ok(Done::HandsIn(Box::new(Came::hands_in(handed))));
        }
        let none = |why: &str| {
            let said = fill(&words.none, &[("why", why)]);
            Ok(Done::HandsIn(Box::new(Came::hands_in(chosen(outputs, NONE, &said)))))
        };
        match self.judge_waiting(round, host, branch, &asked, words, stop).await {
            Ok(Some(judged)) => Ok(Done::HandsIn(Box::new(Came {
                said: Box::new(Said {
                    observations: judged.observations.into_iter().map(Into::into).collect(),
                    ..Said::default()
                }),
                ..Came::hands_in(match judged.found {
                    Ok((value, content)) => {
                        let mut handed = chosen(outputs, value, &content);
                        // On main itself, what fails is the work's: it is sent back at once.
                        if value == RED && asked.base.is_empty() {
                            handed.extend(prose(outputs, &content));
                        }
                        handed
                    }
                    Err(why) => chosen(outputs, NONE, &fill(&words.none, &[("why", &why)])),
                })
            }))),
            Ok(None) => Ok(Done::Stopped),
            Err(why) if matches!(why.kind, Some(Failure::Held | Failure::Passing)) => Err(why),
            Err(why) => none(&why.why),
        }
    }

    /// Makes the commits and has the host judge the last of them; none where it was told to stop.
    async fn judge_waiting(
        &self,
        round: &Round,
        host: &impl Host,
        branch: &Branch<'_>,
        asked: &Ask,
        words: &Words,
        stop: &mut Stop,
    ) -> Result<Option<Judged>, Failed> {
        let at = driver::precheck::block_of(&round.flow)
            .and_then(|(block, _)| decide::latest_version(&round.kept.records, block, None))
            .and_then(|version| round.kept.time_of(version))
            .ok_or("the work's records hold no time for what asks for the run")?;
        // The commits are made on the head of main the ask names, which the check that may follow this run makes them on
        // again. The read fetches it.
        let latest = host.main().await?;
        let making = Making {
            round,
            not_merging: &words.not_merging,
            protected: &words.protected,
            message: &words.message,
            main: asked.main.clone(),
            merges: host.merges_head()?,
            at,
        };
        let mut before = making.main.clone();
        let mut entries: Vec<LotEntry> = Vec::new();
        let works = asked.base.iter().cloned().chain([(round.work, asked.head.clone())]);
        for (number, head) in works {
            let of = Asked {
                head: &head,
                main: &latest,
                moved: &words.moved,
            };
            let entry = match self.commit_ahead(&making, number, Some(of), &before).await? {
                Ok(entry) => entry,
                Err(why) => return Ok(Some(Judged::none(why.why))),
            };
            before.clone_from(&entry.commit);
            entries.push(entry);
        }
        let made = (making.main.as_str(), asked.base.as_slice(), entries.as_slice());
        let asking = (Asking::Round(round.run, round.number), words);
        self.judge_made(round, host, branch, made, asking, stop).await
    }

    /// Has the host judge the last of the commits made on `main`, of the works `base` beneath and of the work, and gives
    /// what came of it in the act's words; none where it was told to stop. The run before a turn and the check that
    /// follows it both judge here.
    async fn judge_made(
        &self,
        round: &Round,
        host: &impl Host,
        branch: &Branch<'_>,
        (main, base, entries): (&str, &[(WorkNumber, String)], &[LotEntry]),
        (asking, words): (Asking, &Words),
        stop: &mut Stop,
    ) -> Result<Option<Judged>, Failed> {
        // default: with no commit made, main's head is what is judged.
        let commit = entries.last().map_or(main, |entry| entry.commit.as_str());
        let manifest = Manifest::new(main, entries)?;
        let settings = host.check_settings();
        let judge = host.judge(
            branch,
            manifest,
            &settings,
            &Part::BeforeTurn,
            asking,
            &self.repository as &Mutex<()>,
            stop,
        );
        let Some(verdict) = judge.await? else {
            return Ok(None);
        };
        let base = driver::precheck::base_said(&round.flow, base);
        let slots = [("commit", commit), ("main", main), ("base", &base)];
        let found = match (verdict.failed, verdict.held) {
            (Some(failed), _) => Ok((
                RED,
                fill(&words.red, &[slots[0], slots[1], slots[2], ("failed", &failed)]),
            )),
            (None, Some(held)) => Err(fill(&words.held_on_main, &[("failed", &held)])),
            (None, None) => Ok((GREEN, fill(&words.green, &slots))),
        };
        Ok(Some(Judged {
            found,
            observations: verdict.observations,
        }))
    }
}

/// The run a check before the work's turn asked for, which the work's check follows.
pub(super) struct Followed {
    pub(super) ask: Ask,
    run: RunId,
    at: work::Time,
}

/// The run the work's check is to follow: none where the driver's block asks none followed, or the check has answered
/// what it asked, or the work's head has moved since.
pub(super) fn followed(round: &Round) -> Result<Option<Followed>, Failed> {
    let asked = driver::precheck::open_follow(&round.flow, &round.kept).map_err(|why| why.to_string())?;
    let Some(Kind::Follow { run, at }) = asked.map(|ask| ask.kind) else {
        return Ok(None);
    };
    let followed = driver::precheck::followed(&round.flow, &round.kept, at).map_err(|why| why.to_string())?;
    // default: an ask no longer kept leaves nothing to follow, and the work's check is as without one.
    Ok(followed.map(|(ask, at)| Followed { ask, run, at }))
}

impl<H: Host> Inner<H> {
    /// Waits for what the followed run finds, making its commits again and asking the host for its verdict as that run
    /// did; gives the words of a failure of the work on the works beneath, and what the host found beyond the work. No
    /// failure where it passed, held, was told to stop, or its commits or runs cannot be had: the check then goes on as
    /// without it.
    pub(super) async fn follow_run(
        &self,
        round: &Round,
        host: &impl Host,
        branch: &Branch<'_>,
        followed: &Followed,
        stop: &mut Stop,
    ) -> (Option<String>, Vec<String>) {
        match self.judge_followed(round, host, branch, followed, stop).await {
            Ok(Some(judged)) => {
                let failed = match judged.found {
                    Ok((RED, said)) => Some(said),
                    // default: a pass, or a failure main has as well, is no failure of the work.
                    Ok(_) | Err(_) => None,
                };
                (failed, judged.observations)
            }
            Ok(None) => (None, Vec::new()),
            Err(why) => {
                engine_log::say!(
                    "the run of {} before its turn was not followed: {}",
                    round.work,
                    why.why
                );
                (None, Vec::new())
            }
        }
    }

    async fn judge_followed(
        &self,
        round: &Round,
        host: &impl Host,
        branch: &Branch<'_>,
        Followed { ask, run, at }: &Followed,
        stop: &mut Stop,
    ) -> Result<Option<Judged>, Failed> {
        let Some(words) = self.words.precheck.as_ref().filter(|_| host.follows_runs()) else {
            return Ok(None);
        };
        let project = &self.project;
        let merges = host.merges_head()?;
        let mut before = ask.main.clone();
        let mut entries: Vec<LotEntry> = Vec::new();
        for (number, head) in ask.base.iter().cloned().chain([(round.work, ask.head.clone())]) {
            let (item, _) =
                (round.ahead.get(&number)).ok_or_else(|| format!("the records of {number} were not given"))?;
            let commit = {
                let _held = self.repository.lock().await;
                // The work beneath has landed, and its worktree may be gone: the trees are worked out in the project's
                // repository, whose configuration this work's worktree shares.
                git::configuration(project, branch.place).await?;
                let tree = match git::merge_of(project, &before, &head).await? {
                    git::Merged::Clean(tree) => tree,
                    git::Merged::Conflict(_) => return Ok(None),
                };
                commit_on(project, (&words.message, merges, *at), number, (&before, &head, &tree)).await?
            };
            before.clone_from(&commit);
            entries.push(LotEntry {
                work: number.0,
                item: item.0,
                head,
                commit,
            });
        }
        let made = (ask.main.as_str(), ask.base.as_slice(), entries.as_slice());
        // A round names none of the runs: those the followed run asked for are found by its own name.
        let asking = (Asking::Round(*run, 1), words);
        self.judge_made(round, host, branch, made, asking, stop).await
    }
}

impl<H: Host> Inner<H> {
    /// The check of a work that is to follow the run its check before the turn asked for: [`check`], with that run
    /// waited for beside it. A failure of the followed run before the lot's last commit fails the whole check fails the
    /// work, which stops what the check waits for and cancels the runs of the whole check it asked for; after it, the
    /// search for the work that fails decides. Where the work lands, the followed runs are cancelled.
    pub(super) async fn check_following(
        &self,
        (round, followed, failed_whole): (&Round, &Followed, &AtomicBool),
        host: &impl Host,
        branch: &Branch<'_>,
        (asking, at, stop, reads): (Asking, work::Time, &mut Stop, ReadsMain<'_>),
        gate: &mut Gate<'_>,
        lot: Option<&lot::InLot>,
    ) -> Result<Option<Checked>, Failed> {
        let words = &self.words.check;
        let (drop_runs, dropped) = watch::channel(false);
        let (settle, settled) = watch::channel(false);
        // The followed runs were asked for from the time of their ask on: a run pushed off the latest runs of its
        // workflow is looked for from then (decision a-run-is-found-by-the-time-its-call-began).
        let mut follower = stop.following(dropped).began(Some(followed.at));
        stop.settled_by(settled);
        let told = stop.round_told();
        let following = self.follow_run(round, host, branch, followed, &mut follower);
        tokio::pin!(following);
        let (mut found, mut heard, mut observed) = (None, false, Vec::new());
        // The check is let go with its block, and with it its hold on `stop`.
        let checked = {
            let checking = check(
                &self.project,
                host,
                branch,
                &self.repository,
                (asking, at, &mut *stop, reads),
                words,
                gate,
                lot,
            );
            tokio::pin!(checking);
            loop {
                tokio::select! {
                    (red, seen) = &mut following, if !heard => {
                        heard = true;
                        observed = seen;
                        if let Some(red) = red && !failed_whole.load(Ordering::SeqCst) {
                            found = Some(red);
                            settle.send_replace(true);
                        }
                    }
                    checked = &mut checking => break checked,
                }
            }
        };
        // Where the work lands, nothing reads the followed runs, which are cancelled. A round told to stop cancels them
        // where nothing keeps them, which takes requests to the host: they are waited for.
        let lands = matches!(&checked, Ok(Some(checked)) if checked.passes());
        if !heard && (lands || *told.borrow()) {
            if lands {
                drop_runs.send_replace(true);
            }
            observed = following.await.1;
        }
        let checked = match (checked, found) {
            (Ok(None), Some(red)) if !*told.borrow() => {
                // The work fails without its lot's verdict: nothing reads the runs of the whole check asked for.
                self.cancel_whole(host, round, stop).await;
                let works = lot.map(|lot| Lotted {
                    works: lot.works(&words.lot.between),
                    ..Lotted::default()
                });
                Ok(Some(Checked::followed_failed(&followed.ask, red, works)))
            }
            (checked, _) => checked,
        };
        Ok(checked?.map(|mut checked| {
            for observation in observed {
                if !checked.observations.contains(&observation) {
                    checked.observations.push(observation);
                }
            }
            checked
        }))
    }
}

/// What came of a run: the value of the choice with its text, or why there is no verdict; and what the host found beyond
/// the work.
struct Judged {
    found: Result<(&'static str, String), String>,
    observations: Vec<String>,
}

impl Judged {
    fn none(why: String) -> Judged {
        Judged {
            found: Err(why),
            observations: Vec::new(),
        }
    }
}

/// The cell's choice, with its text.
fn chosen(outputs: &[(BlockId, Option<Vec<String>>)], value: &str, content: &str) -> Vec<Handed> {
    (outputs.iter())
        .filter(|(_, values)| values.is_some())
        .map(|(block, _)| Handed {
            block: block.clone(),
            content: content.to_string(),
            matters: true,
            value: Some(value.to_string()),
        })
        .collect()
}
