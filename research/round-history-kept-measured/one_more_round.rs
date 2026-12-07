//! How long the history of one more round takes, read whole as the driver read it after each step before the tally,
//! and through the tally (research/round-history-kept-measured.md). The test is put at the end of `mod tests` of
//! `crates/driver/src/history.rs`, whose helpers it uses (`Grown`, `measures`, `spent_of`, `back_of`, `line_of_cell`,
//! `as_named`), and run alone in the fast CI by its name:
//!
//! `history::tests::the_time_of_the_history_of_one_more_round_by_each_reading_as_the_rounds_grow`
//!
//! It fails on purpose, with the table of its times, which the CI gives back as what the test said. It is in no commit
//! of the code that is kept.

// Not kept: reads how long the history of one more round takes, whole and through the tally, as the rounds grow, and
// fails on purpose with the table, so that one run of the fast CI shows it.
#[test]
fn the_time_of_the_history_of_one_more_round_by_each_reading_as_the_rounds_grow() {
    use std::time::Instant;
    let now = |cell: &CellId| Some(cell.clone());
    let grown_to = |rounds: u64| {
        let mut grown = Grown::default();
        for run in 1..=rounds {
            grown.start(run, if run % 2 == 0 { "plan" } else { "build" });
            grown.round(run, "opus", Some(measures(3, 500, 2_000)));
            grown.back(run, Some(spent_of(1_000, Some(2_500))), Some(back_of(true)));
            if run % 10 == 0 {
                grown.ping("engineer", 0, spent_of(10, Some(2_600)));
            }
        }
        grown
    };
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    let mut table = String::from("| rounds | whole, ms (repeats) | kept, ms (repeats) | whole / kept |\n");
    table.push_str("|---|---|---|---|\n");
    for rounds in [50u64, 100, 200, 400] {
        let mut grown = grown_to(rounds);
        let mut tally = Tally::default();
        tally.catch_up((Some("1"), 0), &grown.work, &line_of_cell, &now, &as_named);
        grown.start(rounds + 1, "build");
        grown.round(rounds + 1, "opus", Some(measures(3, 500, 2_000)));
        grown.back(rounds + 1, Some(spent_of(1_000, Some(2_500))), Some(back_of(true)));
        let repeats = if rounds >= 200 { 3 } else { 7 };
        let whole: Vec<f64> = (0..repeats)
            .map(|_| {
                let began = Instant::now();
                let samples = samples_read(&grown.work, &line_of_cell, &now, &as_named);
                let acts = act_rounds_read(&grown.work, &now);
                let all = totals(&grown.work);
                let unpriced = has_unpriced(&grown.work);
                std::hint::black_box((samples, acts, all, unpriced));
                began.elapsed().as_secs_f64() * 1_000.0
            })
            .collect();
        let kept: Vec<f64> = (0..7)
            .map(|_| {
                let mut again = tally.clone();
                let began = Instant::now();
                again.catch_up((Some("1"), 0), &grown.work, &line_of_cell, &now, &as_named);
                let took = began.elapsed().as_secs_f64() * 1_000.0;
                assert_eq!(again.samples().len() as u64, rounds + 1);
                took
            })
            .collect();
        let (whole, kept) = (median(whole), median(kept));
        table.push_str(&format!(
            "| {rounds} | {whole:.3} ({repeats}) | {kept:.4} (7) | {:.0} |\n",
            whole / kept
        ));
    }
    panic!("the times, not kept:\n{table}");
}
