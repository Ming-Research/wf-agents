//! Tests of the guard of names beyond those beside its code: the corners of where a marker of an external format
//! begins and ends.

use super::faults_of;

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
