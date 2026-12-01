//! An agent's command line is not given the owner's login of `gh`: the environment a start of the program is given
//! (`carry::cli::environment`) holds the engine's own empty home, so the login under the owner's home is not found
//! by `gh`, however the command is written, since every way of writing it is given the one environment.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use service::Token;

const LOGIN: &str = "gho_theOwnersOwnLoginForTheTest";

/// A home that holds a login of `gh` stored in its configuration file, as the owner's does under his home.
fn owner_home(dir: &Path) -> std::path::PathBuf {
    let home = dir.join("owner");
    let config = home.join(".config/gh");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("hosts.yml"),
        format!("github.com:\n    oauth_token: {LOGIN}\n    user: the-owner\n    git_protocol: https\n"),
    )
    .unwrap();
    home
}

/// What `gh auth token` says in this environment, and whether it succeeded: its output and its status.
fn token_in(env: Vec<(String, String)>) -> (String, bool) {
    let out = Command::new("gh")
        .args(["auth", "token", "--hostname", "github.com"])
        .env_clear()
        .envs(env)
        .output()
        .expect("`gh` is on the PATH of the machine that runs the tests");
    (
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
        out.status.success(),
    )
}

// What shows the change: the same real `gh`, asked for the login under the owner's home, gives it where it is given
// the owner's home, as the agents' program was, and does not where it is given the environment of a start of the
// program, whose engine's own HOME is that owner's. Fails where the environment copies the engine's `HOME`. A tenth of
// a second.
#[test]
fn gh_finds_no_login_in_the_environment_an_agents_program_is_given() {
    let dir = tempfile::tempdir().expect("a directory");
    let owner = owner_home(dir.path());
    let path = ("PATH".to_string(), std::env::var("PATH").unwrap_or_default());
    // The reference: with the owner's home the login is found, so the test would see it if it were given.
    let with_home = vec![path.clone(), ("HOME".to_string(), owner.display().to_string())];
    assert_eq!(
        token_in(with_home),
        (LOGIN.to_string(), true),
        "the login is there to be found"
    );
    let settings =
        carry::Settings::read(include_str!("../../install.sample.toml"), &crate::programs()).expect("the sample reads");
    let data = dir.path().join("data");
    std::fs::create_dir_all(data.join("home")).unwrap();
    let engine = vec![path, ("HOME".to_string(), owner.display().to_string())];
    let given = carry::cli::environment(
        &settings.agents,
        &claude::Claude,
        &data,
        engine,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &Token::new("sk-ant-oat01-secret".to_string()),
    );
    let home = given
        .iter()
        .rev()
        .find(|(name, _)| name == "HOME")
        .map(|(_, v)| v.as_str());
    assert_eq!(home, Some(data.join("home").to_str().unwrap()), "the engine's own home");
    let (said, found) = token_in(given);
    assert!(!found, "gh gave a login: {said}");
    assert!(!said.contains(LOGIN), "{said}");
}
