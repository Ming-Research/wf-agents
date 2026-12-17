//! The view of the accounts the agents' programs run under: each account added and not removed, of every program, with
//! the program it was added for, whether it is the one in use, whether the engine may move to it at a usage limit,
//! whether it is at a usage limit now and until when, and what the service last said of its usage. The accounts are read
//! through the same function the owner's Settings page reads them through ([`crate::settings::accounts_of`]), so the two
//! say the same of an account. No credential is read: an account's token and login directory are kept outside the store,
//! and this view says neither what kind of credential an account has nor where it is.

use driver::Driver;
use service::AccountProgram;

use super::{Said, fit, shortened};
use crate::settings::{Account, UsageWindow, accounts_of};

/// What the view of the accounts gives, in at most `room` bytes.
pub(super) fn view(driver: &Driver, programs: &[AccountProgram], said: &Said<'_>, room: usize) -> String {
    let accounts = accounts_of(driver, said.now);
    let in_use = driver.accounts().in_use();
    let moves = match driver.moving_on() {
        true => said.text("accounts_moves_on", &[]),
        false => said.text("accounts_moves_off", &[]),
    };
    if accounts.is_empty() {
        return format!("{}\n", said.text("accounts_none", &[]));
    }
    let lines: Vec<String> = accounts
        .iter()
        .map(|account| line(said, programs, account, in_use == Some(account.name.as_str())))
        .collect();
    let named = match in_use {
        Some(name) => name.to_string(),
        None => said.text("none", &[]),
    };
    let head = said.text(
        "accounts_head",
        &[
            ("count", &lines.len().to_string()),
            ("in_use", &named),
            ("moves", &moves),
        ],
    );
    fit(&head, &lines, room, |at| {
        said.text("left", &[("count", &(lines.len() - at).to_string())])
    })
}

/// One account's line.
fn line(said: &Said<'_>, programs: &[AccountProgram], account: &Account, in_use: bool) -> String {
    let open = match account.open_to_moves {
        true => said.text("accounts_open", &[]),
        false => said.text("accounts_closed", &[]),
    };
    let mut limit = match &account.limited {
        None => said.text("accounts_not_limited", &[]),
        Some(limited) => match limited.resets {
            Some(resets) => said.text("accounts_limited", &[("at", &engine_log::utc(resets))]),
            None => said.text("accounts_limited_unknown", &[]),
        },
    };
    if let Some(ceiling) = account.limited.as_ref().and_then(|limited| limited.ceiling.as_ref()) {
        limit.push_str(&format!(
            " (owner's {}% ceiling for {})",
            ceiling.percent, ceiling.window
        ));
    }
    said.text(
        "accounts_line",
        &[
            ("name", &account.name),
            ("program", &account.program),
            (
                "in_use",
                &if in_use {
                    said.text("accounts_in_use", &[])
                } else {
                    String::new()
                },
            ),
            ("moves", &open),
            ("limit", &limit),
            ("usage", &usage(said, programs, account)),
        ],
    )
}

/// What the service said of an account's usage and when it was read, where its program says any, and why the latest look
/// failed where it did.
fn usage(said: &Said<'_>, programs: &[AccountProgram], account: &Account) -> String {
    // default: a program the carriers do not give is one whose usage the engine cannot say it reads.
    let reports = (programs.iter()).any(|program| {
        program.name == account.program
            && match account.login {
                true => program.usage_by_login,
                false => program.usage_by_token,
            }
    });
    // The time the windows were read at is given with them, and with them alone.
    let mut text = match (reports, account.usage.read_at) {
        (false, _) => said.text("accounts_no_usage_said", &[("program", &account.program)]),
        (true, None) => said.text("accounts_usage_unknown", &[]),
        (true, Some(read_at)) => {
            let windows: Vec<String> = (account.usage.windows.iter())
                .map(|window| window_of(said, window))
                .collect();
            said.text(
                "accounts_usage",
                &[("at", &engine_log::utc(read_at)), ("windows", &windows.join("; "))],
            )
        }
    };
    if let Some(failed) = &account.usage.failed {
        let why = shortened(failed, said.bounds.line_chars);
        text.push_str(&said.text("accounts_look_failed", &[("why", &why)]));
        if account.usage.cannot_run {
            text.push_str(&said.text("accounts_cannot_run", &[]));
        }
    }
    // The read of the usage is a part of the look at it, so what could not be read is said as a look failing is.
    if let Some(not_read) = &account.usage.not_read {
        let why = shortened(not_read, said.bounds.line_chars);
        text.push_str(&said.text("accounts_look_failed", &[("why", &why)]));
    }
    text
}

/// A window of usage: its name, how much of it is used where the service says, when it resets where it says, and that
/// the service refuses the account's calls in it.
fn window_of(said: &Said<'_>, window: &UsageWindow) -> String {
    let used = match window.utilization {
        Some(share) => said.text("accounts_used", &[("percent", &format!("{:.0}", share * 100.0))]),
        None => said.text("accounts_used_unknown", &[]),
    };
    let resets = match window.resets {
        Some(at) => said.text("accounts_resets", &[("at", &engine_log::utc(at))]),
        None => String::new(),
    };
    let refused = match window.refused {
        true => said.text("accounts_refused", &[]),
        false => String::new(),
    };
    said.text(
        "accounts_window",
        &[
            ("name", &window.name),
            ("used", &used),
            ("resets", &resets),
            ("refused", &refused),
        ],
    )
}
