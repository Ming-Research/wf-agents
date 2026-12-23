//! Tests of the guard of defaults: the checks of the repository itself, and its edges, at what it reads as a default, a
//! refusal, a reason and a test. A case takes its verdict from the language, not from the guard's own output: the Rust
//! Reference says what `_ = x`, a path call, a nested pattern, a string and a module's file are; the guard's own head
//! (`crates/repo_rules/src/silent.rs`) says what a reason and a refusal are.

use std::process::Command;

use super::*;
use crate::root;

/// `read_declarations` by parsing the whole file, the reading that the tests compare the token reading with. It does
/// not search for findings, and it does not visit an item whose lines hold no `mod` word, since such an item declares
/// no module.
fn read_whole(text: &str) -> Result<Scan, String> {
    let file = parse_source(text)?.file;
    let test = is_test(&file.attrs);
    let mut finder = Finder {
        testing: usize::from(test),
        mod_lines: Some(
            text.split('\n')
                .map(|line| line.contains("mod") || line.contains("include"))
                .collect(),
        ),
        ..Finder::default()
    };
    finder.visit_file(&file);
    refuse_unread(&finder)?;
    Ok(Scan {
        test,
        test_mods: finder.test_mods,
        path_mods: finder.path_mods,
        untested_mods: finder.untested_mods,
        untested_path_mods: finder.untested_path_mods,
        includes: finder.includes,
        ..Scan::default()
    })
}

/// A `Cargo.toml` for the package at the root of a sample, which makes the root's `src/bin`, `examples`, `benches` and
/// `tests` directories targets of Cargo, and its `src/lib.rs` and `src/main.rs` crate roots.
const PACKAGE: &str = "[package]\nname = \"a\"\nversion = \"0.1.0\"\n";

#[test]
fn a_test_module_must_follow_the_names() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(dir.path())).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        path
    };
    write("Cargo.toml", PACKAGE);
    let lib = write(
        "src/lib.rs",
        "#[cfg(test)]\nmod helper;\n#[cfg(test)]\nmod plain;\n#[cfg(test)]\nmod tests;\n",
    );
    let helper_mod = write("src/helper/mod.rs", "fn h() {}\n");
    let helper_more = write("src/helper/more.rs", "fn m() {}\n");
    let plain = write("src/plain.rs", "fn p() {}\n");
    // `src/tests.rs` is named by its pattern, so `sources()` leaves it out: it is declared, but not in `all`.
    write("src/tests.rs", "fn t() {}\n");
    let all = vec![lib, helper_mod.clone(), helper_more.clone(), plain.clone()];
    let scanned = read_scans(&all);
    let entries = test_entries(&scanned);
    // The directory `helper` and the file `plain.rs` follow no name, so their files are all named.
    let found = undeclared_test_modules(&entries, &all);
    assert_eq!(found, vec![helper_mod, helper_more, plain]);
}

/// Each source of the crates takes no failed or missing value for a default without saying why beside the code. The
/// name says only this, because `.config/nightly.toml` names this test, and a renamed test is a new one that the merge
/// check judges by its time. The claim that each test module is a declared test path is checked by
/// `every_test_module_is_a_declared_test_path`.
#[test]
fn no_source_takes_a_failed_or_missing_value_for_a_default_without_saying_why() {
    let found = defaults_without_reason(&root());
    assert!(
        found.is_empty(),
        "{} places take an absence or a failure for a value, or drop an error, with no `// default: <why this \
         value is right>` on the line or in the comment lines directly above it; refuse the case or say why, as \
         principle nothing-passes-for-normal asks:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// Each test module that a crate declares by `#[cfg(test)] mod name;` is named `tests.rs` or lies under a `tests/`
/// directory, and each test module declared with a `#[path]` has its file declared as a test path. Only the sources
/// that `may_declare_test_module` passes are read for it, and of those only the items that hold the word `mod` are
/// parsed. The name says only this claim; the claim about default reasons is checked by its own test.
#[test]
fn every_test_module_is_a_declared_test_path() {
    let failures = test_module_check(&root());
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn the_prefilter_passes_every_form_of_a_declared_test_module() {
    // Each form declares a test module, which `scan` must find, so that the form is a real sample for the prefilter.
    let forms = [
        "#[cfg(test)]\nmod a;\n",
        "#[cfg(test)]\n#[path = \"x.rs\"]\nmod b;\n",
        "#[cfg(\n    test\n)]\nmod c;\n",
        "#[cfg(test)] /* note */ mod d;\n",
        "#[cfg(test)]\n/// A doc comment.\npub(crate) mod e;\n",
        "#[cfg(test)]\nmod /* c /* nested */ */ f /* g */ ;\n",
        "#[cfg(test)]\nmod r#type;\n",
        "#[cfg(test)]\npub(in crate::a) mod h;\n",
        "#[cfg(test)]\npub(super) mod k;\n",
        "#[cfg(test)]\npub(self) mod l;\n",
        "#[cfg(test)]\n#[path = \"../y.rs\"]\n#[allow(dead_code)]\nmod i;\n",
        // A space between `pub` and its visibility, which Rust allows.
        "#[cfg(test)]\npub (crate) mod j;\n",
        // A name that is not ASCII, which Rust allows.
        "#[cfg(test)]\nmod tëst;\n",
        // A module in an inline test module, which has no attribute of its own.
        "#[cfg(test)]\nmod unit {\n    mod more;\n}\n",
    ];
    // Every form the prefilter misses is named in one failure, so one run shows each miss.
    let mut missed = Vec::new();
    for form in forms {
        let one = scan(form).unwrap_or_else(|why| panic!("{form:?}: {why}"));
        assert!(
            !one.test_mods.is_empty() || !one.path_mods.is_empty(),
            "the scan finds no test module in {form:?}, so the sample checks nothing"
        );
        if !may_declare_test_module(form) {
            missed.push(form);
        }
    }
    assert!(
        missed.is_empty(),
        "the prefilter passes over these forms, which declare a test module: {missed:?}"
    );
}

#[test]
fn the_prefilter_passes_every_spelling_of_a_declared_test_module() {
    // A spelling is a list of words, and `NAME` stands for the name. Each variant puts one separator in one gap between
    // two words, with a space in the other gaps, or one separator in every gap. The names are written in several
    // scripts. Each variant declares a test module that `scan` must find, so each is a sample the prefilter must pass.
    let spellings: [&[&str]; 4] = [
        &["#[cfg(test)]", "mod", "NAME", ";"],
        &["#[cfg(test)]", "pub", "(crate)", "mod", "NAME", ";"],
        &["#[cfg(test)]", "pub", "mod", "NAME", ";"],
        &["#[cfg(test)]", "#[path = \"x.rs\"]", "mod", "NAME", ";"],
    ];
    let separators = [" ", "\n", " // a comment\n", " /* nested /* comment */ */ "];
    let names = ["t", "tëst", "测试", "δοκιμή"];
    let join = |words: &[&str], sep: &dyn Fn(usize) -> String| -> String {
        let mut text = String::new();
        for (i, word) in words.iter().enumerate() {
            if i > 0 {
                text.push_str(&sep(i - 1));
            }
            text.push_str(word);
        }
        text
    };
    let mut missed = Vec::new();
    for spelling in spellings {
        for name in names {
            let words: Vec<&str> = spelling
                .iter()
                .map(|word| if *word == "NAME" { name } else { *word })
                .collect();
            let mut variants = vec![join(&words, &|_: usize| " ".to_string())];
            for gap in 0..words.len() - 1 {
                for sep in separators {
                    variants.push(join(&words, &|i: usize| {
                        if i == gap { sep.to_string() } else { " ".to_string() }
                    }));
                }
            }
            for sep in separators {
                variants.push(join(&words, &|_: usize| sep.to_string()));
            }
            for text in variants {
                let one = scan(&text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
                assert!(
                    !one.test_mods.is_empty() || !one.path_mods.is_empty(),
                    "the scan finds no test module in {text:?}, so the sample checks nothing"
                );
                if !may_declare_test_module(&text) {
                    missed.push(text);
                }
            }
        }
    }
    assert!(
        missed.is_empty(),
        "the prefilter passes over these spellings, which declare a test module: {missed:?}"
    );
}

#[test]
fn the_prefilter_passes_over_a_source_that_declares_no_test_module() {
    let forms = [
        "fn f() {}\n",
        "mod plain;\n",
        "pub(crate) mod open;\n",
        // A path module that is not a test module: no `cfg` in it.
        "#[path = \"x.rs\"]\nmod plain;\n",
        // An inline test module has no file to declare; a function is not a module.
        "#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n",
        "#[cfg(test)]\nfn only_a_function() {}\n",
        "#[cfg(test)]\npub (crate) fn only_a_function() {}\n",
    ];
    for form in forms {
        assert!(
            !may_declare_test_module(form),
            "the prefilter passes over {form:?}, which declares no test module"
        );
    }
}

/// The lines (from one) of what has no reason in a source, or the failure to read it.
fn missing(text: &str) -> Vec<usize> {
    scan(text)
        .unwrap_or_else(|why| panic!("{why}"))
        .missing
        .into_iter()
        .map(|(line, _)| line)
        .collect()
}

/// A function of two lines around a statement, the statement being on the second.
fn around(statement: &str) -> String {
    format!("fn f(r: Result<u8, E>, o: Option<u8>) {{\n    {statement}\n}}\n")
}

/// Statements that default or drop an error, each written on one line.
const DEFAULTS: [&str; 29] = [
    "o.unwrap_or(0);",
    "o.unwrap_or_default();",
    "o.unwrap_or_else(|| 0);",
    "o.unwrap_or_else(|| return 0);",
    "o.map_or(false, |v| v > 1);",
    "o.map_or_else(|| 1, |v| v);",
    "r.ok();",
    "let _ = g();",
    "let _: () = g();",
    "match r { Ok(v) => v, Err(_) => 0 };",
    "match r { Ok(v) => v, Err(..) => 0 };",
    "match r { Ok(v) => v, Err(_e) => 0 };",
    "match r { Ok(v) => v, Err(_) => return 0 };",
    "match r { Ok(v) => v, Err(_) => return false };",
    "match r { Ok(v) => v, _ => 0 };",
    "match r { Ok(Err(_)) => 1, _ => 0 };",
    "let Ok(v) = r else { return };",
    "let Ok(v) = r else { return Ok(()) };",
    "<Option<u8>>::unwrap_or(o, 0);",
    "if let Ok(v) = r { use_it(v); }",
    "if let Ok(v) = r { use_it(v); } else { fallback(); }",
    "while let Ok(v) = r { use_it(v); }",
    "if let Err(_) = r { note(); }",
    "format!(\"{}\", o.unwrap_or(0));",
    "format!(\"{}\", o.map_or_else(|| 1, |v| v));",
    "vec![r.ok()];",
    "dbg!({ let _ = g(); });",
    "format!(\"{}\", o.unwrap_or_else(|| 0));",
    "format!(\"{}\", o.unwrap_or_else(|| return 0));",
];

/// Statements that do the same where the failure is refused or no value is given for it.
const REFUSALS: [&str; 15] = [
    "o.unwrap_or_else(|| panic!(\"none\"));",
    "o.unwrap_or_else(|| unreachable!());",
    "o.unwrap_or_else(|| { log(); panic!(\"none\") });",
    "match r { Ok(v) => v, Err(_) => panic!(\"x\") };",
    "match r { Ok(v) => v, Err(_) => return Err(E) };",
    "match r { Ok(v) => v, Err(_) => Err(E::A) };",
    "match r { Ok(v) => v, Err(e) => report(e) };",
    "match r { Ok(v) => v, _ => std::process::exit(1) };",
    "let Ok(v) = r else { panic!(\"x\") };",
    "let Ok(v) = r else { return Err(E) };",
    "if let Ok(v) = r { use_it(v); } else { return Err(E); }",
    "format!(\"{}\", o.unwrap_or_else(|| panic!(\"none\")));",
    "o.ok_or(E);",
    "o.is_some_and(|v| v > 1);",
    "r.unwrap(); r.expect(\"x\");",
];

#[test]
fn each_way_to_default_or_drop_an_error_is_found_where_it_has_no_reason() {
    for statement in DEFAULTS {
        assert_eq!(missing(&around(statement)), vec![2], "{statement}");
    }
}

#[test]
fn each_way_to_default_or_drop_an_error_is_passed_with_its_reason_on_the_line_or_above_it() {
    for statement in DEFAULTS {
        let above = format!("fn f() {{\n    // default: the case is an empty answer\n    {statement}\n}}\n");
        assert_eq!(missing(&above), Vec::<usize>::new(), "above: {statement}");
        let beside = format!("fn f() {{\n    {statement} // default: the case is an empty answer\n}}\n");
        assert_eq!(missing(&beside), Vec::<usize>::new(), "beside: {statement}");
    }
}

#[test]
fn what_refuses_the_failure_or_gives_no_value_for_it_needs_no_reason() {
    for statement in REFUSALS {
        assert_eq!(missing(&around(statement)), Vec::<usize>::new(), "{statement}");
    }
}

#[test]
fn a_reason_must_stand_on_the_line_or_in_the_comment_lines_directly_above_it() {
    let cases: [(&str, &str, bool); 11] = [
        ("// default: none is no count", "", true),
        ("// default: none is no count\n    // and the caller says so", "", true),
        ("// the caller says so\n    // default: none is no count", "", true),
        ("// default: none is no count", "\n", false),
        ("// default: none is no count\n    let a = 1;", "", false),
        ("/// default: none is no count", "", false),
        ("//! default: none is no count", "", false),
        ("// default:", "", false),
        ("// default:   ", "", false),
        ("// the caller says so", "", false),
        ("// Default: none is no count", "", false),
    ];
    for (comment, between, passes) in cases {
        let text = format!("fn f(o: Option<u8>) {{\n    {comment}\n{between}    o.unwrap_or(0);\n}}\n");
        let expected = if passes {
            Vec::new()
        } else {
            vec![text.lines().count() - 1]
        };
        assert_eq!(missing(&text), expected, "{comment:?} then {between:?}");
    }
}

#[test]
fn an_item_marked_as_a_test_is_passed_over_and_one_marked_not_a_test_is_not() {
    let in_test = "#[cfg(test)]\nmod tests {\n    fn t(o: Option<u8>) { o.unwrap_or(0); }\n}\n";
    assert_eq!(missing(in_test), Vec::<usize>::new());
    let a_test = "#[test]\nfn t(o: Option<u8>) {\n    o.unwrap_or(0);\n}\n";
    assert_eq!(missing(a_test), Vec::<usize>::new());
    let a_runtime_test = "#[tokio::test]\nasync fn t(o: Option<u8>) {\n    o.unwrap_or(0);\n}\n";
    assert_eq!(missing(a_runtime_test), Vec::<usize>::new());
    let helper = "struct S;\nimpl S {\n    #[cfg(test)]\n    fn t(o: Option<u8>) { o.unwrap_or(0); }\n}\n";
    assert_eq!(missing(helper), Vec::<usize>::new());
    let not_test = "#[cfg(not(test))]\nfn t(o: Option<u8>) {\n    o.unwrap_or(0);\n}\n";
    assert_eq!(missing(not_test), vec![3]);
}

#[test]
fn a_module_declared_as_a_test_is_named_and_a_source_that_is_a_test_whole_is_said_so() {
    let declared = scan("#[cfg(test)]\nmod tests;\nmod other;\n").unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(declared.test_mods, vec!["tests".to_string()]);
    let whole = scan("#![cfg(test)]\nfn t(o: Option<u8>) { o.unwrap_or(0); }\n").unwrap_or_else(|why| panic!("{why}"));
    assert!(whole.test);
}

#[test]
fn a_source_that_does_not_parse_stops_the_guard_and_is_not_passed_over() {
    let why = scan("fn f( {").expect_err("a source that does not parse");
    assert!(why.contains("line 1"), "{why}");
}

#[test]
#[should_panic(expected = "does not parse")]
fn a_file_of_the_list_that_does_not_parse_is_named_and_stops_the_guard() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let file = dir.path().join("broken.rs");
    std::fs::write(&file, "fn f( {").unwrap_or_else(|e| panic!("{e}"));
    unreasoned(dir.path(), &[file], &[]);
}

#[test]
#[should_panic(expected = "no-such-source.rs")]
fn a_file_of_the_list_that_cannot_be_read_is_named_and_stops_the_guard() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    unreasoned(dir.path(), &[dir.path().join("no-such-source.rs")], &[]);
}

/// What `read` panics with, as text.
fn panic_message<T>(read: impl FnOnce() -> T) -> String {
    let panic = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)) {
        Ok(_) => panic!("the read did not stop the guard"),
        Err(panic) => panic,
    };
    match panic.downcast::<String>() {
        Ok(message) => *message,
        Err(_) => panic!("the guard stopped with a message that is no text"),
    }
}

#[test]
fn every_file_of_the_list_that_cannot_be_read_or_does_not_parse_is_named_in_one_stop() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        path
    };
    let broken = write("broken.rs", "fn f( {");
    let fine = write("fine.rs", "fn g() {}\n");
    let gone = dir.path().join("gone.rs");
    let also_broken = write("also_broken.rs", "struct S {");
    let files = [broken.clone(), fine, gone.clone(), also_broken.clone()];
    // The stop names each of the three files that fail, one to a line, in the order of the list, and not the file that
    // reads; the same by each of the two readings that share the threads.
    let named = [broken, gone, also_broken];
    for message in [
        panic_message(|| read_scans(&files)),
        panic_message(|| read_passing(&files, |_| true)),
    ] {
        let lines: Vec<&str> = message.lines().collect();
        assert_eq!(lines.len(), named.len(), "{message}");
        for (line, path) in lines.iter().zip(&named) {
            assert!(
                line.starts_with(&format!("{}: ", path.display())),
                "{line} does not name {}",
                path.display()
            );
        }
    }
}

#[test]
fn the_scans_come_back_in_the_order_of_the_files_whatever_their_sizes() {
    // Three sources of growing size with a place that needs a reason each, on lines that differ, listed with the
    // largest last: a reading that gives its results in the order the sources were taken (the largest first) or
    // finished gives the three in another order.
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let place = "fn f(o: Option<u8>) -> u8 { o.unwrap_or(0) }\n";
    let write = |name: &str, padding: usize| {
        let path = dir.path().join(name);
        let text = format!("{}{place}", "// padding\n".repeat(padding));
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        path
    };
    let files = [write("small.rs", 0), write("middle.rs", 3), write("large.rs", 400)];
    let scanned = read_scans(&files);
    let seen: Vec<(&PathBuf, Vec<usize>)> = (scanned.iter())
        .map(|(path, one)| (*path, one.missing.iter().map(|(line, _)| *line).collect()))
        .collect();
    assert_eq!(
        seen,
        vec![(&files[0], vec![1]), (&files[1], vec![4]), (&files[2], vec![401])]
    );
}

#[test]
#[should_panic(expected = "wf-agents.toml")]
fn a_declaration_that_cannot_be_read_stops_the_guard() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    sources(dir.path());
}

#[test]
#[should_panic(expected = "wf-agents.toml: it has no `[tests]` with `paths`")]
fn a_declaration_with_no_tests_stops_the_guard() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(dir.path().join("wf-agents.toml"), "[ci]\nx = 1\n").unwrap_or_else(|e| panic!("{e}"));
    sources(dir.path());
}

#[test]
fn a_module_declared_as_a_test_leaves_its_file_and_the_files_under_it_out() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let bare = "fn f(o: Option<u8>) {\n    o.unwrap_or(0);\n}\n";
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(dir.path())).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        path
    };
    // The crate root is `src/lib.rs` of the package at the root; a `lib.rs` elsewhere is not one.
    write("Cargo.toml", PACKAGE);
    let lib = write("src/lib.rs", "#[cfg(test)]\nmod tests;\nmod kept;\n");
    let tests = write("src/tests.rs", bare);
    let kept = write("src/kept.rs", bare);
    let found = unreasoned(dir.path(), &[lib, tests, kept], &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("src/kept.rs:2:"), "{found:?}");
}

#[test]
fn a_lib_rs_or_main_rs_is_a_crate_root_only_beside_its_package() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    // Here `src/x` is a module named `src` in no package, so its `lib.rs` and `main.rs` are ordinary modules.
    let lib = dir.path().join("src/x/src/lib.rs");
    let main = dir.path().join("src/x/src/main.rs");
    assert!(!mod_rs(&lib), "{}", lib.display());
    assert!(!mod_rs(&main), "{}", main.display());
    std::fs::create_dir_all(dir.path().join("src/x")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(dir.path().join("src/x/Cargo.toml"), PACKAGE).unwrap_or_else(|e| panic!("{e}"));
    assert!(mod_rs(&lib), "{}", lib.display());
    assert!(mod_rs(&main), "{}", main.display());
}

#[test]
fn a_pathspec_of_the_declaration_is_turned_into_the_one_that_leaves_it_out() {
    assert_eq!(
        excluding(":(glob)crates/**/tests/**"),
        ":(exclude,glob)crates/**/tests/**"
    );
    assert_eq!(excluding("crates/a/tests.rs"), ":(exclude)crates/a/tests.rs");
}

#[test]
fn the_declaration_gives_the_paths_of_the_tests_or_says_why_it_cannot() {
    let paths = declared_tests("[tests]\npaths = [\":(glob)a/**\", \"b\"]\n").unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(paths, vec![":(glob)a/**".to_string(), "b".to_string()]);
    for (declaration, why) in [
        ("[ci]\nx = 1\n", "no `[tests]`"),
        ("[tests]\nexpected = []\n", "no `[tests]`"),
        ("[tests]\npaths = []\n", "empty"),
        ("[tests]\npaths = [1]\n", "not a text"),
        ("[tests\n", "does not parse"),
    ] {
        let said = declared_tests(declaration).expect_err(declaration);
        assert!(said.contains(why), "{declaration:?}: {said}");
    }
}

#[test]
#[should_panic(expected = "lists no source")]
fn a_list_of_sources_that_is_empty_stops_the_guard_and_is_not_taken_as_clean() {
    tracked(
        &root(),
        &[":(glob)crates/**/no-such-source-of-any-crate.rs".to_string()],
    );
}

#[test]
#[should_panic(expected = "git ls-files failed")]
fn a_listing_that_git_cannot_make_stops_the_guard() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    tracked(dir.path(), &[":(glob)**/*.rs".to_string()]);
}

#[test]
fn a_pattern_names_tests_by_its_last_part_only() {
    for spec in [
        ":(glob)crates/**/tests.rs",
        "crates/a/tests.rs",
        ":(glob)crates/**/tests/**",
    ] {
        assert!(names_tests(spec), "{spec} names no tests");
    }
    for spec in [":(glob)crates/**/latests.rs", ":(glob)crates/**/latests/**"] {
        assert!(!names_tests(spec), "{spec} names tests");
    }
}

#[test]
#[should_panic(expected = "no pathspec")]
fn a_listing_with_no_pathspec_stops_the_guard_instead_of_listing_every_file() {
    // The pathspecs are git's own, so the listing is made by git: a repository with one tracked file, which an empty
    // pathspec would list.
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .output()
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q"]);
    std::fs::write(dir.path().join("a.rs"), "fn a() {}\n").unwrap_or_else(|e| panic!("{e}"));
    git(&["add", "a.rs"]);
    tracked(dir.path(), &[]);
}

#[test]
fn a_test_module_declared_with_a_path_is_named_so_the_check_stops_on_it() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.path().join("src/lib.rs");
    std::fs::create_dir_all(lib.parent().unwrap_or(dir.path())).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(
        &lib,
        "#[cfg(test)]\n#[path = \"../elsewhere/moved.rs\"]\nmod moved;\n#[path = \"plain.rs\"]\nmod plain;\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let scanned = read_scans(std::slice::from_ref(&lib));
    let found = path_test_modules(dir.path(), &scanned, &[]);
    assert_eq!(found, vec!["src/lib.rs: `moved`".to_string()]);
    // The path is `../elsewhere/moved.rs` from `src/`, that is `elsewhere/moved.rs` under the root: listing that file
    // exempts the module, and the plain `#[path]` module that is not a test is never named.
    let declared = [dir.path().join("elsewhere/moved.rs")];
    let found = path_test_modules(dir.path(), &scanned, &declared);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_declared_file_of_a_path_module_is_exempt_whichever_way_the_root_is_spelled() {
    // The guard's root is two directories up from the crate, so its paths carry `..`. The declared file and the file a
    // `#[path]` names must match with either spelling, so the root here is `sub/..`.
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    std::fs::create_dir_all(dir.path().join("sub")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::create_dir_all(dir.path().join("src")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(
        dir.path().join("src/lib.rs"),
        "#[cfg(test)]\n#[path = \"../elsewhere/moved.rs\"]\nmod moved;\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let root = dir.path().join("sub").join("..");
    let lib = root.join("src/lib.rs");
    let scanned = read_scans(std::slice::from_ref(&lib));
    let declared = [root.join("elsewhere/moved.rs")];
    let found = path_test_modules(&root, &scanned, &declared);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_path_attribute_without_a_text_names_its_module() {
    // A value that is not a text (`concat!`) or no value at all gives no file the guard can list, so the module is
    // named; passing it over would let a wrong change go through unseen.
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.path().join("src/lib.rs");
    std::fs::create_dir_all(lib.parent().unwrap_or(dir.path())).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(
        &lib,
        "#[cfg(test)]\n#[path = concat!(\"..\", \"/x.rs\")]\nmod built;\n#[cfg(test)]\n#[path]\nmod bare;\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let scanned = read_scans(std::slice::from_ref(&lib));
    let found = path_test_modules(dir.path(), &scanned, &[]);
    assert_eq!(
        found,
        vec!["src/lib.rs: `built`".to_string(), "src/lib.rs: `bare`".to_string()]
    );
}

#[test]
fn a_path_in_an_inline_module_is_taken_from_the_inline_modules_directory() {
    // The Rust reference: a `#[path]` in an inline module of a mod-rs file (`lib.rs`, `main.rs`, `mod.rs`) is taken
    // from the file's directory with the inline module as a directory; in another file (`foo.rs`) from `foo/`, with it.
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(dir.path())).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        path
    };
    write("Cargo.toml", PACKAGE);
    let text = "mod outer {\n    #[cfg(test)]\n    #[path = \"x.rs\"]\n    mod m;\n}\n";
    let lib = write("src/lib.rs", text);
    let foo = write("src/foo.rs", text);
    let root = dir.path();
    let files = [lib, foo];
    let scanned = read_scans(&files);
    let declared = [root.join("src/outer/x.rs"), root.join("src/foo/outer/x.rs")];
    let found = path_test_modules(root, &scanned, &declared);
    assert!(found.is_empty(), "{found:?}");
    // Listing the file that the attribute does not name, `src/x.rs`, leaves both modules named.
    let found = path_test_modules(root, &scanned, &[root.join("src/x.rs")]);
    assert_eq!(
        found,
        vec!["src/lib.rs: `outer/m`".to_string(), "src/foo.rs: `outer/m`".to_string()]
    );
}

#[test]
fn a_path_outside_an_inline_module_is_taken_from_the_files_directory_in_any_file() {
    // The Rust reference: a `#[path]` on a module that is not inside an inline module is relative to the directory of
    // the source file, whatever the kind of file. In `foo.rs` it names `src/x.rs`, not `src/foo/x.rs`.
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let foo = dir.path().join("src/foo.rs");
    std::fs::create_dir_all(foo.parent().unwrap_or(dir.path())).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(&foo, "#[cfg(test)]\n#[path = \"x.rs\"]\nmod m;\n").unwrap_or_else(|e| panic!("{e}"));
    let scanned = read_scans(std::slice::from_ref(&foo));
    let found = path_test_modules(dir.path(), &scanned, &[dir.path().join("src/x.rs")]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn the_sources_the_guard_reads_are_the_crates_less_what_the_declaration_names_as_tests() {
    let root = root();
    let files = sources(&root);
    let relative: Vec<String> = (files.iter())
        .map(|p| p.strip_prefix(&root).unwrap_or(p).display().to_string())
        .collect();
    // The build code is read: it is not a test, and the tests of the crates hold it through a shim under a test path.
    for read in [
        "crates/wf-agents/src/main.rs",
        "crates/wf-agents/build.rs",
        "crates/page/build_support/tree.rs",
        "crates/wf-agents/build_support/commit.rs",
        "crates/store/build_support/migrations.rs",
        "crates/carry/src/host.rs",
        // The guards' own code is read as any code is: a change that only tests may make cannot reach it.
        "crates/repo_rules/src/silent.rs",
        "crates/repo_rules/src/names.rs",
        "crates/repo_rules/src/third_party.rs",
        "crates/repo_rules/src/test_programs.rs",
        "crates/repo_rules/src/file_names.rs",
    ] {
        assert!(relative.iter().any(|p| p == read), "{read} is not read by the guard");
    }
    // Test files are not read: the test modules moved under a `tests/` directory, and the files a pattern names. A file
    // outside the crates is not read at all.
    for left_out in [
        "crates/wf-agents/src/tests/names.rs",
        "crates/repo_rules/src/silent/tests.rs",
        "crates/repo_rules/src/names/tests.rs",
        "crates/repo_rules/src/third_party/tests.rs",
        "crates/repo_rules/src/test_programs/tests.rs",
        "crates/repo_rules/src/file_names/tests.rs",
        "crates/carry/src/host/tests/fake.rs",
        "crates/wf-agents/tests/all/check.rs",
        "crates/carry/src/host/github/tests.rs",
        "research/system-read-measured/system_read.rs",
    ] {
        assert!(
            !relative.iter().any(|p| p == left_out),
            "{left_out} is read by the guard"
        );
    }
}

/// Rust takes the Unicode white space of `Pattern_White_Space` as white space between tokens (the Rust reference,
/// "Whitespace"): a vertical tab, a next line, the two bidi marks and the two line separators. The prefilter must
/// pass a declaration with one of these before the module, or after `mod`, so each is a form in the sample below.
#[test]
fn the_prefilter_passes_the_white_space_that_rust_allows_before_a_module() {
    let forms = [
        "#[cfg(test)]\u{000B}mod vertical;\n",
        "#[cfg(test)]\u{0085}mod next_line;\n",
        "#[cfg(test)]\u{200E}mod left_to_right;\n",
        "#[cfg(test)]\u{2028}mod line_separator;\n",
        "#[cfg(test)]\u{2029}mod paragraph_separator;\n",
        "#[cfg(test)]\nmod\u{2028}after_mod;\n",
    ];
    let mut failures = Vec::new();
    for form in forms {
        match scan(form) {
            Ok(one) if one.test_mods.is_empty() => {
                failures.push(format!(
                    "the scan finds no test module in {form:?}, so the sample checks nothing"
                ));
            }
            Ok(_) if !may_declare_test_module(form) => {
                failures.push(format!(
                    "the prefilter passes over {form:?}, which declares a test module"
                ));
            }
            Ok(_) => {}
            Err(why) => failures.push(format!("the scan does not parse {form:?}: {why}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `cfg` on an inline module applies to everything in it (the Rust reference, "Conditional compilation"), so `helpers`
/// and `more` exist only in test builds. Each is a test module: `helpers` is declared `#[cfg(test)]` itself, and `more`
/// is test-only by its parent. The guard records the `#[cfg(test)] mod name;` declarations, so both must be recorded.
#[test]
fn a_module_inside_an_inline_test_module_is_a_test_module() {
    let text = "#[cfg(test)]\nmod unit {\n    #[cfg(test)]\n    mod helpers;\n    mod more;\n}\n";
    let one = scan(text).unwrap_or_else(|why| panic!("{why}"));
    assert!(
        one.test_mods.iter().any(|m| m == "unit/helpers"),
        "the `#[cfg(test)]` module in an inline test module is not recorded: {:?}",
        one.test_mods
    );
    assert!(
        one.test_mods.iter().any(|m| m == "unit/more"),
        "a module in an inline test module, which exists only in test builds, is not recorded: {:?}",
        one.test_mods
    );
}

/// Rust takes the directory of a module's own file from that file: a crate root and a `mod.rs` hold their modules
/// beside them, and any other file holds them in a directory of its own name (the Rust reference, "Module source
/// filenames"). A `lib.rs` outside `src`, and a file of `examples` inside `src` (which Cargo does not build as a
/// target), are not roots, so the guard takes them for the second kind.
#[test]
fn a_file_that_is_not_a_crate_root_or_mod_rs_holds_its_modules_in_a_directory_of_its_name() {
    for (file, expected) in [
        ("crates/a/src/net/lib.rs", "crates/a/src/net/lib/t.rs"),
        ("crates/a/src/examples/foo.rs", "crates/a/src/examples/foo/t.rs"),
    ] {
        let path = PathBuf::from(file);
        let one = Scan {
            test_mods: vec!["t".to_string()],
            ..Scan::default()
        };
        let scanned = vec![(&path, one)];
        let entries = test_entries(&scanned);
        assert!(
            entries.contains(&PathBuf::from(expected)),
            "{file}: the test module's file is {expected}, but the entries are {entries:?}"
        );
    }
    let got = path_base(Path::new("crates/a/src/net/lib.rs"), "inner/x", false);
    assert_eq!(
        got,
        PathBuf::from("crates/a/src/net/lib/inner"),
        "a `#[path]` in an inline module of `net/lib.rs`"
    );
}

/// Control for the files that are roots, which the rule must keep as roots: `src/lib.rs`, a file of `src/bin`, a
/// `main.rs` in a directory of a target, a file of `examples` beside `src`, and a `mod.rs`. Each holds its modules
/// beside it. The package `crates/a` has its `Cargo.toml` beside it, which makes its targets.
#[test]
fn a_crate_root_and_a_mod_rs_hold_their_modules_beside_them() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let package = dir.path().join("crates/a");
    std::fs::create_dir_all(&package).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(
        package.join("Cargo.toml"),
        "[package]\nname = \"a\"\nversion = \"0.1.0\"\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mut failures = Vec::new();
    for (file, expected) in [
        ("crates/a/src/lib.rs", "crates/a/src/t.rs"),
        ("crates/a/src/bin/tool.rs", "crates/a/src/bin/t.rs"),
        ("crates/a/src/bin/tool/main.rs", "crates/a/src/bin/tool/t.rs"),
        ("crates/a/examples/foo.rs", "crates/a/examples/t.rs"),
        ("crates/a/src/net/mod.rs", "crates/a/src/net/t.rs"),
    ] {
        let path = dir.path().join(file);
        let one = Scan {
            test_mods: vec!["t".to_string()],
            ..Scan::default()
        };
        let scanned = vec![(&path, one)];
        let entries = test_entries(&scanned);
        let expected = dir.path().join(expected);
        if !entries.contains(&expected) {
            failures.push(format!(
                "{file}: the test module's file is {}, but the entries are {entries:?}",
                expected.display()
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Control for the same mapping on a file that is not a crate root: `outer` is a plain inline module, so `x` lies under
/// `foo/outer/` for the file `foo.rs` (the Rust reference, "Module source filenames").
#[test]
fn a_test_module_inside_a_plain_inline_module_lies_under_that_module() {
    let path = PathBuf::from("crates/a/src/foo.rs");
    let one = Scan {
        test_mods: vec!["outer/x".to_string()],
        ..Scan::default()
    };
    let scanned = vec![(&path, one)];
    let entries = test_entries(&scanned);
    assert!(
        entries.contains(&PathBuf::from("crates/a/src/foo/outer/x.rs")),
        "the entries are {entries:?}"
    );
}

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
    let found = unreasoned(dir.path(), &files, &[]);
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
    assert_eq!(unreasoned(dir.path(), &files, &[]), Vec::<String>::new());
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
    let found = unreasoned(dir.path(), &files, &[]);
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
    let found = unreasoned(dir.path(), &files, &[]);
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
    let found = unreasoned(dir.path(), &files, &[]);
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
    let found = unreasoned(dir.path(), &files, &[]);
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
    let found = unreasoned(dir.path(), &files, &[]);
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
        "include!(\"k.rs\");",
        "#[cfg(test)] include!(\"l.rs\");",
        "include!(concat!(env!(\"OUT_DIR\"), \"/m.rs\"));",
        "#[cfg(test)] #[cfg_attr(test, allow(dead_code))] mod n;",
        "#[cfg_attr(test, path = \"o.rs\")] mod o;",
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
            (Ok(a), Ok(b)) => {
                a.test == b.test
                    && a.test_mods == b.test_mods
                    && a.path_mods == b.path_mods
                    && a.untested_mods == b.untested_mods
                    && a.untested_path_mods == b.untested_path_mods
                    && a.includes == b.includes
            }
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
    unreasoned(dir.path(), &paths, &[]);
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

/// A git repository in a temporary directory, with a declaration of the test paths and a package `crates/a`, the files
/// written and added; the directory.
fn repository(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let declaration = "[tests]\npaths = [\":(glob)crates/**/tests.rs\", \":(glob)crates/**/tests/**\"]\n";
    // `crates/a/tests/all.rs` is a test path, which the check lists a declared test path by.
    let base = [
        ("wf-agents.toml", declaration),
        ("crates/a/Cargo.toml", PACKAGE),
        ("crates/a/tests/all.rs", "fn t() {}\n"),
    ];
    for (name, text) in base.into_iter().chain(files.iter().copied()) {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(dir.path())).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
    }
    for args in [&["init", "-q"][..], &["add", "-A"]] {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .status()
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        assert!(status.success(), "git {args:?} failed");
    }
    dir
}

/// The files the check of test modules names as test modules that follow neither name, from `crates/a`'s root.
fn named_by_the_check(files: &[(&str, &str)]) -> String {
    let dir = repository(files);
    test_module_check(dir.path()).join("\n")
}

#[test]
fn a_module_declared_in_an_included_file_lies_beside_the_included_file() {
    // rustc's `expand_include` takes `mod t;` in an included file from the included file's directory, as a `mod.rs`'s:
    // `src/gen/t.rs`, not `src/gen/inc/t.rs`. The includer holds nothing but the `include!`, with no `test` and no `mod`
    // in it, so the prefilter would pass over it alone.
    let named = named_by_the_check(&[
        ("crates/a/src/lib.rs", "include!(\"gen/inc.rs\");\n"),
        ("crates/a/src/gen/inc.rs", "#[cfg(test)]\nmod t;\n"),
        ("crates/a/src/gen/t.rs", "fn p() {}\n"),
        ("crates/a/src/gen/inc/t.rs", "fn q() {}\n"),
    ]);
    assert!(named.contains("crates/a/src/gen/t.rs"), "{named}");
    assert!(!named.contains("inc/t.rs"), "{named}");
}

#[test]
fn a_plain_module_of_a_file_a_test_path_includes_is_a_test_module() {
    let named = named_by_the_check(&[
        ("crates/a/src/lib.rs", "fn f() {}\n"),
        ("crates/a/src/tests.rs", "include!(\"gen/inc.rs\");\n"),
        ("crates/a/src/gen/inc.rs", "mod t;\n"),
        ("crates/a/src/gen/t.rs", "fn p() {}\n"),
    ]);
    assert!(named.contains("crates/a/src/gen/t.rs"), "{named}");
}

#[test]
fn a_plain_module_of_a_file_a_test_item_includes_is_a_test_module() {
    for lib in [
        "#[cfg(test)]\nmod unit {\n    include!(\"inc.rs\");\n}\n",
        "#[cfg(test)]\ninclude!(\"inc.rs\");\n",
        "#[cfg(test)]\nfn f() {\n    include!(\"inc.rs\");\n}\n",
    ] {
        let named = named_by_the_check(&[
            ("crates/a/src/lib.rs", lib),
            ("crates/a/src/inc.rs", "mod t;\n"),
            ("crates/a/src/t.rs", "fn p() {}\n"),
        ]);
        assert!(named.contains("crates/a/src/t.rs"), "{lib:?}: {named}");
    }
}

#[test]
fn a_plain_module_of_a_file_a_test_that_is_a_whole_includes_is_a_test_module() {
    let named = named_by_the_check(&[
        ("crates/a/src/lib.rs", "#![cfg(test)]\ninclude!(\"inc.rs\");\n"),
        ("crates/a/src/inc.rs", "mod t;\n"),
        ("crates/a/src/t.rs", "fn p() {}\n"),
    ]);
    assert!(named.contains("crates/a/src/t.rs"), "{named}");
}

#[test]
fn a_file_included_from_a_test_file_includes_its_own_files_as_test_files() {
    let named = named_by_the_check(&[
        ("crates/a/src/lib.rs", "fn f() {}\n"),
        ("crates/a/src/tests.rs", "include!(\"one.rs\");\n"),
        ("crates/a/src/one.rs", "include!(\"two.rs\");\n"),
        ("crates/a/src/two.rs", "mod t;\n"),
        ("crates/a/src/t.rs", "fn p() {}\n"),
    ]);
    assert!(named.contains("crates/a/src/t.rs"), "{named}");
}

#[test]
fn a_plain_module_of_a_file_no_test_context_includes_is_no_test_module() {
    // The second spelling holds the word `test`, which the text prefilter passes, so there only the includer decides.
    for included in ["mod t;\n", "// test\nmod t;\n"] {
        let named = named_by_the_check(&[
            ("crates/a/src/lib.rs", "include!(\"inc.rs\");\n"),
            ("crates/a/src/inc.rs", included),
            ("crates/a/src/t.rs", "fn p() {}\n"),
        ]);
        assert_eq!(named, "", "{included:?}");
    }
}

#[test]
fn a_file_a_test_path_includes_is_still_read_for_defaults_without_a_reason() {
    // `build_support` files are included by tests and built outside them. Where the includer is a test, the file's
    // `mod`s are test modules, but the file itself is code.
    let dir = repository(&[
        ("crates/a/src/lib.rs", "fn f() {}\n"),
        ("crates/a/src/tests.rs", "include!(\"gen/inc.rs\");\n"),
        ("crates/a/src/gen/inc.rs", BARE),
    ]);
    let found = defaults_without_reason(dir.path());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("crates/a/src/gen/inc.rs:2:"), "{found:?}");
}

#[test]
fn the_modules_of_a_file_a_test_path_includes_are_exempt_from_the_default_check_as_test_files() {
    // `t.rs` is a test module of the included file, so the default check leaves it out, as it does any test module.
    let dir = repository(&[
        ("crates/a/src/lib.rs", "fn f() {}\n"),
        ("crates/a/src/tests.rs", "include!(\"gen/inc.rs\");\n"),
        ("crates/a/src/gen/inc.rs", "mod t;\n"),
        ("crates/a/src/gen/t.rs", BARE),
    ]);
    assert_eq!(defaults_without_reason(dir.path()), Vec::<String>::new());
}

#[test]
fn the_default_check_leaves_out_the_test_module_beside_an_included_file_and_reads_the_one_under_its_name() {
    // `lib.rs` holds nothing but the `include!`. rustc takes `mod t;` of `gen/inc.rs` from `gen/`, as a `mod.rs`'s, so
    // `gen/t.rs` is the test module and `gen/inc/t.rs` is code.
    let dir = repository(&[
        ("crates/a/src/lib.rs", "include!(\"gen/inc.rs\");\n"),
        ("crates/a/src/gen/inc.rs", "#[cfg(test)]\nmod t;\n"),
        ("crates/a/src/gen/t.rs", BARE),
        ("crates/a/src/gen/inc/t.rs", BARE),
    ]);
    let found = defaults_without_reason(dir.path());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("crates/a/src/gen/inc/t.rs:2:"), "{found:?}");
}

#[test]
#[should_panic(expected = "crates/a/src/lib.rs: `include!(\"missing.rs\")` brings in a file that is no Rust source")]
fn an_include_of_a_file_the_guard_does_not_read_stops_the_guard_and_names_its_file() {
    let dir = repository(&[("crates/a/src/lib.rs", "include!(\"missing.rs\");\n")]);
    test_module_check(dir.path());
}

#[test]
#[should_panic(expected = "brings in a file that is no Rust source")]
fn an_include_of_a_file_outside_the_crates_stops_the_default_check_too() {
    let dir = repository(&[
        ("crates/a/src/lib.rs", "include!(\"../../../outside.rs\");\n"),
        ("outside.rs", "fn p() {}\n"),
    ]);
    defaults_without_reason(dir.path());
}

#[test]
fn an_include_whose_path_is_no_string_literal_is_unreadable() {
    for text in [
        "include!(PATH);\n",
        "include!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/x.rs\"));\n",
        "include!(concat!(\"a\", \"b\"));\n",
        "include!(concat!(env!(\"OUT_DIR\"), PATH));\n",
        "include!(concat!(env!(\"OTHER\"), \"/x.rs\"));\n",
    ] {
        let why = read_declarations(text).expect_err(text);
        assert!(
            why.contains("an `include!` in a macro or in code the parser keeps as tokens"),
            "{text:?}: {why}"
        );
    }
}

#[test]
#[should_panic(expected = "src/lib.rs: an `include!` in a macro or in code the parser keeps as tokens")]
fn an_include_whose_path_is_no_string_literal_stops_the_guard_and_names_its_file() {
    let (dir, paths) = written(&[("src/lib.rs", "include!(PATH);\n")]);
    test_module_failures(dir.path(), &paths, &paths, &[]);
}

#[test]
fn an_include_of_a_file_a_build_script_writes_is_no_file_of_the_repository() {
    let lib = "include!(concat!(env!(\"OUT_DIR\"), \"/page.rs\"));\ninclude!(concat!(env!(\"OUT_DIR\"), \"/a\", \"/b.rs\"));\n";
    let (dir, paths) = written(&[("src/lib.rs", lib)]);
    assert_eq!(
        test_module_failures(dir.path(), &paths, &paths, &[]),
        Vec::<String>::new()
    );
}

#[test]
fn an_include_in_the_tokens_of_a_macro_stops_the_guard() {
    for text in [
        "macro_rules! m {\n    () => {\n        include!(\"a.rs\");\n    };\n}\n",
        "cfg_if! {\n    if #[cfg(test)] {\n        include!(\"a.rs\");\n    }\n}\n",
        "cfg_if! {\n    if #[cfg(test)] {\n        include ! (\"a.rs\");\n    }\n}\n",
    ] {
        let why = read_declarations(text).expect_err("an include in unread tokens");
        assert!(why.contains("an `include!` in a macro"), "{why}");
        let why = scan(text).expect_err("an include in unread tokens");
        assert!(why.contains("an `include!` in a macro"), "{why}");
    }
}

#[test]
fn an_include_is_read_where_it_stands_among_the_arguments_of_a_macro() {
    let one = read_declarations("fn f() { let v = vec![include!(\"a.rs\")]; }\n").unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(one.includes, [("a.rs".to_string(), false)]);
}

#[test]
fn a_cfg_attr_that_gives_a_path_a_cfg_or_a_cfg_attr_stops_the_guard() {
    for text in [
        "#[cfg_attr(test, path = \"x.rs\")]\nmod m;\n",
        "#[cfg_attr(feature = \"x\", path = \"y.rs\")]\nmod m;\n",
        "#[cfg_attr(test, allow(dead_code), path = \"x.rs\")]\nmod m;\n",
        "#[cfg_attr(test, cfg(unix))]\nmod m;\n",
        "#[cfg_attr(test, cfg_attr(unix, path = \"x.rs\"))]\nmod m;\n",
        "#[cfg_attr(test, path = \"x.rs\")]\nfn f() {}\n",
        "fn f() {\n    #[cfg_attr(test, cfg(unix))]\n    let a = 1;\n}\n",
        "m! { #[cfg_attr(test, path = \"x.rs\")] mod m; }\n",
    ] {
        let why = read_declarations(text).expect_err(text);
        assert!(why.contains("a `cfg_attr` gives"), "{text:?}: {why}");
        let why = scan(text).expect_err(text);
        assert!(why.contains("a `cfg_attr` gives"), "{text:?}: {why}");
    }
}

#[test]
fn a_cfg_attr_that_gives_neither_is_read_as_any_attribute() {
    for text in [
        "#[cfg_attr(test, allow(dead_code))]\nmod m;\n",
        "#[cfg_attr(test, derive(Debug), allow(dead_code))]\nstruct S;\n",
        "#![cfg_attr(test, allow(clippy::disallowed_methods, reason = \"a reason\"))]\nfn f() {}\n",
        "#[cfg_attr(feature = \"x\", doc = \"text\")]\nfn f() {}\n",
    ] {
        read_declarations(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
        scan(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
    }
}

#[test]
#[should_panic(expected = "src/lib.rs: a `cfg_attr` gives `path`")]
fn a_path_given_by_cfg_attr_stops_the_check_of_test_modules_and_names_its_file() {
    // No `test` in the source: the prefilter must pass a `cfg_attr` that stands before a `mod name;`.
    let lib = "#[cfg_attr(feature = \"x\", path = \"y.rs\")]\nmod m;\n";
    let (dir, paths) = written(&[("src/lib.rs", lib), ("src/y.rs", BARE), ("src/m.rs", BARE)]);
    test_module_failures(dir.path(), &paths, &paths, &[]);
}

#[test]
#[should_panic(expected = "src/lib.rs: a `mod` in a macro or in code the parser keeps as tokens cannot be read")]
fn a_module_a_macro_declares_by_a_name_it_is_given_stops_the_check_of_test_modules() {
    let lib = "#[cfg(test)]\nmacro_rules! m {\n    ($n:ident) => {\n        mod $n;\n    };\n}\n";
    let (dir, paths) = written(&[("src/lib.rs", lib)]);
    test_module_failures(dir.path(), &paths, &paths, &[]);
}

#[test]
fn the_prefilter_passes_a_module_a_macro_names_by_a_variable_and_a_cfg_attr_before_a_module() {
    for text in [
        "#[cfg(test)]\nmacro_rules! m { ($n:ident) => { mod $n; } }\n",
        "#[cfg_attr(feature = \"x\", path = \"y.rs\")]\nmod m;\n",
    ] {
        assert!(may_declare_test_module(text), "{text:?}");
    }
}

#[test]
fn the_prefilter_of_includes_passes_each_spelling_of_the_call_and_no_other_word() {
    for text in [
        "include!(\"a.rs\");",
        "include !(\"a.rs\");",
        "include/* c */!(\"a.rs\");",
        "include\n// c\n!(\"a.rs\");",
        "core::include!(\"a.rs\");",
        "fn f() { let v = vec![include!(\"a.rs\")]; }",
    ] {
        assert!(calls_include(text), "{text:?}");
        let one = read_declarations(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
        assert!(
            !one.includes.is_empty(),
            "the reading finds no include in {text:?}, so the sample checks nothing"
        );
    }
    for text in [
        "include_str!(\"a.txt\");",
        "include_bytes!(\"a.bin\");",
        "// the sources include a file\nfn f() {}",
        "fn include() {}",
    ] {
        assert!(!calls_include(text), "{text:?}");
    }
}

// Tests of the adversarial testing of the one reader of module declarations (`include!`, `cfg_attr`, the word
// `include` in a macro). Each takes its verdict from the Rust Reference (macro invocation is a path, a `!` and a token
// tree, so an identifier alone calls nothing; string literals and doc comments are no attributes) and from rustc's
// `expand_include`, which takes the modules of an included file from the included file's directory.

#[test]
fn a_file_a_test_and_a_non_test_context_both_include_holds_code_modules() {
    // The file is built outside tests too, so the plain `mod x;` in it is code: `x.rs` is read by the default check
    // and needs no test name. The second spelling holds the word `test`, which the text prefilter passes.
    for included in ["mod x;\n", "// test\nmod x;\n"] {
        let files = [
            ("crates/a/src/lib.rs", "include!(\"gen/inc.rs\");\n"),
            ("crates/a/src/tests.rs", "include!(\"gen/inc.rs\");\n"),
            ("crates/a/src/gen/inc.rs", included),
            ("crates/a/src/gen/x.rs", BARE),
        ];
        assert_eq!(named_by_the_check(&files), "", "{included:?}");
        let dir = repository(&files);
        let found = defaults_without_reason(dir.path());
        assert_eq!(found.len(), 1, "{included:?}: {found:?}");
        assert!(
            found[0].starts_with("crates/a/src/gen/x.rs:2:"),
            "{included:?}: {found:?}"
        );
    }
}

#[test]
fn an_identifier_named_include_in_a_macro_is_no_include_call() {
    // The Rust Reference: a macro invocation is `SimplePath ! DelimTokenTree`, so a field, a variable or a metavariable
    // named `include` brings no file in. The first two macros do not parse as lists of expressions, so the guard reads
    // their tokens.
    let mut refused = Vec::new();
    for text in [
        "fn f(p: P) -> bool {\n    matches!(p, P { include: true } | Q if ok)\n}\n",
        "macro_rules! m {\n    ($include:ident) => {\n        $include\n    };\n}\n",
        "fn f() {\n    let v = vec![include; 3];\n}\n",
    ] {
        for (reading, got) in [("scan", scan(text)), ("read_declarations", read_declarations(text))] {
            if let Err(why) = got {
                refused.push(format!("{reading} of {text:?}: {why}"));
            }
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

#[test]
fn a_cfg_attr_written_in_a_string_or_a_doc_comment_is_no_attribute() {
    // The Rust Reference: the text of a string literal and of a comment is no code, so a `cfg_attr` that is written
    // there refuses nothing.
    for text in [
        "const S: &str = \"#[cfg_attr(test, path = \\\"x.rs\\\")] mod m;\";\n#[cfg(test)]\nmod t;\n",
        "/// Write `#[cfg_attr(test, path = \"x.rs\")]` to move it.\n#[cfg(test)]\nmod t;\n",
        "// #[cfg_attr(test, path = \"x.rs\")]\n#[cfg(test)]\nmod t;\n",
    ] {
        scan(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
        read_declarations(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
    }
}

#[test]
fn a_module_of_a_file_included_from_an_inline_module_lies_beside_the_included_file() {
    // rustc's `expand_include` gives the included file's own directory and an empty module path, so an inline module
    // around the `include!` does not move the module's file: it is `gen/t.rs`, not `gen/a/t.rs` or `a/t.rs`.
    let named = named_by_the_check(&[
        ("crates/a/src/lib.rs", "mod a {\n    include!(\"gen/inc.rs\");\n}\n"),
        ("crates/a/src/gen/inc.rs", "#[cfg(test)]\nmod t;\n"),
        ("crates/a/src/gen/t.rs", "fn p() {}\n"),
        ("crates/a/src/gen/a/t.rs", "fn q() {}\n"),
        ("crates/a/src/a/t.rs", "fn r() {}\n"),
    ]);
    assert!(named.contains("crates/a/src/gen/t.rs"), "{named}");
    assert!(!named.contains("gen/a/t.rs"), "{named}");
    assert!(!named.contains("src/a/t.rs"), "{named}");
}

#[test]
fn an_include_is_followed_whatever_the_literal_or_the_path_is_spelled() {
    // The Rust Reference: a raw string literal is a string literal, and a path is taken as the file system takes it, so
    // `./` and `..` parts name the same file as the plain path.
    for call in [
        "include!(r\"gen/inc.rs\");\n",
        "include!(r#\"gen/inc.rs\"#);\n",
        "include!(\"./gen/../gen/inc.rs\");\n",
        "core::include!(\"gen/inc.rs\");\n",
        "include !(\"gen/inc.rs\");\n",
    ] {
        let named = named_by_the_check(&[
            ("crates/a/src/lib.rs", "fn f() {}\n"),
            ("crates/a/src/tests.rs", call),
            ("crates/a/src/gen/inc.rs", "mod t;\n"),
            ("crates/a/src/gen/t.rs", "fn p() {}\n"),
        ]);
        assert!(named.contains("crates/a/src/gen/t.rs"), "{call:?}: {named}");
    }
}

#[test]
fn a_path_module_of_a_file_a_test_path_includes_is_a_test_module_taken_from_the_included_files_directory() {
    // The Rust Reference: a `#[path]` outside an inline module is taken from the directory of the file that holds it,
    // and rustc takes an included file's directory for it. `p.rs` is no test path, so the check names it.
    let named = named_by_the_check(&[
        ("crates/a/src/lib.rs", "fn f() {}\n"),
        ("crates/a/src/tests.rs", "include!(\"gen/inc.rs\");\n"),
        ("crates/a/src/gen/inc.rs", "#[path = \"p.rs\"]\nmod p;\n"),
        ("crates/a/src/gen/p.rs", "fn p() {}\n"),
    ]);
    assert!(named.contains("crates/a/src/gen/inc.rs: `p`"), "{named}");
}

#[test]
fn files_that_include_each_other_are_read_once_and_the_check_ends() {
    // rustc rejects a cycle of `include!` by recursion, but a check that reads the files meets it first, and must say
    // what it finds instead of looping.
    let named = named_by_the_check(&[
        ("crates/a/src/lib.rs", "fn f() {}\n"),
        ("crates/a/src/tests.rs", "include!(\"one.rs\");\n"),
        ("crates/a/src/one.rs", "include!(\"two.rs\");\nmod t;\n"),
        ("crates/a/src/two.rs", "include!(\"one.rs\");\ninclude!(\"two.rs\");\n"),
        ("crates/a/src/t.rs", "fn p() {}\n"),
    ]);
    assert!(named.contains("crates/a/src/t.rs"), "{named}");
}

#[test]
fn a_file_every_include_of_which_is_in_a_test_context_is_a_test_context_whoever_includes_it() {
    // rustc builds an item under `#[cfg(test)]` and a test path only in test builds, so a file that only such places
    // include is built only there, and its plain `mod t;` is a test module.
    let named = named_by_the_check(&[
        (
            "crates/a/src/lib.rs",
            "#[cfg(test)]\nfn f() {\n    include!(\"gen/inc.rs\");\n}\n",
        ),
        ("crates/a/src/tests.rs", "include!(\"gen/inc.rs\");\n"),
        ("crates/a/src/gen/inc.rs", "mod t;\n"),
        ("crates/a/src/gen/t.rs", "fn p() {}\n"),
    ]);
    assert!(named.contains("crates/a/src/gen/t.rs"), "{named}");
}

#[test]
fn what_a_file_built_outside_tests_includes_is_built_outside_tests_too() {
    // `two.rs` is included by a test file and by `one.rs`, which `lib.rs` includes outside tests, so `two.rs` is built
    // in a normal build, and so is `three.rs`, which only `two.rs` includes. Their plain modules are code.
    let named = named_by_the_check(&[
        ("crates/a/src/lib.rs", "include!(\"one.rs\");\n"),
        ("crates/a/src/tests.rs", "include!(\"two.rs\");\n"),
        ("crates/a/src/one.rs", "include!(\"two.rs\");\n"),
        ("crates/a/src/two.rs", "include!(\"three.rs\");\n"),
        ("crates/a/src/three.rs", "mod t;\n"),
        ("crates/a/src/t.rs", "fn p() {}\n"),
    ]);
    assert_eq!(named, "");
    let dir = repository(&[
        ("crates/a/src/lib.rs", "include!(\"one.rs\");\n"),
        ("crates/a/src/tests.rs", "include!(\"two.rs\");\n"),
        ("crates/a/src/one.rs", "include!(\"two.rs\");\n"),
        ("crates/a/src/two.rs", "include!(\"three.rs\");\n"),
        ("crates/a/src/three.rs", "mod t;\n"),
        ("crates/a/src/t.rs", BARE),
    ]);
    let found = defaults_without_reason(dir.path());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("crates/a/src/t.rs:2:"), "{found:?}");
}

#[test]
fn a_cycle_of_includes_that_code_enters_is_no_test_context_however_a_test_enters_it_too() {
    // `lib.rs` includes `a.rs`, which includes `b.rs`, which includes `a.rs`; a test file includes `b.rs`. `a.rs` is
    // built in a normal build, and so is `b.rs` through it.
    let named = named_by_the_check(&[
        ("crates/a/src/lib.rs", "include!(\"a.rs\");\n"),
        ("crates/a/src/tests.rs", "include!(\"b.rs\");\n"),
        ("crates/a/src/a.rs", "include!(\"b.rs\");\n"),
        ("crates/a/src/b.rs", "include!(\"a.rs\");\nmod t;\n"),
        ("crates/a/src/t.rs", "fn p() {}\n"),
    ]);
    assert_eq!(named, "");
}

#[test]
fn an_include_under_a_cfg_that_holds_outside_test_builds_is_no_test_context() {
    let named = named_by_the_check(&[
        (
            "crates/a/src/lib.rs",
            "#[cfg(not(test))]\nfn f() {\n    include!(\"gen/inc.rs\");\n}\n",
        ),
        ("crates/a/src/tests.rs", "include!(\"gen/inc.rs\");\n"),
        ("crates/a/src/gen/inc.rs", "mod t;\n"),
        ("crates/a/src/gen/t.rs", "fn p() {}\n"),
    ]);
    assert_eq!(named, "");
}

#[test]
fn a_name_include_beside_a_not_equal_sign_in_a_macro_is_no_include_call() {
    // The Rust Reference: `!=` is one token, not a `!` after a name. The macro does not parse as a list of
    // expressions, so the guard reads its tokens.
    let text = "fn f(include: u8) -> bool {\n    matches!(include, 0 | 1 if include != 2)\n}\n";
    scan(text).unwrap_or_else(|why| panic!("{why}"));
    read_declarations(text).unwrap_or_else(|why| panic!("{why}"));
}

/// Sources, each with the lines (from one) that `scan` finds a default without a reason on, and what the case shows.
/// The Rust Reference ("Comments", "Tokens") says that the characters of a string, raw string or character literal
/// are no comment, and that a block comment nests and holds whatever stands in it; the guard's own head says that only
/// a `//` comment that is no doc comment can give a reason.
#[test]
fn a_text_that_looks_like_a_reason_gives_none_in_a_literal_or_a_block_comment_wherever_it_stands() {
    let cases: [(&str, Vec<usize>, &str); 13] = [
        (
            "fn f(o: Option<u8>) {\n    let s = (\"🙂🙂🙂🙂🙂🙂\", \"// default: x\"); o.unwrap_or(0);\n}\n",
            vec![2],
            "a literal after characters outside ASCII on its line",
        ),
        (
            "fn f(o: Option<u8>) {\n    let s = \"a\n🙂🙂🙂🙂🙂🙂 // default: x\"; o.unwrap_or(0);\n}\n",
            vec![3],
            "a literal that ends after characters outside ASCII on a later line",
        ),
        (
            "fn f(o: Option<u8>) {\n    let s = r#\"🙂\n    // default: inside 🙂\n    \"#; o.unwrap_or(0);\n}\n",
            vec![4],
            "a comment line inside a raw string",
        ),
        (
            "fn f(o: Option<u8>) {\r\n    let s = \"é // default: x\"; o.unwrap_or(0);\r\n}\r\n",
            vec![2],
            "lines that end with \\r\\n",
        ),
        (
            "\u{feff}fn f(o: Option<u8>) { let s = \"// default: x\"; o.unwrap_or(0); }\n",
            vec![1],
            "a byte order mark before the first line",
        ),
        (
            "fn f(o: Option<u8>) {\n    let s = \"/* é\"; o.unwrap_or(0); // default: r\n}\n",
            Vec::new(),
            "a `/*` inside a string opens no comment",
        ),
        (
            "fn f(o: Option<u8>) {\n    let s = r\"/*\"; let t = '/'; o.unwrap_or(0); // default: r\n}\n",
            Vec::new(),
            "a `/*` inside a raw string opens no comment",
        ),
        (
            "fn f(o: Option<u8>) {\n    o.unwrap_or(0); let s = \"🙂\";// default: r\n}\n",
            Vec::new(),
            "a reason that follows a literal with no space is still one",
        ),
        (
            "fn f(o: Option<u8>) {\n    o.unwrap_or(0); /* a /* b */ // default: r */\n}\n",
            vec![2],
            "a `//` inside a nested block comment",
        ),
        (
            "fn f(o: Option<u8>) {\n    /* start\n       // default: r\n    */ o.unwrap_or(0);\n}\n",
            vec![4],
            "a comment line inside a block comment of several lines",
        ),
        (
            "fn f(o: Option<u8>) {\n    /* é日 */ o.unwrap_or(0); // default: r\n}\n",
            Vec::new(),
            "a block comment with characters outside ASCII before a reason",
        ),
        (
            "fn f(o: Option<u8>) {\n    o.unwrap_or(0); /* é // default: r */\n}\n",
            vec![2],
            "a `//` inside a block comment with characters outside ASCII",
        ),
        (
            "fn f(o: Option<u8>) {\n    // see /* here\n    // default: because\n    o.unwrap_or(0);\n}\n",
            Vec::new(),
            "a `/*` inside a line comment opens no comment",
        ),
    ];
    // Every case that misses is named, so one run shows each miss.
    let mut missed = Vec::new();
    for (text, expected, shows) in cases {
        match scan(text) {
            Ok(read) => {
                let found: Vec<usize> = read.missing.into_iter().map(|(line, _)| line).collect();
                if found != expected {
                    missed.push(format!("{shows}: lines {found:?}, expected {expected:?}, in {text:?}"));
                }
            }
            Err(why) => missed.push(format!("{shows}: refused with {why}, in {text:?}")),
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

/// The Rust Reference ("Input format", "Shebang removal"): a leading byte order mark is removed first, then a first line
/// that begins `#!` and is no inner attribute is removed, and the lexer reads none of it, whatever it holds.
#[test]
fn a_shebang_line_that_holds_what_no_lexer_reads_is_left_out_with_its_byte_order_mark() {
    let texts = [
        "#!/usr/bin/env run \"x\nfn f(o: Option<u8>) {\n    o.unwrap_or(0);\n}\n",
        "\u{feff}#!/usr/bin/env run \"x\nfn f(o: Option<u8>) {\n    o.unwrap_or(0);\n}\n",
        "#!/usr/bin/env é \"\u{1F642}\nfn f(o: Option<u8>) {\n    o.unwrap_or(0);\n}\n",
    ];
    // Every text that misses is named, so one run shows each miss.
    let mut missed = Vec::new();
    for text in texts {
        match scan(text) {
            Ok(read) => {
                let found: Vec<usize> = read.missing.into_iter().map(|(line, _)| line).collect();
                if found != [3] {
                    missed.push(format!("lines {found:?}, expected [3], in {text:?}"));
                }
            }
            Err(why) => missed.push(format!("refused with {why}, in {text:?}")),
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}
