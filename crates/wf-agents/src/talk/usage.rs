//! `system usage` and `system windows`: what rounds, keep-warm pings and forks took, grouped, and against the cycles of
//! each account's windows.

use std::net::SocketAddr;

use hyper::Method;
use web::system::usage::{Stats, Usage, Windows};

use super::said::{dollars, utc};
use super::{clock, encoded, send};

/// A day, in milliseconds.
const DAY: u64 = 24 * 60 * 60 * 1000;

/// When the span of the last days begins.
pub(super) fn since(days: u64) -> u64 {
    clock().saturating_sub(days.saturating_mul(DAY))
}

/// What the span took, grouped by these keys.
pub(super) async fn read(address: SocketAddr, days: u64, by: &str, limit: usize) -> Result<Usage, String> {
    send(address, Method::GET, &usage_path(since(days), by, limit), None::<&()>).await
}

fn usage_path(from: u64, by: &str, limit: usize) -> String {
    format!("/api/v1/system/usage?from={from}&by={}&limit={limit}", encoded(by))
}

fn windows_path(from: u64, account: Option<&str>, limit: usize) -> String {
    let account = account
        .map(|account| format!("&account={}", encoded(account)))
        // default: with no account named the request filters none.
        .unwrap_or_default();
    format!("/api/v1/system/windows?from={from}&limit={limit}{account}")
}

pub(super) async fn ask_usage(address: SocketAddr, days: u64, by: &str, limit: usize) -> Result<String, String> {
    let usage = read(address, days, by, limit).await?;
    Ok(usage_said(&usage, days, limit))
}

pub(super) async fn ask_windows(
    address: SocketAddr,
    days: u64,
    account: Option<&str>,
    limit: usize,
) -> Result<String, String> {
    let path = windows_path(since(days), account, limit);
    let windows: Windows = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(windows_said(&windows, days, account, limit))
}

/// What a group took, in words: what is not known is said apart, never as nothing.
fn stats_said(stats: &Stats) -> String {
    let mut said = format!(
        "{}; tokens: input {}, cache write 5 min {}, 1 h {}, read {}, output {}",
        dollars(stats.usd_micros),
        stats.input_tokens,
        stats.write_5m_tokens,
        stats.write_1h_tokens,
        stats.cached_tokens,
        stats.output_tokens
    );
    if stats.write_unknown_tokens > 0 {
        said.push_str(&format!(
            ", cache write of unknown duration {}",
            stats.write_unknown_tokens
        ));
    }
    if stats.unsplit_tokens > 0 {
        said.push_str(&format!(", fresh and written not told apart {}", stats.unsplit_tokens));
    }
    match stats.write_5m_usd_micros.zip(stats.write_1h_usd_micros) {
        Some((0, 0)) if !stats.write_cost_partial => {}
        Some((short, long)) => {
            let rest = if stats.write_cost_partial {
                " of part of them, the rest unknown"
            } else {
                ""
            };
            said.push_str(&format!(
                "; cache writes ≈{} (5 min ≈{}, 1 h ≈{}){rest}",
                dollars(short + long),
                dollars(short),
                dollars(long)
            ));
        }
        None => said.push_str("; cost of cache writes unknown"),
    }
    if stats.unpriced > 0 {
        said.push_str(&format!(
            "; cost is at least this: {} cost more, by how much is not known",
            stats.unpriced
        ));
    }
    if stats.tokens_lower_bound > 0 {
        said.push_str(&format!(
            "; tokens are at least these: {} of them did not have all theirs counted",
            stats.tokens_lower_bound
        ));
    }
    if stats.cost_without_tokens > 0 {
        said.push_str(&format!("; {} have a cost and no tokens", stats.cost_without_tokens));
    }
    said
}

/// The value of a key of a group, in words.
fn key_said(key: &str, value: Option<&str>) -> String {
    match value {
        Some(value) => value.to_string(),
        None if key == "project" => "no project".to_string(),
        None if key == "cell" => "no cell".to_string(),
        None => format!("{key} not recorded"),
    }
}

/// The lines of the groups, the first of them this heading.
pub(super) fn rows_said(usage: &Usage, heading: String, more: String) -> Vec<String> {
    let mut lines = vec![heading];
    for row in &usage.rows {
        let key: Vec<String> = (usage.by.iter().zip(&row.key))
            .map(|(key, value)| key_said(key, value.as_deref()))
            .collect();
        lines.push(format!(
            "  {}: {} rounds, pings and forks, {}",
            key.join(", "),
            row.stats.count,
            stats_said(&row.stats)
        ));
    }
    if usage.left_out > 0 {
        lines.push(format!("  And {} more: {more}", usage.left_out));
    }
    lines
}

/// What the records do not hold, which the figures say nothing of.
const LACKS: &str = "Each line counts rounds, keep-warm pings and forks together. Records kept before these were \
                     keep no program, model or account of a ping or fork and no duration of a cache write. A round that \
                     was interrupted or whose try failed may not be marked where its tokens are at least those said. \
                     Codex's records show no cache writes: its reports give none.";

fn usage_said(usage: &Usage, days: u64, limit: usize) -> String {
    let by = usage.by.join(",");
    let heading = format!("Usage over the last {days} days by {by}, days in UTC:");
    let more = format!(
        "wf-agents system usage --days {days} --by {by} --limit {}",
        limit + usage.left_out
    );
    let mut lines = rows_said(usage, heading, more);
    lines.push(format!(
        "In all: {} rounds, pings and forks, {}",
        usage.total.count,
        stats_said(&usage.total)
    ));
    if usage.empty_rounds > 0 {
        lines.push(format!(
            "Rounds that ended with no try recorded and nothing spent, counted in no line: {}.",
            usage.empty_rounds
        ));
    }
    lines.push(LACKS.to_string());
    lines.join("\n")
}

fn windows_said(windows: &Windows, days: u64, account: Option<&str>, limit: usize) -> String {
    if windows.rows.is_empty() && windows.left_out == 0 {
        if let Some(account) = account {
            return format!("No window of the account {account} was read in the last {days} days.");
        }
        return format!(
            "No window of an account was read in the last {days} days. The history begins with the readings the \
             engine keeps: none of before them is kept."
        );
    }
    let mut lines = vec![format!(
        "Windows of the accounts over the last {days} days, the latest first:"
    )];
    for row in &windows.rows {
        // default: a window that said no reset is said to have none.
        let end = row.end.map_or_else(|| "with no reset said".to_string(), utc);
        let early = if row.early { " (reset early)" } else { "" };
        // default: a window with no use said is said to have none.
        let highest = (row.highest).map_or_else(
            || "use not said".to_string(),
            |used| format!("highest use {:.0}%", used * 100.0),
        );
        lines.push(format!(
            "  {} {}: {} to {end}{early}, {highest}; {} rounds, {} pings, {} forks, {}",
            row.account,
            row.window,
            utc(row.start),
            row.rounds,
            row.pings,
            row.forks,
            stats_said(&row.stats)
        ));
    }
    if windows.left_out > 0 {
        lines.push(format!(
            "  And {} more: wf-agents system windows --days {days} --limit {}",
            windows.left_out,
            limit + windows.left_out
        ));
    }
    lines.push(
        "A round, ping or fork is counted where it ended. The history begins with the readings the engine keeps: none of before \
         them is kept, and a ping or fork kept with no account is in no window. Nothing is read while the engine is \
         stopped, and use of an account outside the engine is in its highest use but in none of the counts and tokens."
            .to_string(),
    );
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use web::system::usage::{UsageRow, WindowRow};

    use super::*;

    // What the owner types reaches the engine as typed: it cannot end the argument or add another.
    #[test]
    fn what_is_typed_is_encoded_into_the_request() {
        assert_eq!(
            usage_path(5, "model, account", 2),
            "/api/v1/system/usage?from=5&by=model%2C%20account&limit=2"
        );
        assert_eq!(
            windows_path(5, Some("a&limit=0"), 2),
            "/api/v1/system/windows?from=5&limit=2&account=a%26limit%3D0"
        );
    }

    // What is not known is said apart and never as zero, and rows the limit left out are said with the way to see them.
    #[test]
    fn usage_says_what_is_not_known_apart_and_how_many_rows_it_left_out() {
        let stats = Stats {
            count: 2,
            usd_micros: 1_500_000,
            unpriced: 1,
            write_unknown_tokens: 7,
            tokens_lower_bound: 1,
            unsplit_tokens: 9,
            cost_without_tokens: 1,
            ..Stats::default()
        };
        let usage = Usage {
            by: vec!["model".to_string(), "account".to_string()],
            total: stats.clone(),
            rows: vec![UsageRow {
                key: vec![Some("m".to_string()), None],
                stats,
            }],
            left_out: 3,
            empty_rounds: 4,
        };
        let said = usage_said(&usage, 7, 1);
        for part in [
            "m, account not recorded: 2 rounds, pings and forks, $1.50",
            "cache write of unknown duration 7",
            "cost of cache writes unknown",
            "fresh and written not told apart 9",
            "1 have a cost and no tokens",
            "1 cost more",
            "1 of them did not have all theirs counted",
            "And 3 more: wf-agents system usage --days 7 --by model,account --limit 4",
            "counted in no line: 4.",
        ] {
            assert!(said.contains(part), "{part:?} is not in:\n{said}");
        }
        assert!(!said.contains('{'), "no raw data: {said}");
        let priced = Stats {
            write_5m_usd_micros: Some(30_000_000),
            write_1h_usd_micros: Some(32_000_000),
            write_cost_partial: true,
            ..Stats::default()
        };
        let said = stats_said(&priced);
        let part = "cache writes ≈$62.00 (5 min ≈$30.00, 1 h ≈$32.00) of part of them, the rest unknown";
        assert!(said.contains(part), "{part:?} is not in:\n{said}");
    }

    // Each cycle is said with its account, its start and end, that it reset early, its most use and what was called in
    // it; where none was read, that is said, and not an empty list.
    #[test]
    fn windows_say_each_cycle_and_how_many_were_left_out() {
        let row = WindowRow {
            account: "work".to_string(),
            window: "weekly".to_string(),
            start: 0,
            end: Some(DAY),
            early: true,
            highest: Some(0.9),
            rounds: 3,
            pings: 2,
            forks: 1,
            stats: Stats::default(),
        };
        let windows = Windows {
            rows: vec![row],
            left_out: 2,
        };
        let said = windows_said(&windows, 7, None, 1);
        for part in [
            &format!("work weekly: {} to {} (reset early), highest use 90%", utc(0), utc(DAY)),
            "3 rounds, 2 pings, 1 forks",
            "And 2 more: wf-agents system windows --days 7 --limit 3",
        ] {
            assert!(said.contains(part), "{part:?} is not in:\n{said}");
        }
        let all_left_out = Windows {
            rows: Vec::new(),
            left_out: 2,
        };
        let said = windows_said(&all_left_out, 7, None, 0);
        assert!(
            said.contains("And 2 more: wf-agents system windows --days 7 --limit 2"),
            "{said}"
        );
        let empty = Windows {
            rows: Vec::new(),
            left_out: 0,
        };
        assert_eq!(
            windows_said(&empty, 7, Some("work"), 1),
            "No window of the account work was read in the last 7 days."
        );
        let none = windows_said(&empty, 7, None, 1);
        assert!(
            none.starts_with("No window of an account was read in the last 7 days."),
            "{none}"
        );
    }
}
