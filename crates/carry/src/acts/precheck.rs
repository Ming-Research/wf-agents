//! The check of a waiting work before its turn (decision a-waiting-work-is-checked-on-top-of-the-lot-being-checked).
//! The act `precheck` makes, on main, throw-away commits of the works the driver's ask names beneath the work and then
//! of the work, has the host judge the last by the workflows the project declares for it, and hands in what came of it.
//! Nothing it makes lands. Where the work fails on main itself, or the driver asks for what an earlier run found to be
//! acted on, the check's block says so, at which the work's implementing cell runs.

use decide::{BlockId, run::Failure};
use driver::precheck::Ask;
use engine::Came;
use flow::agents::{Precheck as Words, fill};
use service::Round;
use tokio::sync::Mutex;
use work::{Handed, Said};

use super::{Done, Inner, ahead::Making, prose};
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
        if asked.deliver {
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
        let making = Making {
            round,
            not_merging: &words.not_merging,
            protected: &words.protected,
            message: &words.message,
            main: host.main().await?,
            merges: host.merges_head()?,
            at,
        };
        let mut before = making.main.clone();
        let mut entries: Vec<LotEntry> = Vec::new();
        let works = asked.base.iter().cloned().chain([(round.work, asked.head.clone())]);
        for (number, head) in works {
            let entry = match self.commit_ahead(&making, number, &before).await? {
                Ok(entry) => entry,
                Err(why) => return Ok(Some(Judged::none(why.why))),
            };
            if entry.head != head {
                return Ok(Some(Judged::none(fill(&words.moved, &[("work", &number.to_string())]))));
            }
            before.clone_from(&entry.commit);
            entries.push(entry);
        }
        let manifest = Manifest::new(&making.main, &entries)?;
        let settings = host.check_settings();
        let judge = host.judge(
            branch,
            manifest,
            &settings,
            &Part::BeforeTurn,
            Asking::Round(round.run, round.number),
            &self.repository as &Mutex<()>,
            stop,
        );
        let Some(verdict) = judge.await? else {
            return Ok(None);
        };
        let base = driver::precheck::base_said(&round.flow, &asked.base);
        let slots = [("commit", before.as_str()), ("main", &making.main), ("base", &base)];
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
