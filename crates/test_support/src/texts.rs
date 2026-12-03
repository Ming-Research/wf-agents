//! Owned texts by name, as the tests give the files and cells of a flow's source, each by its path or its id.

use std::collections::BTreeMap;

/// Each text by its name; a name given twice keeps the later text.
pub fn texts(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(name, text)| (name.to_string(), text.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_text_is_kept_by_its_name_and_a_name_given_twice_keeps_the_later() {
        let kept = texts(&[("a", "one"), ("b", "two"), ("a", "three")]);
        assert!(kept.len() == 2);
        assert!(kept["a"] == "three" && kept["b"] == "two");
        assert!(texts(&[]).is_empty());
    }
}
