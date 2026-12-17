//! The view of the tool `look` that lists the accounts the agents' programs run under (`accounts`), worked out from a
//! driver over a store of accounts added here, in the words of the repository's file of the tool: each account with its
//! program, whether it is in use, whether the engine may move to it, whether it is at a usage limit, and what the service
//! last said of its usage.

use driver::{Said, Window};
use work::Time;

use crate::routes::START;
use crate::routes::look::{first_view, look, looking, opened, opened_with};

const HOUR: u64 = 3_600_000;

/// A window of usage, as the service names it, so much of it used.
fn window(name: &str, used: f64, resets: u64, refused: bool) -> Window {
    Window {
        name: name.to_string(),
        utilization: Some(used),
        resets: Some(Time(resets)),
        allowed: !refused,
        refused,
        length: None,
        lapses: name == "seven_day",
    }
}

/// A driver whose account in use, `in-use`, has a third of its week used; `spare`, closed to moves, has its week
/// refused until two hours on; `codex-main` is of a program that says no usage; `fresh` has said nothing; and `gone` was
/// added and removed. The engine does not move at a usage limit.
fn with_accounts() -> (tempfile::TempDir, driver::Driver) {
    let (dir, mut driver) = opened();
    let at = Time(START);
    for (name, program) in [
        ("spare", "claude"),
        ("codex-main", "codex"),
        ("fresh", "claude"),
        ("gone", "claude"),
    ] {
        driver.add_account(at, name, program).unwrap();
    }
    driver.remove_account(at, "gone").unwrap();
    driver.set_open_to_moves(at, "spare", false).unwrap();
    let week = START + 7 * 24 * HOUR;
    driver.heard_usage(at, "in-use", Said::Windows(vec![window("seven_day", 0.3, week, false)]));
    driver.heard_usage(
        at,
        "spare",
        Said::Windows(vec![window("seven_day", 1.0, START + 2 * HOUR, true)]),
    );
    (dir, driver)
}

/// What the view of the accounts gives at this time.
fn accounts(driver: &driver::Driver, at: u64) -> String {
    let result = look(driver, &looking(|_| {}), at, "trial", r#"[{"accounts": 0}]"#);
    first_view(&result).to_string()
}

// The view lists each account added and not removed, in the order they were added, with its program, the one in use, whether
// the engine may move to it, whether it is at a usage limit and until when, and each window of its usage with the time it
// was read. Fails where the view is refused as naming no view, or where an account is missing, unmarked or has another
// state, or where the usage is given with no time it was read at.
#[test]
fn the_accounts_view_lists_each_registered_account_with_its_state_and_usage() {
    let (_dir, driver) = with_accounts();
    let seen = accounts(&driver, START + HOUR);
    let week = engine_log::utc(START + 7 * 24 * HOUR);
    let spare_resets = engine_log::utc(START + 2 * HOUR);
    // Both were heard of at the start, which the line says beside their windows.
    let read = engine_log::utc(START);
    let want = [
        "Registered accounts, 4. In use: in-use. The engine does not move to another account at a usage limit."
            .to_string(),
        format!(
            "- in-use (claude), in use: open to moves; not at a usage limit; usage as of {read}: seven_day 30% used, \
             resets {week}"
        ),
        format!(
            "- spare (claude): closed to moves; at a usage limit until {spare_resets}; usage as of {read}: seven_day \
             100% used, resets {spare_resets}, calls refused"
        ),
        "- codex-main (codex): open to moves; not at a usage limit; codex says no usage".to_string(),
        "- fresh (claude): open to moves; not at a usage limit; usage not known yet".to_string(),
    ];
    for line in &want {
        assert!(seen.contains(line.as_str()), "{line}\nnot in\n{seen}");
    }
    assert!(!seen.contains("gone"), "{seen}");
    let order: Vec<usize> = ["in-use (", "spare (", "codex-main (", "fresh ("]
        .iter()
        .map(|name| seen.find(name).unwrap())
        .collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{seen}");
}

// Where the owner has let the engine move at a usage limit, the head says so. Fails where the head says the engine
// does not, whatever the switch holds.
#[test]
fn the_accounts_view_says_whether_the_engine_may_move_at_a_usage_limit() {
    let (_dir, mut driver) = with_accounts();
    driver.set_moving_on(Time(START), true).unwrap();
    let seen = accounts(&driver, START + HOUR);
    assert!(
        seen.contains("The engine may move to an account open to moves when the one in use is at its usage limit."),
        "{seen}"
    );
}

// A limit whose reset has passed is no limit, as the Settings page says it. Fails where the view keeps the account at its
// limit after the reset.
#[test]
fn an_account_whose_usage_limit_has_reset_is_not_at_a_usage_limit() {
    let (_dir, driver) = with_accounts();
    let seen = accounts(&driver, START + 3 * HOUR);
    assert!(
        seen.contains("- spare (claude): closed to moves; not at a usage limit;"),
        "{seen}"
    );
}

// Where no account is registered, the view says so and that no round runs. Fails where it gives an empty list or a head
// of none.
#[test]
fn the_accounts_view_says_where_no_account_is_registered() {
    let (_dir, driver) = opened_with(|store| store);
    let seen = accounts(&driver, START + HOUR);
    assert_eq!(seen.trim_end(), "No account is registered, so no round runs.");
}

// Where accounts are registered and none is taken, the head names none as the one in use. Fails where it names an account
// not taken or says nothing.
#[test]
fn the_accounts_view_says_none_is_in_use_where_none_is_taken() {
    let (_dir, mut driver) = opened_with(|store| store);
    driver.add_account(Time(START), "first", "claude").unwrap();
    let seen = accounts(&driver, START + HOUR);
    assert!(seen.contains("Registered accounts, 1. In use: none."), "{seen}");
    assert!(
        seen.contains("- first (claude): open to moves; not at a usage limit; usage not known yet"),
        "{seen}"
    );
}

// What the view says of an account's usage is what the Settings page's reading of the account holds: each account's
// reset, each window's share and reset, whether the engine may move to it and the one in use, all from the one function.
// Fails where a field of that reading, changed here, is not in the view.
#[test]
fn the_accounts_view_gives_each_field_of_the_settings_pages_reading_of_the_accounts() {
    let (_dir, driver) = with_accounts();
    let at = Time(START + HOUR);
    let read = web::settings::accounts_of(&driver, at);
    let seen = accounts(&driver, at.0);
    assert_eq!(read.len(), 4);
    for account in &read {
        let line = seen
            .lines()
            .find(|line| line.starts_with(&format!("- {} ({})", account.name, account.program)))
            .unwrap_or_else(|| panic!("{} not in\n{seen}", account.name));
        assert_eq!(
            line.contains(", in use"),
            driver.accounts().in_use() == Some(account.name.as_str()),
            "{line}"
        );
        assert_eq!(line.contains(": open to moves"), account.open_to_moves, "{line}");
        assert_eq!(line.contains(": closed to moves"), !account.open_to_moves, "{line}");
        match &account.limited {
            Some(limited) => assert!(
                line.contains(&format!(
                    "at a usage limit until {}",
                    engine_log::utc(limited.resets.unwrap())
                )),
                "{line}"
            ),
            None => assert!(line.contains("not at a usage limit"), "{line}"),
        }
        for window in &account.usage.windows {
            let percent = format!("{:.0}% used", window.utilization.unwrap() * 100.0);
            assert!(line.contains(&format!("{} {percent}", window.name)), "{line}");
            assert!(
                line.contains(&format!("resets {}", engine_log::utc(window.resets.unwrap()))),
                "{line}"
            );
            assert_eq!(line.contains("calls refused"), window.refused, "{line}");
        }
    }
}

// A program that says no usage is said so, and one that does and has said nothing is said not known yet, never an
// empty list of windows. Fails where either is said as none or nothing.
#[test]
fn an_account_of_a_program_that_says_no_usage_is_told_from_one_that_has_said_none_yet() {
    let (_dir, driver) = with_accounts();
    let seen = accounts(&driver, START + HOUR);
    let line = |name: &str| {
        seen.lines()
            .find(|line| line.starts_with(&format!("- {name} ")))
            .unwrap()
            .to_string()
    };
    assert!(line("codex-main").ends_with("; codex says no usage"), "{seen}");
    assert!(line("fresh").ends_with("; usage not known yet"), "{seen}");
    assert!(
        !line("codex-main").contains("% used") && !line("fresh").contains("% used"),
        "{seen}"
    );
}

// A Codex account of a login is a ChatGPT plan's, whose usage the program reads: it is said not known yet before the read
// says it, and with the reason where the read failed, and an account of an API key, which has no windows, is said to say
// no usage. Fails where a login is said to say no usage, an API key is said not known yet, or a read that failed is left
// out.
#[test]
fn a_codex_account_of_a_login_is_told_from_one_of_an_api_key_and_a_read_that_failed_is_said() {
    let (_dir, mut driver) = with_accounts();
    driver.add_login_account(Time(START), "codex-plan", "codex").unwrap();
    let seen = accounts(&driver, START + HOUR);
    let line = |seen: &str, name: &str| {
        seen.lines()
            .find(|line| line.starts_with(&format!("- {name} ")))
            .unwrap()
            .to_string()
    };
    assert!(line(&seen, "codex-plan").ends_with("; usage not known yet"), "{seen}");
    assert!(line(&seen, "codex-main").ends_with("; codex says no usage"), "{seen}");
    driver.looked(Time(START), "codex-plan", &driver::Found::Well, None);
    assert!(driver.usage_not_read("codex-plan", Some("the app-server gave no answer".to_string())));
    let seen = accounts(&driver, START + HOUR);
    assert!(
        line(&seen, "codex-plan")
            .ends_with("; usage not known yet; the latest look at its usage failed: the app-server gave no answer"),
        "{seen}"
    );
    assert!(driver.usage_not_read("codex-plan", None));
    let seen = accounts(&driver, START + HOUR);
    assert!(line(&seen, "codex-plan").ends_with("; usage not known yet"), "{seen}");
}

// A look at an account's usage that failed is said with its reason, shortened, and that the program could not run under
// the account where it could not. Fails where the failure is left out.
#[test]
fn a_failed_look_at_an_accounts_usage_is_said_with_its_reason() {
    let (_dir, mut driver) = with_accounts();
    let found = driver::Found::Down {
        failure: decide::run::Failure::CannotRun,
        why: "the sign-in was refused".to_string(),
        resets: None,
    };
    driver.looked(Time(START), "fresh", &found, None);
    let seen = accounts(&driver, START + HOUR);
    assert!(
        seen.contains(
            "- fresh (claude): open to moves; not at a usage limit; usage not known yet; the latest look at its usage \
             failed: the sign-in was refused; the program cannot run under the account"
        ),
        "{seen}"
    );
}

// No credential is in the view: not a token, not a login, not what kind of credential an account has, whichever kind. Fails
// where the view names the credential of an account.
#[test]
fn the_accounts_view_holds_no_credential() {
    let (_dir, mut driver) = with_accounts();
    driver.add_login_account(Time(START), "signed-in", "codex").unwrap();
    let seen = accounts(&driver, START + HOUR).to_lowercase();
    assert!(seen.contains("signed-in"), "{seen}");
    for word in ["token", "login", "keychain", "directory", "credential"] {
        assert!(!seen.contains(word), "{word} in\n{seen}");
    }
}

// A list of accounts past the view's bound is cut at a line, with how many lines are left out. Fails where the list
// overruns its bound or says nothing of what it left out.
#[test]
fn the_accounts_view_past_its_bound_says_how_many_lines_are_left_out() {
    let (_dir, mut driver) = with_accounts();
    for n in 0..30 {
        driver
            .add_account(Time(START), &format!("more-{n:02}"), "claude")
            .unwrap();
    }
    let result = look(
        &driver,
        &looking(|bounds| bounds.accounts = 700),
        START + HOUR,
        "trial",
        r#"[{"accounts": 0}]"#,
    );
    let seen = first_view(&result);
    assert!(seen.len() <= 700, "{} bytes\n{seen}", seen.len());
    let left: usize = seen
        .split("Lines left out past the view's bound: ")
        .nth(1)
        .and_then(|rest| rest.split('.').next())
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("no note of lines left out in\n{seen}"));
    let given = seen.lines().filter(|line| line.starts_with("- ")).count();
    assert_eq!(given + left, 34, "{seen}");
}

// The accounts are the installation's, whichever project asks. Fails where the view reads the asking work's project.
#[test]
fn the_accounts_view_is_the_same_for_every_project() {
    let (_dir, driver) = with_accounts();
    let asked = |project: &str| {
        let result = look(&driver, &looking(|_| {}), START + HOUR, project, r#"[{"accounts": 0}]"#);
        first_view(&result).to_string()
    };
    assert_eq!(asked("trial"), asked("another"));
}
