//! Write and land the branch of a batch by the rules the agents get (`crate::batch_branch`). Only a complete assembly
//! goes to the host. Its first-parent chain is the manifest the host judges.
use super::*;
use crate::batch_branch;
use crate::host::Landing;
use driver::mq::{self, Admission, Batch, Later, Member, Parts, Step, Withdrawn};

/// How many commits, or names of what failed, a cell is given. It finds the rest itself.
const GIVEN: usize = 40;
/// The value of a close whose build did not become main's.
const UNPROMOTED: &str = "unpromoted";

fn put(block: &BlockId, content: String, value: Option<&str>) -> Handed {
    Handed {
        block: block.clone(),
        content,
        matters: true,
        value: value.map(String::from),
    }
}

fn done(writes: Vec<Handed>) -> Done {
    Done::HandsIn(Box::new(Came::hands_in(writes)))
}

fn admission(round: &Round, m: &Member) -> Result<Admission, Failed> {
    let (_, work) = round
        .ahead
        .get(&WorkNumber(m.work))
        .ok_or_else(|| Failed::passing(format!("Missing {}", WorkNumber(m.work))))?;
    let a = mq::read::<Admission>(work, &BlockId::from(m.entry.as_str()))?.ok_or("The work has no entry")?;
    if &a.member != m || !git::is_an_id(&m.head) {
        return Err(Failed::passing("The reviewed head changed"));
    }
    Ok(a)
}

fn withdrawn(round: &Round, number: u64) -> Result<Withdrawn, String> {
    let block = mq::source(&round.flow, "withdrawn").ok_or("Missing the record of withdrawals")?;
    Ok(mq::read::<Withdrawn>(&round.kept, &block)?
        .filter(|w| w.number == number)
        // default: no member has been recalled until a withdrawal names this batch.
        .unwrap_or_default())
}

fn manifest(batch: &Batch, parts: &Parts, branch: &Branch<'_>) -> Vec<LotEntry> {
    let mut entries: Vec<_> = parts
        .steps
        .iter()
        .map(|s| LotEntry {
            work: s.member.work,
            item: s.member.item,
            head: s.member.head.clone(),
            commit: s.commit.clone(),
        })
        .collect();
    for one in &parts.later {
        // default: what follows the works stands on one of them, so there is an entry before it.
        let before = entries.last().map_or(&batch.base, |last| &last.commit);
        // default: a repair merges nothing, so its head is the commit it stands on.
        let head = one.main.as_ref().unwrap_or(before).clone();
        entries.push(LotEntry::new(branch, head, one.commit.clone()));
    }
    debug_assert!(!batch.works.is_empty());
    entries
}

/// The first of these lines, with how many more there are.
fn bounded(lines: &[String]) -> String {
    let mut given = lines[..lines.len().min(GIVEN)].join("\n");
    if lines.len() > GIVEN {
        given.push_str(&format!("\nand {} more", lines.len() - GIVEN));
    }
    given
}

impl<H: Host> Inner<H> {
    async fn promote(&self, round: &Round, tip: &str) -> Result<(), String> {
        let publication = mq::field(&round.flow, "whole", 1).ok_or("Missing publication")?;
        let text = mq::text(&round.kept, &publication)?;
        self.host.promote_batch(round.work, tip, &text).await
    }

    pub(super) async fn gather(
        &self,
        round: &Round,
        host: &impl Host,
        branch: &Branch<'_>,
        stop: &Stop,
    ) -> Result<Done, Failed> {
        let flow = &round.flow;
        let work = &round.kept;
        let block = |i| mq::field(flow, "gather", i).ok_or("Gather lacks an output");
        let queued = mq::source(flow, "queue").ok_or("Gather needs a queue")?;
        let previous = mq::open(flow, work)?;
        let mut notes = Vec::new();
        let closed = mq::output(flow, "land").ok_or("Missing close record")?;
        if previous.is_none()
            && mq::value(work, &closed).as_deref() == Some(UNPROMOTED)
            && let Some(last) = mq::parts(flow, work)?
            && let Err(why) = self.promote(round, &last.tip).await
        {
            notes.push(format!("The build of the last batch is still not main's: {why}"));
        }
        let project = &self.project;
        let _guard = working_in(&self.repository, stop).await;
        git::configuration(project, branch.place).await?;
        let main = host.main().await?;
        let (mut batch, mut parts) = if let Some(batch) = previous {
            (batch, mq::parts(flow, work)?.ok_or("Missing the open assembly")?)
        } else {
            let works = mq::read::<Vec<Member>>(work, &queued)?.ok_or("Missing queue")?;
            if works.is_empty() {
                return Ok(done(vec![]));
            }
            // default: batch numbers start at one.
            let number = mq::read::<Batch>(work, &block(0)?)?.map_or(1, |b| b.number + 1);
            let date = run_began(round).ok_or("Missing batch start")?.0;
            (
                Batch {
                    number,
                    base: main.clone(),
                    works,
                },
                Parts {
                    date,
                    ..Parts::default()
                },
            )
        };
        let removed = withdrawn(round, batch.number)?;
        let members: Vec<_> = batch
            .works
            .iter()
            .filter(|m| !removed.reasons.contains_key(&m.work))
            .map(|m| admission(round, m))
            .collect::<Result<_, _>>()?;
        let prior = mq::latest(work, &block(0)?);
        let verdict = mq::output(flow, "whole")
            .filter(|whole| mq::latest(work, whole) > prior)
            .and_then(|whole| mq::value(work, &whole));
        if verdict.as_deref() == Some("review") {
            parts.failures = 0;
        }
        let roles = flow.batch.as_ref().ok_or("Missing batch roles")?;
        if prior.is_some() && mq::latest(work, &roles.approval) > prior {
            parts.judged = Some(parts.tip.clone());
        }
        let mend = &roles.action;
        if prior.is_some() && mq::latest(work, mend) > prior {
            let text = mq::text(work, mend)?;
            if mq::again(&text) {
                parts.repeated.extend(mq::failed_names(flow, work));
            } else {
                let after = (text.lines().next())
                    .filter(|s| git::is_an_id(s))
                    .ok_or("Invalid mend commit")?;
                let mended = batch_branch::read(branch.place, &parts, after, &batch.works)
                    .await?
                    .map_err(Failed::refused)?;
                let made = mended.steps.len();
                parts.steps.extend(mended.steps);
                parts.later.extend(mended.later);
                for merge in mended.merges {
                    parts.resolved.retain(|one| one.head != merge.resolved.head);
                    if !merge.resolved.sides.is_empty() {
                        parts.resolved.push(merge.resolved);
                    }
                }
                parts.left.drain(..made);
                if mended.missing.is_none()
                    && let Some(taken) = parts.takes.take()
                {
                    parts.main = taken;
                }
                parts.lost.clear();
                parts.asked = false;
                parts.tip = after.into();
            }
            if verdict.as_deref() == Some("no") {
                parts.failures = if parts.failures < mq::UNTOLD {
                    parts.failures + 1
                } else {
                    0
                };
            }
        }
        // What the mender hands in beside an open question is taken, and the check waits for the answer. The mender acts
        // on it first, even where the answer came before this or a work left meanwhile.
        let mender = (flow.cells.iter().zip(flow.flow.cells())).find(|(_, c)| c.outputs.contains(mend));
        parts.asked |=
            mender.is_some_and(|(cell, _)| mq::asking(work, &cell.id, &[]) || mq::answered(flow, work, &cell.id));
        if members.is_empty() {
            parts = Parts {
                date: parts.date,
                tip: parts.tip,
                main: parts.main,
                ..Parts::default()
            };
        }
        let date = work::Time(parts.date);
        // What the agents read of each work, its item and its change, they read themselves.
        let description: Vec<_> = (members.iter())
            .map(|a| {
                let m = &a.member;
                format!(
                    "{} for {} at {}. {}",
                    WorkNumber(m.work),
                    ItemNumber(m.item),
                    m.head,
                    a.name
                )
            })
            .collect();
        let on: Vec<_> = parts.steps.iter().map(|s| &s.member).chain(&parts.left).collect();
        // The branch stands as it is until a work leaves. Then it is written anew.
        let anew = on.len() != members.len() || !on.into_iter().all(|m| members.iter().any(|a| &a.member == m));
        if anew {
            let repairs = std::mem::take(&mut parts.later)
                .into_iter()
                .filter(|l| l.main.is_none());
            let mut pending: Vec<_> = repairs.map(|l| l.commit).collect();
            pending.append(&mut parts.pending);
            parts.pending = pending;
            parts.steps.clear();
            parts.left.clear();
            parts.judged = None;
            batch.base.clone_from(&main);
            parts.main.clone_from(&main);
            let mut tip = main.clone();
            let mut aside = Vec::new();
            for a in &members {
                match batch_branch::tree_onto(&project.repo, &tip, &a.member.head, &[]).await? {
                    Some((tree, _)) => {
                        // Git now joins what the mender once did, so nothing here is the mender's any more.
                        parts.resolved.retain(|one| one.head != a.member.head);
                        tip = merged_on(project, &mut parts.steps, &tip, a, &tree, None, date).await?;
                    }
                    None => aside.push(a),
                }
            }
            // A work put aside may merge now, or its conflict may be one the mender resolved before.
            for a in aside {
                match batch_branch::tree_onto(&project.repo, &tip, &a.member.head, &parts.resolved).await? {
                    Some((tree, known)) => {
                        let clean = known.is_none();
                        tip = merged_on(project, &mut parts.steps, &tip, a, &tree, known, date).await?;
                        if clean {
                            parts.resolved.retain(|one| one.head != a.member.head);
                        }
                    }
                    None => parts.left.push(a.member.clone()),
                }
            }
            parts.tip = tip;
        }
        if parts.left.is_empty() && !parts.pending.is_empty() {
            let gone = batch.works.iter().filter(|m| removed.reasons.contains_key(&m.work));
            let gone: Vec<_> = gone.map(|m| WorkNumber(m.work).to_string()).collect();
            let pending = std::mem::take(&mut parts.pending);
            let mut which = vec!["--no-walk=unsorted"];
            which.extend(pending.iter().map(String::as_str));
            for repair in batch_branch::commits(&project.repo, &which).await? {
                let touched = batch_branch::touches(&repair.message);
                let tree = if gone.iter().any(|w| touched.contains(&w.as_str())) {
                    None
                } else {
                    git::applied(&project.repo, &repair.id, &parts.tip).await?
                };
                let Some(tree) = tree else {
                    parts.lost.push(repair.id);
                    continue;
                };
                let landing = Landing {
                    message: repair.message,
                    merges: false,
                };
                let to = (parts.tip.as_str(), repair.id.as_str(), tree.as_str());
                parts.tip = git::commit_tree(project, to, &landing, date).await?;
                parts.later.push(Later {
                    commit: parts.tip.clone(),
                    main: None,
                });
            }
        }
        parts.takes = None;
        if parts.left.is_empty() && !parts.steps.is_empty() && parts.main != main {
            match batch_branch::tree_onto(&project.repo, &parts.tip, &main, &parts.resolved).await? {
                Some((tree, known)) => {
                    let clean = known.is_none();
                    let landing = Landing {
                        // default: a merge the mender did not resolve is in the rules' own words.
                        message: known.map_or_else(
                            || {
                                crate::commit_lines::Whose {
                                    item: branch.item,
                                    work: branch.work,
                                }
                                .ending(&project.commits, &batch_branch::main_subject(&main))
                            },
                            |one| one.message.clone(),
                        ),
                        merges: true,
                    };
                    parts.tip = git::commit_tree(project, (&parts.tip, &main, &tree), &landing, date).await?;
                    parts.later.push(Later {
                        commit: parts.tip.clone(),
                        main: Some(main.clone()),
                    });
                    parts.main.clone_from(&main);
                    if clean {
                        parts.resolved.retain(|one| one.head != main);
                    }
                }
                None => parts.takes = Some(main.clone()),
            }
        }
        let tip = parts.tip.clone();
        let result = if parts.unfinished() {
            "no"
        } else if parts.steps.is_empty() {
            "yes"
        } else {
            "complete"
        };
        let mut report = if result == "yes" {
            "No works remain.".into()
        } else {
            format!("Base {}. Tip {tip}.", batch.base)
        };
        if !parts.left.is_empty() {
            let left: Vec<_> = (parts.left.iter())
                .map(|m| format!("{} at {}", WorkNumber(m.work), m.head))
                .collect();
            report.push_str(&format!(
                "\nLeft to merge, as they conflict. Merge them in this order.\n{}",
                left.join("\n")
            ));
        }
        if let Some(main) = &parts.takes {
            report.push_str(&format!("\nMain moved and conflicts. Merge its commit {main}."));
        }
        if !parts.lost.is_empty() {
            report.push_str("\nThese repairs no longer apply. Make again what is still needed.\n");
            report.push_str(&bounded(&parts.lost));
        }
        if parts.asked {
            report.push_str("\nThe check waits until the architect's answer is acted on.");
        }
        if let Some(judged) = parts.judged.as_ref().filter(|_| result == "complete") {
            report.push_str(&format!("\nLast judged at {judged}."));
        }
        for note in notes {
            report.push('\n');
            report.push_str(&note);
        }
        if result != "yes" {
            git::start(project, branch.place, &tip, &batch.base, ()).await?;
            git::git(Git::Change, &branch.place.dir, &["reset", "--hard", &tip]).await?;
        }
        // The mender waits for its answer, and what it handed in itself is nothing new to it.
        let nothing_new = parts.asked && !anew && parts.takes.is_none() && parts.lost.is_empty();
        Ok(done(vec![
            put(&block(0)?, mq::encode(&batch), None),
            put(&block(1)?, report, Some(result)),
            put(&block(2)?, mq::encode(&parts), None),
            Handed {
                matters: !nothing_new,
                ..put(&block(3)?, description.join("\n"), None)
            },
        ]))
    }

    pub(super) async fn whole(
        &self,
        round: &Round,
        host: &impl Host,
        branch: &Branch<'_>,
        teller: &Teller,
        stop: &mut Stop,
    ) -> Result<Done, Failed> {
        let batch = mq::open(&round.flow, &round.kept)?.ok_or("No batch to check")?;
        let parts = mq::parts(&round.flow, &round.kept)?.ok_or("Missing assembly")?;
        if parts.unfinished() || parts.steps.is_empty() {
            return Err(Failed::refused("Incomplete assembly"));
        }
        let entries = manifest(&batch, &parts, branch);
        let publication = std::sync::OnceLock::new();
        let mut manifest = Manifest::new(&batch.base, &entries)?;
        manifest.publication = Some(&publication);
        let asking = Asking::Round(round.run, round.number);
        let block = mq::output(&round.flow, "whole").ok_or("Missing check result")?;
        let policy = self.protecting.get();
        // What the engine finds and what the host finds are said together, so that one mend can answer all.
        let mut found = Vec::new();
        let checked = async {
            let identity = self.project.identity.get();
            let by_others = git::not_by(&branch.place.dir, &parts.main, &parts.tip, &identity).await?;
            if let Some(why) = git::refused_not_by("the branch", &by_others, &identity) {
                found.push(("the identity of the commits", why));
            }
            let faults = crate::tree::unformed_on(
                branch.place,
                &parts.main,
                &parts.tip,
                &policy.tree,
                &self.words.tree,
                &parts.tip,
            )
            .await?;
            if !faults.is_empty() {
                found.push(("the form of the design tree", faults.join("\n")));
            }
            if let Some(why) = forbidden_mend(branch.place, &batch.base, &parts, &policy).await? {
                found.push(("the guarded files", why));
            }
            // The hosts start the workflows of the main of now, which the branch holds, not of the one the batch began on.
            stop.set_check_source(&parts.main);
            // One whole verdict, including any checks the host runs on its machine.
            host.verdict(branch, manifest, &host.check_settings(), asking, &self.repository, stop)
                .await
        }
        .await;
        let verdict = match checked {
            Ok(Some(v)) => v,
            Ok(None) if stop.was_told() => return Ok(Done::Stopped),
            Ok(None) => {
                let why = format!("The check of {} is incomplete.", parts.tip);
                teller.choice_for_round(block, why.clone(), Some("incomplete".into()));
                return Err(Failed::passing(why));
            }
            Err(fault) => {
                teller.choice_for_round(block, format!("{}\n{}", parts.tip, fault.why), Some("fault".into()));
                return Err(fault);
            }
        };
        let approval = &round.flow.batch.as_ref().ok_or("Missing batch roles")?.approval;
        let closed = mq::output(&round.flow, "land").ok_or("Missing close record")?;
        // What stood before the last batch closed was of that batch.
        let refused = mq::value(&round.kept, approval)
            .filter(|_| mq::latest(&round.kept, approval) > mq::latest(&round.kept, &closed));
        let failed = [verdict.failed, verdict.held];
        let choice = if !found.is_empty() || failed.iter().any(Option::is_some) {
            "no"
        } else if parts.unjudged() || refused.as_deref() == Some("no") {
            "review"
        } else {
            "yes"
        };
        let mut names: Vec<String> = found.iter().map(|(name, _)| (*name).to_owned()).collect();
        names.extend(verdict.names);
        if names.is_empty() && choice == "no" {
            names.push(format!("the whole check{}", mq::UNRUN));
        }
        // The names alone go to the agents. What each printed can be long, and is read where it is wanted.
        let output: Vec<String> = (found.into_iter().map(|(_, why)| why))
            .chain(failed.into_iter().flatten())
            .collect();
        let mut lines = vec![parts.tip.clone()];
        lines.extend(verdict.by);
        lines.extend(verdict.notes);
        let field = |i| mq::field(&round.flow, "whole", i).ok_or("The whole check lacks an output");
        if choice == "no" {
            names.iter_mut().for_each(|name| name.insert_str(0, mq::FAILED));
            lines.push(format!("{} failed.", names.len()));
            lines.push(bounded(&names));
            lines.push(format!(
                "What each printed is in `contents` of this work, in the latest `{}`. Read the part round a name with \
                 `query`, `instr` and `part`.",
                field(2)?
            ));
        }
        Ok(Done::HandsIn(Box::new(Came {
            said: Box::new(Said {
                observations: verdict.observations.into_iter().map(Into::into).collect(),
                ..Default::default()
            }),
            ..Came::hands_in(vec![
                put(&block, lines.join("\n"), Some(choice)),
                // default: a local check has no hosted runs to publish.
                put(&field(1)?, publication.into_inner().unwrap_or_default(), None),
                put(&field(2)?, output.join("\n\n"), None),
            ])
        })))
    }
}

/// Puts the work on the branch with a merge of this tree, in the mender's words where it resolved the conflict.
async fn merged_on(
    project: &Project,
    steps: &mut Vec<Step>,
    tip: &str,
    a: &Admission,
    tree: &str,
    known: Option<&mq::Resolved>,
    date: work::Time,
) -> Result<String, Failed> {
    let m = &a.member;
    let whose = crate::commit_lines::Whose {
        item: ItemNumber(m.item),
        work: WorkNumber(m.work),
    };
    let landing = Landing {
        // default: a merge the mender did not resolve is in the rules' own words.
        message: known.map_or_else(
            || whose.ending(&project.commits, &batch_branch::subject(m, &a.name)),
            |one| one.message.clone(),
        ),
        merges: true,
    };
    let commit = git::commit_tree(project, (tip, &m.head, tree), &landing, date).await?;
    steps.push(Step {
        member: m.clone(),
        commit: commit.clone(),
    });
    Ok(commit)
}

async fn forbidden_mend(
    place: &git::Place,
    base: &str,
    parts: &Parts,
    policy: &Protecting,
) -> Result<Option<String>, Failed> {
    let guarded = [&policy.paths[..], &policy.expected[..]].concat();
    let (mut before, mut merged) = (base, base);
    let mut resolved = Vec::new();
    let works = parts.steps.iter().map(|s| (Some(&s.member.head), &s.commit));
    let later = parts.later.iter().map(|l| (l.main.as_ref(), &l.commit));
    for (head, commit) in works.chain(later).chain([(None, &parts.tip)]) {
        // Repairs in a row are judged together, as a later one may restore a file.
        if (head.is_some() || *commit == parts.tip)
            && let to = if head.is_some() { before } else { commit }
            && merged != to
            && let Some(why) = batch_branch::forbidden_repair(place, (merged, to), &resolved, &guarded).await?
        {
            return Ok(Some(why));
        }
        if let Some(head) = head {
            // Git made a merge with no conflict, so it holds only what the two sides hold.
            if let Some(one) = parts.resolved(head) {
                if let Some(why) = batch_branch::forbidden_merge(place, (before, commit), one, &guarded).await? {
                    return Ok(Some(why));
                }
                resolved.push(one);
            }
            merged = commit;
        }
        before = commit;
    }
    Ok(None)
}

fn close(round: &Round, batch: &Batch, parts: &Parts, main: &str, unpromoted: Option<String>) -> Result<Done, Failed> {
    let removed = withdrawn(round, batch.number)?;
    let mut lines = vec![format!("Batch {} closed. Main is at {main}.", batch.number)];
    for m in &batch.works {
        let outcome = if let Some(why) = removed.reasons.get(&m.work) {
            format!("withdrawn. {why}")
        } else {
            let step = parts.steps.iter().find(|s| s.member == *m).ok_or("Missing landing")?;
            format!("on main at {}", step.commit)
        };
        lines.push(format!("{} {outcome}", WorkNumber(m.work)));
    }
    let closed = mq::output(&round.flow, "land").ok_or("Missing close record")?;
    let value = if unpromoted.is_some() { UNPROMOTED } else { "done" };
    lines.extend(unpromoted.map(|why| {
        format!("The build that passed did not become main's. The next batch tries once more as it opens. {why}")
    }));
    Ok(done(vec![put(&closed, lines.join("\n"), Some(value))]))
}

impl<H: Host> Inner<H> {
    pub(super) async fn land(
        &self,
        round: &Round,
        branch: &Branch<'_>,
        teller: &Teller,
        stop: &mut Stop,
    ) -> Result<Done, Failed> {
        use mq::Landing::{Landed, Released, Reserve};
        let (flow, work) = (&round.flow, &round.kept);
        let batch = mq::open(flow, work)?.ok_or("No open batch")?;
        let p = mq::parts(flow, work)?.ok_or("Missing assembly")?;
        let host = self.host.as_ref();
        let _guard = working_in(&self.repository, stop).await;
        let now = host.main().await?;
        let status = mq::reservation(flow, work);
        if p.steps.is_empty() {
            return close(round, &batch, &p, &now, None);
        }
        let tip = &p.tip;
        let finish = async |main: String| {
            drop(_guard);
            // Main may have moved on since. Then its own build is another.
            let unpromoted = if main == *tip {
                self.promote(round, tip).await.err()
            } else {
                None
            };
            close(round, &batch, &p, &main, unpromoted)
        };
        if status.as_deref() == Some("landed") {
            return finish(now).await;
        }
        let sent = status.as_deref() == Some("reserved");
        let record = |action| teller.batch_landing(tip, action);
        let moved = |main: &str| {
            if let Some((block, said)) = main_at(flow, &self.project.main)(main) {
                teller.outside_wrote(block, said)
            }
            Ok(done(Vec::new()))
        };
        let landed = |head: String| async move {
            if !record(Landed).await {
                return Err(Failed::passing("The landing has no recorded outcome."));
            }
            self.merged.notify_one();
            Ok(head)
        };
        let repo = &self.project.repo;
        if sent && git::is_ancestor(repo, tip, &now).await? {
            let main = landed(now).await?;
            return finish(main).await;
        }
        if now != p.main {
            if sent && !record(Released).await {
                return Err(Failed::passing("Cannot release the batch."));
            }
            return moved(&now);
        }
        let publication = mq::field(flow, "whole", 1).ok_or("Missing check record")?;
        let text = mq::text(work, &publication)?;
        if stop.was_told() {
            return Ok(Done::Stopped);
        }
        if !record(Reserve).await {
            return Ok(Done::Stopped);
        }
        if let Err(why) = host.publish_batch(tip, &text).await {
            if !record(Released).await {
                return Err(Failed::passing("Cannot release the batch."));
            }
            return Err(why);
        }
        // An unanswered push leaves every reservation standing. The next round
        // reads main before doing anything else.
        let pushed = host.land_batch(branch, &p.main, tip).await?;
        let now = host.main().await?;
        if git::is_ancestor(repo, tip, &now).await? {
            let main = landed(now).await?;
            return finish(main).await;
        }
        let crate::host::Pushed::Refused(why) = pushed else {
            return Err(Failed::passing("Main has not shown the push yet."));
        };
        if !record(Released).await {
            return Err(Failed::passing("Cannot release the batch."));
        }
        if now == p.main {
            return Err(Failed::refused(why));
        }
        moved(&now)
    }
}
