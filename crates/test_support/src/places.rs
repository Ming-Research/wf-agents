//! A value printed in the order of what happened to it, told without the numbers that only say how many entries came
//! before: the places of its entries and the numbers of the batches of its pauses.

use std::collections::BTreeSet;

/// The text of a value printed with `{:?}`, where each place `Seq(n)` is told by its rank among the places the text
/// names, as `Seq(rank@said)`, `said` being what `time_of` says of the place `n`, and the number of a batch of pauses,
/// in `batch: Some(n)` and in the words of a pause's reason, `as batch n`, is left out. Two histories of one work that differ only in entries one of them has more, which took
/// places and left the order of the rest as it was, print alike once those entries are taken out.
pub fn by_rank(text: &str, time_of: impl Fn(u64) -> String) -> String {
    let places = numbers_after(text, "Seq(");
    let ranks: BTreeSet<u64> = places.iter().map(|(.., place)| *place).collect();
    let ranks: Vec<u64> = ranks.into_iter().collect();
    let mut edits: Vec<(usize, usize, String)> = places
        .iter()
        .map(|(start, end, place)| {
            let rank = ranks.binary_search(place).expect("the place is ranked");
            (*start, *end, format!("{rank}@{}", time_of(*place)))
        })
        .collect();
    for marker in ["batch: Some(", " as batch "] {
        edits.extend(
            numbers_after(text, marker)
                .into_iter()
                .map(|(start, end, _)| (start, end, "_".to_string())),
        );
    }
    edits.sort();
    let mut out = String::new();
    let mut at = 0;
    for (start, end, said) in edits {
        out.push_str(&text[at..start]);
        out.push_str(&said);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// Each number that follows the marker in the text: where it begins and ends, and what it is.
fn numbers_after(text: &str, marker: &str) -> Vec<(usize, usize, u64)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(i) = text[from..].find(marker) {
        let start = from + i + marker.len();
        let digits = text[start..].chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            found.push((
                start,
                start + digits,
                text[start..start + digits].parse().expect("a number"),
            ));
        }
        from = start + digits;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_told_by_rank_and_time_and_batch_numbers_are_left_out() {
        let text = "Pause { at: Seq(40), why: Some(\"Paused together, as batch 7.\"), batch: Some(7) }, Round { at: Seq(90) }, Round { at: Seq(40) }, batch: None";
        let said = by_rank(text, |place| format!("t{place}"));
        let expected = "Pause { at: Seq(0@t40), why: Some(\"Paused together, as batch _.\"), batch: Some(_) }, Round { at: Seq(1@t90) }, Round { at: Seq(0@t40) }, batch: None";
        assert!(said == expected, "{said}");
    }

    #[test]
    fn what_differs_only_in_the_places_it_takes_is_told_alike() {
        // The same entries, the second with two entries of another kind among them that took places 2 and 3.
        let straight = "[Round { at: Seq(1) }, Round { at: Seq(2) }]";
        let longer = "[Round { at: Seq(1) }, Round { at: Seq(4) }]";
        let (a, b) = (by_rank(straight, |_| String::new()), by_rank(longer, |_| String::new()));
        assert!(a == b, "{a} {b}");
        // An order that differs is told apart.
        let other = "[Round { at: Seq(4) }, Round { at: Seq(1) }]";
        assert!(by_rank(longer, |_| String::new()) != by_rank(other, |_| String::new()));
    }

    #[test]
    fn the_time_an_entry_was_added_at_tells_two_texts_apart() {
        let text = "Round { at: Seq(5) }";
        assert!(by_rank(text, |_| "t1".into()) != by_rank(text, |_| "t2".into()));
    }
}
