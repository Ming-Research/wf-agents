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

// ECMAScript, "Line Terminators": a line feed, a carriage return, U+2028 and U+2029 each end a line. A comment ends at
// any of them, so what follows it is code.
#[test]
fn a_comment_in_the_pages_code_ends_at_each_line_terminator() {
    for end in ["\n", "\r", "\r\n", "\u{2028}", "\u{2029}"] {
        let text = format!("// a comment{end}const a = current('seen');\n");
        assert_eq!(texts_of_page(&text), ["seen"], "{end:?}");
    }
}

// A string literal ends unclosed at a line feed or a carriage return, but may hold U+2028 and U+2029 (ECMAScript 2019),
// and a `\` before a carriage return and line feed continues it.
#[test]
fn a_string_in_the_pages_code_ends_unclosed_at_a_carriage_return_and_may_hold_a_line_separator() {
    assert_eq!(texts_of_page("'open\rconst b = current('seen');\n"), ["seen"]);
    assert_eq!(texts_of_page("const a = 'x\u{2028}y';\n"), ["x\u{2028}y"]);
    assert_eq!(texts_of_page("const a = 'x\\\r\ny';\n"), ["x\r\ny"]);
}

// A regular expression holds no line terminator, so a `/` not closed before one is no expression.
#[test]
fn a_regular_expression_in_the_pages_code_does_not_go_on_past_a_line_terminator() {
    for end in ["\r", "\u{2028}", "\u{2029}"] {
        let text = format!("const a = (/x{end}f('seen') /y;\n");
        assert_eq!(texts_of_page(&text), ["seen"], "{end:?}");
    }
}

#[test]
fn an_import_after_each_line_terminator_is_read() {
    for end in ["\n", "\r", "\u{2028}", "\u{2029}"] {
        assert_eq!(
            imports(&format!("// a note{end}import {{ a }} from './mock';\n")),
            ["./mock"],
            "{end:?}"
        );
    }
}

/// The texts of the literals the scan of names reads in a source of the page's code, in order.
fn texts_of_page(source: &str) -> Vec<String> {
    (Scanner::scan(source, false).literals.into_iter())
        .map(|literal| literal.text)
        .collect()
}

#[test]
fn a_flow_gives_its_own_name_beside_those_of_its_cells_lines_groups_and_blocks() {
    let source = flow::Source {
        flow: "name = \"greeting\"\norder = [\"say\"]\n\n[limits]\nruns = 1\nreturns = 1\ncalls = 1\nleaves = 3\n"
            .to_string(),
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

// rustc skips only the ASCII blanks after a line continuation (space, tab, line feed, carriage return): a no-break
// space, a form feed or a bidi mark after the break stays in the string, and rustc warns of it.
#[test]
fn a_line_continuation_skips_only_the_ascii_blanks() {
    let kept = "fn f() { run(\"a\\\n\u{a0}b\"); run(\"c\\\n\u{c}d\"); run(\"e\\\n\t f\"); run(\"g\\\n\u{200e}h\"); }\n";
    assert_eq!(literals_of(kept), ["a\u{a0}b", "c\u{c}d", "ef", "g\u{200e}h"], "{kept}");
}

// rustc takes a bidi mark as white space between two tokens (the `Pattern_White_Space` set), so an item marked
// `#[cfg(test)]` begins past one: the scan reads the item as test code, and so reads nothing in it.
#[test]
fn a_bidi_mark_between_rust_tokens_is_white_space_before_a_test_item() {
    let item =
        "#[cfg(test)]\n\u{200e}impl Pair<A, B> for u8 { fn f() { run(\"in_test\"); } }\nfn g() { run(\"seen\"); }\n";
    assert_eq!(literals_of(item), ["seen"], "{item}");
}

// rustc takes a bidi mark as white space between two tokens, so an `else` after a `}` is found past one, and the test
// statement goes on to the `else` block.
#[test]
fn a_bidi_mark_between_rust_tokens_is_white_space_before_an_else() {
    let statement = "fn f(a: bool) { #[cfg(test)] let x = if a { 1 }\u{200e}else { \"in_test\" }; run(\"seen\"); }\n";
    assert_eq!(literals_of(statement), ["seen"], "{statement}");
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

#[test]
fn a_c_string_raw_literal_is_read_to_its_own_closing_quote() {
    assert_eq!(literals_of("fn f() { let a = cr\"\\\"; \"seen\"; }\n"), ["\\", "seen"]);
    assert_eq!(
        literals_of("fn f() { let a = cr#\"a\"b\"#; \"seen\"; }\n"),
        ["a\"b", "seen"]
    );
    assert_eq!(
        literals_of("fn f() { let a = c\"x\"; let b = br\"y\"; \"seen\"; }\n"),
        ["x", "y", "seen"]
    );
}

/// A git repository in a temporary directory with the files written and added, and the directory.
fn repository(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    for (name, text) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(dir.path())).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
    }
    for args in [&["init", "-q"][..], &["add", "-A"]] {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .status()
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        assert!(status.success(), "git {args:?} failed");
    }
    dir
}

#[test]
fn a_file_the_declaration_names_as_a_test_is_not_read_and_any_other_file_under_src_is() {
    // `tests.rs` and a file under `tests/` are tests by their names, declared or not; a module a `#[cfg(test)] mod`
    // names with another name is read as code here, and the check of test modules fails it. A file outside a crate's
    // `src` is not read.
    let dir = repository(&[
        (
            "wf-agents.toml",
            "[tests]\npaths = [\":(glob)crates/**/tests.rs\", \":(glob)crates/**/tests/**\"]\n",
        ),
        ("crates/a/Cargo.toml", "[package]\nname = \"a\"\nversion = \"0.1.0\"\n"),
        (
            "crates/a/src/lib.rs",
            "#[cfg(test)]\nmod helper;\nfn f() { \"in_lib\"; }\n",
        ),
        ("crates/a/src/helper.rs", "fn h() { \"in_helper\"; }\n"),
        ("crates/a/src/plain.rs", "fn p() { \"in_plain\"; }\n"),
        ("crates/a/src/tests.rs", "fn t() { \"in_tests\"; }\n"),
        ("crates/a/src/x/tests/y.rs", "fn y() { \"in_y\"; }\n"),
        ("crates/a/build.rs", "fn main() { \"in_build\"; }\n"),
    ]);
    let read: Vec<String> = (rust_sources_of(dir.path()).into_iter())
        .map(|(path, _)| path.strip_prefix(dir.path()).unwrap_or(&path).display().to_string())
        .collect();
    assert_eq!(
        read,
        ["crates/a/src/helper.rs", "crates/a/src/lib.rs", "crates/a/src/plain.rs"]
    );
}

#[test]
fn a_c_string_is_read_with_the_escapes_of_a_string() {
    // The Rust Reference, C string literals: the escapes of a string literal apply, so `\"` does not end it and `\\`
    // is one backslash. A raw one has none.
    assert_eq!(literals_of("fn f() { let a = c\"\\\"\"; \"seen\"; }\n"), ["\"", "seen"]);
    assert_eq!(literals_of("fn f() { let a = c\"\\\\\"; \"seen\"; }\n"), ["\\", "seen"]);
}

// The Rust Reference ("Tokens", character and byte literals): a character literal is one Unicode scalar value between
// quotes, however many bytes it takes in UTF-8. The `'` after the `é` closes its literal, so the `"` in the next one is
// a character and opens no string; read by bytes, an `é` closed too soon would pair `','` and open a string at that `"`.
#[test]
fn a_character_outside_ascii_is_one_character_between_its_quotes() {
    let source = "fn f() { let p = ('é','\"'); \"plan_a\"; }\n";
    assert_eq!(literals_of(source), ["plan_a"], "{source}");
}

// The Rust Reference ("Tokens", string literals): the characters of a string stand for themselves, and a quote escape,
// an ASCII escape and a Unicode escape beside them stand for the characters they name.
#[test]
fn a_string_with_characters_outside_ascii_keeps_them_beside_its_escapes() {
    let source = "fn f() { run(\"é\\x41\\u{e9}\\n\"); run(\"ünï\"); }\n";
    assert_eq!(literals_of(source), ["éAé\n", "ünï"], "{source}");
}

// The ECMAScript specification ("String Literals", CharacterEscapeSequence): a `\` before a character that is no escape
// stands for that character, whole, whatever its length in UTF-8.
#[test]
fn a_backslash_before_a_character_outside_ascii_in_the_pages_code_takes_the_whole_character() {
    let scanned = Scanner::scan("const a = '\\é'; const b = \"after\";\n", false);
    let texts: Vec<&str> = scanned.literals.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["é", "after"]);
}

// The ECMAScript specification ("Names and Keywords"): an IdentifierName may begin and go on with any character that
// has the Unicode property ID_Start or ID_Continue, `é` among them, so `é_b` is one key.
#[test]
fn a_key_with_a_character_outside_ascii_in_the_pages_code_is_one_key() {
    let scanned = Scanner::scan("const o = { é_b: 1 };\n", false);
    let keys: Vec<(&str, usize)> = scanned.keys.iter().map(|k| (k.text.as_str(), k.line)).collect();
    assert_eq!(keys, [("é_b", 1)]);
}

// The Rust lexer of `proc_macro2` and the literal values of `syn` are an established reading of what a Rust source's
// string literals are and where they stand, apart from the scan of names. Each source below is a random run of lexemes
// (strings with escapes and characters outside ASCII, raw and byte strings, characters and lifetimes, comments, words
// that begin like a raw string, numbers, marks) inside brackets that close, so that the lexer reads it. Doc comments
// are left out, since the lexer turns them into attributes that hold a string. `\r\n` and `\x80..\xff` escapes of byte
// strings are left out too: the lexer reads a `\r\n` in a string as one `\n`, and a byte is no character.
const LEXEMES: &[&str] = &[
    r#""plain text""#,
    r#""é日🙂 mixed""#,
    r#""\x41\u{1F642}\u{e9}\n\t\\\"\'""#,
    "\"continued \\\n      é\"",
    "\"first é\nsecond 日\n\"",
    r#"r"raw é \n""#,
    r##"r#"a "q" é"#"##,
    r###"r##"x"# y é"##"###,
    r#"b"bytes""#,
    r#"br"raw bytes""#,
    r##"br#"b "q" "#"##,
    r#"'"'"#,
    r"'\''",
    "'é'",
    "'日'",
    "'🙂'",
    r"'\u{1F642}'",
    r"'\\'",
    r"'\n'",
    r#"b'"'"#,
    r"b'\''",
    "'a",
    "'static",
    "'é",
    "// \"not a string é\" 'x\n",
    "//// \"four slashes é\n",
    "/* \"no\" é /* nested \" */ \"still in\" */",
    "/**/",
    "é",
    "日本語",
    "r#type",
    "r",
    "b",
    "br",
    "c",
    "rb",
    "0x1F",
    "1_000",
    "1.5e3",
    "7u8",
    "+",
    "=>",
    "::",
    ";",
    ",",
    ".",
    "?",
    "&",
    "#",
    "$",
    "@",
    "!",
    "..=",
    "<",
    ">",
];

const SEPARATORS: &[&str] = &[" ", "\n", "\t", " \n  ", "\n\n"];

/// A generator of numbers, so that a failing source comes again.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        usize::try_from(self.0 >> 33).unwrap_or_else(|e| panic!("{e}")) % n
    }
}

/// A run of lexemes, some of them inside brackets that close.
fn lexemes(random: &mut Lcg, depth: usize, into: &mut String) {
    for _ in 0..1 + random.below(7) {
        if depth < 3 && random.below(4) == 0 {
            let (open, close) = [('(', ')'), ('[', ']'), ('{', '}')][random.below(3)];
            into.push(open);
            into.push(' ');
            lexemes(random, depth + 1, into);
            into.push(close);
        } else {
            into.push_str(LEXEMES[random.below(LEXEMES.len())]);
        }
        into.push_str(SEPARATORS[random.below(SEPARATORS.len())]);
    }
}

/// The string literals of a Rust source as the lexer reads them: each one's value and the line it begins on.
fn strings_by_the_lexer(source: &str) -> Vec<(String, usize)> {
    fn walk(stream: proc_macro2::TokenStream, into: &mut Vec<(String, usize)>) {
        for token in stream {
            match token {
                proc_macro2::TokenTree::Group(group) => walk(group.stream(), into),
                proc_macro2::TokenTree::Literal(literal) => {
                    let line = literal.span().start().line;
                    match syn::Lit::new(literal) {
                        syn::Lit::Str(text) => into.push((text.value(), line)),
                        syn::Lit::ByteStr(bytes) => {
                            let text = String::from_utf8(bytes.value()).unwrap_or_else(|e| panic!("{e}"));
                            into.push((text, line));
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    let stream: proc_macro2::TokenStream = source
        .parse()
        .unwrap_or_else(|e| panic!("{source:?} does not lex: {e}"));
    let mut found = Vec::new();
    walk(stream, &mut found);
    found
}

#[test]
fn the_string_literals_the_scan_reads_are_those_the_rust_lexer_reads_in_text_and_line() {
    let mut random = Lcg(976);
    let mut differ = Vec::new();
    for _ in 0..300 {
        let mut source = String::new();
        lexemes(&mut random, 0, &mut source);
        let scanned = Scanner::scan(&source, true);
        let ours: Vec<(String, usize)> = scanned.literals.into_iter().map(|l| (l.text, l.line)).collect();
        let theirs = strings_by_the_lexer(&source);
        if ours != theirs && differ.len() < 5 {
            differ.push(format!("{source:?}\n  scan: {ours:?}\n  lexer: {theirs:?}"));
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

// The ECMAScript specification ("Template Literals", "Regular Expression Literals", "Names and Keywords", "White
// Space"): a template's `${` begins code that ends at its own `}`, whatever characters it holds; a `/` after `=` or
// after white space that is `\u{a0}` begins a regular expression, which a quote inside it does not end; an
// IdentifierName holds any ID_Continue character; and a key follows `{` or `,` past any white space.
#[test]
fn a_template_in_the_pages_code_with_characters_outside_ascii_reads_its_code_to_its_own_brace() {
    let scanned = Scanner::scan("const t = `é${ 'é}' }日${`🙂${1}`}`;\n", false);
    let texts: Vec<&str> = scanned.literals.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["é}", "🙂${}", "é${}日${}"]);
}

#[test]
fn a_regular_expression_after_white_space_outside_ascii_opens_no_text_and_a_division_after_a_word_is_none() {
    let cases: [(&str, &[&str]); 3] = [
        ("const r = /[\"é'`]+/u; const s = 'after';\n", &["after"]),
        ("x =\u{a0}/\"é\"/g; 'y';\n", &["y"]),
        ("const q = é / 2; const w = 'z' / 3;\n", &["z"]),
    ];
    for (text, expected) in cases {
        let scanned = Scanner::scan(text, false);
        let texts: Vec<&str> = scanned.literals.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, expected, "{text:?}");
    }
}

#[test]
fn a_key_of_an_object_in_the_pages_code_holds_the_characters_outside_ascii_of_its_name() {
    let scanned = Scanner::scan("const o = { aé: 1, 日本: 2,\u{a0}c_d: 3 };\n", false);
    let keys: Vec<(&str, usize)> = scanned.keys.iter().map(|k| (k.text.as_str(), k.line)).collect();
    assert_eq!(keys, [("aé", 1), ("日本", 1), ("c_d", 1)]);
}

// Reference: the ECMAScript specification, "White Space": a tab, a vertical tab, a form feed, the zero width no-break
// space (U+FEFF) and each character of the category Space_Separator (Zs), which is a space, U+00A0, U+1680, U+2000 to
// U+200A, U+202F, U+205F and U+3000. The next line (U+0085) is none of them. The same set, tried by node over every code
// point with `/^\s$/` and `/^\p{Zs}$/u`, with the four line terminators, gave these 21 and 4.
#[test]
fn the_pages_white_space_is_exactly_ecmascripts() {
    let mut spec = vec!['\t', '\u{b}', '\u{c}', ' ', '\u{a0}', '\u{1680}'];
    spec.extend('\u{2000}'..='\u{200a}');
    spec.extend(['\u{202f}', '\u{205f}', '\u{3000}', '\u{feff}']);
    let accepted: Vec<char> = (0..=u32::from(char::MAX))
        .filter_map(char::from_u32)
        .filter(|c| white_space::ecmascript_white_space(*c))
        .collect();
    assert_eq!(accepted, spec);
}

// Reference: the ECMAScript specification, "Line Terminators": a line feed, a carriage return, U+2028 and U+2029.
#[test]
fn the_pages_line_terminators_are_exactly_ecmascripts() {
    let accepted: Vec<char> = (0..=u32::from(char::MAX))
        .filter_map(char::from_u32)
        .filter(|c| white_space::ecmascript_line_terminator(*c))
        .collect();
    assert_eq!(accepted, ['\n', '\r', '\u{2028}', '\u{2029}']);
}

// Reference: the ECMAScript specification, "Lexical Grammar": a `/` after white space, or after a line terminator, that
// is U+FEFF or any other, is read as the page's code reads it after the characters before it. U+0085 is no white space,
// so it is a character before the `/` like any other.
#[test]
fn a_regular_expression_after_a_byte_order_mark_opens_no_text_and_one_after_a_next_line_is_a_division() {
    let cases: [(&str, &[&str]); 2] = [
        ("x =\u{feff}/\"é\"/g; 'y';\n", &["y"]),
        ("x =\u{85}/\"é\"/g; 'y';\n", &["é", "y"]),
    ];
    for (text, expected) in cases {
        let scanned = Scanner::scan(text, false);
        let texts: Vec<&str> = scanned.literals.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, expected, "{text:?}");
    }
}

#[test]
fn a_key_of_an_object_in_the_pages_code_after_a_byte_order_mark_is_found_and_one_after_a_next_line_is_not() {
    let cases: [(&str, &[&str]); 2] = [
        ("const o = {\u{feff}c_d: 3 };\n", &["c_d"]),
        ("const o = {\u{85}c_d: 3 };\n", &[]),
    ];
    for (text, expected) in cases {
        let scanned = Scanner::scan(text, false);
        let keys: Vec<&str> = scanned.keys.iter().map(|k| k.text.as_str()).collect();
        assert_eq!(keys, expected, "{text:?}");
    }
}

// Reference: the ECMAScript specification, "IfStatement", as for the same statement without the mark: the `else`
// follows the `}` past white space, and U+0085 is none.
#[test]
fn a_marker_in_the_pages_code_covers_an_else_after_a_byte_order_mark_and_not_after_a_next_line() {
    let with = |between: &str| {
        lines(&[
            "function f(c: boolean, x: any) {",
            "  // external-format(found): a made-up file",
            "  if (c) {",
            "    return x['found'];",
            format!("  }}{between}else {{").as_str(),
            "    return x['found'];",
            "  }",
            "  return x['found'];",
            "}",
        ])
    };
    assert_eq!(faults_of(&with("\u{feff}"), false), ["x:8: found in \"found\""]);
    assert_eq!(
        faults_of(&with("\u{85}"), false),
        ["x:6: found in \"found\"", "x:8: found in \"found\""]
    );
}

#[test]
fn a_module_a_page_line_imports_is_read_after_a_byte_order_mark_and_not_after_a_next_line() {
    assert_eq!(imports("\u{feff}import { a } from './mock';\n"), ["./mock"]);
    assert_eq!(imports("\u{85}import { a } from './mock';\n"), Vec::<String>::new());
}

// Reference: the TypeScript handbook, as for the test of an object type above; and the ECMAScript specification,
// "White Space": what follows the type's `}` on its line is read past each white space of the page's code, and a line
// terminator ends the line.
#[test]
fn a_marker_in_the_pages_code_covers_a_declaration_whose_object_type_is_followed_by_white_space_outside_ascii_blanks() {
    for blank in ["\u{feff}", "\u{a0}", "\u{b}", "\u{c}"] {
        let function = lines(&[
            "// external-format(found): a made-up file",
            format!("function f(x: any): {{ a: string }}{blank}{{ return x['found']; }}").as_str(),
            "function g(x: any) { return x['found']; }",
        ]);
        assert_eq!(faults_of(&function, false), ["x:3: found in \"found\""], "{blank:?}");
        let array = lines(&[
            "// external-format(found): a made-up file",
            format!("function f(x: any): {{ a: string }}{blank}[] {{").as_str(),
            "  return x['found'];",
            "}",
            "function g(x: any) { return x['found']; }",
        ]);
        assert_eq!(faults_of(&array, false), ["x:5: found in \"found\""], "{blank:?}");
        let variable = lines(&[
            "// external-format(found): a made-up file",
            format!("const v: {{ a: string }}{blank}= x['found'];").as_str(),
            "const w = x['found'];",
        ]);
        assert_eq!(faults_of(&variable, false), ["x:3: found in \"found\""], "{blank:?}");
    }
    let separate = lines(&[
        "// external-format(found): a made-up file",
        "function f(x: any): { a: string }\u{2028}{ return x['found']; }",
        "function g(x: any) { return x['found']; }",
    ]);
    // The declaration ends at the type's `}`, so the marker covers no `found`: it is a fault of the marker as well.
    assert_eq!(
        faults_of(&separate, false),
        [
            "x:2: found in \"found\"",
            "x:3: found in \"found\"",
            "x:1: the external-format marker lists found, which stands nowhere in its item where it would be found"
        ]
    );
}

// The lines are counted by `\n` alone, in Rust and in the page's code, however many bytes the characters before a
// literal take, and a block comment of the page's code does not nest.
#[test]
fn a_literal_after_lines_with_characters_outside_ascii_is_on_the_line_its_line_ends_count() {
    let rust = Scanner::scan("// é\r\n/* 日\r\n🙂 */\r\nfn f() { \"x\"; }\r\n", true);
    assert_eq!(rust.literals.iter().map(|l| l.line).collect::<Vec<_>>(), [4]);
    let page = Scanner::scan("// é\n/* 日\n🙂 */\nconst a = 'x';\n/* é /* b */ 'c' */ 'd';\n", false);
    let lines: Vec<(&str, usize)> = page.literals.iter().map(|l| (l.text.as_str(), l.line)).collect();
    assert_eq!(lines, [("x", 4), ("c", 5), ("d", 5)]);
}
