//! The login keychain of macOS, where the tokens of the accounts the agents' program may run under are kept, each a
//! generic password under a service of the installation's own and an account that is the account's name (decision
//! an-account-is-a-name-and-a-token-or-a-login). It is reached through `/usr/bin/security`, which an item made by
//! it trusts, and not through the Security framework from the engine, whose binary changes with every install. A token
//! is given to the program on its standard input, never in its arguments, and read from its standard output; what the
//! program says is passed on only with any token taken out of it. A token is kept nowhere else. The accounts of a
//! program whose sign-in is a file, the program's own, are not here: each is a login directory ([`crate::account::Logins`]),
//! and it is let go of with the account through the same [`Tokens`].

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Output, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use service::{Login, Token, Tokens};
use store::AccountKind;

use crate::account::Logins;
use crate::programs::Purpose;

/// The program that keeps the items of the login keychain.
pub const SECURITY: &str = "/usr/bin/security";

/// How long the program is given to answer: it answers at once, and a keychain that would ask the owner for a password,
/// as a login service can show no one, is said to be locked rather than waited on.
const WAIT: Duration = Duration::from_secs(30);

/// What the program ends with where the keychain has no such item.
const NOT_FOUND: i32 = 44;

/// The tokens of an installation's accounts, in the login keychain.
pub struct Keychain {
    /// The program, `/usr/bin/security` but in a test, which runs a stand-in.
    program: PathBuf,
    /// The service every item of the installation is kept under.
    service: String,
    /// How the owner gets a token to add, as the agents' program in use says it.
    adding: String,
    /// How long a token lasts from when it is added, in milliseconds, as the program says; none where it has no end.
    life_ms: Option<u64>,
    /// The login directories of the accounts the program is signed in in, where it has accounts of that kind; they are
    /// let go of with the account, as a token is.
    logins: Option<Arc<Logins>>,
    /// The login directories of the accounts of each program that has accounts of that kind, by the program's name,
    /// which an account added for a program other than the one in use is run in: an item may be pinned to it.
    logins_of: BTreeMap<String, Arc<Logins>>,
    /// Whether the program says the usage of an account.
    usage_reported: bool,
    /// How long the program is given to answer, [`WAIT`] but in a test.
    wait: Duration,
}

impl Keychain {
    /// The keychain of the installation of this id, through this program, a token got as `adding` says and lasting
    /// this long, in milliseconds, or with no end.
    pub fn new(program: &Path, installation: &uuid::Uuid, adding: String, life_ms: Option<u64>) -> Keychain {
        Keychain {
            program: program.to_path_buf(),
            service: format!("wf-agents.{installation}"),
            adding,
            life_ms,
            logins: None,
            logins_of: BTreeMap::new(),
            usage_reported: true,
            wait: WAIT,
        }
    }

    /// This keychain, the program given this long to answer.
    #[cfg(test)]
    fn with_wait(mut self, wait: Duration) -> Keychain {
        self.wait = wait;
        self
    }

    /// This keychain, the accounts also being the login directories these keep.
    pub fn with_logins(mut self, logins: Option<Arc<Logins>>) -> Keychain {
        self.logins = logins;
        self
    }

    /// This keychain, the accounts of the program of this name being run in these login directories, where it has
    /// accounts of that kind.
    pub fn with_logins_of(mut self, program: &str, logins: Option<Arc<Logins>>) -> Keychain {
        if let Some(logins) = logins {
            self.logins_of.insert(program.to_string(), logins);
        }
        self
    }

    /// This keychain, the program saying nothing of the usage of an account.
    pub fn without_usage(mut self) -> Keychain {
        self.usage_reported = false;
        self
    }

    /// The program run with these arguments, given this on its standard input, as it ended; or why it could not be
    /// run or did not end in time. Its output is read as it comes, so that a full pipe does not hold it.
    fn run(&self, args: &[&str], stdin: Option<&str>) -> Result<Output, String> {
        let mut child = crate::programs::command_std(Purpose::Keychain(&self.program))
            .args(args)
            .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{} could not be run: {e}", self.program.display()))?;
        if let (Some(text), Some(mut input)) = (stdin, child.stdin.take()) {
            input
                .write_all(text.as_bytes())
                .map_err(|e| format!("{} could not be told: {e}", self.program.display()))?;
        }
        let (stdout, stderr) = (child.stdout.take().map(reader), child.stderr.take().map(reader));
        let status = waited(&mut child, self.wait).ok_or_else(|| {
            format!(
                "{} did not answer within {:?}: the login keychain may be locked",
                self.program.display(),
                self.wait
            )
        })?;
        Ok(Output {
            status,
            stdout: self.pipe(stdout, "output")?,
            stderr: self.pipe(stderr, "error")?,
        })
    }

    /// What the thread that read one of the program's pipes read, all of it; or why it could not: a token cut short
    /// would be one that is wrong.
    fn pipe(
        &self,
        read: Option<std::thread::JoinHandle<std::io::Result<Vec<u8>>>>,
        name: &str,
    ) -> Result<Vec<u8>, String> {
        let Some(read) = read else {
            return Ok(Vec::new());
        };
        match read.join() {
            Ok(Ok(bytes)) => Ok(bytes),
            Ok(Err(e)) => Err(format!(
                "the standard {name} of {} could not be read to its end: {e}",
                self.program.display()
            )),
            Err(_) => Err(format!(
                "the thread that read the standard {name} of {} ended in a panic",
                self.program.display()
            )),
        }
    }

    /// What the program said, its standard error, with this token taken out of it, in one line.
    fn said(output: &Output, token: Option<&Token>) -> String {
        let mut said = String::from_utf8_lossy(&output.stderr).trim().replace('\n', " ");
        if let Some(token) = token.filter(|t| !t.secret().is_empty()) {
            said = said.replace(token.secret(), "…");
        }
        if said.is_empty() {
            said = format!("{} ended with {}", SECURITY, output.status);
        }
        said
    }
}

/// Reads all of a pipe on a thread of its own: what it read, or why it could not read to the end.
fn reader(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<std::io::Result<Vec<u8>>> {
    std::thread::spawn(move || {
        let mut read = Vec::new();
        pipe.read_to_end(&mut read)?;
        Ok(read)
    })
}

/// How the child ended, where it ended within this time; it is stopped where it did not.
fn waited(child: &mut Child, wait: Duration) -> Option<std::process::ExitStatus> {
    let until = Instant::now() + wait;
    loop {
        // default: a failed `try_wait` is tried again until the time is up and then said as no answer.
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if Instant::now() >= until {
            // default: the kill after the time is up is a best-effort clean-up of a process already given up on.
            let _ = child.kill();
            // default: the wait after the kill only reaps the process given up on; a failure leaves nothing to do.
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether a text may stand as one word of a line the program reads on its standard input: some text with no space,
/// no quote, no backslash and no control character. A name is so by its rule, and every token the agents' program
/// makes is.
fn one_word(text: &str) -> bool {
    !text.is_empty()
        && (text.chars()).all(|c| !c.is_whitespace() && !c.is_control() && c != '"' && c != '\'' && c != '\\')
}

impl Tokens for Keychain {
    fn keep(&self, name: &str, token: &Token) -> Result<(), String> {
        if !one_word(name) {
            return Err(format!("{name:?} cannot name an item of the keychain"));
        }
        if !one_word(token.secret()) {
            return Err(
                "the token holds a space, a quote or a control character, which no token the program makes holds: \
                 copy it again whole"
                    .to_string(),
            );
        }
        if let Some(logins) = self.logins.as_ref().filter(|logins| logins.dir(name).exists()) {
            return Err(format!(
                "{} is a login directory the engine made for an account of this name, which holds no token: add the \
                 account as a login, or take the directory away to add a token under the name",
                logins.dir(name).display()
            ));
        }
        // The token on the program's standard input, so that no list of processes shows it; an item kept under the name
        // before is changed to it.
        let line = format!(
            "add-generic-password -U -s \"{}\" -a \"{name}\" -w \"{}\"\n",
            self.service,
            token.secret()
        );
        // The program ends as the command it read ended.
        let output = self.run(&["-i"], Some(&line))?;
        if !output.status.success() {
            return Err(format!(
                "the login keychain did not keep the token: {}",
                Keychain::said(&output, Some(token))
            ));
        }
        Ok(())
    }

    fn token(&self, name: &str) -> Result<Token, String> {
        let output = self.run(&["find-generic-password", "-s", &self.service, "-a", name, "-w"], None)?;
        if !output.status.success() {
            return Err(Keychain::said(&output, None));
        }
        let text = String::from_utf8(output.stdout).map_err(|_| "the token kept is not text".to_string())?;
        // default: only a trailing newline is stripped, and an empty or non-text token is refused.
        let secret = text.strip_suffix('\n').unwrap_or(&text).to_string();
        if secret.is_empty() {
            return Err("the token kept is empty".to_string());
        }
        Ok(Token::new(secret))
    }

    fn let_go(&self, name: &str, kind: AccountKind) -> Result<(), String> {
        // An account of a login directory has no item in the keychain: its directory is what is let go of, which is
        // refused while a round runs in it. A token account's is the item, whatever directory of its name is left.
        if kind == AccountKind::Login {
            return match &self.logins {
                Some(logins) => logins.remove(name),
                None => Ok(()),
            };
        }
        let output = self.run(&["delete-generic-password", "-s", &self.service, "-a", name], None)?;
        match output.status.code() {
            Some(0) | Some(NOT_FOUND) => Ok(()),
            _ => Err(Keychain::said(&output, None)),
        }
    }

    fn closed(&self) -> Option<String> {
        (!self.program.exists()).then(|| {
            format!(
                "{} is not on this system, and no token can be kept in the login keychain",
                self.program.display()
            )
        })
    }

    fn adding(&self) -> String {
        self.adding.clone()
    }

    fn life_ms(&self) -> Option<u64> {
        self.life_ms
    }

    fn login_command(&self) -> Option<String> {
        self.logins.as_ref().map(|logins| logins.command())
    }

    fn prepare_login(&self, name: &str) -> Result<(), String> {
        match &self.logins {
            Some(logins) => logins.prepare(name),
            None => Err(format!(
                "the agents' program has no login accounts, so {name} cannot be one"
            )),
        }
    }

    fn enter_login(&self, name: &str) -> Result<Login, String> {
        match &self.logins {
            Some(logins) => logins.enter(name),
            None => Err(format!(
                "the agents' program has no login accounts, so {name} cannot be one"
            )),
        }
    }

    fn enter_login_of(&self, name: &str, program: Option<&str>) -> Result<Login, String> {
        let Some(program) = program else {
            return self.enter_login(name);
        };
        match self.logins_of.get(program) {
            Some(logins) => logins.enter(name),
            None => Err(format!(
                "the agents' program {program} has no login accounts, so {name} cannot be one"
            )),
        }
    }

    fn usage_reported(&self) -> bool {
        self.usage_reported
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A pipe that gives some bytes and then fails.
    struct Breaks(bool);

    impl Read for Breaks {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            if self.0 {
                return Err(std::io::Error::other("the pipe broke"));
            }
            self.0 = true;
            into[..3].copy_from_slice(b"sk-");
            Ok(3)
        }
    }

    // A pipe that cannot be read to its end is why, and not what was read of it as the whole: a token cut short is a wrong
    // token. Fails where the failed read is dropped and the part read is the output.
    #[test]
    fn a_pipe_that_fails_before_its_end_is_why_and_not_the_part_read_as_the_whole() {
        let keychain = Keychain::new(
            Path::new("/usr/bin/security"),
            &uuid::Uuid::nil(),
            "make".to_string(),
            Some(1),
        );
        let why = keychain
            .pipe(Some(reader(Breaks(false))), "output")
            .expect_err("the read failed");
        assert!(why.contains("could not be read to its end: the pipe broke"), "{why}");
        assert_eq!(
            keychain.pipe(Some(reader(&b"all of it"[..])), "output"),
            Ok(b"all of it".to_vec())
        );
        assert_eq!(keychain.pipe(None, "error"), Ok(Vec::new()));
    }

    /// A stand-in for the program, which keeps each item as a file named by its account in the directory, its
    /// arguments, a line a call, in `args`, and what it read on its standard input in `stdin`. As the program does, it
    /// ends with 44 where it has no such item, and, read a command on its standard input, as that command ended; where
    /// the file `locked` is there, it keeps nothing, saying so in words that hold the line it read, as the program may;
    /// where the file `refuse-delete` is there, it lets go of nothing and ends with 36.
    fn stand_in(dir: &Path) -> PathBuf {
        let program = dir.join("security");
        let script = format!(
            r#"#!/bin/sh
dir='{dir}'
printf '%s\n' "$*" >> "$dir/args"
command=$1
if [ "$command" = -i ]; then
    line=$(cat)
    printf '%s\n' "$line" >> "$dir/stdin"
    eval "set -- $line"
    command=$1
fi
shift
account=''
secret=''
while [ $# -gt 0 ]; do
    case "$1" in
        -a) account=$2; shift ;;
        -w) [ $# -gt 1 ] && secret=$2 && shift ;;
    esac
    shift
done
case "$command" in
    add-generic-password)
        if [ -f "$dir/locked" ]; then
            echo "security: SecKeychainItemCreateFromContent: User interaction is not allowed. ($line)" >&2
            exit 36
        fi
        printf '%s' "$secret" > "$dir/item-$account" ;;
    find-generic-password)
        if [ -f "$dir/item-$account" ]; then cat "$dir/item-$account"; echo; else
            echo 'security: SecKeychainSearchCopyNext: The specified item could not be found in the keychain.' >&2
            exit 44
        fi ;;
    delete-generic-password)
        if [ -f "$dir/refuse-delete" ]; then
            echo 'security: SecKeychainItemDelete: User interaction is not allowed.' >&2
            exit 36
        fi
        if [ -f "$dir/item-$account" ]; then rm "$dir/item-$account"; else
            echo 'security: SecKeychainSearchCopyNext: The specified item could not be found in the keychain.' >&2
            exit 44
        fi ;;
esac
"#,
            dir = dir.display()
        );
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    fn read(dir: &Path, file: &str) -> String {
        std::fs::read_to_string(dir.join(file)).unwrap_or_default()
    }

    // Each takes a few milliseconds: a shell script run a few times.
    #[test]
    fn a_token_is_kept_given_on_the_standard_input_read_back_and_let_go_of() {
        let dir = tempfile::tempdir().unwrap();
        let keychain = Keychain::new(
            &stand_in(dir.path()),
            &uuid::Uuid::nil(),
            "claude setup-token".into(),
            Some(service::YEAR_MS),
        );
        let token = Token::new("sk-ant-oat01-secret_token-1".to_string());
        assert_eq!(keychain.closed(), None);
        keychain.keep("work", &token).expect("the token is kept");
        assert_eq!(keychain.token("work"), Ok(token.clone()));
        let args = read(dir.path(), "args");
        assert!(!args.contains("sk-ant"), "the token is in the arguments: {args}");
        let service = "wf-agents.00000000-0000-0000-0000-000000000000";
        assert!(
            args.contains(&format!("find-generic-password -s {service} -a work -w")),
            "{args}"
        );
        assert_eq!(
            read(dir.path(), "stdin"),
            format!("add-generic-password -U -s \"{service}\" -a \"work\" -w \"sk-ant-oat01-secret_token-1\"\n")
        );
        // Kept again, the item is changed.
        let again = Token::new("sk-ant-oat01-another".to_string());
        keychain.keep("work", &again).expect("the token is kept again");
        assert_eq!(keychain.token("work"), Ok(again));
        keychain.let_go("work", AccountKind::Token).expect("it is let go of");
        let lacking = keychain.token("work").unwrap_err();
        assert!(lacking.contains("could not be found in the keychain"), "{lacking}");
        keychain
            .let_go("work", AccountKind::Token)
            .expect("none is nothing to let go of");
    }

    #[test]
    fn a_token_the_keychain_does_not_keep_is_said_so_in_its_words_without_the_token() {
        let dir = tempfile::tempdir().unwrap();
        let keychain = Keychain::new(
            &stand_in(dir.path()),
            &uuid::Uuid::nil(),
            "claude setup-token".into(),
            Some(service::YEAR_MS),
        );
        std::fs::write(dir.path().join("locked"), "").unwrap();
        let token = Token::new("sk-ant-oat01-secret".to_string());
        let refused = keychain.keep("work", &token).expect_err("the keychain is locked");
        assert!(
            refused.starts_with(
                "the login keychain did not keep the token: security: SecKeychainItemCreateFromContent: User \
                 interaction is not allowed."
            ),
            "{refused}"
        );
        assert!(!refused.contains("sk-ant"), "{refused}");
        assert!(keychain.token("work").is_err(), "nothing was kept");
    }

    #[test]
    fn a_token_that_cannot_stand_as_one_word_is_refused_without_its_words_and_a_missing_program_closes_the_accounts() {
        let dir = tempfile::tempdir().unwrap();
        let keychain = Keychain::new(
            &stand_in(dir.path()),
            &uuid::Uuid::nil(),
            "claude setup-token".into(),
            Some(service::YEAR_MS),
        );
        for secret in ["sk-ant oat01", "sk-\"ant", "sk-ant\n"] {
            let refused = keychain.keep("work", &Token::new(secret.to_string())).unwrap_err();
            assert!(!refused.contains("sk-"), "{refused}");
        }
        assert_eq!(read(dir.path(), "args"), "", "nothing was run");
        let missing = Keychain::new(
            &dir.path().join("missing"),
            &uuid::Uuid::nil(),
            String::new(),
            Some(service::YEAR_MS),
        );
        assert!(
            missing
                .closed()
                .is_some_and(|why| why.contains("is not on this system"))
        );
    }

    #[test]
    fn a_name_that_cannot_stand_as_one_word_is_refused_and_nothing_is_run() {
        let dir = tempfile::tempdir().unwrap();
        let keychain = Keychain::new(
            &stand_in(dir.path()),
            &uuid::Uuid::nil(),
            "claude setup-token".into(),
            Some(service::YEAR_MS),
        );
        let token = Token::new("sk-ant-oat01-secret".to_string());
        for name in ["", "two words", "quo\"te", "it's", "back\\slash", "line\nbreak"] {
            let refused = keychain.keep(name, &token).unwrap_err();
            assert!(
                refused.contains("cannot name an item of the keychain"),
                "{name:?}: {refused}"
            );
        }
        assert_eq!(read(dir.path(), "args"), "", "nothing was run");
    }

    // A token read back empty or not as text is an error, which says so, and a let-go that ends other than with 0 or
    // with 44, no such item, is one that says what the program said. A few milliseconds: a shell script run a few times.
    #[test]
    fn a_token_read_back_empty_or_not_text_and_a_let_go_that_fails_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        let keychain = Keychain::new(
            &stand_in(dir.path()),
            &uuid::Uuid::nil(),
            "claude setup-token".into(),
            Some(service::YEAR_MS),
        );
        std::fs::write(dir.path().join("item-empty"), "").unwrap();
        assert_eq!(keychain.token("empty"), Err("the token kept is empty".to_string()));
        std::fs::write(dir.path().join("item-binary"), [0xff, 0xfe, 0x80]).unwrap();
        assert_eq!(keychain.token("binary"), Err("the token kept is not text".to_string()));
        std::fs::write(dir.path().join("refuse-delete"), "").unwrap();
        let refused = keychain.let_go("empty", AccountKind::Token).unwrap_err();
        assert!(refused.contains("User interaction is not allowed"), "{refused}");
        assert!(dir.path().join("item-empty").exists(), "the item is still kept");
    }

    // A program that does not answer in the time it is given is stopped and the keychain said to be locked, with the
    // time in the words; the time a keychain is given is `WAIT` unless a test shortens it. It waits only the 50 ms the
    // test gives it: a shell script run once. Fails where the program is left running, the words lack the time or that
    // the keychain may be locked, or a keychain is given other than `WAIT`.
    #[test]
    fn a_keychain_that_does_not_answer_in_its_time_is_stopped_and_said_to_be_locked() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("security");
        let script = format!("#!/bin/sh\necho $$ > '{}/pid'\nexec sleep 30\n", dir.path().display());
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let keychain =
            Keychain::new(&program, &uuid::Uuid::nil(), "make".into(), None).with_wait(Duration::from_millis(50));
        let why = keychain.token("work").unwrap_err();
        assert!(why.contains("did not answer within 50ms"), "{why}");
        assert!(why.contains("the login keychain may be locked"), "{why}");
        // A program that was stopped before its script wrote its number is no process left either.
        if let Ok(pid) = std::fs::read_to_string(dir.path().join("pid")) {
            let pid = rustix::process::Pid::from_raw(pid.trim().parse().unwrap()).expect("a process number");
            assert!(
                rustix::process::test_kill_process(pid).is_err(),
                "the program that did not answer is still running"
            );
        }
        let plain = Keychain::new(&program, &uuid::Uuid::nil(), "make".into(), None);
        assert_eq!(plain.wait, WAIT);
        assert_eq!(format!("{:?}", plain.wait), "30s");
    }

    // A program that is not there is said so by its path, and one that ends with no words says how it ended. Fails where
    // either is said as an item the keychain lacks or as nothing.
    #[test]
    fn a_program_that_cannot_be_run_and_one_that_ends_with_no_words_are_said_so() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("none");
        let keychain = Keychain::new(&missing, &uuid::Uuid::nil(), "make".into(), None);
        let why = keychain.token("work").unwrap_err();
        assert!(why.contains("none could not be run"), "{why}");
        let program = dir.path().join("security");
        std::fs::write(&program, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let keychain = Keychain::new(&program, &uuid::Uuid::nil(), "make".into(), None);
        let why = keychain.token("work").unwrap_err();
        assert!(why.contains("ended with exit status: 1"), "{why}");
    }

    // An account of a login directory is let go of with no login directories kept as nothing to let go of, and the
    // keychain is never asked. Fails where it runs the program for a login account, or refuses.
    #[test]
    fn a_login_account_is_let_go_of_with_no_login_directories_kept_and_the_keychain_is_not_asked() {
        let dir = tempfile::tempdir().unwrap();
        let keychain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil(), "make".into(), None);
        assert_eq!(keychain.let_go("plan", AccountKind::Login), Ok(()));
        assert_eq!(read(dir.path(), "args"), "", "nothing was run");
    }

    // Each takes a few milliseconds: a shell script that is not run. An account of a login directory has no item in the
    // keychain: it is made and let go of through its directory, the keychain never asked, and no token is kept under
    // the name of a directory made; a keychain without logins has none of it. Fails where the keychain is asked for an
    // account that holds none, or a directory stays after its account is let go of.
    #[test]
    fn an_account_of_a_login_directory_is_made_and_let_go_of_by_its_directory_and_keeps_no_token() {
        let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let codex: std::sync::Arc<dyn program::Program> = std::sync::Arc::new(codex::Codex);
        let logins = Logins::new(data.path(), &codex, "codex").expect("codex has logins");
        let keychain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil(), "make".into(), None)
            .with_logins(Some(logins.clone()))
            .without_usage();
        assert_eq!(keychain.login_command(), Some(logins.command()));
        assert!(!keychain.usage_reported());
        keychain.prepare_login("plan").expect("its directory is made");
        assert!(logins.dir("plan").is_dir());
        let refused = keychain.keep("plan", &Token::new("sk-proj-1".to_string())).unwrap_err();
        assert!(refused.contains("holds no token"), "{refused}");
        assert!(!refused.contains("sk-proj"), "{refused}");
        std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
        assert!(keychain.enter_login("plan").is_ok());
        // A token let go of under the name does not touch the directory, which is no token account's.
        std::fs::write(dir.path().join("item-plan"), "sk-proj-1").unwrap();
        keychain
            .let_go("plan", AccountKind::Token)
            .expect("the token is let go of");
        assert!(logins.dir("plan").exists(), "a token's let-go leaves a login directory");
        keychain.let_go("plan", AccountKind::Login).expect("let go of");
        assert!(!logins.dir("plan").exists());
        assert!(keychain.enter_login("plan").is_err(), "no directory is gone");
        let plain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil(), "make".into(), None);
        assert_eq!(plain.login_command(), None);
        assert!(plain.usage_reported());
        assert!(plain.enter_login("plan").is_err());
        assert!(plain.prepare_login("plan").is_err());
    }

    // Each takes a few milliseconds: a shell script that is not run. An account of a login directory added for a program
    // other than the one in use is run in the login directory of its own program: where the program in use has no
    // logins, the account named for Codex is entered through Codex's, and one named for a program with none, or for a
    // program the keychain was not given, is refused naming it. Fails where such an account cannot be entered, or is
    // entered through the program in use.
    #[test]
    fn an_account_of_a_login_directory_added_for_another_program_is_run_in_that_programs_login_directory() {
        let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let codex: std::sync::Arc<dyn program::Program> = std::sync::Arc::new(codex::Codex);
        let logins = Logins::new(data.path(), &codex, "codex").expect("codex has logins");
        logins.prepare("plan").expect("its directory is made");
        std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
        let keychain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil(), "make".into(), None)
            .with_logins_of("codex", Some(logins));
        assert!(keychain.enter_login_of("plan", Some("codex")).is_ok());
        let none = keychain
            .enter_login_of("plan", None)
            .expect_err("the program in use has none");
        assert!(none.contains("has no login accounts"), "{none}");
        let claude = keychain
            .enter_login_of("plan", Some("claude"))
            .expect_err("claude has none");
        assert!(claude.contains("claude has no login accounts"), "{claude}");
    }
}
