//! Tests of the guard of defaults at the edges of what it reads as a default, a refusal, a reason and a test. A case
//! takes its verdict from the language, not from the guard's own output: the Rust Reference says what `_ = x`, a path
//! call, a nested pattern, a string and a module's file are; the guard's own head (`src/tests/silent.rs`) says what a
//! reason and a refusal are.

use super::*;

/// Of the statements, those the guard does not find on the second line of a function around each.
fn missed(statements: &[&str]) -> Vec<String> {
    (statements.iter())
        .filter(|s| missing(&around(s)) != vec![2])
        .map(|s| s.to_string())
        .collect()
}

/// Of the statements, those the guard finds anywhere in a function around each.
fn flagged(statements: &[&str]) -> Vec<String> {
    (statements.iter())
        .filter(|s| !missing(&around(s)).is_empty())
        .map(|s| s.to_string())
        .collect()
}

/// Of the statements, those the guard finds where a reason is on the line above them.
fn flagged_with_reason(statements: &[&str]) -> Vec<String> {
    (statements.iter())
        .filter(|s| {
            !missing(&format!(
                "fn f() {{\n    // default: the case is an empty answer\n    {s}\n}}\n"
            ))
            .is_empty()
        })
        .map(|s| s.to_string())
        .collect()
}

/// A directory with the files written, each at its place under it, and the paths of the files. The directory is a
/// package, with its `Cargo.toml` at the root as the crates of the repository have, so that a `src/lib.rs` in it is a
/// crate root.
fn written(files: &[(&str, &str)]) -> (tempfile::TempDir, Vec<PathBuf>) {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(dir.path().join("Cargo.toml"), PACKAGE).unwrap_or_else(|e| panic!("{e}"));
    let paths = (files.iter())
        .map(|(name, text)| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap_or(dir.path())).unwrap_or_else(|e| panic!("{e}"));
            std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
            path
        })
        .collect();
    (dir, paths)
}

const BARE: &str = "fn f(o: Option<u8>) {\n    o.unwrap_or(0);\n}\n";

/// A result inside another pattern is still a result: an error that the other case takes in is dropped as one is
/// where the pattern is `Ok(..)` alone.
const NESTED_OK: [&str; 8] = [
    "match (r, r) { (Ok(a), Ok(b)) => a + b, _ => 0 };",
    "match x { Some(Ok(v)) => v, _ => 0 };",
    "match x { Some(Ok(())) => None, _ => other() };",
    "let Some(Ok(v)) = x else { return };",
    "let (Ok(a), Ok(b)) = (r, r) else { return };",
    "if let Some(Ok(v)) = x { use_it(v); }",
    "if let (Ok(a), Ok(b)) = (r, r) { use_it(a + b); }",
    "while let Some(Ok(v)) = x.next() { use_it(v); }",
];

/// The same shapes where the other case refuses.
const NESTED_OK_REFUSED: [&str; 6] = [
    "match (r, r) { (Ok(a), Ok(b)) => a + b, _ => panic!(\"x\") };",
    "match x { Some(Ok(v)) => v, Some(Err(e)) => return Err(e), None => return Err(E) };",
    "match x { Some(Ok(v)) => v, _ => std::process::exit(1) };",
    "let Some(Ok(v)) = x else { return Err(E) };",
    "let (Ok(a), Ok(b)) = (r, r) else { unreachable!() };",
    "if let Some(Ok(v)) = x { use_it(v); } else { return Err(E); }",
];

#[test]
fn a_result_inside_a_tuple_or_an_option_is_a_result_where_the_other_case_carries_on() {
    assert_eq!(missed(&NESTED_OK), Vec::<String>::new());
}

#[test]
fn a_result_inside_a_tuple_or_an_option_needs_no_reason_where_the_other_case_refuses() {
    assert_eq!(flagged(&NESTED_OK_REFUSED), Vec::<String>::new());
}

#[test]
fn a_result_inside_a_tuple_or_an_option_is_passed_with_its_reason_above_it() {
    assert_eq!(flagged_with_reason(&NESTED_OK), Vec::<String>::new());
}

#[test]
fn an_assignment_to_the_underscore_drops_a_value_as_a_let_of_it_does() {
    let drops = ["_ = g();", "_ = r;", "_ = o.take();"];
    assert_eq!(missed(&drops), Vec::<String>::new());
    assert_eq!(flagged_with_reason(&drops), Vec::<String>::new());
}

#[test]
fn a_method_called_by_its_path_defaults_as_the_method_called_on_a_value_does() {
    let calls = [
        "Option::unwrap_or(o, 0);",
        "Option::unwrap_or_default(o);",
        "Option::unwrap_or_else(o, || 0);",
        "Option::map_or(o, 0, |v| v);",
        "Option::map_or_else(o, || 0, |v| v);",
        "Result::ok(r);",
        "std::result::Result::ok(r);",
        "let _v: Vec<u8> = rs.into_iter().filter_map(Result::ok).collect();",
        "let _v: Vec<Option<u8>> = rs.into_iter().map(Result::ok).collect();",
    ];
    assert_eq!(missed(&calls), Vec::<String>::new());
    assert_eq!(flagged_with_reason(&calls), Vec::<String>::new());
}

#[test]
fn a_method_called_by_its_path_that_refuses_or_gives_no_value_needs_no_reason() {
    let calls = [
        "Option::unwrap_or_else(o, || panic!(\"none\"));",
        "Option::ok_or(o, E);",
        "Option::is_some_and(o, |v| v > 1);",
    ];
    assert_eq!(flagged(&calls), Vec::<String>::new());
}

#[test]
fn the_text_of_a_reason_in_a_string_is_not_a_reason() {
    let strings = [
        "o.unwrap_or(\"// default: this is a text\");",
        "o.map_or(\"// default: this is a text\", |v| v);",
        "o.unwrap_or(r#\"// default: this is a text\"#);",
        "let _ = \"// default: this is a text\";",
    ];
    assert_eq!(missed(&strings), Vec::<String>::new());
}

#[test]
fn an_error_arm_among_the_arguments_of_a_macro_is_found_as_it_is_outside_one() {
    let inside = [
        "println!(\"{}\", match r { Ok(v) => v, Err(_) => 0 });",
        "format!(\"{}\", match r { Ok(v) => v, Err(..) => 0 });",
        "format!(\"{}\", match r { Ok(v) => v, _ => 0 });",
        "vec![match r { Ok(v) => v, Err(_e) => 0 }];",
        "format!(\"{}\", if let Ok(v) = r { v } else { 0 });",
        "assert_eq!(1, { let Ok(v) = r else { return }; v });",
    ];
    assert_eq!(missed(&inside), Vec::<String>::new());
    assert_eq!(flagged_with_reason(&inside), Vec::<String>::new());
}

#[test]
fn an_error_arm_among_the_arguments_of_a_macro_needs_no_reason_where_it_refuses_or_is_a_pattern() {
    let inside = [
        "println!(\"{}\", match r { Ok(v) => v, Err(_) => panic!(\"x\") });",
        "format!(\"{}\", match r { Ok(v) => v, Err(_) => return Err(E) });",
        "matches!(r, Err(_));",
        "assert!(matches!(r, Err(_)));",
        "assert!(matches!(r, Ok(_)));",
    ];
    assert_eq!(flagged(&inside), Vec::<String>::new());
}

#[test]
fn a_method_with_a_turbofish_defaults_inside_a_macro_as_it_does_outside_one() {
    let calls = [
        "o.map_or::<u8, _>(0, |v| v);",
        "format!(\"{}\", o.map_or::<u8, _>(0, |v| v));",
        "format!(\"{}\", o.map_or_else::<u8, _, _>(|| 0, |v| v));",
    ];
    assert_eq!(missed(&calls), Vec::<String>::new());
}

#[test]
fn the_body_of_a_macro_the_source_defines_is_read_as_the_code_it_stands_for() {
    for (statement, line) in [
        ("$e.unwrap_or(0)", 3),
        ("$e.ok()", 3),
        ("$e.unwrap_or_else(|_| 0)", 3),
        ("let _ = $e;", 3),
    ] {
        let text = format!("macro_rules! m {{\n    ($e:expr) => {{\n        {statement}\n    }};\n}}\n");
        assert_eq!(missing(&text), vec![line], "{statement}");
        let reasoned = format!(
            "macro_rules! m {{\n    ($e:expr) => {{\n        // default: an empty answer\n        {statement}\n    }};\n}}\n"
        );
        assert_eq!(missing(&reasoned), Vec::<usize>::new(), "{statement}");
    }
}

#[test]
fn a_failure_that_is_refused_on_only_some_of_its_ways_is_not_refused() {
    let carries_on = [
        "o.unwrap_or_else(|e| { log(e); 0 });",
        "o.unwrap_or_else(|| if c() { panic!(\"x\") } else { 0 });",
        "match r { Ok(v) => Ok(v), Err(_) => Ok(()) };",
        "match r { Ok(v) => v, Err(_) => { if c() { return Err(E); } 0 } };",
        "match r { Ok(v) => v, Err(_) => if c() { panic!(\"a\") } else { 0 } };",
        "match r { Ok(v) => v, Err(_) if c() => 0, Err(e) => return Err(e) };",
        "let Ok(v) = r else { if c() { panic!(\"x\"); } return };",
        "if let Ok(v) = r { use_it(v); } else if c() { return Err(E); }",
    ];
    assert_eq!(missed(&carries_on), Vec::<String>::new());
}

#[test]
fn a_failure_that_is_refused_on_every_way_it_can_end_needs_no_reason() {
    let refuses = [
        "match r { Ok(v) => v, Err(_) => { return Err(E); } };",
        "match r { Ok(v) => v, Err(_) => if c() { panic!(\"a\") } else { panic!(\"b\") } };",
        "o.unwrap_or_else(|| { eprintln!(\"x\"); std::process::exit(1) });",
        "match r { Ok(v) => v, Err(_) => match c() { true => panic!(\"a\"), false => unreachable!() } };",
        "let Ok(v) = r else { log(); todo!() };",
        "let Ok(v) = r else { return Err(E) };",
    ];
    assert_eq!(flagged(&refuses), Vec::<String>::new());
}

#[test]
fn what_is_built_outside_the_tests_is_read_whatever_its_attributes_say() {
    for attribute in [
        "#[cfg(not(test))]",
        "#[cfg(feature = \"test\")]",
        "#[cfg(any(test, debug_assertions))]",
        "#[cfg_attr(test, allow(unused))]",
        "#[allow(dead_code)]",
        "#[tester]",
    ] {
        let text = format!("{attribute}\nfn t(o: Option<u8>) {{\n    o.unwrap_or(0);\n}}\n");
        assert_eq!(missing(&text), vec![3], "{attribute}");
    }
}

#[test]
fn what_is_marked_as_a_test_by_an_attribute_inside_it_is_passed_over() {
    let inner_of_a_module = "mod m {\n    #![cfg(test)]\n    fn t(o: Option<u8>) { o.unwrap_or(0); }\n}\n";
    assert_eq!(missing(inner_of_a_module), Vec::<usize>::new());
    let with_others = "#[allow(dead_code)]\n#[cfg(test)]\nfn t(o: Option<u8>) { o.unwrap_or(0); }\n";
    assert_eq!(missing(with_others), Vec::<usize>::new());
    let in_a_trait = "trait T {\n    #[cfg(test)]\n    fn t(&self, o: Option<u8>) { o.unwrap_or(0); }\n}\n";
    assert_eq!(missing(in_a_trait), Vec::<usize>::new());
}

#[test]
fn a_source_with_windows_line_ends_has_its_reason_beside_the_code_as_one_with_unix_ones() {
    let reasoned = "fn f(o: Option<u8>) {\r\n    // default: none is no count\r\n    o.unwrap_or(0);\r\n}\r\n";
    assert_eq!(missing(reasoned), Vec::<usize>::new());
    let beside = "fn f(o: Option<u8>) {\r\n    o.unwrap_or(0); // default: none is no count\r\n}\r\n";
    assert_eq!(missing(beside), Vec::<usize>::new());
    let bare = "fn f(o: Option<u8>) {\r\n    o.unwrap_or(0);\r\n}\r\n";
    assert_eq!(missing(bare), vec![2]);
}

#[test]
fn a_module_declared_as_a_test_inside_a_module_is_the_file_under_that_module() {
    // Rust Reference, "Module source filenames": the `mod helper;` of a block `mod outer { .. }` in `src/lib.rs` is
    // the file `src/outer/helper.rs`; the file `src/helper.rs` is the one `mod helper;` outside it names.
    let (dir, files) = written(&[
        (
            "src/lib.rs",
            "mod outer {\n    #[cfg(test)]\n    mod helper;\n}\nmod helper;\n",
        ),
        ("src/outer/helper.rs", BARE),
        ("src/helper.rs", BARE),
    ]);
    let found = unreasoned(dir.path(), &files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("src/helper.rs:2:"), "{found:?}");
}

#[test]
fn a_module_declared_as_a_test_in_a_crate_root_that_is_not_main_or_lib_is_the_file_beside_it() {
    // Rust Reference, "Module source filenames": a crate root (a `build.rs` of a package, a file of `src/bin`) looks
    // for its modules in its own directory, as `main.rs` and `lib.rs` do. A package's `build.rs` has its `Cargo.toml`
    // beside it.
    let (dir, files) = written(&[
        ("build.rs", "#[cfg(test)]\nmod checks;\nfn main() {}\n"),
        ("checks.rs", BARE),
    ]);
    assert_eq!(unreasoned(dir.path(), &files), Vec::<String>::new());
}

#[test]
fn a_module_declared_as_a_test_leaves_out_the_directory_of_its_own_modules_too() {
    let (dir, files) = written(&[
        ("src/lib.rs", "#[cfg(test)]\nmod tests;\nmod kept;\n"),
        ("src/tests.rs", "mod inner;\n"),
        ("src/tests/inner.rs", BARE),
        ("src/kept.rs", BARE),
        ("src/kept/part.rs", BARE),
    ]);
    let found = unreasoned(dir.path(), &files);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|f| f.starts_with("src/kept")), "{found:?}");
}

#[test]
fn a_path_module_declared_in_a_test_file_is_checked_too() {
    // A test file is a test path by its name, and the module its `#[path]` names is a test module all the same.
    let (dir, paths) = written(&[
        ("src/lib.rs", "fn main() {}\n"),
        ("src/prod.rs", BARE),
        ("src/tests/x.rs", "#[cfg(test)]\n#[path = \"../prod.rs\"]\nmod m;\n"),
    ]);
    let sources = vec![paths[0].clone(), paths[1].clone()];
    let declared = vec![paths[2].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &declared);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/tests/x.rs: `m`"), "{failures:?}");
}

#[test]
fn a_path_module_declared_in_a_test_whole_is_checked_too() {
    // A `#![cfg(test)]` file is a test path by its name, and the modules it declares are test modules too: the one
    // whose `#[path]` leaves the test paths is named, and the one that stays in them is not.
    let (dir, paths) = written(&[
        ("src/lib.rs", "fn main() {}\n"),
        ("src/prod.rs", BARE),
        (
            "src/tests/x.rs",
            "#![cfg(test)]\n#[path = \"../prod.rs\"]\nmod p;\n#[path = \"y.rs\"]\nmod q;\n",
        ),
        ("src/tests/y.rs", BARE),
    ]);
    let sources = vec![paths[0].clone(), paths[1].clone()];
    let declared = vec![paths[2].clone(), paths[3].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &declared);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/tests/x.rs: `p`"), "{failures:?}");
}

#[test]
fn a_path_module_declared_in_a_fn_body_is_checked() {
    // A `mod` in a function body with a `#[path]` declares a file module too: the one whose `#[path]` leaves the test
    // paths is named. The declarations walk must visit the body of a function that holds a `mod` word.
    let (dir, paths) = written(&[
        ("src/lib.rs", "fn main() {}\n"),
        ("src/prod.rs", BARE),
        (
            "src/tests/x.rs",
            "fn helper() {\n    #[cfg(test)]\n    #[path = \"../prod.rs\"]\n    mod p;\n}\n",
        ),
    ]);
    let sources = vec![paths[0].clone(), paths[1].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/tests/x.rs: `p`"), "{failures:?}");
}

#[test]
fn a_path_and_a_plain_module_declared_in_a_test_fn_body_are_checked() {
    // The body of a `#[test]` function is compiled only in test builds, so a `mod` in it is a test module, as one in an
    // inline test module is: the one whose `#[path]` leaves the test paths is named, and so is the plain one.
    let (dir, paths) = written(&[
        (
            "src/lib.rs",
            "#[test]\nfn t() {\n    #[path = \"prod.rs\"]\n    mod p;\n    mod q;\n}\n",
        ),
        ("src/prod.rs", BARE),
        ("src/q.rs", BARE),
    ]);
    let sources = vec![paths[0].clone(), paths[1].clone(), paths[2].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &[]);
    assert_eq!(failures.len(), 2, "{failures:?}");
    assert!(failures.iter().any(|f| f.contains("src/lib.rs: `p`")), "{failures:?}");
    assert!(
        failures.iter().any(|f| f.contains("src/q.rs: a test module")),
        "{failures:?}"
    );
}

#[test]
fn a_path_module_declared_in_a_test_statement_is_checked() {
    // A statement that a test attribute marks is compiled only in test builds: a `mod` in its block is a test module,
    // as one in a test function's body is. The one whose `#[path]` leaves the test paths is named.
    let (dir, paths) = written(&[
        (
            "src/lib.rs",
            "fn f() {\n    #[cfg(test)]\n    let x = {\n        #[path = \"prod.rs\"]\n        mod p;\n        1\n    \
             };\n}\n",
        ),
        ("src/prod.rs", BARE),
    ]);
    let sources = vec![paths[0].clone(), paths[1].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/lib.rs: `p`"), "{failures:?}");
}

#[test]
fn a_path_module_declared_in_a_block_expression_a_test_attribute_marks_is_checked() {
    // A block that a test attribute marks, as an expression statement, is compiled only in test builds, as a `let`
    // statement is: a `mod` in it is a test module, and the one whose `#[path]` leaves the test paths is named.
    let (dir, paths) = written(&[
        (
            "src/lib.rs",
            "fn f() {\n    #[cfg(test)]\n    {\n        #[path = \"prod.rs\"]\n        mod p;\n    }\n}\n",
        ),
        ("src/prod.rs", BARE),
    ]);
    let sources = vec![paths[0].clone(), paths[1].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/lib.rs: `p`"), "{failures:?}");
}

#[test]
fn a_path_module_declared_in_a_match_arm_a_field_or_a_variant_a_test_attribute_marks_is_checked() {
    // A match arm, a field of a struct expression and an enum variant's discriminant can each carry a test attribute,
    // and a block under it is compiled only in test builds: a `mod` in each is a test module, and each whose `#[path]`
    // leaves the test paths is named, in one block.
    let (dir, paths) = written(&[
        (
            "src/lib.rs",
            "fn f(o: Option<u8>) -> S {\n    match o {\n        #[cfg(test)]\n        Some(_) => {\n            \
             #[path = \"arm.rs\"]\n            mod p;\n            1\n        }\n        None => 0,\n    };\n    \
             S {\n        #[cfg(test)]\n        a: {\n            #[path = \"field.rs\"]\n            mod q;\n            \
             1\n        },\n    }\n}\nenum E {\n    #[cfg(test)]\n    A = {\n        #[path = \"variant.rs\"]\n        \
             mod r;\n        1\n    },\n}\n",
        ),
        ("src/arm.rs", BARE),
        ("src/field.rs", BARE),
        ("src/variant.rs", BARE),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    for place in ["`p`", "`q`", "`r`"] {
        assert!(failures[0].contains(&format!("src/lib.rs: {place}")), "{failures:?}");
    }
}

#[test]
fn a_path_module_declared_in_a_fn_of_a_test_impl_or_trait_item_is_checked() {
    // A function of an impl or a trait that a test attribute marks is compiled only in test builds, as a test function
    // is: a `mod` in its body is a test module. Each whose `#[path]` leaves the test paths is named, in one block.
    let (dir, paths) = written(&[
        (
            "src/lib.rs",
            "pub struct S;\nimpl S {\n    #[cfg(test)]\n    fn f() {\n        \
             #[path = \"prod.rs\"]\n        mod p;\n    }\n}\n\
             pub trait T {\n    #[cfg(test)]\n    fn g() {\n        #[path = \"other.rs\"]\n        mod q;\n    }\n}\n",
        ),
        ("src/prod.rs", BARE),
        ("src/other.rs", BARE),
    ]);
    let sources = vec![paths[0].clone(), paths[1].clone(), paths[2].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/lib.rs: `p`"), "{failures:?}");
    assert!(failures[0].contains("src/lib.rs: `q`"), "{failures:?}");
}

#[test]
fn a_module_in_an_inline_test_module_with_no_attribute_is_checked() {
    // `mod more;` in an inline test module has no attribute of its own, and its file lies beside `unit/`, not in the
    // test paths: it is named.
    let (dir, paths) = written(&[
        ("src/lib.rs", "#[cfg(test)]\nmod unit {\n    mod more;\n}\n"),
        ("src/unit/more.rs", BARE),
    ]);
    let sources = vec![paths[0].clone(), paths[1].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/unit/more.rs: a test module"), "{failures:?}");
}

#[test]
fn a_build_file_in_a_bin_directory_is_a_crate_root_whose_modules_lie_beside_it() {
    // Rust Reference, "Module source filenames": a crate root looks for its modules in its own directory. A `build.rs`
    // in `src/bin` is the root of a binary target, not a build script, so its child `x` is `src/bin/x.rs`, and that
    // file is named.
    let (dir, paths) = written(&[
        ("src/bin/build.rs", "#[cfg(test)]\nmod x;\nfn main() {}\n"),
        ("src/bin/x.rs", BARE),
    ]);
    let sources = vec![paths[0].clone(), paths[1].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/bin/x.rs: a test module"), "{failures:?}");
}

#[test]
fn a_bin_build_file_exempts_the_child_beside_it_and_not_a_directory_of_its_name() {
    // The child `x` of the target root `src/bin/build.rs` is the test module `src/bin/x.rs`. The file
    // `src/bin/build/x.rs` is no test module, so the default without a reason in it is found.
    let (dir, files) = written(&[
        ("src/bin/build.rs", "#[cfg(test)]\nmod x;\nfn main() {}\n"),
        ("src/bin/x.rs", BARE),
        (
            "src/bin/build/x.rs",
            "fn f(o: Option<u8>) -> u8 {\n    o.unwrap_or(0)\n}\n",
        ),
    ]);
    let found = unreasoned(dir.path(), &files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("src/bin/build/x.rs:"), "{found:?}");
}

#[test]
fn a_build_file_in_src_is_a_module_whose_modules_lie_in_its_directory() {
    // `src/build.rs` is the module `build`, not a build script: its child `x` is `src/build/x.rs`, and that file is
    // named.
    let (dir, paths) = written(&[
        ("src/lib.rs", "mod build;\n"),
        ("src/build.rs", "#[cfg(test)]\nmod x;\n"),
        ("src/build/x.rs", BARE),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/build/x.rs: a test module"), "{failures:?}");
}

#[test]
fn a_build_file_under_a_module_directory_is_a_module_too() {
    // `build` is a module name in a module directory too: `src/cli/build.rs` is not a build script, and its child
    // `x` is `src/cli/build/x.rs`.
    let (dir, paths) = written(&[
        ("src/lib.rs", "mod cli;\n"),
        ("src/cli.rs", "mod build;\n"),
        ("src/cli/build.rs", "#[cfg(test)]\nmod x;\n"),
        ("src/cli/build/x.rs", BARE),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(
        failures[0].contains("src/cli/build/x.rs: a test module"),
        "{failures:?}"
    );
}

#[test]
fn a_source_that_is_a_test_whole_is_named_wherever_a_module_declares_it() {
    // `#![cfg(test)]` makes the file a test module, though the declaring `mod helper;` has no `cfg` of its own.
    let (dir, paths) = written(&[
        ("src/lib.rs", "mod helper;\n"),
        ("src/helper.rs", "#![cfg(test)]\nfn t() {}\n"),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/helper.rs: a test module"), "{failures:?}");
}

#[test]
fn a_module_under_a_cfg_that_holds_only_in_test_builds_is_a_test_module() {
    // `all(test, ..)` holds only in a test build, so `extra` is a test module; `any(test, ..)` holds in other builds.
    let (dir, paths) = written(&[
        (
            "src/lib.rs",
            "#[cfg(all(test, feature = \"extra\"))]\nmod extra;\n#[cfg(any(test, feature = \"other\"))]\nmod other;\n",
        ),
        ("src/extra.rs", BARE),
        ("src/other.rs", BARE),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/extra.rs: a test module"), "{failures:?}");
    assert!(!failures[0].contains("src/other.rs"), "{failures:?}");
}

#[test]
fn the_check_on_a_git_repository_names_what_its_declaration_leaves_out() {
    // The one sample that runs the whole line: the declaration, the files git lists under its pathspecs, and the
    // judgment. The others hand `test_module_failures` a table of files, so only this one shows that
    // `test_module_check` takes each table from the right place. It runs git because `ls-files` is how the check lists
    // files, with the same pathspec rules as the engine's check of a `tests_only` change; a matcher written here would
    // drift from those.
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let root = dir.path();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .status()
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q"]);
    let write = |name: &str, text: &str| {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(root)).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
    };
    write(
        "wf-agents.toml",
        "[tests]\npaths = [\":(glob)crates/**/tests.rs\", \":(glob)crates/**/tests/**\"]\n",
    );
    // `crates/a` is a package, so its `src/lib.rs` is the crate root. `helper` follows no name, so its file is named.
    // `tests.rs` is a test path, and its `#[path]` to `prod.rs` leaves the test paths, so it is named too.
    write("crates/a/Cargo.toml", PACKAGE);
    write(
        "crates/a/src/lib.rs",
        "#[cfg(test)]\nmod helper;\n#[cfg(test)]\nmod tests;\n",
    );
    write("crates/a/src/helper.rs", BARE);
    write("crates/a/src/prod.rs", BARE);
    write("crates/a/src/tests.rs", "#[cfg(test)]\n#[path = \"prod.rs\"]\nmod p;\n");
    git(&["add", "-A"]);
    let failures = test_module_check(root);
    assert_eq!(failures.len(), 2, "{failures:?}");
    assert!(
        failures.iter().any(|f| f.contains("crates/a/src/helper.rs")),
        "{failures:?}"
    );
    assert!(
        failures.iter().any(|f| f.contains("crates/a/src/tests.rs: `p`")),
        "{failures:?}"
    );
}

#[test]
fn the_text_of_a_string_that_ends_on_the_line_above_is_no_reason_for_the_code_below() {
    // Rust Reference, "String literals": a string may hold line breaks and its text is no comment.
    let text = "fn f(o: Option<u8>) {\n    let _s = \"\n// default: the text of a string\";\n    o.unwrap_or(0);\n}\n";
    assert_eq!(missing(text), vec![4]);
}

#[test]
fn the_text_of_a_block_comment_is_no_reason_whatever_it_holds() {
    // Rust Reference, "Comments": inside `/* .. */` a `//` begins nothing.
    let beside = "fn f(o: Option<u8>) {\n    /* // default: none is no count */ o.unwrap_or(0);\n}\n";
    assert_eq!(missing(beside), vec![2]);
    let above = "fn f(o: Option<u8>) {\n    /*\n    // default: none is no count\n    */\n    o.unwrap_or(0);\n}\n";
    assert_eq!(missing(above), vec![5]);
}

#[test]
fn a_character_or_a_lifetime_beside_a_reason_does_not_hide_it() {
    let text = "fn f<'a>(o: Option<&'a u8>, c: char) {\n    let _x = c == '\"' || c == '/';\n    // default: none is no count\n    o.unwrap_or(&0);\n    o.unwrap_or(&1); // default: none is no count\n}\n";
    assert_eq!(missing(text), Vec::<usize>::new());
}

#[test]
fn a_macro_whose_arguments_are_not_a_list_of_expressions_is_searched_for_what_defaults() {
    let inside = [
        "vec![o.unwrap_or(0); 3];",
        "my_macro! { _ = g(); }",
        "my_macro! { let _ = g(); }",
        "my_macro! { r.ok(); }",
        "my_macro! { o.map_or::<u8, _>(0, |v| v); }",
    ];
    assert_eq!(missed(&inside), Vec::<String>::new());
    assert_eq!(flagged_with_reason(&inside), Vec::<String>::new());
}

#[test]
fn a_test_module_declared_deeper_inside_inline_modules_and_in_a_bin_or_example_root_is_found_by_its_place() {
    let (dir, files) = written(&[
        (
            "src/lib.rs",
            "mod a {\n    mod b {\n        #[cfg(test)]\n        mod t;\n    }\n}\nmod t;\n",
        ),
        ("src/a/b/t.rs", BARE),
        ("src/t.rs", BARE),
        ("src/bin/tool.rs", "#[cfg(test)]\nmod checks;\nfn main() {}\n"),
        ("src/bin/checks.rs", BARE),
        ("examples/demo.rs", "#[cfg(test)]\nmod checks;\nfn main() {}\n"),
        ("examples/checks.rs", BARE),
    ]);
    let found = unreasoned(dir.path(), &files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("src/t.rs:2:"), "{found:?}");
}

#[test]
fn a_result_inside_other_patterns_is_not_found_where_every_other_case_is_matched() {
    let matched = [
        "match x { Some(Ok(v)) => v, Some(Err(e)) => return Err(e), None => return Err(E) };",
        "match (a, b) { (Ok(x), Ok(y)) => x + y, (Err(e), _) => return Err(e), (_, Err(e)) => return Err(e) };",
        "match r { Ok(v) => v, Err(e) => return Err(e) };",
    ];
    assert_eq!(flagged(&matched), Vec::<String>::new());
}

#[test]
fn a_cfg_of_test_inside_any_on_its_own_is_a_test_cfg() {
    // `any(test)` holds in a test build and in no other build, as `test` does, so `helper` is a test module and its
    // file is named. The Rust Reference gives `any` with one predicate the meaning of that predicate.
    let (dir, paths) = written(&[
        ("src/lib.rs", "#[cfg(any(test))]\nmod helper;\n"),
        ("src/helper.rs", BARE),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/helper.rs"), "{failures:?}");
}

#[test]
fn a_cfg_of_test_under_two_nots_is_a_test_cfg() {
    // `not(not(test))` holds exactly in a test build, so `helper` is a test module and its file is named.
    let (dir, paths) = written(&[
        ("src/lib.rs", "#[cfg(not(not(test)))]\nmod helper;\n"),
        ("src/helper.rs", BARE),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/helper.rs"), "{failures:?}");
}

#[test]
fn a_cfg_that_can_hold_outside_a_test_build_is_no_test_cfg() {
    // Control: each of these holds in a build that is not a test build, so none of the three modules is a test module.
    let (dir, paths) = written(&[
        (
            "src/lib.rs",
            "#[cfg(not(test))]\nmod prod;\n#[cfg(any(test, feature = \"x\"))]\nmod either;\n#[cfg(feature = \"test\")]\nmod named;\n",
        ),
        ("src/prod.rs", BARE),
        ("src/either.rs", BARE),
        ("src/named.rs", BARE),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn a_test_module_of_a_file_in_a_directory_named_examples_nested_in_src_is_named_under_that_file() {
    // Cargo's `examples` directory is at the package root, not inside `src`, so `net/examples/x.rs` is an ordinary
    // module whose modules lie in `net/examples/x/`. Its test module `helper` is therefore `net/examples/x/helper.rs`,
    // which follows neither name and is named.
    let (dir, paths) = written(&[
        ("src/lib.rs", "fn main() {}\n"),
        ("src/net/examples/x.rs", "#[cfg(test)]\nmod helper;\n"),
        ("src/net/examples/x/helper.rs", BARE),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/net/examples/x/helper.rs"), "{failures:?}");
}

#[test]
fn a_path_in_an_inline_module_of_a_file_in_a_tests_directory_nested_in_src_is_taken_from_that_file() {
    // `net/tests/x.rs` is an ordinary module, not a target, so a `#[path]` in its inline module `inner` is taken from
    // `net/tests/x/inner/`: `../z.rs` is `net/tests/x/z.rs`, which the declaration names. The guard reads the file as
    // a mod-rs file and takes `net/tests/z.rs`, which the declaration does not name, and so it fails a test path.
    let (dir, paths) = written(&[
        ("src/lib.rs", "fn main() {}\n"),
        (
            "src/net/tests/x.rs",
            "mod inner {\n    #[cfg(test)]\n    #[path = \"../z.rs\"]\n    mod helper;\n}\n",
        ),
        ("src/net/tests/x/z.rs", BARE),
    ]);
    let sources = vec![paths[0].clone()];
    let declared = vec![paths[2].clone()];
    let failures = test_module_failures(dir.path(), &paths, &sources, &declared);
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn a_cfg_that_holds_in_no_build_is_no_test_cfg() {
    // `all(test, feature = "x", not(feature = "x"))` holds in no build, so it does not hold only in a test build, and
    // `prod` is no test module: its default without a reason is found. Each atom has one value in a build, so `feature`
    // is false wherever `not(feature = "x")` is true.
    let (dir, files) = written(&[
        (
            "src/lib.rs",
            "#[cfg(all(test, feature = \"x\", not(feature = \"x\")))]\nmod prod;\n",
        ),
        ("src/prod.rs", BARE),
    ]);
    let found = unreasoned(dir.path(), &files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("src/prod.rs:2:"), "{found:?}");
}

/// A `cfg` predicate over the three atoms `test`, `feature = "x"` and `unix`, as Rust writes it. Its value in each
/// build is read here, by its own truth table, apart from the guard's reading of `cfg`.
#[derive(Clone)]
enum Pred {
    Test,
    Feature,
    Unix,
    Not(Box<Pred>),
    All(Vec<Pred>),
    Any(Vec<Pred>),
}

impl Pred {
    fn text(&self) -> String {
        match self {
            Pred::Test => "test".to_string(),
            Pred::Feature => "feature = \"x\"".to_string(),
            Pred::Unix => "unix".to_string(),
            Pred::Not(p) => format!("not({})", p.text()),
            Pred::All(ps) => format!("all({})", texts(ps)),
            Pred::Any(ps) => format!("any({})", texts(ps)),
        }
    }

    /// Its value in a build, given by whether `test`, `feature = "x"` and `unix` hold in it.
    fn value(&self, build: [bool; 3]) -> bool {
        match self {
            Pred::Test => build[0],
            Pred::Feature => build[1],
            Pred::Unix => build[2],
            Pred::Not(p) => !p.value(build),
            Pred::All(ps) => ps.iter().all(|p| p.value(build)),
            Pred::Any(ps) => ps.iter().any(|p| p.value(build)),
        }
    }

    /// Whether it holds in some test build, and in no build that is not one, over the eight builds of the three atoms.
    fn only_in_test_builds(&self) -> bool {
        let builds = (0..8usize).map(|i| [i & 1 != 0, i & 2 != 0, i & 4 != 0]);
        let (test, other): (Vec<[bool; 3]>, Vec<[bool; 3]>) = builds.partition(|b| b[0]);
        test.iter().any(|b| self.value(*b)) && !other.iter().any(|b| self.value(*b))
    }
}

fn texts(preds: &[Pred]) -> String {
    preds.iter().map(Pred::text).collect::<Vec<_>>().join(", ")
}

/// Every predicate of the three atoms with up to `depth` levels of `not`, `all` and `any`, where `all` and `any` take
/// at most two operands.
fn predicates(depth: usize) -> Vec<Pred> {
    let mut all = vec![Pred::Test, Pred::Feature, Pred::Unix];
    for _ in 0..depth {
        let base = all.clone();
        let mut next = base.clone();
        next.extend(base.iter().map(|p| Pred::Not(Box::new(p.clone()))));
        let mut operands: Vec<Vec<Pred>> = vec![Vec::new()];
        operands.extend(base.iter().map(|p| vec![p.clone()]));
        for p in &base {
            for q in &base {
                operands.push(vec![p.clone(), q.clone()]);
            }
        }
        for list in operands {
            next.push(Pred::All(list.clone()));
            next.push(Pred::Any(list));
        }
        all = next;
    }
    all
}

#[test]
fn every_predicate_of_up_to_two_levels_is_read_as_its_truth_table_says() {
    // Each predicate is parsed and read by the guard; its value over the builds is found apart, by
    // `only_in_test_builds`. Each disagreement is a predicate that the guard reads wrongly.
    let mut wrong = Vec::new();
    for pred in predicates(2) {
        let text = pred.text();
        let meta = syn::parse_str::<Meta>(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
        if test_only(&meta) != pred.only_in_test_builds() {
            wrong.push(text);
        }
    }
    assert!(
        wrong.is_empty(),
        "{} predicates are read wrongly: {:?}",
        wrong.len(),
        wrong.iter().take(5).collect::<Vec<_>>()
    );
}

#[test]
fn a_test_only_cfg_of_twelve_atoms_is_a_test_cfg() {
    // `all(test, ..)` with eleven features holds in test builds and in no other, so `helper` is a test module and must
    // lie under a test path. The predicate has twelve distinct atoms, the most the guard reads.
    let features: Vec<String> = (1..=11).map(|i| format!("feature = \"a{i}\"")).collect();
    let lib = format!("#[cfg(all(test, {}))]\nmod helper;\n", features.join(", "));
    let (dir, paths) = written(&[("src/lib.rs", lib.as_str()), ("src/helper.rs", BARE)]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    // The guard reports one block: a line that counts the modules, then one line for each.
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/helper.rs:"), "{failures:?}");
}

#[test]
fn a_cfg_of_twelve_atoms_that_holds_outside_a_test_build_is_no_test_cfg() {
    // `any(test, ..)` with eleven features holds in a build without `test` that has feature `a1`, so `helper` is no
    // test module, and the default without a reason in it is found.
    let features: Vec<String> = (1..=11).map(|i| format!("feature = \"a{i}\"")).collect();
    let lib = format!("#[cfg(any(test, {}))]\nmod helper;\n", features.join(", "));
    let (dir, files) = written(&[("src/lib.rs", lib.as_str()), ("src/helper.rs", BARE)]);
    let found = unreasoned(dir.path(), &files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("src/helper.rs:"), "{found:?}");
}

#[test]
fn a_cfg_of_more_atoms_than_the_guard_reads_is_refused_by_both_scans() {
    // `all(test, ..)` with twelve features has thirteen distinct atoms, one more than the guard reads. Neither scan
    // searches it: each stops on the source, and says the count.
    let features: Vec<String> = (1..=12).map(|i| format!("feature = \"a{i}\"")).collect();
    let text = format!("#[cfg(all(test, {}))]\nmod helper;\n", features.join(", "));
    type Reading = fn(&str) -> Result<Scan, String>;
    let reads: [Reading; 2] = [scan, read_declarations];
    for read in reads {
        match read(&text) {
            Ok(_) => panic!("a predicate of thirteen atoms is read"),
            Err(why) => assert!(why.contains("13 atoms"), "{why}"),
        }
    }
}

#[test]
fn a_cfg_of_more_atoms_in_a_macro_is_refused_by_every_reading() {
    // The parser does not read the tokens of a macro, so a `cfg` there is found from the tokens: as an argument of
    // `m!(..)`, as an item of `m! { .. }`, and in a `macro_rules!` body. In a body, the walk must go on past an
    // attribute whose predicate is a macro variable, `#[cfg($c)]`, and past one that syn does not read, `#[cfg $c]`.
    let features: Vec<String> = (1..=12).map(|i| format!("feature = \"a{i}\"")).collect();
    let wide = format!("#[cfg(all(test, {}))]", features.join(", "));
    let macro_rules = |attribute: &str| {
        format!(
            "macro_rules! m {{\n    ($c:meta) => {{\n        #[{attribute}]\n        {wide}\n        fn g() {{}}\n    }};\n}}\n"
        )
    };
    let texts = [
        format!("fn f() {{\n    m!({wide} 1);\n}}\n"),
        format!("m! {{\n    {wide}\n    struct S;\n}}\n"),
        macro_rules("cfg($c)"),
        macro_rules("cfg $c"),
    ];
    type Reading = fn(&str) -> Result<Scan, String>;
    let reads: [(&str, Reading); 3] = [
        ("scan", scan),
        ("read_declarations", read_declarations),
        ("read_whole", read_whole),
    ];
    // Every reading that misses is named, so one run shows each miss.
    let mut missed = Vec::new();
    for text in &texts {
        for (name, read) in reads {
            match read(text) {
                Ok(_) => missed.push(format!("{name} reads {text:?}")),
                Err(why) => assert!(why.contains("13 atoms"), "{why}"),
            }
        }
    }
    assert!(
        missed.is_empty(),
        "a predicate of thirteen atoms in a macro is read by:\n{}",
        missed.join("\n")
    );
}

#[test]
fn every_macro_group_position_and_depth_refuses_thirteen_atoms_and_reads_twelve() {
    // A `cfg` in a macro is read in four positions: an argument of `m!`, the body of an item macro, the body of a
    // `macro_rules!`, and that body after an attribute the parser does not read. Each position is tried inside one to
    // three groups of each kind. A predicate of thirteen atoms is refused by every reading, and one of twelve is read.
    let predicate = |atoms: usize| {
        let features: Vec<String> = (1..atoms).map(|i| format!("feature = \"a{i}\"")).collect();
        format!("#[cfg(all(test, {}))]", features.join(", "))
    };
    type Reading = fn(&str) -> Result<Scan, String>;
    let reads: [(&str, Reading); 3] = [
        ("scan", scan),
        ("read_declarations", read_declarations),
        ("read_whole", read_whole),
    ];
    let mut missed = Vec::new();
    for (open, close) in [("(", ")"), ("[", "]"), ("{", "}")] {
        let semi = if open == "{" { "" } else { ";" };
        for depth in 1..=3 {
            let group = |inner: &str| format!("{}{inner}{}", open.repeat(depth), close.repeat(depth));
            let positions = |cfg: &str| {
                [
                    format!("fn f() {{\n    m!{};\n}}\n", group(&format!("{cfg} 1"))),
                    format!("m!{}{semi}\n", group(&format!("{cfg} struct S;"))),
                    format!(
                        "macro_rules! m {{\n    ($c:meta) => {{\n        {}\n    }};\n}}\n",
                        group(&format!("{cfg} fn g() {{}}"))
                    ),
                    format!(
                        "macro_rules! m {{\n    ($c:meta) => {{\n        #[cfg $c]\n        {}\n    }};\n}}\n",
                        group(&format!("{cfg} fn g() {{}}"))
                    ),
                ]
            };
            for text in positions(&predicate(13)) {
                for (name, read) in reads {
                    match read(&text) {
                        Ok(_) => missed.push(format!("{name} reads thirteen atoms in {text:?}")),
                        Err(why) if !why.contains("13 atoms") => {
                            missed.push(format!("{name} refuses {text:?} for {why:?}"));
                        }
                        Err(_) => {}
                    }
                }
            }
            for text in positions(&predicate(12)) {
                for (name, read) in reads {
                    if let Err(why) = read(&text) {
                        missed.push(format!("{name} refuses twelve atoms in {text:?} for {why:?}"));
                    }
                }
            }
        }
    }
    assert!(
        missed.is_empty(),
        "the limit is misread in a macro's group:\n{}",
        missed.join("\n")
    );
}

#[test]
#[should_panic(expected = "src/lib.rs: a `cfg` predicate has 13 atoms, more than the guard reads (12)")]
fn a_cfg_of_more_atoms_than_the_guard_reads_stops_the_check_and_names_its_file() {
    let features: Vec<String> = (1..=12).map(|i| format!("feature = \"a{i}\"")).collect();
    let lib = format!("#[cfg(all(test, {}))]\nmod helper;\n", features.join(", "));
    let (dir, paths) = written(&[("src/lib.rs", lib.as_str()), ("src/helper.rs", BARE)]);
    test_module_failures(dir.path(), &paths, &paths, &[]);
}

#[test]
fn a_cfg_that_repeats_one_atom_counts_that_atom_once() {
    // `all(test, feature = "a1", ..)` with feature `a1` written twelve times has two distinct atoms, `test` and `a1`.
    // It is a test cfg, so `helper` must lie under a test path. Counting each written atom would refuse it instead.
    let features = ["feature = \"a1\""; 12].join(", ");
    let lib = format!("#[cfg(all(test, {features}))]\nmod helper;\n");
    let (dir, paths) = written(&[("src/lib.rs", lib.as_str()), ("src/helper.rs", BARE)]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/helper.rs:"), "{failures:?}");
}

#[test]
fn the_declarations_the_pieces_read_are_the_ones_the_whole_file_reads() {
    // Each snippet alone, with `#![cfg(test)]` first, or after a shebang line, and each pair of snippets in both
    // orders, is one source. The snippets have attributes on items after a brace group, braces in an item's header, a
    // `mod` in a body, a test whole and a macro definition, so that a piece cut in the wrong place reads differently.
    const SNIPPETS: &[&str] = &[
        "fn a() {}",
        "#[cfg(test)] fn b() { mod c; }",
        "mod d;",
        "#[cfg(test)] mod e;",
        "#[cfg(test)] const F: [u8; { 3 }] = [0; 3];",
        "#[test] fn g() { mod h; }",
        "pub mod i;",
        "#[cfg(not(test))] mod j;",
        "#[cfg(test)] mod k { mod l; }",
        "#[cfg(test)] struct M { a: u8 }",
        "static N: M = M { a: 1 };",
        "#[path = \"p.rs\"] mod q;",
        "#[cfg(test)] #[path = \"r.rs\"] mod s;",
        "impl X { #[cfg(test)] fn t() { mod u; } }",
        "#[cfg(test)] macro_rules! mac { () => { mod v; } }",
        "fn w() -> Foo<{ 2 }> { loop {} }",
        "#[cfg(test)] fn v() -> Foo<{ 2 }> { mod p; }",
        "#[cfg(all(test, feature = \"x\"))] mod y;",
        "#[cfg(any(test, unix))] mod z;",
        "macro_rules! n { () => { mod v; } }",
        "m! { mod w; }",
        "#[cfg(test)] m! { if #[cfg(test)] { mod t; } }",
    ];
    let mut sources: Vec<String> = Vec::new();
    for first in SNIPPETS {
        sources.push(format!("{first}\n"));
        sources.push(format!("#![cfg(test)]\n{first}\n"));
        sources.push(format!("#!/usr/bin/env run\n{first}\n"));
        for second in SNIPPETS {
            sources.push(format!("{first}\n{second}\n"));
        }
    }
    let mut differing = Vec::new();
    for text in &sources {
        let whole = read_whole(text);
        let pieces = read_declarations(text);
        let same = match (pieces, whole) {
            (Ok(a), Ok(b)) => a.test == b.test && a.test_mods == b.test_mods && a.path_mods == b.path_mods,
            (Err(a), Err(b)) => a == b,
            _ => false,
        };
        if !same {
            differing.push(text.clone());
        }
    }
    assert!(
        differing.is_empty(),
        "{} sources are read differently:\n{}",
        differing.len(),
        differing.join("\n---\n")
    );
}

#[test]
#[should_panic(expected = "src/lib.rs: a `mod` in a macro or in code the parser keeps as tokens cannot be read")]
fn a_path_module_in_a_test_macro_body_stops_the_guard_and_names_its_file() {
    // A macro's body is expanded where the macro is called, so a `mod` in it is declared then. The parser leaves its
    // tokens unread, and the guard cannot tell from them whether the module is a test, so it stops on the file.
    let lib = "#[cfg(test)]\nmacro_rules! m {\n    () => {\n        #[path = \"prod.rs\"]\n        mod v;\n    };\n}\n";
    let (dir, paths) = written(&[("src/lib.rs", lib), ("src/prod.rs", BARE)]);
    test_module_failures(dir.path(), &paths, &paths, &[]);
}

#[test]
#[should_panic(expected = "src/lib.rs: a `mod` in a macro or in code the parser keeps as tokens cannot be read")]
fn a_test_module_in_an_item_macro_stops_the_guard_and_names_its_file() {
    // A macro that takes a `cfg(test)` around a `mod` in its tokens, as `cfg_if!` does, declares a test module the
    // parser does not read, so the guard stops on the file.
    let lib = "cfg_if! {\n    if #[cfg(test)] {\n        mod t;\n    }\n}\n";
    let (dir, paths) = written(&[("src/lib.rs", lib), ("src/t.rs", BARE)]);
    test_module_failures(dir.path(), &paths, &paths, &[]);
}

#[test]
#[should_panic(expected = "src/lib.rs: a `mod` in a macro or in code the parser keeps as tokens cannot be read")]
fn a_module_declared_by_a_macro_in_production_code_stops_the_default_check_too() {
    // The default check reads every source that is not a test. A `mod` in a macro's tokens stops it as well, since the
    // guard cannot tell from the tokens whether the module is a test.
    let lib = "macro_rules! declare {\n    ($n:ident) => {\n        mod $n;\n    };\n}\n";
    let (dir, paths) = written(&[("src/lib.rs", lib)]);
    unreasoned(dir.path(), &paths);
}

#[test]
fn a_module_in_a_block_argument_of_a_macro_is_read_as_code() {
    // A macro whose arguments read as a list of expressions is read as one, so a block among them is read as code, and
    // the module in it is a test module that is found, with no refusal.
    let lib = "#[cfg(test)]\nm!({\n    #[path = \"prod.rs\"]\n    mod v;\n});\n";
    let (dir, paths) = written(&[("src/lib.rs", lib), ("src/prod.rs", BARE)]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/lib.rs: `v`"), "{failures:?}");
}

#[test]
fn a_brace_in_an_item_header_keeps_the_item_whole_so_a_module_in_its_body_is_read() {
    let scan =
        read_declarations("#[cfg(test)] fn f() -> Foo<{ 2 }> { mod p; }\n").unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(scan.test_mods, vec!["p".to_string()]);
}

#[test]
fn a_module_after_a_brace_group_that_ends_an_item_is_read_with_its_own_attribute() {
    let scan = read_declarations("fn a() {}\n#[cfg(test)] mod p;\n").unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(scan.test_mods, vec!["p".to_string()]);
    // The attribute belongs to the function, so the module after the function is no test module.
    let scan = read_declarations("#[cfg(test)] fn a() {}\nmod p;\n").unwrap_or_else(|why| panic!("{why}"));
    assert!(scan.test_mods.is_empty(), "{:?}", scan.test_mods);
}

#[test]
fn a_source_with_a_shebang_line_is_read_by_its_tokens() {
    let scan = read_declarations("#!/usr/bin/env run\n#[cfg(test)] mod p;\n").unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(scan.test_mods, vec!["p".to_string()]);
}

#[test]
fn a_hash_bang_followed_by_an_attribute_is_no_shebang_line() {
    // rustc takes `#!` followed by an attribute as Rust code: after `#!` it skips white space and the comments that are
    // not doc comments, and a `[` next makes the first line an attribute. The line is then kept, so its `cfg` counts.
    let texts = [
        "#! [cfg(test)]\nmod p;\n",
        "#!\n[cfg(test)]\nmod p;\n",
        "#!// a note\n[cfg(test)]\nmod p;\n",
        "#!/* a /* nested */ note */ [cfg(test)]\nmod p;\n",
        "#!//// a note\n[cfg(test)]\nmod p;\n",
        "#!/**/ [cfg(test)]\nmod p;\n",
        "#!/*** a note */ [cfg(test)]\nmod p;\n",
    ];
    type Reading = fn(&str) -> Result<Scan, String>;
    let reads: [(&str, Reading); 2] = [("the tokens", read_declarations), ("the whole file", read_whole)];
    // Every reading that misses is named, so one run shows each miss.
    let mut missed = Vec::new();
    for text in texts {
        for (name, read) in reads {
            match read(text) {
                Ok(scan) if scan.test_mods == vec!["p".to_string()] => {}
                Ok(scan) => missed.push(format!("{name} read {:?} from {text:?}", scan.test_mods)),
                Err(why) => missed.push(format!("{name} refused {text:?}: {why}")),
            }
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

#[test]
fn a_hash_bang_line_with_no_attribute_after_it_is_a_shebang_line() {
    // The first line is left out, so the attribute on the next line marks the module. A doc comment ends the first
    // line, and the `#` after it starts no inner attribute, so the line is a shebang line.
    for text in [
        "#!/* a */ run\n#[cfg(test)] mod p;\n",
        "#!/// a doc\n#[cfg(test)] mod p;\n",
    ] {
        let by_tokens = read_declarations(text).unwrap_or_else(|why| panic!("{why}"));
        assert_eq!(by_tokens.test_mods, vec!["p".to_string()], "{text:?}");
    }
}

/// rustc's rule for the first line of a source that starts `#!`, written apart from `is_shebang_line`. After `#!`,
/// rustc skips the Pattern_White_Space characters and the comments that are not doc comments; a `[` next makes the
/// line Rust code. Returns true where rustc takes the line as code.
fn rustc_takes_the_hash_bang_line_as_code(text: &str) -> bool {
    const WHITE_SPACE: [char; 11] = [
        '\t', '\n', '\u{b}', '\u{c}', '\r', ' ', '\u{85}', '\u{200e}', '\u{200f}', '\u{2028}', '\u{2029}',
    ];
    let Some(mut rest) = text.strip_prefix("#!") else {
        return false;
    };
    while let Some(first) = rest.chars().next() {
        if WHITE_SPACE.contains(&first) {
            rest = &rest[first.len_utf8()..];
        } else if rest.starts_with("//") {
            if line_comment_is_doc(rest) {
                break;
            }
            // A line comment runs to the end of its line, and its newline is white space.
            let end = rest.find('\n').map_or(rest.len(), |at| at + 1);
            rest = &rest[end..];
        } else if rest.starts_with("/*") {
            if block_comment_is_doc(rest) {
                break;
            }
            rest = &rest[block_comment_len(rest)..];
        } else {
            break;
        }
    }
    rest.starts_with('[')
}

/// Whether the line comment that `rest` begins with is a doc comment: `//!`, or `///` unless a fourth `/` follows.
fn line_comment_is_doc(rest: &str) -> bool {
    let mut after = rest.chars().skip(2);
    match after.next() {
        Some('!') => true,
        Some('/') => after.next() != Some('/'),
        _ => false,
    }
}

/// Whether the block comment that `rest` begins with is a doc comment: `/*!`, or `/**` not followed by `*` or `/`.
fn block_comment_is_doc(rest: &str) -> bool {
    let mut after = rest.chars().skip(2);
    match after.next() {
        Some('!') => true,
        Some('*') => !matches!(after.next(), Some('*' | '/')),
        _ => false,
    }
}

/// The length of the block comment that `rest` begins with, nested comments included. A comment never closed runs to
/// the end of `rest`.
fn block_comment_len(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    let (mut depth, mut at) = (0usize, 0usize);
    while at < bytes.len() {
        if bytes[at..].starts_with(b"/*") {
            depth += 1;
            at += 2;
        } else if bytes[at..].starts_with(b"*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += 1;
        }
    }
    rest.len()
}

/// Every text of exactly `len` gaps, each gap taken from `gaps` in every place.
fn sequences_of(gaps: &[&str], len: usize) -> Vec<String> {
    (0..len).fold(vec![String::new()], |done, _| {
        done.iter()
            .flat_map(|head| gaps.iter().map(move |gap| format!("{head}{gap}")))
            .collect()
    })
}

#[test]
fn every_gap_after_a_hash_bang_is_read_as_rustc_reads_it() {
    // The gaps that may stand after `#!`: white space, comments that are and are not doc comments, and an unclosed
    // comment. Every sequence of up to two of the first set, and of three of the second, comes before each ending, so a
    // combination that no single-form sample names is read too. Each text is read by `is_shebang_line` and by the
    // reading written apart above. A text read differently is named; the first twelve are shown.
    const GAPS: [&str; 24] = [
        " ",
        "\t",
        "\n",
        "\u{b}",
        "\u{c}",
        "\u{85}",
        "\u{200e}",
        "\u{2028}",
        "\u{a0}",
        "\u{3000}",
        "// a\n",
        "// a ",
        "////a\n",
        "///a\n",
        "//!a\n",
        "/**/",
        "/***/",
        "/* a */",
        "/** a */",
        "/*! a */",
        "/* a /** b */ c */",
        "/* a",
        "/**",
        "/*!",
    ];
    const SHORT: [&str; 8] = ["\n", " ", "\u{a0}", "// a\n", "/**/", "/***/", "/** a */", "/* a"];
    const ENDINGS: [&str; 4] = ["[cfg(test)]\nmod p;\n", "x\nmod p;\n", "", "/"];
    let texts: Vec<String> = (0..=2)
        .flat_map(|len| sequences_of(&GAPS, len))
        .chain(sequences_of(&SHORT, 3))
        .collect();
    let mut missed = Vec::new();
    for gaps in &texts {
        for ending in ENDINGS {
            let text = format!("#!{gaps}{ending}");
            let kept = rustc_takes_the_hash_bang_line_as_code(&text);
            if is_shebang_line(&text) == kept {
                let (ours, theirs) = if kept {
                    ("a shebang line", "code")
                } else {
                    ("code", "a shebang line")
                };
                missed.push(format!(
                    "is_shebang_line reads {text:?} as {ours}; rustc reads it as {theirs}"
                ));
            }
        }
    }
    assert!(
        missed.is_empty(),
        "{} of {} texts are read differently from rustc:\n{}",
        missed.len(),
        texts.len() * ENDINGS.len(),
        missed[..missed.len().min(12)].join("\n")
    );
}

#[test]
fn a_doc_comment_then_a_bracket_on_the_first_line_stops_both_readings() {
    // rustc ends the first line at a doc comment, so this line is a shebang line and the `[` after it starts no item:
    // rustc rejects the source. Neither reading may read a module from it, so both refuse it. Every form that is read
    // is named, so one run shows each miss.
    let mut missed = Vec::new();
    for text in [
        "#!/// a doc\n[cfg(test)]\nmod p;\n",
        "#!//! a doc\n[cfg(test)]\nmod p;\n",
        "#!/** a doc */\n[cfg(test)]\nmod p;\n",
        "#!/*! a doc */\n[cfg(test)]\nmod p;\n",
    ] {
        if read_declarations(text).is_ok() {
            missed.push(format!("the tokens read {text:?}"));
        }
        if read_whole(text).is_ok() {
            missed.push(format!("the whole file reads {text:?}"));
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

#[test]
fn a_wide_cfg_on_an_item_that_declares_no_module_stops_the_reading_as_well() {
    // The item declares no module, so it is not parsed; its `cfg` predicate is still checked, by both readings.
    let features: Vec<String> = (1..=12).map(|i| format!("feature = \"a{i}\"")).collect();
    let text = format!("#[cfg(all({}))]\nfn helper() {{}}\n", features.join(", "));
    type Reading = fn(&str) -> Result<Scan, String>;
    let reads: [Reading; 2] = [read_declarations, read_whole];
    for read in reads {
        match read(&text) {
            Ok(_) => panic!("a predicate of thirteen atoms is read"),
            Err(why) => assert!(why.contains("13 atoms"), "{why}"),
        }
    }
}

#[test]
fn a_raw_identifier_module_is_the_file_named_without_its_prefix() {
    // Reference: a raw identifier is written with `r#`, and the name is the identifier without it; `mod r#type;` loads
    // `type.rs`. The module check must name that file, so the guard finds it where it is not a test path.
    let (dir, paths) = written(&[
        ("src/lib.rs", "#[cfg(test)]\nmod r#type;\n"),
        ("src/type.rs", "fn t() {}\n"),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/type.rs"), "{failures:?}");
}

#[test]
fn a_module_in_an_inline_module_with_an_inner_test_cfg_is_a_test_module() {
    // Reference, conditional compilation: an inner attribute `#![cfg(test)]` at the top of an inline module applies to
    // the module, so the file module `helper` in it is compiled only in test builds, and `src/outer/helper.rs` is
    // named.
    let (dir, paths) = written(&[
        ("src/lib.rs", "mod outer {\n    #![cfg(test)]\n    mod helper;\n}\n"),
        ("src/outer/helper.rs", "fn h() {}\n"),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/outer/helper.rs"), "{failures:?}");
}

#[test]
fn a_test_module_written_in_a_comment_or_a_string_declares_no_module() {
    // Reference, comments and literals: a comment is white space to Rust, and a string is one literal. None of these
    // lines declares a module, so none of the files beside them is named.
    let lib = "// #[cfg(test)] mod line;\n/* #[cfg(test)]\nmod block; */\n/// #[cfg(test)] mod doc;\n\
               const S: &str = \"#[cfg(test)] mod text;\";\n";
    let (dir, paths) = written(&[
        ("src/lib.rs", lib),
        ("src/line.rs", "fn l() {}\n"),
        ("src/block.rs", "fn b() {}\n"),
        ("src/doc.rs", "fn d() {}\n"),
        ("src/text.rs", "fn x() {}\n"),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn a_test_module_in_a_source_with_windows_line_ends_is_named() {
    // Reference, whitespace: a carriage return before a line feed is white space, as the line feed is.
    let (dir, paths) = written(&[
        ("src/lib.rs", "#[cfg(test)]\r\nmod helper;\r\n"),
        ("src/helper.rs", "fn h() {}\n"),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/helper.rs"), "{failures:?}");
}

#[test]
fn a_cfg_that_holds_only_in_test_builds_through_a_branch_that_holds_in_none_is_a_test_cfg() {
    // Reference, conditional compilation: `any(..)` holds when one of its predicates holds, and `all(..)` needs all.
    // `all(feature = "a", not(feature = "a"))` holds in no build, so `any(test, ..)` holds only in test builds:
    // `helper` is a test module. `any(feature = "a", all(test, not(test)))` holds in a build with `feature = "a"` and
    // no `test`, so `plain` is no test module.
    let lib = "#[cfg(any(test, all(feature = \"a\", not(feature = \"a\"))))]\nmod helper;\n\
               #[cfg(any(feature = \"a\", all(test, not(test))))]\nmod plain;\n";
    let (dir, paths) = written(&[
        ("src/lib.rs", lib),
        ("src/helper.rs", "fn h() {}\n"),
        ("src/plain.rs", "fn p() {}\n"),
    ]);
    let failures = test_module_failures(dir.path(), &paths, &paths, &[]).join("\n");
    assert!(failures.contains("src/helper.rs"), "{failures}");
    assert!(!failures.contains("src/plain.rs"), "{failures}");
}
