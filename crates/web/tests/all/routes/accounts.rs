//! The accounts of the Settings view, asked as the page asks them, through the engine's loop: an account is added once
//! its token is checked, kept where the service takes it or it is at its usage limit and not where the service refuses
//! it or it could not be checked; taken at once; removed with its token where it is not the one in use. The page is
//! told what the service last said of each account's usage, and looks under each not heard of lately as it opens; and
//! the command that makes a token. No answer holds a token.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::http::StatusCode;
use decide::run::Failure;
use driver::{Found, LOOK_AFTER_MS, Said, Window};
use serde_json::{Value, json};
use service::{
    Account, AccountProgram, Heard, KeptTokens, Outside, Scripted, Service, Token, Tokens, TokioClock, YEAR_MS,
};
use store::{AccountAct, AccountRecord, AccountTaker, Storage, Store};
use web::settings::Install;

use crate::routes::{START, get_json, post, post_text, trial_flow, trial_has, trial_script};

/// The route of the accounts.
const PATH: &str = "/api/v1/settings/accounts";

/// The length of the week's cycle.
const WEEK_MS: u64 = 7 * 24 * 3_600_000;

/// The week's window of usage, so much of it used, the service letting calls through in it or not.
fn week(utilization: f64, allowed: bool) -> Said {
    Said::Windows(vec![Window {
        name: "seven_day".to_string(),
        utilization: Some(utilization),
        resets: Some(work::Time(START + WEEK_MS)),
        allowed,
        length: None,
        lapses: true,
        refused: !allowed,
    }])
}

/// The week's window as a program that says how long a cycle is gives it, so much of it used and the service letting
/// calls through: the cycle's length is what the pace of its use is worked out from.
fn week_of_a_cycle(utilization: f64) -> Said {
    Said::Windows(vec![Window {
        name: "seven_day".to_string(),
        utilization: Some(utilization),
        resets: Some(work::Time(START + WEEK_MS)),
        allowed: true,
        length: Some(WEEK_MS),
        lapses: true,
        refused: false,
    }])
}

/// The outside of these tests: every check under an account finds it well, and says a third of its week used; and a
/// token is refused by the service, at its usage limit, saying its week used up, or not checked for want of the
/// network, as its text says, else taken, saying a tenth of its week used; at the limit, one whose text says `silent`
/// names no window. A login is refused, at its usage limit, or taken as its account's name says `refused` or `limited`,
/// and says no usage, as a program does that reports none. A refusal's words hold no token, as the
/// check gives them. It counts the checks taken under an account, each of which would spend a short request.
#[derive(Default)]
struct ByToken {
    checks: AtomicUsize,
    /// How many logins were checked under their directories, each of which would run the program there.
    logins: AtomicUsize,
    /// The program each check of an account to add, or of an account under a look, was made with, as `token claude`,
    /// `login codex` or `look codex`, in the order they were asked.
    asked: Mutex<Vec<String>>,
    /// How much of its week a program that says the length of a cycle finds used under an account, in place of a third
    /// of it, as the checks of accounts under a look are answered; none while the program says no length.
    used: Mutex<Option<f64>>,
}

impl ByToken {
    /// Notes the kind of the check and the program it was asked with.
    fn note(&self, what: &str, program: &str) {
        // default: a poisoned lock is taken as it stands; the list only grows.
        self.asked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(format!("{what} {program}"));
    }

    /// Has the checks under accounts that follow find this much of the week used, with its cycle's length said.
    fn find_used(&self, used: f64) {
        // default: a poisoned lock is taken as it stands; it holds a number.
        *self.used.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(used);
    }

    /// What the checks were asked with, in order.
    fn asked(&self) -> Vec<String> {
        self.asked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl Outside for ByToken {
    fn check(&self, account: Option<Account>) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        if let Some(account) = &account {
            self.note("look", &account.program);
        }
        let used = *self.used.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Box::pin(async move {
            match account {
                Some(account) if account.name.contains("lapsed") => Found::Down {
                    failure: Failure::CannotRun,
                    why: "the login of the account lapsed cannot be run in: it holds no sign-in (auth.json)"
                        .to_string(),
                    resets: None,
                }
                .into(),
                Some(account) if account.name.contains("away") => Found::Down {
                    failure: Failure::Offline,
                    why: "The network does not reach the agents' service.".to_string(),
                    resets: None,
                }
                .into(),
                Some(_) => Heard {
                    found: Found::Well,
                    usage: Some(used.map_or_else(|| week(0.3, true), week_of_a_cycle)),
                    observations: None,
                    not_read: None,
                    observed: None,
                },
                None => Found::Down {
                    failure: Failure::CannotRun,
                    why: "No account is in use: choose one on the Settings view.".to_string(),
                    resets: None,
                }
                .into(),
            }
        })
    }

    fn check_login(&self, program: &str, account: String) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        self.logins.fetch_add(1, Ordering::SeqCst);
        self.note("login", program);
        let found = if account.contains("refused") {
            Found::Down {
                failure: Failure::CannotRun,
                why: "the login of the account cannot be run in: no sign-in (auth.json)".to_string(),
                resets: None,
            }
        } else if account.contains("limited") {
            Found::Down {
                failure: Failure::UsageLimit,
                why: "You've hit your usage limit".to_string(),
                resets: Some(work::Time(START + 3_600_000)),
            }
        } else if account.contains("away") {
            Found::Down {
                failure: Failure::Offline,
                why: "The network does not reach the agents' service.".to_string(),
                resets: None,
            }
        } else {
            Found::Well
        };
        Box::pin(async move { Heard::from(found) })
    }

    fn check_token(&self, program: &str, token: Token) -> Pin<Box<dyn Future<Output = Heard> + Send + '_>> {
        self.note("token", program);
        let secret = token.secret();
        let found = if secret.contains("refused") {
            Found::Down {
                failure: Failure::CannotRun,
                why: "Invalid bearer token …".to_string(),
                resets: None,
            }
        } else if secret.contains("limited") {
            Found::Down {
                failure: Failure::UsageLimit,
                why: "You've hit your limit".to_string(),
                resets: Some(work::Time(START + 3_600_000)),
            }
        } else if secret.contains("offline") {
            Found::Down {
                failure: Failure::Offline,
                why: "The network does not reach the agents' service.".to_string(),
                resets: None,
            }
        } else {
            Found::Well
        };
        // At the limit, a token whose text says `silent` names no window.
        let silent = secret.contains("silent");
        let usage = match &found {
            Found::Well => Some(week(0.1, true)),
            Found::Down {
                failure: Failure::UsageLimit,
                resets,
                ..
            } if silent => Some(Said::Limit { resets: *resets }),
            Found::Down {
                failure: Failure::UsageLimit,
                ..
            } => Some(week(1.0, false)),
            Found::Down { .. } => None,
        };
        Box::pin(async move {
            Heard {
                found,
                usage,
                observations: None,
                not_read: None,
                observed: None,
            }
        })
    }
}

/// Claude as an account may be added for it: a token got by its command, lasting a year, no login, usage said of a token.
fn claude_program() -> AccountProgram {
    AccountProgram {
        name: "claude".to_string(),
        adding: "Run `claude setup-token` while the browser is signed in to that account, and paste the token it \
                 prints."
            .to_string(),
        life_ms: Some(YEAR_MS),
        login_command: None,
        usage_by_token: true,
        usage_by_login: true,
    }
}

/// Codex as an account may be added for it: a login signed in by this command, no end to a token, usage said of a login
/// and none of an API key.
fn codex_program(login: &str) -> AccountProgram {
    AccountProgram {
        name: "codex".to_string(),
        adding: "Paste an OpenAI API key.".to_string(),
        life_ms: None,
        login_command: Some(login.to_string()),
        usage_by_token: false,
        usage_by_login: true,
    }
}

/// The routes of the settings over the engine's loop on the trial flow, the tokens kept by `tokens`, an account to be
/// added for Claude, which the engine runs; with the directory the store is in.
fn serving(tokens: Arc<KeptTokens>) -> (Router, tempfile::TempDir) {
    let (router, dir, _) = serving_counted(tokens);
    (router, dir)
}

/// The routes [`serving`] gives, with the outside, which counts its checks.
fn serving_counted(tokens: Arc<KeptTokens>) -> (Router, tempfile::TempDir, Arc<ByToken>) {
    serving_holding(tokens, &[])
}

/// The routes [`serving`] gives, over a store that holds these records of accounts already.
fn serving_holding(tokens: Arc<KeptTokens>, records: &[AccountRecord]) -> (Router, tempfile::TempDir, Arc<ByToken>) {
    serving_for(tokens, records, vec![claude_program()])
}

/// The routes [`serving`] gives, an account being added for each of these programs, the engine running Claude.
fn serving_for(
    tokens: Arc<KeptTokens>,
    records: &[AccountRecord],
    programs: Vec<AccountProgram>,
) -> (Router, tempfile::TempDir, Arc<ByToken>) {
    let (router, dir, by_token, _) = serving_over(tokens, records, programs);
    (router, dir, by_token)
}

/// The routes [`serving_for`] gives, with the engine's loop's handle, to serve the items over the same loop.
fn serving_over(
    tokens: Arc<KeptTokens>,
    records: &[AccountRecord],
    programs: Vec<AccountProgram>,
) -> (Router, tempfile::TempDir, Arc<ByToken>, service::Handle) {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().join("store.sqlite")).unwrap();
    for record in records {
        store.keep_account(record).unwrap();
    }
    let mut carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    let kept: Arc<dyn Tokens> = tokens;
    let by_token = Arc::new(ByToken::default());
    let outside: Arc<dyn Outside> = by_token.clone();
    carriers.tokens = kept;
    carriers.outside = outside;
    carriers.account_programs = programs;
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    let clock = Arc::new(TokioClock::new(work::Time(START)));
    let (service, inbox) = Service::open(
        Box::new(store),
        vec![flow],
        carriers,
        clock,
        driver::Launch::new("test", &["claude", "codex"]),
    )
    .unwrap();
    let handle = service.handle();
    tokio::spawn(service.run(inbox));
    let router = settings_over(&dir, handle.clone());
    (router, dir, by_token, handle)
}

fn settings_over(dir: &tempfile::TempDir, handle: service::Handle) -> Router {
    let file = dir.path().join("install.toml");
    std::fs::write(&file, "[agents]\ncommand = \"claude\"\n").unwrap();
    let install = Install {
        file,
        read: Box::new(|_| Ok(json!({}))),
        running: json!({ "agents": { "command": "claude" } }),
        declarations: Box::new(Default::default),
        git: Box::new(|_, _| Err(std::io::Error::other("git is not used here"))),
        programs: Vec::new(),
        raised: Vec::new(),
        keys: Vec::new(),
        start: Box::new(|_| web::settings::StartReading::default()),
    };
    web::settings::router(install, handle)
}

/// The routes of the items, over the engine's loop whose handle this is.
fn items_over(handle: service::Handle) -> Router {
    let levels = crate::routes::levels();
    let cache = Arc::new(web::items_cache::ItemsCache::bounded(
        handle.clone(),
        levels.clone(),
        web::items_cache::BOUND_MS,
    ));
    let flows = web::Flows::dirs(
        crate::routes::trial_dir().join("flow"),
        Box::new(crate::routes::trial_has),
    );
    web::with_works_over(
        flows,
        cache,
        handle,
        levels,
        crate::routes::projects(),
        crate::routes::times(),
        (
            web::talks::Talks::none(),
            web::overseer_messages::OverseerMessages::none(),
        ),
    )
}

fn add(name: &str, token: &str) -> Value {
    json!({ "kind": "add", "program": "claude", "name": name, "token": token })
}

fn add_login(program: &str, name: &str) -> Value {
    json!({ "kind": "addLogin", "program": program, "name": name })
}

fn act(kind: &str, name: &str) -> Value {
    json!({ "kind": kind, "name": name })
}

/// The names of the accounts the page lists, in order.
fn names(page: &Value) -> Vec<String> {
    (page["accounts"].as_array().expect("the accounts"))
        .iter()
        .map(|a| a["name"].as_str().expect("a name").to_string())
        .collect()
}

/// What a route answered where nothing is done.
fn nothing() -> Value {
    json!({ "atLimit": false, "resets": null, "notLetGo": null })
}

// Every way an adding goes: a token the service refuses is not kept, the service's words said without it; one that
// could not be checked is not kept, saying why; a working one is kept and listed, its token lasting a year from when it
// was added; one at its usage limit is kept, saying its reset; a name taken, and one that is no name, are refused; and
// a body that cannot be read is refused in words that hold nothing of it. No answer holds a token.
#[tokio::test(start_paused = true)]
async fn an_account_is_added_once_its_token_is_checked_and_no_answer_holds_a_token() {
    let tokens = Arc::new(KeptTokens::new());
    let (router, _dir) = serving(tokens.clone());
    let mut answers: Vec<String> = Vec::new();
    let page = get_json(&router, PATH).await;
    assert_eq!(page["accounts"], json!([]));
    assert_eq!(page["inUse"], Value::Null);
    assert_eq!(page.get("directory"), None, "no directory's sign-in is shown");
    assert_eq!(
        page.get("inUseProgram"),
        None,
        "no setting and no field names a program for every round"
    );
    assert_eq!(
        page["programs"],
        json!([{
            "name": "claude",
            "adding": "Run `claude setup-token` while the browser is signed in to that account, and paste the token it prints.",
            "login": null,
            "usageByToken": true,
            "usageByLogin": true
        }])
    );
    assert_eq!(page["closed"], Value::Null);
    let (status, said) = post(&router, PATH, &add("home", "sk-ant-oat01-refused")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let error = said["error"].as_str().expect("why").to_string();
    assert!(
        error.starts_with("No account was added: the service refused the token: Invalid bearer token"),
        "{error}"
    );
    answers.push(said.to_string());
    let (status, said) = post(&router, PATH, &add("away", "sk-ant-oat01-offline")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let error = said["error"].as_str().expect("why").to_string();
    assert!(error.contains("could not be checked, so it was not kept"), "{error}");
    answers.push(said.to_string());
    assert_eq!(tokens.names(), Vec::<String>::new(), "neither was kept");
    let (status, said) = post(&router, PATH, &add("work", "sk-ant-oat01-good")).await;
    assert_eq!((status, said.clone()), (StatusCode::OK, nothing()));
    answers.push(said.to_string());
    let (status, said) = post(&router, PATH, &add("max", "sk-ant-oat01-limited")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        said,
        json!({ "atLimit": true, "resets": START + 3_600_000, "notLetGo": null })
    );
    answers.push(said.to_string());
    assert_eq!(tokens.names(), ["max", "work"]);
    // A name taken is refused, and the token kept under it is left as it was.
    let (status, said) = post(&router, PATH, &add("work", "sk-ant-oat01-another")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        said["error"].as_str().is_some_and(
            |e| e.contains("account named work is added already, for claude: give the new one another name")
        )
    );
    answers.push(said.to_string());
    assert_eq!(
        tokens.token("work").map(|t| t.secret().to_string()),
        Ok("sk-ant-oat01-good".to_string())
    );
    let (status, said) = post(&router, PATH, &add("Work!", "sk-ant-oat01-good")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    answers.push(said.to_string());
    // A paste that is no token's shape is refused at once, before it is checked, in words that hold nothing of it.
    for token in ["", "sk-ant-oat01 good"] {
        let (status, said) = post(&router, PATH, &add("pasted", token)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            said["error"],
            "No account was added: the token is empty, or holds a space or a control character: copy it again whole."
        );
        answers.push(said.to_string());
    }
    let (status, said) = post_text(
        &router,
        PATH,
        r#"{"kind": "add", "program": "claude", "token": "sk-ant-oat01-good"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        said["error"],
        "The act cannot be read: it is no adding, taking or removing of an account."
    );
    answers.push(said.to_string());
    let page = get_json(&router, PATH).await;
    assert_eq!(names(&page), ["work", "max"]);
    let work = &page["accounts"][0];
    assert_eq!(work["lasts"].as_u64(), work["added"].as_u64().map(|at| at + YEAR_MS));
    assert_eq!(work["limited"], Value::Null);
    assert_eq!(
        work["program"], "claude",
        "the page says which program the account was added for"
    );
    answers.push(page.to_string());
    for answer in &answers {
        assert!(!answer.contains("sk-ant"), "an answer holds a token: {answer}");
    }
}

// A token the keychain cannot keep, though the service took it, is not recorded as an account: the page says the
// keychain's words without the token, and no account stands that has no token to run under. Taken up again when the
// keychain keeps, it is added. Fails where the account is recorded before its token is kept.
#[tokio::test(start_paused = true)]
async fn a_token_the_keychain_cannot_keep_is_no_account_and_the_page_says_the_keychains_words() {
    let tokens = Arc::new(KeptTokens::new());
    let (router, _dir) = serving(tokens.clone());
    tokens.fail_keeping(Some(
        "the login keychain did not keep the token: User interaction is not allowed",
    ));
    let (status, said) = post(&router, PATH, &add("work", "sk-ant-oat01-good")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        said["error"],
        "No account was added: the login keychain did not keep the token: User interaction is not allowed."
    );
    assert!(!said.to_string().contains("sk-ant"), "{said}");
    assert_eq!(names(&get_json(&router, PATH).await), Vec::<String>::new());
    assert_eq!(tokens.names(), Vec::<String>::new());
    tokens.fail_keeping(None);
    assert_eq!(
        post(&router, PATH, &add("work", "sk-ant-oat01-good")).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(names(&get_json(&router, PATH).await), ["work"]);
}

// A name that is a path, or is no name, is refused for a login before the check is made or anything is recorded, in
// words that name the rule: a login's name is a part of the path of its directory. Fails where a name that goes
// elsewhere is checked or recorded.
#[tokio::test(start_paused = true)]
async fn a_login_whose_name_is_a_path_is_refused_and_nothing_is_recorded() {
    let tokens = Arc::new(KeptTokens::new());
    let (router, _dir, outside) = serving_for(
        tokens.clone(),
        &[],
        vec![claude_program(), codex_program("codex login")],
    );
    for name in ["../outside", "/etc", "Work", "a b", ""] {
        let (status, said) = post(&router, PATH, &add_login("codex", name)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{name:?}");
        assert!(
            said["error"]
                .as_str()
                .is_some_and(|e| e.contains("is no account's name")),
            "{name:?}: {said}"
        );
    }
    assert_eq!(names(&get_json(&router, PATH).await), Vec::<String>::new());
    assert_eq!(
        outside.logins.load(Ordering::SeqCst),
        0,
        "a login was checked in its directory"
    );
}

// An account of a login directory is added once the check under its directory passes, with no token kept: a sign-in
// the program cannot run in is refused with its words and records nothing, one at its usage limit is added saying its
// reset, one well is added; it is listed as a login, lasting until no time since the program renews it, beside a token's
// account that lasts a year; the page gives the command that signs the program in and says that the program reports
// usage of a login and none of an API key; and the account can be removed, and taken as the one in use whichever program it was added for. Fails
// where a login is given a token's end, or is listed as a token, or is added though its check fails, or a login of
// another program is not taken.
#[tokio::test(start_paused = true)]
async fn an_account_of_a_login_is_added_once_its_directory_is_checked_and_listed_without_an_end() {
    let command = "mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login";
    let tokens = Arc::new(KeptTokens::new());
    let (router, _dir, _) = serving_for(tokens.clone(), &[], vec![claude_program(), codex_program(command)]);
    let page = get_json(&router, PATH).await;
    assert_eq!(page["programs"][1]["name"], "codex");
    assert_eq!(page["programs"][1]["login"], command);
    assert_eq!(
        (
            page["programs"][1]["usageByToken"].as_bool(),
            page["programs"][1]["usageByLogin"].as_bool()
        ),
        (Some(false), Some(true)),
        "an API key has no usage windows and a login has"
    );
    assert_eq!(
        page["programs"][0]["login"],
        Value::Null,
        "the program the engine runs has no logins"
    );
    let login = |name: &str| add_login("codex", name);
    let (status, said) = post(&router, PATH, &login("refused")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        said["error"],
        "No account was added: the login was refused: the login of the account cannot be run in: no sign-in \
         (auth.json)."
    );
    assert_eq!(
        names(&get_json(&router, PATH).await),
        Vec::<String>::new(),
        "nothing was recorded"
    );
    // A login whose check could not be made, the network not reaching the service, is not added either, saying why and
    // that it is to be added again.
    let (status, said) = post(&router, PATH, &login("away")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        said["error"],
        "No account was added: the login could not be checked, so it was not added: The network does not reach the \
         agents' service.; add it again."
    );
    assert_eq!(
        names(&get_json(&router, PATH).await),
        Vec::<String>::new(),
        "an unchecked login was not recorded"
    );
    assert_eq!(post(&router, PATH, &login("plan")).await, (StatusCode::OK, nothing()));
    let (status, said) = post(&router, PATH, &login("limited")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        said,
        json!({ "atLimit": true, "resets": START + 3_600_000, "notLetGo": null })
    );
    assert_eq!(
        post(&router, PATH, &add("key", "sk-ant-oat01-good")).await,
        (StatusCode::OK, nothing())
    );
    let (status, said) = post(&router, PATH, &login("plan")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        said["error"].as_str().is_some_and(
            |e| e.contains("account named plan is added already, for codex: give the new one another name")
        ),
        "{said}"
    );
    let page = get_json(&router, PATH).await;
    assert_eq!(names(&page), ["plan", "limited", "key"]);
    let kinds: Vec<(Value, Value)> = (page["accounts"].as_array().expect("the accounts"))
        .iter()
        .map(|a| (a["login"].clone(), a["lasts"].clone()))
        .collect();
    assert_eq!(
        kinds[0],
        (json!(true), Value::Null),
        "a login has no end the engine knows"
    );
    assert_eq!(kinds[1], (json!(true), Value::Null));
    assert_eq!(kinds[2].0, json!(false));
    assert!(kinds[2].1.is_u64(), "a token lasts a year");
    assert_eq!(tokens.names(), ["key"], "no token was kept for a login");
    assert_eq!(
        post(&router, PATH, &act("take", "plan")).await,
        (StatusCode::OK, nothing()),
        "an account of a login is taken whichever program it was added for"
    );
    assert_eq!(get_json(&router, PATH).await["inUse"], "plan");
    assert_eq!(
        post(&router, PATH, &act("take", "key")).await,
        (StatusCode::OK, nothing()),
        "an account of a token is taken as well"
    );
    assert_eq!(
        post(&router, PATH, &act("remove", "limited")).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(names(&get_json(&router, PATH).await), ["plan", "key"]);
}

// The program an account is added for is the one the owner names: a token and a login for Codex are checked with Codex
// while the account in use is Claude's, are recorded and listed as Codex's, are looked under with Codex, may be taken as
// the account in use, which is then of Codex, and are removed with their token; a program the carriers do not offer is
// refused naming those that are. Fails where the check or the record takes the program of the account in use, an
// account of another program is not listed, taken or removed, or what keeps the tokens is not told the program each
// removed account was added for.
#[tokio::test(start_paused = true)]
async fn an_account_is_added_for_the_program_the_owner_names_whichever_the_engine_runs() {
    let tokens = Arc::new(KeptTokens::new());
    let (router, _dir, outside) = serving_for(
        tokens.clone(),
        &[],
        vec![claude_program(), codex_program("codex login")],
    );
    let key = json!({ "kind": "add", "program": "codex", "name": "api", "token": "sk-proj-good" });
    assert_eq!(post(&router, PATH, &key).await, (StatusCode::OK, nothing()));
    assert_eq!(
        post(&router, PATH, &add_login("codex", "plan")).await,
        (StatusCode::OK, nothing())
    );
    let gemini = json!({ "kind": "add", "program": "gemini", "name": "g", "token": "x-1" });
    let (status, said) = post(&router, PATH, &gemini).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        said["error"]
            .as_str()
            .is_some_and(|e| e.contains("agents' program \"gemini\"") && e.contains("claude, codex")),
        "{said}"
    );
    assert_eq!(outside.asked(), ["token codex", "login codex"]);
    let page = get_json(&router, PATH).await;
    assert_eq!(names(&page), ["api", "plan"]);
    let programs: Vec<&str> = (page["accounts"].as_array().unwrap())
        .iter()
        .map(|a| a["program"].as_str().unwrap())
        .collect();
    assert_eq!(programs, ["codex", "codex"]);
    assert_eq!(page["inUse"], Value::Null);
    assert_eq!(
        page["accounts"][0]["lasts"],
        Value::Null,
        "Codex says its token has no end"
    );
    assert_eq!(tokens.names(), ["api"]);
    // The account of a program other than the account in use's is looked under, with its program.
    tokio::time::advance(std::time::Duration::from_millis(LOOK_AFTER_MS + 1)).await;
    let (status, looking) = post(&router, "/api/v1/settings/accounts/look", &json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(looking, json!({ "looking": ["api", "plan"] }));
    let mut page = get_json(&router, PATH).await;
    for _ in 0..100 {
        if !(page["accounts"].as_array().unwrap())
            .iter()
            .any(|a| a["usage"]["looking"] == true)
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        page = get_json(&router, PATH).await;
    }
    assert_eq!(outside.asked()[2..], ["look codex", "look codex"]);
    // Either is taken as the account in use, whichever program it is of, and the account in use is the latest taken.
    assert_eq!(
        post(&router, PATH, &act("take", "api")).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(get_json(&router, PATH).await["inUse"], "api");
    assert_eq!(
        post(&router, PATH, &act("take", "plan")).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(get_json(&router, PATH).await["inUse"], "plan");
    assert_eq!(
        post(&router, PATH, &act("remove", "api")).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(names(&get_json(&router, PATH).await), ["plan"]);
    assert_eq!(tokens.names(), Vec::<String>::new(), "its token is let go of");
    // What keeps the tokens is told each removed account's program, which is not Claude's: a login's directory is the one
    // of the program it was added for. The account in use is first changed to one that is Claude's.
    assert_eq!(
        post(&router, PATH, &add("key", "sk-ant-oat01-good")).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(
        post(&router, PATH, &act("take", "key")).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(
        post(&router, PATH, &act("remove", "plan")).await,
        (StatusCode::OK, nothing())
    );
    // A removal lets go of every account removed so far, until its token is gone, so the first is asked for twice.
    let mut let_go = tokens.let_go_of();
    let_go.dedup();
    assert_eq!(
        let_go,
        [
            ("api".to_string(), store::AccountKind::Token, "codex".to_string()),
            ("plan".to_string(), store::AccountKind::Login, "codex".to_string())
        ]
    );
}

// A token that has no end, as an API key has none, is listed with no time it lasts until, never one made up from a
// life it does not have. Fails where every token is given an end.
#[tokio::test(start_paused = true)]
async fn an_account_whose_token_has_no_end_lasts_until_no_time() {
    let tokens = Arc::new(KeptTokens::new());
    let endless = AccountProgram {
        life_ms: None,
        ..claude_program()
    };
    let (router, _dir, _) = serving_for(tokens.clone(), &[], vec![endless]);
    let (status, _) = post(&router, PATH, &add("work", "sk-ant-oat01-good")).await;
    assert_eq!(status, StatusCode::OK);
    let page = get_json(&router, PATH).await;
    assert_eq!(names(&page), ["work"]);
    assert_eq!(page["accounts"][0]["lasts"], Value::Null);
    assert!(page["accounts"][0]["added"].is_u64());
}

// The owner takes an account, which the page then says is in use, and removes another, whose token is let go of; the
// one in use cannot be removed, and an account there is none of can be neither taken nor removed. A token that could
// not be let go of is said, and let go of at the next removal.
#[tokio::test(start_paused = true)]
async fn an_account_is_taken_at_once_and_one_not_in_use_is_removed_with_its_token() {
    let tokens = Arc::new(KeptTokens::new());
    let (router, _dir) = serving(tokens.clone());
    for name in ["work", "home"] {
        assert_eq!(
            post(&router, PATH, &add(name, "sk-ant-oat01-good")).await.0,
            StatusCode::OK
        );
    }
    assert_eq!(
        post(&router, PATH, &act("take", "work")).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(get_json(&router, PATH).await["inUse"], "work");
    let (status, said) = post(&router, PATH, &act("remove", "work")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        said["error"]
            .as_str()
            .is_some_and(|e| e.contains("agents run under work: take another account first")),
        "{said}"
    );
    tokens.hold(Some("User interaction is not allowed."));
    assert_eq!(
        post(&router, PATH, &act("remove", "home")).await,
        (
            StatusCode::OK,
            json!({ "atLimit": false, "resets": null, "notLetGo": "home: User interaction is not allowed." })
        )
    );
    assert_eq!(tokens.names(), ["home", "work"], "its token is held");
    assert_eq!(names(&get_json(&router, PATH).await), ["work"]);
    tokens.hold(None);
    assert_eq!(
        post(&router, PATH, &add("other", "sk-ant-oat01-good")).await.0,
        StatusCode::OK
    );
    assert_eq!(
        post(&router, PATH, &act("remove", "other")).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(tokens.names(), ["work"], "the removed accounts' tokens are let go of");
    for kind in ["take", "remove"] {
        let (status, said) = post(&router, PATH, &act(kind, "home")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(
            said["error"]
                .as_str()
                .is_some_and(|e| e.contains("no account named home")),
            "{said}"
        );
    }
}

// Where what keeps the tokens can keep and give none, as where the keychain's program is missing, the page is told why,
// and an adding and a taking are refused in those words, nothing kept and nothing taken.
#[tokio::test(start_paused = true)]
async fn no_account_is_added_or_taken_while_what_keeps_the_tokens_refuses_one() {
    let why = "/usr/bin/security is not on this system, and no token can be kept in the login keychain";
    let tokens = Arc::new(KeptTokens::new());
    let (router, _dir) = serving(tokens.clone());
    assert_eq!(
        post(&router, PATH, &add("work", "sk-ant-oat01-good")).await.0,
        StatusCode::OK
    );
    tokens.refuse(Some(why));
    assert_eq!(get_json(&router, PATH).await["closed"], why);
    let refused = (
        StatusCode::UNPROCESSABLE_ENTITY,
        json!({ "error": format!("No account can be added or taken: {why}.") }),
    );
    assert_eq!(post(&router, PATH, &add("home", "sk-ant-oat01-good")).await, refused);
    assert_eq!(post(&router, PATH, &act("take", "work")).await, refused);
    assert_eq!(tokens.names(), ["work"]);
    assert_eq!(get_json(&router, PATH).await["inUse"], Value::Null);
}

/// The usage of the account of this name as the page lists it.
fn usage_of(page: &Value, name: &str) -> Value {
    let accounts = page["accounts"].as_array().expect("the accounts");
    let account = accounts.iter().find(|a| a["name"] == name).expect("the account");
    account["usage"].clone()
}

/// The week's window as the page is given it.
fn week_shown(utilization: f64, allowed: bool) -> Value {
    json!([{
        "name": "seven_day",
        "utilization": utilization,
        "resets": START + 7 * 24 * 3_600_000,
        "allowed": allowed,
        "refused": !allowed,
        "lapses": true,
    }])
}

// Each account shows what the service last said of its usage: the check of its token says it as it is added, at its
// limit as well, where it names no window too; and reading the page spends nothing, no check being taken. Opening the
// accounts looks under each not heard of lately, none within five minutes of the last word on it; the page, read again
// once the looks are back, shows what they heard. Milliseconds of the paused clock, nothing run: the one test of what
// the route spends and shows.
#[tokio::test(start_paused = true)]
async fn each_account_shows_the_services_latest_word_on_its_usage_and_an_opening_looks_under_the_stale() {
    const LOOK: &str = "/api/v1/settings/accounts/look";
    let (router, _dir, outside) = serving_counted(Arc::new(KeptTokens::new()));
    let added = [
        ("work", "sk-ant-oat01-good"),
        ("max", "sk-ant-oat01-limited"),
        ("spent", "sk-ant-oat01-limited-silent"),
    ];
    for (name, token) in added {
        assert_eq!(post(&router, PATH, &add(name, token)).await.0, StatusCode::OK);
    }
    for _ in 0..3 {
        get_json(&router, PATH).await;
    }
    let page = get_json(&router, PATH).await;
    assert_eq!(outside.checks.load(Ordering::SeqCst), 0, "reading spends nothing");
    let work = usage_of(&page, "work");
    assert_eq!(work["windows"], week_shown(0.1, true));
    assert_eq!(
        (
            work["looking"].clone(),
            work["failed"].clone(),
            work["cannotRun"].clone()
        ),
        (json!(false), Value::Null, json!(false))
    );
    assert_eq!(
        usage_of(&page, "max")["windows"],
        week_shown(1.0, false),
        "a window the service refuses"
    );
    let spent = usage_of(&page, "spent");
    assert_eq!(spent["windows"], json!([]), "refused naming no window");
    // Each account's windows are given with the time they were read at: the engine's clock at the check that said them,
    // none where no window was named, whatever else the service said of the account.
    let read_at = |page: &Value, name: &str| usage_of(page, name)["readAt"].clone();
    for name in ["work", "max"] {
        let at = read_at(&page, name)
            .as_u64()
            .unwrap_or_else(|| panic!("{name}'s windows have no time read"));
        assert!(
            (START..START + LOOK_AFTER_MS).contains(&at),
            "{name} was read at {at}, not as it was added"
        );
    }
    assert_eq!(read_at(&page, "spent"), Value::Null, "no window named, so none read");
    // What says an account is at its limit is one answer: the week it names, or the refusal of the whole account, until
    // when it resets; none for an account the service lets run.
    let limited = |name: &str| {
        let accounts = page["accounts"].as_array().expect("the accounts");
        accounts.iter().find(|a| a["name"] == name).expect("the account")["limited"].clone()
    };
    assert_eq!(limited("work"), Value::Null);
    assert_eq!(limited("max"), json!({ "resets": START + 7 * 24 * 3_600_000 }));
    assert_eq!(limited("spent"), json!({ "resets": START + 3_600_000 }));
    // All were heard of just now: no look.
    assert_eq!(
        post(&router, LOOK, &json!({})).await,
        (StatusCode::OK, json!({ "looking": [] }))
    );
    tokio::time::advance(std::time::Duration::from_millis(LOOK_AFTER_MS + 1)).await;
    assert_eq!(
        post(&router, LOOK, &json!({})).await,
        (StatusCode::OK, json!({ "looking": ["work", "max", "spent"] }))
    );
    let mut page = get_json(&router, PATH).await;
    for _ in 0..100 {
        if !page["accounts"]
            .as_array()
            .expect("the accounts")
            .iter()
            .any(|a| a["usage"]["looking"] == true)
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        page = get_json(&router, PATH).await;
    }
    assert_eq!(outside.checks.load(Ordering::SeqCst), 3, "a look under each");
    for name in ["work", "max", "spent"] {
        assert_eq!(
            usage_of(&page, name)["windows"],
            week_shown(0.3, true),
            "{name} looked under"
        );
        let at = usage_of(&page, name)["readAt"].as_u64();
        assert!(
            at.is_some_and(|at| at > START + LOOK_AFTER_MS),
            "{name}'s windows are those of the look, read at {at:?}"
        );
        let account = page["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["name"] == name)
            .unwrap();
        assert_eq!(
            account["limited"],
            Value::Null,
            "{name} was found able to run by the look"
        );
    }
}

// Settings shows the limit that the account's round met, without looking up when the wait first began.
#[cfg(debug_assertions)]
#[test]
fn settings_reads_the_latest_failure_for_the_accounts_limit() {
    use engine::{Event, Spent};
    use work::{RanOn, Time};

    use super::system::{add_trial_work, one_slot_driver, round_of};

    let (mut driver, _dir) = one_slot_driver();
    let number = add_trial_work(&mut driver, "trial", START);
    crate::routes::open_work(&mut driver, Time(START), number);
    let run = round_of(&driver, number);
    let on = RanOn {
        program: "claude".to_string(),
        level: "2".to_string(),
        model: "opus".to_string(),
        effort: None,
        directory: None,
        account: Some("in-use".to_string()),
    };
    driver
        .happened(Time(START), number, Event::Ran { run, attempt: 1, on })
        .expect("the try begins");
    let now = Time(START + 1);
    let resets = Time(START + WEEK_MS);
    let failed = Event::Failed {
        run,
        failure: Failure::UsageLimit,
        why: "The account reached its usage limit.".to_string(),
        resets: Some(resets),
        hindrance: None,
        spent: Spent::NOTHING,
    };
    driver.happened(now, number, failed).expect("the try meets the limit");
    let (accounts, reads) = driver::fork_reads::count(|| web::settings::accounts_of(&driver, now));
    let account = accounts
        .iter()
        .find(|account| account.name == "in-use")
        .expect("the account is shown");
    assert_eq!(
        account.limited.as_ref().expect("its round met the limit").resets,
        Some(resets.0)
    );
    assert_eq!(reads.earliest_searches, 0, "Settings only needs the latest failure");
    assert_eq!(reads.failures, 1, "Settings reads the latest failure");
}

// A look under an account that finds the program cannot run under it says so on the page, apart from its words: that is
// what signing a login in again mends. One that finds the network down is a failure too, in its words, and is not that:
// the page does not tell the owner to sign in again for a network that is down. Milliseconds of the paused clock,
// nothing run. Fails where every failed look says the program could not run, or none does.
#[tokio::test(start_paused = true)]
async fn a_failed_look_says_whether_the_program_could_not_run_under_the_account() {
    const LOOK: &str = "/api/v1/settings/accounts/look";
    let (router, _dir, _outside) = serving_counted(Arc::new(KeptTokens::new()));
    for (name, token) in [("lapsed", "sk-ant-oat01-good"), ("away", "sk-ant-oat01-good2")] {
        assert_eq!(post(&router, PATH, &add(name, token)).await.0, StatusCode::OK);
    }
    // What the check said of the last account's usage is sent to the loop as the add returns; reading the page goes
    // through the loop behind it, so that it is heard before the clock moves and not after.
    get_json(&router, PATH).await;
    tokio::time::advance(std::time::Duration::from_millis(LOOK_AFTER_MS + 1)).await;
    assert_eq!(
        post(&router, LOOK, &json!({})).await,
        (StatusCode::OK, json!({ "looking": ["lapsed", "away"] }))
    );
    let mut page = get_json(&router, PATH).await;
    for _ in 0..100 {
        if !page["accounts"]
            .as_array()
            .expect("the accounts")
            .iter()
            .any(|a| a["usage"]["looking"] == true)
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        page = get_json(&router, PATH).await;
    }
    let (lapsed, away) = (usage_of(&page, "lapsed"), usage_of(&page, "away"));
    assert_eq!(
        (lapsed["failed"].clone(), lapsed["cannotRun"].clone()),
        (
            json!("the login of the account lapsed cannot be run in: it holds no sign-in (auth.json)"),
            json!(true)
        )
    );
    assert_eq!(
        (away["failed"].clone(), away["cannotRun"].clone()),
        (json!("The network does not reach the agents' service."), json!(false))
    );
}

// Whether the engine may move to another account at a usage limit is off until the owner switches it on, which the page
// reads back at once; switched off again it says so; and a switching that says neither way is refused.
#[tokio::test(start_paused = true)]
async fn the_engine_does_not_move_between_accounts_until_the_owner_switches_it_on_and_the_page_says_it() {
    let (router, _dir) = serving(Arc::new(KeptTokens::new()));
    let page = get_json(&router, PATH).await;
    assert_eq!((&page["movingOn"], &page["moves"]), (&json!(false), &json!([])));
    let on = json!({ "kind": "setMovingOn", "on": true });
    assert_eq!(post(&router, PATH, &on).await, (StatusCode::OK, nothing()));
    assert_eq!(get_json(&router, PATH).await["movingOn"], true);
    let off = json!({ "kind": "setMovingOn", "on": false });
    assert_eq!(post(&router, PATH, &off).await, (StatusCode::OK, nothing()));
    assert_eq!(get_json(&router, PATH).await["movingOn"], false);
    let (status, _) = post(&router, PATH, &json!({ "kind": "setMovingOn" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// An account is open to moves when it is added, which the page says of each account; the owner marks one closed and open
// again, the page reads each mark back and the accounts are said changed; a mark of an account that is not there is
// refused, and one that says neither way is refused as unreadable. Fails where an account is listed closed as it is
// added, a mark is not read back, a mark changes which account is in use or the moves listed, or a mark of no account
// is taken.
#[tokio::test(start_paused = true)]
async fn an_account_is_open_to_moves_as_added_and_the_owner_marks_it_closed_and_open_again() {
    let tokens = Arc::new(KeptTokens::new());
    let (router, _dir) = serving(tokens);
    for name in ["work", "home"] {
        assert_eq!(
            post(&router, PATH, &add(name, "sk-ant-oat01-good")).await.0,
            StatusCode::OK
        );
    }
    assert_eq!(
        post(&router, PATH, &act("take", "work")).await,
        (StatusCode::OK, nothing())
    );
    let open = |page: &Value| -> Vec<(String, Value)> {
        (page["accounts"].as_array().expect("the accounts"))
            .iter()
            .map(|a| {
                (
                    a["name"].as_str().expect("a name").to_string(),
                    a["openToMoves"].clone(),
                )
            })
            .collect()
    };
    let page = get_json(&router, PATH).await;
    assert_eq!(
        open(&page),
        [("work".to_string(), json!(true)), ("home".to_string(), json!(true))],
        "an account added is open to moves"
    );
    let mark = |name: &str, open: bool| json!({ "kind": "setOpenToMoves", "name": name, "open": open });
    assert_eq!(
        post(&router, PATH, &mark("home", false)).await,
        (StatusCode::OK, nothing())
    );
    let page = get_json(&router, PATH).await;
    assert_eq!(
        open(&page),
        [("work".to_string(), json!(true)), ("home".to_string(), json!(false))]
    );
    assert_eq!(
        (&page["inUse"], &page["moves"].as_array().map(Vec::len)),
        (&json!("work"), &Some(1))
    );
    assert_eq!(
        post(&router, PATH, &mark("home", true)).await,
        (StatusCode::OK, nothing())
    );
    assert_eq!(
        open(&get_json(&router, PATH).await),
        [("work".to_string(), json!(true)), ("home".to_string(), json!(true))]
    );
    let (status, said) = post(&router, PATH, &mark("nobody", false)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(said["error"].as_str().is_some_and(|e| e.contains("nobody")), "{said}");
    let (status, _) = post(&router, PATH, &json!({ "kind": "setOpenToMoves", "name": "home" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test(start_paused = true)]
async fn the_owner_can_set_and_clear_a_usage_ceiling_without_changing_the_services_reading() {
    let (router, _dir, outside) = serving_counted(Arc::new(KeptTokens::new()));
    assert_eq!(
        post(&router, PATH, &add("work", "sk-ant-oat01-good")).await.0,
        StatusCode::OK
    );
    let set = |percent: Option<u8>| json!({ "kind": "setUsageCeiling", "name": "work", "window": "seven_day", "percent": percent });
    for (ceiling, limited) in [(Some(11), false), (Some(10), true), (None, false)] {
        assert_eq!(post(&router, PATH, &set(ceiling)).await, (StatusCode::OK, nothing()));
        let page = get_json(&router, PATH).await;
        let account = &page["accounts"][0];
        assert_eq!(account["limited"] != Value::Null, limited);
        if limited {
            assert_eq!(account["limited"]["resets"], START + WEEK_MS);
            assert_eq!(
                account["limited"]["ceiling"],
                json!({ "window": "seven_day", "percent": "10" })
            );
        }
        if let Some(percent) = ceiling {
            assert_eq!(
                account["ceilings"],
                json!([{ "window": "seven_day", "percent": f64::from(percent), "readingValidUntil": START + WEEK_MS }])
            );
        } else {
            assert!(account.get("ceilings").is_none());
        }
        assert_eq!(usage_of(&page, "work")["windows"], week_shown(0.1, true));
    }
    let (status, _) = post(&router, PATH, &set(Some(101))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = post(
        &router,
        PATH,
        &json!({ "kind": "setUsageCeiling", "name": "work", "window": "seven_day" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(outside.checks.load(Ordering::SeqCst), 0);
}

// The page lists every account taken in the last seven days, the owner's takes as well as the engine's, newest first,
// each with the account it left, who took it, and, of the engine's, when the limit of the account it left resets, where
// that was said; one taken before the seven days is not listed.
#[tokio::test(start_paused = true)]
async fn the_page_lists_every_account_taken_in_the_last_seven_days_newest_first_with_who_took_it() {
    let hour = 3_600_000;
    let day = 24 * hour;
    let record = |name: &str, what, taker, left_resets: Option<u64>, at: u64| AccountRecord {
        name: name.to_string(),
        what,
        kind: (what == AccountAct::Added).then_some(store::AccountKind::Token),
        program: (what == AccountAct::Added).then(|| "claude".to_string()),
        at: work::Time(at),
        taker,
        left_resets: left_resets.map(work::Time),
        left_ceiling: None,
    };
    let long_ago = START - 9 * day;
    let mut records = vec![
        record("work", AccountAct::Added, AccountTaker::Owner, None, long_ago),
        record("home", AccountAct::Added, AccountTaker::Owner, None, long_ago + 1),
        record("work", AccountAct::Taken, AccountTaker::Owner, None, long_ago + 2),
        // Eight days old: out of the span.
        record(
            "home",
            AccountAct::Taken,
            AccountTaker::Engine,
            Some(START - 8 * day + hour),
            START - 8 * day,
        ),
        record("work", AccountAct::Taken, AccountTaker::Owner, None, START - 3 * day),
        record(
            "home",
            AccountAct::Taken,
            AccountTaker::Engine,
            Some(START - 2 * day + hour),
            START - 2 * day,
        ),
        record("work", AccountAct::Taken, AccountTaker::Engine, None, START - day),
        record("home", AccountAct::Taken, AccountTaker::Owner, None, START - hour),
    ];
    let original = store::CeilingReason {
        window: "seven_day".to_string(),
        percent: "90".to_string(),
    };
    records[5].left_ceiling = Some(original.clone());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let mut store = Store::open(&path).unwrap();
    for record in &records {
        store.keep_account(record).unwrap();
    }
    let deadline = START + WEEK_MS;
    let reported = deadline - 1_000;
    for name in ["work", "home"] {
        store
            .keep_account_ceiling(&store::AccountCeiling {
                account: name.to_string(),
                window: original.window.clone(),
                percent: 90.0,
                reading: Some(store::CeilingReading {
                    at: work::Time(START),
                    used: 0.91,
                    resets: work::Time(reported),
                    deadline: work::Time(deadline),
                    length: Some(WEEK_MS),
                    lapses: true,
                    allowed: true,
                    refused: false,
                    access: None,
                    whole_account: None,
                    permitted: Vec::new(),
                    served: None,
                }),
            })
            .unwrap();
    }
    drop(store);
    let (running, _, handle) = crate::routes::running_kept(
        Box::new(Store::open(&path).unwrap()),
        dir,
        Scripted::new(trial_script()).carriers(&crate::routes::projects()),
        &trial_flow(),
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    let router = settings_over(&running._dir, handle);
    let edit = json!({ "kind": "setUsageCeiling", "name": "work", "window": "seven_day", "percent": 95 });
    assert_eq!(post(&router, PATH, &edit).await, (StatusCode::OK, nothing()));
    let page = get_json(&router, PATH).await;
    let shown: Vec<Value> = page["moves"].as_array().expect("the moves").clone();
    assert_eq!(
        shown,
        vec![
            json!({ "at": START - hour, "from": "work", "to": "home", "by": "owner", "leftResets": null }),
            json!({ "at": START - day, "from": "home", "to": "work", "by": "engine", "leftResets": null }),
            json!({ "at": START - 2 * day, "from": "work", "to": "home", "by": "engine",
                "leftResets": START - 2 * day + hour, "leftCeiling": original }),
            json!({ "at": START - 3 * day, "from": "home", "to": "work", "by": "owner", "leftResets": null }),
        ]
    );
    assert_eq!(page["inUse"], "home");
    assert_eq!(page["accounts"][0]["ceilings"][0]["percent"], json!(95.0));
    assert_eq!(usage_of(&page, "home")["windows"][0]["resets"], reported);
    assert_eq!(
        usage_of(&page, "home")["readAt"],
        json!(START),
        "a share kept across the restart is shown with the time it was read"
    );
    assert_eq!(page["accounts"][1]["limited"]["resets"], deadline);

    let (status, item) = crate::routes::add_item(
        &running.router,
        &json!({
            "title": "Wait for the weekly ceiling",
            "dependsOn": [],
            "project": "trial",
            "flow": "trial",
            "writes": [{ "block": "request", "content": "Greet the user.", "value": null }],
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{item}");
    let work = item["work"].as_u64().unwrap();
    let route = format!("/api/v1/works/{work}");
    assert_eq!(
        post(
            &running.router,
            "/api/v1/engine/acts",
            &json!({ "kind": "open", "item": work })
        )
        .await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let work = get_json(&running.router, &route).await;
    assert_eq!(
        work["summary"]["now"]["on"],
        json!([{
            "kind": "usageCeiling", "account": "home", "ceiling": original, "since": START, "until": deadline,
        }])
    );
}

/// Opens the accounts, and gives the page once the looks under them are back.
async fn looked(router: &Router) -> Value {
    let (status, _) = post(router, "/api/v1/settings/accounts/look", &json!({})).await;
    assert_eq!(status, StatusCode::OK);
    let mut page = get_json(router, PATH).await;
    for _ in 0..100 {
        if !(page["accounts"].as_array().expect("the accounts"))
            .iter()
            .any(|a| a["usage"]["looking"] == true)
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        page = get_json(router, PATH).await;
    }
    page
}

/// The windows that run out before they reset, as the items give them, by account.
async fn runouts_of(items: &Router) -> Vec<Value> {
    let mut listed = get_json(items, "/api/v1/items").await["runouts"]
        .as_array()
        .expect("the runouts")
        .clone();
    listed.sort_by_key(|r| r["account"].as_str().map(str::to_string));
    listed
}

// An account whose latest reading says its week is used at a pace that takes all of it before the week resets is listed
// with the items, with the window, the share used, when it runs out and when it resets, which the browser's
// notification and the mark on the account's row in the Settings view read; a slower pace read later takes the listing
// away, and a faster one gives it again; an account with a reading of a pace that does not run out, or that says no
// length for its cycle, has none. Fails where the items carry no listing, the listing is kept from the reading it was
// first made of, or the accounts' own reply carries one of its own.
#[tokio::test(start_paused = true)]
async fn an_account_whose_week_runs_out_before_it_resets_is_listed_with_the_items_while_its_latest_reading_says_so() {
    const DAY: u64 = 24 * 3_600_000;
    let (router, _dir, outside, handle) = serving_over(Arc::new(KeptTokens::new()), &[], vec![claude_program()]);
    let items = items_over(handle);
    for (name, token) in [("work", "sk-ant-oat01-good"), ("home", "sk-ant-oat01-good2")] {
        assert_eq!(post(&router, PATH, &add(name, token)).await.0, StatusCode::OK);
    }
    assert_eq!(
        runouts_of(&items).await,
        Vec::<Value>::new(),
        "a window with no cycle length says no pace"
    );
    // Three days into the week, half of it is used: all of it is used about three days on, before the week's end.
    tokio::time::advance(std::time::Duration::from_millis(3 * DAY)).await;
    outside.find_used(0.5);
    let page = looked(&router).await;
    let listed = runouts_of(&items).await;
    assert_eq!(listed.len(), 2, "{listed:?}");
    let expected = START + 3 * DAY + 3 * DAY * 50 / 49;
    for (mark, name) in listed.iter().zip(["home", "work"]) {
        assert_eq!(
            (
                mark["account"].clone(),
                mark["window"].clone(),
                mark["usedPercent"].clone(),
                mark["resets"].clone()
            ),
            (json!(name), json!("seven_day"), json!(50), json!(START + WEEK_MS)),
            "{name}: {mark}"
        );
        let runs_out = mark["runsOut"].as_u64().expect("when it runs out");
        assert!(
            runs_out.abs_diff(expected) < 1_000 && runs_out < START + WEEK_MS,
            "{name} runs out at {runs_out}, not near {expected}"
        );
    }
    assert!(
        page["accounts"]
            .as_array()
            .expect("the accounts")
            .iter()
            .all(|a| a.get("runsOut").is_none()),
        "the accounts' reply says nothing of it: the items do"
    );
    // A slower pace read later is no running out: no listing, from the latest reading.
    tokio::time::advance(std::time::Duration::from_millis(LOOK_AFTER_MS + 1)).await;
    outside.find_used(0.3);
    looked(&router).await;
    assert_eq!(runouts_of(&items).await, Vec::<Value>::new());
    // A faster pace again is listed again.
    tokio::time::advance(std::time::Duration::from_millis(LOOK_AFTER_MS + 1)).await;
    outside.find_used(0.6);
    looked(&router).await;
    let listed = runouts_of(&items).await;
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0]["usedPercent"], 60);
    // The week ended, nothing of it is left to run out.
    tokio::time::advance(std::time::Duration::from_millis(5 * DAY)).await;
    assert_eq!(runouts_of(&items).await, Vec::<Value>::new());
}
