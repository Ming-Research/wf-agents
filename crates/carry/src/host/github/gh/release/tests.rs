//! The copies kept as assets of a release with `gh`: what it is asked, with what limit, and that no call can hang.

use super::*;

/// The limit of an upload is the runner's limit and the time the file takes at the lowest rate.
#[test]
fn the_limit_of_an_upload_is_the_runners_and_the_time_the_file_takes_at_the_lowest_rate() {
    let floor = Duration::from_secs(120);
    assert_eq!(GhOffsite::upload_limit(floor, 0), floor);
    assert_eq!(
        GhOffsite::upload_limit(floor, 100 * UPLOAD_RATE),
        Duration::from_secs(220)
    );
    // A copy of 200 MB is bounded under an hour at the rate, so that a call that hangs is ended.
    let big = GhOffsite::upload_limit(floor, 200 * 1_000_000);
    assert!(big < Duration::from_secs(3600), "{big:?}");
    assert!(big > Duration::from_secs(3000), "{big:?}");
}

#[cfg(unix)]
mod stand_in {
    use std::os::unix::fs::PermissionsExt;

    use tempfile::TempDir;

    use super::*;

    /// A `gh` that keeps one release in a directory: it is not there until made, and is not made again where it is, as
    /// GitHub refuses a second release of one tag; it answers what GitHub does of the repository, it logs each call and
    /// the token it was given, and it fails every call while the file `down` is there, fails to view the release while
    /// the file `unseen` is, and hangs on every call while the file `hang` is.
    const GH: &str = r#"#!/bin/sh
d='DIR'
echo "$*" >> "$d/calls"
echo "$GH_TOKEN" > "$d/token"
if [ -f "$d/down" ]; then echo "network is down" >&2; exit 1; fi
if [ -f "$d/hang" ]; then exec sleep 30; fi
case "$1 $2" in
"api --include")
  if [ -f "$d/public" ]; then body='{"private":false}'; else body='{"private":true}'; fi
  printf 'HTTP/2.0 200 OK\r\n\r\n%s' "$body" ;;
"release view")
  if [ -f "$d/unseen" ]; then echo "could not view the release" >&2; exit 1; fi
  if [ ! -f "$d/release" ]; then echo "release not found" >&2; exit 1; fi
  case "$*" in *assets*) cat "$d/assets" ;; esac ;;
"release create")
  if [ -f "$d/release" ]; then echo "a release with the same tag name already exists" >&2; exit 1; fi
  touch "$d/release"; : > "$d/assets" ;;
"release upload") basename "$4" >> "$d/assets" ;;
"release delete-asset") grep -v -x "$4" "$d/assets" > "$d/assets.new"; mv "$d/assets.new" "$d/assets" ;;
*) echo "unexpected: $*" >&2; exit 2 ;;
esac
"#;

    fn place() -> (TempDir, GhOffsite) {
        let dir = tempfile::tempdir().expect("a directory");
        let script = dir.path().join("gh");
        std::fs::write(&script, GH.replace("DIR", &dir.path().display().to_string())).expect("written");
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("made runnable");
        let config = dir.path().join("config");
        let token = Credential::Given("the-token".to_string());
        let place = GhOffsite::with(&script.display().to_string(), "owner/name", token, &config);
        (dir, place)
    }

    fn calls(dir: &TempDir) -> Vec<String> {
        std::fs::read_to_string(dir.path().join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    // The first upload to a place with no release made yet works, and a listing that fails for a real reason is an
    // error, never an empty place.
    #[tokio::test]
    async fn the_first_upload_to_a_place_with_no_release_works_and_a_failing_listing_is_no_empty_place() {
        let (dir, place) = place();
        std::fs::write(dir.path().join("down"), "").expect("written");
        assert!(
            place.list().await.is_err(),
            "a place that cannot be reached is no empty place"
        );
        std::fs::remove_file(dir.path().join("down")).expect("removed");
        assert_eq!(place.list().await, Ok(vec![]), "no release is an empty place");
        let copy = dir.path().join("store-0000000000001.sqlite.gz");
        std::fs::write(&copy, "copy").expect("written");
        place.upload(&copy).await.expect("the first upload");
        assert_eq!(
            place.list().await,
            Ok(vec!["store-0000000000001.sqlite.gz".to_string()])
        );
        place.remove("store-0000000000001.sqlite.gz").await.expect("removed");
        assert_eq!(place.list().await, Ok(vec![]));
    }

    // A listing starts `gh` once where the release is there, the listing being the look at it, and twice where it is
    // not, the second making it. A few milliseconds.
    #[tokio::test]
    async fn a_listing_starts_gh_once_where_the_release_is_there_and_twice_where_it_is_made() {
        let (dir, place) = place();
        assert_eq!(place.list().await, Ok(vec![]));
        assert_eq!(calls(&dir).len(), 2, "{:?}", calls(&dir));
        assert_eq!(place.list().await, Ok(vec![]));
        assert_eq!(calls(&dir).len(), 3, "{:?}", calls(&dir));
    }

    // A listing that fails while the release is there is an error, never an empty place: the release cannot be made
    // again, and both failures are said. Fails where a listing that cannot view the release is taken as no release.
    // A few milliseconds.
    #[tokio::test]
    async fn a_listing_that_fails_while_the_release_is_there_is_an_error_and_no_empty_place() {
        let (dir, place) = place();
        assert_eq!(place.list().await, Ok(vec![]), "no release is made and is empty");
        std::fs::write(dir.path().join("unseen"), "").expect("written");
        let failed = place.list().await.expect_err("a listing that fails");
        assert!(failed.contains("could not view the release"), "{failed}");
        assert!(failed.contains("already exists"), "{failed}");
    }

    // What `gh` is asked names the release, the repository and the file, and the token is in its environment alone.
    #[tokio::test]
    async fn what_gh_is_asked_names_the_release_the_repository_and_the_file_and_the_token_is_not_among_it() {
        let (dir, place) = place();
        let copy = dir.path().join("store-0000000000002.sqlite.gz");
        std::fs::write(&copy, "copy").expect("written");
        assert_eq!(place.private().await, Ok(true));
        place.upload(&copy).await.expect("uploaded");
        place.list().await.expect("listed");
        place.remove("store-0000000000002.sqlite.gz").await.expect("removed");
        let calls = calls(&dir);
        let upload = format!(
            "release upload database-backups {} --repo owner/name --clobber",
            copy.display()
        );
        assert!(calls.contains(&upload), "{calls:?}");
        assert!(
            calls.iter().any(|call| call == "release view database-backups --repo owner/name --json assets --jq .assets[].name"),
            "{calls:?}"
        );
        assert!(
            calls.iter().any(|call| call
                == "release delete-asset database-backups store-0000000000002.sqlite.gz --repo owner/name --yes"),
            "{calls:?}"
        );
        assert!(
            calls
                .iter()
                .any(|c| c.starts_with("api --include") && c.contains("repos/owner/name")),
            "{calls:?}"
        );
        assert!(
            calls.iter().all(|c| !c.contains("the-token")),
            "the token is in no argument: {calls:?}"
        );
        let token = std::fs::read_to_string(dir.path().join("token")).expect("the token was given");
        assert_eq!(token.trim(), "the-token");
    }

    // A repository made public is said so, and each call asks.
    #[tokio::test]
    async fn a_repository_that_is_not_private_is_said_not_to_be() {
        let (dir, place) = place();
        assert_eq!(place.private().await, Ok(true));
        std::fs::write(dir.path().join("public"), "").expect("written");
        assert_eq!(place.private().await, Ok(false));
    }

    // Every call ends: one that never does is stopped within its limit and is an error, so it holds nothing. The
    // runtime's clock is stopped, and moves on to the limit as soon as the call has nothing else to do: the limit
    // passes at once, and a call without one would wait out the stand-in's half a minute and fail.
    #[tokio::test(start_paused = true)]
    async fn a_call_that_never_ends_is_stopped_within_its_limit_and_is_an_error() {
        let (dir, place) = place();
        let place = place.within(Duration::from_millis(300));
        std::fs::write(dir.path().join("hang"), "").expect("written");
        let copy = dir.path().join("store-0000000000003.sqlite.gz");
        std::fs::write(&copy, "copy").expect("written");
        let began = std::time::Instant::now();
        for stopped in [
            place.upload(&copy).await.expect_err("an upload that hangs is stopped"),
            place.list().await.expect_err("a listing that hangs is stopped"),
            place.remove("x").await.expect_err("a removal that hangs is stopped"),
            place.private().await.expect_err("a question that hangs is stopped"),
        ] {
            assert!(stopped.contains("did not end"), "{stopped}");
        }
        assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
    }

    /// Runs git in the directory, with an identity of the test's and none of the machine's configuration.
    #[allow(clippy::disallowed_methods, reason = "the test starts programs of its own")]
    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .current_dir(dir)
            .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).expect("text")
    }

    /// A clone with a main, a work's branch and a kept head, and an empty bare repository the copies go to.
    fn repos(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
        let (clone, bare) = (dir.join("clone"), dir.join("kept.git"));
        git(dir, &["init", "-q", "-b", "main", "clone"]);
        git(&clone, &["commit", "-q", "--allow-empty", "-m", "start"]);
        git(&clone, &["branch", "work-1-a"]);
        git(&clone, &["update-ref", "refs/wf-agents/kept/1", "HEAD"]);
        git(dir, &["init", "-q", "--bare", "kept.git"]);
        (clone, bare)
    }

    fn refs(bare: &Path) -> Vec<String> {
        git(bare, &["for-each-ref", "--format=%(refname)"])
            .lines()
            .map(str::to_string)
            .collect()
    }

    // The works' branches and kept heads of each clone arrive under `refs/kept/<project>/`, main does not, a branch
    // deleted in the clone stays, and a project that cannot be pushed is named while the others are pushed. A name no
    // ref may hold is written so that it is one. Fails where a push deletes, or one project's failure stops the rest.
    // Reference: git's refs of the destination. A second.
    #[tokio::test]
    async fn the_works_branches_are_kept_under_refs_kept_and_stay_when_deleted_and_each_project_is_tried() {
        let (dir, place) = place();
        let (clone, bare) = repos(dir.path());
        let url = bare.display().to_string();
        let place = place.keeping(vec![("a b".to_string(), clone.clone())], &url);
        place.keep_works().await.expect("pushed");
        let kept = [
            "refs/kept/a=20b/heads/work-1-a".to_string(),
            "refs/kept/a=20b/wf-agents/kept/1".to_string(),
        ];
        assert_eq!(refs(&bare), kept);
        git(&clone, &["branch", "-q", "-D", "work-1-a"]);
        git(&clone, &["update-ref", "-d", "refs/wf-agents/kept/1"]);
        git(&clone, &["branch", "work-2-b"]);
        let gone = dir.path().join("gone");
        let place = place.keeping(vec![("gone".to_string(), gone), ("a b".to_string(), clone)], &url);
        let why = place.keep_works().await.expect_err("one project cannot be pushed");
        assert!(why.contains("project gone") && !why.contains("project a b"), "{why}");
        let mut all = kept.to_vec();
        all.push("refs/kept/a=20b/heads/work-2-b".to_string());
        all.sort();
        assert_eq!(refs(&bare), all);
    }

    // A clone whose configuration could send the token elsewhere is not pushed, and a step of the copies to a public
    // place pushes nothing. Fails where the push is made before either check. A second.
    #[tokio::test]
    async fn nothing_is_pushed_to_a_public_place_or_from_a_clone_that_rewrites_addresses() {
        let (dir, place) = place();
        let (clone, bare) = repos(dir.path());
        let url = bare.display().to_string();
        let place = place.keeping(vec![("a".to_string(), clone.clone())], &url);
        git(
            &clone,
            &[
                "config",
                "url.https://elsewhere.example/.insteadOf",
                "https://github.com/",
            ],
        );
        let why = place.keep_works().await.expect_err("refused");
        assert!(why.contains("insteadof"), "{why}");
        git(
            &clone,
            &["config", "--unset", "url.https://elsewhere.example/.insteadOf"],
        );
        std::fs::write(dir.path().join("public"), "").expect("written");
        let store = dir.path().join("store.sqlite");
        let _open = store::Store::open(&store).expect("the store opens");
        let copies = dir.path().join("backups");
        let ground = backup::Disk::open(&store, &copies).expect("the records open");
        let plan = backup::Plan {
            store,
            dir: copies,
            keep: 1,
            offsite: Some(place),
        };
        let out = backup::step(work::Time(1_700_000_000_000), &ground, &plan).await;
        assert_eq!(out.failed.map(|f| f.0), Some("private".to_string()));
        assert!(refs(&bare).is_empty());
    }

    // A work whose branch is lost with its clone has it made again under the same name, which is the work's number and
    // the installation's, at main's head: the commits kept of it stay in the place off the machine all the same. Fails
    // where the next step's push puts the new branch over the kept one, which leaves the work's commits on no ref.
    // Reference: git's refs of the destination. A second.
    #[tokio::test]
    async fn the_commits_kept_of_a_branch_stay_when_a_branch_of_its_name_is_made_again() {
        let (dir, place) = place();
        let (clone, bare) = repos(dir.path());
        git(&clone, &["checkout", "-q", "work-1-a"]);
        git(&clone, &["commit", "-q", "--allow-empty", "-m", "the work"]);
        git(&clone, &["checkout", "-q", "main"]);
        let work = git(&clone, &["rev-parse", "work-1-a"]).trim().to_string();
        let place = place.keeping(vec![("a".to_string(), clone.clone())], &bare.display().to_string());
        place.keep_works().await.expect("pushed");
        git(&clone, &["branch", "-q", "-f", "work-1-a", "main"]);
        // The new branch goes beside the kept one, and the step does not fail, which nothing could mend.
        place.keep_works().await.expect("pushed beside");
        let holding = git(&bare, &["for-each-ref", "--contains", &work, "--format=%(refname)"]);
        assert!(!holding.is_empty(), "no ref holds the work's commit any more");
        let again = git(&clone, &["rev-parse", "work-1-a"]).trim().to_string();
        let aside = format!("refs/kept/a/aside/heads/work-1-a/{again}");
        assert_eq!(git(&bare, &["rev-parse", &aside]).trim(), again);
    }

    // What the place itself refuses is the step's failure, and a branch made again is kept beside the old one all the
    // same. Fails where a refusal of the place is taken for a branch made again and passed over, where it keeps the new
    // branch from being pushed, or where why it failed names the references that are up to date or every one of many
    // refused. Reference: git's update hook and refs of the destination. A second.
    #[tokio::test]
    async fn a_reference_the_place_refuses_is_a_failure_and_a_branch_made_again_is_still_kept() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, place) = place();
        let (clone, bare) = repos(dir.path());
        git(&clone, &["checkout", "-q", "work-1-a"]);
        git(&clone, &["commit", "-q", "--allow-empty", "-m", "the work"]);
        git(&clone, &["checkout", "-q", "main"]);
        git(&clone, &["branch", "work-3-c"]);
        let place = place.keeping(vec![("a".to_string(), clone.clone())], &bare.display().to_string());
        place.keep_works().await.expect("pushed");
        let hook = bare.join("hooks").join("update");
        std::fs::create_dir_all(bare.join("hooks")).expect("made");
        std::fs::write(&hook, "#!/bin/sh\ncase $1 in */work-2-*) exit 1 ;; esac\n").expect("written");
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).expect("executable");
        git(&clone, &["branch", "-q", "-f", "work-1-a", "main"]);
        for n in 10..22 {
            git(&clone, &["branch", &format!("work-2-{n}")]);
        }
        let why = place.keep_works().await.expect_err("twelve references are refused");
        assert!(why.contains("work-2-10"), "{why}");
        assert!(!why.contains("work-3-c") && !why.contains("work-1-a"), "{why}");
        assert!(!why.contains("work-2-21") && why.contains("more lines"), "{why}");
        let again = git(&clone, &["rev-parse", "work-1-a"]).trim().to_string();
        let aside = format!("refs/kept/a/aside/heads/work-1-a/{again}");
        assert!(refs(&bare).contains(&aside), "{:?}", refs(&bare));
    }
}
