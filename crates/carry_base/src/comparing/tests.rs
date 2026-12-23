use super::*;

/// A measurement of the sides `base` (the reference), `twin` and `candidate`, with these metrics and resolutions.
fn declared(metrics: &[(&str, Option<f64>)]) -> Declared {
    Declared {
        reference: "base".to_string(),
        twin: "twin".to_string(),
        others: vec!["candidate".to_string()],
        slice_rounds: None,
        metrics: (metrics.iter())
            .map(|(name, resolution)| Metric {
                name: name.to_string(),
                resolution: *resolution,
            })
            .collect(),
    }
}

/// The rows of one piece from round `first`, each round given as the twin's and the candidate's ratio over a base of
/// 10, the same for each of `metrics` metrics; every run took a second.
fn runs(piece: &str, first: u32, rounds: &[(f64, f64)], metrics: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    for (at, (twin, candidate)) in rounds.iter().enumerate() {
        for (side, ratio) in [("base", 1.0), ("twin", *twin), ("candidate", *candidate)] {
            rows.push(Row {
                side: side.to_string(),
                round: first + at as u32,
                piece: piece.to_string(),
                took: 1.0,
                values: vec![10.0 * ratio; metrics],
            });
        }
    }
    rows
}

/// A slice of these rows whose run took as long as its rows together, so that it has no part beside its rounds.
fn slice(rows: Vec<Row>) -> Slice {
    let seconds = rows.iter().map(|row| row.took).sum();
    Slice { rows, seconds }
}

/// The comparison of the candidate, or the twin's line, of the piece and metric.
fn of<'a>(judged: &'a Judged, piece: &str, metric: &str, side: &str) -> &'a Comparison {
    (judged.comparisons.iter())
        .find(|c| c.piece == piece && c.metric == metric && c.side == side)
        .unwrap_or_else(|| panic!("no comparison of {piece} {metric} {side}: {judged:#?}"))
}

/// A twin that holds 1 at the first look: its least ratio under 1 and its greatest over.
const STEADY: [f64; 6] = [0.999, 1.001, 1.0, 0.998, 1.002, 1.0];

/// Six rounds of a twin that holds 1 and of a candidate with these ratios.
fn against_steady(candidate: [f64; 6]) -> Vec<(f64, f64)> {
    STEADY.into_iter().zip(candidate).collect()
}

/// Hours ample for any slice: nothing ends for time.
const AMPLE: f64 = 1e12;

// The rank of the interval is the published tables': for `n` of 1 to 25 the count of Triola's Table A-7 (Elementary
// Statistics, 9th edition, the sign test at 0.05 in two tails) plus one, and none where it prints `*`; for 30, 40 and 50
// the cumulative binomial of Hanley's notes on the sign test (McGill, 2001). The reference is the tables, not the
// research's script. Microseconds.
#[test]
fn the_rank_of_the_interval_is_the_published_tables() {
    let triola = [
        None,
        None,
        None,
        None,
        None,
        Some(0),
        Some(0),
        Some(0),
        Some(1),
        Some(1),
        Some(1),
        Some(2),
        Some(2),
        Some(2),
        Some(3),
        Some(3),
        Some(4),
        Some(4),
        Some(4),
        Some(5),
        Some(5),
        Some(5),
        Some(6),
        Some(6),
        Some(7),
    ];
    for (at, count) in triola.into_iter().enumerate() {
        let n = at as u32 + 1;
        assert_eq!(rank(n), count.map(|c| c + 1), "n = {n}");
    }
    for (n, count) in [(30, 9), (40, 13), (50, 17)] {
        assert_eq!(rank(n), Some(count + 1), "n = {n}");
    }
    // Past 120 values the rank is worked out in floating point: for 400 it is 180, the binomial's two tails below it
    // being 4.0 in a hundred and below 181 5.1, far from where rounding could move it.
    assert_eq!(rank(400), Some(180));
}

// The interval of fewer than 6 values is none, and of 6 or more the order statistics of the rank: the least and the
// greatest of 6, the second and the eleventh of 12. Microseconds.
#[test]
fn an_interval_is_none_under_six_values_and_the_order_statistics_of_the_rank_from_six() {
    assert_eq!(interval(&[1.0, 2.0, 3.0, 4.0, 5.0]), None);
    assert_eq!(interval(&[]), None);
    assert_eq!(interval(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]), Some((1.0, 6.0)));
    let twelve: Vec<f64> = (1..=12).map(f64::from).collect();
    assert_eq!(interval(&twelve), Some((3.0, 10.0)));
}

// The normal quantile is a published table's to its four decimals at the points the estimate uses most, and at the far
// tail, where the algorithm's third branch reaches. The reference is a printed table of the standard normal; the
// algorithm is AS 241. Microseconds.
#[test]
fn the_normal_quantile_is_a_published_tables() {
    for (p, z) in [
        (0.75, 0.6745),
        (0.9, 1.2816),
        (0.95, 1.6449),
        (0.975, 1.96),
        (0.995, 2.5758),
        (0.025, -1.96),
        (1e-10, -6.3613),
    ] {
        assert!((quantile(p) - z).abs() < 0.001, "{p}: {} against {z}", quantile(p));
    }
    assert_eq!(quantile(0.5), 0.0);
}

// At a look a comparison whose interval lies wholly above 1 ends higher, wholly below ends lower, within the resolution
// of 1 ends within, and any other goes on, its twin holding 1 each time. Microseconds.
#[test]
fn a_comparison_ends_higher_lower_or_within_by_its_interval_and_goes_on_otherwise() {
    let judged = |candidate: [f64; 6]| {
        let rows = runs("build", 1, &against_steady(candidate), 1);
        judge(&declared(&[("total", Some(0.02))]), &[slice(rows)], AMPLE)
    };
    let higher = judged([1.05, 1.06, 1.04, 1.05, 1.07, 1.05]);
    assert_eq!(of(&higher, "build", "total", "candidate").state, State::Higher);
    assert_eq!(higher.next, None, "every piece ended");
    let lower = judged([0.95, 0.96, 0.94, 0.95, 0.97, 0.95]);
    assert_eq!(of(&lower, "build", "total", "candidate").state, State::Lower);
    let within = judged([0.995, 1.005, 1.0, 0.998, 1.003, 1.001]);
    let comparison = of(&within, "build", "total", "candidate");
    assert_eq!(comparison.state, State::Within);
    assert_eq!(comparison.rounds, 6);
    let ratio = |of: f64| 10.0 * of / 10.0;
    assert_eq!(comparison.interval, Some((ratio(0.995), ratio(1.005))));
    assert_eq!(comparison.medians, (10.0, (10.0 * 1.0 + 10.0 * 1.001) / 2.0));
    let going = judged([0.97, 1.03, 1.0, 0.99, 1.01, 1.0]);
    let comparison = of(&going, "build", "total", "candidate");
    assert_eq!(comparison.state, State::Going);
    assert!(comparison.estimate.is_some(), "{comparison:?}");
    assert_eq!(of(&going, "build", "total", "twin").state, State::Twin(Some(true)));
}

// A twin whose interval holds no 1 and reaches beyond the resolution gives its comparisons no verdict at that look,
// ends them biased where it does so at the next look too, and lets them be judged as any other where it holds 1 again.
// Microseconds.
#[test]
fn a_twin_beyond_the_resolution_stops_a_verdict_and_ends_the_comparison_biased_only_at_two_looks_running() {
    let total = declared(&[("total", Some(0.02))]);
    let candidate = [0.995, 1.005, 1.0, 0.998, 1.003, 1.001];
    let biased_twin = |rounds: [f64; 6]| -> Vec<(f64, f64)> { rounds.into_iter().zip(candidate).collect() };
    // Held no 1 at the first look: no verdict, though the candidate is within.
    let first = slice(runs("build", 1, &biased_twin([1.03; 6]), 1));
    let judged = judge(&total, std::slice::from_ref(&first), AMPLE);
    assert_eq!(of(&judged, "build", "total", "candidate").state, State::Going);
    assert_eq!(of(&judged, "build", "total", "twin").state, State::Twin(Some(false)));
    let next = judged.next.expect("a next slice");
    assert_eq!((next.first, next.rounds), (7, 6));
    // Holds no 1 at the second look either: biased.
    let again = slice(runs("build", 7, &biased_twin([1.03; 6]), 1));
    let judged = judge(&total, &[first.clone(), again], AMPLE);
    let comparison = of(&judged, "build", "total", "candidate");
    assert_eq!(comparison.state, State::Biased);
    assert_eq!(comparison.rounds, 12);
    assert_eq!(judged.next, None);
    // Holds 1 again at the second look: its six rounds under 1 and six over put 1 in its interval of twelve, and the
    // candidate is judged within.
    let back = slice(runs("build", 7, &biased_twin([0.97; 6]), 1));
    let judged = judge(&total, &[first, back], AMPLE);
    assert_eq!(of(&judged, "build", "total", "candidate").state, State::Within);
    assert_eq!(of(&judged, "build", "total", "twin").state, State::Twin(Some(true)));
}

// A verdict keeps the rounds, the medians and the interval of the look that gave it while its piece runs more rounds
// for a comparison of another metric that goes on: rounds that would judge it otherwise do not judge it again. And the
// next slice runs the rounds after the last look, as many again, for exactly the pieces with a comparison going on.
// Microseconds.
#[test]
fn a_verdict_keeps_its_look_and_the_next_slice_runs_as_many_rounds_again_for_the_pieces_going_on() {
    let both = declared(&[("total", Some(0.02)), ("compiling", Some(0.02))]);
    let row = |piece: &str, round: u32, side: &str, total: f64, compiling: f64| Row {
        side: side.to_string(),
        round,
        piece: piece.to_string(),
        took: 1.0,
        values: vec![total, compiling],
    };
    // The piece `build`: its total within the resolution in the first six rounds and far over it after; its compiling
    // spread wide throughout. The piece `link`: within on both from the first look.
    let mut first = Vec::new();
    let mut second = Vec::new();
    let wide = [0.9, 1.1, 0.95, 1.05, 0.92, 1.08];
    for round in 1..=12u32 {
        let at = ((round - 1) % 6) as usize;
        let (total, rows) = match round {
            ..=6 => (10.0 * [0.995, 1.005, 1.0, 0.998, 1.003, 1.001][at], &mut first),
            _ => (15.0, &mut second),
        };
        rows.push(row("build", round, "base", 10.0, 10.0));
        rows.push(row("build", round, "twin", 10.0 * STEADY[at], 10.0 * STEADY[at]));
        rows.push(row("build", round, "candidate", total, 10.0 * wide[at]));
        rows.push(row("link", round, "base", 10.0, 10.0));
        rows.push(row("link", round, "twin", 10.0, 10.0));
        rows.push(row("link", round, "candidate", 10.0, 10.0));
    }
    let first = slice(first);
    let judged = judge(&both, std::slice::from_ref(&first), AMPLE);
    assert_eq!(
        judged.next,
        Some(Next {
            first: 7,
            rounds: 6,
            pieces: vec!["build".to_string()],
            seconds: 6.0 * 3.0,
        })
    );
    let kept = of(&judged, "build", "total", "candidate").clone();
    assert_eq!(kept.state, State::Within);
    // The second slice holds `link`'s rows as well, which the slice did not ask for: they are not read.
    let judged = judge(&both, &[first, slice(second)], AMPLE);
    assert_eq!(of(&judged, "build", "total", "candidate"), &kept);
    assert_eq!(of(&judged, "build", "compiling", "candidate").rounds, 12);
    assert_eq!(of(&judged, "link", "total", "candidate").rounds, 6);
    assert_eq!(judged.rounds, 12);
    let next = judged.next.expect("compiling goes on");
    assert_eq!(
        (next.first, next.rounds, next.pieces),
        (13, 12, vec!["build".to_string()])
    );
    // Two pieces of two deciding metrics each, one other side: four deciding comparisons, each ending as changed at the
    // first look by chance alone one time in 32.
    assert_eq!(judged.deciding, 4);
    assert_eq!(judged.chance, 4.0 * 2.0 / 64.0);
}

// A piece whose deciding comparisons have all ended is measured no more, whatever its reported metrics read; a reported
// metric's interval is of every round its piece ran, a round whose reference is not above zero gives it no ratio, and
// one left with fewer than six ratios has its medians and no interval. Microseconds.
#[test]
fn a_reported_metric_keeps_no_piece_measured_and_its_interval_is_of_every_round_with_a_ratio() {
    let metrics = declared(&[("total", Some(0.02)), ("cargo", None)]);
    let row = |piece: &str, round: u32, side: &str, total: f64, cargo: f64| Row {
        side: side.to_string(),
        round,
        piece: piece.to_string(),
        took: 1.0,
        values: vec![total, cargo],
    };
    let mut first = Vec::new();
    let mut second = Vec::new();
    let wide = [0.9, 1.1, 0.95, 1.05, 0.92, 1.08];
    for round in 1..=12u32 {
        let at = ((round - 1) % 6) as usize;
        let rows = if round <= 6 { &mut first } else { &mut second };
        // `quiet`: its total within at once, its cargo spread wide and the base's cargo 0 in two rounds.
        if round <= 6 {
            let base_cargo = if at < 2 { 0.0 } else { 4.0 };
            rows.push(row("quiet", round, "base", 10.0, base_cargo));
            rows.push(row("quiet", round, "twin", 10.0, 4.0));
            rows.push(row("quiet", round, "candidate", 10.0, 4.0 * wide[at]));
        }
        // `noisy`: its total spread wide, so it goes on; its cargo steady.
        rows.push(row("noisy", round, "base", 10.0, 4.0));
        rows.push(row("noisy", round, "twin", 10.0 * STEADY[at], 4.0));
        rows.push(row("noisy", round, "candidate", 10.0 * wide[at], 4.0 * 1.01));
    }
    let first = slice(first);
    let judged = judge(&metrics, std::slice::from_ref(&first), AMPLE);
    let next = judged.next.clone().expect("noisy goes on");
    assert_eq!(next.pieces, vec!["noisy".to_string()]);
    let cargo = of(&judged, "quiet", "cargo", "candidate");
    assert_eq!(cargo.state, State::Reported);
    assert_eq!((cargo.rounds, cargo.unratioed, cargo.interval), (6, 2, None));
    assert_eq!(cargo.medians, (4.0, (4.0 * 0.95 + 4.0 * 1.05) / 2.0));
    let judged = judge(&metrics, &[first, slice(second)], AMPLE);
    let cargo = of(&judged, "noisy", "cargo", "candidate");
    assert_eq!(cargo.state, State::Reported);
    assert_eq!(cargo.rounds, 12);
    let ratio = 4.0 * 1.01 / 4.0;
    assert_eq!(cargo.interval, Some((ratio, ratio)));
    assert_eq!(of(&judged, "quiet", "cargo", "candidate").rounds, 6);
}

// The margin of a twin holds a comparison open and ends no piece for time: the twin's interval holds no 1 and reaches
// 0.9 in a hundred of a resolution of 1, the candidate's neither clears that margin nor lies within what it leaves, and
// the time allows hundreds of rounds, so it goes on to a next slice. Fails where the estimate takes the margin off its
// target, which leaves none and ends the piece beyond. Microseconds.
#[test]
fn a_twins_margin_ends_no_piece_for_time() {
    let total = declared(&[("total", Some(0.01))]);
    let rounds: Vec<(f64, f64)> = ([1.001, 1.009, 1.003, 1.007, 1.002, 1.005].into_iter())
        .zip([0.998, 1.012, 1.0, 1.008, 1.002, 1.006])
        .collect();
    // 18 runs of a second: 3000 s is ample for later slices, and far under 0.4 of CAP rounds of 3 s.
    let judged = judge(&total, &[slice(runs("build", 1, &rounds, 1))], 3000.0);
    assert_eq!(of(&judged, "build", "total", "candidate").state, State::Going);
    assert_eq!(judged.next.expect("a next slice").pieces, vec!["build".to_string()]);
}

/// Six rounds of a candidate whose estimate is hundreds of rounds, spread wide.
const FAR: [f64; 6] = [0.8, 1.2, 0.9, 1.1, 0.85, 1.15];
/// Six rounds of a candidate whose estimate is 12 rounds.
const NEEDS_12: [f64; 6] = [0.975, 1.015, 0.99, 1.01, 0.995, 1.005];
/// Six rounds of a candidate whose estimate is 30 rounds.
const NEEDS_30: [f64; 6] = [0.97, 1.025, 0.985, 1.015, 0.975, 1.005];
/// Six rounds of a candidate whose estimate is 42 rounds.
const NEEDS_42: [f64; 6] = [0.965, 1.03, 0.98, 1.02, 0.97, 1.01];

#[test]
fn a_longer_job_can_leave_no_time_for_the_next_slice() {
    let total = declared(&[("total", Some(0.02))]);
    let mut first = Slice {
        rows: runs("near", 1, &against_steady(NEEDS_12), 1),
        seconds: 30.0,
    };

    // The 18 rows took 18 seconds. The 30-second job leaves 35 seconds for another 30-second slice.
    let judged = judge(&total, std::slice::from_ref(&first), 65.0);
    let next = judged.next.expect("the next slice fits after a 30-second job");
    assert_eq!((next.first, next.rounds, next.pieces), (7, 6, vec!["near".to_string()]));

    // Four more seconds beside the same rows leave 31 seconds for a slice now expected to take 34.
    first.seconds = 34.0;
    let judged = judge(&total, &[first], 65.0);
    assert_eq!(judged.next, None);
    assert!(judged.time_ran_out);
    let comparison = of(&judged, "near", "total", "candidate");
    assert_eq!((comparison.rounds, comparison.state), (6, State::Unresolved));
}

/// A first slice of the pieces `costly`, whose runs took 10 s, 30 s a round, and `cheap`, whose runs took 1 s, 3 s a
/// round, their candidates of these ratios against a steady twin, with 20 s beside the rounds: 218 s. With it, the time
/// all the slices may take, 318 s, which leaves 100 s after it: the slice of both, 20 + 6 * 33 = 218 s, does not fit,
/// nor the costly piece's alone, 200 s, and the cheap piece's alone fit, 38 s and then 56 s, to 24 rounds.
fn costly_and_cheap(costly: [f64; 6], cheap: [f64; 6]) -> (Slice, f64) {
    let mut rows = runs("costly", 1, &against_steady(costly), 1);
    for row in &mut rows {
        row.took = 10.0;
    }
    rows.extend(runs("cheap", 1, &against_steady(cheap), 1));
    (Slice { rows, seconds: 218.0 }, 318.0)
}

/// The next slice of `costly_and_cheap`'s cheap piece alone: rounds 7 to 12, 20 + 6 * 3 seconds.
fn cheap_alone() -> Next {
    Next {
        first: 7,
        rounds: 6,
        pieces: vec!["cheap".to_string()],
        seconds: 20.0 + 6.0 * 3.0,
    }
}

// The pieces still measured are taken by the rounds they need, the fewest first, each with the last look the time left
// allows it together with the pieces before it that go on: it ends beyond where 0.4 of its need is over that look,
// unresolved where no slice of them fits, and goes on otherwise; each that ends says the rounds its estimate needs and
// the time they would take. Microseconds.
#[test]
fn a_piece_ends_for_time_beyond_its_estimate_or_unresolved_where_the_next_slice_would_not_end() {
    let total = declared(&[("total", Some(0.02))]);
    let far = against_steady(FAR);
    let near = against_steady(NEEDS_12);
    let mut rows = runs("far", 1, &far, 1);
    rows.extend(runs("near", 1, &near, 1));
    // The slice took 100 s: 36 s of rounds, 3 s a round of each piece, and 64 s beside them.
    let first = Slice { rows, seconds: 100.0 };
    // 150 s in all leave 50 s. Near, which needs 12 rounds, is taken first: no slice of it fits, 64 + 6 * 3 = 82 s, and
    // 0.4 of 12 is within the 6 rounds held, so it ends unresolved. No slice of far alone fits either, and 0.4 of its
    // estimate is over the 6 rounds held: it ends beyond.
    let judged = judge(&total, std::slice::from_ref(&first), 150.0);
    assert_eq!(judged.next, None);
    assert!(judged.time_ran_out, "near ended unresolved at the last look");
    for (piece, state) in [("far", State::Beyond), ("near", State::Unresolved)] {
        let comparison = of(&judged, piece, "total", "candidate");
        assert_eq!(comparison.state, state, "{piece}");
        let estimate = comparison.estimate.expect("an estimate");
        assert_eq!(estimate.seconds, f64::from(estimate.rounds - 6) * 3.0, "{piece}");
    }
    let near_rounds = of(&judged, "near", "total", "candidate")
        .estimate
        .expect("estimated")
        .rounds;
    assert_eq!(near_rounds, 12);
    // 100 + 100 + 200 s leave 300 s. Near's slices alone fit, 82 s and then 100 s, to 24 rounds, and it goes on. With
    // far beside it the slices of 100 s and 136 s fit, to 24 rounds too, and 0.4 of far's estimate is over them.
    let judged = judge(&total, &[first], 400.0);
    assert!(EARLY * f64::from(estimate(&logs(&far), 0.02)) > 24.0);
    assert_eq!(of(&judged, "far", "total", "candidate").state, State::Beyond);
    assert_eq!(of(&judged, "near", "total", "candidate").state, State::Going);
    assert!(!judged.time_ran_out, "near runs on");
    let next = judged.next.expect("near runs on");
    assert_eq!(next.pieces, vec!["near".to_string()]);
    assert_eq!(next.seconds, 64.0 + 6.0 * 3.0);
}

// A piece is judged with the pieces before it that go on, never with a piece that ended: the cheap piece, which needs
// 30 rounds, is taken first, and its slices alone fit to 24 rounds, more than 0.4 of 30; the costly piece, of hundreds
// of rounds, has no slice beside it that fits, and ends beyond. The cheap piece runs on alone. Fails where every piece
// ends unresolved because the slice of both would not fit, and where every piece over the last look of both ends beyond
// at once. Microseconds.
#[test]
fn a_piece_ended_beyond_leaves_its_time_to_the_pieces_that_go_on() {
    let total = declared(&[("total", Some(0.02))]);
    assert_eq!(estimate(&logs(&against_steady(NEEDS_30)), 0.02), 30);
    let (first, too_long) = costly_and_cheap(FAR, NEEDS_30);
    let judged = judge(&total, &[first], too_long);
    assert_eq!(of(&judged, "costly", "total", "candidate").state, State::Beyond);
    assert_eq!(of(&judged, "cheap", "total", "candidate").state, State::Going);
    assert_eq!(judged.next, Some(cheap_alone()));
}

// The first worked case of `order` (`research/measurement-rounds-by-data.md`, its last section): the costly piece needs
// fewer rounds, 30, than the cheap one, 42, and is taken first; no slice of it fits, and 0.4 of 30 is over the 6 rounds
// held, so it ends beyond. The cheap piece, judged alone, has slices to 24 rounds, more than 0.4 of 42, and runs on
// alone. Fails where the piece that needs the most rounds is taken first, which ends the cheap piece for the look of
// both and then the costly one. Microseconds.
#[test]
fn a_costly_piece_that_needs_fewer_rounds_ends_beyond_and_leaves_the_next_slice_to_a_cheap_one() {
    let total = declared(&[("total", Some(0.02))]);
    assert_eq!(estimate(&logs(&against_steady(NEEDS_42)), 0.02), 42);
    let (first, too_long) = costly_and_cheap(NEEDS_30, NEEDS_42);
    let judged = judge(&total, &[first], too_long);
    assert_eq!(of(&judged, "costly", "total", "candidate").state, State::Beyond);
    assert_eq!(of(&judged, "cheap", "total", "candidate").state, State::Going);
    assert_eq!(judged.next, Some(cheap_alone()));
}

// The second worked case of `order`: the costly piece needs 12 rounds, within the 6 held by 0.4, but no slice of it
// fits in the 100 s left, so it ends unresolved. The cheap piece, judged alone, runs on alone. Fails where the pieces
// left end unresolved in a step of their own after the cheap piece ended for the look of both, which runs no next
// slice. Microseconds.
#[test]
fn a_costly_piece_whose_slice_does_not_fit_ends_unresolved_and_leaves_the_next_slice_to_a_cheap_one() {
    let total = declared(&[("total", Some(0.02))]);
    let (first, too_long) = costly_and_cheap(NEEDS_12, NEEDS_42);
    let judged = judge(&total, &[first], too_long);
    let costly = of(&judged, "costly", "total", "candidate");
    assert_eq!(costly.state, State::Unresolved);
    assert_eq!(costly.estimate.expect("estimated").rounds, 12);
    assert_eq!(of(&judged, "cheap", "total", "candidate").state, State::Going);
    assert_eq!(judged.next, Some(cheap_alone()));
    assert!(!judged.time_ran_out, "the cheap piece runs on");
}

/// The last look the time left allows pieces of these times a round, as "Stopping for time" of the plan states it and
/// `last_look` of the research's script computes it: from the rounds held, the slices of those pieces alone, one after
/// another, each running as many rounds as all before it, while they fit in what is left; the rounds held where none
/// fits.
fn last_look_of(times: &[f64], held: u32, fixed: f64, left: f64) -> u32 {
    let a_round: f64 = times.iter().sum();
    let (mut last, mut spent) = (held, 0.0);
    while last <= CAP {
        let cost = fixed + f64::from(last) * a_round;
        if spent + cost > left {
            break;
        }
        spent += cost;
        last *= 2;
    }
    last
}

/// One case of the grid below: a first slice of a piece of each of these candidates, its runs of these seconds, with
/// 20 s beside the rounds, and these seconds left after it. It checks what the research's `order` checks of each rule
/// (`order_command` and `ended_for_an_ended` of `research/measurement-rounds-by-data.py`): the pieces that go on have a
/// slice that fits, each within its need's 0.4 of their last look, and are the next slice; and no piece that ended
/// would run beside them, a slice of it and them fitting and it within their last look.
fn time_rule_holds(total: &Declared, candidates: &[[f64; 6]], took: &[f64], left: f64) {
    const NAMES: [&str; 3] = ["a", "b", "c"];
    let mut rows = Vec::new();
    for (at, (candidate, took)) in candidates.iter().zip(took).enumerate() {
        let mut piece = runs(NAMES[at], 1, &against_steady(*candidate), 1);
        for row in &mut piece {
            row.took = *took;
        }
        rows.extend(piece);
    }
    let ran: f64 = rows.iter().map(|row| row.took).sum();
    let seconds = 20.0 + ran;
    let fixed = seconds - ran;
    let judged = judge(total, &[Slice { rows, seconds }], seconds + left);
    let case = format!("{candidates:?}, runs of {took:?} s, {left} s left");
    // Each piece: its name, how it ended, the rounds it needs and its time a round, its three sides' runs.
    let pieces: Vec<(&str, State, u32, f64)> = (NAMES.iter().zip(took))
        .take(candidates.len())
        .map(|(name, took)| {
            let comparison = of(&judged, name, "total", "candidate");
            let needs = comparison
                .estimate
                .unwrap_or_else(|| panic!("{case}: {comparison:?}"))
                .rounds;
            (*name, comparison.state, needs, 3.0 * took)
        })
        .collect();
    let going: Vec<&(&str, State, u32, f64)> = pieces.iter().filter(|p| p.1 == State::Going).collect();
    let times = |of: &[&(&str, State, u32, f64)]| -> Vec<f64> { of.iter().map(|p| p.3).collect() };
    let last = last_look_of(&times(&going), FIRST, fixed, left);
    match &judged.next {
        Some(next) => {
            assert!(last > FIRST, "{case}: the next slice does not fit: {judged:#?}");
            for piece in &going {
                assert!(
                    EARLY * f64::from(piece.2) <= f64::from(last),
                    "{case}: {piece:?} goes on over the last look {last}"
                );
            }
            let names: Vec<String> = going.iter().map(|p| p.0.to_string()).collect();
            assert_eq!((next.first, next.rounds, &next.pieces), (7, 6, &names), "{case}");
            assert_eq!(next.seconds, fixed + 6.0 * times(&going).iter().sum::<f64>(), "{case}");
            assert!(next.seconds <= left, "{case}: {next:?}");
        }
        None => assert!(going.is_empty(), "{case}: {going:?} go on with no next slice"),
    }
    for ended in pieces.iter().filter(|p| p.1 != State::Going) {
        assert!(
            matches!(ended.1, State::Beyond | State::Unresolved),
            "{case}: {ended:?}"
        );
        let mut with = times(&going);
        with.push(ended.3);
        let last = last_look_of(&with, FIRST, fixed, left);
        assert!(
            last <= FIRST || EARLY * f64::from(ended.2) > f64::from(last),
            "{case}: {ended:?} ended, yet a slice of it beside {going:?} fits to {last} rounds"
        );
    }
    let unresolved = pieces.iter().any(|p| p.1 == State::Unresolved);
    assert_eq!(judged.time_ran_out, judged.next.is_none() && unresolved, "{case}");
}

/// Six rounds of a candidate whose estimate is 54 rounds.
const NEEDS_54: [f64; 6] = [0.96, 1.035, 0.975, 1.025, 0.965, 1.015];
/// Six rounds of a candidate whose estimate is 162 rounds.
const NEEDS_162: [f64; 6] = [0.94, 1.05, 0.96, 1.04, 0.95, 1.03];

// Over a grid of two and three pieces, the time rule keeps what "Stopping for time" of the plan promises, and what the
// research's `order` checks of each rule on its own grid: the pieces that go on have a slice that fits in the time
// left, each within 0.4 of its need of their last look, and run the next slice; and no piece ends that would run beside
// them. The grid is of the script's shape: needs of 12 to 162 rounds, 1.5 to 30 seconds a round, 50 to 400 seconds
// left; the 1,024 cases of two pieces are every one of it, and the 216 of three a coarser part, kept so few that the
// test stays within its tenth of a second. The worked cases test four points of it; this is the one test of the Rust
// rule over the grid. Fails where the pieces that need the most are ended first, or the pieces left end in a step of
// their own, as the rules before it did.
#[test]
fn over_a_grid_of_pieces_no_piece_ends_for_time_that_would_run_beside_the_pieces_that_go_on() {
    let total = declared(&[("total", Some(0.02))]);
    let candidates = [NEEDS_12, NEEDS_30, NEEDS_54, NEEDS_162];
    for a in candidates {
        for b in candidates {
            for took_a in [0.5, 1.0, 5.0, 10.0] {
                for took_b in [0.5, 1.0, 5.0, 10.0] {
                    for left in [50.0, 100.0, 200.0, 400.0] {
                        time_rule_holds(&total, &[a, b], &[took_a, took_b], left);
                    }
                }
            }
        }
    }
    let coarse = [NEEDS_12, NEEDS_54, NEEDS_162];
    for a in coarse {
        for b in coarse {
            for c in coarse {
                for took_a in [1.0, 10.0] {
                    for took_b in [1.0, 10.0] {
                        for took_c in [1.0, 10.0] {
                            time_rule_holds(&total, &[a, b, c], &[took_a, took_b, took_c], 200.0);
                        }
                    }
                }
            }
        }
    }
}

/// The logarithms of the candidate's ratios of these rounds, in order.
fn logs(rounds: &[(f64, f64)]) -> Vec<f64> {
    let mut logs: Vec<f64> = rounds.iter().map(|(_, c)| (10.0 * c / 10.0).ln()).collect();
    logs.sort_by(f64::total_cmp);
    logs
}

/// The sequences the research's script wrote (`research/measurement-rounds-by-data.py vectors`): each one's
/// resolution, how the script's rule ended it, the rounds of the look it ended at, its estimates at the looks where it
/// went on, and its twin's and candidate's ratios.
struct Vector {
    resolution: f64,
    end: String,
    rounds: u32,
    estimates: Vec<(u32, u32)>,
    twin: Vec<f64>,
    candidate: Vec<f64>,
}

fn vectors() -> Vec<Vector> {
    let text = include_str!("../../../carry/tests/fixtures/comparing/vectors.csv");
    let numbers = |text: &str| -> Vec<f64> { text.split(' ').map(|n| n.parse().expect("a ratio")).collect() };
    (text.lines().skip(1))
        .map(|line| {
            let fields: Vec<&str> = line.split(',').collect();
            assert_eq!(fields.len(), 6, "{line}");
            Vector {
                resolution: fields[0].parse().expect("a resolution"),
                end: fields[1].to_string(),
                rounds: fields[2].parse().expect("rounds"),
                estimates: (fields[3].split(' ').filter(|e| !e.is_empty()))
                    .map(|e| {
                        let (at, n) = e.split_once(':').expect("look:rounds");
                        (at.parse().expect("a look"), n.parse().expect("an estimate"))
                    })
                    .collect(),
                twin: numbers(fields[4]),
                candidate: numbers(fields[5]),
            }
        })
        .collect()
}

/// One vector taken through the rule a slice at a time, its base 1 in every round, up to the 96 rounds the script
/// looked at: how it ended, the rounds it ended at, and its estimate at each look where it went on.
fn walked(vector: &Vector) -> (String, u32, Vec<(u32, u32)>) {
    let measured = declared(&[("m", Some(vector.resolution))]);
    let mut slices: Vec<Slice> = Vec::new();
    let mut estimates = Vec::new();
    let mut first = 1u32;
    loop {
        let upto = look(slices.len());
        let mut rows = Vec::new();
        for round in first..=upto {
            let at = (round - 1) as usize;
            for (side, value) in [
                ("base", 1.0),
                ("twin", vector.twin[at]),
                ("candidate", vector.candidate[at]),
            ] {
                rows.push(Row {
                    side: side.to_string(),
                    round,
                    piece: "p".to_string(),
                    took: 1.0,
                    values: vec![value],
                });
            }
        }
        slices.push(slice(rows));
        let judged = judge(&measured, &slices, AMPLE);
        let comparison = of(&judged, "p", "m", "candidate");
        let end = match comparison.state {
            State::Higher => "higher",
            State::Lower => "lower",
            State::Within => "within",
            State::Biased => "biased",
            State::Going => {
                let estimate = comparison.estimate.expect("an estimate of a comparison going on");
                estimates.push((upto, estimate.rounds));
                if upto >= 96 {
                    return ("going".to_string(), upto, estimates);
                }
                first = upto + 1;
                continue;
            }
            other => panic!("{other:?} with ample time"),
        };
        return (end.to_string(), comparison.rounds, estimates);
    }
}

// Every sequence the research's script wrote ends as its rule ended it, at the same look: the second implementation of
// the looks and the twin's rule, written before this one. They reach every end, a twin that holds no 1 at one look and
// holds it again at the next, and sequences that go on to the last look. A few milliseconds.
#[test]
fn the_rule_ends_each_of_the_research_scripts_sequences_as_its_script_did() {
    let vectors = vectors();
    assert!(vectors.len() >= 80, "{}", vectors.len());
    for end in ["higher", "lower", "within", "biased", "going"] {
        assert!(vectors.iter().any(|v| v.end == end), "no sequence ends {end}");
    }
    for (at, vector) in vectors.iter().enumerate() {
        let (end, rounds, _) = walked(vector);
        assert_eq!(
            (end.as_str(), rounds),
            (vector.end.as_str(), vector.rounds),
            "sequence {at}"
        );
    }
}

// At every look where a sequence of the research's script goes on, the rule's estimate of the rounds it needs is the
// script's estimate E2, the one whose factor the early stop rests on. A few milliseconds.
#[test]
fn the_estimate_at_each_look_is_the_research_scripts() {
    let vectors = vectors();
    let mut looks = 0;
    for (at, vector) in vectors.iter().enumerate() {
        let (_, _, estimates) = walked(vector);
        assert_eq!(estimates, vector.estimates, "sequence {at}");
        looks += estimates.len();
    }
    assert!(looks >= 50, "{looks}");
}

/// The measurement of one deciding metric whose slices run at most 2 rounds each, so that a look takes several.
fn sliced_in_twos() -> Declared {
    Declared {
        slice_rounds: Some(2),
        ..declared(&[("total", Some(0.02))])
    }
}

/// The slices of 2 rounds of the piece `a`, one after another from round 1, of these rounds, with these seconds beside
/// their rounds.
fn in_twos(rounds: &[(f64, f64)], beside: f64) -> Vec<Slice> {
    (rounds.chunks(2).enumerate())
        .map(|(at, two)| {
            let mut slice = slice(runs("a", 1 + 2 * at as u32, two, 1));
            slice.seconds += beside;
            slice
        })
        .collect()
}

// Reference: the item's need that a look of more rounds than a slice may run takes several slices and is judged once,
// on all its rounds. With slices of 2 rounds the first look is rounds 1 and 2, 3 and 4, 5 and 6: each slice asks for
// the next two rounds of every piece, nothing is judged until the sixth is run, and the judgment is then the one of
// one slice of the 6 rounds; the next look, 6 more rounds, is asked for 2 at a time. Fails where a part of a look is
// judged, where a slice asks for more rounds than declared, or where the rows of earlier slices are dropped.
#[test]
fn a_look_of_more_rounds_than_a_slice_may_run_takes_several_slices_and_is_judged_once() {
    let rule = sliced_in_twos();
    let rounds = against_steady(NEEDS_12);
    let first = judge(&rule, &[], AMPLE).next.expect("a first slice");
    assert_eq!((first.first, first.rounds, first.pieces.len()), (1, 2, 0));
    let slices = in_twos(&rounds, 0.0);
    for ran in 1..3 {
        let judged = judge(&rule, &slices[..ran], AMPLE);
        assert_eq!(judged.comparisons, Vec::new(), "after {ran} slices");
        assert_eq!((judged.rounds, judged.ran), (0, 2 * ran as u32));
        let next = judged.next.expect("the look goes on");
        assert_eq!((next.first, next.rounds), (1 + 2 * ran as u32, 2));
        assert_eq!(next.pieces, ["a"]);
    }
    let judged = judge(&rule, &slices, AMPLE);
    let whole = judge(
        &declared(&[("total", Some(0.02))]),
        &[slice(runs("a", 1, &rounds, 1))],
        AMPLE,
    );
    assert_eq!(judged.comparisons, whole.comparisons);
    assert_eq!((judged.rounds, judged.ran), (6, 6));
    let next = judged.next.expect("the piece goes on");
    assert_eq!((next.first, next.rounds), (7, 2));
}

// Reference: the item's need that what a slice takes beside its rounds is charged once for each slice of a look. Three
// slices of 2 rounds, each 20 s beside 6 s of rounds, ran the first look; the next look of 6 rounds takes three more,
// 60 s beside 18 s of rounds, which 50 s left does not hold and one slice of 6 rounds would, with 38 s. Fails where the
// fixed part is charged once for the look.
#[test]
fn the_part_of_a_slice_that_is_not_rounds_is_charged_for_each_slice_of_a_look() {
    let rounds = against_steady(NEEDS_12);
    let mut whole = slice(runs("a", 1, &rounds, 1));
    whole.seconds += 20.0;
    let one = judge(&declared(&[("total", Some(0.02))]), &[whole], 38.0 + 50.0);
    assert_eq!(one.next.expect("one slice of 6 rounds fits").seconds, 38.0);
    let judged = judge(&sliced_in_twos(), &in_twos(&rounds, 20.0), 78.0 + 50.0);
    assert_eq!(judged.next, None);
    assert!(judged.time_ran_out);
    assert_eq!(of(&judged, "a", "total", "candidate").state, State::Unresolved);
}

// Reference: the item's need that a first look whose slices cannot all end in the time asks for no further slice and
// says the time ran out. After the first slice of 2 rounds, 6 s of rounds and 20 s beside them, the two slices of the
// 4 rounds owed take 52 s. Fails where a slice is asked for that the look cannot end with, or where one that can is
// not.
#[test]
fn a_first_look_whose_slices_cannot_end_in_the_time_asks_no_further_slice() {
    let rule = sliced_in_twos();
    let first = &in_twos(&against_steady(NEEDS_12), 20.0)[..1];
    let fits = judge(&rule, first, 26.0 + 52.0).next.expect("the look fits");
    assert_eq!((fits.first, fits.rounds, fits.seconds), (3, 2, 26.0));
    let judged = judge(&rule, first, 26.0 + 51.0);
    assert_eq!(judged.next, None);
    assert!(judged.time_ran_out);
    assert_eq!((judged.rounds, judged.ran), (0, 2));
}

// Reference: the item's need that a later look stopped part way for time leaves what went on undecided on the last look
// it was judged at. The first look, three slices of 26 s, goes on; the next slice takes 86 s, so the 4 rounds still owed
// do not end in the time left. Fails where the part of the look is judged, or where the comparison is left going on.
#[test]
fn a_later_look_stopped_part_way_for_time_ends_what_goes_on_unresolved_on_the_last_look() {
    let rule = sliced_in_twos();
    let mut slices = in_twos(&against_steady(NEEDS_12), 20.0);
    let too_long = 78.0 + 90.0;
    assert!(judge(&rule, &slices, too_long).next.is_some());
    let mut slow = slice(runs("a", 7, &against_steady(NEEDS_12)[..2], 1));
    slow.seconds += 80.0;
    slices.push(slow);
    let judged = judge(&rule, &slices, too_long);
    assert_eq!(judged.next, None);
    assert!(judged.time_ran_out);
    let comparison = of(&judged, "a", "total", "candidate");
    assert_eq!((comparison.state, comparison.rounds), (State::Unresolved, 6));
    assert_eq!((judged.rounds, judged.ran), (6, 8));
}

// Reference: the item's need that a slice runs what its look still owes, at most `slice_rounds`, and that each run of a
// look is charged its part that is not rounds. With slices of 4 rounds the first look is rounds 1 to 4 and 5 and 6, and
// the second 7 to 10 and 11 and 12: two runs of each, so 6 rounds, each of 3 s, with 20 s beside each of two runs take
// 58 s. Fails where a later slice of a look asks for `slice_rounds` rounds whatever it owes, or where a look's runs are
// counted down to whole slices of `slice_rounds`.
#[test]
fn a_slice_runs_what_its_look_still_owes_where_that_is_fewer_than_a_slice_may_run() {
    let rule = Declared {
        slice_rounds: Some(4),
        ..declared(&[("total", Some(0.02))])
    };
    let rounds = against_steady(NEEDS_12);
    let run = |first: u32, rounds: &[(f64, f64)]| {
        let mut slice = slice(runs("a", first, rounds, 1));
        slice.seconds += 20.0;
        slice
    };
    let asked = |slices: &[Slice], too_long: f64| {
        (judge(&rule, slices, too_long).next).map(|next| (next.first, next.rounds, next.seconds))
    };
    assert_eq!(asked(&[], AMPLE), Some((1, 4, 0.0)));
    let mut slices = vec![run(1, &rounds[..4])];
    assert_eq!(asked(&slices, AMPLE), Some((5, 2, 26.0)));
    slices.push(run(5, &rounds[4..]));
    assert_eq!(asked(&slices, 58.0 + 58.0), Some((7, 4, 32.0)));
    assert_eq!(
        asked(&slices, 58.0 + 57.0),
        None,
        "two runs of 20 s and 6 rounds of 3 s"
    );
    slices.push(run(7, &rounds[..4]));
    assert_eq!(asked(&slices, AMPLE), Some((11, 2, 26.0)));
}
