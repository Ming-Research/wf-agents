//! What the agents' tool `run_tests` does for a request with `"lock": true`, before anything else the request names: the
//! project's lock commands (`[[lock]]` of its declaration) are run on a checkout of the head of the work's branch, and
//! the lock files they change, the files the declaration names and no others, are committed there by the engine and
//! put into the worktree, once the checkout is taken away, by the update that moves a checked-out branch to a commit
//! made already ([`git::advance_work`]): no merge is made, whatever the repository's settings say of one, and no file
//! the worktree ignores is overwritten. The commands read the committed files only, so what the worktree holds besides
//! its head is not in the lock files; they run on the engine's machine as the declaration names them, which is the one
//! case, with the local check, where what an agent wrote in a committed file may name a program the engine runs
//! (principle agent-writing-is-data).
//!
//! The update is the only step that changes the branch: a step stopped before it leaves the worktree as it was, one
//! the update refused leaves it as it was and says why, and one stopped after it leaves a commit that the same request,
//! asked again, finds its files already in. An update that stopped where it cannot tell what it did is said to the
//! agent, which owns the worktree, with what it left. Every refusal of the request itself is said before a command is
//! run.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex as Plain, PoisonError, Weak};

use decide::RunId;
use flow::agents::{Lock, LockWords, fill};
use store::WorkNumber;
use tokio::sync::Mutex;
use work::Work;

use crate::commit_lines::Whose;
use crate::git::{self, With};
use crate::held::Stop;
use crate::host::{Asking, Branch, Failed, Named};
use crate::process::{self, Ran};
use crate::programs::Git;
use crate::settings::{Project, Settings};

/// What a project's request for the lock files runs, and with what: its commands, the variables they are given, and the
/// lock of the repository the acts hold.
#[derive(Clone, Debug)]
pub struct Locking {
    /// The project's `[[lock]]` entries, in order.
    pub entries: Vec<Lock>,
    /// The variables a command is given beside the engine's kept ones, by name and value: those its declaration names
    /// for its toolchain, then those every agent's program has beside the flows, which nothing before them changes.
    pub given: Vec<(String, String)>,
    /// The names of the engine's variables the installation keeps for the agents (`agents.env`).
    pub named: Vec<String>,
    /// The lock the acts hold while they work in the project's repository, held to make and to take away the checkout.
    pub repository: Arc<Mutex<()>>,
    /// The turns of the works' steps: the steps of one work follow one another.
    pub turns: Arc<Turns>,
}

/// The turn of each work that has a step under way or waiting. The steps of one work make their checkout at one place and
/// take its branch on from where they saw it, so two of them at once, as two requests of one return are, would take each
/// other's checkout away; the steps of different works go on together.
#[derive(Debug, Default)]
pub struct Turns {
    steps: Plain<BTreeMap<WorkNumber, Weak<Mutex<()>>>>,
    /// The rounds of a line that changes only the project's tests that this process has carried, each once it held its
    /// work's turn.
    carried: Plain<BTreeSet<(WorkNumber, RunId, usize)>>,
    /// What each work's owed restores name, as the carrier last found it in this process: nothing owed, or the files,
    /// none of which where they could not be looked for. No entry for a work it has not looked at.
    owed: Plain<BTreeMap<WorkNumber, Option<Vec<String>>>>,
}

impl Turns {
    /// The turn of this work, the same one for as long as a step holds or waits for it.
    pub(crate) fn of(&self, work: WorkNumber) -> Arc<Mutex<()>> {
        // default: a poisoned lock of the turns table is recovered, as an entry is whole or absent.
        let mut turns = self.steps.lock().unwrap_or_else(PoisonError::into_inner);
        turns.retain(|_, turn| turn.strong_count() > 0);
        if let Some(turn) = turns.get(&work).and_then(Weak::upgrade) {
            return turn;
        }
        let turn = Arc::new(Mutex::new(()));
        turns.insert(work, Arc::downgrade(&turn));
        turn
    }

    /// Says that the round, which changes only tests, holds its work's turn in this process.
    pub(crate) fn carries(&self, work: WorkNumber, run: RunId, round: usize) {
        // default: a poisoned lock of the set is recovered, as an entry is whole or absent.
        (self.carried.lock().unwrap_or_else(PoisonError::into_inner)).insert((work, run, round));
    }

    fn is_carried(&self, work: WorkNumber, run: RunId, round: usize) -> bool {
        // default: as [`Turns::carries`].
        (self.carried.lock().unwrap_or_else(PoisonError::into_inner)).contains(&(work, run, round))
    }

    /// Says what the work owes now: nothing, or a restore of these files, none where they could not be looked for.
    pub(crate) fn owes(&self, work: WorkNumber, files: Option<Vec<String>>) {
        // default: as [`Turns::carries`].
        (self.owed.lock().unwrap_or_else(PoisonError::into_inner)).insert(work, files);
    }

    fn owed(&self, work: WorkNumber) -> Option<Option<Vec<String>>> {
        // default: as [`Turns::carries`].
        (self.owed.lock().unwrap_or_else(PoisonError::into_inner))
            .get(&work)
            .cloned()
    }
}

impl Locking {
    /// A project that declares no lock command.
    pub fn none() -> Locking {
        Locking {
            entries: Vec::new(),
            given: Vec::new(),
            named: Vec::new(),
            repository: Arc::new(Mutex::new(())),
            turns: Arc::default(),
        }
    }

    /// What a project's declaration, the files beside the flows and the installation's settings give a request for the
    /// lock files to run: the declaration's `[[lock]]` entries, the variables its `[environment]` names and then those
    /// every agent's program has (`refused.toml`), and the names of the engine's variables the installation keeps for
    /// the agents. It holds a lock of its own, which [`Locking::holding`] takes the place of.
    pub fn of(declaration: &flow::agents::Declaration, beside: &flow::agents::Agents, settings: &Settings) -> Locking {
        Locking {
            entries: declaration.lock.clone(),
            given: (declaration.environment.iter())
                .chain(beside.refused.environment.iter())
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            named: settings.agents.env.clone(),
            repository: Arc::new(Mutex::new(())),
            turns: Arc::default(),
        }
    }

    /// The same commands, making and taking away their checkout holding this lock of the repository.
    pub fn holding(self, repository: Arc<Mutex<()>>) -> Locking {
        Locking { repository, ..self }
    }
}

/// What came of a request for the lock files.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Updated {
    /// It ended at once, nothing changed, in these words: a refusal, or a command that failed.
    Said(String),
    /// The exact commit with the lock files as the commands left them, and the words reporting that commit.
    Standing { commit: String, said: String },
    /// It was told to stop, and the worktree is as it was.
    Withdrawn,
}

/// What a request for the lock files is run with: the project and its commit words, the work's branch, the words of the
/// tool, whether the asking cell may change the branch and the call that asks.
pub(crate) struct Update<'a> {
    pub project: &'a Project,
    pub branch: &'a Branch<'a>,
    pub words: &'a LockWords,
    pub may_change: bool,
    pub asking: Asking,
    /// The work as it was kept when the asking round was handed out.
    pub kept: &'a Work,
}

/// Runs the lock commands for the request and commits the files they change, or says why it did not. An `Err` is a
/// fault of the engine's own acts, which the agent is told as of a check that could not be run.
pub(crate) async fn update(
    locking: &Locking,
    request: &Update<'_>,
    named: &Named,
    stop: &mut Stop,
) -> Result<Updated, Failed> {
    let words = request.words;
    // Waiting for the work's turn is told to stop as a step is: the worktree is as it was.
    let turn = locking.turns.of(request.branch.work);
    let _turn = tokio::select! {
        held = turn.lock_owned() => held,
        () = stop.told() => return Ok(Updated::Withdrawn),
    };
    if let Some(said) = refusal(locking, request, named).await? {
        return Ok(Updated::Said(said));
    }
    if let Some(said) = not_while_a_testing_round_stands(locking, request) {
        return Ok(Updated::Said(said));
    }
    let place = request.branch.place;
    let dir = git::worktree(place)?;
    let head = git::git(Git::Read, &dir, &["rev-parse", "HEAD"]).await?;
    let files = declared_files(&locking.entries);
    let checkout = {
        let _held = locking.repository.lock().await;
        git::check_out(request.project, place, git::checking(place), &head).await?
    };
    let ran = prepare(locking, request, &checkout, &files, stop).await;
    let taken = {
        let _held = locking.repository.lock().await;
        git::take_away_check(request.project, &checkout).await
    };
    let prepared = ran?;
    taken.map_err(|why| {
        Failed::from(format!(
            "the checkout the lock commands ran on could not be taken away: {why}"
        ))
    })?;
    let commit = match prepared {
        Prepared::Said(said) => return Ok(Updated::Said(said)),
        Prepared::Withdrawn => return Ok(Updated::Withdrawn),
        // Nothing was committed: the commit the commands ran on is the one with those lock files.
        Prepared::Nothing => head,
        // The worktree takes the commit once the checkout is away, which is the place the update is prepared in. A
        // refusal of the update, a file the worktree ignores in the way, and one that stopped where it cannot tell
        // what it did are both told to the agent as a fault of the engine's own acts, in the update's own words.
        Prepared::Commit(commit) => {
            git::advance_work(request.project, place, &head, &commit)
                .await
                .map_err(|unmoved| match unmoved {
                    git::Unmoved::Refused(why) | git::Unmoved::Uncertain(why) => Failed::from(why),
                })?;
            commit
        }
    };
    let mut said = fill(&words.standing, &[("commit", &commit)]);
    let untracked = git::untracked(&dir).await?;
    if !untracked.trim().is_empty() {
        said = format!("{said}\n\n{}", fill(&words.untracked, &[("files", &untracked)]));
    }
    Ok(Updated::Standing { commit, said })
}

/// Why no commit is made while the work's branch may hold what a testing round changed outside the tests: a round that
/// was cut off, whose records show it unended and which this process has not carried, or a restore that is owed. None
/// where neither is so.
fn not_while_a_testing_round_stands(locking: &Locking, request: &Update<'_>) -> Option<String> {
    let (work, kept, words) = (request.branch.work, request.kept, request.words);
    let cut_off = (kept.began_on.iter()).any(|b| {
        !kept.back.contains_key(&(b.run, b.round))
            && kept.records.run_unended(b.run)
            && !locking.turns.is_carried(work, b.run, b.round)
    });
    if cut_off {
        return Some(words.testing_unfinished.clone());
    }
    // default: where this process has looked at nothing, what is owed is what the records say.
    let owed = locking.turns.owed(work).unwrap_or_else(|| {
        let owed = work::restores::owed(kept);
        (!owed.is_empty()).then(|| {
            (owed.iter())
                .flat_map(|restore| restore.files.iter().map(|file| file.path.clone()))
                .collect()
        })
    });
    owed.map(|files| match files.is_empty() {
        true => words.restore_unlooked.clone(),
        false => fill(&words.restore_owed, &[("files", &files.join(", "))]),
    })
}

/// Why the request is refused, in the tool's words, before anything is run; none where it is not.
async fn refusal(locking: &Locking, request: &Update<'_>, named: &Named) -> Result<Option<String>, Failed> {
    let words = request.words;
    if !request.may_change {
        return Ok(Some(words.not_its_to_change.clone()));
    }
    if locking.entries.is_empty() {
        return Ok(Some(words.none_declared.clone()));
    }
    if named.commit.is_some() {
        return Ok(Some(words.commit_named.clone()));
    }
    let place = request.branch.place;
    let dir = git::worktree(place)?;
    // The looks at what the worktree holds uncommitted run the filters the configuration names on a file whose time
    // changed, as the agent's round left it: the configuration is refused first.
    git::configuration(request.project, place).await?;
    if let Some(off) = git::on_branch(place).await? {
        return Ok(Some(fill(&words.not_on_branch, &off.slots())));
    }
    if git::merging(&dir).await? {
        return Ok(Some(words.merging.clone()));
    }
    let changes = git::uncommitted(&dir).await?;
    if !changes.trim().is_empty() {
        return Ok(Some(fill(&words.uncommitted, &[("changes", &changes)])));
    }
    let files = declared_files(&locking.entries);
    let differing = status_of(&dir, &files).await?;
    if !differing.trim().is_empty() {
        return Ok(Some(fill(&words.declared_changed, &[("files", &differing)])));
    }
    Ok(None)
}

/// The files the entries may change, each once, in the order they are named.
fn declared_files(entries: &[Lock]) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    for file in entries.iter().flat_map(|entry| &entry.files) {
        if !files.contains(file) {
            files.push(file.clone());
        }
    }
    files
}

/// What `git status --porcelain` lists of these paths, untracked files too.
async fn status_of(dir: &Path, files: &[String]) -> Result<String, String> {
    let mut args = vec!["status", "--porcelain", "--untracked-files=all", "--"];
    args.extend(files.iter().map(String::as_str));
    git::git(Git::Read, dir, &args).await
}

/// What came of the commands in the checkout.
#[derive(Debug, PartialEq, Eq)]
enum Prepared {
    Said(String),
    Withdrawn,
    /// The commands left every lock file as the commit has it: there is nothing to commit.
    Nothing,
    /// The commit the engine made in the checkout, which no branch holds yet.
    Commit(String),
}

/// Runs the commands in the checkout, in order, and commits there the declared files they changed, by the engine's
/// identity, with the lines that name the item and the work. Nothing of the worktree is touched.
async fn prepare(
    locking: &Locking,
    request: &Update<'_>,
    checkout: &Path,
    files: &[String],
    stop: &mut Stop,
) -> Result<Prepared, Failed> {
    let words = request.words;
    for entry in &locking.entries {
        let command = process::shell_given(&entry.command, checkout, &locking.named, &locking.given);
        let ran = match process::run(command, None, None, stop).await {
            Ok(ran) => ran,
            Err(why) => {
                let said = fill(&words.could_not, &[("command", &entry.command), ("why", &why)]);
                return Ok(Prepared::Said(said));
            }
        };
        match ran {
            Ran::Stopped => return Ok(Prepared::Withdrawn),
            Ran::Ended {
                status, stdout, left, ..
            } => {
                stop.left_behind(request.asking, left);
                if !status.success() {
                    let status = status.to_string();
                    let said = process::tail(&stdout);
                    let places: [(&str, &str); 3] = [("command", &entry.command), ("status", &status), ("said", &said)];
                    return Ok(Prepared::Said(fill(&words.failed, &places)));
                }
            }
        }
    }
    // What the commands wrote is added, which runs the clean filters the configuration names: the configuration is
    // refused again after the commands, which another work's agent may have written meanwhile. The update that takes
    // the commit into the worktree, which runs its smudge filters, refuses it once more before it writes.
    git::configuration(request.project, request.branch.place).await?;
    let present = present(checkout, files).await?;
    if present.is_empty() {
        return Ok(Prepared::Nothing);
    }
    let mut add = vec!["add", "-A", "--"];
    add.extend(present.iter().map(String::as_str));
    git::git(Git::Change, checkout, &add).await?;
    let mut changed = vec!["diff", "--cached", "--name-only", "--"];
    changed.extend(present.iter().map(String::as_str));
    if git::git(Git::Read, checkout, &changed).await?.trim().is_empty() {
        return Ok(Prepared::Nothing);
    }
    let commits = &request.project.commits;
    let whose = Whose {
        item: request.branch.item,
        work: request.branch.work,
    };
    let message = whose.ending(commits, &commits.lock);
    let with = With::by(&request.project.identity.get());
    git::git_with(Git::Change, checkout, &with, &["commit", "-m", &message]).await?;
    Ok(Prepared::Commit(
        git::git(Git::Read, checkout, &["rev-parse", "HEAD"]).await?,
    ))
}

/// Those of the files that stand in the checkout, or are tracked there, so that a path git has nothing for is not given
/// to it.
async fn present(checkout: &Path, files: &[String]) -> Result<Vec<String>, String> {
    let mut args = vec!["ls-files", "--"];
    args.extend(files.iter().map(String::as_str));
    let tracked = git::git(Git::Read, checkout, &args).await?;
    let tracked: Vec<&str> = tracked.lines().collect();
    Ok(files
        .iter()
        .filter(|file| checkout.join(file).symlink_metadata().is_ok() || tracked.contains(&file.as_str()))
        .cloned()
        .collect())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use decide::HaltId;
    use store::{ItemNumber, WorkNumber};

    use super::super::tests::lock_said;
    use super::*;
    use crate::git::Place;
    use crate::git::tests::{Repo, commit, run};
    use crate::held::Held;

    const WORK: WorkNumber = WorkNumber(1);

    /// The repository with the work's branch and worktree made, as the acts make them.
    /// Waits until a second step waits for the turn the first holds: the turn is then held by the first's hold, the
    /// second's wait and the test. For ten seconds of real time at most.
    async fn waits_for_the_turn(turn: &Arc<Mutex<()>>) {
        let began = Instant::now();
        while Arc::strong_count(turn) < 3 {
            assert!(
                began.elapsed() < Duration::from_secs(10),
                "no second step waited for the turn"
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    async fn made(repo: &Repo) -> Place {
        let place = repo.place(WORK);
        git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
        place
    }

    fn entry(command: &str, files: &[&str]) -> Lock {
        Lock {
            command: command.to_string(),
            files: files.iter().map(|file| file.to_string()).collect(),
        }
    }

    fn locking(entries: Vec<Lock>) -> Locking {
        Locking {
            entries,
            ..Locking::none()
        }
    }

    fn asking_for_the_lock() -> Named {
        Named {
            lock: true,
            ..Named::default()
        }
    }

    fn branch_of<'a>(place: &'a Place) -> Branch<'a> {
        Branch {
            work: WORK,
            item: ItemNumber(36),
            title: "Greet the user",
            about: "",
            place,
            continues: None,
        }
    }

    /// The request for the lock files, from a cell that may change the branch where `may_change` says it may.
    async fn updated(
        repo: &Repo,
        place: &Place,
        locking: &Locking,
        named: &Named,
        may_change: bool,
    ) -> Result<Updated, Failed> {
        let branch = branch_of(place);
        let words = lock_said();
        let update = Update {
            project: &repo.project,
            branch: &branch,
            words: &words,
            may_change,
            asking: Asking::Call(HaltId(1)),
            kept: &Work::default(),
        };
        super::update(locking, &update, named, &mut Stop::never()).await
    }

    /// The request for the lock files of this work, from a cell that may change the branch, told to stop as `stop` is.
    async fn updated_for(
        repo: &Repo,
        work: WorkNumber,
        place: &Place,
        locking: &Locking,
        stop: &mut Stop,
    ) -> Result<Updated, Failed> {
        let branch = Branch {
            work,
            ..branch_of(place)
        };
        let words = lock_said();
        let update = Update {
            project: &repo.project,
            branch: &branch,
            words: &words,
            may_change: true,
            asking: Asking::Call(HaltId(1)),
            kept: &Work::default(),
        };
        super::update(locking, &update, &asking_for_the_lock(), stop).await
    }

    fn head(place: &Place) -> String {
        run(&place.dir, &["rev-parse", "HEAD"])
    }

    // While a testing round was cut off and not carried, or a restore is owed, nothing is committed and the refusal says
    // why; once this process carries the round, or has found the restore made, the commands run. Fails where the lock
    // step commits over what a testing round changed, or refuses once nothing stands.
    #[tokio::test]
    async fn nothing_is_committed_while_a_testing_round_is_cut_off_or_a_restore_is_owed() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let locking = locking(vec![entry("echo locked > Cargo.lock", &["Cargo.lock"])]);
        let asked = async |kept: &Work| {
            let branch = branch_of(&place);
            let words = lock_said();
            let update = Update {
                project: &repo.project,
                branch: &branch,
                words: &words,
                may_change: true,
                asking: Asking::Call(HaltId(1)),
                kept,
            };
            super::update(&locking, &update, &asking_for_the_lock(), &mut Stop::never())
                .await
                .unwrap()
        };
        let mut cut_off = Work {
            began_on: vec![work::BeganOn {
                at: decide::Seq(2),
                run: RunId(7),
                round: 1,
                head: None,
            }]
            .into(),
            ..Work::default()
        };
        cut_off.records.extend_rounds([decide::Round {
            run: RunId(7),
            at: decide::Seq(1),
        }]);
        let owed = Work {
            restores: vec![work::restores::Restore {
                at: decide::Seq(3),
                run: RunId(7),
                round: 1,
                began: None,
                agents: None,
                files: vec![work::RestoreFile {
                    path: "src/lib.rs".to_string(),
                    from: None,
                    refused: None,
                }],
            }]
            .into(),
            ..Work::default()
        };
        let before = head(&place);
        assert_eq!(
            asked(&cut_off).await,
            Updated::Said("LOCK-TESTING-UNFINISHED".to_string())
        );
        assert_eq!(
            asked(&owed).await,
            Updated::Said("LOCK-RESTORE-OWED src/lib.rs".to_string())
        );
        // A restore of files that could not be looked for is owed as well, by what the records say and by what the
        // carrier said.
        let mut unlooked = owed.clone();
        let mut restore = unlooked.restores.iter().next().expect("one is owed").clone();
        restore.files.clear();
        unlooked.restores = vec![restore].into();
        let said = Updated::Said("LOCK-RESTORE-UNLOOKED".to_string());
        assert_eq!(asked(&unlooked).await, said);
        locking.turns.owes(WORK, Some(Vec::new()));
        assert_eq!(asked(&Work::default()).await, said);
        assert_eq!(head(&place), before);
        locking.turns.carries(WORK, RunId(7), 1);
        locking.turns.owes(WORK, None);
        for kept in [&cut_off, &owed] {
            assert!(matches!(asked(kept).await, Updated::Standing { .. }));
        }
    }

    fn commits_since(place: &Place, before: &str) -> usize {
        let range = format!("{before}..HEAD");
        run(&place.dir, &["rev-list", "--count", &range]).parse().unwrap()
    }

    /// Whether the repository lists a checkout made for the lock commands, and the directory exists.
    fn a_checkout_is_left(repo: &Repo, place: &Place) -> bool {
        let listed = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
        git::checking(place).exists() || listed.contains(".check")
    }

    // The request first looks at what the worktree holds uncommitted, as the agent's round left it, which runs the
    // clean filter the configuration names on a tracked file whose time changed: the configuration is refused before
    // that look, and the filter does not run.
    #[tokio::test]
    async fn a_filter_refuses_the_request_before_the_worktree_is_looked_at() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let (program, marked) = (repo.data.join("clean"), repo.data.join("clean-ran"));
        crate::git::tests::marking(&program, &marked);
        crate::git::tests::filtering(&repo.project.repo, &program, &place.dir.join("greeting.txt"));
        let commands = locking(vec![entry("echo one > a.lock", &["a.lock"])]);
        let refused = updated(&repo, &place, &commands, &asking_for_the_lock(), true).await;
        assert!(
            matches!(&refused, Err(failed) if failed.why.contains("filter.x.clean")),
            "{refused:?}"
        );
        assert!(!marked.exists(), "the clean filter was run");
    }

    // What the commands wrote is added and taken into the worktree, which runs the filters the configuration names for
    // those files. A smudge filter named while the commands ran, here by the command itself, refuses the request
    // before the worktree takes the commit, and the filter does not run.
    #[tokio::test]
    async fn a_filter_named_while_the_commands_ran_refuses_the_request_before_the_worktree_takes_the_commit() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let (program, marked) = (repo.data.join("smudge"), repo.data.join("smudge-ran"));
        crate::git::tests::marking(&program, &marked);
        std::fs::write(repo.project.repo.join(".git/info/attributes"), "* filter=x\n").unwrap();
        let config = repo.project.repo.join(".git/config");
        let command = format!(
            "echo one > a.lock && printf '[filter \"x\"]\\n\\tsmudge = %s\\n' '{}' >> '{}'",
            program.display(),
            config.display()
        );
        let commands = locking(vec![entry(&command, &["a.lock"])]);
        let refused = updated(&repo, &place, &commands, &asking_for_the_lock(), true).await;
        assert!(
            matches!(&refused, Err(failed) if failed.why.contains("filter.x.smudge")),
            "{refused:?}"
        );
        assert!(!marked.exists(), "the smudge filter was run");
    }

    // The worktree takes the commit the engine made as the head of the work's branch, whatever the repository's settings
    // say of a merge on that branch: `-s ours` set for the branch, which makes a merge commit of a fast-forward and loses
    // the lock files' change, and `pull.twohead=subtree` as the repository's default, which `git merge` takes for the
    // strategy where the branch names none, add no commit, no parent and no change to the files. Both are set, so that
    // the commit is taken itself only where neither reaches the update. Fails where the worktree takes it by
    // `git merge`, which makes an extra merge commit.
    #[tokio::test]
    async fn the_worktree_takes_the_commit_itself_whatever_the_branch_and_the_repository_say_of_a_merge() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let option = format!("branch.{}.mergeOptions", place.branch);
        run(&repo.project.repo, &["config", &option, "-s ours"]);
        run(&repo.project.repo, &["config", "pull.twohead", "subtree"]);
        let before = head(&place);
        let commands = locking(vec![entry("echo one > a.lock", &["a.lock"])]);

        let said = updated(&repo, &place, &commands, &asking_for_the_lock(), true).await;

        assert!(matches!(said, Ok(Updated::Standing { .. })), "{said:?}");
        // One commit after the branch's head, whose only parent that head is.
        let commits = run(&place.dir, &["rev-list", "--parents", &format!("{before}..HEAD")]);
        assert_eq!(commits.lines().count(), 1, "{commits}");
        assert!(commits.ends_with(&format!(" {before}")), "{commits}");
        assert_eq!(std::fs::read_to_string(place.dir.join("a.lock")).unwrap(), "one\n");
        assert!(!a_checkout_is_left(&repo, &place));
    }

    // A file the worktree ignores that a lock file is written over is kept: the request is refused, saying the file, and
    // the branch, the index and the bytes are as they were, with no checkout left. The rule is the worktree's alone, so
    // the checkout the commands run in does not see it and commits the file. Fails where the worktree takes the commit
    // with `git merge --ff-only`, which writes the commit's bytes over the file.
    #[tokio::test]
    async fn a_file_the_worktree_ignores_where_a_lock_file_is_written_is_kept_and_the_request_refused() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        std::fs::write(place.dir.join(".gitignore"), ".gitignore\na.lock\n").unwrap();
        std::fs::write(place.dir.join("a.lock"), "mine\n").unwrap();
        let before = head(&place);
        let commands = locking(vec![entry("echo one > a.lock", &["a.lock"])]);

        let refused = updated(&repo, &place, &commands, &asking_for_the_lock(), true).await;

        assert!(
            matches!(&refused, Err(failed) if failed.why.contains("a.lock")),
            "{refused:?}"
        );
        assert_eq!(std::fs::read_to_string(place.dir.join("a.lock")).unwrap(), "mine\n");
        assert_eq!(head(&place), before);
        assert!(!a_checkout_is_left(&repo, &place));
    }

    // An update that stops where it cannot tell what it did is told to the agent, which owns the worktree, as the update's
    // own words: what differs, the worktree and the branch it was for, and the reservation of the worktree's own index,
    // which the agent can see, not the repository's. The stop is made by a filter that, as the commit is written into the
    // worktree, changes a tracked file there. Fails where the stop is not told, or is said by the owner's checkout.
    #[tokio::test]
    async fn an_update_that_cannot_tell_what_it_did_is_told_to_the_agent_by_its_worktree() {
        let repo = Repo::new("true");
        repo.project.allowed.set(vec!["filter.*".into()]);
        let place = made(&repo).await;
        std::fs::write(repo.project.repo.join(".git/info/attributes"), "*.lock filter=slow\n").unwrap();
        let smudge = "case \"$PWD\" in */repository) cat;; *) echo changed >> greeting.txt; cat;; esac";
        run(&repo.project.repo, &["config", "filter.slow.smudge", smudge]);
        let before = head(&place);
        let commands = locking(vec![entry("echo one > a.lock", &["a.lock"])]);

        let told = updated(&repo, &place, &commands, &asking_for_the_lock(), true).await;

        let Err(failed) = told else {
            panic!("the stop was not told to the agent: {told:?}");
        };
        let index = run(
            &place.dir,
            &["rev-parse", "--path-format=absolute", "--git-path", "index"],
        );
        let why = failed.why;
        assert!(
            why.contains("the files differ from the commit after the write"),
            "{why}"
        );
        assert!(why.contains("Whether they are the commit's was not confirmed"), "{why}");
        assert!(why.contains(&place.dir.display().to_string()), "{why}");
        // The update says where the branch stands in its own words: the work's branch, not main.
        assert!(why.contains(&format!("{} is at ", place.branch)), "{why}");
        assert!(why.contains(&format!("{index}.lock")), "{why}");
        let owners = format!("{}/.git/index.lock", repo.project.repo.display());
        assert!(!why.contains(&owners), "{why}");
        assert_eq!(head(&place), before);
    }

    // How often a request for the lock files that lands a commit starts git: the look at the worktree, the look for a
    // checkout whose add was cut and the checkout, the commit made there, the checkout taken away, and the update that puts the commit into the worktree. The update
    // reads the configuration, the branch, the changes and the head again under the locks it holds, and Git checks out
    // the commit in a repository of its own, so it is the greater part. A request runs commands of seconds and starts
    // the update once.
    #[tokio::test]
    async fn a_request_for_the_lock_files_that_lands_a_commit_starts_git_this_often() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let commands = locking(vec![entry("echo one > a.lock", &["a.lock"])]);
        let (said, starts) =
            crate::git::tests::starts::counted(&repo, updated(&repo, &place, &commands, &asking_for_the_lock(), true))
                .await;
        assert!(matches!(said, Ok(Updated::Standing { .. })), "{said:?}");
        crate::git::tests::starts::made(
            &starts,
            &[
                ("git read", 35),
                ("git change", 8),
                ("declared", 1),
                ("group stopper", 1),
            ],
        );
    }

    // The commands of two entries each write their own declared file, and one commit holds both: by the installation's
    // identity whatever the repository is configured with, with the lines that name the item and the work, and the
    // worktree takes it as its branch's head.
    #[tokio::test]
    async fn the_declared_files_of_every_command_are_committed_as_one_commit_by_the_engine_and_taken_in() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        run(&repo.project.repo, &["config", "user.name", "Someone"]);
        run(&repo.project.repo, &["config", "user.email", "someone@example.com"]);
        let before = head(&place);
        let commands = locking(vec![
            entry("echo one > a.lock", &["a.lock"]),
            entry("echo two > b.lock", &["b.lock"]),
        ]);
        let said = updated(&repo, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        let after = head(&place);
        assert_eq!(
            said,
            Updated::Standing {
                commit: after.clone(),
                said: format!("LOCK-STANDING {after}"),
            }
        );
        assert_eq!(commits_since(&place, &before), 1);
        let changed = run(&place.dir, &["show", "--name-only", "--format=", "HEAD"]);
        assert_eq!(changed.lines().collect::<Vec<_>>(), ["a.lock", "b.lock"]);
        let commits = &repo.project.commits;
        let by = run(&place.dir, &["log", "-1", "--format=%an <%ae>|%cn <%ce>"]);
        let identity = repo.project.identity.get().written();
        assert_eq!(by, format!("{identity}|{identity}"));
        let message = run(&place.dir, &["log", "-1", "--format=%B"]);
        assert!(message.starts_with(&commits.lock), "{message}");
        assert!(message.ends_with("\n\nItem: 36\nWork: W1"), "{message}");
        assert_eq!(std::fs::read_to_string(place.dir.join("a.lock")).unwrap(), "one\n");
        assert_eq!(std::fs::read_to_string(place.dir.join("b.lock")).unwrap(), "two\n");
        assert_eq!(run(&place.dir, &["status", "--porcelain"]), "");
        assert!(!a_checkout_is_left(&repo, &place));
    }

    // Asked again with the files as the commands leave them, the request makes no commit and says the same: where the
    // lock files stand, which is true on a first request and on one asked again after the host held it.
    #[tokio::test]
    async fn a_request_asked_again_makes_no_second_commit_and_says_the_same() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let before = head(&place);
        let commands = locking(vec![entry("echo one > a.lock", &["a.lock"])]);
        let first = updated(&repo, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        let again = updated(&repo, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        assert_eq!(first, again);
        assert_eq!(commits_since(&place, &before), 1);
    }

    // Where the commands change nothing, no commit is made, and the request still says where the files stand.
    #[tokio::test]
    async fn commands_that_change_nothing_make_no_commit() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let before = head(&place);
        let commands = locking(vec![entry("true", &["a.lock"])]);
        let said = updated(&repo, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        assert_eq!(
            said,
            Updated::Standing {
                commit: before.clone(),
                said: format!("LOCK-STANDING {before}"),
            }
        );
        assert_eq!(head(&place), before);
    }

    // The commands run in a checkout of the head, not in the worktree, given the variables the project's declaration and
    // the files beside the flows name, and the checkout is taken away.
    #[tokio::test]
    async fn the_commands_run_in_a_checkout_with_the_variables_they_are_given_and_it_is_taken_away() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let command =
            "pwd > where.lock; env | grep -E '^(RUSTUP_AUTO_INSTALL|GIT_ALLOW_PROTOCOL)=' | sort >> where.lock";
        let mut commands = locking(vec![entry(command, &["where.lock"])]);
        commands.given = vec![
            ("RUSTUP_AUTO_INSTALL".to_string(), "0".to_string()),
            ("GIT_ALLOW_PROTOCOL".to_string(), "none".to_string()),
        ];
        updated(&repo, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        let written = std::fs::read_to_string(place.dir.join("where.lock")).unwrap();
        let lines: Vec<&str> = written.lines().collect();
        let ran_in = Path::new(lines[0]);
        assert_eq!(ran_in.file_name(), git::checking(&place).file_name(), "{written}");
        assert_ne!(git::checking(&place), place.dir);
        assert_eq!(
            &lines[1..],
            ["GIT_ALLOW_PROTOCOL=none", "RUSTUP_AUTO_INSTALL=0"],
            "{written}"
        );
        assert!(!a_checkout_is_left(&repo, &place));
    }

    // What the worktree holds that git does not track is not in the checkout, so the commands do not see it, and the
    // result says so.
    #[tokio::test]
    async fn a_file_not_committed_is_not_seen_by_the_commands_and_is_named_in_the_result() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        std::fs::write(place.dir.join("new.txt"), "not committed\n").unwrap();
        let commands = locking(vec![entry("ls > seen.lock", &["seen.lock"])]);
        let said = updated(&repo, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        let Updated::Standing { said, .. } = said else {
            panic!("{said:?}");
        };
        assert!(said.contains("LOCK-UNTRACKED\nnew.txt"), "{said}");
        let seen = std::fs::read_to_string(place.dir.join("seen.lock")).unwrap();
        assert!(seen.contains("greeting.txt") && !seen.contains("new.txt"), "{seen}");
    }

    // A file a command writes that no entry declares is not committed, and the worktree does not get it.
    #[tokio::test]
    async fn a_file_no_entry_declares_is_not_committed() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let commands = locking(vec![entry(
            "echo l > a.lock; echo x > other.txt; echo y >> greeting.txt",
            &["a.lock"],
        )]);
        updated(&repo, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        let changed = run(&place.dir, &["show", "--name-only", "--format=", "HEAD"]);
        assert_eq!(changed, "a.lock");
        assert!(!place.dir.join("other.txt").exists());
        assert_eq!(
            std::fs::read_to_string(place.dir.join("greeting.txt")).unwrap(),
            "Hello.\n"
        );
    }

    // A command that fails ends the request: the next is not run, no commit is made, the worktree is as it was, and the
    // end of what the command said is the result.
    #[tokio::test]
    async fn a_command_that_fails_leaves_the_worktree_as_it_was_and_the_next_is_not_run() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let before = head(&place);
        let marker = repo.data.join("second-ran");
        let commands = locking(vec![
            entry("echo partial > a.lock; echo boom; exit 3", &["a.lock"]),
            entry(&format!("touch {}", marker.display()), &["b.lock"]),
        ]);
        let said = updated(&repo, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        let Updated::Said(said) = said else {
            panic!("{said:?}");
        };
        assert!(
            said.starts_with("LOCK-FAILED echo partial > a.lock; echo boom; exit 3 (exit status: 3)"),
            "{said}"
        );
        assert!(said.contains("boom"), "{said}");
        assert!(!marker.exists(), "the second command was not run");
        assert_eq!(head(&place), before);
        assert!(!place.dir.join("a.lock").exists());
        assert_eq!(run(&place.dir, &["status", "--porcelain"]), "");
        assert!(!a_checkout_is_left(&repo, &place));
    }

    // A request told to stop stops the command that runs, and leaves the worktree as it was.
    #[tokio::test]
    async fn a_request_withdrawn_stops_the_command_and_leaves_the_worktree_as_it_was() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let before = head(&place);
        // The request is withdrawn once its command runs, which the command says by a file.
        let runs = repo.data.join("runs");
        let command = format!("touch '{}'; sleep 30; echo x > a.lock", runs.display());
        let commands = locking(vec![entry(&command, &["a.lock"])]);
        let held: Held<u8, ()> = Held::new();
        let mut stop = held.hold(1, ()).expect("held");
        let began = Instant::now();
        let withdrawing = async {
            crate::git::tests::appears(&runs).await;
            assert!(held.stop(1, ()).is_none(), "what runs it is told to stop");
        };
        let branch = branch_of(&place);
        let words = lock_said();
        let update = Update {
            project: &repo.project,
            branch: &branch,
            words: &words,
            may_change: true,
            asking: Asking::Call(HaltId(1)),
            kept: &Work::default(),
        };
        let named = asking_for_the_lock();
        let asked = super::update(&commands, &update, &named, &mut stop);
        let (done, ()) = tokio::join!(asked, withdrawing);
        assert_eq!(done.unwrap(), Updated::Withdrawn);
        assert!(began.elapsed() < Duration::from_secs(20), "the command was stopped");
        assert_eq!(head(&place), before);
        assert!(!a_checkout_is_left(&repo, &place));
    }

    // A worktree off the work's branch is refused in the tool's words for it, with where the worktree is and the branch
    // it should be on, and where it is on no branch, as `no branch`.
    #[tokio::test]
    async fn a_request_from_a_worktree_off_the_works_branch_says_where_it_is_and_where_it_should_be() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let (dir, branch) = (place.dir.display().to_string(), place.reference());
        let named = asking_for_the_lock();
        let commands = locking(vec![entry("true", &["a.lock"])]);
        run(&place.dir, &["checkout", "-q", "-b", "other"]);
        assert_eq!(
            updated(&repo, &place, &commands, &named, true).await.unwrap(),
            Updated::Said(format!("LOCK-NOT-ON-BRANCH {dir} refs/heads/other {branch}"))
        );
        run(&place.dir, &["checkout", "-q", "--detach"]);
        assert_eq!(
            updated(&repo, &place, &commands, &named, true).await.unwrap(),
            Updated::Said(format!("LOCK-NOT-ON-BRANCH {dir} no branch {branch}"))
        );
    }

    // The request is refused before any command is run, and nothing changes, where the asking cell may not change the
    // branch, the project declares no command, a commit is named, the worktree is not on the work's branch, a merge is
    // under way, a tracked file has an uncommitted change, or a declared file is untracked in the worktree. Each command
    // would write a marker file, which must not be there.
    #[tokio::test]
    async fn a_request_that_cannot_be_carried_out_is_refused_before_any_command_is_run() {
        /// A request that cannot be carried out, and what stands in its way: the asking cell may change the branch,
        /// the project declares a command, a commit is named, what the worktree is made to hold, and what it is told.
        struct Case {
            what: &'static str,
            may_change: bool,
            declared: bool,
            commit: Option<&'static str>,
            setup: fn(&Place),
            expected: &'static str,
        }
        fn case(
            what: &'static str,
            may_change: bool,
            declared: bool,
            commit: Option<&'static str>,
            setup: fn(&Place),
            expected: &'static str,
        ) -> Case {
            Case {
                what,
                may_change,
                declared,
                commit,
                setup,
                expected,
            }
        }
        let nothing: fn(&Place) = |_| ();
        let cases = [
            case(
                "a cell that may not change the branch",
                false,
                true,
                None,
                nothing,
                "LOCK-NOT-ITS-TO-CHANGE",
            ),
            case("no command declared", true, false, None, nothing, "LOCK-NONE-DECLARED"),
            case("a commit named", true, true, Some("HEAD"), nothing, "LOCK-COMMIT-NAMED"),
            case(
                "a detached head",
                true,
                true,
                None,
                |place| {
                    run(&place.dir, &["checkout", "-q", "--detach"]);
                },
                "LOCK-NOT-ON-BRANCH ",
            ),
            case(
                "another branch",
                true,
                true,
                None,
                |place| {
                    run(&place.dir, &["checkout", "-q", "-b", "other"]);
                },
                "LOCK-NOT-ON-BRANCH ",
            ),
            case(
                "a merge under way",
                true,
                true,
                None,
                |place| {
                    let work = run(&place.dir, &["rev-parse", "--abbrev-ref", "HEAD"]);
                    run(&place.dir, &["checkout", "-q", "-b", "side"]);
                    commit(&place.dir, "side.txt", "side\n");
                    run(&place.dir, &["checkout", "-q", &work]);
                    commit(&place.dir, "work.txt", "work\n");
                    run(&place.dir, &["merge", "-q", "--no-commit", "--no-ff", "side"]);
                },
                "LOCK-MERGING",
            ),
            case(
                "an uncommitted change to a tracked file",
                true,
                true,
                None,
                |place| std::fs::write(place.dir.join("greeting.txt"), "Changed.\n").unwrap(),
                "LOCK-UNCOMMITTED\n M greeting.txt",
            ),
            case(
                "a declared file not tracked",
                true,
                true,
                None,
                |place| std::fs::write(place.dir.join("a.lock"), "mine\n").unwrap(),
                "LOCK-DECLARED-CHANGED\n?? a.lock",
            ),
        ];
        // Every case is tried, so that a refusal that is missing shows with the others that are.
        let mut faults: Vec<String> = Vec::new();
        for Case {
            what,
            may_change,
            declared,
            commit: commit_named,
            setup,
            expected,
        } in cases
        {
            let repo = Repo::new("true");
            let place = made(&repo).await;
            setup(&place);
            let before = head(&place);
            let marker = repo.data.join("ran");
            let entries = if declared {
                vec![entry(&format!("touch {}", marker.display()), &["a.lock"])]
            } else {
                Vec::new()
            };
            let named = Named {
                lock: true,
                commit: commit_named.map(str::to_string),
                ..Named::default()
            };
            match updated(&repo, &place, &locking(entries), &named, may_change).await {
                Ok(Updated::Said(said)) if said.starts_with(expected) => {}
                Ok(Updated::Said(said)) => faults.push(format!("{what}: refused with {said:?}")),
                other => faults.push(format!("{what}: not refused: {other:?}")),
            }
            if marker.exists() {
                faults.push(format!("{what}: a command was run"));
            }
            if head(&place) != before {
                faults.push(format!("{what}: the branch moved"));
            }
            if a_checkout_is_left(&repo, &place) {
                faults.push(format!("{what}: a checkout was left"));
            }
        }
        assert!(faults.is_empty(), "{}", test_support::short(&faults));
    }

    // Two requests for the lock files of one work at once, as two requests of one return are, follow one another: each
    // makes its checkout alone, and the second finds the lock files as the first left them and makes no commit of its own.
    // The command of the first waits until the second waits for the work's turn, which the first holds.
    #[tokio::test]
    async fn two_requests_at_once_for_the_lock_files_of_a_work_follow_one_another_and_make_one_commit() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let before = head(&place);
        let (ran, go) = (repo.data.join("ran"), repo.data.join("go"));
        let command = format!(
            "touch '{}'; while [ ! -f '{}' ]; do sleep 0.01; done; echo one > a.lock",
            ran.display(),
            go.display()
        );
        let locking = locking(vec![entry(&command, &["a.lock"])]);
        let named = asking_for_the_lock();
        let turn = locking.turns.of(WORK);
        let driver = async {
            crate::git::tests::appears(&ran).await;
            waits_for_the_turn(&turn).await;
            std::fs::write(&go, "").unwrap();
        };
        let (first, second, ()) = tokio::join!(
            updated(&repo, &place, &locking, &named, true),
            updated(&repo, &place, &locking, &named, true),
            driver
        );
        for said in [first.unwrap(), second.unwrap()] {
            assert!(matches!(said, Updated::Standing { .. }), "{said:?}");
        }
        assert_eq!(commits_since(&place, &before), 1);
        assert!(!a_checkout_is_left(&repo, &place));
    }

    // A request waits for the turn of its own work only. While a first request of work 1 runs its command, a second of
    // work 1 that waits for the turn is told to stop: it returns, and its command is not run. A request of work 2, made
    // at the same time, does not wait for work 1's: it ends. The command of the first ends only once both have, so that a
    // request that waited for the first would never end, which a bound of ten seconds makes a failure.
    #[tokio::test]
    async fn a_request_waits_for_the_turn_of_its_own_work_only_and_is_withdrawn_while_it_waits() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let before = head(&place);
        let other = WorkNumber(2);
        let other_place = repo.place(other);
        git::start(&repo.project, &other_place, "main", "main", ())
            .await
            .unwrap();
        let other_before = head(&other_place);
        let marker = repo.data.join("second-ran");
        let (ran, go) = (repo.data.join("ran"), repo.data.join("go"));
        let command = format!(
            "touch '{}'; while [ ! -f '{}' ]; do sleep 0.01; done; echo one > a.lock",
            ran.display(),
            go.display()
        );
        let first = locking(vec![entry(&command, &["a.lock"])]);
        let second = Locking {
            entries: vec![entry(
                &format!("touch '{}'; echo two > b.lock", marker.display()),
                &["b.lock"],
            )],
            ..first.clone()
        };
        let elsewhere = Locking {
            entries: vec![entry("echo three > a.lock", &["a.lock"])],
            ..first.clone()
        };
        let held: Held<u8, ()> = Held::new();
        let mut stop = held.hold(1, ()).expect("held");
        let turn = first.turns.of(WORK);
        let mut never = Stop::never();
        let running = updated_for(&repo, WORK, &place, &first, &mut never);
        // The first request holds the turn once its command runs.
        let waiting = async {
            crate::git::tests::appears(&ran).await;
            let withdrawing = async {
                waits_for_the_turn(&turn).await;
                assert!(held.stop(1, ()).is_none(), "what waits is told to stop");
            };
            let asked = updated_for(&repo, WORK, &place, &second, &mut stop);
            let (said, ()) = tokio::join!(asked, withdrawing);
            said
        };
        let apart = async {
            crate::git::tests::appears(&ran).await;
            updated_for(&repo, other, &other_place, &elsewhere, &mut Stop::never()).await
        };
        let others = async {
            let both = tokio::time::timeout(Duration::from_secs(10), async { tokio::join!(waiting, apart) }).await;
            let (second_said, apart_said) =
                both.expect("the request told to stop, or the request of another work, waited for the first");
            std::fs::write(&go, "").unwrap();
            (second_said, apart_said)
        };
        let (first_said, (second_said, apart_said)) = tokio::join!(running, others);
        assert!(matches!(first_said.unwrap(), Updated::Standing { .. }));
        assert_eq!(second_said.unwrap(), Updated::Withdrawn);
        assert!(!marker.exists(), "the command of the request told to stop was run");
        assert_eq!(commits_since(&place, &before), 1);
        assert!(matches!(apart_said.unwrap(), Updated::Standing { .. }));
        assert_eq!(commits_since(&other_place, &other_before), 1);
        assert!(!a_checkout_is_left(&repo, &place));
        assert!(!a_checkout_is_left(&repo, &other_place));
    }

    // The engine may stop after the commit is made in the checkout and before the worktree takes it: then the worktree
    // is as it was, no state it holds is one the request refuses, and the same request asked again makes the one commit.
    // Stopped after the worktree took it, the checkout taken away, the same request makes no second commit.
    #[tokio::test]
    async fn a_request_stopped_between_the_commit_and_the_fast_forward_is_carried_out_when_asked_again() {
        let repo = Repo::new("true");
        let place = made(&repo).await;
        let before = head(&place);
        let commands = locking(vec![entry("echo one > a.lock", &["a.lock"])]);
        let words = lock_said();
        let branch = branch_of(&place);
        let update = Update {
            project: &repo.project,
            branch: &branch,
            words: &words,
            may_change: true,
            asking: Asking::Call(HaltId(1)),
            kept: &Work::default(),
        };
        let files = declared_files(&commands.entries);
        let checkout = git::check_out(&repo.project, &place, git::checking(&place), &before)
            .await
            .unwrap();
        let prepared = prepare(&commands, &update, &checkout, &files, &mut Stop::never())
            .await
            .unwrap();
        assert!(matches!(prepared, Prepared::Commit(_)), "{prepared:?}");
        // The engine stops here: the checkout is left, the commit is on no branch.
        assert_eq!(head(&place), before);
        assert!(!place.dir.join("a.lock").exists());
        let said = updated(&repo, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        assert!(matches!(said, Updated::Standing { .. }), "{said:?}");
        assert_eq!(commits_since(&place, &before), 1);
        assert!(!a_checkout_is_left(&repo, &place));

        // The second scene: the worktree took the commit, and the engine stopped before it answered.
        let again = Repo::new("true");
        let place = made(&again).await;
        let before = head(&place);
        let branch = branch_of(&place);
        let update = Update {
            project: &again.project,
            branch: &branch,
            words: &words,
            may_change: true,
            asking: Asking::Call(HaltId(1)),
            kept: &Work::default(),
        };
        let checkout = git::check_out(&again.project, &place, git::checking(&place), &before)
            .await
            .unwrap();
        let Prepared::Commit(commit) = prepare(&commands, &update, &checkout, &files, &mut Stop::never())
            .await
            .unwrap()
        else {
            panic!("a commit is made");
        };
        git::take_away_check(&again.project, &checkout).await.unwrap();
        git::advance_work(&again.project, &place, &before, &commit)
            .await
            .expect("the worktree takes the commit");
        let said = updated(&again, &place, &commands, &asking_for_the_lock(), true)
            .await
            .unwrap();
        assert_eq!(
            said,
            Updated::Standing {
                commit: commit.clone(),
                said: format!("LOCK-STANDING {commit}"),
            }
        );
        assert_eq!(head(&place), commit);
        assert_eq!(commits_since(&place, &before), 1);
        assert!(!a_checkout_is_left(&again, &place));
    }
}
