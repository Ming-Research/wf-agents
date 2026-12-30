//! Make each landing with the lot's merge method and commit message. Only a complete
//! assembly goes to the host. Its first-parent chain is the manifest the host judges.
use super::*;
use crate::host::Landing;
use driver::mq::{self, Admission, Batch, Member, Mend, Parts, Step, Withdrawn};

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
    if let Some(last) = entries.last()
        && last.commit != parts.tip
    {
        entries.push(LotEntry::new(branch, last.commit.clone(), parts.tip.clone()));
    }
    debug_assert!(!batch.works.is_empty());
    entries
}

impl<H: Host> Inner<H> {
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
        let project = &self.project;
        let _guard = working_in(&self.repository, stop).await;
        git::configuration(project, branch.place).await?;
        let base = host.main().await?;
        let (mut batch, mut parts) = if let Some(batch) = previous {
            (batch, mq::parts(flow, work)?.ok_or("Missing the open assembly")?)
        } else {
            let mut works = mq::read::<Vec<Member>>(work, &queued)?.ok_or("Missing queue")?;
            works.truncate(12);
            if works.is_empty() {
                return Ok(done(vec![]));
            }
            // default: batch numbers start at one.
            let number = mq::read::<Batch>(work, &block(0)?)?.map_or(1, |b| b.number + 1);
            let date = run_began(round).ok_or("Missing batch start")?.0;
            (
                Batch {
                    number,
                    base: base.clone(),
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
            .filter(|m| !removed.reasons.contains_key(&m.work) && !parts.omitted.contains_key(&m.work))
            .map(|m| admission(round, m))
            .collect::<Result<_, _>>()?;
        let prior = mq::latest(work, &block(0)?);
        let changed =
            mq::source(flow, "withdrawn").and_then(|id| mq::latest(work, &id)) > prior && !removed.reasons.is_empty();
        if let Some(whole) = mq::output(flow, "whole")
            && mq::latest(work, &whole) > prior
            && mq::value(work, &whole).as_deref() == Some("review")
        {
            parts.failures = 0;
        }
        if changed {
            parts.mends.clear();
        }
        batch.base = base.clone();
        let roles = flow.batch.as_ref().ok_or("Missing batch roles")?;
        let dispute = roles.referral.clone();
        if prior.is_some() && mq::latest(work, &dispute) > prior {
            let point = mq::text(work, &dispute)?;
            // default: an empty point names no work and leave refuses it.
            let name = point.split_whitespace().next().unwrap_or("").trim_end_matches(':');
            let reason = format!(
                "Settle this dispute. {point}\n{}",
                parts
                    .mends
                    .iter()
                    .map(|m| format!("{} {}", m.after, m.why))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            if name == "main" {
                parts.gave_up = Some(reason)
            } else if mq::remaining(&batch, &parts, &removed, name)?.is_some() {
                parts.leave(&members, name, &reason, true)?
            }
        }
        let mend = roles.action.clone();
        if prior.is_some() && mq::latest(work, &mend) > prior {
            let text = mq::text(work, &mend)?;
            // default: a one-line reply gives only the action, which the driver refuses.
            let (action, why) = text.split_once('\n').unwrap_or((&text, &text));
            let action = action.trim();
            if let Some(names) = action.strip_prefix("leave ") {
                let mut left = vec![];
                for name in names.split_whitespace() {
                    if mq::remaining(&batch, &parts, &removed, name)?.is_some() {
                        left.push(name);
                    }
                }
                if !left.is_empty() {
                    parts.leave(&members, &left.join(" "), why, false)?;
                }
            } else if action.starts_with("give_up") {
                parts.gave_up = Some(why.to_string());
            } else if !changed {
                let (head, reason) = text.split_once('\n').ok_or("Missing mend commit")?;
                let after = head
                    .strip_prefix("fixed ")
                    .filter(|s| git::is_an_id(s))
                    .ok_or("Invalid mend commit")?;
                parts.failures += 1;
                parts.mends.push(Mend {
                    before: parts.tip.clone(),
                    after: after.into(),
                    conflict: parts.conflict.clone(),
                    why: reason.into(),
                });
            }
        }
        let date = work::Time(parts.date);
        let mut before = base.clone();
        let mut description = Vec::new();
        let mut conflict = None;
        parts.steps.clear();
        parts.conflict = None;
        for a in &members {
            let m = &a.member;
            if parts.omitted.contains_key(&m.work) || parts.gave_up.is_some() {
                continue;
            }
            let files = git::git(
                Git::Read,
                &project.repo,
                &["diff", "--name-only", &format!("{base}...{}", m.head)],
            )
            .await?;
            description.push(format!(
                "{} {} {} at {}\n{}\n{}",
                WorkNumber(m.work),
                ItemNumber(m.item),
                a.item_title,
                m.head,
                a.about,
                files
            ));
            if conflict.is_some() {
                continue;
            }
            let tree = match git::merge_of(project, &before, &m.head).await? {
                git::Merged::Clean(tree) => tree,
                git::Merged::Conflict(found) => {
                    let marker = Landing {
                        message: branch
                            .whose()
                            .ending(&project.commits, &format!("Resolve {} on {before}", WorkNumber(m.work))),
                        merges: false,
                    };
                    let partial = git::commit_tree(project, (&before, &m.head, &found.tree), &marker, date).await?;
                    if let Some(fix) = parts
                        .mends
                        .iter()
                        .find(|fix| fix.conflict.as_ref() == Some(m) && fix.before == partial)
                    {
                        git::git(
                            Git::Read,
                            &project.repo,
                            &["rev-parse", &format!("{}^{{tree}}", fix.after)],
                        )
                        .await?
                    } else {
                        let assembled = parts
                            .steps
                            .iter()
                            .map(|s| format!("{} at {}", WorkNumber(s.member.work), s.commit))
                            .collect::<Vec<_>>()
                            .join(", ");
                        conflict = Some(format!(
                            "Main {base}. Assembled [{assembled}].\n{before} conflicts with {} at {}. Markers at {partial}.\n{}\n{}",
                            WorkNumber(m.work),
                            m.head,
                            found.files,
                            found.kinds
                        ));
                        parts.conflict = Some(m.clone());
                        before = partial;
                        continue;
                    }
                }
            };
            let landing = Landing {
                message: a.message.clone(),
                merges: a.merges,
            };
            before = git::commit_tree(project, (&before, &m.head, &tree), &landing, date).await?;
            parts.steps.push(Step {
                member: m.clone(),
                commit: before.clone(),
            });
        }
        // Replay only the mender's change on a moved main. Give Git an explicit
        // common parent so no old work or old main can come back with that change.
        if conflict.is_none() && parts.gave_up.is_none() {
            let last = before.clone();
            let mut kept = Vec::new();
            for mut fix in std::mem::take(&mut parts.mends) {
                if fix.conflict.is_some() {
                    kept.push(fix);
                    continue;
                }
                let landing = Landing {
                    message: branch
                        .whose()
                        .ending(&project.commits, &format!("Mend batch {}\n\n{}", batch.number, fix.why)),
                    merges: false,
                };
                let tree = if fix.before == before {
                    git::git(
                        Git::Read,
                        &project.repo,
                        &["rev-parse", &format!("{}^{{tree}}", fix.after)],
                    )
                    .await?
                } else {
                    let tree =
                        git::git(Git::Read, &project.repo, &["rev-parse", &format!("{before}^{{tree}}")]).await?;
                    let side = git::commit_tree(project, (&fix.before, &before, &tree), &landing, date).await?;
                    let git::Merged::Clean(tree) = git::merge_of(project, &side, &fix.after).await? else {
                        break;
                    };
                    fix.before = before.clone();
                    fix.after = git::commit_tree(project, (&before, &fix.after, &tree), &landing, date).await?;
                    tree
                };
                before = git::commit_tree(project, (&last, &fix.after, &tree), &landing, date).await?;
                kept.push(fix);
            }
            parts.mends = kept;
        }
        parts.tip = before.clone();
        let (result, mut report) = if let Some(why) = &parts.gave_up {
            ("yes", format!("Gave up batch {}. {why}", batch.number))
        } else if let Some(conflict) = conflict {
            ("no", conflict)
        } else if parts.steps.is_empty() {
            ("yes", "No works remain.".into())
        } else {
            ("complete", format!("Batch {} on {base} at {before}", batch.number))
        };
        for fix in &parts.mends {
            report.push_str(&format!("\n{}..{} {}", fix.before, fix.after, fix.why));
        }
        if parts.bounded() {
            report.push_str("\nFour mends without a pass. Leave out the failing works or give up.");
        }
        if result != "yes" {
            git::start(project, branch.place, &before, &base, ()).await?;
            git::git(Git::Change, &branch.place.dir, &["reset", "--hard", &before]).await?;
        }
        Ok(done(vec![
            put(&block(0)?, mq::encode(&batch), None),
            put(&block(1)?, report, Some(result)),
            put(&block(2)?, mq::encode(&parts), None),
            put(&block(3)?, description.join("\n\n"), None),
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
        if parts.conflict.is_some() || parts.steps.is_empty() {
            return Err(Failed::refused("Incomplete assembly"));
        }
        let entries = manifest(&batch, &parts, branch);
        let publication = std::sync::OnceLock::new();
        let mut manifest = Manifest::new(&batch.base, &entries)?;
        manifest.publication = Some(&publication);
        let asking = Asking::Round(round.run, round.number);
        let block = mq::output(&round.flow, "whole").ok_or("Missing check result")?;
        let policy = self.protecting.get();
        let checked = async {
            let faults = crate::tree::unformed_on(
                branch.place,
                &batch.base,
                &parts.tip,
                &policy.tree,
                &self.words.tree,
                &parts.tip,
            )
            .await?;
            if !faults.is_empty() {
                return Ok(Some(crate::host::Verdict {
                    failed: Some(faults.join("\n")),
                    ..Default::default()
                }));
            }
            if let Some(why) = forbidden_mend(branch.place, &parts, &policy).await? {
                return Ok(Some(crate::host::Verdict {
                    failed: Some(why),
                    ..Default::default()
                }));
            }
            stop.set_check_source(&batch.base);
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
        let mut lines = vec![parts.tip];
        lines.extend(verdict.by);
        lines.extend(verdict.notes);
        let choice = if verdict.failed.is_some() || verdict.held.is_some() {
            "no"
        } else if parts.mends.is_empty() {
            "yes"
        } else {
            "review"
        };
        lines.extend(verdict.failed);
        lines.extend(verdict.held);
        Ok(Done::HandsIn(Box::new(Came {
            said: Box::new(Said {
                observations: verdict.observations.into_iter().map(Into::into).collect(),
                ..Default::default()
            }),
            ..Came::hands_in(vec![
                put(&block, lines.join("\n"), Some(choice)),
                put(
                    &mq::field(&round.flow, "whole", 1).ok_or("Missing publication")?,
                    // default: a local check has no hosted runs to publish.
                    publication.into_inner().unwrap_or_default(),
                    None,
                ),
            ])
        })))
    }
}

async fn forbidden_mend(place: &git::Place, parts: &Parts, policy: &Protecting) -> Result<Option<String>, Failed> {
    for fix in parts.mends.iter().filter(|m| m.conflict.is_some()) {
        if let Some(reason) =
            crate::agents::forbidden_repair(place, &fix.before, &fix.after, &policy.paths, &policy.expected).await?
        {
            return Ok(Some(reason));
        }
    }
    if parts.repair_base() != parts.tip {
        return Ok(crate::agents::forbidden_repair(
            place,
            parts.repair_base(),
            &parts.tip,
            &policy.paths,
            &policy.expected,
        )
        .await?);
    }
    Ok(None)
}

async fn files_answered(
    place: &git::Place,
    work: &Work,
    policy: &Protecting,
    base: &str,
    head: &str,
) -> Result<bool, Failed> {
    let Some(words) = &policy.words else {
        return Ok(policy.paths.is_empty());
    };
    let mut change = file_changes::change(place, base, head, &policy.paths).await?;
    protected::carry(place, work, words, &mut change).await?;
    Ok(!change
        .files
        .iter()
        .any(|file| protected::never_merges(&policy.temporary, file))
        && protected::held(work, words, &change).is_empty())
}

fn close(round: &Round, batch: &Batch, parts: &Parts, main: &str) -> Result<Done, Failed> {
    let removed = withdrawn(round, batch.number)?;
    let mut lines = vec![format!("Batch {} closed. Main is at {main}.", batch.number)];
    for m in &batch.works {
        let outcome = if let Some(why) = removed.reasons.get(&m.work) {
            format!("withdrawn. {why}")
        } else if let Some(why) = parts.omitted.get(&m.work) {
            format!("sent back. {why}")
        } else if let Some(why) = &parts.gave_up {
            format!("back in mq. {why}")
        } else {
            let step = parts.steps.iter().find(|s| s.member == *m).ok_or("Missing landing")?;
            format!("on main at {}", step.commit)
        };
        lines.push(format!("{} {outcome}", WorkNumber(m.work)));
    }
    let closed = mq::output(&round.flow, "land").ok_or("Missing close record")?;
    Ok(done(vec![put(&closed, lines.join("\n"), None)]))
}

impl<H: Host> Inner<H> {
    pub(super) async fn land(
        &self,
        round: &Round,
        branch: &Branch<'_>,
        teller: &Teller,
        stop: &mut Stop,
    ) -> Result<Done, Failed> {
        use mq::Landing::{Landed, Recall, Released, Reserve};
        let (flow, work) = (&round.flow, &round.kept);
        let batch = mq::open(flow, work)?.ok_or("No open batch")?;
        let p = mq::parts(flow, work)?.ok_or("Missing assembly")?;
        let host = self.host.as_ref();
        let _guard = working_in(&self.repository, stop).await;
        let now = host.main().await?;
        let status = mq::reservation(flow, work);
        if p.gave_up.is_some() || p.steps.is_empty() {
            return close(round, &batch, &p, &now);
        }
        let finish = async |main: String| {
            drop(_guard);
            let promote = async {
                let publication = mq::field(flow, "whole", 1).ok_or("Missing publication")?;
                let text = mq::text(work, &publication)?;
                host.promote_batch(round.work, &p.tip, &text).await
            };
            if main == p.tip
                && let Err(why) = promote.await
            {
                teller.work_observation(format!("Could not promote the batch build for {}", round.work), why);
            }
            close(round, &batch, &p, &main)
        };
        if status.as_deref() == Some("landed") {
            return finish(now).await;
        }
        let sent = status.as_deref() == Some("reserved");
        let tip = &p.tip;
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
        let beneath = manifest(&batch, &p, branch).len() - 1;
        match git::standing_on(&self.project.repo, &now, tip, beneath).await? {
            git::Standing::Landed if sent => {
                let main = landed(now).await?;
                return finish(main).await;
            }
            git::Standing::Next if now == batch.base => {}
            _ => {
                if sent && !record(Released).await {
                    return Err(Failed::passing("Cannot release the batch."));
                }
                return moved(&now);
            }
        }
        let policy = self.protecting.get();
        // A changed file policy can invalidate a resolution after the check. Give
        // that finding to the mender before judging any member's own files.
        if let Some(why) = forbidden_mend(branch.place, &p, &policy).await? {
            if sent && !record(Released).await {
                return Err(Failed::passing("Cannot release the batch."));
            }
            let block = mq::output(flow, "whole").ok_or("Missing check result")?;
            teller.outside_choice(block, why, Some("no".into()));
            return Ok(done(vec![]));
        }
        let mut ready = Vec::new();
        let mut before = &batch.base;
        for (i, s) in p.steps.iter().enumerate() {
            let a = admission(round, &s.member)?;
            let n = WorkNumber(s.member.work);
            let place = git::place(&self.data, &self.tag, n);
            let b = Branch {
                work: n,
                item: ItemNumber(s.member.item),
                title: &a.title,
                about: &a.about,
                place: &place,
                continues: None,
            };
            let member = &round.ahead[&n].1;
            let recall = |why: &str| {
                let why = why.to_string();
                async move {
                    if sent && !record(Released).await {
                        return Err(Failed::passing("Cannot release the batch."));
                    }
                    record(Recall(n, why)).await;
                    Ok(done(vec![]))
                }
            };
            if !files_answered(&place, member, &policy, before, &s.commit).await? {
                return recall("Answer the protected files and remove temporary files.").await;
            }
            before = &s.commit;
            // The batch settles the members together. No report about one pull belongs to the root.
            match host.ready(&b, &s.commit, i, &mut Stop::never()).await {
                Ok(Readied::Ready(r)) if r.head == s.member.head => ready.push(r),
                Err(NotMerged::Moved { main, .. }) => {
                    if sent && !record(Released).await {
                        return Err(Failed::passing("Cannot release the batch."));
                    }
                    return moved(&main);
                }
                Err(NotMerged::Failed(f)) if f.kind != Some(decide::run::Failure::Other) => return Err(f),
                Err(NotMerged::Failed(f)) => return recall(&f.why).await,
                // default: a different pull or head is no longer the reviewed change.
                _ => return recall("The pull request or reviewed head changed.").await,
            }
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
        // reads first parents before doing anything else.
        let pushed = host.land_batch(&ready, &batch.base, tip).await?;
        let now = host.main().await?;
        match git::standing_on(&self.project.repo, &now, tip, beneath).await? {
            git::Standing::Landed => {
                let main = landed(now).await?;
                finish(main).await
            }
            git::Standing::Apart => {
                if !record(Released).await {
                    return Err(Failed::passing("Cannot release the batch."));
                }
                moved(&now)
            }
            git::Standing::Next => {
                let crate::host::Pushed::Refused(why) = pushed else {
                    return Err(Failed::passing("Main has not shown the push yet."));
                };
                if !record(Released).await {
                    return Err(Failed::passing("Cannot release the batch."));
                }
                Err(Failed::refused(why))
            }
        }
    }
}
