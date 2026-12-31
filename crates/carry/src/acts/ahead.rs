//! The early run of the works next in line (decision the-next-lots-slowest-checks-start-early). The act `ahead` makes,
//! on main, throw-away commits of the works that have the turn and then of the works after them, as their checks would
//! make them, and has the host start on the last the workflows the project declares to run ahead, waiting for none. A
//! check of those works later waits for such a run before it asks for its own ([`follow`]); no verdict is read from it.
//!
//! The run only saves time, so the act never fails for it: what the host refuses or does not answer, or a work that
//! does not merge, is said in what the act hands in, and nothing is held or tried again.

use decide::BlockId;
use driver::ahead::Ahead;
use engine::Came;
use flow::agents::{Ahead as AheadWords, fill, filled_place};
use service::Round;
use store::WorkNumber;
use tokio::sync::Mutex;

use super::{Done, Inner, merged_tree, prose};
use crate::git::{self, Merged};
use crate::held::Stop;
use crate::host::{Branch, Early, EarlyRun, Failed, Host, Landing, LotEntry, Manifest};
use crate::programs::Git;
use crate::settings::Project;
use crate::{file_changes, protected};

/// The place in the words' texts that the works, or one work, fill.
const WORKS: &str = "works";
const WORK: &str = "work";

/// What the latest version of the output of the flow's cell of the act `ahead` says was started; none where the flow
/// has no such cell, or it started nothing.
pub(super) fn kept(round: &Round, words: Option<&AheadWords>) -> Result<Option<Early>, Failed> {
    let block: Option<&BlockId> = (round.flow.cells.iter())
        .find(|cell| cell.act.as_deref() == Some("ahead"))
        .and_then(|cell| round.flow.flow.place(&cell.id))
        .and_then(|place| round.flow.flow.cells()[place].outputs.first());
    let (Some(words), Some(block)) = (words, block) else {
        return Ok(None);
    };
    let Some(latest) = decide::latest_version(&round.kept.records, block, None) else {
        return Ok(None);
    };
    let content = round.kept.content(block, latest).map_err(|why| why.to_string())?;
    Ok(content.and_then(|content| read(words, &content)))
}

/// What the act says it started, and why any other start failed, in the words its file gives.
fn said(words: &AheadWords, early: &Early, failed: &[String]) -> String {
    let works: Vec<String> = (early.works.iter())
        .map(|(work, head)| fill(&words.work, &[(WORK, &work.to_string()), ("head", head)]))
        .collect();
    let runs: Vec<String> = (early.runs.iter())
        .map(|run| fill(&words.run, &[("workflow", &run.workflow), ("call", &run.call)]))
        .collect();
    let started = fill(
        &words.started,
        &[
            (WORKS, &works.join(&words.between)),
            ("base", &early.base),
            ("runs", &runs.join(&words.between)),
        ],
    );
    match failed.is_empty() {
        true => started,
        false => fill(&words.partly, &[("started", &started), ("why", &failed.join(" "))]),
    }
}

/// What a text the act handed in says was started, read back as [`said`] wrote it; none where it started nothing.
fn read(words: &AheadWords, content: &str) -> Option<Early> {
    // default: a text that says no start failed is the started text itself
    let content = filled_place(&words.partly, content, "started").unwrap_or(content);
    let part = |place| filled_place(&words.started, content, place);
    let works = (part(WORKS)?.split(&words.between))
        .map(|one| {
            let work = filled_place(&words.work, one, WORK)?;
            let head = filled_place(&words.work, one, "head")?;
            // default: a text not of the form the act writes names no run it started
            let number = work.strip_prefix('W')?.parse().ok().map(WorkNumber)?;
            Some((number, head.to_string()))
        })
        .collect::<Option<Vec<_>>>()?;
    let runs = (part("runs")?.split(&words.between))
        .map(|one| {
            Some(EarlyRun {
                workflow: filled_place(&words.run, one, "workflow")?.to_string(),
                call: filled_place(&words.run, one, "call")?.to_string(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Early {
        base: part("base")?.to_string(),
        works,
        runs,
    })
}

/// Has the round's verdict on these commits, made on main at `main`, wait for the early run that is of them: one made on
/// the tree of `main`, of works the commits begin with, each at the head its commit was made of, or with nothing but
/// merges of main's code on top of it since ([`same_work`]). Every other early run these works brought is of what is
/// checked no more, and is cancelled where it goes on.
pub(super) async fn follow(
    host: &impl Host,
    project: &Project,
    (repository, place): (&Mutex<()>, &git::Place),
    (commits, main): (&[LotEntry], &str),
    early: &[Early],
    stop: &mut Stop,
) -> Result<(), Failed> {
    if early.is_empty() {
        return Ok(());
    }
    let tree = {
        let _held = repository.lock().await;
        git::git(Git::Read, &project.repo, &["rev-parse", &format!("{main}^{{tree}}")]).await?
    };
    let mut follows = Vec::new();
    for early in early {
        let mut of_these = early.base == tree && early.works.len() <= commits.len();
        for ((work, head), commit) in early.works.iter().zip(commits) {
            of_these = of_these
                && work.0 == commit.work
                && same_work(project, (repository, place), main, (head, &commit.head)).await;
        }
        if of_these && follows.is_empty() {
            follows.clone_from(&early.runs);
        } else if !of_these && let Err(why) = host.cancel_ahead(&early.runs, false, stop).await {
            engine_log::say!("an early run that is of nothing checked now was not cancelled: {why}");
        }
    }
    stop.set_follows(follows);
    Ok(())
}

/// Whether the branch now at `tip` holds the work it held at `head` ([`crate::head::only_mains_above`]), main being at
/// `main`. Where it cannot be read, it is not known to: the early run is then taken for one of something else.
async fn same_work(
    project: &Project,
    (repository, place): (&Mutex<()>, &git::Place),
    main: &str,
    (head, tip): (&str, &str),
) -> bool {
    if head == tip {
        return true;
    }
    let read = async {
        let _held = repository.lock().await;
        git::configuration(project, place).await?;
        crate::head::only_mains_above(&project.repo, main, head, tip).await
    };
    // default: a branch that cannot be read is not known to hold the work, and its early run only saves time
    read.await.unwrap_or_else(|why| {
        engine_log::say!("whether {tip} holds only main's code above {head} was not read: {why}");
        false
    })
}

/// The head a check before a work's turn was asked of, which the work's commit is made of.
pub(super) struct Asked<'a> {
    pub(super) head: &'a str,
    /// Main's head as last read, which a branch may have taken in since the ask.
    pub(super) main: &'a str,
    /// What is said where the branch no longer holds the work asked of, `{work}` the work's number.
    pub(super) moved: &'a str,
}

/// What every commit of an early run is made with.
pub(super) struct Making<'a> {
    pub(super) round: &'a Round,
    /// What it says of a work whose commit is not to be run, `{work}` the work's number, and the commits' message.
    pub(super) not_merging: &'a str,
    pub(super) protected: &'a str,
    pub(super) message: &'a str,
    pub(super) main: String,
    pub(super) merges: bool,
    pub(super) at: work::Time,
}

impl<H: Host> Inner<H> {
    /// The act `ahead`: cancels the runs the work started before, then starts those its latest block of the driver's
    /// asks, where it asks for any, and hands in what it started, or why it started none.
    pub(super) async fn run_ahead(
        &self,
        round: &Round,
        host: &impl Host,
        branch: &Branch<'_>,
        outputs: &[(BlockId, Option<Vec<String>>)],
        stop: &mut Stop,
    ) -> Result<Done, Failed> {
        let words = self.words.ahead.as_ref();
        if let Some(before) = kept(round, words)?
            && let Err(why) = host.cancel_ahead(&before.runs, false, stop).await
        {
            engine_log::say!("the early run of {} was not cancelled: {why}", round.work);
        }
        let asked = driver::ahead::asked(&round.flow, &round.kept).map_err(|why| why.to_string())?;
        let (Some(asked), Some(words)) = (asked, words) else {
            return Ok(Done::HandsIn(Box::new(Came::hands_in(Vec::new()))));
        };
        let started = self.start_ahead(round, host, branch, &asked, words, stop).await;
        if stop.was_told() {
            // Nothing is handed in, so no record would name the runs: they are cancelled now.
            // default: a start that failed asked for no run, so there is none to cancel.
            if let Ok((early, _)) = &started
                && let Err(why) = host.cancel_ahead(&early.runs, true, &Stop::never()).await
            {
                engine_log::say!(
                    "the early run of {}, stopped as it started, was not cancelled: {why}",
                    round.work
                );
            }
            return Ok(Done::Stopped);
        }
        let content = match started {
            Ok((early, failed)) => said(words, &early, &failed),
            Err(why) => {
                let works: Vec<String> = asked.next.iter().map(WorkNumber::to_string).collect();
                let works = works.join(&words.between);
                fill(&words.failed, &[(WORKS, &works), ("why", &why.to_string())])
            }
        };
        Ok(Done::HandsIn(Box::new(Came::hands_in(prose(outputs, &content)))))
    }

    /// Makes the commits and has the host start the runs on the last of them; gives what was started and why any other
    /// start failed, or, where nothing was, why.
    async fn start_ahead(
        &self,
        round: &Round,
        host: &impl Host,
        branch: &Branch<'_>,
        asked: &Ahead,
        words: &AheadWords,
        stop: &mut Stop,
    ) -> Result<(Early, Vec<String>), Failed> {
        let at = driver::ahead::block_of(&round.flow)
            .and_then(|(block, _)| decide::latest_version(&round.kept.records, block, None))
            .and_then(|version| round.kept.time_of(version))
            .ok_or("the work's records hold no time for what asks for the early run")?;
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
        for number in &asked.turn {
            before = self.commit_ahead(&making, *number, None, &before).await??.commit;
        }
        let base = before.clone();
        let mut entries: Vec<LotEntry> = Vec::new();
        for number in &asked.next {
            match self.commit_ahead(&making, *number, None, &before).await? {
                Ok(entry) => {
                    before.clone_from(&entry.commit);
                    entries.push(entry);
                }
                // The works before it are run; it and those after it are not.
                Err(why) if entries.is_empty() => return Err(why),
                Err(why) => {
                    engine_log::say!("the early run goes on without {number} and the works after it: {why}");
                    break;
                }
            }
        }
        let tree = git::git(
            Git::Read,
            &self.project.repo,
            &["rev-parse", &format!("{base}^{{tree}}")],
        )
        .await?;
        let manifest = Manifest::new(&base, &entries)?;
        let started = host.run_ahead(branch, manifest, &host.check_settings(), stop).await?;
        if started.runs.is_empty() {
            return Err(match started.failed.is_empty() {
                true => "the host started no run".into(),
                false => started.failed.join(" ").into(),
            });
        }
        let early = Early {
            base: tree,
            works: (entries.iter())
                .map(|entry| (WorkNumber(entry.work), entry.head.clone()))
                .collect(),
            runs: started.runs,
        };
        Ok((early, started.failed))
    }

    /// The commit of one work on `before`, as its check would make it, in words of its own: of the head of its branch, or,
    /// given what was `asked`, of that head, where the branch holds nothing above it but merges of main's code. The inner
    /// error says why this work's commit is not to be run: its branch holds another work than asked, it does not merge,
    /// or it changes a protected file the owner has not let merge.
    pub(super) async fn commit_ahead(
        &self,
        making: &Making<'_>,
        number: WorkNumber,
        asked: Option<Asked<'_>>,
        before: &str,
    ) -> Result<Result<LotEntry, Failed>, Failed> {
        let project = &self.project;
        let (item, work) =
            (making.round.ahead.get(&number)).ok_or_else(|| format!("the records of {number} were not given"))?;
        let place = git::place(&self.data, &self.tag, number);
        git::worktree(&place)?;
        let _held = self.repository.lock().await;
        git::configuration(project, &place).await?;
        let tip = git::git(Git::Read, &project.repo, &["rev-parse", &place.reference()]).await?;
        let named = number.to_string();
        let left = |why: &str| Ok(Err(Failed::from(fill(why, &[(WORK, &named)]))));
        let head = match asked {
            Some(asked) => {
                if !crate::head::only_mains_above(&project.repo, asked.main, asked.head, &tip).await? {
                    return left(asked.moved);
                }
                asked.head.to_string()
            }
            None => tip,
        };
        // default: the inner error is a conflict with main, said as not merging
        let Ok(on_main) = merged_tree(project, &making.main, &head, &self.words.check).await? else {
            return left(making.not_merging);
        };
        let tree = match before == making.main {
            true => on_main.clone(),
            false => match git::merge_of(project, before, &head).await? {
                Merged::Clean(tree) => tree,
                Merged::Conflict(_) => return left(making.not_merging),
            },
        };
        let protecting = self.protecting.get();
        if let Some(ask) = &protecting.words {
            let mut change = file_changes::change(&place, &making.main, &on_main, &protecting.paths).await?;
            let asked = protected::Asked::of(ask, &protecting.texts);
            let commits = (making.main.as_str(), making.main.as_str(), on_main.as_str());
            protected::prepare(&place, work, asked, commits, &mut change).await?;
            let temporary = (change.files.iter()).any(|file| protected::never_merges(&protecting.temporary, file));
            let parts = protected::parted(work, asked, change, &Default::default());
            let held = !protected::held(work, ask, &parts.answered).is_empty()
                || (protecting.texts.question())
                    .is_some_and(|ask| !protected::held(work, ask, &parts.owners).is_empty());
            if temporary || held {
                return left(making.protected);
            }
        }
        let made = (making.message, making.merges, making.at);
        let commit = commit_on(project, made, number, (before, &head, &tree)).await?;
        Ok(Ok(LotEntry {
            work: number.0,
            item: item.0,
            head,
            commit,
        }))
    }
}

/// The throw-away commit of the work's `head` on `before` with the tree of merging it there, in the words of `message`:
/// every commit made of a work ahead of its check is made here, so that one made again is the same commit.
pub(super) async fn commit_on(
    project: &Project,
    (message, merges, at): (&str, bool, work::Time),
    number: WorkNumber,
    (before, head, tree): (&str, &str, &str),
) -> Result<String, Failed> {
    let landing = Landing {
        message: fill(message, &[(WORK, &number.to_string())]),
        merges,
    };
    Ok(git::commit_tree(project, (before, head, tree), &landing, at).await?)
}
