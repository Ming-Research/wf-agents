//! What the engine reads of a work's branch as data of the work, in one step for each: the design tree (`crate::tree`)
//! and the work's head (`crate::head`), each the block of its source, read at the work's branch and not at what its
//! worktree has checked out; of a work that follows main, which has no branch, at the commit its directory holds
//! ([`read_at`]). A version is written only where what is read differs from the latest. The step is taken
//! as the branch takes main in for a run, at the end of each round of the work, by the check before it judges and by
//! the merge before it merges (decision a-version-read-at-a-rounds-end-is-that-rounds): read at the end of an agent's
//! round on a line that may change the work, a version is what the round committed, which its run hands in; read
//! anywhere else, it is no round's doing and is written from outside, put into the round where the round's own act
//! read it, as taking main in. A round that failed hands in nothing: what it committed is read at the end of the round
//! that takes it up. A new version of the head is kept under a reference of the engine's own as it is read
//! (`crate::head::keep`). A round that asks for calls hands in none of what it committed, so while a cell that may
//! change the work waits for the results of its calls, what the branch holds beyond the records, the head and the design
//! tree alike, is that cell's: no read takes it, whatever line or act reads, but the one that hands it in, the run
//! entered for those results (decision a-version-read-at-a-rounds-end-is-that-rounds).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use decide::{BlockId, Cause, RunId, Seq};
use engine::Came;
use flow::{Compiled, InputKind};
use service::Teller;
use work::{Handed, Work};

use crate::git::{self, Place};
use crate::reasons::{Lists, Paths};
use crate::settings::{Identity, Project, Shared};
use crate::{head, tree};

/// What a datum of the branch is read with: the directory of the checkout that holds the design tree, the reference
/// that holds main's head as its host last gave it, and the paths whose changes are listed with their reasons
/// ([`crate::reasons`]).
#[derive(Clone, Debug)]
pub(crate) struct Reading {
    pub(crate) tree: String,
    pub(crate) main: String,
    pub(crate) paths: Paths,
    /// Who a commit made to compare with is by, where the branch holds several commits of main ([`head::held`]).
    pub(crate) identity: Shared<Identity>,
}

impl Reading {
    /// What the lists of changed files are compared with: main's head, and who a commit made to compare with is by.
    fn listed_against(&self) -> (&str, Arc<Identity>) {
        (&self.main, self.identity.get())
    }
}

/// A datum the engine reads of the work's branch, by the source that writes its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Datum {
    Tree,
    Head,
}

impl Datum {
    /// The datum of the source; none where the source is not the branch's.
    fn of(source: &str) -> Option<Datum> {
        match source {
            tree::TREE => Some(Datum::Tree),
            head::HEAD => Some(Datum::Head),
            _ => None,
        }
    }

    /// The content of the new version the branch makes of the datum after the latest, which says `last`, where it makes
    /// one, the branch being as `at` read it.
    async fn read(
        self,
        place: &Place,
        at: &At,
        reading: &Reading,
        last: Option<&str>,
    ) -> Result<Option<String>, String> {
        match self {
            Datum::Tree => Ok(tree::read(&at.head, at.tree.as_deref(), last)),
            Datum::Head => head::read(&place.dir, at.head.clone(), &reading.main, last).await,
        }
    }

    /// What changed from the version that says `was` to the one that says `now`, as a round is given it: the files of
    /// the design tree, one to a line; of the head, the command that shows what the work itself changed, `held` being
    /// the main `now` holds, which the round worked out for the head before it asked what changed: a head with none
    /// worked out is an error, not a second look at main. `command` is the words the flows give that command in.
    async fn changed(
        self,
        dir: &Path,
        reading: &Reading,
        (was, now): (&str, &str),
        (held, command): (Option<&str>, &str),
    ) -> Result<String, String> {
        match self {
            Datum::Tree => tree::changed(dir, &reading.tree, was, now).await,
            Datum::Head => {
                let held = held.ok_or_else(|| format!("the main that the head {now} holds was not worked out"))?;
                head::between(dir, &reading.main, (was, now), (held, command), &reading.identity.get()).await
            }
        }
    }
}

/// What one read of the branch finds, in one start of git, for its data: the branch's head, the git tree of all it
/// holds there, and the git tree of the design tree at it, none where it holds none or no datum is of the tree.
struct At {
    head: String,
    branch_tree: Option<String>,
    tree: Option<String>,
}

impl At {
    /// The branch as it stands, or the work's directory where `at` names the commit it holds ([`read_at`]), asked of
    /// git once for every datum `kept` reads.
    async fn read(place: &Place, at: &str, reading: &Reading, kept: &[Kept]) -> Result<At, String> {
        let mut names = vec![format!("{at}^{{commit}}"), format!("{at}^{{tree}}")];
        let of_tree = kept.iter().any(|k| k.datum == Datum::Tree);
        if of_tree {
            names.push(tree::at_head(at, &reading.tree));
        }
        let mut found = git::objects(&place.dir, &names).await?.into_iter();
        let head =
            (found.next().flatten()).ok_or_else(|| format!("{at} in {} names no commit", place.dir.display()))?;
        Ok(At {
            head,
            branch_tree: found.next().flatten(),
            tree: found.next().flatten(),
        })
    }
}

/// A block of the branch's data, with what its latest version says.
#[derive(Clone, Debug)]
struct Kept {
    block: BlockId,
    datum: Datum,
    last: Option<String>,
}

/// What reads the work's branch for the blocks of its data, and says what it finds.
pub(crate) struct Looking {
    reading: Reading,
    kept: Vec<Kept>,
    /// The lists of the changed files with their reasons, compared wherever the head is read.
    lists: Lists,
    /// Whether a cell that may change the work waits for the results of calls, other than those the round's own run was
    /// entered for: what the branch holds beyond the records is that cell's to hand in, and this round reads none of it.
    awaiting: bool,
    /// Whether any cell that may change the work waits for the results of calls, the round's own run being entered for
    /// them included: a read that writes from outside takes none of the branch's data then, since what it holds beyond
    /// the records is that cell's, which the run entered for the results hands in as it ends.
    held: bool,
    /// Whether the work follows main and has no branch ([`follows_main`]): its data are read at the commit its
    /// directory holds.
    follows: bool,
    /// The git tree of the branch as the latest read found it; none before a read and where one read nothing. At the
    /// end of a round of a line that may change the work, that read is the one that hands in ([`Self::handed_in`]).
    branch_tree: Option<String>,
}

impl Looking {
    /// The look for the work as it is kept, each block of the flow that the branch's data are written into holding what
    /// its latest version says; none where the flow has no such block. `run` is the run the look is for, none where an
    /// act of no run's looks. Whether a cell waits for results is worked out from the records the look is made with and
    /// holds until the round ends: a work has one round under way at a time (`decide::decide_in`), so no cell comes to
    /// wait for results, or stops waiting, while another's round runs.
    pub(crate) fn of(flow: &Compiled, work: &Work, reading: Reading, run: Option<RunId>) -> Looking {
        let kept = (flow.blocks.iter())
            .filter_map(|(block, declared)| {
                let datum = Datum::of(declared.writers.outside.as_deref()?)?;
                let latest = decide::latest_version(&work.records, block, None);
                // A version that cannot be read is compared with nothing, and so written anew.
                let last = latest
                    // default: a version that cannot be read is compared with nothing, so it is written anew.
                    .and_then(|at| work.content(block, at).ok().flatten())
                    .map(|c| c.to_string());
                Some(Kept {
                    block: block.clone(),
                    datum,
                    last,
                })
            })
            .collect();
        // The cell the run was entered to get the results of its calls for: the results are back, and the run hands in
        // what its cell committed as it ends.
        let entered_for_results = run
            .and_then(|run| work.records.started_of(run))
            .filter(|s| s.because.iter().any(|c| matches!(c, Cause::Results { .. })))
            .map(|s| &s.cell);
        let waiting: Vec<_> = (decide::owed(&flow.flow, &work.records).into_keys())
            .filter(|cell| flow.cells.iter().any(|c| &c.id == cell && !c.reads_only))
            .collect();
        let awaiting = waiting.iter().any(|cell| Some(cell) != entered_for_results);
        let lists = Lists::of(flow, work, reading.paths.clone());
        Looking {
            reading,
            kept,
            lists,
            awaiting,
            held: !waiting.is_empty(),
            follows: follows_main(flow),
            branch_tree: None,
        }
    }

    /// Reads the work's branch, and gives each block of which it makes a new version with that version's content; the
    /// latest of each is then what was read. Where one cannot be read, none is taken, and the next look is made against
    /// the last versions there are, so that what this one missed is found by it.
    /// Nothing is read where a cell that may change the work waits for results other than those its own run was entered
    /// for: what the branch holds then is that cell's.
    pub(crate) async fn read(&mut self, place: &Place) -> Result<Vec<(BlockId, String)>, String> {
        self.read_of(place, self.awaiting, true).await
    }

    /// Whether a read of the branch reads anything: one that hands in what the branch holds ([`Self::handed_in`]), or
    /// else one that tells it ([`Self::tell`]).
    pub(crate) fn reads_the_branch(&self, hands_in: bool) -> bool {
        let held = if hands_in { self.awaiting } else { self.held };
        !held && !self.kept.is_empty()
    }

    /// Reads the branch as [`Self::read`] does, but nothing where `held`, and the lists only where `listed`.
    async fn read_of(&mut self, place: &Place, held: bool, listed: bool) -> Result<Vec<(BlockId, String)>, String> {
        if held || self.kept.is_empty() {
            return Ok(Vec::new());
        }
        let (mut new, branch_tree) = self.look(place, &self.kept).await?;
        self.branch_tree = branch_tree;
        for (block, content) in &new {
            // A new head is kept as it is read, so that what the work committed outlives its branch.
            if self.kept.iter().any(|k| &k.block == block && k.datum == Datum::Head) {
                head::keep(place, content).await?;
            }
        }
        if listed {
            let head_new = self.head_in(&new).is_some();
            if let Some(head) = self.head_in(&new).or(self.head()).map(str::to_string) {
                let lists = self
                    .lists
                    .read(place, self.reading.listed_against(), &head, head_new)
                    .await?;
                new.extend(lists);
            }
        }
        for (block, content) in &new {
            if let Some(kept) = self.kept.iter_mut().find(|k| &k.block == block) {
                kept.last = Some(content.clone());
            }
        }
        Ok(new)
    }

    /// What the branch holds new of these blocks of `kept`, as each datum reads it after the last version of its block,
    /// with that version's content: read from git, and taken as nothing.
    /// With them, the git tree of the branch they were read at; none where nothing was looked at.
    async fn look(&self, place: &Place, kept: &[Kept]) -> Result<(Vec<(BlockId, String)>, Option<String>), String> {
        if kept.is_empty() {
            return Ok((Vec::new(), None));
        }
        let at = At::read(place, &read_at(place, self.follows), &self.reading, kept).await?;
        let mut new = Vec::new();
        for kept in kept {
            if let Some(content) = kept.datum.read(place, &at, &self.reading, kept.last.as_deref()).await? {
                new.push((kept.block.clone(), content));
            }
        }
        Ok((new, at.branch_tree))
    }

    /// Whether a cell that may change the work waits for the results of calls, other than those the round's own run was
    /// entered for: the round reads none of the branch, whatever it commits ([`Self::read`]).
    pub(crate) fn awaiting(&self) -> bool {
        self.awaiting
    }

    /// What the branch holds new of these blocks, as the read of [`Self::read`] would take it, which it is not: no
    /// version is made, no head is kept and the latest version of each block stays what it was. Only the blocks of the
    /// branch's data among `blocks` are looked at, git being asked for the design tree only where it is one of them.
    /// For a return that deals with what an act of the engine's reads, which the round may not hand in while another
    /// cell waits for results: whether the branch holds what runs the act is all it asks.
    pub(crate) async fn seen(&self, place: &Place, blocks: &[BlockId]) -> Result<Vec<Handed>, String> {
        let kept: Vec<Kept> = (self.kept.iter())
            .filter(|kept| blocks.contains(&kept.block))
            .cloned()
            .collect();
        let (new, _) = self.look(place, &kept).await?;
        let seen = (new.into_iter())
            .map(|(block, content)| Handed {
                block,
                content,
                matters: true,
                value: None,
            })
            .collect();
        Ok(seen)
    }

    /// Reads the branch, and gives each new version as what the round hands in, which its run writes as it finishes; or
    /// why the branch could not be read, nothing being handed in then. The lists are not read here: what the return
    /// keeps of its files is not yet known ([`Self::lists_handed_in`]).
    pub(crate) async fn handed_in(&mut self, place: &Place) -> Result<Vec<Handed>, String> {
        let new = self.read_of(place, self.awaiting, false).await?;
        let handed = (new.into_iter())
            .map(|(block, content)| Handed {
                block,
                content,
                matters: true,
                value: None,
            })
            .collect();
        Ok(handed)
    }

    /// Adds to what a round hands in the new version of each list, as the head stands with the reasons the return
    /// keeps beside those of the records; nothing where another cell waits for the results of calls, or the return only
    /// asks for calls, since what it hands in then describes no head. Nothing either for a round of a cell that only
    /// reads, which has had the lists told with the branch it read ([`Self::tell`]), so that git is not started for them
    /// a second time.
    pub(crate) async fn lists_handed_in(
        &mut self,
        place: &Place,
        reads_only: bool,
        came: &mut Came,
    ) -> Result<(), String> {
        if reads_only || self.awaiting || !came.asks.is_empty() {
            return Ok(());
        }
        let Some(head) = self.head().map(str::to_string) else {
            return Ok(());
        };
        let of_head = self.kept.iter().find(|k| k.datum == Datum::Head);
        let head_new = of_head.is_some_and(|k| came.read.iter().any(|h| h.block == k.block));
        self.lists.add(&came.expected, &came.protected_reasons);
        for (block, content) in self
            .lists
            .read(place, self.reading.listed_against(), &head, head_new)
            .await?
        {
            came.read.push(Handed {
                block,
                content,
                matters: true,
                value: None,
            });
        }
        Ok(())
    }

    /// Reads the branch, and says each new version to the loop as written from outside while the round is under way:
    /// put into the round where `for_round`, as what the round's own act read, as it took main in. A read that fails is
    /// the error and makes no version. While a cell that may change the work waits for the results of its calls, the
    /// branch is left as it is: what it holds beyond the records is that cell's, not the outside's.
    pub(crate) async fn tell(&mut self, place: &Place, teller: &Teller, for_round: bool) -> Result<(), String> {
        for (block, content) in self.read_of(place, self.held, true).await? {
            if for_round {
                teller.outside_wrote_for_round(block, content);
            } else {
                teller.outside_wrote(block, content);
            }
        }
        Ok(())
    }

    /// Reads the head from the branch, whatever waits for results, for an act that has to leave the reviews what it
    /// found, and where the head is new says it to the loop as written from outside, with the lists of its changed
    /// files: whether it is. Nothing else of the branch is read.
    pub(crate) async fn tell_head(&mut self, place: &Place, teller: &Teller) -> Result<bool, String> {
        self.kept.retain(|k| k.datum == Datum::Head);
        let mut new = self.read_of(place, false, false).await?;
        let Some(head) = self.head_in(&new).map(str::to_string) else {
            return Ok(false);
        };
        new.extend(
            self.lists
                .read(place, self.reading.listed_against(), &head, true)
                .await?,
        );
        for (block, content) in new {
            teller.outside_wrote(block, content);
        }
        Ok(true)
    }

    /// Whether a list of changed files with their reasons, as the look holds it, is one a judge of the check's has not
    /// dealt with, as the flow's graph finds the judges.
    pub(crate) fn unreviewed_lists(&self, flow: &Compiled, work: &Work, check: &decide::CellId) -> bool {
        self.lists.latest().any(|(block, content)| {
            (decide::judges(&flow.flow, &work.records, check, &block).into_iter()).any(|judge| {
                // default: a list the judge dealt with that cannot be read is not known to be this one, so it is
                // judged again.
                let seen = judge.consumed.and_then(|at| work.content(&block, at).ok().flatten());
                seen.is_none_or(|seen| *seen != *content)
            })
        })
    }

    /// The work's head among these new versions, where one of them is of the head.
    pub(crate) fn head_in<'n>(&self, new: &'n [(BlockId, String)]) -> Option<&'n str> {
        let head = self.kept.iter().find(|k| k.datum == Datum::Head)?;
        (new.iter())
            .find(|(block, _)| *block == head.block)
            .map(|(_, content)| content.as_str())
    }

    /// What each block of the branch's data says at its latest version, as the last read left it, where it has one.
    pub(crate) fn latest(&self) -> Vec<(BlockId, String)> {
        (self.kept.iter())
            .filter_map(|kept| Some((kept.block.clone(), kept.last.clone()?)))
            .chain(self.lists.latest())
            .collect()
    }

    /// The look of a flow with no block of the branch's data, which reads nothing.
    #[cfg(test)]
    pub(crate) fn nothing() -> Looking {
        let reading = Reading {
            tree: String::new(),
            main: String::new(),
            paths: Paths::default(),
            identity: Shared::default(),
        };
        Looking {
            reading,
            lists: Lists::default(),
            kept: Vec::new(),
            awaiting: false,
            held: false,
            follows: false,
            branch_tree: None,
        }
    }

    /// The look of a flow whose one block of the branch's data is the work's head, named after its source, whose latest
    /// version says `last`.
    #[cfg(test)]
    pub(crate) fn head_only(reading: Reading, last: Option<&str>) -> Looking {
        let kept = vec![Kept {
            block: BlockId::from(head::HEAD),
            datum: Datum::Head,
            last: last.map(str::to_string),
        }];
        Looking {
            reading,
            lists: Lists::default(),
            kept,
            awaiting: false,
            held: false,
            follows: false,
            branch_tree: None,
        }
    }

    /// The look of a flow whose one block of the branch's data is the work's head, as [`Looking::head_only`], where
    /// another cell that may change the work waits for the results of calls: the round reads none of the branch.
    #[cfg(test)]
    pub(crate) fn head_only_held(reading: Reading) -> Looking {
        Looking {
            awaiting: true,
            held: true,
            ..Looking::head_only(reading, None)
        }
    }

    /// The look of a flow with both blocks of the branch's data, the design tree's and the work's head, named after their
    /// sources, neither with a version yet, as the engineer's flow has them.
    #[cfg(test)]
    pub(crate) fn tree_and_head(reading: Reading) -> Looking {
        let kept = [(tree::TREE, Datum::Tree), (head::HEAD, Datum::Head)]
            .into_iter()
            .map(|(block, datum)| Kept {
                block: BlockId::from(block),
                datum,
                last: None,
            })
            .collect();
        Looking {
            reading,
            lists: Lists::default(),
            kept,
            awaiting: false,
            held: false,
            follows: false,
            branch_tree: None,
        }
    }

    /// The git tree of the branch as the latest read found it.
    pub(crate) fn branch_tree(&self) -> Option<&str> {
        self.branch_tree.as_deref()
    }

    /// What the latest version of the work's head says, as the last read left it: the work's head where a read since
    /// the look began went well; none where the flow has no head, or it has no version, the branch holding no change of
    /// its own.
    pub(crate) fn head(&self) -> Option<&str> {
        (self.kept.iter())
            .find(|k| k.datum == Datum::Head)
            .and_then(|k| k.last.as_deref())
    }
}

/// Whether the work of the flow follows main and has no branch of its own: a line of it follows main, which the check
/// of a flow for the acts holds every agent line of it to ([`crate::follows::faults`]).
pub(crate) fn follows_main(flow: &Compiled) -> bool {
    flow.cells.iter().any(|cell| cell.follows_main)
}

/// The name git reads the work's data at, in the work's directory: the head of its branch, or, of a work that follows
/// main (`follows`), the commit its directory holds, on no branch.
pub(crate) fn read_at(place: &Place, follows: bool) -> String {
    match follows {
        true => "HEAD".to_string(),
        false => place.reference(),
    }
}

/// The blocks of the flow whose versions the engine compares itself, as git compares them: each a source of the work's
/// branch writes (`context::Carried::compared`).
pub fn compared(flow: &Compiled) -> BTreeSet<BlockId> {
    (flow.blocks.iter())
        .filter(|(_, declared)| declared.writers.outside.as_deref().and_then(Datum::of).is_some())
        .map(|(block, _)| block.clone())
        .collect()
}

/// What a round is given from the branch's data that the records do not hold: what changed in them, and the command that
/// shows the whole change of the work's head against main.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Looked {
    /// What changed in each block of the data, by the block and the earlier version it changed from.
    pub(crate) changes: context::Changes,
    /// Of each block of the work's head the cell is given with what changed in it, the command that shows the whole
    /// change from the main its latest version holds to that version.
    pub(crate) against: BTreeMap<BlockId, String>,
}

/// What is given of the branch's data as the round of this number of the run began, as the context manager is given it
/// (`context::Carried`): what changed in the data, and the command for the whole change of the head.
///
/// Of each block of them and version named in `since`, from that version to the latest, what its datum says changed. The
/// versions named are those the round may be told what changed since (`context::needs`), so that git is asked of no
/// other. What the work's head changed is worked out through the merges on the branch, which runs the merge drivers the
/// repository's configuration names: the configuration of `project` is refused before the first such look, and once.
///
/// Of each block of the head that the cell is given in the kind that says what changed, the whole change is the diff
/// from the main the latest version holds to it, that main worked out once for the round, whether or not a change is
/// given: where the round is given one, it is worked out from the same main. Both are said in `command`, the words the
/// flows give the command in (`command` of `agents/message/given.toml`).
pub(crate) async fn changes(
    (flow, work): (&Compiled, &Work),
    (run, number): (RunId, usize),
    (project, place): (&Project, &Place),
    (reading, command): (&Reading, &str),
    since: &BTreeSet<(BlockId, Seq)>,
) -> Result<Looked, String> {
    let dir = &place.dir;
    let mut refused = false;
    let mut looked = Looked::default();
    // The versions as the round began, which the manager reads the records at.
    // default: where the records hold no such round the whole records are used, which `work::sessions::start` defines
    // the same way.
    let began = work::sessions::began_at(work, run, number).unwrap_or_else(|| work.tick());
    let datum_of = |block: &BlockId| {
        let declared = flow.blocks.get(block);
        declared.and_then(|declared| declared.writers.outside.as_deref().and_then(Datum::of))
    };
    // The latest version written before the round began, read through the index kept of the records, with its content.
    let latest_of = |block: &BlockId| {
        let Some(at) = decide::latest_version(&work.records, block, Some(began)) else {
            return Ok::<_, String>(None);
        };
        Ok(work.content(block, at)?.map(|content| (at, content)))
    };
    // The main each such head holds.
    let mut held: BTreeMap<BlockId, String> = BTreeMap::new();
    let cell = (work.records.started_of(run)).and_then(|started| flow.cells.iter().find(|c| c.id == started.cell));
    let told = (cell.into_iter().flat_map(|cell| cell.given.iter())).filter(|g| g.kind == InputKind::LastAndLatest);
    for given in told.filter(|g| datum_of(&g.block) == Some(Datum::Head)) {
        let Some((_, now)) = latest_of(&given.block)? else {
            continue;
        };
        if !refused {
            git::configuration(project, place).await?;
            refused = true;
        }
        let main = head::held(dir, &reading.main, &now, &reading.identity.get()).await?;
        looked
            .against
            .insert(given.block.clone(), head::whole(command, &main, &now));
        held.insert(given.block.clone(), main);
    }
    for (block, version) in since {
        let Some(datum) = datum_of(block) else {
            continue;
        };
        let Some((latest, now)) = latest_of(block)? else {
            continue;
        };
        let Some(was) = work.content(block, *version)? else {
            continue;
        };
        if *version >= latest {
            continue;
        }
        let changed = datum
            .changed(
                dir,
                reading,
                (&*was, &*now),
                (held.get(block).map(String::as_str), command),
            )
            .await?;
        looked.changes.insert((block.clone(), *version), changed);
    }
    Ok(looked)
}

/// The judges' heads the check holds the work to: of each cell that writes a block the check's preconditions read and
/// that the block of the work's head runs, as the flow's graph says, what the version of the head it consumed says;
/// none where it consumed none. None where the flow has no block of the head.
pub(crate) fn reviewed(
    flow: &Compiled,
    work: &Work,
    check: &decide::CellId,
) -> Result<Option<Vec<Option<String>>>, String> {
    let head = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(head::HEAD));
    let Some((block, _)) = head else {
        return Ok(None);
    };
    let judges = decide::judges(&flow.flow, &work.records, check, block);
    let said = |at| Ok::<_, String>(work.content(block, at)?.map(|c| c.to_string()));
    let consumed = judges.into_iter().map(|judge| match judge.consumed {
        Some(at) => said(at),
        None => Ok(None),
    });
    consumed.collect::<Result<_, _>>().map(Some)
}

#[cfg(test)]
mod tests;
