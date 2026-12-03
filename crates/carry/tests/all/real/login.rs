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
    let settings = carry::Settings::read(include_str!("../../../install.sample.toml"), &crate::real::programs())
        .expect("the sample reads");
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
        &carry::account::Credential::Token(Token::new("sk-ant-oat01-secret".to_string())),
    );
    let home = (given.iter().rev())
        .find(|(name, _)| name == "HOME")
        .map(|(_, v)| v.clone());
    let (said, found) = token_in(given);
    assert!(!found, "gh gave a login: {said}");
    assert!(!said.contains(LOGIN), "{said}");
    assert_eq!(home.as_deref(), data.join("home").to_str(), "the engine's own home");
}

/// The environment a start of the program is given, as `carry::cli::environment` builds it from `engine`, with the data
/// directory `data` whose home it gives.
fn given_from(data: &Path, engine: Vec<(String, String)>) -> Vec<(String, String)> {
    let settings = carry::Settings::read(include_str!("../../../install.sample.toml"), &crate::real::programs())
        .expect("the sample reads");
    std::fs::create_dir_all(data.join("home")).unwrap();
    carry::cli::environment(
        &settings.agents,
        &claude::Claude,
        data,
        engine,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &carry::account::Credential::Token(Token::new("sk-ant-oat01-secret".to_string())),
    )
}

// The other ways `gh` is given a login, which `gh help environment` lists: a token in `GH_TOKEN`, `GITHUB_TOKEN` or the
// enterprise pair, and a configuration directory by `GH_CONFIG_DIR` or `XDG_CONFIG_HOME`. The engine's own environment
// may hold any of them (its own `gh` runs with its own), and none of them reaches the program, whatever the settings
// leave unnamed. The reference is the real `gh`: it finds the login in each of them alone, so a variable the engine
// began to copy would be seen. A tenth of a second.
#[test]
fn gh_finds_no_login_by_a_variable_of_the_engines_environment_either() {
    let dir = tempfile::tempdir().expect("a directory");
    let owner = owner_home(dir.path());
    let path = ("PATH".to_string(), std::env::var("PATH").unwrap_or_default());
    let by = [
        ("GH_TOKEN", LOGIN.to_string()),
        ("GITHUB_TOKEN", LOGIN.to_string()),
        ("GH_CONFIG_DIR", owner.join(".config/gh").display().to_string()),
        ("XDG_CONFIG_HOME", owner.join(".config").display().to_string()),
    ];
    // The reference: each, alone with an empty home, gives the login to a real `gh`.
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    for (name, value) in &by {
        let alone = vec![
            path.clone(),
            ("HOME".to_string(), empty.display().to_string()),
            (name.to_string(), value.clone()),
        ];
        assert_eq!(token_in(alone), (LOGIN.to_string(), true), "{name} gives the login");
    }
    // The engine's environment holds all of them, and the owner's home.
    let mut engine = vec![path, ("HOME".to_string(), owner.display().to_string())];
    engine.extend(by.iter().map(|(name, value)| (name.to_string(), value.clone())));
    engine.extend(["GH_ENTERPRISE_TOKEN", "GITHUB_ENTERPRISE_TOKEN"].map(|name| (name.to_string(), LOGIN.to_string())));
    let given = given_from(&dir.path().join("data"), engine);
    for name in [
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "GH_ENTERPRISE_TOKEN",
        "GITHUB_ENTERPRISE_TOKEN",
        "GH_CONFIG_DIR",
        "XDG_CONFIG_HOME",
    ] {
        assert!(!given.iter().any(|(n, _)| n == name), "{name} reached the program");
    }
    let (said, found) = token_in(given);
    assert!(!found, "gh gave a login: {said}");
    assert!(!said.contains(LOGIN), "{said}");
}

// What else lies under the owner's home that a command of the agents' program could use: his git configuration, with
// the identity and the credential helper he set. The reference is `git help config`: the global file is `$HOME/.gitconfig`
// (or `$XDG_CONFIG_HOME/git/config`), so git reads it with the owner's home and reads none with the engine's own empty
// one. Fails where the program is given the owner's `HOME`.
#[test]
fn git_reads_no_global_configuration_of_the_owner_in_the_environment_an_agents_program_is_given() {
    let dir = tempfile::tempdir().expect("a directory");
    let owner = dir.path().join("owner");
    std::fs::create_dir_all(&owner).unwrap();
    std::fs::write(
        owner.join(".gitconfig"),
        "[user]\n\tname = The Owner\n[credential]\n\thelper = store --file=/the/owners/credentials\n",
    )
    .unwrap();
    let path = ("PATH".to_string(), std::env::var("PATH").unwrap_or_default());
    let config = |env: Vec<(String, String)>| {
        let out = Command::new("git")
            .args(["config", "--global", "--list"])
            .env_clear()
            .envs(env)
            .output()
            .expect("`git` is on the PATH of the machine that runs the tests");
        (String::from_utf8_lossy(&out.stdout).to_string(), out.status.success())
    };
    // The reference: with the owner's home git lists what he set.
    let (listed, ok) = config(vec![path.clone(), ("HOME".to_string(), owner.display().to_string())]);
    assert!(
        ok && listed.contains("user.name=The Owner"),
        "his configuration is there to be read: {listed}"
    );
    let given = given_from(
        &dir.path().join("data"),
        vec![path, ("HOME".to_string(), owner.display().to_string())],
    );
    let (listed, _) = config(given);
    assert!(!listed.contains("The Owner"), "git read the owner's identity: {listed}");
    assert!(
        !listed.contains("credentials"),
        "git read the owner's credential helper: {listed}"
    );
}
