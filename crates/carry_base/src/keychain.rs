//! The login keychain of macOS, where the tokens of the accounts the agents' program may run under are kept, each a
//! generic password under a service of the installation's own and an account that is the account's name (decision
//! an-account-is-a-name-and-a-token-or-a-login). It is reached through `/usr/bin/security`, which an item made by
//! it trusts, and not through the Security framework from the engine, whose binary changes with every install. A token
//! is given to the program on its standard input, never in its arguments, and read from its standard output; what the
//! program says is passed on only with any token taken out of it. A token is kept nowhere else. The accounts of a
//! program whose sign-in is a file, the program's own, are not here: each is a login directory of its program
//! ([`crate::account::Logins`], one for each program that has them), and it is let go of with the account through the
//! same [`Tokens`].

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

/// The tokens of an installation's accounts, in the login keychain, and the login directories of the accounts of each
/// program that has accounts of that kind.
pub struct Keychain {
    /// The program, `/usr/bin/security` but in a test, which runs a stand-in.
    program: PathBuf,
    /// The service every item of the installation is kept under.
    service: String,
    /// The login directories of the accounts of each program that has accounts of that kind, by the program's name.
    logins: BTreeMap<String, Arc<Logins>>,
    /// How long the program is given to answer, [`WAIT`] but in a test.
    wait: Duration,
}

impl Keychain {
    /// The keychain of the installation of this id, through this program.
    pub fn new(program: &Path, installation: &uuid::Uuid) -> Keychain {
        Keychain {
            program: program.to_path_buf(),
            service: format!("wf-agents.{installation}"),
            logins: BTreeMap::new(),
            wait: WAIT,
        }
    }

    /// This keychain, the program given this long to answer.
    #[cfg(test)]
    fn with_wait(mut self, wait: Duration) -> Keychain {
        self.wait = wait;
        self
    }

    /// This keychain, the accounts of the program of this name being logins kept in these login directories, where the
    /// program has accounts of that kind.
    pub fn with_logins_of(mut self, program: &str, logins: Option<Arc<Logins>>) -> Keychain {
        if let Some(logins) = logins {
            self.logins.insert(program.to_string(), logins);
        }
        self
    }

    /// The login directories of the accounts of the program of this name, or why it has none.
    fn logins_of(&self, program: &str, name: &str) -> Result<&Arc<Logins>, String> {
        self.logins
            .get(program)
            .ok_or_else(|| format!("the agents' program {program} has no login accounts, so {name} cannot be one"))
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
        if let Some(logins) = self.logins.values().find(|logins| logins.dir(name).exists()) {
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

    fn let_go(&self, name: &str, kind: AccountKind, program: &str) -> Result<(), String> {
        // An account of a login directory has no item in the keychain: its directory, of the program it was added for, is
        // what is let go of, which is refused while a round runs in it. A token account's is the item, whatever
        // directory of its name is left.
        if kind == AccountKind::Login {
            return self.logins_of(program, name)?.remove(name);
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

    fn prepare_login(&self, name: &str, program: &str) -> Result<(), String> {
        self.logins_of(program, name)?.prepare(name)
    }

    fn enter_login_of(&self, name: &str, program: &str) -> Result<Login, String> {
        self.logins_of(program, name)?.enter(name)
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
        let keychain = Keychain::new(Path::new("/usr/bin/security"), &uuid::Uuid::nil());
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
        let keychain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil());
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
        keychain
            .let_go("work", AccountKind::Token, "claude")
            .expect("it is let go of");
        let lacking = keychain.token("work").unwrap_err();
        assert!(lacking.contains("could not be found in the keychain"), "{lacking}");
        keychain
            .let_go("work", AccountKind::Token, "claude")
            .expect("none is nothing to let go of");
    }

    #[test]
    fn a_token_the_keychain_does_not_keep_is_said_so_in_its_words_without_the_token() {
        let dir = tempfile::tempdir().unwrap();
        let keychain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil());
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
        let keychain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil());
        for secret in ["sk-ant oat01", "sk-\"ant", "sk-ant\n"] {
            let refused = keychain.keep("work", &Token::new(secret.to_string())).unwrap_err();
            assert!(!refused.contains("sk-"), "{refused}");
        }
        assert_eq!(read(dir.path(), "args"), "", "nothing was run");
        let missing = Keychain::new(&dir.path().join("missing"), &uuid::Uuid::nil());
        assert!(
            missing
                .closed()
                .is_some_and(|why| why.contains("is not on this system"))
        );
    }

    #[test]
    fn a_name_that_cannot_stand_as_one_word_is_refused_and_nothing_is_run() {
        let dir = tempfile::tempdir().unwrap();
        let keychain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil());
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
        let keychain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil());
        std::fs::write(dir.path().join("item-empty"), "").unwrap();
        assert_eq!(keychain.token("empty"), Err("the token kept is empty".to_string()));
        std::fs::write(dir.path().join("item-binary"), [0xff, 0xfe, 0x80]).unwrap();
        assert_eq!(keychain.token("binary"), Err("the token kept is not text".to_string()));
        std::fs::write(dir.path().join("refuse-delete"), "").unwrap();
        let refused = keychain.let_go("empty", AccountKind::Token, "claude").unwrap_err();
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
        let keychain = Keychain::new(&program, &uuid::Uuid::nil()).with_wait(Duration::from_millis(50));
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
        let plain = Keychain::new(&program, &uuid::Uuid::nil());
        assert_eq!(plain.wait, WAIT);
        assert_eq!(format!("{:?}", plain.wait), "30s");
    }

    // A program that is not there is said so by its path, and one that ends with no words says how it ended. Fails where
    // either is said as an item the keychain lacks or as nothing.
    #[test]
    fn a_program_that_cannot_be_run_and_one_that_ends_with_no_words_are_said_so() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("none");
        let keychain = Keychain::new(&missing, &uuid::Uuid::nil());
        let why = keychain.token("work").unwrap_err();
        assert!(why.contains("none could not be run"), "{why}");
        let program = dir.path().join("security");
        std::fs::write(&program, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let keychain = Keychain::new(&program, &uuid::Uuid::nil());
        let why = keychain.token("work").unwrap_err();
        assert!(why.contains("ended with exit status: 1"), "{why}");
    }

    // An account of a login directory of a program that has none is not let go of as nothing: it is said so, naming the
    // program, and the keychain is never asked. Fails where it runs the program for a login account, or lets go of it
    // as though none were kept.
    #[test]
    fn a_login_account_of_a_program_with_no_login_directories_is_refused_and_the_keychain_is_not_asked() {
        let dir = tempfile::tempdir().unwrap();
        let keychain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil());
        let why = keychain.let_go("plan", AccountKind::Login, "claude").unwrap_err();
        assert!(why.contains("claude has no login accounts"), "{why}");
        assert_eq!(read(dir.path(), "args"), "", "nothing was run");
    }

    // Each takes a few milliseconds: a shell script that is not run. An account of a login directory has no item in the
    // keychain: it is made and let go of through the directory of the program it was added for, the keychain never
    // asked, whichever program is run, and no token is kept under the name of a directory made; a program the keychain
    // has no logins of is refused by name. Fails where the keychain is asked for an account that holds none, a directory
    // stays after its account is let go of, or the directory of another program's is used.
    #[test]
    fn an_account_of_a_login_directory_is_made_and_let_go_of_by_its_programs_directory_and_keeps_no_token() {
        let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let codex: std::sync::Arc<dyn program::Program> = std::sync::Arc::new(codex::Codex);
        let logins = Logins::new(data.path(), &codex, "codex").expect("codex has logins");
        let keychain =
            Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil()).with_logins_of("codex", Some(logins.clone()));
        keychain.prepare_login("plan", "codex").expect("its directory is made");
        assert!(logins.dir("plan").is_dir());
        let refused = keychain.keep("plan", &Token::new("sk-proj-1".to_string())).unwrap_err();
        assert!(refused.contains("holds no token"), "{refused}");
        assert!(!refused.contains("sk-proj"), "{refused}");
        std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
        assert!(keychain.enter_login_of("plan", "codex").is_ok());
        // A token let go of under the name does not touch the directory, which is no token account's.
        std::fs::write(dir.path().join("item-plan"), "sk-proj-1").unwrap();
        keychain
            .let_go("plan", AccountKind::Token, "codex")
            .expect("the token is let go of");
        assert!(logins.dir("plan").exists(), "a token's let-go leaves a login directory");
        keychain.let_go("plan", AccountKind::Login, "codex").expect("let go of");
        assert!(
            !logins.dir("plan").exists(),
            "the login directory is gone with its account"
        );
        assert!(
            keychain.enter_login_of("plan", "codex").is_err(),
            "no directory is gone"
        );
        let plain = Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil());
        assert!(plain.enter_login_of("plan", "codex").is_err());
        assert!(plain.prepare_login("plan", "codex").is_err());
    }

    // Each takes a few milliseconds: a shell script that is not run. An account of a login directory is run in, made in
    // and let go of through the login directory of the program it was added for, though the keychain was made for no
    // program in use: one named for Codex is entered through Codex's, and one named for a program with none is refused
    // naming it. Fails where such an account cannot be entered or removed, or is entered through another program's.
    #[test]
    fn an_account_of_a_login_directory_is_run_in_the_login_directory_of_the_program_it_was_added_for() {
        let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let codex: std::sync::Arc<dyn program::Program> = std::sync::Arc::new(codex::Codex);
        let logins = Logins::new(data.path(), &codex, "codex").expect("codex has logins");
        logins.prepare("plan").expect("its directory is made");
        std::fs::write(logins.dir("plan").join("auth.json"), "{}").unwrap();
        let keychain =
            Keychain::new(&stand_in(dir.path()), &uuid::Uuid::nil()).with_logins_of("codex", Some(logins.clone()));
        assert!(keychain.enter_login_of("plan", "codex").is_ok());
        let claude = keychain.enter_login_of("plan", "claude").expect_err("claude has none");
        assert!(claude.contains("claude has no login accounts"), "{claude}");
        // Removed while a start runs in its directory, it is refused; once the start ends, it is let go of, with no
        // login directories of the program the engine runs.
        let held = keychain.enter_login_of("plan", "codex").unwrap();
        assert!(
            keychain.let_go("plan", AccountKind::Login, "codex").is_err(),
            "a start still runs"
        );
        drop(held);
        assert_eq!(keychain.let_go("plan", AccountKind::Login, "codex"), Ok(()));
        assert!(!logins.dir("plan").exists());
    }
}
