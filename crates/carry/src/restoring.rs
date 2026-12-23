//! The carrier's side of taking back what a round of a line that changes only the project's tests changed outside them:
//! the look for the files, the restore kept with the work before the branch is touched, the git steps
//! ([`crate::restore`]) and what came of it. A restore nothing came of is owed, and the carrier makes it before the next
//! round or act of the work ([`Restoring::owed`]), so that the branch no program sees holds a refused change. Where no
//! one content was known for a file, the files are looked for again each time, so that a restore that could not be made
//! is made or ended once the look can say more.

use decide::RunId;
use flow::agents::PausedWords;
use work::restores::{Outcome, Restore};
use work::{RestoreFile, Work};

use crate::commit_lines::Whose;
use crate::git::{self, Place};
use crate::head;
use crate::programs::Git;
use crate::restore::{self, Judged};
use crate::settings::Project;
use crate::tests_only;
use service::Teller;

/// What the carrier restores with.
pub(crate) struct Restoring<'a> {
    pub(crate) project: &'a Project,
    pub(crate) place: &'a Place,
    /// The reference that holds main's head.
    pub(crate) main: &'a str,
    /// The paths of the project's tests.
    pub(crate) tests: &'a [String],
    pub(crate) whose: Whose,
    pub(crate) teller: &'a Teller,
}

/// A restore the engine made: each file, and the commit that holds the version the round left of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Made {
    pub(crate) agents: String,
    pub(crate) files: Vec<String>,
}

/// What came of a restore that was owed and is no longer: of the round of this number of the run, what was made, none
/// where there was nothing left to take back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CameOf {
    pub(crate) run: RunId,
    pub(crate) round: usize,
    pub(crate) made: Option<Made>,
}

/// A restore the engine could not make, which stays owed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unmade {
    /// The files, none where they could not be looked for.
    pub(crate) files: Vec<String>,
    /// The commit that holds the version the round left of them, where the restore was kept with one.
    pub(crate) agents: Option<String>,
    pub(crate) why: String,
}

impl Unmade {
    /// Why the work waits, naming the files, in the words of the flow it runs on.
    pub(crate) fn said(&self, words: &PausedWords) -> String {
        let (sentence, files) = match self.files.as_slice() {
            [] => (&words.restore_unlooked, String::new()),
            files => (&words.restore_unmade, files.join(", ")),
        };
        // A flow kept before these sentences says it as a round that failed, the files named before the cause.
        if sentence.is_empty() {
            let why = format!("{files} {}", self.why);
            return flow::agents::fill(&words.failed, &[("why", why.trim())]);
        }
        flow::agents::fill(sentence, &[("files", &files), ("why", &self.why)])
    }
}

fn unmade(files: &[RestoreFile], why: impl Into<String>) -> Unmade {
    Unmade {
        files: files.iter().map(|file| file.path.clone()).collect(),
        agents: None,
        why: why.into(),
    }
}

impl Restoring<'_> {
    /// Takes back what the round of the run, which began on `began`, changed outside the tests; none where it changed
    /// nothing there.
    pub(crate) async fn after(&self, run: RunId, round: usize, began: Option<&str>) -> Result<Option<Made>, Unmade> {
        match self.look(began).await {
            Ok(found) if found.is_empty() => Ok(None),
            Ok(found) => self.take_back(run, round, began, found).await.map(Some),
            Err(why) => {
                let began = began.map(str::to_string);
                if !self.teller.restore_kept(run, round, began, None, Vec::new()).await {
                    return Err(unmade(&[], format!("{why}; and the engine did not keep that")));
                }
                Err(unmade(&[], why))
            }
        }
    }

    /// Makes each restore the records say is owed.
    pub(crate) async fn owed(&self, kept: &Work) -> Result<(), Unmade> {
        self.settle_owed(kept).await.map(drop)
    }

    /// As [`Restoring::owed`], giving what came of each, which records read before it was made do not hold.
    pub(crate) async fn settle_owed(&self, kept: &Work) -> Result<Vec<CameOf>, Unmade> {
        let mut settled = Vec::new();
        for owed in work::restores::owed(kept) {
            let (run, round) = (owed.run, owed.round);
            let made = self.settle(owed).await?;
            settled.push(CameOf { run, round, made });
        }
        Ok(settled)
    }

    async fn settle(&self, owed: &Restore) -> Result<Option<Made>, Unmade> {
        let (run, round) = (owed.run, owed.round);
        let came = |outcome: Outcome| async move {
            match self.teller.restore_came(run, round, outcome).await {
                true => Ok(()),
                false => Err(unmade(&owed.files, "the engine did not keep what came of it")),
            }
        };
        // Where the files could not be looked for, they are looked for again. A look that fails keeps nothing more: the
        // restore stands as it is.
        if owed.files.is_empty() {
            let began = owed.began.as_deref();
            let found = self.look(began).await.map_err(|why| unmade(&[], why))?;
            if found.is_empty() {
                return came(Outcome::Nothing).await.map(|()| None);
            }
            return self.take_back(run, round, began, found).await.map(Some);
        }
        let judged = restore::judged(self.place, &owed.files).await;
        let judged = judged.map_err(|why| unmade(&owed.files, why))?;
        // What a person changed is theirs and is left; the other files are judged still. Where one is owed, the engine
        // takes back the owed ones alone: a file a person has put back is done with, and the head the restore would be
        // kept anew under no longer holds the round's version of it.
        let owing = judged.contains(&Judged::Owed);
        let wanted = if owing { Judged::Owed } else { Judged::Made };
        let mut left: Vec<RestoreFile> = (owed.files.iter())
            .zip(&judged)
            .filter(|(_, judged)| **judged == wanted)
            .map(|(file, _)| file.clone())
            .collect();
        if left.is_empty() {
            return came(Outcome::Settled).await.map(|()| None);
        }
        // Where no one content was known for a file, the files are looked for again, each with what clears it now. Of
        // those the round's are the ones the head still holds as the commit of the round's version does: what differs
        // from it a person changed since, and that is left.
        if left.iter().any(|file| file.from.is_none())
            && let Some(agents) = &owed.agents
        {
            let again = self.again(owed.began.as_deref(), agents).await;
            left = again.map_err(|why| unmade(&left, why))?;
            if left.is_empty() {
                return came(Outcome::Nothing).await.map(|()| None);
            }
        }
        if !owing {
            // Nothing is left to put back. The restore keeps the commit that holds the round's version of the files, and
            // names the ones no person changed.
            let files = left;
            if files != owed.files {
                let (began, agents) = (owed.began.clone(), owed.agents.clone());
                if !self.teller.restore_kept(run, round, began, agents, files.clone()).await {
                    return Err(unmade(&files, "the engine did not keep it"));
                }
            }
            let made = owed.agents.clone().map(|agents| Made {
                agents,
                files: files.into_iter().map(|file| file.path).collect(),
            });
            return came(Outcome::Made).await.map(|()| made);
        }
        let named: Vec<_> = (left.iter())
            .map(|file| (file.path.clone(), file.from.clone()))
            .collect();
        let agents = self.keep(&named).await.map_err(|why| unmade(&left, why))?;
        let files = self.files(&agents, named).await.map_err(|why| unmade(&left, why))?;
        // An edit committed since, a restore kept before its commit could be made, a content found since, or other files
        // than were kept: the restore is kept anew.
        let rekeep = files != owed.files || owed.agents.is_none();
        // The commit the records name for the files from here: the one kept, or the one kept anew.
        let named_as = match &owed.agents {
            Some(kept) if !rekeep => kept.clone(),
            _ => agents.clone(),
        };
        if rekeep {
            let began = owed.began.clone();
            if !(self.teller)
                .restore_kept(run, round, began, Some(agents), files.clone())
                .await
            {
                return Err(unmade(&files, "the engine did not keep it"));
            }
        }
        self.put_back(&files).await?;
        let made = Made {
            agents: named_as,
            files: files.into_iter().map(|file| file.path).collect(),
        };
        came(Outcome::Made).await.map(|()| Some(made))
    }

    /// The files changed outside the tests from where the round began to the work's head, each with what clears it.
    async fn look(&self, began: Option<&str>) -> Result<Vec<tests_only::Outside>, String> {
        // The round's agent may have rewritten the configuration, as every read of the branch allows for.
        git::configuration(self.project, self.place).await?;
        let now = head::now(self.place, self.main).await?;
        tests_only::outside(self.project, self.place, self.main, began, now.as_deref(), self.tests).await
    }

    /// The files the look names now that the head holds as `agents`, the commit of the round's version of them, does.
    async fn again(&self, began: Option<&str>, agents: &str) -> Result<Vec<RestoreFile>, String> {
        let found = self.look(began).await?;
        let named = found.into_iter().map(|file| (file.path, file.from)).collect();
        let files = self.files(agents, named).await?;
        let judged = restore::judged(self.place, &files).await?;
        Ok((files.into_iter().zip(judged))
            .filter(|(_, judged)| *judged == Judged::Owed)
            .map(|(file, _)| file)
            .collect())
    }

    async fn take_back(
        &self,
        run: RunId,
        round: usize,
        began: Option<&str>,
        found: Vec<tests_only::Outside>,
    ) -> Result<Made, Unmade> {
        let named: Vec<_> = found.into_iter().map(|file| (file.path, file.from)).collect();
        // Where the edit cannot be committed the restore is kept all the same, of what the head holds.
        let (agents, cannot) = match self.keep(&named).await {
            Ok(agents) => (agents, None),
            Err(why) => {
                let head = git::git(Git::Read, &self.place.dir, &["rev-parse", "HEAD"]).await;
                let paths: Vec<_> = named.iter().map(|(path, _)| path.clone()).collect();
                let head = head.map_err(|also| Unmade {
                    files: paths,
                    agents: None,
                    why: format!("{why}; {also}"),
                })?;
                (head, Some(why))
            }
        };
        let paths: Vec<String> = named.iter().map(|(path, _)| path.clone()).collect();
        let files = self.files(&agents, named).await.map_err(|why| Unmade {
            files: paths.clone(),
            agents: None,
            why,
        })?;
        let began = began.map(str::to_string);
        if !(self.teller)
            .restore_kept(run, round, began, Some(agents.clone()), files.clone())
            .await
        {
            return Err(unmade(&files, "the engine did not keep it"));
        }
        let kept = |unmade: Unmade| Unmade {
            agents: Some(agents.clone()),
            ..unmade
        };
        if let Some(why) = cannot {
            return Err(kept(unmade(&files, why)));
        }
        self.put_back(&files).await.map_err(kept)?;
        match self.teller.restore_came(run, round, Outcome::Made).await {
            true => Ok(Made { agents, files: paths }),
            false => Err(kept(unmade(&files, "the engine did not keep what came of it"))),
        }
    }

    async fn keep(&self, named: &[(String, Option<String>)]) -> Result<String, String> {
        let commits = &self.project.commits;
        let message = self.whose.ending(commits, &commits.kept_edit);
        restore::keep_edit(self.project, self.place, named, &message).await
    }

    /// Each path with what clears it and what `agents` holds of it.
    async fn files(&self, agents: &str, named: Vec<(String, Option<String>)>) -> Result<Vec<RestoreFile>, String> {
        let mut files = Vec::with_capacity(named.len());
        for (path, from) in named {
            let refused = restore::content(&self.place.dir, agents, &path).await?;
            files.push(RestoreFile { path, from, refused });
        }
        Ok(files)
    }

    async fn put_back(&self, files: &[RestoreFile]) -> Result<(), Unmade> {
        let commits = &self.project.commits;
        let message = self.whose.ending(commits, &commits.restore);
        let made = restore::put_back(self.project, self.place, files, &message).await;
        made.map_err(|why| unmade(files, why))
    }
}

#[cfg(test)]
mod tests {
    //! A restore tried again, against a work's branch in a repository made for each test, git's own reads of it the
    //! oracle and the loop's answers given by the test.

    use decide::Seq;
    use service::{Message, RoundReply};
    use store::{ItemNumber, WorkNumber};
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    use super::*;
    use crate::git::tests::{Repo, commit, run};

    /// A started work whose branch holds `src/a.rs` as `a`, and a commit of a round that changed it, which the records
    /// keep a restore of.
    async fn kept() -> (Repo, Place, Work) {
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
        let place = started.expect("the work starts").place;
        std::fs::create_dir_all(place.dir.join("src")).unwrap();
        commit(&place.dir, "src/a.rs", "a\n");
        let began = run(&place.dir, &["rev-parse", "HEAD"]);
        commit(&place.dir, "src/a.rs", "changed\n");
        let agents = run(&place.dir, &["rev-parse", "HEAD"]);
        let refused = restore::content(&place.dir, "HEAD", "src/a.rs").await.unwrap();
        let work = Work {
            restores: vec![Restore {
                at: Seq(3),
                run: RunId(7),
                round: 1,
                began: Some(began.clone()),
                agents: Some(agents),
                files: vec![RestoreFile {
                    path: "src/a.rs".to_string(),
                    from: Some(began),
                    refused,
                }],
            }]
            .into(),
            ..Work::default()
        };
        (repo, place, work)
    }

    /// Makes the owed restores, the loop keeping whatever it is asked to; gives what was made of it and what was kept
    /// as having come of it.
    async fn made(repo: &Repo, place: &Place, work: &Work) -> (Result<(), Unmade>, Vec<Outcome>) {
        let (to, mut told): (_, UnboundedReceiver<Message>) = unbounded_channel();
        let teller = RoundReply::new(WorkNumber(1), RunId(7), to).teller();
        let outcomes = async {
            let mut outcomes = Vec::new();
            while let Some(Message::HappenedAndKept { event, kept, .. }) = told.recv().await {
                if let engine::Event::RestoreCame { outcome, .. } = event {
                    outcomes.push(outcome);
                }
                kept.send(true).expect("the carrier waits for the answer");
            }
            outcomes
        };
        // The teller goes with the block, so that the loop's side ends once the restores are made.
        let made = async move {
            let tests = vec![":(glob)tests/**".to_string()];
            let restoring = Restoring {
                project: &repo.project,
                place,
                main: "main",
                tests: &tests,
                whose: Whose {
                    item: ItemNumber(36),
                    work: WorkNumber(1),
                },
                teller: &teller,
            };
            restoring.owed(work).await
        };
        tokio::join!(made, outcomes)
    }

    // A restore stopped after its commit is found made, with no further commit; one a person changed what it left of is
    // settled and left as they made it. Fails where the engine's own commit is taken for a person's, or a person's
    // change is taken back.
    #[tokio::test]
    async fn a_restore_stopped_after_its_commit_is_made_and_one_a_person_changed_is_settled() {
        let (repo, place, work) = kept().await;
        assert_eq!(made(&repo, &place, &work).await, (Ok(()), vec![Outcome::Made]));
        assert_eq!(std::fs::read_to_string(place.dir.join("src/a.rs")).unwrap(), "a\n");
        let after = run(&place.dir, &["rev-parse", "HEAD"]);
        assert_eq!(made(&repo, &place, &work).await, (Ok(()), vec![Outcome::Made]));
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), after);
        commit(&place.dir, "src/a.rs", "a person's\n");
        assert_eq!(made(&repo, &place, &work).await, (Ok(()), vec![Outcome::Settled]));
        assert_eq!(
            std::fs::read_to_string(place.dir.join("src/a.rs")).unwrap(),
            "a person's\n"
        );
    }

    /// Looks at what the round of this number of run 7 changed, as at its end, the loop keeping what it is asked to.
    async fn after(repo: &Repo, place: &Place, round: usize, began: &str) -> (Option<Made>, Vec<engine::Event>) {
        let (to, mut told): (_, UnboundedReceiver<Message>) = unbounded_channel();
        let teller = RoundReply::new(WorkNumber(1), RunId(7), to).teller();
        let events = async {
            let mut events = Vec::new();
            while let Some(Message::HappenedAndKept { event, kept, .. }) = told.recv().await {
                events.push(event);
                kept.send(true).expect("the carrier waits for the answer");
            }
            events
        };
        let made = async move {
            let tests = vec![":(glob)tests/**".to_string()];
            let restoring = Restoring {
                project: &repo.project,
                place,
                main: "main",
                tests: &tests,
                whose: Whose {
                    item: ItemNumber(36),
                    work: WorkNumber(1),
                },
                teller: &teller,
            };
            restoring
                .after(RunId(7), round, Some(began))
                .await
                .expect("the restore is made")
        };
        tokio::join!(made, events)
    }

    // A stop between the commit of the uncommitted edit and the keeping of the restore leaves no entry: the look made
    // again, as the round given again ends, takes back the same file, and keeps a commit of the agent's version that
    // holds the edit. The run's next round, which commits a test, has nothing to take back. Fails where the edit is
    // lost, or the engine's commits are taken for the next round's change.
    #[tokio::test]
    async fn a_restore_stopped_before_it_was_kept_is_made_by_the_next_look_with_the_edit_in_it() {
        let (repo, place, work) = kept().await;
        let began = work
            .restores
            .iter()
            .next()
            .expect("one is kept")
            .began
            .clone()
            .expect("a head");
        commit(&place.dir, "src/a.rs", "the edit, committed\n");
        let (made, events) = after(&repo, &place, 1, &began).await;
        let agents = made.expect("a file was changed").agents;
        assert_eq!(
            run(&place.dir, &["show", &format!("{agents}:src/a.rs")]),
            "the edit, committed"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, engine::Event::RestoreKept { agents: Some(kept), .. } if *kept == agents)),
            "{events:?}"
        );
        assert_eq!(std::fs::read_to_string(place.dir.join("src/a.rs")).unwrap(), "a\n");
        let next = run(&place.dir, &["rev-parse", "HEAD"]);
        std::fs::create_dir_all(place.dir.join("tests")).unwrap();
        commit(&place.dir, "tests/t.rs", "a test\n");
        assert_eq!(after(&repo, &place, 2, &next).await.0, None);
    }

    // A restore stays owed while a merge is under way, saying why and which file, and is made once it is over.
    #[tokio::test]
    async fn a_restore_stays_owed_while_it_cannot_be_made() {
        let (repo, place, work) = kept().await;
        commit(&repo.project.repo, "story.txt", "main's\n");
        run(&place.dir, &["merge", "-q", "--no-commit", "--no-ff", "main"]);
        let (result, outcomes) = made(&repo, &place, &work).await;
        let unmade = result.expect_err("a merge is under way");
        assert_eq!(unmade.files, ["src/a.rs"]);
        assert!(unmade.why.contains("merge"), "{}", unmade.why);
        assert_eq!(outcomes, []);
        run(&place.dir, &["merge", "--abort"]);
        assert_eq!(made(&repo, &place, &work).await, (Ok(()), vec![Outcome::Made]));
    }

    // A person who changes one of two files left to be put back settles that one only: the other is still put back.
    // Fails where the whole restore is taken for settled, or the person's file is taken back.
    #[tokio::test]
    async fn a_person_changing_one_file_leaves_the_other_still_owed() {
        let (repo, place, mut work) = kept().await;
        commit(&place.dir, "src/b.rs", "new\n");
        let mut restore = work.restores.iter().next().expect("one is kept").clone();
        restore.agents = Some(run(&place.dir, &["rev-parse", "HEAD"]));
        restore.files.push(RestoreFile {
            path: "src/b.rs".to_string(),
            from: restore.began.clone(),
            refused: restore::content(&place.dir, "HEAD", "src/b.rs").await.unwrap(),
        });
        work.restores = vec![restore].into();
        commit(&place.dir, "src/a.rs", "a person's\n");
        assert_eq!(made(&repo, &place, &work).await, (Ok(()), vec![Outcome::Made]));
        assert_eq!(
            std::fs::read_to_string(place.dir.join("src/a.rs")).unwrap(),
            "a person's\n"
        );
        assert!(!place.dir.join("src/b.rs").exists());
    }

    // A restore kept with no content known for its files is looked for again as the work is let on: a file the round
    // changed is put back to the content known now, one a person changed since is left, and where the round is found to
    // have changed nothing the restore ends so. Fails where such a restore stays owed for ever.
    #[tokio::test]
    async fn a_file_kept_with_no_known_content_is_looked_for_again() {
        let (repo, place, mut work) = kept().await;
        let mut restore = work.restores.iter().next().expect("one is kept").clone();
        restore.files[0].from = None;
        // A file the round left as it was, taken for changed when the restore was kept.
        let unchanged = RestoreFile {
            path: "greeting.txt".to_string(),
            from: None,
            refused: restore::content(&place.dir, "HEAD", "greeting.txt").await.unwrap(),
        };
        assert!(unchanged.refused.is_some());
        restore.files.push(unchanged.clone());
        work.restores = vec![restore.clone()].into();
        commit(&place.dir, "notes.md", "a person's\n");
        assert_eq!(made(&repo, &place, &work).await, (Ok(()), vec![Outcome::Made]));
        let kept = restore.began.clone().expect("a head");
        assert_eq!(
            run(&place.dir, &["diff", "--name-only", &kept, "HEAD"]),
            "notes.md",
            "the round's change alone is put back"
        );
        commit(&place.dir, "src/a.rs", "a person's\n");
        let after = run(&place.dir, &["rev-parse", "HEAD"]);
        restore.files.pop();
        work.restores = vec![restore.clone()].into();
        assert_eq!(made(&repo, &place, &work).await, (Ok(()), vec![Outcome::Settled]));
        restore.files = vec![unchanged];
        work.restores = vec![restore].into();
        assert_eq!(made(&repo, &place, &work).await, (Ok(()), vec![Outcome::Nothing]));
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), after);
    }
}
