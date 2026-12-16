//! The account the agents' program makes its calls under, as the carrier gives it. The owner adds accounts, each a
//! name and a credential: a long-lived token the program makes, kept in the login keychain (by the crate `carry`), or,
//! for a program whose sign-in has no such token, a login directory the engine makes in the data directory
//! ([`LOGINS`]), in which the owner signs the program in and which the program renews the sign-in of itself. The
//! account in use is the engine's own state, handed out with every round, and the program is given the credential of
//! the account a call runs under: a token in a variable of its environment that the program names
//! ([`program::Program::token`]), or its directory of settings and sessions in place of the engine's
//! ([`program::Program::directory`]). The program runs under no credential but the owner's accounts (decision
//! no-default-credential): a round and a keep-warm ping under the account in use, a fork under its session's account
//! or the one in use, a look under each account added, and the check of a token under that token, before it is kept.
//! With no account in use, a round, a ping or a fork is given no credential, and nothing of the program's is run.
//!
//! The program's directory of settings and sessions is the engine's, [`PROFILE`] in the data directory, which holds the
//! program's sessions under every account; a login directory links its `sessions` to that one, so that a session goes
//! on under another account. The program is given the directory in a variable of its own, and its settings there
//! may name no credential and no permission mode, as the program says ([`program::Program::directory_faults`]). What
//! the service says of an account's usage the program's stream carries, as its reader says ([`program::Said::Usage`]).
//!
//! The program's home is the engine's too, [`HOME`] in the data directory, empty: whatever a command the program runs
//! looks for under `$HOME`, such as the owner's login of `gh`, is not there (decision agents-have-a-home-of-their-own).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use program::{LoginWay, Program};
use service::{Account, Login, Token, Tokens};
use store::AccountKind;

/// The program's directory of settings and sessions, in the data directory: the engine keeps it, and makes it where it
/// is missing (decision the-programs-directory-is-the-engines).
pub const PROFILE: &str = "profile";

/// The directory in the data directory that holds the login directory of each account whose credential is one, under
/// the account's name.
pub const LOGINS: &str = "logins";

/// The name of the directory of a program's sessions, in its own directory.
const SESSIONS: &str = "sessions";

/// The program's directory of settings and sessions in this data directory.
pub fn profile(data: &Path) -> PathBuf {
    data.join(PROFILE)
}

/// The home every start of the program is given in the data directory, in place of the owner's: the engine keeps it, and
/// makes it where it is missing (decision agents-have-a-home-of-their-own).
pub const HOME: &str = "home";

/// The home the program is given in this data directory.
pub fn home(data: &Path) -> PathBuf {
    data.join(HOME)
}

/// What a start of the program is given to run under an account.
pub enum Credential {
    /// A token, in a variable of the program's environment, the program's directory being the engine's.
    Token(Token),
    /// The account's login directory, as the program's directory.
    Login(Login),
}

impl Credential {
    /// The token the start is given, where the credential is one.
    pub fn token(&self) -> Option<&Token> {
        match self {
            Credential::Token(token) => Some(token),
            Credential::Login(_) => None,
        }
    }

    /// The program's directory of settings and sessions the start runs with: the engine's `profile` under a token, the
    /// account's login directory under a login.
    pub fn directory<'a>(&'a self, profile: &'a Path) -> &'a Path {
        match self {
            Credential::Token(_) => profile,
            Credential::Login(login) => login.dir(),
        }
    }
}

/// The token of the account of this name, as what keeps the tokens gives it, off the threads that carry the rounds; or
/// why it cannot be given, in the words of what keeps it, or, with no account named, in the words `none` beside the
/// flows say that none is in use.
pub async fn token_of(tokens: &Arc<dyn Tokens>, account: Option<&str>, none: &str) -> Result<Token, String> {
    let Some(name) = account else {
        return Err(none.to_string());
    };
    let (tokens, named) = (tokens.clone(), name.to_string());
    let given = tokio::task::spawn_blocking(move || tokens.token(&named)).await;
    match given {
        Ok(Ok(token)) => Ok(token),
        Ok(Err(why)) => Err(format!("the token of the account {name} could not be read: {why}")),
        Err(e) => Err(format!("the token of the account {name} could not be read: {e}")),
    }
}

/// What the account is run under, as its record says its credential is: a token is given of a Token account, which never
/// looks at a login directory, and the login directory, held while the start runs, of a Login account. Why it cannot be
/// given, in the words of what keeps the credentials or, with no account named, in the words `none` beside the flows say
/// that none is in use.
pub async fn credential_of(
    tokens: &Arc<dyn Tokens>,
    account: Option<&Account>,
    none: &str,
) -> Result<Credential, String> {
    let Some(account) = account else {
        return Err(none.to_string());
    };
    match account.kind {
        AccountKind::Token => token_of(tokens, Some(&account.name), none).await.map(Credential::Token),
        AccountKind::Login => {
            let (kept, named, program) = (tokens.clone(), account.name.clone(), account.program.clone());
            match tokio::task::spawn_blocking(move || kept.enter_login_of(&named, &program)).await {
                Ok(Ok(login)) => Ok(Credential::Login(login)),
                Ok(Err(why)) => Err(format!(
                    "the login of the account {} cannot be run in: {why}",
                    account.name
                )),
                Err(e) => Err(format!(
                    "the login of the account {} could not be read: {e}",
                    account.name
                )),
            }
        }
    }
}

/// The name of the account, where one is named.
pub fn named(account: Option<&Account>) -> Option<&str> {
    account.map(|account| account.name.as_str())
}

/// The account of this name as a credential is given of it, with what its credential is and the program it was added
/// for, as the records of the accounts say; none where none is named or none of the name was ever added.
pub fn recorded(accounts: &driver::Accounts, name: Option<&str>) -> Option<Account> {
    let name = name?;
    let kind = accounts.kind_of(name)?;
    Some(Account {
        name: name.to_string(),
        kind,
        program: accounts.program_of(name)?,
    })
}

/// The login directories of the accounts whose credential is one, in the data directory: where they are, how the
/// owner signs in in one, which are run in at the moment, and what is wrong with one.
pub struct Logins {
    /// [`LOGINS`] in the data directory.
    root: PathBuf,
    /// The program's directory of settings and sessions, the engine's, where every login directory links its sessions.
    profile: PathBuf,
    /// How the program is signed in.
    way: LoginWay,
    /// The variable that names the program's directory to it.
    variable: String,
    /// The agents' program, which says what in a login directory is wrong.
    program: Arc<dyn Program>,
    /// How many starts run in the login directory of each account, by its name.
    running: Arc<Mutex<BTreeMap<String, usize>>>,
}

/// What a start running in a login directory holds: the count of the account's starts, which it lowers as it ends.
struct Running {
    name: String,
    running: Arc<Mutex<BTreeMap<String, usize>>>,
}

/// What the counts of the starts in login directories hold, whole whatever panicked while the lock was held: each change
/// is one step up or down.
fn counted(running: &Mutex<BTreeMap<String, usize>>) -> std::sync::MutexGuard<'_, BTreeMap<String, usize>> {
    // default: a poisoned lock is taken as it stands because each change under it is one increment or decrement, so the
    // counts are whole whatever panicked, as the doc says.
    running.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut running = counted(&self.running);
        if let Some(count) = running.get_mut(&self.name) {
            *count -= 1;
            if *count == 0 {
                running.remove(&self.name);
            }
        }
    }
}

impl Logins {
    /// The login directories of this data directory for the program, `command` being the command it is started by;
    /// none where the program has no accounts of that kind.
    pub fn new(data: &Path, program: &Arc<dyn Program>, command: &str) -> Option<Arc<Logins>> {
        let way = program.logins(command)?;
        // default: a program that has logins and names no directory variable keeps its sign-in nowhere the engine can
        // give it, which no program of the engine's does; the variable is then empty and the command says no directory.
        let variable = program.directory().unwrap_or_default().to_string();
        Some(Arc::new(Logins {
            root: data.join(LOGINS),
            profile: profile(data),
            way,
            variable,
            program: program.clone(),
            running: Arc::default(),
        }))
    }

    /// The login directory of the account of this name.
    pub fn dir(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// What the owner runs in a terminal to sign in in the login directory of an account, with `{name}` where its name
    /// goes: the directory is made and the program's variable names it to the program. The directory is written as a
    /// shell reads it.
    pub fn command(&self) -> String {
        let dir = shell_word(&self.root.join("{name}").to_string_lossy());
        format!("mkdir -p {dir} && {}={dir} {}", self.variable, self.way.command)
    }

    /// Makes the login directory of the account, and in it the link of its sessions to the engine's, where they are not
    /// made; what is in it is left as it is. A link of its sessions that goes elsewhere (a data directory that was moved
    /// leaves one) is made to go to the engine's, as it is the engine's own, and taking it away takes only the link. A
    /// `sessions` that is a directory of its own is refused: it would hold sessions no other account finds.
    pub fn prepare(&self, name: &str) -> Result<(), String> {
        Logins::named(name)?;
        // Held, so that no start of the account finds its link between its being taken away and its being made again.
        let _starts = counted(&self.running);
        self.make(name)
    }

    /// Why this is no name an account's login directory can have: the name is put in a path, which a name that is
    /// absolute or goes up a directory would take out of the login directories.
    fn named(name: &str) -> Result<(), String> {
        match driver::accounts::name_fault(name) {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// Makes the directory and the link of its sessions as [`Logins::prepare`] says, with the count of starts held.
    fn make(&self, name: &str) -> Result<(), String> {
        let dir = self.dir(name);
        let sessions = self.profile.join(SESSIONS);
        std::fs::create_dir_all(&sessions).map_err(|e| format!("{}: {e}", sessions.display()))?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let link = dir.join(SESSIONS);
        let made =
            |link: &Path| std::os::unix::fs::symlink(&sessions, link).map_err(|e| format!("{}: {e}", link.display()));
        match std::fs::symlink_metadata(&link) {
            Ok(found) if found.file_type().is_symlink() => match std::fs::read_link(&link) {
                Ok(to) if to == sessions => Ok(()),
                Ok(_) => {
                    std::fs::remove_file(&link).map_err(|e| format!("{}: {e}", link.display()))?;
                    made(&link)
                }
                Err(e) => Err(format!("{}: {e}", link.display())),
            },
            Ok(_) => Err(format!(
                "{} is a directory of its own, which would hold sessions no other account finds: move it out of the \
                 login directory",
                link.display()
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => made(&link),
            Err(e) => Err(format!("{}: {e}", link.display())),
        }
    }

    /// Every reason a start cannot run in the login directory of the account, each a sentence: what the program says is
    /// wrong in it, and that the sign-in is not there.
    pub fn faults(&self, name: &str) -> Vec<String> {
        let dir = self.dir(name);
        let mut faults = self.program.login_faults(&dir);
        if !dir.join(self.way.file).is_file() {
            faults.push(format!(
                "{} holds no sign-in ({}): sign the program in again with the command on the Settings view",
                dir.display(),
                self.way.file
            ));
        }
        faults
    }

    /// The login directory of the account, held while the start runs in it, its link of the sessions the engine's; or
    /// why the start cannot run in it: the directory is gone, or it is wrong.
    pub fn enter(&self, name: &str) -> Result<Login, String> {
        Logins::named(name)?;
        // Held from the look at the directory to the count, so that a removal does not come between.
        let mut running = counted(&self.running);
        let dir = self.dir(name);
        if !dir.is_dir() {
            return Err(format!(
                "the login directory of {name} is gone: sign the program in again with the command on the Settings view"
            ));
        }
        self.make(name)?;
        let faults = self.faults(name);
        if !faults.is_empty() {
            return Err(faults.join("; "));
        }
        *running.entry(name.to_string()).or_default() += 1;
        let held = Running {
            name: name.to_string(),
            running: self.running.clone(),
        };
        Ok(Login::new(dir, Box::new(held)))
    }

    /// Takes the login directory of the account away, the sessions its link names being left; nothing where it has
    /// none. Refused while a start runs in it, which would fail for want of it.
    pub fn remove(&self, name: &str) -> Result<(), String> {
        Logins::named(name)?;
        let running = counted(&self.running);
        let dir = self.dir(name);
        if !dir.exists() {
            return Ok(());
        }
        if running.contains_key(name) {
            return Err(format!("the login directory of {name} is in use by a round"));
        }
        // The link is taken away and not followed: the sessions it names are the engine's.
        std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))
    }
}

/// A word of a shell that is this text: as it is where it holds only what needs no quoting, else in single quotes.
fn shell_word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_./-{}".contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use driver::{Said, Window};
    use serde_json::Value;
    use work::Time;

    use super::*;

    /// What a line of Claude's stream says of the usage of the account it runs under, as the engine knows usage.
    fn said(line: &Value) -> Option<Said> {
        claude::account::said(line).map(crate::cli::usage)
    }

    /// What the flow's words say where no account is in use.
    const NONE: &str = "No account is in use: choose one on the Settings view.";

    // A few milliseconds: a thread of the runtime's blocking pool. It guards that a token is given only of the account
    // named, and that no words say it.
    #[tokio::test]
    async fn a_token_is_given_of_the_account_named_and_none_without_one_and_its_lack_is_said_without_it() {
        let kept = service::KeptTokens::new();
        kept.keep("work", &Token::new("sk-ant-oat01-secret".to_string()))
            .unwrap();
        let tokens: Arc<dyn Tokens> = Arc::new(kept);
        assert_eq!(token_of(&tokens, None, NONE).await, Err(NONE.to_string()));
        let given = token_of(&tokens, Some("work"), NONE).await.expect("a token");
        assert_eq!(given.secret(), "sk-ant-oat01-secret");
        let lacking = token_of(&tokens, Some("home"), NONE).await.unwrap_err();
        assert_eq!(
            lacking,
            "the token of the account home could not be read: no token is kept under the name home"
        );
    }

    /// The login directories of Codex's command line under this data directory.
    fn logins(data: &Path) -> Arc<Logins> {
        let program: Arc<dyn Program> = Arc::new(codex::Codex);
        Logins::new(data, &program, "codex").expect("codex has accounts of a login")
    }

    /// A login directory of `plan`, made and signed in: it holds the sign-in file the program writes.
    fn signed_in(logins: &Logins) {
        logins.prepare("plan").expect("the directory is made");
        std::fs::write(logins.dir("plan").join("auth.json"), "{}").expect("the sign-in is written");
    }

    // Microseconds, nothing run: a program that has no accounts of a login has none, and one that has says the command
    // that signs it in in the directory of an account, the path as a shell reads it. Fails where Claude is given
    // logins, or the command does not make the directory first, names the program's directory variable, or leaves a
    // path that holds a space unquoted.
    #[test]
    fn only_a_program_with_a_login_has_logins_and_its_command_makes_the_directory_and_names_it_to_the_program() {
        let data = tempfile::tempdir().unwrap();
        let claude: Arc<dyn Program> = Arc::new(claude::Claude);
        assert!(Logins::new(data.path(), &claude, "claude").is_none());
        let root = data.path().join(LOGINS).display().to_string();
        assert_eq!(
            logins(data.path()).command(),
            format!("mkdir -p {root}/{{name}} && CODEX_HOME={root}/{{name}} codex login")
        );
        let spaced = data.path().join("my data");
        let root = spaced.join(LOGINS).display().to_string();
        assert_eq!(
            logins(&spaced).command(),
            format!("mkdir -p '{root}/{{name}}' && CODEX_HOME='{root}/{{name}}' codex login")
        );
    }

    // A few filesystem calls: the directory of an account is made with a link of its sessions to the engine's, which is
    // made too; what is in it and its mode are left as they are; a `sessions` that is a directory of its own is refused,
    // since it would hold sessions no other account finds. Fails where the directory is made again over what it holds,
    // its mode is changed, or sessions are kept apart.
    #[test]
    fn the_directory_of_an_account_links_its_sessions_to_the_engines_and_is_made_again_over_what_it_holds() {
        use std::os::unix::fs::PermissionsExt;
        let data = tempfile::tempdir().unwrap();
        let logins = logins(data.path());
        logins.prepare("plan").expect("made");
        let dir = logins.dir("plan");
        let sessions = profile(data.path()).join("sessions");
        assert!(sessions.is_dir(), "the engine's sessions are made too");
        assert_eq!(std::fs::read_link(dir.join("sessions")).unwrap(), sessions);
        std::fs::write(dir.join("auth.json"), "{}").unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o750)).unwrap();
        logins.prepare("plan").expect("made again");
        assert_eq!(std::fs::read_to_string(dir.join("auth.json")).unwrap(), "{}");
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o750);
        assert_eq!(std::fs::read_link(dir.join("sessions")).unwrap(), sessions);
        std::fs::remove_file(dir.join("sessions")).unwrap();
        std::fs::create_dir(dir.join("sessions")).unwrap();
        let refused = logins.prepare("plan").expect_err("a sessions of its own");
        assert!(refused.contains("is a directory of its own"), "{refused}");
    }

    // A few filesystem calls: a start finds the link of its sessions the engine's whatever became of it since the
    // directory was made: one that goes to another place (a data directory that moved), one that goes nowhere, and one
    // taken away are each made to go to the engine's sessions, with the sign-in beside it as it was; a `sessions` that
    // became a directory of its own fails the start. Fails where a start runs with sessions that no other account finds.
    #[test]
    fn a_start_is_given_the_link_of_its_sessions_the_engines_whatever_became_of_it() {
        use std::os::unix::fs::symlink;
        let data = tempfile::tempdir().unwrap();
        let logins = logins(data.path());
        signed_in(&logins);
        let (link, sessions) = (
            logins.dir("plan").join("sessions"),
            profile(data.path()).join("sessions"),
        );
        let elsewhere = tempfile::tempdir().unwrap();
        let gone = data.path().join("no-longer-there");
        for wrong in [Some(elsewhere.path().to_path_buf()), Some(gone), None] {
            std::fs::remove_file(&link).unwrap();
            if let Some(to) = &wrong {
                symlink(to, &link).unwrap();
            }
            drop(logins.enter("plan").expect("a start is given the directory"));
            assert_eq!(std::fs::read_link(&link).unwrap(), sessions, "{wrong:?}");
            assert_eq!(
                std::fs::read_to_string(logins.dir("plan").join("auth.json")).unwrap(),
                "{}"
            );
        }
        assert!(
            std::fs::read_dir(elsewhere.path()).unwrap().next().is_none(),
            "what the old link named is left as it is"
        );
        std::fs::remove_file(&link).unwrap();
        std::fs::create_dir(&link).unwrap();
        let refused = logins.enter("plan").expect_err("a sessions of its own");
        assert!(refused.contains("is a directory of its own"), "{refused}");
    }

    // A few filesystem calls: a name that no account has is refused by the login directories before it is put in a
    // path, whatever asks: `..` would be the data directory, an empty name the directory of every login, and an absolute
    // name a place outside the data directory. Nothing is made or taken away. Fails where a removal under such a name
    // takes away what is not a login directory.
    #[test]
    fn a_name_that_is_no_account_name_is_refused_before_it_is_put_in_a_path_and_nothing_is_taken_away() {
        let data = tempfile::tempdir().unwrap();
        let logins = logins(data.path());
        signed_in(&logins);
        std::fs::write(data.path().join("kept"), "the data directory").unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("kept"), "a place outside").unwrap();
        let absolute = outside.path().display().to_string();
        for name in ["..", ".", "", "a/b", "../plan", absolute.as_str(), "Plan"] {
            let refused = logins.remove(name).expect_err("no account's name");
            assert!(refused.contains("is no account's name"), "{name:?}: {refused}");
            assert!(logins.prepare(name).is_err(), "{name:?}");
            assert!(logins.enter(name).is_err(), "{name:?}");
        }
        assert_eq!(
            std::fs::read_to_string(data.path().join("kept")).unwrap(),
            "the data directory"
        );
        assert_eq!(
            std::fs::read_to_string(outside.path().join("kept")).unwrap(),
            "a place outside"
        );
        assert!(
            logins.dir("plan").join("auth.json").exists(),
            "the login directories are left as they were"
        );
    }

    // A few filesystem calls: a directory with no sign-in is refused with the file it lacks, one holding a guide the
    // program would read is refused naming it, and one with the sign-in and nothing else is not. Fails where a missing
    // sign-in or a guide is let through.
    #[test]
    fn a_directory_with_no_sign_in_or_a_guide_is_refused_and_one_with_only_the_sign_in_is_not() {
        let data = tempfile::tempdir().unwrap();
        let logins = logins(data.path());
        logins.prepare("plan").unwrap();
        let gone = logins.enter("other").expect_err("no directory");
        assert!(gone.contains("the login directory of other is gone"), "{gone}");
        let lacking = logins.enter("plan").expect_err("no sign-in in it");
        assert!(lacking.contains("holds no sign-in (auth.json)"), "{lacking}");
        signed_in(&logins);
        assert!(logins.faults("plan").is_empty());
        std::fs::write(logins.dir("plan").join("AGENTS.md"), "x").unwrap();
        let guide = logins.enter("plan").expect_err("a guide");
        assert!(guide.contains("AGENTS.md"), "{guide}");
        assert!(!guide.contains("no sign-in"), "{guide}");
    }

    // A few filesystem calls: the directory of an account is taken away only while no start runs in it, said as in use
    // by a round, and then with its sign-in and the link of its sessions, not the sessions the link names. Fails where a
    // start's directory is taken away under it, or the sessions go with the account.
    #[test]
    fn the_directory_of_an_account_is_taken_away_when_no_start_runs_in_it_and_its_sessions_stay() {
        let data = tempfile::tempdir().unwrap();
        let logins = logins(data.path());
        assert_eq!(logins.remove("plan"), Ok(()), "none is nothing to take away");
        signed_in(&logins);
        let sessions = profile(data.path()).join("sessions");
        std::fs::write(sessions.join("one.jsonl"), "kept").unwrap();
        let held = logins.enter("plan").expect("a login");
        assert_eq!(held.dir(), logins.dir("plan"));
        let second = logins.enter("plan").expect("a login");
        assert_eq!(
            logins.remove("plan"),
            Err("the login directory of plan is in use by a round".to_string())
        );
        assert!(
            logins.dir("plan").join("auth.json").exists(),
            "the sign-in is still there"
        );
        drop(held);
        assert!(logins.remove("plan").is_err(), "one start still runs");
        drop(second);
        assert_eq!(logins.remove("plan"), Ok(()));
        assert!(!logins.dir("plan").exists());
        assert_eq!(std::fs::read_to_string(sessions.join("one.jsonl")).unwrap(), "kept");
    }

    /// The account of this name whose credential is of this kind.
    fn account(name: &str, kind: AccountKind) -> Account {
        Account {
            name: name.to_string(),
            kind,
            program: "codex".to_string(),
        }
    }

    /// What keeps tokens in memory and enters the login directories of the accounts of one program: both a token under
    /// the name `plan` and the login directory of an account of that name, as the carrier has them where a login was
    /// left behind by an account removed while a start ran in it.
    struct Both {
        kept: service::KeptTokens,
        logins: Arc<Logins>,
    }

    impl Tokens for Both {
        fn keep(&self, name: &str, token: &Token) -> Result<(), String> {
            self.kept.keep(name, token)
        }

        fn token(&self, name: &str) -> Result<Token, String> {
            self.kept.token(name)
        }

        fn let_go(&self, name: &str, kind: AccountKind, program: &str) -> Result<(), String> {
            self.kept.let_go(name, kind, program)
        }

        fn closed(&self) -> Option<String> {
            None
        }

        fn enter_login_of(&self, name: &str, _: &str) -> Result<Login, String> {
            self.logins.enter(name)
        }
    }

    // A thread of the runtime's blocking pool: the credential of an account is as its record says: a Login account is
    // run under its login directory, held, and a Token account under its token, with none named the words say so. Fails
    // where a login account is run under a token or the reverse.
    #[tokio::test]
    async fn an_account_is_run_under_the_credential_its_record_says_it_has() {
        let data = tempfile::tempdir().unwrap();
        let logins = logins(data.path());
        signed_in(&logins);
        let tokens: Arc<dyn Tokens> = Arc::new(Both {
            kept: service::KeptTokens::new(),
            logins: logins.clone(),
        });
        let under = credential_of(&tokens, Some(&account("plan", AccountKind::Login)), NONE)
            .await
            .expect("a login");
        assert!(under.token().is_none());
        let profile_dir = profile(data.path());
        assert_eq!(under.directory(&profile_dir), logins.dir("plan"));
        assert!(logins.remove("plan").is_err(), "held while the credential is");
        drop(under);
        assert_eq!(logins.remove("plan"), Ok(()));
        assert_eq!(credential_of(&tokens, None, NONE).await.err(), Some(NONE.to_string()));
        let kept = service::KeptTokens::new();
        kept.keep("key", &Token::new("sk-proj-secret".to_string())).unwrap();
        let tokens: Arc<dyn Tokens> = Arc::new(kept);
        let key = credential_of(&tokens, Some(&account("key", AccountKind::Token)), NONE)
            .await
            .expect("a token");
        assert_eq!(key.token().map(Token::secret), Some("sk-proj-secret"));
        assert_eq!(key.directory(&profile_dir), profile_dir);
    }

    // A thread of the runtime's blocking pool: an account whose record says its credential is a token is run under the
    // token though a login directory of its name stands, which one removed while a start ran in it leaves, and is never
    // run in that directory. Fails where the credential is told by the directory and not by the record.
    #[tokio::test]
    async fn a_token_account_is_run_under_its_token_though_a_login_directory_of_its_name_is_left() {
        let data = tempfile::tempdir().unwrap();
        let logins = logins(data.path());
        signed_in(&logins);
        let kept = service::KeptTokens::new();
        kept.keep("plan", &Token::new("sk-proj-secret".to_string())).unwrap();
        let tokens: Arc<dyn Tokens> = Arc::new(Both {
            kept,
            logins: logins.clone(),
        });
        let under = credential_of(&tokens, Some(&account("plan", AccountKind::Token)), NONE)
            .await
            .expect("a token");
        assert_eq!(under.token().map(Token::secret), Some("sk-proj-secret"));
        assert_eq!(under.directory(&profile(data.path())), profile(data.path()));
        assert!(logins.dir("plan").exists(), "the directory left is not touched");
    }

    // A thread of the runtime's blocking pool: an account whose record says it is a login, and whose directory is gone,
    // fails as a login that is to be signed in again, in words that say so and not as a token that cannot be read.
    // Fails where its lack is said as a token's.
    #[tokio::test]
    async fn a_login_account_whose_directory_is_gone_is_to_be_signed_in_again_and_not_a_token_that_cannot_be_read() {
        let data = tempfile::tempdir().unwrap();
        let tokens: Arc<dyn Tokens> = Arc::new(Both {
            kept: service::KeptTokens::new(),
            logins: logins(data.path()),
        });
        let lacking = credential_of(&tokens, Some(&account("plan", AccountKind::Login)), NONE)
            .await
            .err()
            .expect("no directory");
        assert!(
            lacking.starts_with("the login of the account plan cannot be run in: the login directory of plan is gone"),
            "{lacking}"
        );
        assert!(
            lacking.contains("sign the program in again with the command on the Settings view"),
            "{lacking}"
        );
        assert!(!lacking.contains("token"), "{lacking}");
    }

    // Microseconds, nothing run: the only reading of the service's word on an account's usage.
    #[test]
    fn a_rate_limit_event_says_each_window_of_usage_as_the_service_gives_it_or_the_limit_where_it_names_none() {
        // As a round kept under the data directory's rounds has it, with a second window beside it.
        let event: Value = serde_json::from_str(
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"seven_day":{"utilization":0.67,"resetsAt":1795129200,"status":"allowed"},"five_hour":{"utilization":0.9,"resetsAt":1795000000,"status":"allowed_warning"}}}}"#,
        )
        .unwrap();
        assert_eq!(
            said(&event),
            Some(Said::Windows(vec![
                Window {
                    name: "five_hour".to_string(),
                    utilization: Some(0.9),
                    resets: Some(Time(1_795_000_000_000)),
                    allowed: false,
                    length: Some(18_000_000),
                    lapses: false,
                    refused: false,
                },
                Window {
                    name: "seven_day".to_string(),
                    utilization: Some(0.67),
                    resets: Some(Time(1_795_129_200_000)),
                    allowed: true,
                    length: Some(604_800_000),
                    lapses: true,
                    refused: false,
                },
            ]))
        );
        // An event that refuses names its window by its own fields.
        let refused: Value = serde_json::from_str(
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1793394000,"rateLimitType":"seven_day"}}"#,
        )
        .unwrap();
        assert_eq!(
            said(&refused),
            Some(Said::Windows(vec![Window {
                name: "seven_day".to_string(),
                utilization: None,
                resets: Some(Time(1_793_394_000_000)),
                allowed: false,
                length: Some(604_800_000),
                lapses: true,
                refused: true,
            }]))
        );
        // One that refuses and names no window says the account is at its limit, with its reset.
        let limit: Value = serde_json::from_str(
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1793394000}}"#,
        )
        .unwrap();
        assert_eq!(
            said(&limit),
            Some(Said::Limit {
                resets: Some(Time(1_793_394_000_000))
            })
        );
        for none in [
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"}}"#,
            r#"{"type":"result","rate_limit_info":{"rateLimitType":"seven_day"}}"#,
        ] {
            assert_eq!(said(&serde_json::from_str(none).unwrap()), None, "{none}");
        }
    }
}
