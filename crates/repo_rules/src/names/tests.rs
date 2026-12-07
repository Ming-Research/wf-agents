//! Tests of the guard of names: the check of the numbers written into sentences on the repository itself, and its
//! edges: where a marker of an external format begins and ends, what a literal is, and which sources are read.

use super::*;

// A directory the guard cannot read stops it, naming the directory: what it holds is not passed over as if it held
// nothing wrong. A directory that is not there holds nothing and is no fault.
#[test]
#[should_panic(expected = "Cargo.toml")]
fn a_directory_that_cannot_be_read_stops_the_guard_and_is_not_passed_over() {
    entries(&root().join("Cargo.toml"));
}

// A file the guard cannot read stops it, naming the file: its text is not taken as empty. Here the path is a directory,
// which no program reads as a file.
#[test]
#[should_panic(expected = "crates: ")]
fn a_file_that_cannot_be_read_stops_the_guard_and_is_not_taken_as_empty() {
    text_of(&root().join("crates"));
}

#[test]
fn a_directory_that_is_not_there_holds_nothing() {
    assert!(entries(&root().join("crates").join("no-such-crate").join("src")).is_empty());
}

#[test]
fn no_source_writes_the_number_of_a_work_or_an_item_into_a_sentence_by_a_place_that_names_nothing() {
    let found = numbers();
    assert!(
        found.is_empty(),
        "these sentences write a number bare or with its letter by hand, which the engine writes as `W5` and `#5` by \
         one writer, whatever is filled in:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_letter_of_a_number_written_by_hand_before_a_place_is_found_and_other_uses_are_not() {
    for by_hand in ["W{} is paused.", "of W{work}: it", "#{item} cancelled", "see (#{})"] {
        assert!(written_by_hand(by_hand), "{by_hand}");
    }
    for fine in ["{work} is paused.", "{item} cancelled", "NEW{}", "a {w} b"] {
        assert!(!written_by_hand(fine), "{fine}");
    }
}

#[test]
fn a_noun_followed_by_a_place_that_names_nothing_is_found_and_a_named_place_is_not() {
    for bare in [
        "Work {} is paused.",
        "the items {} merged",
        "of item {}: it",
        "no WORK {}",
    ] {
        assert!(written_bare(bare), "{bare}");
    }
    for fine in [
        "Work {work} is paused.",
        "a network {}",
        "{} has no version",
        "the item {item} merged",
        "framework {}",
    ] {
        assert!(!written_bare(fine), "{fine}");
    }
}

#[test]
fn a_name_is_found_in_rust_code_and_not_in_its_comments_its_tests_or_its_characters() {
    let text = r####"
// "plan_owner" in a comment
/* "plan_owner" in another */
fn a() -> &'static str { let q = '"'; let e = '\''; "plan_owner" }
#[cfg(test)]
mod tests { fn t() { let x = "in_a_test"; } }
#[cfg(test)]
mod more;
#[cfg(test)]
fn helper() { "in_a_helper"; }
fn b() { let raw = r#"raw "quoted""#; let x = br"bytes"; "after" }
"####;
    let scanned = Scanner::scan(text, true);
    let texts: Vec<(&str, usize)> = scanned.literals.iter().map(|l| (l.text.as_str(), l.line)).collect();
    assert_eq!(
        texts,
        [("plan_owner", 4), (r#"raw "quoted""#, 11), ("bytes", 11), ("after", 11)]
    );
    assert_eq!(scanned.tests, ["more"]);
}

#[test]
fn a_test_module_declared_with_a_path_names_its_file() {
    let text = "#[cfg(test)]\n#[path = \"tests/x.rs\"]\nmod x;\nfn g() { run(\"seen\"); }\n";
    let scanned = Scanner::scan(text, true);
    assert_eq!(scanned.test_paths, ["tests/x.rs"]);
    assert!(scanned.tests.is_empty(), "{:?}", scanned.tests);
    assert!(scanned.inside_blocks.is_empty(), "{:?}", scanned.inside_blocks);
    assert!(scanned.path_not_text.is_empty(), "{:?}", scanned.path_not_text);
    let texts: Vec<&str> = scanned.literals.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["seen"]);
}

#[test]
fn a_test_module_declared_by_its_name_inside_a_block_is_marked_as_one_the_guard_cannot_follow() {
    let scanned = Scanner::scan("mod outer {\n    #[cfg(test)]\n    mod m;\n}\n", true);
    assert_eq!(scanned.inside_blocks, [2]);
    assert!(scanned.tests.is_empty(), "{:?}", scanned.tests);
}

#[test]
fn a_raw_identifier_test_module_is_named_without_its_prefix() {
    // `mod r#type;` declares the module `type`, whose file is `type.rs`.
    let scanned = Scanner::scan("#[cfg(test)]\nmod r#type;\nfn g() { run(\"seen\"); }\n", true);
    assert_eq!(scanned.tests, ["type"]);
}

#[test]
fn a_raw_identifier_test_module_leaves_its_file_out_of_the_code_read() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.path().join("src/lib.rs");
    let module = dir.path().join("src/type.rs");
    std::fs::create_dir_all(dir.path().join("src")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(&lib, "#[cfg(test)]\nmod r#type;\n").unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(&module, "fn t() {}\n").unwrap_or_else(|e| panic!("{e}"));
    let read: Vec<PathBuf> = without_test_files(vec![lib.clone(), module])
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    assert_eq!(read, [lib]);
}

#[test]
fn a_test_module_is_read_past_the_comments_between_cfg_test_and_its_mod() {
    let scanned = Scanner::scan(
        "#[cfg(test)]\n// a note\n/* a /* nested */ block */\nmod helpers;\n",
        true,
    );
    assert_eq!(scanned.tests, ["helpers"]);
    let with_path = Scanner::scan("#[cfg(test)]\n// a note\n#[path = \"y.rs\"]\nmod x;\n", true);
    assert_eq!(with_path.test_paths, ["y.rs"]);
}

#[test]
fn a_test_module_is_read_with_any_visibility_before_its_mod() {
    for visibility in [
        "pub",
        "pub(crate)",
        "pub (crate)",
        "pub(super)",
        "pub(self)",
        "pub(in crate::a)",
    ] {
        let text = format!("#[cfg(test)]\n{visibility} mod helpers;\n");
        let scanned = Scanner::scan(&text, true);
        assert_eq!(scanned.tests, ["helpers"], "{visibility}");
    }
}

#[test]
fn a_test_module_is_read_with_a_line_break_or_a_comment_in_its_declaration() {
    for text in [
        "#[cfg(test)]\nmod\nhelpers;\n",
        "#[cfg(test)]\nmod\thelpers;\n",
        "#[cfg(test)]\nmod /* c */ helpers;\n",
        "#[cfg(test)]\nmod helpers /* c */;\n",
    ] {
        let scanned = Scanner::scan(text, true);
        assert_eq!(scanned.tests, ["helpers"], "{text:?}");
    }
}

#[test]
#[should_panic(expected = "src/lib.rs:2: a test module declared inside a block")]
fn a_test_module_declared_with_a_path_inside_a_block_stops_the_guard_and_names_its_file() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.path().join("src/lib.rs");
    std::fs::create_dir_all(dir.path().join("src")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(
        &lib,
        "mod outer {\n    #[cfg(test)]\n    #[path = \"x.rs\"]\n    mod m;\n}\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    without_test_files(vec![lib]);
}

#[test]
fn a_path_before_cfg_test_is_recorded_with_the_comments_between_them() {
    let text = "#[path = \"y.rs\"]\n// a note\n/* a block */\n#[cfg(test)]\nmod x;\n";
    let scanned = Scanner::scan(text, true);
    assert_eq!(scanned.path_before_cfg, [1]);
}

#[test]
fn a_path_before_cfg_test_is_recorded_with_other_attributes_between_it_and_with_pub() {
    let between = "#[path = \"y.rs\"]\n#[allow(dead_code)]\n#[cfg(test)]\nmod x;\n";
    let public = "#[path = \"y.rs\"]\n#[cfg(test)]\npub(crate) mod x;\n";
    assert_eq!(Scanner::scan(between, true).path_before_cfg, [1]);
    assert_eq!(Scanner::scan(public, true).path_before_cfg, [1]);
}

#[test]
fn a_path_after_cfg_test_or_with_no_cfg_test_after_it_is_not_recorded() {
    let text = "#[cfg(test)]\n#[path = \"y.rs\"]\nmod x;\n#[path = \"z.rs\"]\nmod z;\n#[cfg(test)]\nmod w;\n";
    let scanned = Scanner::scan(text, true);
    assert!(scanned.path_before_cfg.is_empty(), "{:?}", scanned.path_before_cfg);
    assert_eq!(scanned.test_paths, ["y.rs"]);
}

#[test]
fn a_path_before_cfg_test_whose_text_holds_a_bracket_is_recorded() {
    let scanned = Scanner::scan("#[path = \"a]b.rs\"]\n#[cfg(test)]\nmod x;\n", true);
    assert_eq!(scanned.path_before_cfg, [1]);
}

#[test]
fn a_path_before_cfg_test_with_white_space_in_its_brackets_is_recorded() {
    for text in [
        "#[ path = \"y.rs\" ]\n#[cfg(test)]\nmod x;\n",
        "# [path = \"y.rs\"]\n#[cfg(test)]\nmod x;\n",
    ] {
        assert_eq!(Scanner::scan(text, true).path_before_cfg, [1], "{text:?}");
    }
}

#[test]
#[should_panic(expected = "src/lib.rs:1: a `#[path]` stands before `#[cfg(test)]`")]
fn a_path_before_cfg_test_with_white_space_in_its_brackets_stops_the_guard_and_names_its_file() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.path().join("src/lib.rs");
    std::fs::create_dir_all(dir.path().join("src")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(&lib, "#[ path = \"y.rs\" ]\n#[cfg(test)]\nmod x;\n").unwrap_or_else(|e| panic!("{e}"));
    without_test_files(vec![lib]);
}

#[test]
fn a_path_before_cfg_test_with_a_comment_in_its_name_is_recorded() {
    let scanned = Scanner::scan("#[path /* a note */ = \"y.rs\"]\n#[cfg(test)]\nmod x;\n", true);
    assert_eq!(scanned.path_before_cfg, [1]);
}

#[test]
fn a_path_value_with_a_comment_around_it_is_read_as_the_plain_text() {
    for attribute in [
        "#[path /* c */ = \"y.rs\"]",
        "#[path = /* c */ \"y.rs\"]",
        "#[path = \"y.rs\" /* c */]",
        "#[path /* c */ = \"y.rs\" /* d */]",
    ] {
        let text = format!("#[cfg(test)]\n{attribute}\nmod x;\n");
        let scanned = Scanner::scan(&text, true);
        assert_eq!(scanned.test_paths, ["y.rs"], "{text:?}");
        assert!(
            scanned.path_not_text.is_empty(),
            "{text:?}: {:?}",
            scanned.path_not_text
        );
    }
}

#[test]
fn a_block_comment_nests_in_rust_so_a_module_in_it_is_no_test_module() {
    let scanned = Scanner::scan("/* /* */ #[cfg(test)] mod x; */\n", true);
    assert!(scanned.tests.is_empty(), "{:?}", scanned.tests);
}

#[test]
fn a_path_before_cfg_test_with_a_bracket_in_a_comment_of_its_name_is_recorded() {
    let scanned = Scanner::scan("#[path /* ] */ = \"y.rs\"]\n#[cfg(test)]\nmod x;\n", true);
    assert_eq!(scanned.path_before_cfg, [1]);
}

#[test]
#[should_panic(expected = "src/lib.rs:3: a test module declared inside a block")]
fn a_path_before_cfg_test_inside_a_block_is_refused_as_any_test_module_in_a_block() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.path().join("src/lib.rs");
    std::fs::create_dir_all(dir.path().join("src")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(
        &lib,
        "mod outer {\n    #[path = \"y.rs\"]\n    #[cfg(test)]\n    mod x;\n}\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    without_test_files(vec![lib]);
}

#[test]
fn a_bracket_in_a_path_after_cfg_test_does_not_end_its_attribute() {
    let scanned = Scanner::scan("#[cfg(test)]\n#[path = \"a]b.rs\"]\nmod x;\n", true);
    assert_eq!(scanned.test_paths, ["a]b.rs"]);
}

#[test]
fn a_raw_string_with_an_escape_before_cfg_test_is_read_so_the_path_is_seen() {
    let text = "#[path = \"y.rs\"]\n#[doc = r\"\\\"]\n#[cfg(test)]\nmod x;\n";
    assert_eq!(Scanner::scan(text, true).path_before_cfg, [1]);
}

#[test]
fn a_raw_string_with_a_bracket_after_cfg_test_is_read_so_the_path_is_seen() {
    let scanned = Scanner::scan("#[cfg(test)]\n#[doc = r\"a]b\"]\n#[path = \"y.rs\"]\nmod x;\n", true);
    assert_eq!(scanned.test_paths, ["y.rs"]);
    assert!(scanned.tests.is_empty(), "{:?}", scanned.tests);
}

#[test]
fn a_character_literal_quote_before_cfg_test_is_read_so_the_path_is_seen() {
    let text = "#[path = \"y.rs\"]\n#[doc = '\"']\n#[cfg(test)]\nmod x;\n";
    assert_eq!(Scanner::scan(text, true).path_before_cfg, [1]);
}

#[test]
fn a_path_before_cfg_test_is_seen_past_an_escaped_quote_in_a_string_attribute_between_them() {
    let text = "#[path = \"y.rs\"]\n#[doc = \"a\\\"]b\"]\n#[cfg(test)]\nmod x;\n";
    assert_eq!(Scanner::scan(text, true).path_before_cfg, [1]);
}

#[test]
fn a_path_after_cfg_test_is_read_past_an_escaped_quote_in_a_string_attribute_before_it() {
    let text = "#[cfg(test)]\n#[doc = \"a\\\"]b\"]\n#[path = \"y.rs\"]\nmod x;\n";
    assert_eq!(Scanner::scan(text, true).test_paths, ["y.rs"]);
}

#[test]
#[should_panic(expected = "src/lib.rs:1: a `#[path]` stands before `#[cfg(test)]`")]
fn a_path_before_cfg_test_on_a_module_stops_the_guard_and_names_its_file() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.path().join("src/lib.rs");
    std::fs::create_dir_all(dir.path().join("src")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(&lib, "#[path = \"y.rs\"]\n#[cfg(test)]\nmod x;\n").unwrap_or_else(|e| panic!("{e}"));
    without_test_files(vec![lib]);
}

#[test]
#[should_panic(expected = "src/lib.rs:1: a `#[path]` whose value is no plain text")]
fn a_path_value_with_an_escape_is_no_plain_text_so_the_guard_stops_and_names_its_file() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.path().join("src/lib.rs");
    std::fs::create_dir_all(dir.path().join("src")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(&lib, "#[cfg(test)]\n#[path = \"a\\\"b.rs\"]\nmod x;\n").unwrap_or_else(|e| panic!("{e}"));
    without_test_files(vec![lib]);
}

#[test]
#[should_panic(expected = "src/lib.rs:1: a `#[path]` whose value is no plain text")]
fn a_path_value_that_is_a_macro_call_is_no_plain_text_so_the_guard_stops_and_names_its_file() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.path().join("src/lib.rs");
    std::fs::create_dir_all(dir.path().join("src")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(&lib, "#[cfg(test)]\n#[path = concat!(\"a\", \"b.rs\")]\nmod y;\n")
        .unwrap_or_else(|e| panic!("{e}"));
    without_test_files(vec![lib]);
}

#[test]
fn an_attribute_named_like_path_but_not_path_is_no_path_attribute() {
    let scanned = Scanner::scan("#[cfg(test)]\n#[pathology]\nmod x;\n", true);
    assert_eq!(scanned.tests, ["x"]);
    assert!(scanned.path_not_text.is_empty(), "{:?}", scanned.path_not_text);
}

#[test]
fn a_path_named_like_path_before_cfg_test_is_no_path_attribute() {
    let scanned = Scanner::scan("#[pathology]\n#[cfg(test)]\nmod x;\n", true);
    assert!(scanned.path_before_cfg.is_empty(), "{:?}", scanned.path_before_cfg);
    assert_eq!(scanned.tests, ["x"]);
    assert!(scanned.path_not_text.is_empty(), "{:?}", scanned.path_not_text);
}

#[test]
fn a_name_is_found_in_the_pages_code_and_not_in_an_apostrophe_or_a_comment() {
    let text = "// 'plan_owner' in a comment\n\
                const a = <p>The owner's words</p>;\n\
                const b = current('plan_owner');\n\
                const c = `${x ? 'inside' : `deeper`}after`;\n\
                const d = /[\"']/;\n\
                const e = \"double\";\n";
    let scanned = Scanner::scan(text, false);
    let texts: Vec<(&str, usize)> = scanned.literals.iter().map(|l| (l.text.as_str(), l.line)).collect();
    assert_eq!(
        texts,
        [
            ("plan_owner", 3),
            ("inside", 4),
            ("deeper", 4),
            ("${}after", 4),
            ("double", 6)
        ]
    );
}

#[test]
fn a_regular_expression_in_the_pages_code_opens_no_text_and_a_division_is_none() {
    let text = "for (const m of t.matchAll(/`([^`\\n/]+)`/g)) f(m);\n\
                const a = `x${y}`;\n\
                const b = n / 2 + m / 3;\n\
                const c = \"after\";\n\
                return /\"[']/.test(s) ? 'yes' : 'no';\n";
    let scanned = Scanner::scan(text, false);
    let texts: Vec<(&str, usize)> = scanned.literals.iter().map(|l| (l.text.as_str(), l.line)).collect();
    assert_eq!(texts, [("x${}", 2), ("after", 4), ("yes", 5), ("no", 5)]);
}

#[test]
fn a_flow_gives_its_own_name_beside_those_of_its_cells_lines_groups_and_blocks() {
    let source = flow::Source {
        flow: "name = \"greeting\"\norder = [\"say\"]\n\n[limits]\nruns = 1\nreturns = 1\ncalls = 1\n".to_string(),
        files: test_support::texts(&[
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/said.toml", "from = \"owner\"\n"),
        ]),
        cells: [(
            "say".to_string(),
            "title = \"Say\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"request\", \"said\"]\n".to_string(),
        )]
        .into_iter()
        .collect(),
    };
    let has = flow::Has {
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    let compiled = flow::compile(&source, &has).expect("the flow compiles");
    assert_eq!(
        given(&compiled),
        ["greeting", "request", "said", "say"]
            .map(String::from)
            .into_iter()
            .collect()
    );
}

/// What the guard finds fault with in a made-up source, where `found`, `conclusion`, `plan_owner` and `plan_a` are the
/// names the flows give.
fn faults_of(text: &str, rust: bool) -> Vec<String> {
    let names: BTreeSet<String> = ["found", "conclusion", "plan_owner", "plan_a"]
        .map(String::from)
        .into_iter()
        .collect();
    faults("x", text, &Scanner::scan(text, rust), &names)
}

#[test]
fn a_word_a_marker_lists_passes_in_its_item_only_and_the_same_word_elsewhere_is_found() {
    let text = "// external-format(found): a made-up file\nfn a() { f(\"found\"); }\nfn b() { f(\"found\"); }\n";
    assert_eq!(faults_of(text, true), ["x:3: found in \"found\""]);
}

#[test]
fn a_name_in_a_marked_item_that_the_marker_does_not_list_is_found() {
    let text = "// external-format(found): a made-up file\nfn a() { f(\"found\"); g(\"plan_owner\"); }\n";
    assert_eq!(faults_of(text, true), ["x:2: plan_owner in \"plan_owner\""]);
}

#[test]
fn a_comment_that_lists_no_word_or_says_no_format_or_is_a_doc_comment_is_no_marker() {
    for marker in [
        "// external-format(): a made-up file",
        "// external-format(found):",
        "// external-format(found):   ",
        "// external-format(found, ): a made-up file",
        "// external-format(fo und): a made-up file",
        "// external-format found: a made-up file",
        "/// external-format(found): a made-up file",
    ] {
        let text = format!("{marker}\nfn a() {{ f(\"found\"); }}\n");
        assert_eq!(faults_of(&text, true), ["x:2: found in \"found\""], "{marker}");
    }
}

#[test]
fn a_marker_before_a_struct_covers_its_attributes_and_ends_with_it() {
    let text = "// external-format(found): a made-up file\n#[derive(Deserialize)]\nstruct Item {\n    \
                #[serde(rename = \"found\")]\n    seen: String,\n}\nfn b() { f(\"found\"); }\n";
    assert_eq!(faults_of(text, true), ["x:7: found in \"found\""]);
}

#[test]
fn a_marker_covers_the_item_after_the_doc_comment_whether_it_stands_above_or_below_it() {
    let text = "// external-format(found): a made-up file\n/// Reads it.\nfn a() { f(\"found\"); }\n\
                /// Reads it.\n// external-format(found): a made-up file\nfn b() { f(\"found\"); }\n\
                // external-format(found): a made-up file\n/// Reads it.\nfn c<T, U>(x: T, y: U) { f(\"found\"); }\n";
    assert_eq!(faults_of(text, true), Vec::<String>::new());
}

#[test]
fn a_marker_covers_what_follows_it_and_not_what_stands_before_it_or_beside_the_end_of_its_item() {
    let before = "fn a() { f(\"found\"); } // external-format(found): a made-up file\nfn b() { f(\"found\"); }\n";
    assert_eq!(faults_of(before, true), ["x:1: found in \"found\""]);
    let beside = "// external-format(found): a made-up file\nfn a() { f(\"found\"); } fn b() { f(\"found\"); }\n";
    assert_eq!(faults_of(beside, true), ["x:2: found in \"found\""]);
}

#[test]
fn a_marker_inside_a_test_item_or_inside_the_item_of_another_marker_is_no_marker() {
    let nested = "// external-format(found): a made-up file\nfn a() {\n\
                  \x20   // external-format(plan_owner): a made-up file\n    \
                  f(\"found\");\n    g(\"plan_owner\");\n}\n";
    assert_eq!(faults_of(nested, true), ["x:5: plan_owner in \"plan_owner\""]);
    let in_a_test = "#[cfg(test)]\nfn t() {\n    // external-format(found): a made-up file\n    f(\"found\");\n}\n\
                     fn b() { f(\"found\"); }\n";
    assert_eq!(faults_of(in_a_test, true), ["x:6: found in \"found\""]);
}

#[test]
fn a_marker_works_in_the_pages_code_for_a_literal_and_for_a_key_that_is_no_plain_word() {
    let literal = "// external-format(found): a made-up file\nfunction f(x: any) { return x['found']; }\n\
                   function g(x: any) { return x['found']; }\n";
    assert_eq!(faults_of(literal, false), ["x:3: found in \"found\""]);
    let key = "// external-format(plan_a): a made-up file\nconst a = { plan_a: 1, plan_owner: 2 };\n";
    assert_eq!(faults_of(key, false), ["x:2: plan_owner, a key"]);
}

#[test]
fn a_word_a_marker_lists_that_stops_no_finding_is_a_fault_of_the_marker() {
    let nowhere = "which stands nowhere in its item where it would be found";
    let absent = "// external-format(found): a made-up file\nfn a() { f(1); }\n";
    assert_eq!(
        faults_of(absent, true),
        [format!("x:1: the external-format marker lists found, {nowhere}")]
    );
    let no_item = "// external-format(found): a made-up file\n";
    assert_eq!(
        faults_of(no_item, true),
        [format!("x:1: the external-format marker lists found, {nowhere}")]
    );
    let plain_key = "// external-format(found): a made-up file\nconst a = { found: 1 };\n";
    assert_eq!(
        faults_of(plain_key, false),
        [format!("x:1: the external-format marker lists found, {nowhere}")]
    );
    let no_name = "// external-format(nothing): a made-up file\nfn a() { f(\"nothing\"); }\n";
    assert_eq!(
        faults_of(no_name, true),
        ["x:1: the external-format marker lists nothing, which is no name a flow gives"]
    );
    let one_of_two = "// external-format(found, conclusion): a made-up file\nfn a() { f(\"found\"); }\n";
    assert_eq!(
        faults_of(one_of_two, true),
        [format!("x:1: the external-format marker lists conclusion, {nowhere}")]
    );
}
#[test]
fn a_key_of_an_object_written_without_quotes_is_found_in_the_pages_code() {
    let text =
        "const w = { R1: 'Research', plan?: 1 };\nfunction f(x: number, y: { z: number }) { return x ? a : b; }\n";
    let scanned = Scanner::scan(text, false);
    let keys: Vec<(&str, usize)> = scanned.keys.iter().map(|k| (k.text.as_str(), k.line)).collect();
    assert_eq!(keys, [("R1", 1), ("plan", 1), ("z", 2)]);
}

#[test]
fn a_name_inside_a_longer_text_is_found_where_it_is_written_as_a_name_or_is_no_word() {
    let names: BTreeSet<String> = ["M1", "plan", "plan_owner"].map(String::from).into_iter().collect();
    assert_eq!(named("waits at M1 now", &names), ["M1"]);
    assert_eq!(named("the plan holds", &names), Vec::<&str>::new());
    assert_eq!(named("`plan` is new", &names), ["plan"]);
    assert_eq!(named("M1.75 2.5h10", &names), Vec::<&str>::new());
    assert_eq!(
        named("M1 6c1.4-2.3 3-3.5 5-3.5S2.4 8.3 1 6z", &names),
        Vec::<&str>::new()
    );
    assert_eq!(named("see plan_owner.", &names), ["plan_owner"]);
    assert_eq!(named("plan", &names), ["plan"]);
}

#[test]
fn a_place_is_a_name_in_braces_the_words_write_and_none_a_comment_writes() {
    let toml = filled(
        Path::new("words.toml"),
        "# {gone} is said in a comment\nkey = \"{kept}\"\n",
    );
    assert!(toml.contains("{kept}") && !toml.contains("{gone}"), "{toml}");
    let words = filled(Path::new("how.md"), "Fill {this} in.");
    assert!(words.contains("{this}"));
}

#[test]
fn a_file_of_made_up_data_a_module_of_the_page_imports_is_read_with_it() {
    let text = "import { a } from './mock';\nimport {\n  b,\n} from '../works/fake';\nimport { c } from 'react';\nconst d = await import('./fixtures');\n";
    assert_eq!(imports(text), ["./mock", "../works/fake"]);
    let read: Vec<PathBuf> = page_sources().into_iter().map(|(p, _)| p).collect();
    assert!(read.iter().any(|p| p.ends_with("console/mock.ts")), "{read:?}");
    assert!(read.iter().any(|p| p.ends_with("console/fake.ts")), "{read:?}");
}

// The scan of names is what the guard of where git is started reads, so a literal it does not see is a start of git
// the guard does not find. The Rust Reference ("Conditional compilation") lets `#[cfg(test)]` stand on an enum variant,
// a field of a struct, a match arm and a statement, as on an item, and takes away only what it stands on.

/// The texts of the literals the scan of names reads in a Rust source that is no test, in order.
fn literals_of(source: &str) -> Vec<String> {
    (Scanner::scan(source, true).literals.into_iter())
        .map(|literal| literal.text)
        .collect()
}

#[test]
fn what_follows_a_variant_a_field_an_arm_or_a_statement_marked_as_a_test_is_still_read() {
    for source in [
        "enum E { #[cfg(test)] A, B }\nfn g() { run(\"seen\"); }\n",
        "struct S { #[cfg(test)] a: u8, b: u8 }\nfn g() { run(\"seen\"); }\n",
        "fn f(x: u8) -> u8 { match x { #[cfg(test)] 0 => 1, _ => 2 } }\nfn g() { run(\"seen\"); }\n",
        "fn f(x: &str) -> u8 { match x { #[cfg(test)] \"in_test\" => 1, _ => 2 } }\nfn g() { run(\"seen\"); }\n",
        "fn f() { #[cfg(test)] let x = \"in_test\"; run(\"seen\"); }\n",
    ] {
        assert_eq!(literals_of(source), ["seen"], "{source}");
    }
}

#[test]
fn an_item_marked_as_a_test_is_passed_over_whole_whatever_its_type_or_its_arguments_hold() {
    for source in [
        "#[cfg(test)]\nstatic NAMES: [&str; 1] = [\"in_test\"];\nfn g() { run(\"seen\"); }\n",
        "#[cfg(test)]\nfn t(x: [u8; 2]) { run(\"in_test\"); }\nfn g() { run(\"seen\"); }\n",
        "#[cfg(test)]\nconst LIMITS: [u8; 2] = [1, 2];\nfn g() { run(\"seen\"); }\n",
    ] {
        assert_eq!(literals_of(source), ["seen"], "{source}");
    }
}

// The Rust Reference ("Tokens", string literals): a quote escape, an ASCII escape, a Unicode escape and a `\` before a
// line break (which takes the break and the blanks after it) all stand for the characters they name.
#[test]
fn a_string_written_with_escapes_is_read_as_the_text_it_stands_for() {
    let escaped = r#"fn f() { run("g\u{69}t"); run("\x67it"); run("g\x69t"); }"#;
    assert_eq!(literals_of(escaped), ["git", "git", "git"], "{escaped}");
    let continued = "fn f() { run(\"gi\\\n      t\"); }\n";
    assert_eq!(literals_of(continued), ["git"], "{continued}");
}

// The Rust Reference ("Conditional compilation"): a statement or a match arm marked `#[cfg(test)]` is taken away whole,
// whatever blocks its expression holds, so a literal in a branch after the first block is no code of the sources.
#[test]
fn a_statement_marked_as_a_test_is_passed_over_whole_with_each_block_of_its_expression() {
    let source = "fn f(a: bool) { #[cfg(test)] let x = if a { 1 } else { \"in_test\" }; run(\"seen\"); }\n";
    assert_eq!(literals_of(source), ["seen"], "{source}");
}

#[test]
fn an_arm_marked_as_a_test_is_passed_over_whole_with_each_block_of_its_expression() {
    let source = "fn f(a: bool) -> u8 { match 1 { #[cfg(test)] 0 => if a { 1 } else { \"in_test\".len() as u8 }, _ => run(\"seen\") } }\n";
    assert_eq!(literals_of(source), ["seen"], "{source}");
}

/// The lines, joined and ended by line ends.
fn lines(of: &[&str]) -> String {
    of.join("\n") + "\n"
}

// Reference: the TypeScript handbook (a function declaration and a variable declaration may annotate their type with
// an object type, whose braces are neither a body nor an object); the page's own code has such functions (`code.tsx`).
#[test]
fn a_marker_in_the_pages_code_covers_a_function_or_a_variable_whose_type_is_an_object_type() {
    let function = lines(&[
        "// external-format(found): a made-up file",
        "function f(x: any): { a: string } { return x['found']; }",
        "function g(x: any) { return x['found']; }",
    ]);
    assert_eq!(faults_of(&function, false), ["x:3: found in \"found\""]);
    let array = lines(&[
        "// external-format(found): a made-up file",
        "function f(x: any): { a: string }[] {",
        "  return x['found'];",
        "}",
        "function g(x: any) { return x['found']; }",
    ]);
    assert_eq!(faults_of(&array, false), ["x:5: found in \"found\""]);
    let variable = lines(&[
        "// external-format(found): a made-up file",
        "const v: { a: string } = x['found'];",
        "const w = x['found'];",
    ]);
    assert_eq!(faults_of(&variable, false), ["x:3: found in \"found\""]);
}

// Reference: the Rust reference, "Comments": `/** .. */` is an outer block doc comment and `/* .. */` a comment; the
// item stands after either, as it does after `///`.
#[test]
fn a_marker_covers_the_item_after_a_block_comment_where_a_comma_stands_in_its_generics() {
    for comment in ["/** Reads it. */", "/* Reads it. */", "/** Reads\n * it. */"] {
        let text = lines(&[
            "// external-format(found): a made-up file",
            comment,
            "fn a<T, U>(x: T, y: U) { f(\"found\"); }",
            "fn b() { f(\"found\"); }",
        ]);
        let line = text.lines().count();
        assert_eq!(
            faults_of(&text, true),
            [format!("x:{line}: found in \"found\"")],
            "{comment}"
        );
    }
}

// Reference: the Rust reference, "Attributes" and "Statements": an attribute stands on a field, a variant, an arm or a
// statement, and a marker before it covers that and ends where it ends.
#[test]
fn a_marker_covers_a_field_a_variant_a_statement_or_an_arm_and_ends_with_it() {
    let field = lines(&[
        "struct S {",
        "    // external-format(found): a made-up file",
        "    #[serde(rename = \"found\")]",
        "    seen: Vec<u8>,",
        "    other: u8,",
        "}",
        "fn b() { f(\"found\"); }",
    ]);
    assert_eq!(faults_of(&field, true), ["x:7: found in \"found\""]);
    let variant = lines(&[
        "enum E {",
        "    // external-format(found): a made-up file",
        "    #[serde(rename = \"found\")]",
        "    Seen { a: u8, b: u8 },",
        "    Other,",
        "}",
        "fn b() { f(\"found\"); }",
    ]);
    assert_eq!(faults_of(&variant, true), ["x:7: found in \"found\""]);
    let statement = lines(&[
        "fn a() {",
        "    // external-format(found): a made-up file",
        "    let v = r[\"found\"];",
        "    let w = r[\"found\"];",
        "}",
    ]);
    assert_eq!(faults_of(&statement, true), ["x:4: found in \"found\""]);
    let arm = lines(&[
        "fn a(x: &str) -> u8 {",
        "    match x {",
        "        // external-format(found): a made-up file",
        "        \"found\" => 1,",
        "        \"found\" => 2,",
        "        _ => 3,",
        "    }",
        "}",
    ]);
    assert_eq!(faults_of(&arm, true), ["x:5: found in \"found\""]);
    let branches = lines(&[
        "fn a(c: bool) {",
        "    // external-format(found): a made-up file",
        "    let v = if c { r[\"found\"] } else { 0 };",
        "    let w = r[\"found\"];",
        "}",
    ]);
    assert_eq!(faults_of(&branches, true), ["x:4: found in \"found\""]);
}

// Reference: the Rust reference, "Items": an `impl`, a `trait`, an `enum`, a `const` and a `static` are each one item,
// and a marker before it covers all of it, to its end and no farther.
#[test]
fn a_marker_covers_a_whole_impl_trait_enum_constant_or_static_and_no_more() {
    for item in [
        "impl S {\n    fn a(&self) { f(\"found\"); }\n    fn b(&self) { f(\"found\"); }\n}",
        "trait T {\n    fn a(&self) -> u8 { f(\"found\") }\n    fn b(&self);\n}",
        "#[derive(Debug)]\nenum E {\n    #[serde(rename = \"found\")]\n    A,\n    B { x: u8, y: u8 },\n}",
        "const NAMES: [&str; 2] = [\"found\", \"other\"];",
        "static NAMES: &[(&str, u8)] = &[(\"found\", 1), (\"other\", 2)];",
        "pub(crate) async fn a<T, U>(x: T, y: U) where T: Into<U>, U: Clone { f(\"found\"); }",
    ] {
        let text = lines(&[
            "// external-format(found): a made-up file",
            item,
            "fn z() { f(\"found\"); }",
        ]);
        let line = text.lines().count();
        assert_eq!(
            faults_of(&text, true),
            [format!("x:{line}: found in \"found\"")],
            "{item}"
        );
    }
}

// Reference: git's and Windows' line ends, `\r\n`: the format's text ends with a `\r`, and the marker is still one.
#[test]
fn a_marker_whose_line_ends_with_a_carriage_return_is_still_a_marker() {
    let text = "// external-format(found): a made-up file\r\nfn a() { f(\"found\"); }\r\nfn b() { f(\"found\"); }\r\n";
    assert_eq!(faults_of(text, true), ["x:3: found in \"found\""]);
    let no_format = "// external-format(found):\r\nfn a() { f(\"found\"); }\r\n";
    assert_eq!(faults_of(no_format, true), ["x:2: found in \"found\""]);
}

// What a marker lists is stopped by what its own item holds: a second marker of the same word, before an item that
// holds none, is a fault of its own.
#[test]
fn each_marker_must_stop_a_finding_in_its_own_item_whatever_another_marker_of_the_word_stops() {
    let text = lines(&[
        "// external-format(found): a made-up file",
        "fn a() { f(\"found\"); }",
        "// external-format(found): a made-up file",
        "fn b() { f(1); }",
    ]);
    let nowhere = "which stands nowhere in its item where it would be found";
    assert_eq!(
        faults_of(&text, true),
        [format!("x:3: the external-format marker lists found, {nowhere}")]
    );
}

// A word in a comment is no literal: a listed word that only a comment of the item holds stops nothing.
#[test]
fn a_listed_word_that_only_a_comment_of_its_item_holds_is_a_fault_of_the_marker() {
    let text = lines(&[
        "// external-format(found): a made-up file",
        "fn a() {",
        "    // \"found\"",
        "    /* \"found\" */",
        "    f(1);",
        "}",
    ]);
    let nowhere = "which stands nowhere in its item where it would be found";
    assert_eq!(
        faults_of(&text, true),
        [format!("x:1: the external-format marker lists found, {nowhere}")]
    );
}

// A name written between backticks in a longer text is a name the guard finds, and a marker lists it as it lists a
// whole literal; another name beside it is still found.
#[test]
fn a_marker_lists_a_name_written_between_backticks_in_a_longer_text() {
    let listed = lines(&[
        "// external-format(found): a made-up file",
        "fn a() { f(\"the `found` of it\"); f(\"found it\"); }",
    ]);
    assert_eq!(faults_of(&listed, true), Vec::<String>::new());
    let other = lines(&[
        "// external-format(found): a made-up file",
        "fn a() { f(\"the `found` of it\"); f(\"the `plan_a` of it\"); }",
    ]);
    assert_eq!(faults_of(&other, true), ["x:2: plan_a in \"the `plan_a` of it\""]);
}

// Reference: the ECMAScript specification, "IfStatement": `if (..) {..} else {..}` is one statement, and a marker
// before a statement covers all of it.
#[test]
fn a_marker_in_the_pages_code_covers_an_if_statement_with_its_else() {
    let branches = lines(&[
        "function f(c: boolean, x: any) {",
        "  // external-format(found): a made-up file",
        "  if (c) {",
        "    return x['found'];",
        "  } else {",
        "    return x['found'];",
        "  }",
        "  return x['found'];",
        "}",
    ]);
    assert_eq!(faults_of(&branches, false), ["x:8: found in \"found\""]);
}

// Reference: the same, "TryStatement".
#[test]
fn a_marker_in_the_pages_code_covers_a_try_statement_with_its_catch() {
    let attempt = lines(&[
        "function f(x: any) {",
        "  // external-format(found): a made-up file",
        "  try {",
        "    use(x['found']);",
        "  } catch (e) {",
        "    use(x['found']);",
        "  }",
        "  use(x['found']);",
        "}",
    ]);
    assert_eq!(faults_of(&attempt, false), ["x:8: found in \"found\""]);
}

// Reference: the TypeScript handbook, "Object Types" and "Generics": an object type stands in a generic argument, in a
// union, in an intersection and in another object type, before the body of the function that returns it.
#[test]
fn a_marker_in_the_pages_code_covers_a_function_whose_object_type_stands_in_a_longer_type() {
    for head in [
        "function f(x: any): Promise<{ a: string }> {",
        "function f(x: any): { a: string } | null {",
        "function f(x: any): { a: string } & { b: string } {",
        "function f(x: any): { a: string; b: { c: string } } {",
        "const f = (x: any): { a: string } => {",
    ] {
        let text = lines(&[
            "// external-format(found): a made-up file",
            head,
            "  return x['found'];",
            "};",
            "const g = (x: any) => x['found'];",
        ]);
        assert_eq!(faults_of(&text, false), ["x:5: found in \"found\""], "{head}");
    }
}
