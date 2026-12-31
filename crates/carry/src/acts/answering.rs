//! The host as the act of one round reaches it, which tells the round once the host has answered the act.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use service::{OpenPull, PullMerged, Teller};
use store::Continues;
use tokio::sync::Mutex;

use crate::held::Stop;
use crate::host::{
    Asking, Branch, Completion, EarlierStart, EarlyRun, EarlyStart, Ended, Failed, Found, Host, Landing, Manifest,
    Named, NotMerged, Part, Pushed, Readied, Ready, Verdict,
};

/// The host as the act of one round reaches it. The first of the act's requests that the host answers without an error
/// tells the round that the host answered it ([`Teller::answered`]), as an agent's round tells the first message of the
/// agents' service that is no error: a wait every work shares for the host is over by it while the act is still under
/// way. What is read without asking the host tells nothing, and nor does a verdict or a run of the tests that was
/// stopped.
pub(crate) struct Answering<H> {
    host: Arc<H>,
    teller: Teller,
    told: AtomicBool,
}

impl<H> Answering<H> {
    /// The host as the act of the round `teller` tells of reaches it.
    pub(crate) fn new(host: Arc<H>, teller: Teller) -> Self {
        Answering {
            host,
            teller,
            told: AtomicBool::new(false),
        }
    }

    /// Tells the round that the host answered it, where it did and the round was not told so already.
    fn tell(&self, answered: bool) {
        if answered && !self.told.swap(true, Ordering::Relaxed) {
            self.teller.answered();
        }
    }
}

impl<H: Host> Host for Answering<H> {
    type CheckSettings = H::CheckSettings;

    fn check_settings(&self) -> Self::CheckSettings {
        self.host.check_settings()
    }

    fn recovers_check_dispatches(&self) -> bool {
        self.host.recovers_check_dispatches()
    }

    async fn main(&self) -> Result<String, String> {
        let main = self.host.main().await;
        self.tell(main.is_ok());
        main
    }

    async fn landing(&self, branch: &Branch<'_>, main: &str, head: &str, stop: &mut Stop) -> Result<Landing, Failed> {
        let landing = self.host.landing(branch, main, head, stop).await;
        self.tell(landing.is_ok());
        landing
    }

    async fn judge(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        part: &Part,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        let verdict = (self.host)
            .judge(branch, manifest, settings, part, asking, repository, stop)
            .await;
        self.tell(matches!(verdict, Ok(Some(_))));
        verdict
    }

    fn merges_head(&self) -> Result<bool, Failed> {
        self.host.merges_head()
    }

    async fn run_ahead(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        stop: &Stop,
    ) -> Result<EarlyStart, Failed> {
        let started = self.host.run_ahead(branch, manifest, settings, stop).await;
        self.tell(matches!(&started, Ok(started) if !started.runs.is_empty()));
        started
    }

    async fn run_earlier(
        &self,
        branch: &Branch<'_>,
        commits: &[Manifest<'_>],
        settings: &Self::CheckSettings,
        asking: Asking,
        stop: &Stop,
    ) -> EarlierStart {
        let started = self.host.run_earlier(branch, commits, settings, asking, stop).await;
        self.tell(started.pushed && started.failed.is_empty());
        started
    }

    async fn start_prefix_completion(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        asking: Asking,
        lot: &work::PrefixCompletion,
        stop: &Stop,
    ) -> Vec<String> {
        self.host
            .start_prefix_completion(branch, manifest, asking, lot, stop)
            .await
    }

    async fn drop_prefix_branch(&self, branch: &str) {
        self.host.drop_prefix_branch(branch).await
    }

    async fn cancel_ahead(&self, runs: &[EarlyRun], just_asked: bool, stop: &Stop) -> Result<(), Failed> {
        self.host.cancel_ahead(runs, just_asked, stop).await
    }

    fn judges_together(&self) -> bool {
        self.host.judges_together()
    }

    fn follows_runs(&self) -> bool {
        self.host.follows_runs()
    }

    async fn let_go(&self, branch: &Branch<'_>, place: usize, asking: Asking, stop: &Stop) {
        self.host.let_go(branch, place, asking, stop).await;
    }

    async fn verdict(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<Verdict>, Failed> {
        let verdict = (self.host)
            .verdict(branch, manifest, settings, asking, repository, stop)
            .await;
        self.tell(matches!(verdict, Ok(Some(_))));
        verdict
    }

    async fn complete(
        &self,
        branch: &Branch<'_>,
        manifest: Manifest<'_>,
        settings: &Self::CheckSettings,
        found: Found<'_>,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Completion, Failed> {
        let completion = (self.host)
            .complete(branch, manifest, settings, found, asking, repository, stop)
            .await;
        self.tell(matches!(completion, Ok(Completion::Judged(_))));
        completion
    }

    async fn merge(&self, branch: &Branch<'_>, checked: Option<&str>, stop: &mut Stop) -> Result<String, NotMerged> {
        let merged = self.host.merge(branch, checked, stop).await;
        self.tell(merged.is_ok());
        merged
    }

    async fn ready(
        &self,
        branch: &Branch<'_>,
        checked: &str,
        beneath: usize,
        stop: &mut Stop,
    ) -> Result<Readied, NotMerged> {
        let readied = self.host.ready(branch, checked, beneath, stop).await;
        self.tell(readied.is_ok());
        readied
    }

    async fn land(&self, lot: &[Ready]) -> Result<Pushed, Failed> {
        let pushed = self.host.land(lot).await;
        self.tell(pushed.is_ok());
        pushed
    }

    async fn land_batch(&self, branch: &Branch<'_>, base: &str, tip: &str) -> Result<Pushed, Failed> {
        let pushed = self.host.land_batch(branch, base, tip).await;
        self.tell(pushed.is_ok());
        pushed
    }

    async fn settle(
        &self,
        branch: &Branch<'_>,
        ready: &Ready,
        beneath: usize,
        pushed: &Pushed,
        stop: &mut Stop,
    ) -> Result<String, NotMerged> {
        let settled = self.host.settle(branch, ready, beneath, pushed, stop).await;
        self.tell(settled.is_ok());
        settled
    }

    async fn continued(&self, what: &Continues) -> Result<String, Failed> {
        let continued = self.host.continued(what).await;
        self.tell(continued.is_ok());
        continued
    }

    fn kept_main(&self) -> String {
        self.host.kept_main()
    }

    fn refuse_tests(&self, named: &Named) -> Result<Option<String>, String> {
        self.host.refuse_tests(named)
    }

    async fn reach(
        &self,
        branch: &Branch<'_>,
        commit: &str,
        workflows: &[String],
        asking: Asking,
        stop: &Stop,
    ) -> Result<Option<Verdict>, Failed> {
        let judged = self.host.reach(branch, commit, workflows, asking, stop).await;
        self.tell(matches!(judged, Ok(Some(_))));
        judged
    }

    async fn run_tests(
        &self,
        branch: &Branch<'_>,
        named: &Named,
        asking: Asking,
        repository: &Mutex<()>,
        stop: &mut Stop,
    ) -> Result<Option<String>, Failed> {
        let ran = self.host.run_tests(branch, named, asking, repository, stop).await;
        self.tell(matches!(ran, Ok(Some(_))));
        ran
    }

    async fn remove_builds(&self, work: store::WorkNumber) {
        self.host.remove_builds(work).await;
    }

    async fn end(&self, branch: &Branch<'_>, how: Ended) -> Result<(), String> {
        let ended = self.host.end(branch, how).await;
        self.tell(ended.is_ok());
        ended
    }

    async fn reopen(&self, branch: &Branch<'_>) -> Result<(), String> {
        let reopened = self.host.reopen(branch).await;
        self.tell(reopened.is_ok());
        reopened
    }

    fn checkout_left(&self) -> Option<store::CheckoutLeft> {
        self.host.checkout_left()
    }

    fn pull_at(&self, number: u64) -> Option<String> {
        self.host.pull_at(number)
    }

    async fn main_pulls(
        &self,
        commits: &[String],
    ) -> Result<Option<std::collections::BTreeMap<String, Vec<u64>>>, String> {
        self.host.main_pulls(commits).await
    }

    async fn open_pulls(&self) -> Result<Option<Vec<OpenPull>>, String> {
        let open = self.host.open_pulls().await;
        self.tell(open.is_ok());
        open
    }

    async fn branches(&self) -> Result<Option<Vec<(String, String)>>, String> {
        let branches = self.host.branches().await;
        self.tell(branches.is_ok());
        branches
    }

    async fn close_pull(&self, number: u64, said: &str) -> service::PullClosedSaid {
        let closed = self.host.close_pull(number, said).await;
        self.tell(closed.is_ok());
        closed
    }

    async fn pull_merged(&self, number: u64) -> Result<PullMerged, Failed> {
        let said = self.host.pull_merged(number).await;
        self.tell(said.is_ok());
        said
    }
}
