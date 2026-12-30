//! The submission reviewed for completion, the Git check, and the last reading before the work ends.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use decide::{BlockId, Seq, Writer};
use serde::{Deserialize, Serialize};
use work::{Back, Handed, Question, Way};

use super::*;

#[derive(Serialize, Deserialize)]
struct Submission {
    main: String,
    #[serde(flatten)]
    basis: Basis,
}

#[derive(Serialize, Deserialize)]
struct Proof {
    head: String,
    main: String,
    #[serde(flatten)]
    basis: Basis,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Basis {
    Numbered {
        version_numbers: BTreeMap<BlockId, Option<u64>>,
    },
    Recorded {
        versions: BTreeMap<BlockId, Option<Seq>>,
    },
}

impl Basis {
    fn numbered(work: &Work, blocks: impl IntoIterator<Item = BlockId>) -> Self {
        Self::Numbered {
            version_numbers: blocks
                .into_iter()
                .map(|block| {
                    let number = current_number(work, &block);
                    (block, number)
                })
                .collect(),
        }
    }

    fn current(&self, work: &Work) -> bool {
        match self {
            Self::Numbered { version_numbers } => version_numbers
                .iter()
                .all(|(block, number)| current_number(work, block) == *number),
            Self::Recorded { versions } => versions
                .iter()
                .all(|(block, position)| current_meaning(work, block) == *position),
        }
    }

    /// The run has matched the old positions. Save the same meanings as datum version numbers.
    fn into_numbered(self, work: &Work) -> Self {
        match self {
            Self::Recorded { versions } => Self::numbered(work, versions.into_keys()),
            numbered => numbered,
        }
    }
}

fn block(round: &Round, watch: usize) -> Result<&BlockId, String> {
    match watched(round, watch)? {
        [block] => Ok(block),
        _ => Err(format!("the completion act needs one block at watch {}", watch + 1)),
    }
}

fn watched(round: &Round, watch: usize) -> Result<&[BlockId], String> {
    round
        .cell
        .watches
        .get(watch)
        .map(|watch| watch.blocks.as_slice())
        .ok_or_else(|| format!("the completion act needs watch {}", watch + 1))
}

fn latest(work: &Work, block: &BlockId) -> Option<Seq> {
    decide::latest_version(&work.records, block, None)
}

fn meaning(work: &Work, block: &BlockId, version: Seq) -> Option<Seq> {
    decide::version_view(&work.records, block, version)?.meaning
}

fn current_meaning(work: &Work, block: &BlockId) -> Option<Seq> {
    meaning(work, block, latest(work, block)?)
}

fn current_number(work: &Work, block: &BlockId) -> Option<u64> {
    decide::version_number(&work.records, block, current_meaning(work, block)?)
}

fn basis(round: &Round) -> Basis {
    Basis::numbered(
        &round.kept,
        round.cell.watches.iter().flat_map(|watch| watch.blocks.iter().cloned()),
    )
}

fn read<T: serde::de::DeserializeOwned>(work: &Work, block: &BlockId) -> Result<Option<T>, String> {
    let Some(version) = latest(work, block) else {
        return Ok(None);
    };
    read_at(work, block, version).map(Some)
}

fn read_at<T: serde::de::DeserializeOwned>(work: &Work, block: &BlockId, version: Seq) -> Result<T, String> {
    let content =
        (work.content(block, version)?).ok_or_else(|| format!("the completion block {block} has no saved content"))?;
    serde_json::from_str(&content).map_err(|why| format!("cannot read {block}: {why}"))
}

fn handed(block: &BlockId, content: String, value: Option<&str>) -> Handed {
    Handed {
        block: block.clone(),
        content,
        value: value.map(str::to_string),
        matters: true,
    }
}

fn done(writes: Vec<Handed>) -> Done {
    Done::HandsIn(Box::new(Came::hands_in(writes)))
}

fn evidence_round(work: &Work, run: RunId, evidence: &BlockId) -> Option<Seq> {
    (1..=work.records.rounds_of(run).1).rev().find_map(|number| {
        let writes = match work.back.get(&(run, number))?.as_ref() {
            Back::Returned { handed, .. } | Back::HandedIn(handed) => handed,
            _ => return None,
        };
        writes
            .iter()
            .any(|write| &write.block == evidence)
            .then(|| work::sessions::began_at(work, run, number))
            .flatten()
    })
}

fn submission(
    round: &Round,
    project: &Project,
    (result, plan, evidence): (&BlockId, &[BlockId], &BlockId),
) -> Option<Submission> {
    let work = &round.kept;
    let evidence_at = latest(work, evidence)?;
    if latest(work, result)? != evidence_at {
        return None;
    }
    let Writer::Run(run) = decide::version_view(&work.records, evidence, evidence_at)?.by else {
        return None;
    };
    let before = evidence_round(work, run, evidence)?;
    for block in plan {
        let version = decide::latest_version(&work.records, block, Some(before))?;
        if meaning(work, block, version)? != current_meaning(work, block)? {
            return None;
        }
    }
    let (main, declared) = crate::follows::main_block(&round.flow)?;
    let version = decide::latest_version(&work.records, main, Some(before))?;
    if Some(version) != latest(work, main) {
        return None;
    }
    // default: where what main says cannot be read nothing was submitted, and the act that reads the block refuses its
    // round.
    let said = work.content(main, version).ok().flatten()?;
    let main = crate::follows::head_in(&said, declared.writes.get(driver::TEXT)?, &project.main)?;
    Some(Submission {
        main,
        basis: basis(round),
    })
}

pub(super) fn prepare(
    round: &Round,
    project: &Project,
    outputs: &[(BlockId, Option<Vec<String>>)],
    words: &flow::agents::Completion,
) -> Result<Done, Failed> {
    let [(prepared, None), (finding, None)] = outputs else {
        return Err("the preparation writes a submission and a finding".into());
    };
    let write = match submission(round, project, (block(round, 0)?, watched(round, 1)?, block(round, 2)?)) {
        Some(value) => handed(
            prepared,
            serde_json::to_string(&value).map_err(|why| why.to_string())?,
            None,
        ),
        None => handed(finding, words.submission_stale.clone(), None),
    };
    Ok(done(vec![write]))
}

async fn head(place: &git::Place, repo: &Path) -> Result<String, String> {
    git::git(Git::Read, repo, &["rev-parse", &place.reference()]).await
}

async fn workspace(
    project: &Project,
    place: &git::Place,
    words: &flow::agents::Completion,
) -> Result<Option<String>, String> {
    let dir = git::worktree(place)?;
    let branch = git::said(Git::Read, &dir, &["symbolic-ref", "--quiet", "HEAD"]).await?;
    if !branch.ok || branch.out.trim() != place.reference() {
        return Ok(Some(words.other_branch.clone()));
    }
    let dir = dir.canonicalize().map_err(|why| format!("{}: {why}", dir.display()))?;
    let mut checkouts = vec![PathBuf::new()];
    while let Some(relative) = checkouts.pop() {
        let checkout = dir.join(&relative);
        if !relative.as_os_str().is_empty() {
            match checkout.symlink_metadata() {
                Ok(meta) if meta.is_dir() => {}
                Ok(_) => {
                    return Ok(Some(fill(
                        &words.workspace_changed,
                        &[("files", &format!("{relative:?}"))],
                    )));
                }
                Err(why) if why.kind() == std::io::ErrorKind::NotFound => continue,
                Err(why) => return Err(format!("{}: {why}", checkout.display())),
            }
            let resolved = checkout
                .canonicalize()
                .map_err(|why| format!("{}: {why}", checkout.display()))?;
            if resolved != checkout {
                return Err(format!("{} is reached through a symbolic link", checkout.display()));
            }
            if let Some(files) = uninitialized_files(&checkout, &relative)? {
                if !files.is_empty() {
                    return Ok(Some(fill(&words.workspace_changed, &[("files", &files.join("\n"))])));
                }
                continue;
            }
            git::checkout_configuration(project, &checkout).await?;
        }
        let git_dir = checkout_git_dir(&checkout).await?;
        let files = pending_files(&checkout, &relative).await?;
        if !files.is_empty() {
            return Ok(Some(fill(&words.workspace_changed, &[("files", &files.join("\n"))])));
        }
        for name in [
            "BISECT_START",
            "MERGE_HEAD",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "rebase-apply",
            "rebase-merge",
            "sequencer",
        ] {
            let path = git_dir.join(name);
            match path.symlink_metadata() {
                Ok(_) => {
                    let marker = relative.join(name);
                    return Ok(Some(fill(
                        &words.pending_operation,
                        &[("marker", &marker.to_string_lossy())],
                    )));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(format!("{}: {error}", path.display())),
            }
        }
        let (hidden, submodules) = read_index(&checkout, &relative).await?;
        if !hidden.is_empty() {
            return Ok(Some(fill(&words.hidden_tracked, &[("files", &hidden.join("\n"))])));
        }
        checkouts.extend(submodules);
    }
    let aside = git::pending_aside(&place.dir)?;
    Ok((!aside.is_empty()).then(|| fill(&words.aside, &[("files", &aside.join("\n"))])))
}

/// A gitlink's directory may contain files before it has a checkout of its own. Git status omits those files.
fn uninitialized_files(dir: &Path, relative: &Path) -> Result<Option<Vec<String>>, String> {
    let marker = dir.join(".git");
    match marker.symlink_metadata() {
        Ok(_) => return Ok(None),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
        Err(why) => return Err(format!("{}: {why}", marker.display())),
    }
    let mut files = dir
        .read_dir()
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| format!("{:?}", relative.join(entry.file_name()))))
                .collect::<std::io::Result<Vec<_>>>()
        })
        .map_err(|why| format!("{}: {why}", dir.display()))?;
    files.sort();
    Ok(Some(files))
}

/// Get the metadata directory for operation markers only after Git confirms that it checks this checkout.
async fn checkout_git_dir(dir: &Path) -> Result<PathBuf, String> {
    let paths = git::bytes(
        dir,
        &[
            "rev-parse",
            "--path-format=relative",
            "--show-toplevel",
            "--absolute-git-dir",
        ],
    )
    .await?;
    // A root in this directory is `./`. Read the remaining absolute metadata path as bytes so a newline in it
    // cannot be mistaken for a separator or trimmed off its name.
    paths
        .strip_prefix(b"./\n")
        .and_then(|rest| rest.strip_suffix(b"\n"))
        .map(|path| Path::new(OsStr::from_bytes(path)))
        .filter(|path| path.is_absolute())
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            format!(
                "{}: Git did not confirm this directory as the worktree root",
                dir.display()
            )
        })
}

async fn pending_files(dir: &Path, relative: &Path) -> Result<Vec<String>, String> {
    // Status in the parent checks each submodule's commit. Its files are checked in its own checkout.
    let entries = git::bytes(
        dir,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=normal",
            "--ignored",
            "--ignore-submodules=dirty",
        ],
    )
    .await?;
    entries
        .split_inclusive(|byte| *byte == 0)
        .map(|entry| {
            let [index, tree, b' ', path @ .., 0] = entry else {
                return Err("git status gave a path without its status".to_string());
            };
            let path = relative.join(OsStr::from_bytes(path));
            Ok(format!("{}{} {path:?}", char::from(*index), char::from(*tree)))
        })
        .collect()
}

/// One listing gives both the flags that can conceal changes and the gitlinks in the index.
async fn read_index(dir: &Path, relative: &Path) -> Result<(Vec<String>, Vec<PathBuf>), String> {
    let entries = git::bytes(dir, &["ls-files", "-v", "--stage", "-z"]).await?;
    let mut hidden = Vec::new();
    let mut submodules = Vec::new();
    for entry in entries.split_inclusive(|byte| *byte == 0) {
        let [flag, b' ', rest @ .., 0] = entry else {
            return Err("git ls-files gave a tracked path without its flag".to_string());
        };
        let mut parts = rest.splitn(2, |byte| *byte == b'\t');
        let (Some(fields), Some(name)) = (parts.next(), parts.next()) else {
            return Err("git ls-files gave an entry without its path".to_string());
        };
        let name = OsStr::from_bytes(name);
        if *flag == b'S' {
            // An absent sparse path holds no worktree files to lose.
            let path = dir.join(name);
            match path.symlink_metadata() {
                Ok(_) => {}
                Err(why) if why.kind() == std::io::ErrorKind::NotFound => continue,
                Err(why) => return Err(format!("{}: {why}", path.display())),
            }
        }
        if flag.is_ascii_lowercase() || *flag == b'S' {
            hidden.push(format!("{:?}", relative.join(name)));
        }
        if fields.starts_with(b"160000 ") {
            submodules.push(relative.join(name));
        }
    }
    Ok((hidden, submodules))
}

async fn branch_problem(project: &Project, main: &str, head: &str, words: &Words) -> Result<Option<String>, String> {
    let base = crate::head::held(&project.repo, main, head, &project.identity.get()).await?;
    let tree = match merged_tree(project, main, head, &words.check).await? {
        Ok(tree) => tree,
        Err(why) => return Ok(Some(why)),
    };
    let unchanged = same_tree(&project.repo, head, &base).await? && same_tree(&project.repo, &tree, main).await?;
    let completion = words.completion.as_ref().ok_or("the completion words are missing")?;
    Ok((!unchanged).then(|| fill(&completion.branch_changed, &[("main", main)])))
}

fn hold_question(round: &Round, ask: &AskCompletionHold) -> Result<Option<Question>, String> {
    let hold = round
        .flow
        .blocks
        .iter()
        .find(|(_, declared)| declared.writers.outside.as_deref() == Some(flow::COMPLETION_HOLD))
        .and_then(|(block, _)| latest(&round.kept, block))
        .ok_or("the work has no recorded completion hold")?;
    let hold = hold.0.to_string();
    let permitted = decide::questions::question(&round.kept.records, &ask.name, None).is_some_and(|question| {
        question.latest.engine
            && question.answer.is_some_and(|a| a.option == ask.completes)
            && matches!(round.kept.question(question.latest), Some(Question::Asked { about: Some(about), .. }) if about == &hold)
    });
    Ok((!permitted).then(|| Question::Asked {
        name: ask.name.clone(),
        waits: true,
        recommends: Some(ask.completes),
        ask: ask.ask.clone(),
        options: ask
            .options
            .iter()
            .map(|option| Way {
                does: option.does.clone(),
                follows: option.follows.clone(),
            })
            .collect(),
        about: Some(hold),
        reasons: Default::default(),
    }))
}

impl<H: Host> Inner<H> {
    pub(super) async fn check_completion(
        &self,
        round: &Round,
        place: &git::Place,
        outputs: &[(BlockId, Option<Vec<String>>)],
        words: &flow::agents::Completion,
        teller: &Teller,
        stop: &Stop,
    ) -> Result<Done, Failed> {
        let [(checked, Some(_)), (proof, None), (finding, None)] = outputs else {
            return Err("the no-change check writes a verdict, proof and finding".into());
        };
        if round.item.holds_before_merge {
            let protecting = self.protecting.get();
            let ask = protecting
                .completion_hold
                .as_ref()
                .ok_or("the completion hold words are missing")?;
            if let Some(question) = hold_question(round, ask)? {
                return Ok(Done::HandsIn(Box::new(Came {
                    engine: vec![question],
                    ..Came::default()
                })));
            }
        }
        let fail = |why: String| {
            done(vec![
                handed(checked, why.clone(), Some("no")),
                handed(finding, why, None),
            ])
        };
        let submission_block = block(round, 0)?;
        let Some(submission) = read::<Submission>(&round.kept, submission_block)?
            .filter(|submission| submission.basis.current(&round.kept))
        else {
            return Ok(fail(words.submission_stale.clone()));
        };
        if !decide::view::reviews_cover(&round.flow.flow, &round.kept.records, &round.cell.id, submission_block) {
            return Ok(fail(words.reviews_stale.clone()));
        }
        if self.merge_in_doubt(round, place, stop).await? {
            return Err(Failed::refused(words.pending_merge.clone()));
        }
        let _held = working_in(&self.repository, stop).await;
        let project = &self.project;
        git::configuration(project, place).await?;
        if let Some(why) = workspace(project, place, words).await? {
            return Ok(fail(why));
        }
        let head = head(place, &project.repo).await?;
        let main = &submission.main;
        if self.tell_changed_head(round, place, main, teller).await? {
            return Err(Failed::passing(words.reviews_stale.clone()));
        }
        if let Some(why) = branch_problem(project, main, &head, &self.words).await? {
            return Ok(fail(why));
        }
        let kept = Proof {
            head,
            main: submission.main,
            basis: basis(round),
        };
        let content = serde_json::to_string(&kept).map_err(|why| why.to_string())?;
        Ok(done(vec![
            handed(checked, String::new(), Some("yes")),
            handed(proof, content, None),
        ]))
    }

    /// Whether a merge request of the work may be on main. Where one is in doubt, main is read and each request it
    /// has moved past is answered as not landed ([`answered_from_main`]); a landed one is left to the merge, which
    /// settles it.
    async fn merge_in_doubt(&self, round: &Round, place: &git::Place, stop: &Stop) -> Result<bool, Failed> {
        if !round.kept.merge_may_have_landed() {
            return Ok(false);
        }
        let _held = working_in(&self.repository, stop).await;
        let project = &self.project;
        git::configuration(project, place).await?;
        let main = self.host.main().await?;
        git::configuration(project, place).await?;
        Ok(answered_from_main(&project.repo, &main, &round.kept, stop).await?.doubt)
    }

    pub(super) async fn complete_unchanged(
        &self,
        round: &Round,
        place: &git::Place,
        outputs: &[(BlockId, Option<Vec<String>>)],
        words: &flow::agents::Completion,
        teller: &Teller,
        stop: &Stop,
    ) -> Result<Done, Failed> {
        let [(completed, None), (saved, None)] = outputs else {
            return Err("completion writes its conclusion and final proof".into());
        };
        let Some(mut proof) =
            read::<Proof>(&round.kept, block(round, 0)?)?.filter(|proof| proof.basis.current(&round.kept))
        else {
            return Err(Failed::passing(words.proof_changed.clone()));
        };
        if self.merge_in_doubt(round, place, stop).await? {
            return Err(Failed::refused(words.pending_merge.clone()));
        }
        let _held = working_in(&self.repository, stop).await;
        let project = &self.project;
        git::configuration(project, place).await?;
        let main = self.host.main().await?;
        if main != proof.main {
            if let Some((block, text)) = main_at(&round.flow, &project.main)(&main) {
                teller.outside_wrote(block, text);
            }
            return Err(Failed::passing(words.proof_changed.clone()));
        }
        git::configuration(project, place).await?;
        if let Some(why) = workspace(project, place, words).await? {
            return Err(Failed::refused(why));
        }
        let head = head(place, &project.repo).await?;
        if head != proof.head {
            if self.tell_changed_head(round, place, &main, teller).await? {
                return Err(Failed::passing(words.proof_changed.clone()));
            }
            // The reviews still cover the normalized head. Repeat the branch check on the new raw tip.
            if let Some(why) = branch_problem(project, &main, &head, &self.words).await? {
                return Err(Failed::refused(why));
            }
            proof.head = head;
        }
        let conclusion = fill(&words.finished, &[("head", &proof.head), ("main", &main)]);
        proof.basis = proof.basis.into_numbered(&round.kept);
        let snapshot = serde_json::to_string(&proof).map_err(|why| why.to_string())?;
        Ok(done(vec![
            handed(completed, conclusion, None),
            handed(saved, snapshot, None),
        ]))
    }

    /// Reads the branch for a head the records do not hold, main being `main`, and tells what it finds with the lists
    /// of the head's changed files: whether the head is another.
    pub(super) async fn tell_changed_head(
        &self,
        round: &Round,
        place: &git::Place,
        main: &str,
        teller: &Teller,
    ) -> Result<bool, String> {
        let protecting = self.protecting.get();
        let reading = branch::Reading {
            tree: protecting.tree.clone(),
            main: main.to_string(),
            paths: protecting.listed(),
            identity: self.project.identity.clone(),
        };
        let mut looking = Looking::of(&round.flow, &round.kept, reading, Some(round.run));
        looking.tell_head(place, teller).await
    }

    pub(super) async fn check_completion_release(&self, release: &Release, place: &git::Place) -> Result<(), String> {
        let words = self
            .words
            .completion
            .as_ref()
            .ok_or("the completion words are missing")?;
        let (block, at) = release
            .completion_proof
            .as_ref()
            .ok_or("the work has no saved completion proof")?;
        let proof: Proof = read_at(&release.kept, block, *at)?;
        if head(place, &self.project.repo).await? != proof.head {
            return Err(words.proof_changed.clone());
        }
        // A stopped release may already have removed the worktree. The files beside it still need checking.
        if place.dir.try_exists().map_err(|why| why.to_string())? {
            if let Some(why) = workspace(&self.project, place, words).await? {
                return Err(why);
            }
        } else {
            let files = git::pending_aside(&place.dir)?;
            if !files.is_empty() {
                return Err(fill(&words.aside, &[("files", &files.join("\n"))]));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(in crate::acts) mod tests {
    use super::*;
    use crate::git::tests::{Repo, TAG, commit, run};
    use crate::host::fake::{Asked, Fake};
    use decide::{Outsider, Written};
    use service::RoundReply;

    pub(in crate::acts) fn engineer() -> Arc<Compiled> {
        let source = flow::read(&super::super::flows().join("engineer")).unwrap();
        let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        Arc::new(
            flow::compile(
                &source,
                &flow::Has {
                    sources: names(&[
                        "answer",
                        "asked",
                        "completion_hold",
                        "reach_declaration",
                        "conversation",
                        "dependencies",
                        "expected_files",
                        "protected_reasons",
                        "fork_runs",
                        "handed_in",
                        "head",
                        "ahead",
                        "precheck",
                        "lot",
                        "merge_mode",
                        "batch_return",
                        "merge_first",
                        "main",
                        "running",
                        "start",
                        "test_runs",
                        "test_times",
                        "tree",
                    ]),
                    acts: names(&[
                        "start",
                        "mergeable",
                        "enter",
                        "reach",
                        "prepare_completion",
                        "check_completion",
                        "complete_unchanged",
                        "check",
                        "ahead",
                        "precheck",
                        "landable",
                        "merge",
                    ]),
                    tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
                    ..Default::default()
                },
            )
            .unwrap(),
        )
    }

    fn ending(proof: &Proof) -> Round {
        let flow = engineer();
        let cell = flow
            .cells
            .iter()
            .find(|cell| cell.act.as_deref() == Some("complete_unchanged"))
            .unwrap()
            .clone();
        let mut kept = Work::default();
        let block = cell.watches[0].blocks[0].clone();
        kept.records.push_written(Written {
            block: block.clone(),
            by: Outsider::Outside,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(1),
        });
        kept.contents
            .insert((block, Seq(1)), serde_json::to_string(proof).unwrap().into());
        Round {
            work: WorkNumber(7),
            cell,
            flow,
            run: RunId(1),
            number: 1,
            kept: Arc::new(kept),
            given: work::Given::Task,
            item: store::Item::new(
                store::ItemNumber(7),
                work::Time(0),
                store::First {
                    title: "Review the weather".to_string(),
                    project: None,
                    level: None,
                    depends_on: Vec::new(),
                    tags: Vec::new(),
                    continues: None,
                },
                Vec::new(),
            ),
            lines: Default::default(),
            known_tests: Default::default(),
            ahead: Default::default(),
            account: None,
            named_items: Default::default(),
            project_notice: None,
        }
    }

    #[tokio::test]
    async fn a_clean_checkout_with_an_unreported_aside_file_cannot_complete() {
        let repo = Repo::new("true");
        let place = repo.place(WorkNumber(7));
        git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
        std::fs::write(place.dir.join("weather.txt"), "The work's notes.\n").unwrap();
        let main = commit(&repo.project.repo, "weather.txt", "Main's weather.\n");
        git::set_aside(&place.dir, &main).await.unwrap();
        assert!(run(&place.dir, &["status", "--porcelain"]).is_empty());

        // The check on restart has a place and a repository, with no catch-up report.
        let words = flow::agents::acts(&super::super::flows()).unwrap().completion.unwrap();
        let finding = workspace(&repo.project, &place, &words)
            .await
            .unwrap()
            .expect("the aside file blocks completion");
        assert!(finding.contains("weather.txt"), "{finding}");
        let [file]: [String; 1] = git::set_aside_for(&place.dir, &main).unwrap().try_into().unwrap();
        assert_eq!(std::fs::read_to_string(file).unwrap(), "The work's notes.\n");
    }

    #[tokio::test]
    async fn files_in_an_uninitialized_submodule_block_completion_and_release() {
        let (repo, _, _) = Repo::with_a_submodule("true");
        let place = repo.place(WorkNumber(7));
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        git::start(&repo.project, &place, &main, &main, ()).await.unwrap();
        let lib = place.dir.join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        assert!(lib.read_dir().unwrap().next().is_none());

        let round = ending(&Proof {
            head: main.clone(),
            main: main.clone(),
            basis: Basis::Numbered {
                version_numbers: BTreeMap::new(),
            },
        });
        let acts = Acts::new(
            Arc::new(Fake::new(&main)),
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            super::super::words(),
        );
        let (send, _messages) = tokio::sync::mpsc::unbounded_channel();
        let teller = RoundReply::new(round.work, round.run, send).teller();
        assert!(matches!(
            acts.inner.act(&round, &teller, &mut Stop::never()).await,
            Ok(Done::HandsIn(_))
        ));

        let draft = lib.join("notes.local");
        let notes = "Pending notes in an uninitialized submodule.\n";
        std::fs::write(&draft, notes).unwrap();
        assert!(!lib.join(".git").exists());
        assert_eq!(
            run(
                &place.dir,
                &[
                    "status",
                    "--porcelain=v1",
                    "--ignored",
                    "--untracked-files=normal",
                    "--ignore-submodules=dirty",
                ]
            ),
            ""
        );
        let completion = acts.inner.act(&round, &teller, &mut Stop::never()).await;
        let release = Release {
            flow: round.flow.clone(),
            completion_proof: Some((round.cell.watches[0].blocks[0].clone(), Seq(1))),
            item: round.item.clone(),
            work: round.work,
            end: End::Completed,
            kept: round.kept.clone(),
        };
        let released = acts.inner.release(&release).await;
        assert!(
            draft.is_file(),
            "completion returned success: {}. Release returned {released:?}",
            completion.is_ok()
        );
        let Err(failed) = completion else {
            panic!("pending work must prevent completion");
        };
        assert!(failed.why.contains("lib/notes.local"), "{failed:?}");
        let why = released.expect_err("pending work must prevent release");
        assert!(why.contains("lib/notes.local"), "{why}");
        assert_eq!(std::fs::read_to_string(draft).unwrap(), notes);
    }

    #[tokio::test]
    async fn an_empty_branch_leaves_main_alone_and_a_net_change_or_conflict_blocks_completion() {
        let repo = Repo::new("true");
        let place = repo.place(WorkNumber(7));
        let start = run(&repo.project.repo, &["rev-parse", "main"]);
        git::start(&repo.project, &place, &start, &start, ()).await.unwrap();
        let main = commit(&repo.project.repo, "greeting.txt", "Hello, from main.\n");
        let words = super::super::words();
        assert_eq!(branch_problem(&repo.project, &main, &start, &words).await, Ok(None));

        let changed = commit(&place.dir, "weather.txt", "Check the weather.\n");
        let finding = branch_problem(&repo.project, &main, &changed, &words)
            .await
            .unwrap()
            .unwrap();
        assert!(finding.contains("still has changes"), "{finding}");
        let conflicted = commit(&place.dir, "greeting.txt", "Hello, from the work.\n");
        let finding = branch_problem(&repo.project, &main, &conflicted, &words)
            .await
            .unwrap()
            .unwrap();
        assert!(finding.contains("greeting.txt"), "{finding}");
    }

    #[tokio::test]
    async fn a_staged_change_and_an_unfinished_git_operation_block_completion() {
        let repo = Repo::new("true");
        let place = repo.place(WorkNumber(7));
        git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
        let words = super::super::words().completion.unwrap();
        std::fs::write(place.dir.join("weather.txt"), "The work's notes.\n").unwrap();
        run(&place.dir, &["add", "weather.txt"]);
        let finding = workspace(&repo.project, &place, &words).await.unwrap().unwrap();
        assert!(finding.contains("weather.txt"), "{finding}");

        std::fs::remove_file(place.dir.join("weather.txt")).unwrap();
        run(&place.dir, &["restore", "--staged", "weather.txt"]);
        let git_dir = run(&place.dir, &["rev-parse", "--absolute-git-dir"]);
        let operation = Path::new(&git_dir).join("CHERRY_PICK_HEAD");
        std::fs::write(operation, run(&place.dir, &["rev-parse", "HEAD"])).unwrap();
        let finding = workspace(&repo.project, &place, &words).await.unwrap().unwrap();
        assert!(finding.contains("CHERRY_PICK_HEAD"), "{finding}");
    }

    #[tokio::test]
    async fn a_bisect_and_a_tracked_edit_hidden_from_status_block_completion() {
        let repo = Repo::new("true");
        let place = repo.place(WorkNumber(7));
        git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
        let words = super::super::words().completion.unwrap();
        run(&place.dir, &["bisect", "start"]);
        assert!(run(&place.dir, &["status", "--porcelain"]).is_empty());
        let finding = workspace(&repo.project, &place, &words).await.unwrap().unwrap();
        assert!(finding.contains("BISECT_START"), "{finding}");
        run(&place.dir, &["bisect", "reset"]);

        run(&place.dir, &["update-index", "--assume-unchanged", "greeting.txt"]);
        let greeting = place.dir.join("greeting.txt");
        std::fs::write(&greeting, "A change Git does not report.\n").unwrap();
        assert!(run(&place.dir, &["status", "--porcelain"]).is_empty());
        let finding = workspace(&repo.project, &place, &words).await.unwrap().unwrap();
        assert!(
            finding.contains("assume-unchanged") && finding.contains("greeting.txt"),
            "{finding}"
        );
        assert_eq!(
            std::fs::read_to_string(greeting).unwrap(),
            "A change Git does not report.\n"
        );
    }

    #[tokio::test]
    async fn the_ending_checks_a_new_raw_tip_without_repeat_reviews_or_another_main_read() {
        let repo = Repo::new("true");
        let place = repo.place(WorkNumber(7));
        let head = run(&repo.project.repo, &["rev-parse", "main"]);
        let main = commit(&repo.project.repo, "weather.txt", "Main's weather.\n");
        git::start(&repo.project, &place, &head, &main, ()).await.unwrap();
        let round = ending(&Proof {
            head: head.clone(),
            main: main.clone(),
            basis: Basis::Numbered {
                version_numbers: BTreeMap::new(),
            },
        });
        let host = Arc::new(Fake::new(&main));
        let acts = Acts::new(
            host.clone(),
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            super::super::words(),
        );
        let (send, mut messages) = tokio::sync::mpsc::unbounded_channel();
        let teller = RoundReply::new(round.work, round.run, send).teller();
        let Done::HandsIn(complete) = acts.inner.act(&round, &teller, &mut Stop::never()).await.unwrap() else {
            panic!("the unchanged branch completes");
        };
        assert_eq!(host.asked(), [Asked::Main]);
        assert!(complete.writes[0].content.contains(&head));
        assert!(complete.writes[0].content.contains(&main));

        run(&place.dir, &["merge", "--ff-only", "main"]);
        assert_eq!(crate::head::tip(&place).await.unwrap(), main);
        let Done::HandsIn(refreshed) = acts.inner.act(&round, &teller, &mut Stop::never()).await.unwrap() else {
            panic!("the work still completes after another branch check");
        };
        let proof: Proof = serde_json::from_str(&refreshed.writes[1].content).unwrap();
        assert_eq!((proof.head, proof.main), (main.clone(), main));
        assert!(
            messages.try_recv().is_err(),
            "moving to main added no new normalized head"
        );
        assert_eq!(host.asked(), [Asked::Main, Asked::Main]);
    }

    // A merge request with no answer stops no-change completion only while its commit may still land: once main has
    // moved past it, completion answers it from main and goes on. Git's ancestry is the oracle. Fails where completion
    // refuses a request main moved past, or goes on over one that may still land.
    #[tokio::test]
    async fn completion_goes_on_over_a_request_main_moved_past_and_not_over_one_that_may_still_land() {
        for moved_past in [true, false] {
            let repo = Repo::new("true");
            let place = repo.place(WorkNumber(7));
            let head = run(&repo.project.repo, &["rev-parse", "main"]);
            git::start(&repo.project, &place, &head, &head, ()).await.unwrap();
            let tree = format!("{head}^{{tree}}");
            let requested = run(
                &repo.project.repo,
                &["commit-tree", &tree, "-p", &head, "-m", "Made to be landed"],
            );
            let main = match moved_past {
                true => commit(&repo.project.repo, "weather.txt", "Main's weather.\n"),
                false => head.clone(),
            };
            let mut round = ending(&Proof {
                head,
                main: main.clone(),
                basis: Basis::Numbered {
                    version_numbers: BTreeMap::new(),
                },
            });
            let kept = Arc::make_mut(&mut round.kept);
            let at = kept.tick();
            kept.records.push_merge_sent(decide::MergeSent {
                at,
                pull: 7,
                checked: requested,
            });
            let acts = Acts::new(
                Arc::new(Fake::new(&main)),
                repo.project.clone(),
                repo.data.clone(),
                TAG.to_string(),
                super::super::words(),
            );
            let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
            let reply = RoundReply::new(round.work, round.run, to);
            acts.give(round, reply);
            let mut settled = Vec::new();
            let done = loop {
                let service::Message::Happened { event, .. } = told.recv().await.expect("the round ends") else {
                    continue;
                };
                match event {
                    engine::Event::MergeSettled { landed, .. } => settled.push(landed),
                    engine::Event::Returned { .. } => break true,
                    engine::Event::Failed { .. } => break false,
                    _ => {}
                }
            };
            assert_eq!(done, moved_past);
            assert_eq!(settled, if moved_past { vec![false] } else { Vec::new() });
        }
    }

    #[tokio::test]
    async fn the_engine_saves_the_reviewed_evidence_and_the_two_commits_checked_in_git() {
        saves_completion(None).await;
    }

    #[tokio::test]
    async fn a_reviewed_submission_saved_with_record_positions_still_passes_the_git_check() {
        saves_completion(Some("I3")).await;
    }

    #[tokio::test]
    async fn a_checked_proof_saved_with_record_positions_still_lets_the_work_end() {
        saves_completion(Some("M1")).await;
    }

    /// Use a saved return in the old format at the named cell, then carry the work on with the current acts.
    async fn saves_completion(legacy_at: Option<&str>) {
        use engine::{Came, Effect, Event};
        use work::{Spent, Time};

        let repo = Repo::new("true");
        let place = repo.place(WorkNumber(7));
        let raw = run(&repo.project.repo, &["rev-parse", "main"]);
        let main = commit(&repo.project.repo, "main.txt", "An unrelated change on main.\n");
        git::start(&repo.project, &place, &raw, &main, ()).await.unwrap();

        let mut round = ending(&Proof {
            head: raw.clone(),
            main: main.clone(),
            basis: Basis::Numbered {
                version_numbers: BTreeMap::new(),
            },
        });
        let flow = round.flow.clone();
        let mut work = Work::default();
        let at = Time(0).into();
        let (main_block, main_text) = main_at(&flow, "main")(&main).unwrap();
        for (block, content, value, by) in [
            (
                "dependencies".into(),
                String::new(),
                Some("ready".into()),
                Outsider::Outside,
            ),
            (main_block, main_text, None, Outsider::Outside),
            (
                "background".into(),
                "Decide whether a change is needed.".into(),
                None,
                Outsider::Person,
            ),
            ("start".into(), "Start the work.".into(), None, Outsider::Outside),
        ] {
            engine::handle(
                &flow,
                &mut work,
                at,
                Event::Wrote {
                    block,
                    content,
                    value,
                    by,
                    matters: true,
                },
            )
            .unwrap();
        }

        let host = Arc::new(Fake::new(&main));
        let acts = Acts::new(
            host.clone(),
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            super::super::words(),
        );
        let agents = flow::agents::read(&super::super::flows()).unwrap();
        let (send, mut messages) = tokio::sync::mpsc::unbounded_channel();
        let conclusion = "Keep the current configuration.";
        let evidence = "The Git comparison shows no change from the branch's base.";
        let mut reviewed = None;
        while let Some((run, cell, number, given)) =
            engine::pending(&flow, &work)
                .into_iter()
                .find_map(|effect| match effect {
                    Effect::Round {
                        run,
                        cell,
                        number,
                        given,
                    } => Some((run, cell, number, given)),
                    _ => None,
                })
        {
            let text = |block: &str, content: &str| handed(&block.into(), content.into(), None);
            let choice = |block: &str, value: &str| handed(&block.into(), String::new(), Some(value));
            let writes = match cell.as_str() {
                "S1" => vec![text("place", "The branch is ready.")],
                "R0" => vec![text("tree_entries", "decision a-work-ends-only-by-a-cell-that-ends-it")],
                "R1" => vec![
                    choice("deep_needed", "no"),
                    text("plan_owner", "A conclusion with evidence is sufficient."),
                    text("plan_agent", "Compare the tree and report the result."),
                    text("acceptance", "An empty diff and supporting evidence are sufficient."),
                ],
                "P1" => vec![choice("plan_ok", "yes")],
                "P2" => vec![choice("tree_ok", "yes")],
                "R2" | "Q1" | "I2" => Vec::new(),
                "I1" => vec![
                    text("code", conclusion),
                    text("title", "Keep the current configuration"),
                    text("evidence", evidence),
                    choice("work_result", "no_change"),
                ],
                "T1" => {
                    let submitted = "completion_submission".into();
                    let version = work
                        .records
                        .run_told(run, &submitted)
                        .expect("the reviewer is given the submission");
                    let given = context::manager::given_version(&flow, &agents, &work, &submitted, version).unwrap();
                    let submission: Submission = read_at(&work, &submitted, version).unwrap();
                    assert!(given.contains(&submission.main), "{given}");
                    if legacy_at != Some("I3") {
                        let Basis::Numbered { version_numbers } = submission.basis else {
                            panic!("the submission uses each datum's version numbers");
                        };
                        assert_eq!(version_numbers[&BlockId::from("evidence")], Some(1));
                    }
                    reviewed = Some(submission.main);
                    vec![choice("review_ok", "yes")]
                }
                "T2" => vec![choice("test_ok", "yes"), choice("needs_testing", "no")],
                "T3" => vec![choice("design_ok", "yes")],
                "I3" | "M1" | "M2" => {
                    round.run = run;
                    round.number = number;
                    round.given = given;
                    round.cell = flow.cells.iter().find(|spec| spec.id == cell).unwrap().clone();
                    round.kept = Arc::new(work.clone());
                    let reply = RoundReply::new(round.work, run, send.clone());
                    let Done::HandsIn(came) = acts
                        .inner
                        .act(&round, &reply.teller(), &mut Stop::never())
                        .await
                        .unwrap()
                    else {
                        panic!("{cell} must hand in its result");
                    };
                    assert!(messages.try_recv().is_err());
                    let mut writes = came.writes;
                    if cell.as_str() == "M1" {
                        assert_eq!(writes[0].value.as_deref(), Some("yes"), "{writes:?}");
                    }
                    if legacy_at == Some(cell.as_str()) {
                        let saved = writes.last_mut().unwrap();
                        let mut body: serde_json::Value = serde_json::from_str(&saved.content).unwrap();
                        let positions: BTreeMap<_, _> = round
                            .cell
                            .watches
                            .iter()
                            .flat_map(|watch| &watch.blocks)
                            .map(|block| (block, current_meaning(&work, block)))
                            .collect();
                        body.as_object_mut().unwrap().remove("version_numbers");
                        body["versions"] = serde_json::to_value(positions).unwrap();
                        saved.content = body.to_string();
                    }
                    writes
                }
                _ => panic!("unexpected round for {cell}"),
            };
            let given = decide::told(&flow.flow, &work.records, run).unwrap();
            engine::handle(
                &flow,
                &mut work,
                at,
                Event::Returned {
                    run,
                    came: Came::works(given.ran_by, writes),
                    spent: Spent::NOTHING,
                },
            )
            .unwrap();
        }

        assert_eq!(
            decide::decide(&flow.flow, &work.records),
            decide::Decision::Ended(End::Completed)
        );
        let finish = work.records.finished.last().unwrap();
        let proof: Proof = read_at(&work, &"completion_proof".into(), finish.at).unwrap();
        assert_eq!(proof.head, raw);
        assert_eq!(proof.main, main);
        let Basis::Numbered { version_numbers } = proof.basis else {
            panic!("the saved proof uses each datum's version numbers");
        };
        assert_eq!(version_numbers[&BlockId::from("completion_submission")], Some(1));
        assert_eq!(reviewed.as_deref(), Some(proof.main.as_str()));
        let result = work.contents[&("completed".into(), finish.at)]
            .read()
            .expect("the text is held");
        assert!(result.contains(&raw) && result.contains(&main), "{result}");
        for (block, expected) in [("code", conclusion), ("evidence", evidence)] {
            let block = BlockId::from(block);
            assert_eq!(
                &*work.contents[&(block.clone(), latest(&work, &block).unwrap())]
                    .read()
                    .expect("the text is held"),
                expected
            );
        }
        assert_eq!(host.asked(), [Asked::Main]);
    }

    #[test]
    fn neither_hold_answer_lets_the_other_operation_go_ahead() {
        let asks = super::super::asks();
        let completion = asks.completion_hold.expect("the completion question is defined");
        let merge = asks.hold;
        let mut ordinary = held_round();
        let question = crate::hold::asking(&ordinary.kept, &merge, true).unwrap();
        answered(&mut ordinary, question);
        assert!(hold_question(&ordinary, &completion).unwrap().is_some());
        let mut completed = held_round();
        let question = hold_question(&completed, &completion).unwrap().unwrap();
        answered(&mut completed, question);
        assert!(hold_question(&completed, &completion).unwrap().is_none());
        assert!(crate::hold::asking(&completed.kept, &merge, true).is_some());
    }

    fn held_round() -> Round {
        let mut round = ending(&Proof {
            head: "head".to_string(),
            main: "main".to_string(),
            basis: Basis::Numbered {
                version_numbers: BTreeMap::new(),
            },
        });
        replace_hold(&mut round);
        round
    }

    fn replace_hold(round: &mut Round) -> Seq {
        let work = Arc::make_mut(&mut round.kept);
        let at = work.tick();
        work.records.push_written(Written {
            block: "completion_hold".into(),
            at,
            by: Outsider::Outside,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
        });
        at
    }

    fn answered(round: &mut Round, question: Question) {
        let work = Arc::make_mut(&mut round.kept);
        let at = work.tick();
        let name = question.name().to_string();
        work.records.push_questions(decide::Questioned {
            name: name.clone(),
            cell: "I1".into(),
            run: round.run,
            engine: true,
            waits: true,
            withdrawn: false,
            at,
        });
        work.asked_at_finish.insert(at, question);
        let answered_at = work.tick();
        work.records.push_answers(decide::Answered {
            question: name,
            version: at,
            option: 1,
            why: None,
            at: answered_at,
        });
    }

    #[test]
    fn an_answer_to_a_question_returned_after_its_hold_was_replaced_does_not_authorize_completion() {
        let completion = super::super::asks().completion_hold.unwrap();
        let mut round = held_round();
        let old_question = hold_question(&round, &completion).unwrap().unwrap();
        let current = replace_hold(&mut round);
        answered(&mut round, old_question);
        let new_question = hold_question(&round, &completion)
            .unwrap()
            .expect("the active hold needs its own answer");
        assert!(matches!(&new_question, Question::Asked { about: Some(about), .. } if about == &current.0.to_string()));
        answered(&mut round, new_question);
        assert!(hold_question(&round, &completion).unwrap().is_none());
    }

    #[tokio::test]
    async fn release_reads_the_proof_saved_with_the_conclusion_on_an_older_flow() {
        let repo = Repo::new("true");
        let place = repo.place(WorkNumber(7));
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        git::start(&repo.project, &place, &main, &main, ()).await.unwrap();
        let proof = Proof {
            head: main.clone(),
            main: main.clone(),
            basis: Basis::Recorded {
                versions: BTreeMap::new(),
            },
        };
        let round = ending(&proof);
        let mut kept = Work::default();
        kept.records.push_started(decide::Started {
            run: round.run,
            at: Seq(1),
            cell: round.cell.id.clone(),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        kept.records.push_rounds(decide::Round {
            at: Seq(2),
            run: round.run,
        });
        kept.records.push_returned(decide::records::Returned {
            at: Seq(3),
            run: round.run,
            ended: decide::records::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        let conclusion = "saved_conclusion";
        let snapshot = "checked_checkout";
        kept.records.push_finished(decide::Finished {
            run: round.run,
            at: Seq(4),
            dealt_with: None,
            waits_for: None,
            writes: [conclusion, snapshot]
                .into_iter()
                .map(|name| decide::Write {
                    block: name.into(),
                    meaning_unchanged: false,
                    value: None,
                    empty: false,
                })
                .collect(),
            waits_for_questions: None,
        });
        kept.contents
            .insert((conclusion.into(), Seq(4)), "Completed without changes.".into());
        kept.contents
            .insert((snapshot.into(), Seq(4)), serde_json::to_string(&proof).unwrap().into());
        let release = Release {
            flow: Arc::new(repo_flows::deliver()),
            completion_proof: Some((snapshot.into(), Seq(4))),
            item: round.item,
            work: round.work,
            end: End::Completed,
            kept: Arc::new(kept),
        };
        let acts = Acts::new(
            Arc::new(Fake::new(&main)),
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            super::super::words(),
        );
        let draft = place.dir.join("draft.txt");
        std::fs::write(&draft, "A draft saved after completion.\n").unwrap();
        let why = acts.inner.release(&release).await.unwrap_err();
        assert!(why.contains("draft.txt"), "{why}");
        assert_eq!(
            std::fs::read_to_string(&draft).unwrap(),
            "A draft saved after completion.\n"
        );
        std::fs::remove_file(draft).unwrap();
        acts.inner.release(&release).await.unwrap();
        assert!(!place.dir.exists());
    }

    #[test]
    fn the_submission_uses_the_main_record_that_preceded_the_evidence_round() {
        let repo = Repo::new("true");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let mut round = ending(&Proof {
            head: main.clone(),
            main: main.clone(),
            basis: Basis::Numbered {
                version_numbers: BTreeMap::new(),
            },
        });
        round.cell = round
            .flow
            .cells
            .iter()
            .find(|cell| cell.act.as_deref() == Some("prepare_completion"))
            .unwrap()
            .clone();
        let run = RunId(1);
        let mut kept = Work::default();
        let (main_block, main_text) = main_at(&round.flow, "main")(&main).unwrap();
        let acceptance = BlockId::from("acceptance");
        let owner_plan = BlockId::from("plan_owner");
        let agent_plan = BlockId::from("plan_agent");
        let plan = [owner_plan.clone(), agent_plan.clone(), acceptance.clone()];
        let evidence = BlockId::from("evidence");
        let result = BlockId::from("work_result");
        let write = |block: BlockId, at: Seq| Written {
            block,
            at,
            by: Outsider::Outside,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
        };
        kept.records.push_written(write(main_block.clone(), Seq(1)));
        kept.contents.insert((main_block.clone(), Seq(1)), main_text.into());
        kept.records.push_written(write(acceptance.clone(), Seq(2)));
        kept.records.push_written(write(owner_plan.clone(), Seq(3)));
        kept.records.push_written(write(agent_plan.clone(), Seq(4)));
        kept.records.push_started(decide::Started {
            at: Seq(5),
            run,
            cell: "I1".into(),
            because: Vec::new(),
            basis: [
                (acceptance.clone(), Some(Seq(2))),
                (owner_plan.clone(), Some(Seq(3))),
                (agent_plan.clone(), Some(Seq(4))),
            ]
            .into(),
        });
        kept.records.push_rounds(decide::Round { at: Seq(6), run });
        let handed = vec![
            handed(&result, String::new(), Some("no_change")),
            handed(&evidence, "Evidence.".into(), None),
        ];
        kept.records.push_returned(decide::records::Returned {
            at: Seq(7),
            run,
            ended: decide::records::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        kept.back
            .insert((run, 1), Back::HandedIn(Handed::all_held(handed.clone())).into());
        kept.records.push_finished(decide::Finished {
            at: Seq(8),
            run,
            dealt_with: None,
            waits_for: None,
            writes: handed
                .into_iter()
                .map(|block| decide::Write {
                    block: block.block,
                    value: block.value,
                    meaning_unchanged: false,
                    empty: false,
                })
                .collect(),
            waits_for_questions: None,
        });
        round.kept = Arc::new(kept);
        let take = |round: &Round| submission(round, &repo.project, (&result, &plan, &evidence));
        let prepared = take(&round).expect("the baseline the engineer received");
        assert_eq!(prepared.main, main);
        let Basis::Numbered { version_numbers } = prepared.basis else {
            panic!("the submission uses each datum's version numbers");
        };
        assert_eq!(version_numbers[&acceptance], Some(1));
        let mut reworded = round.clone();
        let records = &mut Arc::make_mut(&mut reworded.kept).records;
        let edit = RunId(2);
        records.push_started(decide::Started {
            at: Seq(9),
            run: edit,
            cell: "R1".into(),
            because: Vec::new(),
            basis: [(owner_plan.clone(), Some(Seq(3)))].into(),
        });
        records.push_rounds(decide::Round { at: Seq(10), run: edit });
        records.push_returned(decide::records::Returned {
            at: Seq(11),
            run: edit,
            ended: decide::records::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        records.push_finished(decide::Finished {
            at: Seq(12),
            run: edit,
            dealt_with: None,
            waits_for: None,
            writes: vec![decide::Write {
                block: owner_plan.clone(),
                value: None,
                meaning_unchanged: true,
                empty: false,
            }],
            waits_for_questions: None,
        });
        assert!(
            take(&reworded).is_some(),
            "editorial changes retain the plan's authorization"
        );
        let mut replanned = round.clone();
        Arc::make_mut(&mut replanned.kept)
            .records
            .push_written(write(owner_plan, Seq(9)));
        assert!(take(&replanned).is_none(), "a plan change alone needs a new submission");

        let recorded: Basis = serde_json::from_str(r#"{"versions":{"acceptance":2}}"#).unwrap();
        assert!(recorded.current(&round.kept));
        Arc::make_mut(&mut replanned.kept)
            .records
            .push_written(write(acceptance.clone(), Seq(10)));
        assert_eq!(current_number(&replanned.kept, &acceptance), Some(2));
        assert!(
            !recorded.current(&replanned.kept),
            "the old record position names the first version, not the second"
        );

        Arc::make_mut(&mut round.kept)
            .records
            .push_written(write(main_block, Seq(9)));
        assert!(take(&round).is_none(), "main moved after the engineer read it");
    }
}
