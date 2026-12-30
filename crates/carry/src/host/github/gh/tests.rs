//! Reading what GitHub answers, and what `gh` is given.

use super::*;

#[tokio::test]
async fn malformed_queue_page_metadata_keeps_the_entries_and_marks_a_gap() {
    for key in ["workflow_runs", "jobs"] {
        let dir = tempfile::tempdir().unwrap();
        let first: Vec<_> = (1..=PAGE).map(|id| json!({"id": id, "status": "queued"})).collect();
        let mut oversized = first.clone();
        oversized.push(first[0].clone());
        for (body, count, reason) in [
            (json!({"total_count": PAGE, (key): oversized}), PAGE, "page size"),
            (json!({(key): [first[0].clone()]}), 1, "list total"),
            (
                json!({"total_count": "unknown", (key): [first[0].clone()]}),
                1,
                "list total",
            ),
        ] {
            let gh = gh_with_pages(dir.path(), &[answer("200 OK", &body.to_string())]);
            let (entries, gap) = gh
                .queue_list("repos/o/r/actions/runs?status=queued", key, &mut 1, QueueJob::read)
                .await;
            assert_eq!(entries.len(), count, "{key}: {body}");
            assert!(gap.as_deref().is_some_and(|gap| gap.contains(reason)), "{key}: {gap:?}");
        }
    }
}

#[tokio::test]
async fn queue_lists_report_a_gap_when_a_duplicate_replaces_a_missing_entry() {
    for key in ["workflow_runs", "jobs"] {
        let dir = tempfile::tempdir().unwrap();
        let first: Vec<_> = (1..=PAGE).map(|id| json!({"id": id, "status": "queued"})).collect();
        let pages = [
            answer("200 OK", &json!({"total_count": PAGE + 1, (key): first}).to_string()),
            answer(
                "200 OK",
                &json!({"total_count": PAGE + 1, (key): [{"id": PAGE, "status": "queued"}]}).to_string(),
            ),
        ];
        let gh = gh_with_pages(dir.path(), &pages);
        let (entries, gap) = gh
            .queue_list("repos/o/r/actions/runs?status=queued", key, &mut 2, QueueJob::read)
            .await;
        assert_eq!(entries.len(), PAGE);
        assert_eq!(
            gap.as_deref(),
            Some("the distinct entries do not match GitHub's list total")
        );
    }
}

#[tokio::test]
async fn a_queue_list_keeps_valid_entries_when_its_total_changes_or_a_job_status_is_missing() {
    for key in ["workflow_runs", "jobs"] {
        let dir = tempfile::tempdir().unwrap();
        let first: Vec<_> = (1..=PAGE).map(|id| json!({"id": id, "status": "queued"})).collect();
        let first = answer("200 OK", &json!({"total_count": PAGE + 2, (key): first}).to_string());
        let read = |page: Value| gh_with_pages(dir.path(), &[first.clone(), answer("200 OK", &page.to_string())]);
        let endpoint = if key == "jobs" {
            "repos/o/r/actions/runs/7/jobs?filter=latest"
        } else {
            "repos/o/r/actions/runs?status=queued"
        };
        let gh = read(json!({"total_count": PAGE + 1, (key): [{"id": PAGE + 1, "status": "queued"}]}));
        let (entries, gap) = gh.queue_list(endpoint, key, &mut 2, QueueJob::read).await;
        assert!(entries.get(&(PAGE as u64 + 1)) == Some(&QueueJob::NoLabels));
        assert_eq!(entries.len(), PAGE + 1);
        assert_eq!(gap.as_deref(), Some("GitHub changed the list total during the read"));
        if key == "jobs" {
            let gh = read(json!({"total_count": PAGE + 2, (key): [
                {"id": PAGE + 1, "status": "queued"}, {"id": PAGE + 2}
            ]}));
            let (entries, gap) = gh.queue_list(endpoint, key, &mut 2, QueueJob::read).await;
            assert_eq!(entries.len(), PAGE + 1);
            assert!(entries.get(&(PAGE as u64 + 1)) == Some(&QueueJob::NoLabels));
            assert_eq!(gap.as_deref(), Some("a listed entry has no readable ID or status"));
        }
    }
}

#[tokio::test]
async fn a_workflow_seen_in_two_status_lists_has_its_latest_jobs_read_once() {
    let dir = tempfile::tempdir().unwrap();
    let listed = |status, ids: &[u64]| {
        let runs: Vec<_> = ids.iter().map(|id| json!({"id": id, "status": status})).collect();
        answer(
            "200 OK",
            &json!({"total_count": runs.len(), "workflow_runs": runs}).to_string(),
        )
    };
    let empty = answer("200 OK", r#"{"total_count":0,"workflow_runs":[]}"#);
    let jobs = answer(
        "200 OK",
        &json!({"total_count": 7, "jobs": [
            {"id": 1, "status": "queued", "labels": ["self-hosted", "linux"]},
            {"id": 2, "status": "queued", "labels": ["ubuntu-latest"]},
            {"id": 3, "status": "queued"},
            {"id": 4, "status": "pending"},
            {"id": 5, "status": "waiting"},
            {"id": 6, "status": "requested"},
            {"id": 7, "status": "in_progress"}
        ]})
        .to_string(),
    );
    let pages = [
        ("status=queued", listed("queued", &[7])),
        ("status=in_progress", listed("in_progress", &[7, 8])),
        ("status=waiting", empty.clone()),
        ("status=pending", empty.clone()),
        ("status=requested", empty),
        ("/runs/7/jobs?filter=latest", jobs),
        (
            "/runs/8/jobs?filter=latest",
            answer(
                "200 OK",
                r#"{"total_count":2,"jobs":[{"id":8,"status":"queued","labels":["self-hosted"]},{"id":9,"status":"completed"}]}"#,
            ),
        ),
    ];
    let mut script = String::from("#!/bin/sh\necho \"$*\" >> '{dir}/asked'\ncase \"$*\" in\n");
    for (index, (pattern, page)) in pages.iter().enumerate() {
        std::fs::write(dir.path().join(format!("{index}.out")), page).unwrap();
        script.push_str(&format!("*'{pattern}'*) cat '{{dir}}/{index}.out' ;;\n"));
    }
    script.push_str("*) exit 1 ;;\nesac\n");
    let script = script.replace("{dir}", &dir.path().display().to_string());
    let executable = dir.path().join("gh");
    std::fs::write(&executable, script).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &executable.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir.path(),
    );
    let mut remaining = 7;
    assert_eq!(
        gh.queue(&mut remaining).await,
        service::QueueCounts {
            observed: true,
            self_hosted: 2,
            other: 1,
            no_labels: 1,
            gap: None,
        }
    );
    assert_eq!(remaining, 0);
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    let job_reads: Vec<_> = asked.lines().filter(|line| line.contains("/runs/7/jobs?")).collect();
    assert_eq!(job_reads.len(), 1, "{asked}");
    assert!(job_reads[0].contains("filter=latest"), "{asked}");
    assert_eq!(
        asked
            .lines()
            .filter(|line| line.contains("/runs/8/jobs?filter=latest"))
            .count(),
        1,
        "{asked}"
    );
}

#[tokio::test]
async fn the_queue_distinguishes_an_empty_read_from_refusal_and_an_exhausted_budget() {
    let dir = tempfile::tempdir().unwrap();
    let empty = gh_with_body(dir.path(), &json!({"total_count": 0, "workflow_runs": []}));
    assert_eq!(
        empty.queue(&mut 5).await,
        service::QueueCounts {
            observed: true,
            ..service::QueueCounts::default()
        }
    );
    let limited = empty.queue(&mut 4).await;
    assert!(!limited.observed);
    assert!(
        limited.gap.as_deref().is_some_and(|gap| gap.contains("request limit")),
        "{limited:?}"
    );
    let refused = gh_with_answer(
        dir.path(),
        "403 Forbidden",
        &json!({"message": "Resource not accessible by integration"}),
    );
    let refused = refused.queue(&mut 5).await;
    assert!(!refused.observed);
    assert!(
        refused.gap.as_deref().is_some_and(|gap| gap.contains("refused access")),
        "{refused:?}"
    );
}

// The step that failed a job is the first of its steps whose conclusion is a failure, by the name GitHub gives it; a job
// that passed, and one whose steps list no failure, name none.
#[test]
fn a_job_names_the_first_step_that_failed_it() {
    let steps = json!([
        { "name": "Set up job", "conclusion": "success", "number": 1 },
        { "name": "Prepare the compiler", "conclusion": "failure", "number": 2 },
        { "name": "Time it", "conclusion": "skipped", "number": 3 },
        { "name": "Upload", "conclusion": "failure", "number": 4 },
    ]);
    let read = |conclusion: &str, steps: Value| {
        job(
            &json!({ "id": 2, "name": "measure", "status": "completed", "conclusion": conclusion,
            "completed_at": "2026-12-07T01:00:00Z", "steps": steps }),
        )
        .expect("a job")
    };
    assert_eq!(
        read("failure", steps.clone()).failed_step.as_deref(),
        Some("Prepare the compiler")
    );
    assert_eq!(read("failure", json!([])).failed_step, None);
    let passed = json!([{ "name": "Set up job", "conclusion": "success", "number": 1 }]);
    assert_eq!(read("success", passed).failed_step, None);
}

#[test]
fn a_job_is_read_by_its_conclusion_and_one_that_did_not_run_is_skipped() {
    let job = |status: &str, conclusion: Option<&str>| {
        job(
            &json!({ "id": 2, "name": "test", "status": status, "conclusion": conclusion, "html_url": "https://github.com/o/r/runs/1/job/2" }),
        )
    };
    assert_eq!(
        job("completed", Some("success")).map(|j| j.outcome),
        Some(Outcome::Passed)
    );
    assert_eq!(
        job("completed", Some("failure")).map(|j| (j.id, j.outcome)),
        Some((2, Outcome::Failed("failure".to_string()))),
        "a job is read with the id its log is read by"
    );
    assert_eq!(
        job("completed", Some("cancelled")).map(|j| j.outcome),
        Some(Outcome::Broken("cancelled".to_string()))
    );
    assert_eq!(job("in_progress", None).map(|j| j.outcome), Some(Outcome::Pending));
    // A job no runner has taken is told from one under way, whichever word GitHub has for waiting.
    for waiting in ["queued", "waiting", "pending", "requested"] {
        assert_eq!(
            job(waiting, None).map(|j| j.outcome),
            Some(Outcome::Queued),
            "{waiting}"
        );
    }
    assert_eq!(
        job("completed", Some("skipped")).map(|j| j.outcome),
        Some(Outcome::Skipped),
        "a job whose condition was false did not run, and is not left out"
    );
}

#[test]
fn a_job_with_unknown_status_is_distinct_from_one_that_completed_without_a_verdict() {
    let read = |status: Option<&str>, conclusion: Option<&str>| {
        job(
            &json!({ "id": 2, "name": "test", "status": status, "conclusion": conclusion,
            "runner_name": "nuc-2" }),
        )
        .expect("a job with a runner")
    };
    for (status, reason) in [(Some("future"), "status future"), (None, "no status")] {
        let completed = read(Some("completed"), Some(reason));
        let unknown = read(status, None);
        assert_eq!(completed.runner.as_deref(), Some("nuc-2"));
        assert_eq!(completed.runner, unknown.runner);
        assert_eq!(completed.outcome, Outcome::Broken(reason.to_string()));
        assert_ne!(completed.outcome, unknown.outcome, "{status:?}");
        assert!(completed.outcome.ended());
        assert!(!unknown.outcome.ended(), "{status:?}");
    }
}

#[test]
fn a_job_without_a_recognised_status_is_said_in_the_result_words() {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../flow/agents/tools/run_tests.toml"
    ));
    let mut tool: toml::Table = toml::from_str(text).expect("the file of run_tests reads");
    let result = tool
        .get_mut("result")
        .and_then(toml::Value::as_table_mut)
        .expect("run_tests has result words");
    result.insert("job_status_missing".to_string(), "no status was supplied".into());
    result.insert(
        "job_status_unrecognised".to_string(),
        "status {status} is unfamiliar".into(),
    );
    let tool: flow::agents::Tool = toml::Value::Table(tool).try_into().expect("the tool reads");
    let words = tool.result.expect("the words of a result");
    let lines = [
        json!({ "id": 2, "name": "test" }),
        json!({ "id": 3, "name": "test", "status": "future" }),
    ]
    .map(|body| super::super::fast::job_line(&words, &job(&body).expect("a job")));
    assert_eq!(
        lines,
        ["- test: no status was supplied", "- test: status future is unfamiliar"].map(str::to_string)
    );
}

// The time of a job is the whole seconds from its `started_at` to its `completed_at`, and only a job that ran to a
// conclusion has one: a cancelled job, one not complete and one that did not run did not finish.
#[test]
fn a_jobs_wall_time_is_read_from_its_two_stamps_when_it_ran_to_a_conclusion() {
    let took = |status: &str, conclusion: Option<&str>, started: Value, completed: Value| {
        job(&json!({
            "id": 2, "name": "test", "status": status, "conclusion": conclusion,
            "started_at": started, "completed_at": completed,
        }))
        .map(|j| j.took)
    };
    let (start, end) = (json!("2026-11-14T10:00:00Z"), json!("2026-11-14T10:03:12Z"));
    assert_eq!(
        took("completed", Some("success"), start.clone(), end.clone()),
        Some(Some(192))
    );
    assert_eq!(
        took("completed", Some("failure"), start.clone(), end.clone()),
        Some(Some(192))
    );
    assert_eq!(
        took("completed", Some("timed_out"), start.clone(), end.clone()),
        Some(Some(192))
    );
    for (status, conclusion) in [
        ("completed", Some("cancelled")),
        ("completed", Some("skipped")),
        ("in_progress", None),
    ] {
        assert_eq!(
            took(status, conclusion, start.clone(), end.clone()),
            Some(None),
            "{status} {conclusion:?} did not finish"
        );
    }
    // No usable stamp, no time: a missing one, a null, an order reversed, and any other form of a time.
    for (started, completed) in [
        (json!(null), end.clone()),
        (start.clone(), json!(null)),
        (end.clone(), start.clone()),
        (start.clone(), json!("2026-11-14T10:03:12.000Z")),
        (start.clone(), json!("2026-11-14T11:03:12+01:00")),
        (start.clone(), json!("2026-13-14T10:03:12Z")),
        (start.clone(), json!("2026-02-29T10:03:12Z")),
        (start.clone(), json!("2026-11-14T24:00:00Z")),
        (start.clone(), json!("2026-11-14 10:03:12Z")),
        (start.clone(), json!("2026-11-1\u{e9}T10:03:12Z")),
    ] {
        assert_eq!(
            took("completed", Some("success"), started.clone(), completed.clone()),
            Some(None),
            "{started} to {completed}"
        );
    }
}

// How long a job waited for a runner is the whole seconds from its `created_at` to its `started_at`, for a job a runner
// took, whatever came of it; a job no runner took, or that did not run, has none, and neither has one whose stamps GitHub
// gave in no usable form: none is read as no time, never as a time of none. Milliseconds.
#[test]
fn how_long_a_job_waited_for_a_runner_is_read_from_its_stamps_for_a_job_a_runner_took() {
    let queued = |status: &str, conclusion: Option<&str>, created: Value, started: Value| {
        job(&json!({
            "id": 2, "name": "test", "status": status, "conclusion": conclusion, "runner_name": "nuc-2",
            "created_at": created, "started_at": started, "completed_at": "2026-11-14T10:10:00Z",
        }))
        .map(|j| j.queued)
    };
    let (created, started) = (json!("2026-11-14T10:00:00Z"), json!("2026-11-14T10:00:25Z"));
    for (status, conclusion) in [
        ("completed", Some("success")),
        ("completed", Some("failure")),
        ("completed", Some("cancelled")),
        ("in_progress", None),
    ] {
        assert_eq!(
            queued(status, conclusion, created.clone(), started.clone()),
            Some(Some(25)),
            "{status} {conclusion:?} was taken by a runner"
        );
    }
    for (status, conclusion) in [("queued", None), ("completed", Some("skipped"))] {
        assert_eq!(
            queued(status, conclusion, created.clone(), started.clone()),
            Some(None),
            "{status} {conclusion:?} was never taken"
        );
    }
    for (made, began) in [
        (json!(null), started.clone()),
        (created.clone(), json!(null)),
        (started.clone(), created.clone()),
        (created.clone(), json!("2026-11-14T10:00:25.000Z")),
    ] {
        assert_eq!(
            queued("completed", Some("success"), made.clone(), began.clone()),
            Some(None),
            "{made} to {began}"
        );
    }
}

// A job gives the runner that took it, by name, and when GitHub created it, in milliseconds, also where no runner has
// taken it, which is when its wait for a runner began. GitHub gives null, or a name of nothing, before a runner has: none
// is read as no runner, never as a runner of no name; a stamp in no usable form is no time. Fails where a job still
// queued has no creation time, where a null name is read as a runner, or where the name is read from another field.
#[test]
fn a_job_gives_the_runner_that_took_it_and_when_it_was_created_also_where_no_runner_has_taken_it() {
    let read = |status: &str, runner: Value, created: Value| {
        job(&json!({
            "id": 2, "name": "test", "status": status, "conclusion": null,
            "created_at": created, "started_at": null, "completed_at": null,
            "runner_name": runner, "runner_group_name": "not the name",
        }))
        .map(|j| (j.runner, j.created))
    };
    let created = json!("2026-11-14T10:00:00Z");
    let at = Some(1_794_650_400_000);
    assert_eq!(
        read("in_progress", json!("runner-3"), created.clone()),
        Some((Some("runner-3".to_string()), at))
    );
    assert_eq!(read("queued", json!(null), created.clone()), Some((None, at)));
    assert_eq!(read("queued", json!(""), created.clone()), Some((None, at)));
    assert_eq!(read("queued", json!(null), json!("not a time")), Some((None, None)));
    assert_eq!(read("queued", json!(null), json!(null)), Some((None, None)));
}

// The seconds between two stamps hold over a day, a month, a year and a leap day, and none is lost at the March of a
// leap year.
#[test]
fn the_seconds_between_two_stamps_hold_across_days_months_years_and_leap_days() {
    let between = |from: &str, to: &str| seconds_between(from, to);
    assert_eq!(between("2026-11-14T10:00:00Z", "2026-11-14T10:00:00Z"), Some(0));
    assert_eq!(between("2026-11-14T23:59:59Z", "2026-11-15T00:00:00Z"), Some(1));
    assert_eq!(between("2026-11-30T23:59:00Z", "2026-12-01T00:01:00Z"), Some(120));
    assert_eq!(between("2026-12-31T23:59:59Z", "2027-01-01T00:00:00Z"), Some(1));
    assert_eq!(
        between("2024-02-28T00:00:00Z", "2024-03-01T00:00:00Z"),
        Some(2 * 86_400),
        "2024 has a 29th of February"
    );
    assert_eq!(
        between("2026-02-28T00:00:00Z", "2026-03-01T00:00:00Z"),
        Some(86_400),
        "2026 has none"
    );
    assert_eq!(
        between("2024-01-01T00:00:00Z", "2025-01-01T00:00:00Z"),
        Some(366 * 86_400)
    );
    assert_eq!(
        between("1999-12-31T00:00:00Z", "2000-03-01T00:00:00Z"),
        Some(61 * 86_400),
        "2000 is a leap year"
    );
    assert_eq!(
        between("2100-02-28T00:00:00Z", "2100-03-01T00:00:00Z"),
        Some(86_400),
        "2100 is not"
    );
    assert_eq!(epoch("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(epoch("2026-11-14T10:03:12Z"), Some(1_794_650_592));
}

// Reference: the Unix time of a day is 86 400 s times the days counted from 1970-01-01 on the Gregorian calendar, which
// this walk counts a month at a time, with no formula, and a day past a month's last is no day. The day of the month
// enters the time as it is counted, one day one more, so the first and the last day of a month hold every day between:
// each month of every year from 1970 to 2400, the leap years of each kind among them, is looked at at both ends.
#[test]
fn the_epoch_of_the_first_and_the_last_day_of_every_month_from_1970_to_2400_is_what_counting_the_days_gives() {
    let leap = |year: i64| (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let mut days = 0i64;
    for year in 1970..=2400i64 {
        let february = if leap(year) { 29 } else { 28 };
        for (month, length) in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
            .into_iter()
            .enumerate()
        {
            let month = month + 1;
            for day in [1, length] {
                let at = |time: &str| epoch(&format!("{year:04}-{month:02}-{day:02}T{time}Z"));
                let from = (days + day - 1) * 86_400;
                assert_eq!(at("00:00:00"), Some(from), "{year}-{month}-{day}");
                assert_eq!(at("23:59:59"), Some(from + 86_399), "{year}-{month}-{day}");
                assert_eq!(at("12:34:56"), Some(from + 45_296), "{year}-{month}-{day}");
            }
            days += length;
            let past = epoch(&format!("{year:04}-{month:02}-{:02}T00:00:00Z", length + 1));
            assert_eq!(past, None, "{year}-{month} has no day {}", length + 1);
        }
    }
}

// Reference: the Unix times the system's `date -u` gives for these stamps, and the two constants every Unix reference
// gives for the first and the last day of the years 1 to 9999.
#[test]
fn a_stamp_is_the_unix_time_the_systems_date_gives_for_it() {
    for (stamp, unix) in [
        ("2026-11-14T10:03:12Z", 1_794_650_592),
        ("2024-02-29T23:59:59Z", 1_709_251_199),
        ("2024-12-31T23:59:59Z", 1_735_689_599),
        ("2026-02-28T00:00:00Z", 1_772_236_800),
        ("2038-01-19T03:14:07Z", 2_147_483_647),
        ("2100-03-01T00:00:00Z", 4_107_542_400),
        ("2000-02-29T00:00:00Z", 951_782_400),
        ("1999-12-31T23:59:59Z", 946_684_799),
        ("2200-03-01T00:00:00Z", 7_263_216_000),
        ("2400-02-29T12:00:00Z", 13_574_606_400),
        ("0001-01-01T00:00:00Z", -62_135_596_800),
        ("9999-12-31T23:59:59Z", 253_402_300_799),
    ] {
        assert_eq!(epoch(stamp), Some(unix), "{stamp}");
    }
    assert_eq!(
        seconds_between("0001-01-01T00:00:00Z", "9999-12-31T23:59:59Z"),
        Some(253_402_300_799 + 62_135_596_800)
    );
}

// A stamp is the one form GitHub gives and no other: a sign, a blank, a lower-case mark or a letter that is not an
// ASCII digit in a field, or a form of another length, gives no time and never a wrong one.
#[test]
fn a_stamp_with_anything_but_digits_in_a_field_or_in_another_form_is_no_stamp() {
    for stamp in [
        "",
        "2026-11-14T10:03:12",
        "2026-11-14T10:03:12ZZ",
        "2026-11-14t10:03:12Z",
        "2026-11-14T10:03:12z",
        "+026-11-14T10:03:12Z",
        "2026-+1-14T10:03:12Z",
        "2026-11--4T10:03:12Z",
        "2026-11-14T 0:03:12Z",
        "2026-11-14T10:0 :12Z",
        "2026-11-14T10:03:1-Z",
        "2026-11-14T10:03:\u{e9}Z",
        "2026-11-14T10:03:12\u{e9}",
        "\u{663}026-11-14T10:03:12Z",
        "2026-00-14T10:03:12Z",
        "2026-11-00T10:03:12Z",
        "2026-11-31T10:03:12Z",
        "2026-11-14T10:60:00Z",
        "2026-11-14T10:00:60Z",
    ] {
        assert_eq!(epoch(stamp), None, "{stamp:?}");
        assert_eq!(seconds_between("2026-11-14T10:00:00Z", stamp), None, "{stamp:?}");
        assert_eq!(seconds_between(stamp, "2026-11-14T10:00:00Z"), None, "{stamp:?}");
    }
}

// Only a conclusion that judged the code gives a time: `neutral` counts as passed, while the others that end a job
// without judging it, GitHub's `action_required`, `stale` and `startup_failure`, give none.
#[test]
fn a_neutral_job_is_timed_and_one_that_ended_without_judging_the_code_is_not() {
    let took = |conclusion: &str| {
        job(&json!({
            "id": 2, "name": "test", "status": "completed", "conclusion": conclusion,
            "started_at": "2026-11-14T10:00:00Z", "completed_at": "2026-11-14T10:00:07Z",
        }))
        .map(|j| (j.outcome, j.took))
    };
    assert_eq!(took("neutral"), Some((Outcome::Passed, Some(7))));
    for conclusion in ["action_required", "stale", "startup_failure", "cancelled"] {
        let (outcome, took) = took(conclusion).expect("a job");
        assert!(matches!(outcome, Outcome::Broken(_)), "{conclusion}");
        assert_eq!(took, None, "{conclusion}");
    }
}

// A job GitHub cancelled at its time limit, as it gave one: the records keep how long its runner held it, that it was cut
// off and the step it stopped in. One no runner took keeps neither time nor wait, and a skipped job is not kept. Fails
// where a job that ended without judging the code is dropped, or its time is taken for the time a test or a check took.
#[test]
fn a_cancelled_job_a_runner_took_is_kept_with_its_time_and_step_and_a_skipped_one_is_not() {
    let read = |conclusion: &str, runner: Value| {
        let job = job(&json!({
            "id": 2, "name": "oldest-git", "status": "completed", "conclusion": conclusion,
            "runner_name": runner,
            "created_at": "2026-12-23T13:57:08Z", "started_at": "2026-12-23T13:57:15Z",
            "completed_at": "2026-12-23T14:12:32Z",
            "steps": [
                {"name": "Set up job", "status": "completed", "conclusion": "success", "number": 1},
                {"name": "Run ./.github/actions/oldest-git", "status": "completed", "conclusion": "cancelled", "number": 5},
            ],
        }))
        .expect("a job");
        super::super::fast::jobs_read(&[job], "", &[])
    };
    let kept = read("cancelled", json!("GitHub Actions 1000243079"));
    let [job] = kept.as_slice() else { panic!("{kept:?}") };
    assert_eq!((job.millis, job.passed, job.cut_off), (Some(917_000), None, true));
    assert_eq!(job.stopped_step.as_deref(), Some("Run ./.github/actions/oldest-git"));
    assert_eq!(job.queued_millis, Some(7_000));
    let kept = read("cancelled", json!(null));
    let [job] = kept.as_slice() else { panic!("{kept:?}") };
    assert_eq!((job.millis, job.queued_millis, job.cut_off), (None, None, true));
    assert_eq!(job.stopped_step, None, "no runner was in a step");
    assert_eq!(read("skipped", json!(null)), []);
}

#[test]
fn a_run_is_read_by_its_status_and_one_that_completed_cancelled_is_said_so() {
    let run = |status: &str, conclusion: Option<&str>| {
        run(&json!({
            "id": 43658592831u64,
            "display_title": "ci 0f3a",
            "status": status,
            "conclusion": conclusion,
            "html_url": "https://github.com/o/r/actions/runs/43658592831",
            "created_at": "2026-11-26T02:59:58Z",
        }))
        .expect("a run")
    };
    let going = run("in_progress", None);
    assert_eq!(
        going,
        Run {
            id: 43658592831,
            title: "ci 0f3a".to_string(),
            started: true,
            completed: false,
            conclusion: None,
            url: "https://github.com/o/r/actions/runs/43658592831".to_string(),
            took: None,
            cancelled_after: None,
            created: 1_795_661_998_000,
            attempt: None,
        }
    );
    let queued = run("queued", None);
    assert!(!queued.started && !queued.completed && !queued.cancelled());
    let cancelled = run("completed", Some("cancelled"));
    assert!(cancelled.completed && cancelled.cancelled());
    for judged in ["success", "failure", "timed_out", "startup_failure"] {
        let ended = run("completed", Some(judged));
        assert!(ended.completed && !ended.cancelled(), "{judged}");
        assert_eq!(ended.conclusion.as_deref(), Some(judged));
    }
}

// A run is read with the attempt GitHub says it is (`run_attempt`): 1 for the first of a run, and the next for each rerun in
// the same run. A run GitHub gives no attempt for has none, and is no other: the check that publishes the runs it judged by
// refuses such a run, where the number would otherwise be made up. Reference: GitHub's workflow run object, read on
// 2026-12-14 (`research/lot-check-runs.md`). Under a millisecond alone.
#[test]
fn a_run_is_read_with_the_attempt_github_gives_and_none_where_it_gives_none() {
    let read = |attempt: Value| {
        run(&json!({
            "id": 49449167114u64,
            "display_title": "ci 0f3a",
            "status": "completed",
            "conclusion": "success",
            "html_url": "https://github.com/o/r/actions/runs/49449167114",
            "created_at": "2026-11-26T02:59:58Z",
            "run_attempt": attempt,
        }))
        .expect("a run")
        .attempt
    };
    assert_eq!(read(json!(1)), Some(1));
    assert_eq!(read(json!(3)), Some(3));
    assert_eq!(read(Value::Null), None, "a run with no attempt has none");
    assert_eq!(read(json!("2")), None, "an attempt that is no number is none");
}

// A run that completed and was not cancelled took the time from its start to its last change, as GitHub records them;
// one under way, one cancelled and one whose times are not in GitHub's form took none. Only the cancelled one says how
// long it had run when it was cancelled. Milliseconds.
#[test]
fn a_run_that_completed_and_judged_took_from_its_start_to_its_last_change() {
    let run = |status: &str, conclusion: Option<&str>, updated: &str| {
        run(&json!({
            "id": 7, "display_title": "fast 0f3a", "status": status, "conclusion": conclusion,
            "html_url": "https://github.com/o/r/actions/runs/7", "created_at": "2026-11-26T11:59:58Z",
            "run_started_at": "2026-11-26T12:00:00Z", "updated_at": updated,
        }))
        .expect("a run")
    };
    let took = |status, conclusion, updated| run(status, conclusion, updated).took;
    assert_eq!(took("completed", Some("success"), "2026-11-26T12:03:20Z"), Some(200));
    assert_eq!(took("completed", Some("failure"), "2026-11-26T12:00:41Z"), Some(41));
    assert_eq!(took("in_progress", None, "2026-11-26T12:03:20Z"), None);
    assert_eq!(took("completed", Some("cancelled"), "2026-11-26T12:03:20Z"), None);
    assert_eq!(took("completed", Some("success"), "2026-11-26 12:03:20"), None);
    assert_eq!(took("completed", Some("success"), "2026-11-26T11:59:00Z"), None);
    let cancelled = |status, conclusion, updated| run(status, conclusion, updated).cancelled_after;
    assert_eq!(
        cancelled("completed", Some("cancelled"), "2026-11-26T12:03:20Z"),
        Some(200)
    );
    assert_eq!(cancelled("completed", Some("success"), "2026-11-26T12:03:20Z"), None);
    assert_eq!(cancelled("in_progress", None, "2026-11-26T12:03:20Z"), None);
}

// A job GitHub lists as `in_progress` that also gives a conclusion and the time it completed at has ended, by that
// conclusion: GitHub listed the job `lint` (144552772522) of run 47190058533 of this project so, for good, with the
// conclusion `failure`, when its run had completed. A job with no conclusion, or none of the time it completed at, is
// not ended by its status either way. Reference: that listing, read from GitHub's API; the fields below are its own.
#[test]
fn a_job_with_a_conclusion_and_a_completion_time_has_ended_whatever_its_status_says() {
    let read = |status: &str, conclusion: serde_json::Value, completed: serde_json::Value| {
        job(&json!({
            "id": 144552772522_u64, "name": "lint", "status": status, "conclusion": conclusion,
            "created_at": "2026-12-03T19:54:06Z", "started_at": "2026-12-03T19:54:08Z", "completed_at": completed,
            "html_url": "https://github.com/o/r/actions/runs/47190058533/job/144552772522",
        }))
        .expect("a job")
    };
    let observed = read("in_progress", json!("failure"), json!("2026-12-03T19:54:16Z"));
    assert_eq!(observed.outcome, Outcome::Failed("failure".to_string()));
    assert_eq!(observed.took, Some(8));
    let passed = read("in_progress", json!("success"), json!("2026-12-03T19:54:16Z"));
    assert_eq!(passed.outcome, Outcome::Passed);
    assert_eq!(read("in_progress", json!(null), json!(null)).outcome, Outcome::Pending);
    assert_eq!(
        read("in_progress", json!("failure"), json!(null)).outcome,
        Outcome::Pending,
        "a conclusion with no time it completed at"
    );
    assert_eq!(read("queued", json!(null), json!(null)).outcome, Outcome::Queued);
}

#[test]
fn a_pull_request_is_read_with_its_merge_commit_only_once_merged() {
    let mut value = json!({
        "number": 12,
        "html_url": "https://github.com/o/r/pull/12",
        "state": "open",
        "merged_at": null,
        "head": { "sha": "c0ffee", "ref": "work-1-0a1b2c3d" },
        "base": { "ref": "next" },
        "merge_commit_sha": "test-merge",
        "title": "Greet the user",
        "body": null,
        "draft": true,
        "node_id": "PR_kwDO",
        "updated_at": "2026-11-10T11:00:00Z",
    });
    let open = pull(&value).unwrap();
    assert_eq!(
        open,
        Pull {
            number: 12,
            url: "https://github.com/o/r/pull/12".to_string(),
            state: State::Open,
            head: "c0ffee".to_string(),
            base: "next".to_string(),
            merge_commit: None,
            title: "Greet the user".to_string(),
            body: String::new(),
            draft: true,
            node: "PR_kwDO".to_string(),
            updated: 1_794_308_400_000,
            branch: "work-1-0a1b2c3d".to_string(),
            from_fork: false,
        }
    );
    // A pull request whose head is in another repository, or in none that GitHub still has, is from a fork.
    value["head"]["repo"] = json!({ "full_name": "someone/r" });
    value["base"]["repo"] = json!({ "full_name": "o/r" });
    assert!(pull(&value).unwrap().from_fork);
    value["head"]["repo"] = json!({ "full_name": "o/r" });
    assert!(!pull(&value).unwrap().from_fork);
    value["head"]["repo"] = json!(null);
    assert!(pull(&value).unwrap().from_fork);
    value["head"] = json!({ "sha": "c0ffee", "ref": "work-1-0a1b2c3d" });
    value["base"] = json!({ "ref": "next" });
    value["state"] = json!("closed");
    assert_eq!(pull(&value).unwrap().state, State::Closed);
    value["merged_at"] = json!("2026-11-10T12:00:00Z");
    value["merge_commit_sha"] = json!("beef");
    let merged = pull(&value).unwrap();
    assert_eq!(
        (merged.state, merged.merge_commit.as_deref()),
        (State::Merged, Some("beef"))
    );
}

#[test]
fn the_requests_that_open_edit_ready_and_close_a_pull_request_are_as_githubs_api_takes_them() {
    let (method, path, body) = opening("o/r", "work-1-x", "main", "Greet the user", "It greets.");
    assert_eq!((method, path.as_str()), ("POST", "repos/o/r/pulls"));
    assert_eq!(
        body,
        json!({ "title": "Greet the user", "body": "It greets.", "head": "work-1-x", "base": "main", "draft": true })
    );
    let (method, path, body) = editing("o/r", 12, "Greet the user", "It greets by name.");
    assert_eq!((method, path.as_str()), ("PATCH", "repos/o/r/pulls/12"));
    assert_eq!(body, json!({ "title": "Greet the user", "body": "It greets by name." }));
    let (method, path, body) = readying("PR_kwDO");
    assert_eq!((method, path.as_str()), ("POST", "graphql"));
    assert_eq!(body["variables"], json!({ "id": "PR_kwDO" }));
    let query = body["query"].as_str().unwrap();
    assert!(
        query.contains("markPullRequestReadyForReview(input: {pullRequestId: $id})"),
        "{query}"
    );
    let [(said, at, comment), (close, pull, closed)] = closing("o/r", 12, "Its work ended without merging.");
    assert_eq!((said, at.as_str()), ("POST", "repos/o/r/issues/12/comments"));
    assert_eq!(comment, json!({ "body": "Its work ended without merging." }));
    assert_eq!((close, pull.as_str()), ("PATCH", "repos/o/r/pulls/12"));
    assert_eq!(closed, json!({ "state": "closed" }));
}

#[test]
fn an_answer_is_read_with_its_status_and_a_refusal_in_githubs_words() {
    let out = "HTTP/2.0 409 Conflict\r\nContent-Type: application/json\r\n\r\n{\"message\":\"Head branch was \
               modified. Review and try the merge again.\"}";
    let answer = included(out).unwrap();
    assert_eq!(answer.status, 409);
    assert_eq!(
        refusal(&answer),
        "HTTP 409: Head branch was modified. Review and try the merge again."
    );
    let listed = "HTTP/2.0 422 Unprocessable Entity\nX: y\n\n{\"message\":\"Validation Failed\",\"errors\":[{\"message\":\
                  \"A pull request already exists\"}]}";
    assert_eq!(
        refusal(&included(listed).unwrap()),
        "HTTP 422: Validation Failed; A pull request already exists"
    );
    assert_eq!(included("gh: not logged in"), None);
}

#[test]
fn only_an_http_404_refusal_of_a_known_get_can_pass_in_time() {
    use decide::run::Failure;
    let response = |status, message| included(&answer(status, message)).unwrap();
    let absent = response("404 Not Found", "{}");
    let read = refused(&absent, "GET", "repos/o/r/actions/runs/12");
    assert_eq!(read.clone().retry_known_read(false).kind, Some(Failure::Other));
    assert_eq!(
        read.said(|_| "elsewhere".into()).retry_known_read(true).kind,
        Some(Failure::Passing)
    );
    let write = refused(&absent, "POST", "repos/o/r/actions/jobs/12/rerun");
    assert_eq!(write.retry_known_read(true).kind, Some(Failure::Other));
    let hidden = refused(&response("403 Forbidden", "{}"), "GET", "repos/o/r/actions/runs/12");
    assert_eq!(
        hidden.said(|_| "HTTP 404".into()).retry_known_read(true).kind,
        Some(Failure::Other)
    );
    let limited = refused(
        &response("404 Not Found\r\nRetry-After: 30", "{}"),
        "GET",
        "repos/o/r/actions/runs/12",
    );
    assert_eq!(limited.retry_known_read(true).kind, Some(Failure::Held));
}

#[tokio::test]
async fn a_missing_pull_and_a_deleted_branch_keep_their_existing_404_semantics() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_answering(dir.path(), &answer("404 Not Found", "{}"));
    assert!(gh.pull(12).await.unwrap().is_none());
    gh.delete("work-12").await.expect("the branch is already absent");
    let missing = gh
        .branch_head("work-12")
        .await
        .expect_err("a missing branch has no head");
    assert_eq!(missing.kind, Some(decide::run::Failure::Other));
    assert!(missing.why.contains("GET repos/o/r/commits/work-12"), "{missing}");
}

// GitHub's refusal is of the kind its status tells, whatever its words: its own fault, or its limit on the requests it
// takes, passes by itself; any other refusal waits for the owner, though its words name a timeout.
#[test]
fn a_refusal_is_of_the_kind_its_status_tells_whatever_its_words() {
    use decide::run::Failure;
    let kind = |head: &str| {
        let out = format!("{head}\r\nContent-Type: application/json\r\n\r\n{{\"message\":\"Connection timed out\"}}");
        refused(&included(&out).expect("an answer"), "GET", "rate_limit").kind
    };
    for passes in [
        "HTTP/2.0 500 Internal Server Error",
        "HTTP/2.0 502 Bad Gateway",
        "HTTP/2.0 429 Too Many Requests",
        "HTTP/2.0 403 Forbidden\r\nX-RateLimit-Remaining: 0",
        "HTTP/2.0 403 Forbidden\r\nretry-after: 60",
    ] {
        assert_eq!(kind(passes), Some(Failure::Held), "{passes}");
    }
    for refused in [
        "HTTP/2.0 403 Forbidden\r\nX-RateLimit-Remaining: 4999",
        "HTTP/2.0 405 Method Not Allowed",
        "HTTP/2.0 422 Unprocessable Entity",
    ] {
        assert_eq!(kind(refused), Some(Failure::Other), "{refused}");
    }
}

// A limit that passes keeps what asked from being done for now, and says when it may be asked again as GitHub says it:
// in seconds by `retry-after`, at a time by the reset of the requests it takes, and, for a limit that gives neither, at
// least a minute; a fault of GitHub's own says nothing of when unless it gives `retry-after`. Any other refusal is held
// for nothing.
#[test]
fn a_limit_says_when_it_may_be_asked_again_as_github_says_it() {
    use decide::{Obstacle, Retry};
    let held = |head: &str, message: &str| {
        let out = format!("{head}\r\nContent-Type: application/json\r\n\r\n{{\"message\":\"{message}\"}}");
        refused(&included(&out).expect("an answer"), "GET", "rate_limit")
            .hindrance
            .map(|held| (held.obstacle, held.retry))
    };
    let limit = |retry| Some((Obstacle::Limit, retry));
    assert_eq!(
        held("HTTP/2.0 403 Forbidden\r\nretry-after: 60", "Forbidden"),
        limit(Some(Retry::In(60)))
    );
    assert_eq!(
        held(
            "HTTP/2.0 403 Forbidden\r\nx-ratelimit-remaining: 0\r\nx-ratelimit-reset: 1764000000",
            "API rate limit exceeded"
        ),
        limit(Some(Retry::At(1_764_000_000)))
    );
    assert_eq!(
        held(
            "HTTP/2.0 403 Forbidden\r\nx-ratelimit-remaining: 4999",
            "You have exceeded a secondary rate limit. Please wait a few minutes before you try again."
        ),
        limit(Some(Retry::In(60)))
    );
    assert_eq!(
        held("HTTP/2.0 429 Too Many Requests", "Slow down"),
        limit(Some(Retry::In(60)))
    );
    assert_eq!(
        held("HTTP/2.0 502 Bad Gateway", "Bad Gateway"),
        Some((Obstacle::Fault, None))
    );
    assert_eq!(
        held("HTTP/2.0 403 Forbidden\r\nx-ratelimit-remaining: 4999", "Forbidden"),
        None
    );
    assert_eq!(held("HTTP/2.0 422 Unprocessable Entity", "Validation Failed"), None);
}

// `gh` is given of the engine's environment only what git is given: no token the owner keeps there, which the call's
// own token is given beside (the module `app`). Milliseconds.
#[test]
fn gh_is_given_nothing_of_the_engines_environment_but_what_git_is() {
    let engine = [
        ("PATH", "/bin"),
        ("HOME", "/home/someone"),
        ("GH_TOKEN", "the owner's own"),
        ("GITHUB_TOKEN", "another"),
        ("ANTHROPIC_API_KEY", "a key"),
    ]
    .map(|(n, v)| (n.to_string(), v.to_string()));
    let env = environment(engine, Path::new("/data/gh"));
    // The engine's own home, which the agents' program is not given, and the owner's login of `gh` is not read from:
    // `gh` has a configuration directory of its own.
    assert!(
        env.contains(&("HOME".to_string(), "/home/someone".to_string())),
        "{env:?}"
    );
    let names: Vec<&str> = env.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "HOME",
            "PATH",
            "GH_CONFIG_DIR",
            "GH_PROMPT_DISABLED",
            "GH_NO_UPDATE_NOTIFIER",
            "NO_COLOR"
        ]
    );
    let gh = Gh::new(
        "gh",
        "o/r",
        Credential::Given("the engine's".to_string()),
        Path::new("/data/gh"),
    );
    assert!(!format!("{gh:?}").contains("the engine's"), "the token is not shown");
}

// A `gh` that never answers is given up at its limit, and its words say so. The runtime's clock is stopped, and moves on
// to the limit as soon as the call has nothing else to do: the limit passes at once, a call given up at another time is
// told by that clock, and a call without one would wait out the stand-in's half a minute and fail.
#[tokio::test(start_paused = true)]
async fn a_gh_that_never_answers_is_given_up_within_its_limit() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("gh");
    std::fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir.path(),
    )
    .within(std::time::Duration::from_millis(500));
    let began = std::time::Instant::now();
    let clock = tokio::time::Instant::now();
    let given_up = gh.pulls("work-1").await.expect_err("given up");
    let waited = clock.elapsed();
    assert!(
        std::time::Duration::from_millis(500) <= waited && waited < std::time::Duration::from_secs(1),
        "given up {waited:?} after it began, not at its limit of half a second"
    );
    assert!(given_up.why.contains("did not end within"), "{given_up}");
    assert_eq!(
        given_up.kind, None,
        "no answer tells no kind: the words are read for the network's"
    );
    assert!(began.elapsed() < std::time::Duration::from_secs(10));
}

// A job's log is asked for at its path with the escapes that colour it allowed, which `gh` otherwise refuses to print,
// and comes back as GitHub gave it, escapes and times and all; a log GitHub does not give is its refusal, in its words.
// A script stands in for `gh`: it runs in milliseconds, and no other test holds the request of a log.
#[tokio::test]
async fn a_jobs_log_is_asked_for_with_its_escapes_allowed_and_given_as_github_gave_it() {
    let dir = tempfile::tempdir().unwrap();
    let (script, args) = (dir.path().join("gh"), dir.path().join("args"));
    let text = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\ncase \"$*\" in\n*jobs/5/logs*) printf 'HTTP/2.0 200 OK\\r\\n\\r\\n\
         2026-11-21T09:00:00.0000000Z \\033[91merror\\033[0m: it failed\\n' ;;\n*) printf 'HTTP/2.0 404 Not \
         Found\\r\\n\\r\\n{{\"message\":\"Not Found\"}}' ;;\nesac\n",
        args.display()
    );
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir.path(),
    );
    let log = gh.log(5).await.expect("the log");
    assert_eq!(
        log,
        "2026-11-21T09:00:00.0000000Z \u{1b}[91merror\u{1b}[0m: it failed\n"
    );
    let asked = std::fs::read_to_string(&args).unwrap();
    let asked: Vec<&str> = asked.lines().collect();
    assert!(
        asked.contains(&"repos/o/r/actions/jobs/5/logs") && asked.contains(&"--allow-escape-sequences"),
        "{asked:?}"
    );
    let refused = gh.log(6).await.expect_err("no log");
    assert_eq!(refused.why, "HTTP 404: Not Found (GET repos/o/r/actions/jobs/6/logs)");
}

/// An open pull request of this number, as GitHub lists it: a draft where the number is even.
fn open_pull(number: u64) -> Value {
    json!({
        "number": number, "html_url": format!("https://github.com/o/r/pull/{number}"), "state": "open",
        "head": { "sha": "c0ffee", "ref": format!("work-{number}") }, "base": { "ref": "main" },
        "title": format!("Pull {number}"), "body": null,
        "draft": number.is_multiple_of(2), "node_id": format!("PR_{number}"), "updated_at": "2026-11-10T11:00:00Z",
    })
}

/// A `gh` in this directory that gives the open pull requests numbered from one, a hundred to a page, as many as
/// `count`; a page past them is empty.
fn gh_with_open_pulls(dir: &std::path::Path, count: u64) -> Gh {
    let pages = count.div_ceil(100);
    let mut cases = String::new();
    for page in 1..=pages {
        let listed: Vec<Value> = ((page - 1) * 100 + 1..=(page * 100).min(count))
            .map(open_pull)
            .collect();
        std::fs::write(dir.join(format!("page{page}")), Value::Array(listed).to_string()).unwrap();
        cases += &format!("*pulls?state=open*page={page}) cat '{}/page{page}' ;;\n", dir.display());
    }
    let branch_page = dir.join("branch");
    std::fs::write(&branch_page, json!([open_pull(2)]).to_string()).unwrap();
    cases.insert_str(
        0,
        &format!(
            "*pulls?state=open*head=o:work-2-0a1b2c3d*base=release%2Fmain*) cat '{}' ;;\n",
            branch_page.display()
        ),
    );
    let script = dir.join("gh");
    let text =
        format!("#!/bin/sh\nprintf 'HTTP/2.0 200 OK\\r\\n\\r\\n'\ncase \"$*\" in\n{cases}*) printf '[]' ;;\nesac\n");
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

// A repository's open pull requests come in pages of a hundred, and every page is read: a list cut at the first would
// hide the rest as if there were none. A script stands in for `gh` and gives the pages it is asked for; it runs in
// milliseconds, and no other test holds the request of a page.
#[tokio::test]
async fn every_page_of_the_open_pull_requests_is_read_and_each_is_read_with_its_update() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_open_pulls(dir.path(), 102);
    let pulls = gh.open_pulls().await.expect("the open pull requests");
    assert_eq!(
        pulls.iter().map(|p| p.number).collect::<Vec<_>>(),
        (1..=102).collect::<Vec<_>>()
    );
    assert_eq!(
        pulls.iter().filter(|p| p.draft).count(),
        51,
        "each is read with whether it is a draft"
    );
    assert!(pulls.iter().all(|p| p.updated == 1_794_308_400_000));
}

// A repository that holds as many open pull requests as the most that are read has them all read, and one that holds
// more is an `Err` and not a list cut short: the line of the most is where a list would begin to hide some. Each runs
// in milliseconds, with a script for `gh` as above.
#[tokio::test]
async fn as_many_open_pull_requests_as_the_most_are_all_read_and_one_more_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_open_pulls(dir.path(), OPEN_PULLS as u64);
    let all = gh.open_pulls().await.expect("the most are read");
    assert_eq!(all.len(), OPEN_PULLS);
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_open_pulls(dir.path(), OPEN_PULLS as u64 + 1);
    let branch = gh.open_branch_pulls("work-2-0a1b2c3d", "release/main").await.unwrap();
    assert_eq!(branch.iter().map(|pull| pull.number).collect::<Vec<_>>(), [2]);
    let refused = gh.open_pulls().await.expect_err("one more than the most");
    assert!(
        refused.why.contains("more than 1000 open pull requests"),
        "{}",
        refused.why
    );
}

/// A `gh` in this directory that answers a look at the runs of `fast.yml`, or at one run, as GitHub does, the status
/// line ending in a line feed and each header in a carriage return and a line feed: with the runs and the entity tag
/// `W/"7"`, or, to a look that sends that tag, with 304 and no body, exiting with 1 and saying so as `gh` does. Each
/// look's arguments are written to the file `asked`, one to a line, after a line `--`.
fn gh_with_runs(dir: &std::path::Path) -> Gh {
    let runs = json!({ "total_count": 1, "workflow_runs": [run_11()] });
    gh_with_body(dir, &runs)
}

/// The run 11 of `fast.yml` as GitHub gives it, under way.
fn run_11() -> Value {
    json!({
        "id": 11, "display_title": "fast 0f3a", "status": "in_progress", "conclusion": null,
        "html_url": "https://github.com/o/r/actions/runs/11", "created_at": "2026-11-26T02:59:58Z",
        "run_attempt": 1,
    })
}

/// As [`gh_with_runs`], answering each look with this body.
fn gh_with_body(dir: &std::path::Path, body: &Value) -> Gh {
    gh_with_answer(dir, "200 OK", body)
}

/// As [`gh_with_body`], answering each look with this status line, such as `404 Not Found`, and with this body.
fn gh_with_answer(dir: &std::path::Path, status: &str, body: &Value) -> Gh {
    std::fs::write(dir.join("runs.json"), body.to_string()).unwrap();
    let text = r#"#!/bin/sh
echo '--' >> '{dir}/asked'
printf '%s\n' "$@" >> '{dir}/asked'
case "$*" in
*'If-None-Match: W/"7"'*)
  printf 'HTTP/2.0 304 Not Modified\nEtag: "7"\r\nX-Ratelimit-Used: 7\r\n\r\n'
  echo 'gh: HTTP 304' >&2
  exit 1 ;;
*) printf 'HTTP/2.0 {status}\nContent-Type: application/json; charset=utf-8\r\nEtag: W/"7"\r\nX-Ratelimit-Used: 7\r\n\r\n'
  cat '{dir}/runs.json' ;;
esac
"#
    .replace("{dir}", &dir.display().to_string())
    .replace("{status}", status);
    let script = dir.join("gh");
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

/// What each look the `gh` of [`gh_with_runs`] was given asked, as its arguments.
fn looks_asked(dir: &std::path::Path) -> Vec<Vec<String>> {
    let asked = std::fs::read_to_string(dir.join("asked")).unwrap_or_default();
    (asked.split("--\n").skip(1))
        .map(|look| look.lines().map(str::to_string).collect())
        .collect()
}

// A look at a workflow's runs sends the entity tag of the answer it is given, and GitHub's 304 to it, on which `gh`
// exits with 1, is read as the runs unchanged, which costs nothing against GitHub's limit; a look with no tag, or with
// the tag of another answer, is given the runs and their tag. A script stands in for `gh`, as GitHub answered on
// 2026-11-04 (`research/ci-poll-cost.md`); it runs in milliseconds, and no other test holds what is sent to GitHub.
#[tokio::test]
async fn a_look_at_the_runs_sends_the_tag_it_is_given_and_reads_githubs_304_as_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_runs(dir.path());
    let listed = gh.runs("fast.yml", "main", None).await.expect("the runs");
    let run = Run {
        id: 11,
        title: "fast 0f3a".to_string(),
        started: true,
        completed: false,
        conclusion: None,
        url: "https://github.com/o/r/actions/runs/11".to_string(),
        took: None,
        cancelled_after: None,
        created: 1_795_661_998_000,
        attempt: Some(1),
    };
    let tagged = Listed::Runs {
        runs: vec![run],
        all: true,
        tag: Some("W/\"7\"".to_string()),
    };
    assert_eq!(listed, tagged);
    let unchanged = gh.runs("fast.yml", "main", Some("W/\"7\"")).await.expect("an answer");
    assert_eq!(unchanged, Listed::Unchanged);
    let older = gh.runs("fast.yml", "main", Some("W/\"6\"")).await.expect("the runs");
    assert_eq!(older, tagged, "the tag of another answer is given the runs");
    let path = "repos/o/r/actions/workflows/fast.yml/runs?branch=main&event=workflow_dispatch&per_page=100";
    let asked = looks_asked(dir.path());
    assert_eq!(asked.len(), 3);
    assert!(asked.iter().all(|look| look.iter().any(|a| a == path)), "{asked:?}");
    assert!(
        !asked[0].iter().any(|a| a.starts_with("If-None-Match")),
        "a look given no tag sends none: {:?}",
        asked[0]
    );
    let sent = |look: &[String]| {
        let at = look.iter().position(|a| a.starts_with("If-None-Match"))?;
        (look[at - 1] == "-H").then(|| look[at].clone())
    };
    assert_eq!(sent(&asked[1]).as_deref(), Some("If-None-Match: W/\"7\""));
    assert_eq!(sent(&asked[2]).as_deref(), Some("If-None-Match: W/\"6\""));
}

// A 304 is what GitHub answers to a look that sent a tag: to one that sent none it says nothing of the runs, and is no
// answer the engine can read, rather than an empty list.
#[tokio::test]
async fn a_304_to_a_look_that_sent_no_tag_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("gh");
    let text = "#!/bin/sh\nprintf 'HTTP/2.0 304 Not Modified\\nEtag: \"7\"\\r\\n\\r\\n'\nexit 1\n";
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir.path(),
    );
    let refused = gh.runs("fast.yml", "main", None).await.expect_err("no runs");
    assert!(refused.why.contains("though it was sent no entity tag"), "{refused}");
}

// A run of a workflow on a branch is read with the conclusion GitHub gives it, whatever the conclusion, the commit it
// ran on and the times it began and ended, in milliseconds. The times are those of 2026-11-26 03:00:00 and 03:41:20 UTC
// as the system's `date` gives them. One under way has no conclusion and no end, even where GitHub gives it a stale
// one; one not yet begun began when it was made; one with no number, address or commit, or with a time not in GitHub's
// form where it has none to fall back on, or a completed one with no time it ended, is not read.
#[test]
fn a_run_on_a_branch_is_read_with_how_it_ended_its_commit_and_when_it_began_and_ended() {
    let read = |status: &str, conclusion: Option<&str>, started: Option<&str>| {
        past(&json!({
            "id": 9u64, "status": status, "conclusion": conclusion, "head_sha": "0f3a9c", "event": "schedule",
            "html_url": "https://github.com/o/r/actions/runs/9",
            "created_at": "2026-11-26T02:59:58Z", "run_started_at": started,
            "updated_at": "2026-11-26T03:41:20Z",
        }))
    };
    let failed = read("completed", Some("failure"), Some("2026-11-26T03:00:00Z")).expect("a run");
    assert_eq!(
        failed,
        Past {
            id: 9,
            url: "https://github.com/o/r/actions/runs/9".to_string(),
            commit: "0f3a9c".to_string(),
            completed: true,
            conclusion: Some("failure".to_string()),
            started: 1_795_662_000_000,
            ended: Some(1_795_664_480_000),
        }
    );
    for how in [
        "success",
        "failure",
        "timed_out",
        "cancelled",
        "skipped",
        "neutral",
        "startup_failure",
        "action_required",
        "stale",
    ] {
        let run = read("completed", Some(how), Some("2026-11-26T03:00:00Z")).expect("a run");
        assert_eq!(run.conclusion.as_deref(), Some(how));
    }
    let going = read("in_progress", Some("failure"), Some("2026-11-26T03:00:00Z")).expect("a run");
    assert!(
        !going.completed && going.conclusion.is_none() && going.ended.is_none(),
        "{going:?}"
    );
    assert_eq!(going.started, 1_795_662_000_000);
    let queued = read("queued", None, None).expect("a run");
    assert!(!queued.completed && queued.ended.is_none(), "{queued:?}");
    assert_eq!(queued.started, 1_795_661_998_000, "it began when it was made");
    let unstamped = read("completed", Some("success"), Some("2026-11-26 03:00:00")).expect("a run");
    assert_eq!(
        unstamped.started, 1_795_661_998_000,
        "a time not in GitHub's form is not read"
    );
    assert!(past(&json!({ "status": "completed", "conclusion": "success" })).is_none());
    let whole = json!({
        "id": 9u64, "status": "completed", "conclusion": "success", "head_sha": "0f3a9c",
        "html_url": "https://github.com/o/r/actions/runs/9",
        "created_at": "2026-11-26T02:59:58Z", "run_started_at": "2026-11-26T03:00:00Z",
        "updated_at": "2026-11-26T03:41:20Z",
    });
    assert!(past(&whole).is_some());
    for left_out in ["id", "html_url", "head_sha", "updated_at"] {
        let mut run = whole.clone();
        run.as_object_mut().expect("an object").remove(left_out);
        assert!(past(&run).is_none(), "a run with no `{left_out}` is not read");
    }
    let mut unbegun = whole.clone();
    for left_out in ["created_at", "run_started_at"] {
        unbegun.as_object_mut().expect("an object").remove(left_out);
    }
    assert!(
        past(&unbegun).is_none(),
        "a run with no time it began or was made is not read"
    );
    let mut under_way = whole.clone();
    under_way["status"] = json!("in_progress");
    under_way.as_object_mut().expect("an object").remove("updated_at");
    assert_eq!(
        past(&under_way).expect("a run").ended,
        None,
        "a run not completed has no time it ended to need"
    );
}

// A look at the latest runs of a workflow on a branch asks for the runs of every event but pull requests, which a
// schedule is, where a look at those the engine dispatched asks for that event alone; it sends the entity tag it is
// given and reads GitHub's 304 to it as the runs unchanged, as a look at the runs of a dispatch does.
#[tokio::test]
async fn a_look_at_the_latest_runs_asks_for_every_event_but_pull_requests_and_reads_githubs_304_as_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_runs(dir.path());
    let scheduled = |id: u64, status: &str, conclusion: Option<&str>| {
        json!({
            "id": id, "status": status, "conclusion": conclusion, "head_sha": "0f3a9c", "event": "schedule",
            "html_url": format!("https://github.com/o/r/actions/runs/{id}"),
            "run_started_at": "2026-11-26T03:00:00Z", "updated_at": "2026-11-26T03:41:20Z",
        })
    };
    let runs = json!({ "total_count": 2, "workflow_runs": [
        scheduled(12, "in_progress", None),
        scheduled(11, "completed", Some("failure")),
    ] });
    std::fs::write(dir.path().join("runs.json"), runs.to_string()).unwrap();
    let Latest::Runs { runs, tag } = gh.latest_runs("nightly.yml", "main", None).await.expect("the runs") else {
        panic!("a look with no tag is given the runs");
    };
    assert_eq!(runs.iter().map(|run| run.id).collect::<Vec<_>>(), [12, 11]);
    assert!(!runs[0].completed && runs[1].completed);
    assert_eq!(tag.as_deref(), Some("W/\"7\""));
    let unchanged = gh
        .latest_runs("nightly.yml", "main", Some("W/\"7\""))
        .await
        .expect("an answer");
    assert_eq!(unchanged, Latest::Unchanged);
    let older = gh
        .latest_runs("nightly.yml", "main", Some("W/\"6\""))
        .await
        .expect("the runs");
    assert!(
        matches!(older, Latest::Runs { .. }),
        "the tag of another answer is given the runs"
    );
    let path = "repos/o/r/actions/workflows/nightly.yml/runs?branch=main&exclude_pull_requests=true&per_page=50";
    let asked = looks_asked(dir.path());
    assert_eq!(asked.len(), 3);
    assert!(asked.iter().all(|look| look.iter().any(|a| a == path)), "{asked:?}");
    assert!(
        asked.iter().flatten().all(|a| !a.contains("event=")),
        "no event is asked for: {asked:?}"
    );
    assert!(
        !asked[0].iter().any(|a| a.starts_with("If-None-Match")),
        "{:?}",
        asked[0]
    );
    let sent = |look: &[String]| {
        let at = look.iter().position(|a| a.starts_with("If-None-Match"))?;
        (look[at - 1] == "-H").then(|| look[at].clone())
    };
    assert_eq!(sent(&asked[1]).as_deref(), Some("If-None-Match: W/\"7\""));
    assert_eq!(sent(&asked[2]).as_deref(), Some("If-None-Match: W/\"6\""));
}

// The state GitHub gives a workflow is read from its answer; an answer that holds no state is refused, since a workflow
// whose state is not known cannot be told off from one that has not run.
#[tokio::test]
async fn a_workflow_gives_the_state_it_is_in_and_an_answer_with_none_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_body(
        dir.path(),
        &json!({ "id": 2, "path": ".github/workflows/whole-rebuild.yml", "state": "disabled_manually" }),
    );
    assert_eq!(gh.state("whole-rebuild.yml").await.unwrap(), "disabled_manually");
    let gh = gh_with_body(
        dir.path(),
        &json!({ "id": 2, "path": ".github/workflows/whole-rebuild.yml" }),
    );
    let why = gh.state("whole-rebuild.yml").await.unwrap_err();
    assert!(why.why.contains("has no `state`"), "{why}");
}

// Only an answer of 200 gives the state: another status is refused even when its body holds a state, so a refusal of
// GitHub is never read as the state of a workflow.
#[tokio::test]
async fn a_state_answer_that_is_not_200_is_refused() {
    for status in ["404 Not Found", "403 Forbidden"] {
        let dir = tempfile::tempdir().unwrap();
        let body = json!({ "id": 2, "path": ".github/workflows/whole-rebuild.yml", "state": "active" });
        let gh = gh_with_answer(dir.path(), status, &body);
        let why = gh.state("whole-rebuild.yml").await.unwrap_err();
        assert!(why.why.contains(&format!("HTTP {}", &status[..3])), "{status}: {why}");
    }
}

// A look at the latest runs that holds a run it cannot read, with no number, address, commit or time, or that holds no list
// of runs, is refused, as a list of the runs of a dispatch is: a run left out would make a workflow that has run look as
// if it had not, and a list that is missing is no list of no runs.
#[tokio::test]
async fn a_look_at_the_latest_runs_that_holds_a_run_it_cannot_read_or_no_list_of_runs_is_refused() {
    let whole = |id: u64| {
        json!({
            "id": id, "status": "completed", "conclusion": "success", "head_sha": "0f3a9c", "event": "schedule",
            "html_url": format!("https://github.com/o/r/actions/runs/{id}"),
            "created_at": "2026-11-26T02:59:58Z", "run_started_at": "2026-11-26T03:00:00Z",
            "updated_at": "2026-11-26T03:41:20Z",
        })
    };
    let mut accepted = Vec::new();
    for left_out in ["id", "html_url", "head_sha", "updated_at"] {
        let mut run = whole(9);
        run.as_object_mut().expect("an object").remove(left_out);
        let body = json!({ "total_count": 2, "workflow_runs": [whole(10), run] });
        let dir = tempfile::tempdir().unwrap();
        let gh = gh_with_pages(dir.path(), &[answer("200 OK", &body.to_string())]);
        match gh.latest_runs("nightly.yml", "main", None).await {
            Err(refused)
                if refused.why.contains("1 of its 2") && refused.kind == Some(decide::run::Failure::Passing) => {}
            other => accepted.push(format!("with no `{left_out}`: {other:?}")),
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let body = json!({ "total_count": 0 });
    let gh = gh_with_pages(dir.path(), &[answer("200 OK", &body.to_string())]);
    match gh.latest_runs("nightly.yml", "main", None).await {
        Err(refused) if refused.why.contains("no `workflow_runs`") => {}
        other => accepted.push(format!("with no list: {other:?}")),
    }
    assert!(accepted.is_empty(), "read where it should be refused: {accepted:?}");
}

// How many requests the App may still make is read from the core resource of what GitHub answers to `GET rate_limit`, as
// GitHub's reference shows it: the limit, what is left, and when the window ends in seconds since 1970, which is said in
// milliseconds as every time here is. An answer that leaves one of them out is refused naming it, and what is read is
// one request to that path. Fails where the search or the graphql resource is read for the core's, or a key left out is
// read as zero.
#[tokio::test]
async fn the_requests_the_app_may_still_make_are_read_from_the_core_resource_of_githubs_answer() {
    let recorded = json!({
        "resources": {
            "core": { "limit": 5000, "used": 10, "remaining": 4990, "reset": 1764000000 },
            "search": { "limit": 30, "used": 0, "remaining": 30, "reset": 1764000060 },
            "graphql": { "limit": 5000, "used": 0, "remaining": 5000, "reset": 1764003600 },
        },
        "rate": { "limit": 5000, "used": 10, "remaining": 4990, "reset": 1764000000 },
    });
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_pages(dir.path(), &[answer("200 OK", &recorded.to_string())]);
    let read = gh.rate_limit().await.expect("the limit");
    assert_eq!(
        read,
        RateLimit {
            limit: 5000,
            remaining: 4990,
            resets: 1_764_000_000_000
        }
    );
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert_eq!(asked.lines().count(), 1, "{asked}");
    assert!(asked.contains("rate_limit"), "{asked}");
    for left_out in ["limit", "remaining", "reset"] {
        let mut body = recorded.clone();
        body["resources"]["core"].as_object_mut().unwrap().remove(left_out);
        let dir = tempfile::tempdir().unwrap();
        let gh = gh_with_pages(dir.path(), &[answer("200 OK", &body.to_string())]);
        let refused = gh
            .rate_limit()
            .await
            .expect_err("an answer with a key left out is refused");
        assert!(
            refused.why.contains(&format!("resources.core.{left_out}")),
            "{}",
            refused.why
        );
    }
}

// The commit a branch is at is the `sha` of the commit GitHub answers to `GET repos/<repository>/commits/<branch>`, as
// GitHub's reference shows that answer: the commit's own `sha` at the top, with the tree's and each parent's below it,
// which are not the branch's. It is one request to that path. An answer with no `sha` is refused naming the path, and
// so is a branch GitHub has none of. Fails where another path is asked, or another key is read for the commit.
#[tokio::test]
async fn the_commit_a_branch_is_at_is_the_sha_of_the_commit_githubs_answer_to_the_branch_gives() {
    let recorded = json!({
        "sha": "6dcb09b5b57875f334f61aebed695e2e4193db5e",
        "node_id": "C_kwDOABC",
        "commit": {
            "message": "Merge a work",
            "tree": { "sha": "0123456789abcdef0123456789abcdef01234567" },
        },
        "parents": [{ "sha": "1111111111111111111111111111111111111111" }],
    });
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_pages(dir.path(), &[answer("200 OK", &recorded.to_string())]);
    let head = gh.branch_head("main").await.expect("the commit");
    assert_eq!(head, "6dcb09b5b57875f334f61aebed695e2e4193db5e");
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert_eq!(asked.lines().count(), 1, "{asked}");
    assert!(asked.contains("repos/o/r/commits/main"), "{asked}");
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_pages(dir.path(), &[answer("200 OK", r#"{"node_id":"C_kwDOABC"}"#)]);
    let refused = gh.branch_head("main").await.expect_err("an answer with no sha");
    assert!(
        refused.why.contains("repos/o/r/commits/main") && refused.why.contains("has no `sha`"),
        "{}",
        refused.why
    );
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_pages(dir.path(), &[answer("404 Not Found", r#"{"message":"Not Found"}"#)]);
    let refused = gh.branch_head("gone").await.expect_err("a branch GitHub has none of");
    assert!(refused.why.contains("404"), "{}", refused.why);
}

// A workflow with 2,500 runs on main, of which GitHub gives the latest thousand and a page of a hundred at a time, has
// the hundred of its first page read as the latest runs the nightly watch looks at, with one request: a read that follows
// `total_count` asks for pages GitHub will not give, which on 2026-11-30 kept every test and every merge check from
// running. The look at the runs a wait makes is held to the same by
// `the_latest_runs_of_a_workflow_are_read_and_no_page_after_the_first`. Fails where a second page is asked for.
#[tokio::test]
async fn the_latest_runs_of_a_workflow_with_2500_runs_are_the_page_of_a_hundred_with_one_request() {
    let runs: Vec<Value> = (0..100u64)
        .map(|n| {
            let id = 5000 - n;
            json!({
                "id": id, "status": "completed", "conclusion": "success", "head_sha": "0f3a9c",
                "event": "schedule", "html_url": format!("https://github.com/o/r/actions/runs/{id}"),
                "run_started_at": "2026-11-26T03:00:00Z", "updated_at": "2026-11-26T03:41:20Z",
            })
        })
        .collect();
    let more = "Link: <https://api.github.com/repositories/1/actions/workflows/2/runs?page=2>; rel=\"next\"";
    let dir = tempfile::tempdir().unwrap();
    let body = json!({ "total_count": 2500, "workflow_runs": runs });
    let page = format!("HTTP/2.0 200 OK\r\n{more}\r\n\r\n{body}");
    let gh = gh_with_pages(dir.path(), &[page]);
    let read = match gh.latest_runs("nightly.yml", "main", None).await.expect("the runs") {
        Latest::Runs { runs, .. } => runs.len(),
        Latest::Unchanged => panic!("a look with no tag is given the runs"),
    };
    assert_eq!(read, 100, "the page it was given");
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert_eq!(asked.lines().count(), 1, "a second page was asked for: {asked}");
    assert!(!asked.contains("page=2"), "{asked}");
}

// A 304 to a look at the latest runs that sent no tag says nothing of the runs, and is refused, not read as no runs.
#[tokio::test]
async fn a_304_to_a_look_at_the_latest_runs_that_sent_no_tag_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("gh");
    let text = "#!/bin/sh\nprintf 'HTTP/2.0 304 Not Modified\\nEtag: \"7\"\\r\\n\\r\\n'\nexit 1\n";
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir.path(),
    );
    let refused = gh.latest_runs("nightly.yml", "main", None).await.expect_err("no runs");
    assert!(refused.why.contains("though it was sent no entity tag"), "{refused}");
}

// A look at the runs a push started asks for the runs of the commit that the event `push` made, none of a pull request,
// and reads each run with the file of its workflow, `path`, taken as it is or as `<file>@<ref>`, and the branch it ran
// on; a run with no `path` or no branch is not read. A script stands in for `gh`; it runs in milliseconds, and no other
// test holds what is sent to GitHub for it.
#[tokio::test]
async fn a_look_at_the_runs_a_push_started_asks_for_the_commit_and_reads_the_file_and_branch_of_each() {
    let dir = tempfile::tempdir().unwrap();
    let on = |id: u64, path: &str, branch: &str| {
        json!({
            "id": id, "display_title": "tmp", "status": "completed", "conclusion": "success", "path": path,
            "head_branch": branch, "html_url": format!("https://github.com/o/r/actions/runs/{id}"),
            "created_at": "2026-11-26T02:59:58Z", "run_started_at": "2026-11-26T03:00:00Z",
            "updated_at": "2026-11-26T03:41:20Z", "run_attempt": 1,
        })
    };
    let runs = json!({ "total_count": 2, "workflow_runs": [
        on(21, ".github/workflows/tmp-a.yml", "wf-try/w/call/1"),
        on(22, ".github/workflows/tmp-b.yml@refs/heads/wf-try/w/call/1", "wf-try/w/call/1"),
    ] });
    let gh = gh_with_body(dir.path(), &runs);
    let (listed, all) = gh.commit_runs("0f3a9c", "wf-try/w/call/1").await.expect("the runs");
    assert!(all);
    let read: Vec<(u64, &str, &str)> = (listed.iter())
        .map(|p| (p.run.id, p.path.as_str(), p.branch.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            (21, ".github/workflows/tmp-a.yml", "wf-try/w/call/1"),
            (22, ".github/workflows/tmp-b.yml", "wf-try/w/call/1"),
        ]
    );
    let asked = looks_asked(dir.path());
    let path = "repos/o/r/actions/runs?head_sha=0f3a9c&branch=wf-try%2Fw%2Fcall%2F1&event=push&\
                exclude_pull_requests=true&per_page=100";
    assert!(asked.iter().all(|look| look.iter().any(|a| a == path)), "{asked:?}");
    for left_out in ["path", "head_branch"] {
        let mut run = on(23, ".github/workflows/tmp-c.yml", "wf-try/w/call/1");
        run.as_object_mut().expect("an object").remove(left_out);
        assert!(pushed(&run).is_none(), "a run with no `{left_out}` is not read");
    }
}

// A list of the runs a push started that GitHub counts more of than it lists, as it lists a hundred at most, is said
// not to hold every run: a caller cannot take the absence of a run in it for the run's absence. A script stands in for
// `gh`; milliseconds, and no other test gives `commit_runs` a count that exceeds its list.
#[tokio::test]
async fn a_list_of_the_runs_a_push_started_that_counts_more_than_it_lists_is_not_every_run() {
    let dir = tempfile::tempdir().unwrap();
    let run = json!({
        "id": 31, "display_title": "tmp", "status": "completed", "conclusion": "success",
        "path": ".github/workflows/tmp-a.yml", "head_branch": "wf-try/w/call/1",
        "html_url": "https://github.com/o/r/actions/runs/31", "created_at": "2026-11-26T02:59:58Z",
        "run_started_at": "2026-11-26T03:00:00Z", "updated_at": "2026-11-26T03:41:20Z", "run_attempt": 1,
    });
    let gh = gh_with_body(dir.path(), &json!({ "total_count": 101, "workflow_runs": [run] }));
    let (listed, all) = gh.commit_runs("0f3a9c", "wf-try/w/call/1").await.expect("the runs");
    assert_eq!(listed.len(), 1);
    assert!(!all, "101 runs counted, one listed");
}

// The steps of a job are read in the order GitHub lists them, each with how it ended and, where it ran to a conclusion,
// its seconds; one that did not run is skipped, and one under way is pending. Microseconds; no other test reads the
// steps of a job.
#[test]
fn the_steps_of_a_job_are_read_in_order_with_how_each_ended_and_its_seconds() {
    let job = json!({
        "id": 5, "name": "measure", "status": "completed", "conclusion": "failure",
        "completed_at": "2026-11-26T03:00:09Z", "started_at": "2026-11-26T03:00:00Z",
        "html_url": "https://github.com/o/r/runs/5",
        "steps": [
            { "name": "Set up job", "status": "completed", "conclusion": "success",
              "started_at": "2026-11-26T03:00:00Z", "completed_at": "2026-11-26T03:00:02Z" },
            { "name": "Run ./bench.sh", "status": "completed", "conclusion": "failure",
              "started_at": "2026-11-26T03:00:02Z", "completed_at": "2026-11-26T03:00:09Z" },
            { "name": "Upload", "status": "completed", "conclusion": "skipped" },
            { "name": "Post Run actions/checkout", "status": "in_progress", "conclusion": null },
        ],
    });
    let steps = job_steps(&job);
    assert_eq!(
        steps
            .iter()
            .map(|s| (s.name.as_str(), s.outcome.clone(), s.took))
            .collect::<Vec<_>>(),
        [
            ("Set up job", Outcome::Passed, Some(2)),
            ("Run ./bench.sh", Outcome::Failed("failure".to_string()), Some(7)),
            ("Upload", Outcome::Skipped, None),
            ("Post Run actions/checkout", Outcome::Pending, None),
        ]
    );
}

/// A `gh` in this directory that answers a look at the jobs of a run as GitHub does: with a job queued and a job under
/// way and the entity tag `W/"3"`, or, to a look that sends that tag, with 304 and no body, exiting with 1 as `gh` does.
/// Each look's arguments are written to the file `asked`, one to a line, after a line `--`.
fn gh_with_jobs(dir: &std::path::Path) -> Gh {
    let jobs = json!({ "total_count": 2, "jobs": [
        { "id": 5, "name": "test", "status": "queued", "conclusion": null, "html_url": "https://github.com/o/r/runs/5", "labels": ["self-hosted", "14900k"] },
        { "id": 6, "name": "lint", "status": "in_progress", "conclusion": null, "html_url": "https://github.com/o/r/runs/6", "labels": ["ubuntu-24.04"] },
    ] });
    std::fs::write(dir.join("jobs.json"), jobs.to_string()).unwrap();
    let text = r#"#!/bin/sh
echo '--' >> '{dir}/asked'
printf '%s\n' "$@" >> '{dir}/asked'
case "$*" in
*'If-None-Match: W/"3"'*)
  printf 'HTTP/2.0 304 Not Modified\nEtag: "3"\r\n\r\n'
  echo 'gh: HTTP 304' >&2
  exit 1 ;;
*) printf 'HTTP/2.0 200 OK\nContent-Type: application/json; charset=utf-8\r\nEtag: W/"3"\r\n\r\n'
  cat '{dir}/jobs.json' ;;
esac
"#
    .replace("{dir}", &dir.display().to_string());
    let script = dir.join("gh");
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

// A look at a run's jobs sends the entity tag it is given, as a look at a workflow's runs does, and GitHub's 304 to it is
// read as the jobs unchanged, which costs nothing against GitHub's limit; and a job no runner has taken is read as
// queued, one under way as pending. A script stands in for `gh`; it runs in milliseconds, and no other test holds what
// is sent to GitHub.
#[tokio::test]
async fn a_look_at_the_jobs_sends_the_tag_it_is_given_and_reads_githubs_304_as_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_jobs(dir.path());
    let listed = gh.jobs(9_u64.into(), None).await.expect("the jobs");
    let job = |id: u64, name: &str, outcome: Outcome, labels: &[&str]| Check {
        id,
        name: name.to_string(),
        outcome,
        url: Some(format!("https://github.com/o/r/runs/{id}")),
        took: None,
        queued: None,
        labels: labels.iter().map(|label| label.to_string()).collect(),
        runner: None,
        created: None,
        failed_step: None,
        unsettled: None,
        steps: Vec::new(),
        cut_after: None,
    };
    assert_eq!(
        listed,
        Jobs::Listed {
            jobs: vec![
                job(5, "test", Outcome::Queued, &["self-hosted", "14900k"]),
                job(6, "lint", Outcome::Pending, &["ubuntu-24.04"]),
            ],
            tag: Some("W/\"3\"".to_string()),
        }
    );
    let unchanged = gh.jobs(9_u64.into(), Some("W/\"3\"")).await.expect("an answer");
    assert_eq!(unchanged, Jobs::Unchanged);
    let older = gh.jobs(9_u64.into(), Some("W/\"2\"")).await.expect("the jobs");
    assert_eq!(older, listed, "the tag of another answer is given the jobs");
    let asked = looks_asked(dir.path());
    assert_eq!(asked.len(), 3);
    let path = "repos/o/r/actions/runs/9/jobs?per_page=100";
    assert!(asked.iter().all(|look| look.iter().any(|a| a == path)), "{asked:?}");
    assert!(
        !asked[0].iter().any(|a| a.starts_with("If-None-Match")),
        "{:?}",
        asked[0]
    );
    assert!(asked[1].iter().any(|a| a == "If-None-Match: W/\"3\""), "{:?}", asked[1]);
}

/// A `gh` in this directory that answers each look with the whole answer, status line and body, kept for the page the
/// look names, the first where it names none; each look's arguments are written to the file `asked`.
fn gh_with_pages(dir: &std::path::Path, pages: &[String]) -> Gh {
    for (i, page) in pages.iter().enumerate() {
        std::fs::write(dir.join(format!("{}.out", i + 1)), page).unwrap();
    }
    let text = r#"#!/bin/sh
echo "$*" >> '{dir}/asked'
case "$*" in
*'page=3'*) cat '{dir}/3.out' ;;
*'page=2'*) cat '{dir}/2.out' ;;
*) cat '{dir}/1.out' ;;
esac
"#
    .replace("{dir}", &dir.display().to_string());
    let script = dir.join("gh");
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

#[tokio::test]
async fn a_workflow_dispatch_sends_a_json_manifest_as_one_string_input() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("gh");
    let body = dir.path().join("body");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\ncat > '{}'\nprintf 'HTTP/2 204 No Content\\r\\n\\r\\n'\n",
            body.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir.path(),
    );
    let value = r#"{"manifest":{"version":1},"sha256":"example"}"#;
    gh.dispatch("ci.yml", "main", &[("review_manifest".to_string(), value.to_string())])
        .await
        .unwrap();
    let asked: Value = serde_json::from_slice(&std::fs::read(body).unwrap()).unwrap();
    assert_eq!(asked, json!({"ref":"main","inputs":{"review_manifest":value}}));
}

#[tokio::test]
async fn a_dispatch_receipt_is_requested_at_the_top_level_and_needs_a_positive_run_id() {
    use std::os::unix::fs::PermissionsExt;

    let inputs = [("call".to_string(), "merge-check".to_string())];
    for (status, response, expected) in [
        ("200 OK", r#"{"workflow_run_id":42}"#, DispatchReceipt::Run(42)),
        ("204 No Content", "", DispatchReceipt::NoDetails),
        ("200 OK", "bad JSON", DispatchReceipt::InvalidDetails),
        ("200 OK", "{}", DispatchReceipt::InvalidDetails),
        ("200 OK", r#"{"workflow_run_id":0}"#, DispatchReceipt::InvalidDetails),
        ("200 OK", r#"{"workflow_run_id":"42"}"#, DispatchReceipt::InvalidDetails),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("gh");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\ncat > '{}/body'\nprintf '%s\\r\\n\\r\\n%s' 'HTTP/2 {status}' '{response}'\n",
                dir.path().display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let gh = Gh::new(
            &script.display().to_string(),
            "o/r",
            Credential::Given("token".into()),
            dir.path(),
        );
        assert_eq!(
            gh.dispatch_request("ci.yml", "main", &inputs, true).await.unwrap(),
            expected
        );
        let sent: Value = serde_json::from_slice(&std::fs::read(dir.path().join("body")).unwrap()).unwrap();
        assert_eq!(
            sent,
            json!({"ref":"main","inputs":{"call":"merge-check"},"return_run_details":true})
        );
    }
}

#[tokio::test]
async fn a_dispatch_with_no_response_is_distinct_from_a_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_pages(
        dir.path(),
        &[answer("422 Unprocessable Entity", r#"{"message":"No ref found"}"#)],
    );
    let failure = gh.dispatch_request("ci.yml", "main", &[], true).await.unwrap_err();
    assert_eq!(failure.kind, Some(decide::run::Failure::Other));
    assert!(failure.why.contains("No ref found"), "{failure:?}");
    std::fs::write(dir.path().join("1.out"), "").unwrap();
    let failure = gh.dispatch_request("ci.yml", "main", &[], true).await.unwrap_err();
    assert_ne!(failure.kind, Some(decide::run::Failure::Other));
    assert!(failure.why.contains("gave no answer"), "{failure:?}");
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert_eq!(asked.lines().count(), 2, "each attempt sent one request");
}

// Running a job again is a POST to the job's own rerun, by its number, and only GitHub's 201 takes it: a refusal says
// GitHub's words, and a 204, which GitHub gives no rerun, is no run again. A script stands in for `gh` that writes each
// call's arguments to a file; it runs in milliseconds, and no other test holds what is sent to run a job again.
#[tokio::test]
async fn a_job_is_run_again_by_a_post_to_its_rerun_and_only_a_201_takes_it() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_pages(dir.path(), &[answer("201 Created", "")]);
    gh.rerun_job(77).await.expect("GitHub took the job again");
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert!(asked.contains("--method POST"), "{asked}");
    assert!(asked.contains("repos/o/r/actions/jobs/77/rerun"), "{asked}");
    let refusal = answer(
        "403 Forbidden",
        r#"{"message":"Resource not accessible by integration"}"#,
    );
    for (status, answered) in [("403", refusal), ("204", answer("204 No Content", ""))] {
        let dir = tempfile::tempdir().unwrap();
        let gh = gh_with_pages(dir.path(), &[answered]);
        let refused = gh.rerun_job(77).await.expect_err(status);
        assert!(refused.why.contains(status), "{}", refused.why);
    }
}

/// A job of a run as GitHub lists it, that ran and passed.
fn passed_job(id: u64) -> Value {
    json!({ "id": id, "name": format!("job {id}"), "status": "completed", "conclusion": "success",
        "html_url": format!("https://github.com/o/r/runs/{id}") })
}

// A run of more jobs than a page holds has every page read, by the total GitHub says: a list read as its first page
// would show 100 jobs of 150, and the check would be read as whole. A script stands in for `gh`; it runs in milliseconds.
#[tokio::test]
async fn a_run_of_more_jobs_than_a_page_holds_has_every_page_of_them_read() {
    let dir = tempfile::tempdir().unwrap();
    let page = |from: u64, to: u64| {
        let jobs: Vec<Value> = (from..=to).map(passed_job).collect();
        answer("200 OK", &json!({ "total_count": 150, "jobs": jobs }).to_string())
    };
    let gh = gh_with_pages(dir.path(), &[page(1, 100), page(101, 150)]);
    let Jobs::Listed { jobs, .. } = gh.jobs(9_u64.into(), None).await.expect("the jobs") else {
        panic!("the jobs are listed");
    };
    assert_eq!(
        jobs.iter().map(|j| j.id).collect::<Vec<_>>(),
        (1..=150).collect::<Vec<_>>()
    );
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert!(asked.lines().any(|look| look.contains("page=2")), "{asked}");
}

// A list that gives no total, or a page longer than a page, is refused, not read as the jobs it holds: what GitHub did
// not say is not that there are no more. A list short of its total, whose next page is empty, fails in passing and
// says how many of how many it read, so that the list is read again.
#[tokio::test]
async fn a_list_of_jobs_with_no_total_is_refused_and_one_short_of_its_total_fails_in_passing() {
    let jobs = |n: u64, total: Option<u64>| {
        let list: Vec<Value> = (1..=n).map(passed_job).collect();
        let mut body = json!({ "jobs": list });
        if let Some(total) = total {
            body["total_count"] = json!(total);
        }
        answer("200 OK", &body.to_string())
    };
    let dir = tempfile::tempdir().unwrap();
    let refused = gh_with_pages(dir.path(), &[jobs(2, None)])
        .jobs(9_u64.into(), None)
        .await
        .expect_err("no total");
    assert!(refused.why.contains("total_count"), "{}", refused.why);
    assert_eq!(
        refused.kind, None,
        "a list with no total is refused, not failed in passing: {refused:?}"
    );
    let dir = tempfile::tempdir().unwrap();
    let empty = answer("200 OK", r#"{"total_count":150,"jobs":[]}"#);
    let short = gh_with_pages(dir.path(), &[jobs(100, Some(150)), empty])
        .jobs(9_u64.into(), None)
        .await
        .expect_err("an empty page");
    assert!(short.why.contains("on page 2"), "{}", short.why);
    assert!(short.why.contains("where 100 of 150 are read"), "{}", short.why);
    assert_eq!(short.kind, Some(decide::run::Failure::Passing), "{short:?}");
    assert_eq!(short.hindrance, None, "{short:?}");
}

// A job that gives no status has an unknown outcome, saying why; one that gives no name is
// not read at all, and the list that holds it is refused as a failure in passing, which GitHub gives of a job just
// begun and gives whole a moment later, and the round is tried again. Fails where such a job is left out of the list, or
// the refusal is of a kind no wait mends.
#[tokio::test]
async fn a_job_that_gives_no_status_is_unknown_and_one_with_no_name_refuses_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let body =
        json!({ "total_count": 1, "jobs": [{ "id": 7, "name": "lint", "html_url": "https://github.com/o/r/runs/7" }] });
    let gh = gh_with_pages(dir.path(), &[answer("200 OK", &body.to_string())]);
    let Jobs::Listed { jobs, .. } = gh.jobs(9_u64.into(), None).await.expect("the jobs") else {
        panic!("the jobs are listed");
    };
    assert_eq!(jobs[0].outcome, Outcome::Unknown(None));
    let dir = tempfile::tempdir().unwrap();
    let body = json!({ "total_count": 2, "jobs": [passed_job(1), { "id": 2, "status": "queued" }] });
    let gh = gh_with_pages(dir.path(), &[answer("200 OK", &body.to_string())]);
    let refused = gh.jobs(9_u64.into(), None).await.expect_err("a job with no name");
    assert!(refused.why.contains("1 of its 2"), "{}", refused.why);
    assert_eq!(refused.kind, Some(decide::run::Failure::Passing), "{refused:?}");
    assert_eq!(refused.hindrance, None, "{refused:?}");
}

// The jobs of a response that lists a job as in progress with its conclusion and the time it completed at are read as
// ended, and so the engine, which waits for the jobs of a completed run to end, is not held by it. Reference: GitHub's
// listing of the jobs of run 47190058533, whose fields these are.
#[tokio::test]
async fn the_jobs_of_a_response_that_lists_a_failed_job_as_in_progress_are_read_as_ended() {
    let dir = tempfile::tempdir().unwrap();
    let body = json!({ "total_count": 2, "jobs": [
        { "id": 144552772522_u64, "name": "lint", "status": "in_progress", "conclusion": "failure",
          "created_at": "2026-12-03T19:54:06Z", "started_at": "2026-12-03T19:54:08Z", "completed_at": "2026-12-03T19:54:16Z",
          "html_url": "https://github.com/o/r/actions/runs/47190058533/job/144552772522" },
        { "id": 144552772523_u64, "name": "test", "status": "completed", "conclusion": "success",
          "created_at": "2026-12-03T19:54:06Z", "started_at": "2026-12-03T19:54:08Z", "completed_at": "2026-12-03T19:54:17Z",
          "html_url": "https://github.com/o/r/actions/runs/47190058533/job/144552772523" },
    ] });
    let gh = gh_with_pages(dir.path(), &[answer("200 OK", &body.to_string())]);
    let Jobs::Listed { jobs, .. } = gh.jobs(9_u64.into(), None).await.expect("the jobs") else {
        panic!("the jobs are listed");
    };
    let outcomes: Vec<Outcome> = jobs.into_iter().map(|job| job.outcome).collect();
    assert_eq!(outcomes, [Outcome::Failed("failure".to_string()), Outcome::Passed]);
}

// A list of runs that gives a run no status is refused, as a list of jobs is: the run is not left out.
#[tokio::test]
async fn a_list_of_runs_that_holds_a_run_with_no_status_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let body = json!({ "total_count": 1, "workflow_runs": [{ "id": 3, "display_title": "t", "html_url": "u" }] });
    let gh = gh_with_pages(dir.path(), &[answer("200 OK", &body.to_string())]);
    let refused = gh
        .runs("fast.yml", "main", None)
        .await
        .expect_err("a run with no status");
    assert!(refused.why.contains("1 of its 1"), "{}", refused.why);
    assert_eq!(refused.kind, Some(decide::run::Failure::Passing), "{refused:?}");
    assert_eq!(refused.hindrance, None, "{refused:?}");
}

// A layer of runners whose answer holds no `runners` is unread, saying so, and is not a layer with none.
#[tokio::test]
async fn a_layer_of_runners_that_gives_no_list_is_unread_and_not_empty() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_runners(
        dir.path(),
        "User",
        &answer("200 OK", r#"{"total_count":0}"#),
        &answer("404 Not Found", "{}"),
    );
    let runners = gh.runners().await;
    let why = runners.repository.expect_err("the layer is unread");
    assert!(why.contains("no `runners`"), "{why}");
}

/// What GitHub answers with this body and status line.
fn answer(status: &str, body: &str) -> String {
    format!("HTTP/2.0 {status}\r\n\r\n{body}")
}

/// A `gh` in this directory that answers the questions of the runners as GitHub does: what `owner` says of the
/// repository's owner, and these whole answers, status line and body, for the repository's runners and the
/// organisation's. Each question's arguments are written to the file `asked`, one to a line.
fn gh_with_runners(dir: &std::path::Path, owner: &str, repository: &str, organisation: &str) -> Gh {
    let owned = answer("200 OK", &json!({ "owner": { "type": owner } }).to_string());
    for (name, text) in [
        ("owner.out", owned.as_str()),
        ("repo.out", repository),
        ("org.out", organisation),
    ] {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let text = r#"#!/bin/sh
echo "$*" >> '{dir}/asked'
case "$*" in
*orgs/o/actions/runners*) cat '{dir}/org.out' ;;
*repos/o/r/actions/runners*) cat '{dir}/repo.out' ;;
*repos/o/r) cat '{dir}/owner.out' ;;
esac
"#
    .replace("{dir}", &dir.display().to_string());
    let script = dir.join("gh");
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

/// The runners as GitHub lists them: one online and busy, one offline.
fn listed_runners() -> String {
    let runners = json!({ "total_count": 2, "runners": [
        { "id": 1, "name": "a", "status": "online", "busy": true, "labels": [{ "name": "self-hosted" }, { "name": "14900k" }] },
        { "id": 2, "name": "b", "status": "offline", "busy": false, "labels": [{ "name": "14900k" }] },
    ] });
    answer("200 OK", &runners.to_string())
}

fn none_listed() -> String {
    answer("200 OK", r#"{"total_count":0,"runners":[]}"#)
}

// An organisation's runners are listed beside the repository's, each by what it says of itself: its status, busy or
// not, and its labels. The repository here has none and its organisation has two, as this project's do. Whose the
// repository is is asked of GitHub once, however often the runners are listed.
#[tokio::test]
async fn the_runners_of_an_organisation_are_listed_beside_the_repositorys_each_with_its_status_and_labels() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_runners(dir.path(), "Organization", &none_listed(), &listed_runners());
    let runners = gh.runners().await;
    assert_eq!(runners.named, "o/r", "the listing says the repository it is of");
    assert_eq!(runners.repository, Ok(Vec::new()));
    let busy = Runner {
        name: "a".to_string(),
        online: true,
        busy: Some(true),
        labels: vec!["self-hosted".to_string(), "14900k".to_string()],
    };
    let offline = Runner {
        name: "b".to_string(),
        online: false,
        busy: Some(false),
        labels: vec!["14900k".to_string()],
    };
    assert_eq!(runners.organisation, Some(Ok(vec![busy, offline])));
    // Listed again, the runners take one start of `gh` for each layer, and whose the repository is is not asked again:
    // GitHub has said it.
    let again = gh.runners().await;
    assert_eq!(
        again.organisation.map(|layer| layer.map(|list| list.len())),
        Some(Ok(2))
    );
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert_eq!(
        asked.lines().filter(|line| line.ends_with("repos/o/r")).count(),
        1,
        "{asked}"
    );
    assert_eq!(asked.lines().count(), 5, "{asked}");
}

// A repository owned by a person has the one layer, and the organisation's is not asked for: GitHub has none to answer.
#[tokio::test]
async fn a_repository_of_a_person_has_no_organisation_layer_and_none_is_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_runners(dir.path(), "User", &listed_runners(), &answer("404 Not Found", "{}"));
    let runners = gh.runners().await;
    assert_eq!(runners.organisation, None);
    assert_eq!(runners.repository.map(|list| list.len()), Ok(2));
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert!(!asked.contains("orgs/"), "{asked}");
}

// A layer the token may not read is that layer unread, in GitHub's words, and does not hide what the other layer lists.
#[tokio::test]
async fn a_layer_that_is_refused_is_unread_in_githubs_words_and_the_other_is_still_read() {
    let refusal = answer(
        "403 Forbidden",
        r#"{"message":"Resource not accessible by personal access token"}"#,
    );
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_runners(dir.path(), "Organization", &refusal, &listed_runners());
    let runners = gh.runners().await;
    assert_eq!(
        runners.repository,
        Err("HTTP 403: Resource not accessible by personal access token (GET repos/o/r/actions/runners)".to_string())
    );
    assert_eq!(runners.organisation.expect("asked").map(|list| list.len()), Ok(2));
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_runners(dir.path(), "Organization", &none_listed(), &refusal);
    let runners = gh.runners().await;
    assert_eq!(runners.repository, Ok(Vec::new()));
    assert_eq!(
        runners.organisation,
        Some(Err(
            "HTTP 403: Resource not accessible by personal access token (GET orgs/o/actions/runners)".to_string()
        ))
    );
}

/// A `gh` in this directory that answers a run's list of artifacts with one, and fails the download of its zip with
/// this on its standard error, as `gh` does where GitHub refuses or does not answer, and exits with 1.
fn gh_whose_download_fails(dir: &std::path::Path, said: &str) -> Gh {
    let listed = json!({ "total_count": 1, "artifacts": [
        artifact_listed(1, "test-results", "2026-12-16T13:00:00Z", false),
    ] });
    std::fs::write(dir.join("listed"), answer("200 OK", &listed.to_string())).unwrap();
    let text = format!(
        "#!/bin/sh\ncase \"$*\" in\n*artifacts/1/zip*) printf '%s\\n' '{said}' >&2; exit 1 ;;\n\
         *) cat '{}' ;;\nesac\n",
        dir.join("listed").display()
    );
    let script = dir.join("gh");
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

// A run's results are in the artifact of the declared name and in the artifacts its other jobs upload under it, such as
// the lint job's `test-results-lint`: each artifact is given by its name, with each file's path under it, whichever
// escape sequences the bytes of the zip hold.
#[tokio::test]
async fn the_artifacts_of_a_name_and_of_the_jobs_under_it_are_read_each_by_its_path_under_its_own_artifact() {
    let dir = tempfile::tempdir().unwrap();
    let listed = json!({ "total_count": 2, "artifacts": [
        artifact_listed(2, "test-results-lint", "2026-12-16T13:00:00Z", false),
        artifact_listed(1, "test-results", "2026-12-16T13:00:00Z", false),
    ] });
    let zips = [
        (1, zipped(&[("test/rust.xml", "tests \u{1b}[31mred")])),
        (2, zipped(&[("lint/lint.seconds.csv", "seconds")])),
    ];
    let gh = gh_with_artifacts(dir.path(), listed, &zips);
    let artifacts = gh.artifact(9, "test-results").await.unwrap().expect("downloaded");
    let read: Vec<(&str, &Vec<File>, usize)> = (artifacts.iter())
        .map(|artifact| (artifact.name.as_str(), &artifact.files, artifact.taken.copies))
        .collect();
    assert_eq!(
        read,
        [
            (
                "test-results",
                &vec![("test/rust.xml".to_string(), "tests \u{1b}[31mred".as_bytes().to_vec())],
                1
            ),
            (
                "test-results-lint",
                &vec![("lint/lint.seconds.csv".to_string(), b"seconds".to_vec())],
                1
            ),
        ]
    );
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    let zip_asked = "api repos/o/r/actions/artifacts/1/zip --allow-escape-sequences";
    assert!(asked.lines().any(|line| line == zip_asked), "{asked}");
}

#[tokio::test]
async fn a_machine_report_in_another_artifact_cannot_name_a_jobs_timed_steps() {
    let dir = tempfile::tempdir().unwrap();
    let listed = json!({ "total_count": 2, "artifacts": [
        artifact_listed(1, "test-results", "2026-12-16T13:00:00Z", false),
        artifact_listed(2, "test-results-lint", "2026-12-16T13:00:00Z", false),
    ] });
    let zips = [
        (
            1,
            zipped(&[
                ("test/rust.seconds.csv", "command,step,unit,seconds\nrust,cargo,,0.5\n"),
                (
                    "lint/machine.csv",
                    "cpu,architecture,vcpus,image,version\nAMD EPYC,X64,4,ubuntu24,20261129.29.1\n",
                ),
                (
                    "test/machine.csv",
                    "cpu,architecture,vcpus,image,version\nIntel Xeon,X64,4,ubuntu24,20261129.29.2\n",
                ),
            ]),
        ),
        (
            2,
            zipped(&[
                ("lint/lint.seconds.csv", "command,step,unit,seconds\nlint,clippy,,1\n"),
                ("test/page.seconds.csv", "command,step,unit,seconds\npage,build,,1.5\n"),
            ]),
        ),
    ];
    let gh = gh_with_artifacts(dir.path(), listed, &zips);
    let mut artifacts = gh.artifact(9, "test-results").await.unwrap().expect("downloaded");
    let mut read = super::super::results::seconds(&artifacts).unwrap();
    let jobs = ["test", "lint"]
        .into_iter()
        .zip(1..)
        .map(|(name, id)| Check {
            id,
            name: name.to_string(),
            outcome: Outcome::Passed,
            url: None,
            took: None,
            queued: None,
            labels: vec!["ubuntu-24.04".to_string()],
            runner: None,
            created: None,
            failed_step: None,
            unsettled: None,
            steps: Vec::new(),
            cut_after: None,
        })
        .collect::<Vec<_>>();
    let reasons = super::super::fast::assign_step_machines(&mut read.artifacts, &jobs, "github");
    let mut steps: Vec<_> = read
        .artifacts
        .iter()
        .flat_map(|artifact| &artifact.steps)
        .map(|step| (step.job.as_str(), step.millis, step.machine.as_deref()))
        .collect();
    steps.sort_unstable();
    assert_eq!(
        steps,
        [
            ("lint", 1000, None),
            ("test", 500, Some("Intel Xeon (X64, 4 vCPUs), ubuntu24 20261129.29.2")),
            ("test", 1500, None),
        ]
    );
    assert_eq!(reasons.keys().map(String::as_str).collect::<Vec<_>>(), ["lint", "test"]);
    for (job, notes) in reasons {
        assert_eq!(
            notes.into_iter().collect::<Vec<_>>(),
            [format!(
                "no machine.csv was uploaded beside the timings in directory {job:?} of artifact \"test-results-lint\""
            )]
        );
    }
    artifacts.push(Artifact {
        name: "test-results-extra".to_string(),
        files: vec![
            (
                "test/page.seconds.csv".to_string(),
                b"command,step,unit,seconds\npage,build,,2\n".to_vec(),
            ),
            (
                "test/machine.csv".to_string(),
                b"cpu,architecture,vcpus,image,version\nIntel Xeon,X64,4,ubuntu24,20261129.29.1\n".to_vec(),
            ),
        ],
        taken: super::super::api::Taken {
            id: 3,
            created: String::new(),
            copies: 1,
        },
    });
    let mut read = super::super::results::seconds(&artifacts).unwrap();
    let reasons = super::super::fast::assign_step_machines(&mut read.artifacts, &jobs, "github");
    let test_steps: Vec<_> = read
        .artifacts
        .iter()
        .flat_map(|artifact| &artifact.steps)
        .filter(|step| step.job == "test")
        .map(|step| (step.millis, step.machine.as_deref()))
        .collect();
    assert_eq!(test_steps, [(500, None), (1500, None), (2000, None)]);
    assert!(
        reasons["test"].contains("its machine reports name different machines"),
        "{reasons:?}"
    );
}

// What a run uploaded is fetched by `gh api`, which says what GitHub refused in words on its standard error and
// no headers. GitHub's limit and its 5xx pass by themselves (GitHub's guide to its rate limits, and RFC 9110 on 5xx), so
// a fetch they keep from being done is held, as the same refusal to any other request is, and not a failure of the
// fetch: the run's results are then read by asking again. A refusal no wait mends is not held.
#[tokio::test]
async fn a_download_githubs_limit_or_fault_refuses_is_held_as_any_other_request_they_refuse_is() {
    use decide::Obstacle;
    for (said, obstacle) in [
        (
            "HTTP 502: Bad Gateway (https://api.github.com/repos/o/r/actions/runs/9/artifacts)",
            Obstacle::Fault,
        ),
        ("HTTP 503: Service Unavailable", Obstacle::Fault),
        (
            "HTTP 403: API rate limit exceeded for user ID 1. (https://api.github.com/repos/o/r/actions/runs/9/artifacts)",
            Obstacle::Limit,
        ),
        ("HTTP 429: Too Many Requests", Obstacle::Limit),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let gh = gh_whose_download_fails(dir.path(), said);
        let failed = gh.artifact(9, "test-results").await.expect_err("refused");
        assert_eq!(
            failed.hindrance.map(|held| held.obstacle),
            Some(obstacle),
            "{said}: {failed:?}"
        );
    }
    for said in ["HTTP 404: Not Found", "HTTP 401: Bad credentials"] {
        let dir = tempfile::tempdir().unwrap();
        let gh = gh_whose_download_fails(dir.path(), said);
        let failed = gh.artifact(9, "test-results").await.expect_err("refused");
        assert_eq!(failed.hindrance, None, "{said}: a refusal no wait mends is not held");
    }
}

// A fetch of what a run uploaded that the network keeps from being done is the network's failure, held as any other
// request of the engine's the network fails is (`gh`'s own words, as the module of the acts' failures lists them).
#[tokio::test]
async fn a_download_the_network_keeps_from_being_done_is_held() {
    use decide::Obstacle;
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_whose_download_fails(
        dir.path(),
        "error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com",
    );
    let failed = gh.artifact(9, "test-results").await.expect_err("not fetched");
    assert_eq!(
        failed.hindrance.map(|held| held.obstacle),
        Some(Obstacle::Network),
        "{failed:?}"
    );
}

// GitHub's guide to its rate limits: a primary or secondary limit answers 403 or 429; with `retry-after`, wait that many
// seconds; with `x-ratelimit-remaining` 0, wait until `x-ratelimit-reset`; otherwise wait at least a minute. So a 429
// that says nothing of when is not asked again after less than a minute, whatever its words.
#[test]
fn a_429_that_says_nothing_of_when_is_asked_again_after_at_least_a_minute() {
    use decide::Retry;
    for (head, message) in [
        ("HTTP/2.0 429 Too Many Requests", "Slow down"),
        ("HTTP/2.0 429 Too Many Requests\r\nx-ratelimit-remaining: 4999", ""),
        (
            "HTTP/2.0 403 Forbidden\r\nx-ratelimit-remaining: 0",
            "API rate limit exceeded",
        ),
    ] {
        let out = format!("{head}\r\nContent-Type: application/json\r\n\r\n{{\"message\":\"{message}\"}}");
        let held = refused(&included(&out).expect("an answer"), "GET", "rate_limit")
            .hindrance
            .expect("held");
        let waits = match held.retry {
            Some(Retry::In(seconds)) => seconds,
            other => panic!("{head}: a wait of at least a minute, not {other:?}"),
        };
        assert!(waits >= 60, "{head}: {waits} s");
    }
}

// RFC 9110 10.2.3: a server that answers 503 may say with `Retry-After` how long its client should wait before asking
// again; asked again sooner, the request is refused again.
#[test]
fn a_503_that_says_when_to_ask_again_is_not_asked_again_before_then() {
    use decide::Retry;
    let out = "HTTP/2.0 503 Service Unavailable\r\nretry-after: 120\r\n\r\n{\"message\":\"Service Unavailable\"}";
    let held = refused(&included(out).expect("an answer"), "GET", "rate_limit")
        .hindrance
        .expect("held");
    assert_eq!(held.retry, Some(Retry::In(120)));
}

/// A `gh` in this directory that answers every question with this whole answer, status line and body.
fn gh_answering(dir: &std::path::Path, whole: &str) -> Gh {
    std::fs::write(dir.join("answer.out"), whole).unwrap();
    let text = "#!/bin/sh\ncat '{dir}/answer.out'\n".replace("{dir}", &dir.display().to_string());
    let script = dir.join("gh");
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

/// What each place that reads a 200 answer as JSON says of the body `whole` is answered with.
async fn read_as_json(whole: &str) -> Vec<(&'static str, Failed)> {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_answering(dir.path(), whole);
    let mut failed = Vec::new();
    failed.extend(
        gh.json("GET", "repos/o/r/pulls", None, &[200])
            .await
            .err()
            .map(|f| ("json", f)),
    );
    failed.extend(gh.pull(7).await.err().map(|f| ("pull", f)));
    failed.extend(gh.runs("fast.yml", "main", None).await.err().map(|f| ("runs", f)));
    failed.extend(gh.jobs(11_u64.into(), None).await.err().map(|f| ("jobs", f)));
    failed
}

// A 200 whose body ends where a value is still open was cut as it came, as GitHub's answers to the runs of a workflow
// were in the engine's records (`research/transient-github-failures.md`): the connection was lost after the status was
// given, and the same request is answered whole when it is asked again. Each place that reads an answer as JSON holds
// what asked, as the network's, so that the look at the host and the wait of every work follow.
#[tokio::test]
async fn a_200_whose_body_was_cut_is_held_as_the_networks_in_each_place_that_reads_one() {
    use decide::{Obstacle, run::Failure};
    for body in [
        r#"{"total_count":2,"workflow_runs":[{"id":11,"display_title":"fast 0f"#,
        r#"{"id":7,"state":"open","#,
        r#"{"jobs":["#,
        "[",
    ] {
        let failed = read_as_json(&answer("200 OK", body)).await;
        assert_eq!(failed.len(), 4, "{body}: {failed:?}");
        for (place, failed) in failed {
            assert!(
                failed.why.contains("is not JSON: EOF while parsing"),
                "{place}: {failed:?}"
            );
            assert_eq!(failed.kind, Some(Failure::Held), "{place}: {body}");
            assert_eq!(
                failed.hindrance.map(|held| held.obstacle),
                Some(Obstacle::Network),
                "{place}: {body}"
            );
        }
    }
}

// An empty body, a body of white space, a body that is not JSON for another reason and a body of another shape are no
// answer GitHub is known to cut: each is said as it is, with no kind, so that a fault of GitHub's or of this code is
// not waited out as if it passed.
#[tokio::test]
async fn a_200_whose_body_is_empty_or_wrong_is_not_held_in_any_place_that_reads_one() {
    for body in ["", "  \n", r#"{"a" 1}"#, "<html>bad gateway</html>"] {
        let failed = read_as_json(&answer("200 OK", body)).await;
        assert_eq!(failed.len(), 4, "{body:?}: {failed:?}");
        for (place, failed) in failed {
            assert!(failed.why.contains("is not JSON"), "{place}: {failed:?}");
            assert_eq!((failed.kind, failed.hindrance), (None, None), "{place}: {body:?}");
        }
    }
}

// RFC 8259 defines a JSON text as one value, so every proper prefix of an object is a text that ends where the value is
// still open: wherever the connection was lost, in a string, an escape, a number, a literal or between members, the
// body is a cut one and is held as the network's. Cut at every byte (a character cut in two reads as the replacement
// character, as a body read from a pipe does), so that no point of the body is left to a reading that calls it a
// syntax error.
#[test]
fn a_body_cut_at_any_point_is_held_as_the_networks() {
    use decide::{Obstacle, run::Failure};
    let whole =
        r#"{"total_count":2,"ok":true,"none":null,"n":-1.5e+3,"s":"a\"b\\cé é","workflow_runs":[{"id":11},{"id":12}]}"#;
    assert!(serde_json::from_str::<Value>(whole).is_ok());
    for at in 1..whole.len() {
        let body = String::from_utf8_lossy(&whole.as_bytes()[..at]).into_owned();
        let failed = read_json(&body, |e| format!("not JSON: {e}")).expect_err(&body);
        assert_eq!(failed.kind, Some(Failure::Held), "{body}: {failed:?}");
        assert_eq!(failed.hindrance.map(|h| h.obstacle), Some(Obstacle::Network), "{body}");
    }
    assert_eq!(read_json(whole, |e| e.to_string()).unwrap()["total_count"], 2);
}

// A body that holds a whole value and then more, one that is a syntax fault where it stands, and a whole value of a
// shape no place reads are no cut body: each is said as it is, in every place that reads one, with no kind.
#[tokio::test]
async fn a_200_whose_body_is_whole_json_or_a_fault_beyond_a_cut_is_not_held() {
    for body in [r#"{"a":1}{"#, "[1,]", r#"{"a":1}x"#, r#"{"a":01}"#, "nul1"] {
        let failed = read_as_json(&answer("200 OK", body)).await;
        assert_eq!(failed.len(), 4, "{body:?}: {failed:?}");
        for (place, failed) in failed {
            assert_eq!((failed.kind, failed.hindrance), (None, None), "{place}: {body:?}");
        }
    }
    for body in ["[]", "{}", r#"{"id":"seven"}"#, "null", "7"] {
        for (place, failed) in read_as_json(&answer("200 OK", body)).await {
            assert_eq!(
                (failed.kind, failed.hindrance),
                (None, None),
                "{place}: {body:?}: {failed:?}"
            );
        }
    }
}

// A list that is a whole number of pages long is read by exactly that many pages: GitHub's `total_count` is the
// reference, and a page asked for after the last is a request for nothing (it is also a page GitHub answers empty,
// which `listed` refuses), so a 200-job run must be read whole without a third look.
#[tokio::test]
async fn a_run_of_jobs_that_fill_whole_pages_is_read_whole_without_a_page_after_the_last() {
    let dir = tempfile::tempdir().unwrap();
    let page = |from: u64, to: u64| {
        let jobs: Vec<Value> = (from..=to).map(passed_job).collect();
        answer("200 OK", &json!({ "total_count": 200, "jobs": jobs }).to_string())
    };
    let gh = gh_with_pages(
        dir.path(),
        &[
            page(1, 100),
            page(101, 200),
            answer("200 OK", r#"{"total_count":200,"jobs":[]}"#),
        ],
    );
    let Jobs::Listed { jobs, .. } = gh.jobs(9_u64.into(), None).await.expect("the jobs") else {
        panic!("the jobs are listed");
    };
    assert_eq!(jobs.len(), 200);
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert!(!asked.lines().any(|look| look.contains("page=3")), "{asked}");
}

// A page that holds more than the page size asked for is not GitHub's answer to that request, so the list is refused,
// not read with the extra entries.
#[tokio::test]
async fn a_page_longer_than_the_page_size_asked_for_refuses_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let jobs = |from: u64, to: u64, total: u64| {
        let list: Vec<Value> = (from..=to).map(passed_job).collect();
        answer("200 OK", &json!({ "total_count": total, "jobs": list }).to_string())
    };
    let refused = gh_with_pages(dir.path(), &[jobs(1, 100, 300), jobs(101, 201, 300)])
        .jobs(9_u64.into(), None)
        .await
        .expect_err("a page of 101 where a page holds 100");
    assert!(
        refused.why.contains("GET repos/o/r/actions/runs/9/jobs"),
        "{}",
        refused.why
    );
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert!(asked.contains("page=2"), "{asked}");
    assert_eq!(
        refused.kind, None,
        "a page longer than the page is refused for every list: {refused:?}"
    );
}

// Every page of a list is checked as the first is: a job on a later page that gives no name refuses the whole list,
// where a check that only read the first page would let it pass as a list of fewer jobs.
#[tokio::test]
async fn a_job_with_no_name_on_a_later_page_refuses_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let first: Vec<Value> = (1..=100).map(passed_job).collect();
    let second = json!([{ "id": 101, "status": "queued" }]);
    let gh = gh_with_pages(
        dir.path(),
        &[
            answer("200 OK", &json!({ "total_count": 101, "jobs": first }).to_string()),
            answer("200 OK", &json!({ "total_count": 101, "jobs": second }).to_string()),
        ],
    );
    let refused = gh
        .jobs(9_u64.into(), None)
        .await
        .expect_err("a job with no name on page 2");
    assert!(
        refused.why.contains("1 of its 101") || refused.why.contains("name"),
        "{}",
        refused.why
    );
    assert_eq!(refused.kind, Some(decide::run::Failure::Passing), "{refused:?}");
    assert_eq!(refused.hindrance, None, "{refused:?}");
}

// The latest runs of a workflow are one page of them, whatever the total GitHub says, which is the number of all that
// ever ran, more than it will give: no page after the first is asked for, and the page is said not to be every run.
// Where the total is no more than the page holds, it is every run.
#[tokio::test]
async fn the_latest_runs_of_a_workflow_are_one_page_and_say_whether_they_are_all_there_are() {
    let dir = tempfile::tempdir().unwrap();
    let page = |from: u64, to: u64, total: u64| {
        let runs: Vec<Value> = (from..=to).rev().map(listed_run).collect();
        answer(
            "200 OK",
            &json!({ "total_count": total, "workflow_runs": runs }).to_string(),
        )
    };
    let empty = answer("200 OK", r#"{"total_count":2500,"workflow_runs":[]}"#);
    let gh = gh_with_pages(dir.path(), &[page(1, 100, 2500), empty]);
    let Listed::Runs { runs, all, .. } = gh.runs("fast.yml", "main", None).await.expect("the runs") else {
        panic!("the runs are listed");
    };
    assert_eq!(
        runs.iter().map(|r| r.id).collect::<Vec<_>>(),
        (1..=100).rev().collect::<Vec<_>>()
    );
    assert!(!all, "a page of 100 of 2,500 is not every run");
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    assert_eq!(asked.lines().count(), 1, "{asked}");
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_pages(dir.path(), &[page(1, 100, 100)]);
    let Listed::Runs { all, .. } = gh.runs("fast.yml", "main", None).await.expect("the runs") else {
        panic!("the runs are listed");
    };
    assert!(all, "a page of 100 of 100 is every run");
}

/// A run of `fast.yml` as GitHub lists it, completed, made `id` seconds after 2026-11-26T12:00:00Z.
fn listed_run(id: u64) -> Value {
    json!({ "id": id, "display_title": format!("fast {id}"), "status": "completed", "conclusion": "success",
        "html_url": format!("https://github.com/o/r/actions/runs/{id}"),
        "created_at": engine_log::utc((THEN + id) * 1000) })
}

/// 2026-11-26T12:00:00Z, in seconds since 1970.
const THEN: u64 = 1_795_694_400;

/// A `gh` in this directory that answers each look with the whole answer kept for the page the look names by its last
/// words, `page=<n>`, and with a page with no run for any page it has none of, as GitHub's page past its thousandth run
/// is; each look's arguments are written to the file `asked`, one to a line.
fn gh_paging(dir: &std::path::Path, pages: &[String]) -> Gh {
    let mut arms = String::new();
    for (i, page) in pages.iter().enumerate() {
        std::fs::write(dir.join(format!("{}.out", i + 1)), page).unwrap();
        arms.push_str(&format!(
            "*'page={}') cat '{}/{}.out' ;;\n",
            i + 1,
            dir.display(),
            i + 1
        ));
    }
    let empty = answer("200 OK", r#"{"total_count":0,"workflow_runs":[]}"#);
    std::fs::write(dir.join("empty.out"), empty).unwrap();
    let text = format!(
        "#!/bin/sh\necho \"$*\" >> '{0}/asked'\ncase \"$*\" in\n{arms}*) cat '{0}/empty.out' ;;\nesac\n",
        dir.display()
    );
    let script = dir.join("gh");
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

/// The page of runs `from..=to`, newest first, of a list GitHub says holds `total`.
fn page_of(from: u64, to: u64, total: u64) -> String {
    let runs: Vec<Value> = (from..=to).rev().map(listed_run).collect();
    answer(
        "200 OK",
        &json!({ "total_count": total, "workflow_runs": runs }).to_string(),
    )
}

/// What each look of the `gh` of [`gh_paging`] asked, by the path it names.
fn paths_asked(dir: &std::path::Path) -> Vec<String> {
    let asked = std::fs::read_to_string(dir.join("asked")).unwrap_or_default();
    (asked.lines())
        .map(|line| line.split_whitespace().last().unwrap_or_default().to_string())
        .collect()
}

// The runs made since a time are read page after page, and the page that holds fewer than a hundred ends them: 250 runs
// are three pages, and no fourth is asked for. The time is in the condition, taken to the second, with its `>` encoded.
#[tokio::test]
async fn the_runs_made_since_a_time_are_read_to_the_page_that_is_not_full() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_paging(
        dir.path(),
        &[page_of(151, 250, 250), page_of(51, 150, 250), page_of(1, 50, 250)],
    );
    let window = gh
        .runs_since("fast.yml", "main", (THEN + 10) * 1000 + 999)
        .await
        .expect("the window");
    assert!(window.complete);
    assert_eq!(
        window.runs.iter().map(|r| r.id).collect::<Vec<_>>(),
        (1..=250).rev().collect::<Vec<_>>()
    );
    let paths = paths_asked(dir.path());
    let base = "repos/o/r/actions/workflows/fast.yml/runs?branch=main&event=workflow_dispatch\
                &created=%3E%3D2026-11-26T12:00:10Z&per_page=100";
    assert_eq!(
        paths,
        [
            format!("{base}&page=1"),
            format!("{base}&page=2"),
            format!("{base}&page=3")
        ]
    );
}

// GitHub gives no more than the first thousand runs of such a list and an empty page after: ten full pages are read
// where the window holds more, the window is said not to be complete, and no eleventh page is asked for.
#[tokio::test]
async fn ten_full_pages_of_the_runs_made_since_a_time_are_not_the_whole_window() {
    let dir = tempfile::tempdir().unwrap();
    let pages: Vec<String> = (0..10)
        .map(|n| page_of(2000 - 100 * (n + 1) + 1, 2000 - 100 * n, 2000))
        .collect();
    let gh = gh_paging(dir.path(), &pages);
    let window = gh
        .runs_since("fast.yml", "main", THEN * 1000)
        .await
        .expect("the window");
    assert!(!window.complete);
    assert_eq!(window.runs.len(), 1000);
    assert_eq!(paths_asked(dir.path()).len(), 10);
}

#[tokio::test]
async fn a_short_dated_list_cannot_confirm_a_run_when_github_reports_more() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_paging(dir.path(), &[page_of(1, 1, 2)]);
    let window = gh
        .runs_since("fast.yml", "main", THEN * 1000)
        .await
        .expect("the window");
    assert_eq!(window.runs.len(), 1);
    assert!(!window.complete);
    assert_eq!(paths_asked(dir.path()).len(), 1);
}

// Runs made while the pages are read move the later ones back: the second page begins with runs the first ended with.
// Each run is read once, and the oldest of the window is read, which a count of the pages by the total the first page
// gave would stop short of: it reads 300 entries of the 305 there are, and not the five oldest.
// The increased total also tells the reader that the five newer runs were not read.
#[tokio::test]
async fn runs_made_while_the_window_is_read_do_not_hide_the_oldest_of_it() {
    let dir = tempfile::tempdir().unwrap();
    // The first page was read when the window held 300 runs; five came before the second page was read.
    let gh = gh_paging(
        dir.path(),
        &[
            page_of(201, 300, 300),
            page_of(106, 205, 305),
            page_of(6, 105, 305),
            page_of(1, 5, 305),
        ],
    );
    let window = gh
        .runs_since("fast.yml", "main", THEN * 1000)
        .await
        .expect("the window");
    assert!(!window.complete);
    let mut ids: Vec<u64> = window.runs.iter().map(|r| r.id).collect();
    ids.sort_unstable();
    assert_eq!(ids, (1..=300).collect::<Vec<_>>(), "each run once, the oldest included");
}

// A time is written the way GitHub reads it, and read back by the reader of GitHub's stamps: the two are inverse.
#[test]
fn a_time_is_stamped_as_github_reads_it() {
    for seconds in [
        0,
        86_399,
        951_782_400,
        1_709_251_199,
        1_709_251_200,
        THEN,
        4_102_444_799,
    ] {
        let said = engine_log::utc(seconds * 1000);
        assert_eq!(epoch(&said), Some(seconds as i64), "{said}");
    }
    assert_eq!(engine_log::utc(THEN * 1000), "2026-11-26T12:00:00Z");
}

// A time is stamped as the instant it is in UTC, which a calendar fixes whatever the code's own reader says: the leap
// day of 2000 (a year divisible by 400), that of 2024 and 2020, the day after the last of February 2100 (a year divisible
// by 100 and not 400 has none), a year's last second and the first of the next. Reference: the Gregorian calendar and
// POSIX time, the pairs written down from Python's `datetime.fromtimestamp(seconds, timezone.utc)`.
#[test]
fn a_time_is_stamped_as_the_calendar_dates_it() {
    for (seconds, stamped) in [
        (0, "1970-01-01T00:00:00Z"),
        (86_399, "1970-01-01T23:59:59Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (951_827_999, "2000-02-29T12:39:59Z"),
        (951_868_800, "2000-03-01T00:00:00Z"),
        (1_000_000_000, "2001-09-09T01:46:40Z"),
        (1_234_567_890, "2009-02-13T23:31:30Z"),
        (1_583_020_799, "2020-02-29T23:59:59Z"),
        (1_583_020_800, "2020-03-01T00:00:00Z"),
        (1_709_251_199, "2024-02-29T23:59:59Z"),
        (1_798_761_599, "2026-12-31T23:59:59Z"),
        (1_798_761_600, "2027-01-01T00:00:00Z"),
        (2_147_483_648, "2038-01-19T03:14:08Z"),
        (4_107_542_399, "2100-02-28T23:59:59Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
    ] {
        assert_eq!(engine_log::utc(seconds * 1000), stamped, "{seconds}");
    }
}

// A window that holds no run is one page, and one that holds exactly a page is that page and the empty one after it:
// GitHub's page past the last run is empty, and a page that is full does not say it is the last. Both are complete.
#[tokio::test]
async fn a_window_of_no_run_or_of_exactly_one_page_is_complete() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_paging(dir.path(), &[]);
    let window = gh
        .runs_since("fast.yml", "main", THEN * 1000)
        .await
        .expect("the window");
    assert!((window.complete, window.runs.len()) == (true, 0), "{window:?}");
    assert_eq!(paths_asked(dir.path()).len(), 1);
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_paging(dir.path(), &[page_of(1, 100, 100)]);
    let window = gh
        .runs_since("fast.yml", "main", THEN * 1000)
        .await
        .expect("the window");
    assert!((window.complete, window.runs.len()) == (true, 100), "{window:?}");
    assert_eq!(
        paths_asked(dir.path()).len(),
        2,
        "the page after the full one tells it is the last"
    );
}

// GitHub gives a page of at most `per_page` runs, and a hundred is the most that can be asked: a page that holds more is
// not GitHub's answer and is refused, not read as if it were.
#[tokio::test]
async fn a_page_of_the_window_with_more_runs_than_a_page_holds_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_paging(dir.path(), &[page_of(1, 101, 101)]);
    let refused = gh
        .runs_since("fast.yml", "main", THEN * 1000)
        .await
        .expect_err("a page of 101 runs");
    assert!(refused.why.contains("101"), "{}", refused.why);
}

// The latest runs say whether they are every run there is by GitHub's `total_count`: an answer with none cannot say, and
// is refused, not read as the whole list.
#[tokio::test]
async fn a_list_of_the_latest_runs_with_no_total_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_body(dir.path(), &json!({ "workflow_runs": [run_11()] }));
    let refused = gh.runs("fast.yml", "main", None).await.expect_err("no total");
    assert!(refused.why.contains("total_count"), "{}", refused.why);
}

// One run is read by its number with the tag of the answer that gave it, as the runs of a workflow are: GitHub's 304 is
// the run unchanged. One GitHub has not is refused, and one with no time it was made is not read.
#[tokio::test]
async fn a_run_is_read_by_its_number_and_a_304_to_its_tag_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_body(dir.path(), &run_11());
    let One::Run { run, tag } = gh.one_run(11_u64.into(), None).await.expect("the run") else {
        panic!("the run is read");
    };
    assert_eq!(
        (run.id, run.created, tag.as_deref()),
        (11, 1_795_661_998_000, Some("W/\"7\""))
    );
    assert_eq!(
        gh.one_run(11_u64.into(), tag.as_deref()).await.expect("an answer"),
        One::Unchanged
    );
    let asked = looks_asked(dir.path());
    assert!(
        asked
            .iter()
            .all(|look| look.iter().any(|a| a == "repos/o/r/actions/runs/11")),
        "{asked:?}"
    );
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_answering(dir.path(), &answer("404 Not Found", r#"{"message":"Not Found"}"#));
    let refused = gh.one_run(12_u64.into(), None).await.expect_err("no such run");
    assert!(refused.why.contains("HTTP 404"), "{refused}");
    assert!(refused.why.contains("GET "), "{refused}");
    assert!(refused.why.contains("repos/o/r/actions/runs/12"), "{refused}");
    let dir = tempfile::tempdir().unwrap();
    let mut no_time = run_11();
    no_time.as_object_mut().unwrap().remove("created_at");
    let gh = gh_with_body(dir.path(), &no_time);
    let refused = gh
        .one_run(11_u64.into(), None)
        .await
        .expect_err("a run with no time it was made");
    assert!(refused.why.contains("time to read the run by"), "{}", refused.why);
    assert_eq!(refused.kind, Some(decide::run::Failure::Passing), "{refused:?}");
    assert_eq!(refused.hindrance, None, "{refused:?}");
}

#[tokio::test]
async fn invalid_json_in_the_latest_runs_names_the_response_without_becoming_a_network_hold() {
    let dir = tempfile::tempdir().unwrap();
    for body in ["private-response", r#"{"workflow_runs":"#] {
        let gh = gh_answering(dir.path(), &answer("200 OK", body));
        let failed = gh
            .latest_runs("nightly.yml", "private-query", None)
            .await
            .expect_err("GitHub did not return a list");
        assert!(
            failed
                .why
                .contains("HTTP 200 (GET repos/o/r/actions/workflows/nightly.yml/runs)"),
            "{failed}"
        );
        assert!(failed.why.contains("not JSON"), "{failed}");
        for private in ["private-response", "private-query"] {
            assert!(!failed.why.contains(private), "{failed}");
        }
        assert_eq!(failed.kind, None, "{failed:?}");
        assert_eq!(failed.hindrance, None, "{failed:?}");
    }
}

#[tokio::test]
async fn an_incomplete_commit_pull_query_names_its_http_response() {
    let dir = tempfile::tempdir().unwrap();
    let commit = "a".repeat(40);
    for (body, reason, kind) in [
        (r#"{"data":{},"message":"private-response"}"#, "data.repository", None),
        (
            r#"{"errors":[{"message":"private-response"}]}"#,
            "cause unknown",
            Some(decide::run::Failure::Other),
        ),
    ] {
        let gh = gh_answering(dir.path(), &answer("200 OK", body));
        let failed = gh
            .commit_pulls("main", std::slice::from_ref(&commit))
            .await
            .expect_err("GitHub did not return the commit's pull requests");
        assert!(failed.why.contains("HTTP 200 (POST graphql)"), "{failed}");
        assert_eq!(failed.why.matches("HTTP 200").count(), 1, "{failed}");
        assert!(failed.why.contains(reason), "{failed}");
        assert!(!failed.why.contains("private-response"), "{failed}");
        assert_eq!(failed.kind, kind, "{failed:?}");
        assert_eq!(failed.hindrance, None, "{failed:?}");
    }
}

#[tokio::test]
async fn a_github_error_names_the_request_without_echoing_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let message = "the-token https://redirect.invalid/file?signature=private-signature";
    let path = "repos/o/r/actions/runs/12?token=private-query#private-fragment";
    for (status, body) in [
        ("404 Not Found", json!({ "message": message }).to_string()),
        ("200 OK", format!("not JSON: {message}")),
    ] {
        let failed = gh_answering(dir.path(), &answer(status, &body))
            .json("GET", path, None, &[200])
            .await
            .unwrap_err();
        assert!(failed.why.contains("GET repos/o/r/actions/runs/12"), "{failed}");
        if status.starts_with("404") {
            assert!(failed.why.contains("cause unknown"), "{failed}");
        }
        for secret in ["the-token", "private-signature", "private-query", "private-fragment"] {
            assert!(!failed.why.contains(secret), "{failed}");
        }
    }
}

#[tokio::test]
async fn a_failed_artifact_download_reports_its_api_route_and_keeps_redirect_details_private() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_whose_download_fails(
        dir.path(),
        "gh: the-token https://redirect.invalid/file?sig=private-signature (HTTP 404)",
    );
    let failed = gh.artifact(9, "test-results").await.unwrap_err();
    assert!(failed.why.contains("HTTP 404"), "{failed}");
    assert!(failed.why.contains("GET repos/o/r/actions/artifacts/1/zip"), "{failed}");
    for private in ["the-token", "redirect.invalid", "private-signature"] {
        assert!(!failed.why.contains(private), "{failed}");
    }
    assert_eq!(failed.retry_known_read(true).kind, Some(decide::run::Failure::Passing));
}

#[tokio::test]
async fn an_artifact_download_with_a_status_only_cli_error_can_be_retried() {
    let dir = tempfile::tempdir().unwrap();
    // gh api prints the status alone for an error without a message, such as an empty response from the artifact host.
    let gh = gh_whose_download_fails(dir.path(), "gh: HTTP 404");
    let failed = gh.artifact(9, "test-results").await.unwrap_err();
    assert_eq!(
        failed.clone().retry_known_read(true).kind,
        Some(decide::run::Failure::Passing),
        "the artifact listing established the download target: {failed}"
    );
    assert!(failed.why.contains("HTTP 404"), "{failed}");
    assert!(failed.why.contains("GET repos/o/r/actions/artifacts/1/zip"), "{failed}");
}

#[tokio::test]
async fn an_unrecognised_cli_error_names_the_request_without_stderr() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("gh");
    std::fs::write(
        &script,
        "#!/bin/sh\nprintf '%s\\n' \"$GH_TOKEN https://redirect.invalid/file?signature=private-signature\" >&2\nexit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".into()),
        dir.path(),
    );
    let failure = gh
        .json("GET", "repos/o/r/actions/runs/12?token=private-query", None, &[200])
        .await
        .unwrap_err();
    assert!(failure.why.contains("GET repos/o/r/actions/runs/12"), "{failure}");
    assert!(failure.why.contains("cause unknown"), "{failure}");
    for private in ["the-token", "redirect.invalid", "private-signature", "private-query"] {
        assert!(!failure.why.contains(private), "{failure}");
    }
}

// The question of which pull requests commits are part of is one GraphQL request, with an aliased lookup of each commit
// and the commits as variables, never in the text of the query; more commits than a request holds, and a repository that
// is not `owner/name`, are refused, saying so.
#[test]
fn the_request_that_asks_which_pull_requests_commits_are_part_of_names_them_as_variables() {
    let commits = vec!["a".repeat(40), "b".repeat(40)];
    let (method, path, body) = pulling("o/r", &commits).expect("a request");
    assert_eq!((method, path.as_str()), ("POST", "graphql"));
    assert_eq!(
        body["variables"],
        json!({ "owner": "o", "name": "r", "c0": "a".repeat(40), "c1": "b".repeat(40) })
    );
    let query = body["query"].as_str().unwrap();
    for part in [
        "query($owner: String!, $name: String!, $c0: GitObjectID!, $c1: GitObjectID!)",
        "c0: object(oid: $c0)",
        "c1: object(oid: $c1)",
        "associatedPullRequests(first: 10)",
        "pageInfo { hasNextPage }",
        "nodes { number merged baseRefName }",
    ] {
        assert!(query.contains(part), "{part} is in {query}");
    }
    assert!(
        !query.contains(&commits[0]),
        "a commit's name is a variable, not text of the query"
    );
    let many: Vec<String> = (0..=COMMITS).map(|n| format!("{n:040x}")).collect();
    assert!(pulling("o/r", &many).expect_err("too many").why.contains("at once"));
    assert!(
        pulling("orphan", &commits)
            .expect_err("no owner")
            .why
            .contains("owner/name")
    );
}

/// An answer of GitHub's GraphQL for the commits `commits`, each with these nodes, as GitHub gives it.
fn pulls_answer(nodes: &[Value]) -> Value {
    let mut repository = serde_json::Map::new();
    for (i, one) in nodes.iter().enumerate() {
        repository.insert(format!("c{i}"), one.clone());
    }
    json!({ "data": { "repository": repository } })
}

fn commit_of(nodes: Value, more: bool) -> Value {
    json!({ "associatedPullRequests": { "pageInfo": { "hasNextPage": more }, "nodes": nodes } })
}

// The answer is read as the numbers of the pull requests that are merged and into the branch asked for, the smallest
// first, none for a commit with none: a pull request not merged, one into another branch, and one twice listed, are
// each handled; an answer that lacks what it should hold, a commit GitHub has not and a list cut short are each a
// failure that says which, never a commit with no pull request. (The shape is GitHub's documented one: the real
// answers for the same commits by the REST API are in `research/commit-pulls-read.md`.)
#[test]
fn the_answer_is_read_as_the_merged_pull_requests_into_the_branch_and_what_it_lacks_is_a_failure() {
    let commits: Vec<String> = ["a", "b", "c"].iter().map(|c| c.repeat(40)).collect();
    let answer = pulls_answer(&[
        commit_of(
            json!([
                { "number": 9, "merged": true, "baseRefName": "main" },
                { "number": 4, "merged": true, "baseRefName": "main" },
                { "number": 9, "merged": true, "baseRefName": "main" },
                { "number": 5, "merged": false, "baseRefName": "main" },
                { "number": 6, "merged": true, "baseRefName": "release" },
            ]),
            false,
        ),
        commit_of(json!([]), false),
        commit_of(json!([{ "number": 12, "merged": true, "baseRefName": "main" }]), false),
    ]);
    let read = read_pulls(&answer, "main", &commits).expect("read");
    assert_eq!(read[&commits[0]], [4, 9]);
    assert_eq!(read[&commits[1]], Vec::<u64>::new());
    assert_eq!(read[&commits[2]], [12]);

    let failure = |answer: Value| read_pulls(&answer, "main", &commits[..1]).expect_err("a failure").why;
    let refused = json!({ "errors": [{ "message": "Could not resolve to a Repository" }] });
    assert!(failure(refused).contains("Could not resolve to a Repository"));
    assert!(failure(json!({ "data": {} })).contains("data.repository"));
    assert!(
        failure(pulls_answer(&[Value::Null])).contains(&commits[0]),
        "a commit GitHub has not"
    );
    assert!(
        failure(pulls_answer(&[json!({})])).contains("no commit"),
        "an object that is no commit"
    );
    assert!(failure(pulls_answer(&[commit_of(json!([]), true)])).contains("only some"));
    let cut = json!({ "associatedPullRequests": { "nodes": [] } });
    assert!(
        failure(pulls_answer(&[cut])).contains("only some"),
        "no word of whether it is the whole"
    );
    let lacking = commit_of(json!([{ "number": 3, "baseRefName": "main" }]), false);
    assert!(failure(pulls_answer(&[lacking])).contains("`merged`"));
}

// Every conclusion GitHub gives a job that it still lists as `in_progress` or `queued`, with the time it completed at, ends
// the job by that conclusion as it does for a job listed as completed: the outcome is the same for each status, so that
// no status keeps a job that has concluded from being read as it concluded. Reference: GitHub's REST description of a
// job (`conclusion`: the outcome of the job; `completed_at`: when it finished), and the reading of the same conclusions
// for a job listed as `completed` in this module.
#[test]
fn a_job_with_a_completion_time_is_read_by_its_conclusion_alike_for_every_status_it_is_listed_in() {
    let read = |status: &str, conclusion: &str| {
        job(&json!({
            "id": 3, "name": "test", "status": status, "conclusion": conclusion,
            "created_at": "2026-12-03T19:54:06Z", "started_at": "2026-12-03T19:54:08Z",
            "completed_at": "2026-12-03T19:54:16Z", "html_url": "https://github.com/o/r/runs/1/job/3",
        }))
        .expect("a job")
        .outcome
    };
    for conclusion in [
        "success",
        "neutral",
        "failure",
        "timed_out",
        "cancelled",
        "skipped",
        "action_required",
        "stale",
        "startup_failure",
    ] {
        let by_completed = read("completed", conclusion);
        for status in ["in_progress", "queued", "waiting", "pending", "requested"] {
            assert_eq!(
                read(status, conclusion),
                by_completed,
                "a job listed as {status} with the conclusion {conclusion}"
            );
        }
    }
}

// A time of completion with no conclusion does not end a job listed as in progress, and neither does a conclusion that is
// not a word (a number, a boolean, an object): only a conclusion GitHub gives as a word, with the time, is one. The job
// listed as completed with no conclusion is still said so. Reference: GitHub's description of a job's `conclusion` as one
// of its words or null.
#[test]
fn a_completion_time_with_no_conclusion_word_does_not_end_a_job_listed_as_in_progress() {
    let read = |status: &str, conclusion: serde_json::Value| {
        job(&json!({
            "id": 3, "name": "test", "status": status, "conclusion": conclusion,
            "created_at": "2026-12-03T19:54:06Z", "started_at": "2026-12-03T19:54:08Z",
            "completed_at": "2026-12-03T19:54:16Z", "html_url": "https://github.com/o/r/runs/1/job/3",
        }))
        .expect("a job")
        .outcome
    };
    assert_eq!(read("in_progress", json!(null)), Outcome::Pending);
    assert_eq!(read("in_progress", json!(1)), Outcome::Pending);
    assert_eq!(read("in_progress", json!(true)), Outcome::Pending);
    assert_eq!(read("in_progress", json!({ "name": "failure" })), Outcome::Pending);
    assert_eq!(read("queued", json!(null)), Outcome::Queued);
    assert_eq!(
        read("completed", json!(null)),
        Outcome::Broken("no conclusion".to_string())
    );
}

// What is said of a job that ended by its conclusion while listed as in progress is what is said of one listed as completed:
// its time is from its start to its completion, and its wait for a runner from its creation to its start. Reference: the
// same fields of the observed job (run 47190058533): created 19:54:06, started 19:54:08, completed 19:54:16.
#[test]
fn a_job_ended_by_its_conclusion_says_its_time_and_its_wait_for_a_runner_as_a_completed_one_does() {
    let read = |status: &str| {
        job(&json!({
            "id": 3, "name": "lint", "status": status, "conclusion": "failure",
            "created_at": "2026-12-03T19:54:06Z", "started_at": "2026-12-03T19:54:08Z",
            "completed_at": "2026-12-03T19:54:16Z", "html_url": "https://github.com/o/r/runs/1/job/3",
        }))
        .expect("a job")
    };
    let seen = read("in_progress");
    assert_eq!((seen.took, seen.queued), (Some(8), Some(2)));
    assert_eq!(seen, read("completed"));
}

fn told_by_the_command(stderr: String) -> Failed {
    use std::os::unix::process::ExitStatusExt;
    command_failure(
        "GET",
        "GitHub GET repos/o/r",
        std::process::ExitStatus::from_raw(1 << 8),
        &stderr,
    )
}

// A `gh` command other than `api` says a failure to get any response in the Go library's shape, with the address in
// quotes, as an artifact's download does: it only keeps what asked from being done for now, and is held as the
// network's. A failure that gives a status says the host answered: a fault of GitHub's own stays one, and a refusal
// no wait mends is none.
#[test]
fn a_gh_command_that_got_no_response_is_held_as_the_networks_and_one_that_got_a_status_is_not_taken_for_it() {
    use decide::{Obstacle, run::Failure};
    let gone = told_by_the_command(
        "Get \"https://api.github.com/repos/o/r/actions/runs/7/artifacts\": unexpected EOF".to_string(),
    );
    assert_eq!(gone.kind, Some(Failure::Held), "{gone:?}");
    assert_eq!(
        gone.hindrance.map(|held| held.obstacle),
        Some(Obstacle::Network),
        "{gone:?}"
    );
    let fault =
        told_by_the_command("HTTP 502: Bad Gateway (https://api.github.com/repos/o/r/actions/runs/7)".to_string());
    assert_eq!(
        fault.hindrance.map(|held| held.obstacle),
        Some(Obstacle::Fault),
        "{fault:?}"
    );
    let refused =
        told_by_the_command("HTTP 404: Not Found (https://api.github.com/repos/o/r/actions/runs/7)".to_string());
    assert_eq!(
        (refused.kind, refused.hindrance),
        (Some(Failure::Other), None),
        "{refused:?}"
    );
}

// A `gh` request that got no response is said by Go's net/http as `<Verb> "<address>": <cause>`, the verb being the
// request's method in the form `urlErrorOp` gives (the first letter upper case, the rest lower), whatever method it
// was: each is the connection's, and held. A cause only the Go library says (a client's own timeout) is told by the
// shape as well. (Reference: Go's net/http, `Client.do` and `urlErrorOp`; the client timeout's words are
// `context deadline exceeded (Client.Timeout exceeded while awaiting headers)`.)
#[test]
fn a_gh_request_of_any_method_that_got_no_response_is_held_whatever_its_cause() {
    use decide::{Obstacle, run::Failure};
    let causes = [
        "unexpected EOF",
        "context deadline exceeded (Client.Timeout exceeded while awaiting headers)",
        "net/http: HTTP/1.x transport connection broken: malformed HTTP response",
        "read tcp 10.0.0.2:51234->140.82.112.5:443: read: connection reset by peer",
    ];
    let mut missed = Vec::new();
    for verb in ["Get", "Post", "Put", "Patch", "Delete", "Head", "Options"] {
        for cause in causes {
            let why = format!("{verb} \"https://api.github.com/repos/o/r/pulls\": {cause}");
            let told = told_by_the_command(why.clone());
            if told.kind != Some(Failure::Held) || told.hindrance.map(|held| held.obstacle) != Some(Obstacle::Network) {
                missed.push(why);
            }
        }
    }
    assert!(missed.is_empty(), "not held as the network's: {missed:#?}");
}

// Git says `unable to access '<path>': <cause>` for a file it cannot open as well (`warn_on_fopen_errors`, and the
// dies of a repository's own files), with no host in it: a permission or a loop of links on the machine's own files
// is no failure to connect, and no wait mends it, so the work is told of it. Neither the warning beside another
// failure nor a bare one is held as the network's. (Reference: git's source, `wrapper.c` `warn_on_fopen_errors`:
// `warning(_("unable to access '%s': %s"), path, strerror(errno))`.)
#[test]
fn a_git_file_that_cannot_be_opened_is_not_a_failure_to_connect() {
    let said = [
        "warning: unable to access '/home/o/.config/git/attributes': Permission denied\nfatal: couldn't find remote ref \
         main",
        "fatal: unable to access '/srv/work/.git/config': Permission denied",
        "error: unable to access '/srv/work/.gitignore': Too many levels of symbolic links\nfatal: not a git repository",
    ];
    let held: Vec<&str> = said
        .iter()
        .copied()
        .filter(|why| told_by_the_command(why.to_string()).kind.is_some())
        .collect();
    assert!(held.is_empty(), "held as the network's: {held:#?}");
}

// Before git 2.2x, `remote-curl.c` said a failed RPC as `RPC failed; result=<curl code>, HTTP code = <status>`, and a
// refusal of the host (a 4xx) is its answer, not a failure to connect: no wait mends it. The same words with a
// connection that broke off (`result=56, HTTP code = 200`) stay the connection's. (Reference: the messages of
// `remote-curl.c` as git's users report them, `error: RPC failed; result=22, HTTP code = 422` for a refusal and
// `error: RPC failed; result=56, HTTP code = 200` for a cut transfer.)
#[test]
fn an_older_gits_refusal_of_an_rpc_is_not_a_failure_to_connect_and_its_cut_transfer_is() {
    use decide::{Obstacle, run::Failure};
    let refused = [
        "error: RPC failed; result=22, HTTP code = 403\nfatal: the remote end hung up unexpectedly",
        "error: RPC failed; result=22, HTTP code = 422",
    ];
    let taken: Vec<&str> = refused
        .iter()
        .copied()
        .filter(|why| told_by_the_command(why.to_string()).kind.is_some())
        .collect();
    assert!(taken.is_empty(), "held as the network's: {taken:#?}");
    let cut = told_by_the_command("error: RPC failed; result=56, HTTP code = 200\nfatal: early EOF".to_string());
    assert_eq!(cut.kind, Some(Failure::Held), "{cut:?}");
    assert_eq!(
        cut.hindrance.map(|held| held.obstacle),
        Some(Obstacle::Network),
        "{cut:?}"
    );
}

// `curl` ends with 23 where it cannot write what it received and with 26 where it cannot read what it was to send:
// both are a fault of the machine's own, which no wait mends, as `curl`'s manual gives them (`man curl`, EXIT CODES:
// 23 "Failure writing output to destination", 26 "Read error"), and neither is a failure to connect.
#[test]
fn a_curl_that_could_not_write_or_read_on_the_machine_is_not_a_failure_to_connect() {
    let said = [
        "curl POST https://api.github.com/x gave no answer (exit status: 23): curl: (23) Failure writing output to \
         destination",
        "curl POST https://api.github.com/x gave no answer (exit status: 26): curl: (26) Failed to open/read local data \
         from file/application",
    ];
    let taken: Vec<&str> = said
        .iter()
        .copied()
        .filter(|why| told_by_the_command(why.to_string()).kind.is_some())
        .collect();
    assert!(taken.is_empty(), "held as the network's: {taken:#?}");
}

/// A check run as GitHub's REST API gives it: its name, the App that made it by id, and the text it holds.
fn check_run_of(name: &str, app: u64, text: Value) -> Value {
    json!({
        "id": 5, "name": name, "html_url": "https://github.com/o/r/runs/5", "app": { "id": app },
        "output": { "title": "t", "summary": "s", "text": text },
    })
}

// The check runs of a commit are asked for by name and by the App that made them, every one whatever became of it, and
// are read with the App's id and the text each holds, a null text read as none. Reference: GitHub's REST documentation of
// the check runs of a commit (`research/lot-check-runs.md`, 2026-12-14). A script stands in for `gh`; milliseconds.
#[tokio::test]
async fn the_check_runs_of_a_commit_are_asked_for_by_name_and_app_and_read_with_their_app_and_text() {
    let dir = tempfile::tempdir().unwrap();
    let body = json!({
        "total_count": 2,
        "check_runs": [check_run_of("wf-agents check", 7, json!("{\"version\":1}")), check_run_of("wf-agents check", 8, Value::Null)],
    });
    let gh = gh_with_body(dir.path(), &body);
    let listed = gh
        .check_runs("c0ffee", "wf-agents check", 7)
        .await
        .expect("the check runs");
    let said = |app: u64, text: &str| CheckRun {
        name: "wf-agents check".to_string(),
        app: Some(app),
        url: "https://github.com/o/r/runs/5".to_string(),
        text: text.to_string(),
    };
    assert_eq!(listed, [said(7, "{\"version\":1}"), said(8, "")]);
    let asked = looks_asked(dir.path());
    assert_eq!(asked.len(), 1, "{asked:?}");
    let path = "repos/o/r/commits/c0ffee/check-runs?check_name=wf-agents%20check&app_id=7&filter=all&per_page=100";
    assert!(asked[0].iter().any(|a| a == path), "{:?}", asked[0]);
}

// A check-run list short of its total is refused at once, and is not read again: GitHub lists the check runs of a
// commit only for its 1000 most recent check suites, so a list short of its total is not one a wait mends. A script
// stands in for `gh`; milliseconds.
#[tokio::test]
async fn a_check_run_list_short_of_its_total_is_refused_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let first = json!({
        "total_count": 2,
        "check_runs": [check_run_of("wf-agents check", 7, json!("{\"version\":1}"))],
    });
    let empty = answer("200 OK", r#"{"total_count":2,"check_runs":[]}"#);
    let refused = gh_with_pages(dir.path(), &[answer("200 OK", &first.to_string()), empty])
        .check_runs("c0ffee", "wf-agents check", 7)
        .await
        .expect_err("a short list");
    assert!(refused.why.contains("where 1 of 2 are read"), "{}", refused.why);
    assert_eq!(refused.kind, None, "{refused:?}");
}

// An artifact list short of its total, whose page after the last is empty, is refused at once: only the job list fails in
// passing. Fails where the artifact list is given the passing kind.
#[tokio::test]
async fn an_artifact_list_short_of_its_total_is_refused_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let first = json!({
        "total_count": 2,
        "artifacts": [artifact_listed(1, "test-results", "2026-12-16T13:00:00Z", false)],
    });
    let empty = answer("200 OK", r#"{"total_count":2,"artifacts":[]}"#);
    let refused = gh_with_pages(dir.path(), &[answer("200 OK", &first.to_string()), empty])
        .artifact(9, "test-results")
        .await
        .expect_err("a short list");
    assert!(refused.why.contains("where 1 of 2 are read"), "{}", refused.why);
    assert_eq!(refused.kind, None, "{refused:?}");
}

// The check run the host records is a completed one that succeeded, on the commit, with its title, summary and text, sent
// by POST to the repository's check runs; GitHub's 201 gives it back, with the App that made it. Reference: GitHub's REST
// documentation of creating a check run (2026-12-14). Under a millisecond for the request; a script for the answer.
#[tokio::test]
async fn a_check_run_is_recorded_as_a_completed_success_on_the_commit_and_read_back() {
    let made = NewCheckRun {
        name: "wf-agents check".to_string(),
        commit: "c0ffee".to_string(),
        title: "The runs".to_string(),
        summary: "- ci.yml".to_string(),
        text: "{\"version\":1}".to_string(),
    };
    assert_eq!(
        recording("o/r", &made),
        (
            "POST",
            "repos/o/r/check-runs".to_string(),
            json!({
                "name": "wf-agents check", "head_sha": "c0ffee", "status": "completed", "conclusion": "success",
                "output": { "title": "The runs", "summary": "- ci.yml", "text": "{\"version\":1}" },
            })
        )
    );
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_answer(
        dir.path(),
        "201 Created",
        &check_run_of("wf-agents check", 7, json!("{\"version\":1}")),
    );
    let created = gh.create_check_run(&made).await.expect("created");
    assert_eq!(created.app, Some(7));
    assert_eq!(created.text, "{\"version\":1}");
}

// A refusal of the check run for want of the permission is GitHub's 403, which says its words, of the kind no wait mends:
// the one thing the check words with the permission the App needs. Another refusal, as a 422, is not one. Reference:
// the words GitHub gave a call the App had no permission for, `Resource not accessible by integration`.
#[tokio::test]
async fn a_403_to_a_check_run_is_the_refusal_for_want_of_the_permission_and_a_422_is_not() {
    let made = NewCheckRun {
        name: "wf-agents check".to_string(),
        commit: "c0ffee".to_string(),
        title: String::new(),
        summary: String::new(),
        text: String::new(),
    };
    for (status, message, forbidden) in [
        ("403 Forbidden", "Resource not accessible by integration", true),
        ("422 Unprocessable Entity", "Validation Failed", false),
        ("403 Forbidden", "You have exceeded a secondary rate limit", false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let gh = gh_with_answer(dir.path(), status, &json!({ "message": message }));
        let failed = gh.create_check_run(&made).await.expect_err("refused");
        let code = status.split_whitespace().next().unwrap();
        assert_eq!(
            failed.why,
            format!("HTTP {code}: {message} (POST repos/o/r/check-runs)")
        );
        assert_eq!(
            super::super::record::forbidden(&failed),
            forbidden,
            "{status}: {failed:?}"
        );
    }
}

#[tokio::test]
async fn a_check_run_with_missing_fields_identifies_the_safe_request_and_status() {
    let dir = tempfile::tempdir().unwrap();
    let made = NewCheckRun {
        name: "private-check-query".into(),
        commit: "c0ffee".into(),
        title: String::new(),
        summary: String::new(),
        text: String::new(),
    };
    let created = gh_answering(dir.path(), &answer("201 Created", "{}"))
        .create_check_run(&made)
        .await
        .unwrap_err();
    assert!(
        created.why.contains("HTTP 201 (POST repos/o/r/check-runs)"),
        "{created}"
    );
    assert!(created.why.contains("has no name"), "{created}");
    assert_eq!(created.kind, None);

    let listed = gh_answering(dir.path(), &answer("200 OK", r#"{"total_count":1,"check_runs":[{}]}"#))
        .check_runs(&made.commit, &made.name, 7)
        .await
        .unwrap_err();
    assert!(
        listed
            .why
            .contains("HTTP 200 (GET repos/o/r/commits/c0ffee/check-runs)"),
        "{listed}"
    );
    assert!(listed.why.contains("has no name"), "{listed}");
    assert!(!listed.why.contains(&made.name), "{listed}");
    assert_eq!(listed.kind, None);
}

#[tokio::test]
async fn a_workflows_attempt_is_named_in_the_run_and_job_requests() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_body(dir.path(), &run_11());
    let at = RunAt {
        id: 11,
        attempt: Some(1),
    };
    assert!(matches!(gh.one_run(at, None).await.unwrap(), One::Run { .. }));
    assert!(
        looks_asked(dir.path())
            .iter()
            .flatten()
            .any(|arg| arg == "repos/o/r/actions/runs/11/attempts/1")
    );

    let dir = tempfile::tempdir().unwrap();
    let gh = gh_with_body(dir.path(), &json!({ "total_count": 0, "jobs": [] }));
    assert!(matches!(gh.jobs(at, None).await.unwrap(), Jobs::Listed { .. }));
    assert!(
        looks_asked(dir.path())
            .iter()
            .flatten()
            .any(|arg| arg == "repos/o/r/actions/runs/11/attempts/1/jobs?per_page=100")
    );
}

#[tokio::test]
async fn a_workflow_cancellation_distinguishes_acceptance_conflict_and_a_definite_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let gh = gh_answering(dir.path(), &answer("202 Accepted", ""));
    assert!(matches!(gh.cancel(11).await.unwrap(), CancelReply::Accepted));
    let gh = gh_answering(
        dir.path(),
        &answer("409 Conflict", r#"{"message":"Cannot cancel a completed run"}"#),
    );
    assert!(matches!(gh.cancel(11).await.unwrap(), CancelReply::Conflict));
    let gh = gh_answering(
        dir.path(),
        &answer(
            "403 Forbidden",
            r#"{"message":"Resource not accessible by integration"}"#,
        ),
    );
    assert!(matches!(
        gh.cancel(11).await,
        Ok(CancelReply::Refused(failed)) if failed.why == "HTTP 403: Resource not accessible by integration (POST repos/o/r/actions/runs/11/cancel)"
    ));
    let gh = gh_answering(
        dir.path(),
        &answer(
            "403 Forbidden",
            r#"{"message":"You have exceeded a secondary rate limit"}"#,
        ),
    );
    assert!(
        gh.cancel(11)
            .await
            .and_then(CancelReply::require)
            .is_err_and(|failed| failed.hindrance.is_some_and(|held| held.obstacle == Obstacle::Limit))
    );
    let gh = gh_answering(dir.path(), &answer("429 Too Many Requests\r\nRetry-After: 30", "{}"));
    assert!(matches!(
        gh.cancel(11).await,
        Ok(CancelReply::Limited {
            retry: Retry::In(30),
            ..
        })
    ));
    let gh = gh_answering(dir.path(), &answer("408 Request Timeout", ""));
    assert!(
        gh.cancel(11)
            .await
            .and_then(CancelReply::require)
            .is_err_and(|failed| failed.hindrance.is_none() && failed.why.starts_with("HTTP 408"))
    );
}

#[test]
fn a_workflow_step_keeps_the_utc_seconds_of_its_reported_time() {
    let mut given = json!({
        "name": "Run example/report@v1",
        "status": "completed",
        "conclusion": "success",
        "started_at": "2026-11-21T01:00:00.100-08:00",
        "completed_at": "2026-11-21T10:00:01.200+01:00",
    });
    let start = epoch("2026-11-21T09:00:00Z").unwrap();
    assert_eq!(step(&given).unwrap().reported_time, Some(start..=start + 1));

    given["completed_at"] = json!("2026-11-21T09:00:01+24:00");
    assert!(step(&given).unwrap().reported_time.is_none());
    given["completed_at"] = json!("2026-11-21T08:59:59Z");
    assert!(step(&given).unwrap().reported_time.is_none());
    given["completed_at"] = Value::Null;
    assert!(step(&given).unwrap().reported_time.is_none());
}

/// A zip of these files, each by its path, as GitHub gives an artifact.
fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, text) in files {
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(*path, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A `gh` in this directory that answers a run's list of artifacts and the zip of each of them by its id, writing
/// each call's arguments to the file `asked`.
fn gh_with_artifacts(dir: &std::path::Path, listed: Value, zips: &[(u64, Vec<u8>)]) -> Gh {
    std::fs::write(dir.join("listed"), answer("200 OK", &listed.to_string())).unwrap();
    for (id, bytes) in zips {
        std::fs::write(dir.join(format!("{id}.zip")), bytes).unwrap();
    }
    let text = r#"#!/bin/sh
echo "$*" >> '{dir}/asked'
case "$*" in
*actions/runs/9/artifacts*) cat '{dir}/listed' ;;
*actions/artifacts/*/zip*) id=$(echo "$*" | sed 's|.*actions/artifacts/\([0-9]*\)/zip.*|\1|'); cat '{dir}/'"$id".zip ;;
esac
"#
    .replace("{dir}", &dir.display().to_string());
    let script = dir.join("gh");
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

fn artifact_listed(id: u64, name: &str, created: &str, expired: bool) -> Value {
    json!({ "id": id, "name": name, "created_at": created, "expired": expired })
}

/// The files read of the artifacts of `test-results` of run 9, sorted.
async fn read_of(gh: &Gh) -> Vec<(String, Vec<u8>)> {
    let artifacts = gh.artifact(9, "test-results").await.unwrap().expect("downloaded");
    let mut files = Artifact::into_files(artifacts);
    files.sort();
    files
}

// A run again of a job in its run leaves two artifacts of a name, and ids do not follow the time each was made
// (GitHub lists the higher id first, research/rerun-in-the-same-run-read.md): the one made later is read. An expired
// copy made later still is not there to read, and an artifact of another job's name is read beside it, one of an
// unrelated name is not.
#[tokio::test]
async fn of_two_artifacts_of_one_name_the_one_made_later_is_read_whatever_its_id() {
    let dir = tempfile::tempdir().unwrap();
    let listed = json!({ "total_count": 5, "artifacts": [
        artifact_listed(40, "other", "2026-12-16T13:30:00Z", false),
        artifact_listed(30, "test-results", "2026-12-16T13:29:00Z", true),
        artifact_listed(20, "test-results", "2026-12-16T13:27:45Z", false),
        artifact_listed(10, "test-results", "2026-12-16T13:28:19Z", false),
        artifact_listed(5, "test-results-lint", "2026-12-16T13:20:00Z", false),
    ] });
    let zips = [
        (20, zipped(&[("test/rust.xml", "earlier")])),
        (10, zipped(&[("test/rust.xml", "later")])),
        (5, zipped(&[("lint/lint.seconds.csv", "seconds")])),
    ];
    let gh = gh_with_artifacts(dir.path(), listed, &zips);
    assert_eq!(
        read_of(&gh).await,
        [
            ("lint/lint.seconds.csv".to_string(), b"seconds".to_vec()),
            ("test/rust.xml".to_string(), b"later".to_vec()),
        ]
    );
}

// A list or a download of a run's artifacts that passes its limit is the network's failure, which the engine waits
// out, not one it pauses the work for. The runtime's clock is stopped, so the limit passes at once.
#[tokio::test(start_paused = true)]
async fn a_run_artifact_that_passes_its_limit_is_held_as_the_networks() {
    use decide::run::Failure;
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("gh");
    std::fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir.path(),
    )
    .within(std::time::Duration::from_millis(200));
    let failed = gh.artifact(9, "test-results").await.expect_err("given up");
    let (kind, _) = crate::acts::failing::kind(&failed, async || Some(true)).await;
    assert_eq!(kind, Failure::Held, "{failed:?}");
}

// The download of a listed artifact that passes its limit is the network's failure too; its failure is told apart on a
// path of its own. The limit is long, so that the list is answered within it however busy the machine is, and the
// runtime's clock is stopped once the download is under way, so that the limit then passes at once.
#[tokio::test]
async fn a_download_of_an_artifact_that_passes_its_limit_is_held_as_the_networks() {
    use decide::run::Failure;
    let dir = tempfile::tempdir().unwrap();
    let listed = json!({ "total_count": 1, "artifacts": [
        artifact_listed(10, "test-results", "2026-12-16T13:28:19Z", false),
    ] });
    std::fs::write(dir.path().join("listed"), answer("200 OK", &listed.to_string())).unwrap();
    let script = dir.path().join("gh");
    let text = r#"#!/bin/sh
case "$*" in
*actions/runs/9/artifacts*) cat '{dir}/listed' ;;
*) printf '%s\n' "$GH_TOKEN https://redirect.invalid/file?signature=private-signature" >&2
   : > '{dir}/downloading'; exec sleep 30 ;;
esac
"#
    .replace("{dir}", &dir.path().display().to_string());
    std::fs::write(&script, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir.path(),
    )
    .within(std::time::Duration::from_secs(20));
    let call = gh.artifact(9, "test-results");
    tokio::pin!(call);
    while !dir.path().join("downloading").exists() {
        tokio::select! {
            done = &mut call => panic!("ended before its download began: {:?}", done.map(|_| ())),
            () = tokio::time::sleep(std::time::Duration::from_millis(1)) => {}
        }
    }
    tokio::time::pause();
    let failed = call.await.expect_err("given up");
    assert!(
        failed
            .why
            .contains("GET repos/o/r/actions/artifacts/10/zip did not end within"),
        "{failed}"
    );
    for private in ["the-token", "redirect.invalid", "private-signature"] {
        assert!(!failed.why.contains(private), "{failed}");
    }
    let (kind, _) = crate::acts::failing::kind(&failed, async || Some(true)).await;
    assert_eq!(kind, Failure::Held, "{failed:?}");
}
