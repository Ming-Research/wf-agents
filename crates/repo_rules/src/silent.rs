//! The guard of defaults: no source that is not a test takes a value that is unknown, missing or failed for another
//! value, or drops an error, without saying why that is right beside the code (principle nothing-passes-for-normal).
//!
//! It reads each Rust source the project tracks that its declaration does not name as tests and is not a
//! `#[cfg(test)]` module, with a Rust parser, and finds:
//! - the calls `unwrap_or`, `unwrap_or_default`, `map_or`, `map_or_else`, any `ok()`, and `unwrap_or_else` unless its
//!   closure refuses, also written as a path to the method of `Option` or `Result` (`Option::unwrap_or(o, 0)`,
//!   `<Option<u8>>::unwrap_or(o, 0)`, `Result::ok`), called or handed on as a function;
//! - `let _ =` and `_ =`;
//! - the side of an error that carries on: an arm `Err(_)`, `Err(..)` or `Err(_name)`, the `_` arm of a `match`
//!   that has an `Ok(..)` arm, the body of `if let Err(_)`, the `else` of `if let Ok(..)` (none is one that
//!   carries on), `while let Ok(..)`, and the `else` of `let Ok(..) = .. else`, unless it refuses; an `Ok(..)` inside
//!   a tuple, a `Some(..)` or another pattern is the `Ok` case as one alone is.
//!
//! To refuse is to end in `panic!`, `unreachable!`, `todo!`, `unimplemented!`, `std::process::exit` or a new
//! `Err(..)`, including `return Err(..)`: any other `return`, and `continue` and `break`, give a value or go on, and
//! need the reason. The reason is a comment `// default: <why this value is right>` on the same line or in the
//! unbroken run of `//` comment lines directly above it; a doc comment, an empty reason, a blank line between and the
//! text of a literal or of a block comment that looks like one do not count (`comment_lines` blanks them before the
//! reason is looked for). The arguments of a macro are read as a list of expressions where they are one, and so are
//! found as any code is; the tokens of any other macro are searched for the calls, `let _ =` and `_ =`.
//!
//! Which sources are tests is read from the project's declaration (`[tests].paths` of `wf-agents.toml`, as the engine
//! reads it): the files `git ls-files` gives under `crates/` less those its `tests.rs` and `tests/` patterns name, less
//! each file a `#[cfg(test)] mod name;` names. A declaration, a file or a source that cannot be read, a source
//! that does not parse, a source with a `cfg` predicate of more atoms than `TEST_CFG_ATOMS`, and no source at all,
//! stop the guard, which names every such source at once. It reports every place in one message. The sources are read
//! and scanned on as many threads as the machine has, and the results are put in the order of the files, so the
//! findings are the same as one thread gives (`read_each`).
//!
//! Its test `no_source_takes_a_failed_or_missing_value_for_a_default_without_saying_why` checks only that claim. Its
//! test `every_test_module_is_a_declared_test_path` checks that each test module that a crate declares by
//! `#[cfg(test)] mod name;` (found by name beside the declaring file; a directory module means every tracked file
//! under it) is named `tests.rs` or lies under a `tests/` directory, that a module declared with a `#[path]` has its
//! file declared in the same way, and that a source which is a test whole by `#![cfg(..)]` is named, wherever it is
//! declared. The `#[path]` modules are read from every Rust source, test paths included, since a test file is a test
//! path only by its name. An inline `#[cfg(test)] mod tests { }` does not make its file a test file. A `cfg` counts
//! when it holds in a test build and in no build without `test`, read with Rust's meaning of `not`, `all` and `any`.
//! It parses only the sources that `may_declare_test_module` passes, which is a superset of the sources that declare
//! a test module or are test whole. Their declarations are read from the tokens: only the top-level items that hold
//! the word `mod` are parsed (`read_declarations`). A source whose tokens or items cannot be read stops the guard on
//! its file, and so does a `mod` the parser leaves unread, in the tokens of a macro or of a node the parser keeps as
//! tokens, since the guard cannot tell from those tokens whether it is a test.
//!
//! The check of test modules is the one place the repository's `mod name;` declarations are read, and the guard of
//! names takes its test files from the same list of sources (`sources`). What it cannot follow it refuses, naming the
//! file: a `cfg_attr` that gives a `path`, a `cfg` or a `cfg_attr`, a `mod $name;` of a macro, and an `include!` whose
//! path is no string literal, other than `concat!(env!("OUT_DIR"), ..)`, which names a file outside the repository, or
//! whose file is no Rust source of the crates. An `include!("file")` brings the file in as rustc does (rustc's
//! `expand_include`): the modules it declares lie in the directory of the included file, as a `mod.rs`'s do, whatever
//! the file's name. Where every `include!` of a file stands in a test context (a test-marked item, a source that is a
//! test whole, a source that is a test path by its name, or a file that is itself such a context), a plain `mod x;` of
//! the included file is a test module too. A file that is also included from outside a test context is built outside
//! tests, so its modules are code. The findings of the guard of defaults in an included file are never dropped for
//! this, since the file may be built outside tests as well (a build script compiles it).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use proc_macro2::{Delimiter, Group, Spacing, TokenStream, TokenTree};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Arm, Attribute, Block, Expr, ExprAssign, ExprCall, ExprIf, ExprLet, ExprLit, ExprMatch, ExprMethodCall, ExprPath,
    ExprWhile, FieldValue, File, ImplItem, Item, ItemMod, Lit, Local, Macro, Meta, MetaNameValue, Pat, Stmt, Token,
    TraitItem, Type, Variant,
};

use carry_base::programs::{self, Git};

use crate::names::text_of;
use crate::white_space;

/// What a reason begins with, after `//`.
const MARKER: &str = "default:";

/// The macros that end the code that reaches them in a panic.
const PANICS: [&str; 4] = ["panic", "unreachable", "todo", "unimplemented"];

/// The methods that turn a failure or an absence into a value, whatever their arguments.
const DEFAULTING: [&str; 4] = ["unwrap_or", "unwrap_or_default", "map_or", "map_or_else"];

/// The method that takes a value for a failure unless the closure it is given refuses.
const OR_ELSE: &str = "unwrap_or_else";

/// The method that drops the reason of a failure, where it is given no arguments.
const OK: &str = "ok";

/// The method of that name among all those that take a value for a failure or an absence.
fn defaulting_method(name: &syn::Ident) -> Option<&'static str> {
    DEFAULTING
        .into_iter()
        .chain([OR_ELSE, OK])
        .find(|method| name == method)
}

/// Whether a name is that of the type whose methods those are.
fn is_owner(name: &syn::Ident) -> bool {
    name == "Option" || name == "Result"
}

/// Whether the text after a `//` is a reason: the marker, then something.
fn reason_after(text: &str) -> bool {
    text.trim_start()
        .strip_prefix(MARKER)
        .is_some_and(|why| !why.trim().is_empty())
}

/// Whether a line holds a `//` comment, not a doc comment, that is a reason.
fn reason_on(line: &str) -> bool {
    line.match_indices("//").any(|(at, _)| {
        let rest = &line[at + 2..];
        !line[..at].ends_with('/') && !rest.starts_with('/') && !rest.starts_with('!') && reason_after(rest)
    })
}

/// Whether a line is only a `//` comment, not a doc comment.
fn comment_only(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("//") && !line.starts_with("///") && !line.starts_with("//!")
}

/// Whether the code on the line (counted from one) has its reason beside it: on that line, or in the run of comment
/// lines that ends on the line above.
fn reasoned(lines: &[&str], line: usize) -> bool {
    let Some(own) = line.checked_sub(1).and_then(|at| lines.get(at)) else {
        return false;
    };
    if reason_on(own) {
        return true;
    }
    let mut above = line - 1;
    while above >= 1 && comment_only(lines[above - 1]) {
        if reason_after(&lines[above - 1].trim_start()[2..]) {
            return true;
        }
        above -= 1;
    }
    false
}

/// The index of the byte at `column` (counted in characters) of the line `line` (from one) of `text`, whose lines begin
/// at `starts`; at most the end of that line, and none where the text has no such line.
fn offset(text: &str, starts: &[usize], line: usize, column: usize) -> Option<usize> {
    let begin = *starts.get(line.checked_sub(1)?)?;
    let end = match starts.get(line) {
        Some(next) => next - 1,
        None => text.len(),
    };
    let row = &text[begin..end];
    // Where only ASCII stands before the column, a byte is a character and the column is the byte.
    if column <= row.len() && row.as_bytes()[..column].is_ascii() {
        return Some(begin + column);
    }
    Some(match row.char_indices().nth(column) {
        Some((at, _)) => begin + at,
        None => end,
    })
}

/// Blanks, in the bytes of `text`, the text of every literal among the tokens, which holds no comment whatever it looks
/// like: each byte of it but a line end becomes a space. A number is passed over, which holds no text.
fn blank_literals(stream: TokenStream, text: &str, starts: &[usize], bytes: &mut [u8]) {
    for token in stream {
        match token {
            TokenTree::Group(group) => blank_literals(group.stream(), text, starts, bytes),
            TokenTree::Literal(literal) => {
                let span = literal.span();
                let (from, to) = (span.start(), span.end());
                if from.line == 0 || (to.line, to.column) < (from.line, from.column) {
                    continue;
                }
                let Some(begin) = offset(text, starts, from.line, from.column) else {
                    continue;
                };
                if text.as_bytes().get(begin).is_some_and(u8::is_ascii_digit) {
                    continue;
                }
                // default: a literal that ends past the last line of the text is blanked to the end of the text.
                let end = offset(text, starts, to.line, to.column).unwrap_or(text.len());
                for byte in &mut bytes[begin..end.max(begin)] {
                    if *byte != b'\n' {
                        *byte = b' ';
                    }
                }
            }
            _ => {}
        }
    }
}

/// Blanks the block comments, which nest, where they are not inside a line comment. The bytes of a comment's
/// characters outside ASCII are all blanked, whole characters, so the text stays valid UTF-8.
fn blank_block_comments(bytes: &mut [u8]) {
    let mut depth = 0usize;
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'\n' {
            at += 1;
            continue;
        }
        let next = bytes.get(at + 1).copied();
        if depth == 0 && byte == b'/' && next == Some(b'/') {
            // The rest of the line is a comment, which holds no block comment.
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
        } else if byte == b'/' && next == Some(b'*') {
            depth += 1;
            bytes[at] = b' ';
            bytes[at + 1] = b' ';
            at += 2;
        } else if depth > 0 && byte == b'*' && next == Some(b'/') {
            depth -= 1;
            bytes[at] = b' ';
            bytes[at + 1] = b' ';
            at += 2;
        } else {
            if depth > 0 {
                bytes[at] = b' ';
            }
            at += 1;
        }
    }
}

/// The text of the source with what is not a comment blanked where it could look like one: the text of each literal,
/// and the block comments. `stream` is the tokens of `text`, and where they stand is read from their spans. A byte is
/// blanked, not a character: `reasoned` reads only `//`, what stands beside it and the reason's words, and white space
/// is the same whatever number of spaces it is.
fn comment_lines(text: &str, stream: TokenStream) -> String {
    let mut bytes = text.as_bytes().to_vec();
    let starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    blank_literals(stream, text, &starts, &mut bytes);
    if text.contains("/*") {
        blank_block_comments(&mut bytes);
    }
    String::from_utf8(bytes).unwrap_or_else(|e| panic!("blanking whole characters leaves the text UTF-8: {e}"))
}

/// The most atoms a `cfg` predicate may have, `test` among them, that the guard reads. Reading one searches over its
/// atoms, in time two to the power of their number at most, so a file with a predicate over this many stops the guard,
/// which names the file. The cost of the limit is in docs/testing.md.
const TEST_CFG_ATOMS: usize = 12;

/// Whether the attributes mark a test: `#[test]`, a test attribute of a runtime (`#[tokio::test]`), or a `cfg` that
/// holds only in a test build, as `#[cfg(test)]` and `#[cfg(all(test, ..))]` do, which `#[cfg(not(test))]` does not.
fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| match &attr.meta {
        Meta::Path(path) => path.segments.last().is_some_and(|s| s.ident == "test"),
        Meta::List(list) if list.path.is_ident("cfg") => list.parse_args::<Meta>().is_ok_and(|meta| test_only(&meta)),
        Meta::List(list) => list.path.segments.last().is_some_and(|s| s.ident == "test"),
        Meta::NameValue(_) => false,
    })
}

/// Whether a `cfg` predicate holds only in a test build: some build with `test` makes it hold, and no build without
/// `test` does. A build gives each atom of the predicate one value, the same wherever the atom is written, so every
/// assignment of the atoms is a build. `test`, `any(test)`, `not(not(test))` and `all(test, ..)` hold only in a test
/// build; `not(test)`, `any(test, ..)`, and a predicate that holds in no build, do not. The search is over the atoms,
/// so `refuse_unreadable_cfg` stops the guard on a predicate of more than `TEST_CFG_ATOMS` atoms before it gets here.
fn test_only(predicate: &Meta) -> bool {
    // `known[0]` is the atom `test`: `Some(true)` asks about builds with `test`, `Some(false)` about builds without it.
    let atoms = atoms_of(predicate);
    let mut known = vec![None; atoms.len()];
    known[0] = Some(true);
    let in_test = can_be(predicate, true, &atoms, &known);
    known[0] = Some(false);
    in_test && !can_be(predicate, true, &atoms, &known)
}

/// The atoms of a predicate, `test` first, each once.
fn atoms_of(predicate: &Meta) -> Vec<String> {
    let mut atoms = vec!["test".to_string()];
    atom_names(predicate, &mut atoms);
    atoms
}

/// The attributes a `cfg_attr` may give that change which code is built or where a module's file is: the guard reads
/// no module through them, so it stops on a `cfg_attr` that gives one.
const CFG_ATTR_REFUSED: [&str; 3] = ["path", "cfg", "cfg_attr"];

/// Stops the guard on a `cfg_attr` it cannot read, or that gives a `path`, a `cfg` or another `cfg_attr`: the module's
/// file or its test-ness would be under a condition the guard does not follow. What it gives besides, as `allow(..)` or
/// `derive(..)`, changes neither.
fn cfg_attr_refusal(list: &syn::MetaList) -> Result<(), String> {
    let args = list
        .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
        .map_err(|_| "a `cfg_attr` cannot be read; the guard stops here".to_string())?;
    // The first argument is the predicate, the rest are the attributes it gives.
    let refused = args
        .iter()
        .skip(1)
        .find(|meta| CFG_ATTR_REFUSED.iter().any(|name| meta.path().is_ident(*name)));
    match refused {
        Some(meta) => Err(format!(
            "a `cfg_attr` gives `{}`, which the guard cannot follow; write it without the condition",
            path_name(meta.path())
        )),
        None => Ok(()),
    }
}

/// The first `cfg` predicate of more atoms than `TEST_CFG_ATOMS`, or `cfg_attr` the guard cannot read, as the refusal
/// that names it.
#[derive(Default)]
struct Unreadable(Option<String>);

impl<'ast> Visit<'ast> for Unreadable {
    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        let Meta::List(list) = &attr.meta else {
            return;
        };
        if self.0.is_some() {
            return;
        }
        if list.path.is_ident("cfg_attr") {
            self.0 = cfg_attr_refusal(list).err();
        } else if list.path.is_ident("cfg") {
            // default: a `cfg` whose arguments are no meta has no atoms the guard can count, and rustc rejects it.
            if let Ok(meta) = list.parse_args::<Meta>() {
                let atoms = atoms_of(&meta).len();
                if atoms > TEST_CFG_ATOMS {
                    self.0 = Some(format!(
                        "a `cfg` predicate has {atoms} atoms, more than the guard reads ({TEST_CFG_ATOMS})"
                    ));
                }
            }
        }
    }

    /// The parser does not read the tokens of a macro, so the `cfg` attributes in them are read from the tokens, as
    /// `refuse_unreadable_tokens` reads them for the module check.
    fn visit_macro(&mut self, i: &'ast Macro) {
        if self.0.is_none() {
            let tokens: Vec<TokenTree> = i.tokens.clone().into_iter().collect();
            self.0 = refuse_unreadable_tokens(&tokens).err();
        }
        visit::visit_macro(self, i);
    }
}

/// A source parsed, with the tokens it was parsed from.
struct Parsed<'a> {
    file: File,
    /// The tokens of `content`, lexed once: the parser reads them, and the comment lines find the literals by their
    /// spans.
    stream: TokenStream,
    /// The text the tokens were read from, as `syn::parse_file` prepares a source: without a byte order mark, and
    /// without a shebang line but its line end, so that no line moves.
    content: &'a str,
}

/// Parses a whole source, or says why it does not parse, and stops on a `cfg` predicate of more atoms than the guard
/// reads and on a `cfg_attr` it cannot follow. `scan` reads a source through here. `read_declarations` does not: it
/// checks the tokens with `refuse_unreadable_tokens` and parses each piece it keeps from its tokens itself.
fn parse_source(text: &str) -> Result<Parsed<'_>, String> {
    let mut content = text;
    if let Some(rest) = content.strip_prefix('\u{feff}') {
        content = rest;
    }
    if is_shebang_line(content) {
        // default: a shebang line with no line end is the whole text, and nothing follows it.
        content = content.find('\n').map_or("", |at| &content[at..]);
    }
    let said = |e: syn::Error| format!("it does not parse: {e} (line {})", e.span().start().line);
    let stream: TokenStream = content
        .parse()
        .map_err(|e: proc_macro2::LexError| said(syn::Error::from(e)))?;
    let file: File = syn::parse2(stream.clone()).map_err(said)?;
    refuse_unreadable_cfg(&file)?;
    Ok(Parsed { file, stream, content })
}

/// Stops the reading of a file that has a `cfg` predicate of more atoms than `TEST_CFG_ATOMS` or a `cfg_attr` the guard
/// cannot follow, as a source that does not parse stops it. `Unreadable` finds the attribute and words the refusal;
/// this turns that into the error.
fn refuse_unreadable_cfg(file: &File) -> Result<(), String> {
    let mut over = Unreadable::default();
    over.visit_file(file);
    match over.0 {
        Some(refusal) => Err(refusal),
        None => Ok(()),
    }
}

/// The operator of a `cfg` predicate and its operands: `not` of one predicate, or `all` or `any` of any number. Any
/// other predicate, and a `not` of other than one, is an atom, so `None`.
fn operands(predicate: &Meta) -> Option<(&'static str, Vec<Meta>)> {
    let Meta::List(list) = predicate else {
        return None;
    };
    let name = list.path.get_ident()?.to_string();
    let args: Vec<Meta> = list
        .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
        // default: a list that does not read as metas has no operands to combine, so the caller takes the predicate
        // whole, as it takes any it does not know.
        .ok()?
        .into_iter()
        .collect();
    match name.as_str() {
        "not" if args.len() == 1 => Some(("not", args)),
        "all" => Some(("all", args)),
        "any" => Some(("any", args)),
        _ => None,
    }
}

/// Adds the atoms of a predicate to `names`, each once.
fn atom_names(predicate: &Meta, names: &mut Vec<String>) {
    match operands(predicate) {
        Some((_, args)) => args.iter().for_each(|arg| atom_names(arg, names)),
        None => {
            let name = atom_name(predicate);
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
}

/// The name of an atom: its path, and its value when it is a key-value pair, so that `feature = "x"` is one atom
/// wherever it is written. A value that is not a text is no valid `cfg`, and is named without its value.
fn atom_name(predicate: &Meta) -> String {
    match predicate {
        Meta::Path(path) => path_name(path),
        Meta::NameValue(pair) => match &pair.value {
            Expr::Lit(ExprLit {
                lit: Lit::Str(text), ..
            }) => format!("{}={:?}", path_name(&pair.path), text.value()),
            _ => format!("{}=?", path_name(&pair.path)),
        },
        Meta::List(list) => format!("{}({})", path_name(&list.path), list.tokens),
    }
}

fn path_name(path: &syn::Path) -> String {
    path.segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

/// The value of a predicate when some atoms have values: `Some` when every build that gives the known atoms their
/// values gives the predicate that value, and `None` when an unknown atom can decide it. `known` has one entry per
/// atom.
fn value(predicate: &Meta, atoms: &[String], known: &[Option<bool>]) -> Option<bool> {
    match operands(predicate) {
        Some(("not", args)) => args.first().and_then(|arg| value(arg, atoms, known)).map(|v| !v),
        Some(("all", args)) => {
            let values = operand_values(&args, atoms, known);
            if values.contains(&Some(false)) {
                Some(false)
            } else if values.iter().all(|v| *v == Some(true)) {
                Some(true)
            } else {
                None
            }
        }
        Some((_, args)) => {
            let values = operand_values(&args, atoms, known);
            if values.contains(&Some(true)) {
                Some(true)
            } else if values.iter().all(|v| *v == Some(false)) {
                Some(false)
            } else {
                None
            }
        }
        None => {
            let name = atom_name(predicate);
            atoms.iter().position(|atom| *atom == name).and_then(|i| known[i])
        }
    }
}

/// The values of the operands of an `all` or `any`, each by `value`.
fn operand_values(args: &[Meta], atoms: &[String], known: &[Option<bool>]) -> Vec<Option<bool>> {
    args.iter().map(|arg| value(arg, atoms, known)).collect()
}

/// Whether some build that gives the known atoms their values makes the predicate hold as `want`. An unknown atom is
/// tried both ways, and a branch stops as soon as the value is known, so the answer is exact over every build. The
/// cost is at most two to the power of the atoms, and less where a value is decided early.
fn can_be(predicate: &Meta, want: bool, atoms: &[String], known: &[Option<bool>]) -> bool {
    match value(predicate, atoms, known) {
        Some(v) => v == want,
        None => {
            // With every atom known, `value` answers, so an unknown value always has an unknown atom to branch on.
            let Some(i) = known.iter().position(Option::is_none) else {
                panic!("can_be: the predicate has no value with every atom known");
            };
            [false, true].into_iter().any(|v| {
                let mut branch = known.to_vec();
                branch[i] = Some(v);
                can_be(predicate, want, atoms, &branch)
            })
        }
    }
}

fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(x) => &x.attrs,
        Item::Enum(x) => &x.attrs,
        Item::ExternCrate(x) => &x.attrs,
        Item::Fn(x) => &x.attrs,
        Item::ForeignMod(x) => &x.attrs,
        Item::Impl(x) => &x.attrs,
        Item::Macro(x) => &x.attrs,
        Item::Mod(x) => &x.attrs,
        Item::Static(x) => &x.attrs,
        Item::Struct(x) => &x.attrs,
        Item::Trait(x) => &x.attrs,
        Item::TraitAlias(x) => &x.attrs,
        Item::Type(x) => &x.attrs,
        Item::Union(x) => &x.attrs,
        Item::Use(x) => &x.attrs,
        // `Verbatim` holds tokens that syn kept without parsing, so it has no attributes to read.
        Item::Verbatim(_) => &[],
        _ => panic!("syn added an item variant whose attributes the guard does not read"),
    }
}

fn impl_item_attrs(item: &ImplItem) -> &[Attribute] {
    match item {
        ImplItem::Const(x) => &x.attrs,
        ImplItem::Fn(x) => &x.attrs,
        ImplItem::Type(x) => &x.attrs,
        ImplItem::Macro(x) => &x.attrs,
        // `Verbatim` holds tokens that syn kept without parsing, so it has no attributes to read.
        ImplItem::Verbatim(_) => &[],
        _ => panic!("syn added an impl item variant whose attributes the guard does not read"),
    }
}

fn trait_item_attrs(item: &TraitItem) -> &[Attribute] {
    match item {
        TraitItem::Const(x) => &x.attrs,
        TraitItem::Fn(x) => &x.attrs,
        TraitItem::Type(x) => &x.attrs,
        TraitItem::Macro(x) => &x.attrs,
        // `Verbatim` holds tokens that syn kept without parsing, so it has no attributes to read.
        TraitItem::Verbatim(_) => &[],
        _ => panic!("syn added a trait item variant whose attributes the guard does not read"),
    }
}

/// The attributes of an expression, which every variant has except `Verbatim`: the tokens syn keeps without parsing.
fn expr_attrs(expr: &Expr) -> &[Attribute] {
    match expr {
        Expr::Array(x) => &x.attrs,
        Expr::Assign(x) => &x.attrs,
        Expr::Async(x) => &x.attrs,
        Expr::Await(x) => &x.attrs,
        Expr::Binary(x) => &x.attrs,
        Expr::Block(x) => &x.attrs,
        Expr::Break(x) => &x.attrs,
        Expr::Call(x) => &x.attrs,
        Expr::Cast(x) => &x.attrs,
        Expr::Closure(x) => &x.attrs,
        Expr::Const(x) => &x.attrs,
        Expr::Continue(x) => &x.attrs,
        Expr::Field(x) => &x.attrs,
        Expr::ForLoop(x) => &x.attrs,
        Expr::Group(x) => &x.attrs,
        Expr::If(x) => &x.attrs,
        Expr::Index(x) => &x.attrs,
        Expr::Infer(x) => &x.attrs,
        Expr::Let(x) => &x.attrs,
        Expr::Lit(x) => &x.attrs,
        Expr::Loop(x) => &x.attrs,
        Expr::Macro(x) => &x.attrs,
        Expr::Match(x) => &x.attrs,
        Expr::MethodCall(x) => &x.attrs,
        Expr::Paren(x) => &x.attrs,
        Expr::Path(x) => &x.attrs,
        Expr::Range(x) => &x.attrs,
        Expr::RawAddr(x) => &x.attrs,
        Expr::Reference(x) => &x.attrs,
        Expr::Repeat(x) => &x.attrs,
        Expr::Return(x) => &x.attrs,
        Expr::Struct(x) => &x.attrs,
        Expr::Try(x) => &x.attrs,
        Expr::TryBlock(x) => &x.attrs,
        Expr::Tuple(x) => &x.attrs,
        Expr::Unary(x) => &x.attrs,
        Expr::Unsafe(x) => &x.attrs,
        Expr::While(x) => &x.attrs,
        Expr::Yield(x) => &x.attrs,
        // `Verbatim` holds tokens that syn kept without parsing, so it has no attributes to read.
        Expr::Verbatim(_) => &[],
        _ => panic!("syn added an expression variant whose attributes the guard does not read"),
    }
}

fn last_is(path: &syn::Path, name: &str) -> bool {
    path.segments.last().is_some_and(|s| s.ident == name)
}

/// A pattern without the parentheses, reference and guard around it.
fn peeled(pat: &Pat) -> &Pat {
    match pat {
        Pat::Paren(p) => peeled(&p.pat),
        Pat::Reference(p) => peeled(&p.pat),
        Pat::Guard(p) => peeled(&p.pat),
        _ => pat,
    }
}

/// Whether a pattern is, or holds, that of the `Ok` case of a result: a result inside a tuple or an `Option` is one,
/// and whatever the pattern does not take in, the error among it, goes the other way.
fn ok_pattern(pat: &Pat) -> bool {
    match peeled(pat) {
        Pat::TupleStruct(t) => last_is(&t.path, "Ok") || t.elems.iter().any(ok_pattern),
        Pat::Tuple(t) => t.elems.iter().any(ok_pattern),
        Pat::Slice(s) => s.elems.iter().any(ok_pattern),
        Pat::Struct(s) => s.fields.iter().any(|field| ok_pattern(&field.pat)),
        Pat::Type(t) => ok_pattern(&t.pat),
        Pat::Or(o) => o.cases.iter().any(ok_pattern),
        _ => false,
    }
}

/// Whether a pattern binds nothing it can use: `_`, `..` or a name that begins with `_`.
fn unused(pat: &Pat) -> bool {
    match pat {
        Pat::Wild(_) | Pat::Rest(_) => true,
        Pat::Ident(i) => i.subpat.is_none() && i.ident.to_string().starts_with('_'),
        Pat::Paren(p) => unused(&p.pat),
        _ => false,
    }
}

/// Whether a pattern is, or holds, an `Err` that binds nothing it can use: the error is dropped.
fn err_dropped(pat: &Pat) -> bool {
    match peeled(pat) {
        Pat::TupleStruct(t) if last_is(&t.path, "Err") => t.elems.iter().all(unused),
        Pat::TupleStruct(t) => t.elems.iter().any(err_dropped),
        Pat::Tuple(t) => t.elems.iter().any(err_dropped),
        Pat::Or(o) => o.cases.iter().any(err_dropped),
        _ => false,
    }
}

/// Whether a pattern discards the value of a `let`: `_`, with or without a type.
fn discards(pat: &Pat) -> bool {
    match pat {
        Pat::Wild(_) => true,
        Pat::Type(t) => discards(&t.pat),
        Pat::Paren(p) => discards(&p.pat),
        _ => false,
    }
}

/// The method of `Option` or `Result` that defaults, when a path names it (`Option::unwrap_or`, `Result::ok` and
/// `std::result::Result::ok`, called or handed on as a function).
fn defaulting_path(path: &syn::Path) -> Option<&'static str> {
    let at = path.segments.len().checked_sub(2)?;
    if !is_owner(&path.segments[at].ident) {
        return None;
    }
    defaulting_method(&path.segments[at + 1].ident)
}

/// The same for the path of an expression, which may also name the type as `<Option<u8>>::unwrap_or`.
fn defaulting_expr(path: &ExprPath) -> Option<&'static str> {
    let Some(qself) = &path.qself else {
        return defaulting_path(&path.path);
    };
    let Type::Path(owner) = &*qself.ty else {
        return None;
    };
    if qself.position != 0 || !owner.path.segments.last().is_some_and(|s| is_owner(&s.ident)) {
        return None;
    }
    defaulting_method(&path.path.segments.last()?.ident)
}

fn refusing_macro(mac: &Macro) -> bool {
    PANICS.iter().any(|name| last_is(&mac.path, name))
}

fn path_expr_ends(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Path(p) if last_is(&p.path, name))
}

/// Whether the code ends in a refusal on every way it can end.
fn refusal(expr: &Expr) -> bool {
    match expr {
        Expr::Macro(m) => refusing_macro(&m.mac),
        Expr::Call(call) => {
            path_expr_ends(&call.func, "Err")
                || matches!(&*call.func, Expr::Path(p)
                    if last_is(&p.path, "exit") && p.path.segments.iter().any(|s| s.ident == "process"))
        }
        Expr::Return(r) => r.expr.as_ref().is_some_and(|e| refusal(e)),
        Expr::Block(b) => block_refusal(&b.block),
        Expr::Unsafe(u) => block_refusal(&u.block),
        Expr::Paren(p) => refusal(&p.expr),
        Expr::Group(g) => refusal(&g.expr),
        Expr::If(i) => block_refusal(&i.then_branch) && i.else_branch.as_ref().is_some_and(|(_, e)| refusal(e)),
        Expr::Match(m) => !m.arms.is_empty() && m.arms.iter().all(|a| refusal(&a.body)),
        _ => false,
    }
}

fn block_refusal(block: &Block) -> bool {
    match block.stmts.last() {
        Some(Stmt::Expr(e, _)) => refusal(e),
        Some(Stmt::Macro(m)) => refusing_macro(&m.mac),
        _ => false,
    }
}

/// The `let` conditions of an `if` or `while`, through `&&`.
fn lets<'a>(cond: &'a Expr, into: &mut Vec<&'a ExprLet>) {
    match cond {
        Expr::Let(l) => into.push(l),
        Expr::Binary(b) => {
            lets(&b.left, into);
            lets(&b.right, into);
        }
        Expr::Paren(p) => lets(&p.expr, into),
        _ => {}
    }
}

/// What a source holds that needs a reason, and which modules it declares as tests.
#[derive(Default)]
struct Finder {
    found: Vec<(usize, String)>,
    /// The modules declared as tests, each by its place under the source's own module: `outer/helper` for a
    /// `#[cfg(test)] mod helper;` inside `mod outer { .. }`.
    test_mods: Vec<String>,
    /// The modules declared as tests with a `#[path]`: each by the same place, and the text of its path.
    path_mods: Vec<(String, String)>,
    /// The modules declared outside a test context, by place: tests where a test file includes the source.
    untested_mods: Vec<String>,
    /// The same of the modules declared with a `#[path]`: by place and the text of the path.
    untested_path_mods: Vec<(String, String)>,
    /// The files `include!` names by a string literal, each with whether the `include!` stands in a test context.
    includes: Vec<(String, bool)>,
    /// The inline modules the visit is inside.
    inside: Vec<String>,
    /// How many test contexts the visit is inside. Their findings are not checked, but the modules they declare are.
    testing: usize,
    /// In the declarations walk, whether each line of the source holds the word `mod`. An item none of whose lines
    /// holds it declares no module, so it is not visited. `None` visits every item, as the walk for defaults does.
    mod_lines: Option<Vec<bool>>,
    /// Whether the visit met a `mod` in tokens the parser leaves unread: a macro that does not parse as a list of
    /// expressions, or a node the parser keeps as tokens. Whether such a module is a test is not read from them.
    unread: bool,
    /// Whether the visit met an `include!` in tokens the parser leaves unread, or one whose path is no string literal
    /// and no file `OUT_DIR` holds. Which file it brings in is not read from those tokens.
    unread_include: bool,
}

impl Finder {
    fn at(&mut self, at: &impl Spanned, what: &str) {
        if self.testing == 0 {
            self.found.push((at.span().start().line, what.to_string()));
        }
    }

    /// Notes the tokens of a node the parser leaves unread, if a `mod` or an `include!` call is among them.
    fn unread_tokens(&mut self, tokens: TokenStream) {
        if holds_word(tokens.clone(), "mod") {
            self.unread = true;
        }
        if holds_include_call(tokens) {
            self.unread_include = true;
        }
    }

    /// Whether an item declares no module by its lines: none of the lines it spans holds `mod`. A line that is not in
    /// the source is taken to hold it.
    fn declares_no_module(&self, at: &impl Spanned) -> bool {
        let Some(lines) = &self.mod_lines else {
            return false;
        };
        let span = at.span();
        !(span.start().line..=span.end().line)
            .any(|line| line.checked_sub(1).and_then(|k| lines.get(k)).is_none_or(|has| *has))
    }

    /// Records a `mod name;`, by its place under the source's own module and by its `#[path]`, as a test module where
    /// `test` is set and as another module where it is not.
    fn declare(&mut self, m: &ItemMod, test: bool) {
        let mut place = self.inside.clone();
        place.push(module_name(&m.ident));
        let place = place.join("/");
        match (path_attr(&m.attrs), test) {
            (Some(target), true) => self.path_mods.push((place, target)),
            (Some(target), false) => self.untested_path_mods.push((place, target)),
            (None, true) => self.test_mods.push(place),
            (None, false) => self.untested_mods.push(place),
        }
    }

    /// Visits what a test attribute marks. Its findings are not checked, but a `mod` declared in it is a test module:
    /// the code is compiled only in test builds, as an inline `#[cfg(test)] mod` is.
    fn in_test(&mut self, visit: impl FnOnce(&mut Self)) {
        self.testing += 1;
        visit(self);
        self.testing -= 1;
    }

    /// Searches the tokens of a macro, which the parser leaves unread, for a call that defaults and for `let _ =`.
    fn scan(&mut self, stream: TokenStream) {
        let tokens: Vec<TokenTree> = stream.into_iter().collect();
        for (i, token) in tokens.iter().enumerate() {
            match token {
                TokenTree::Group(group) => self.scan(group.stream()),
                TokenTree::Punct(dot) if dot.as_char() == '.' => {
                    if let (Some(TokenTree::Ident(name)), Some(TokenTree::Group(args))) =
                        (tokens.get(i + 1), tokens.get(i + 2 + generics(&tokens, i + 2)))
                        && args.delimiter() == Delimiter::Parenthesis
                    {
                        let name_is = |wanted: &str| name == wanted;
                        if DEFAULTING.iter().any(|m| name_is(m))
                            || (name_is(OK) && args.stream().is_empty())
                            || (name_is(OR_ELSE) && !closure_refuses(args.stream()))
                        {
                            self.at(name, &format!("`{name}` in a macro"));
                        }
                    }
                }
                TokenTree::Ident(blank) if blank == "_" => {
                    let after_let = i
                        .checked_sub(1)
                        .and_then(|b| tokens.get(b))
                        .is_some_and(|t| matches!(t, TokenTree::Ident(k) if k == "let"));
                    if !after_let
                        && let Some(TokenTree::Punct(next)) = tokens.get(i + 1)
                        && next.as_char() == '='
                        && next.spacing() == Spacing::Alone
                    {
                        self.at(blank, "`_ =` in a macro");
                    }
                }
                TokenTree::Ident(keyword) if keyword == "let" => {
                    if let (Some(under), Some(TokenTree::Punct(next))) = (tokens.get(i + 1), tokens.get(i + 2))
                        && is_underscore(under)
                        && (next.as_char() == '=' || next.as_char() == ':')
                    {
                        self.at(keyword, "`let _ =` in a macro");
                    }
                }
                _ => {}
            }
        }
    }
}

/// How many tokens the generic arguments of a method take (`::<u8, _>`) where the tokens from `from` begin them.
fn generics(tokens: &[TokenTree], from: usize) -> usize {
    let mark = |at: usize, wanted: char| matches!(tokens.get(at), Some(TokenTree::Punct(p)) if p.as_char() == wanted);
    if !(mark(from, ':') && mark(from + 1, ':') && mark(from + 2, '<')) {
        return 0;
    }
    let mut depth = 0usize;
    for (at, token) in tokens.iter().enumerate().skip(from + 2) {
        if let TokenTree::Punct(p) = token {
            match p.as_char() {
                '<' => depth += 1,
                '>' if !mark(at - 1, '-') => {
                    depth -= 1;
                    if depth == 0 {
                        return at + 1 - from;
                    }
                }
                _ => {}
            }
        }
    }
    0
}

/// Whether a token is `_`, which the parser of tokens gives as a name or as a mark.
fn is_underscore(token: &TokenTree) -> bool {
    match token {
        TokenTree::Ident(name) => name == "_",
        TokenTree::Punct(mark) => mark.as_char() == '_',
        _ => false,
    }
}

/// Whether the closure that is the one argument of an `unwrap_or_else` in a macro begins its body with a panic.
fn closure_refuses(args: TokenStream) -> bool {
    let tokens: Vec<TokenTree> = args.into_iter().collect();
    let is_bar = |t: Option<&TokenTree>| matches!(t, Some(TokenTree::Punct(p)) if p.as_char() == '|');
    let mut at = usize::from(matches!(tokens.first(), Some(TokenTree::Ident(i)) if i == "move"));
    if !is_bar(tokens.get(at)) {
        return false;
    }
    at += 1;
    while at < tokens.len() && !is_bar(tokens.get(at)) {
        at += 1;
    }
    matches!(
        (tokens.get(at + 1), tokens.get(at + 2)),
        (Some(TokenTree::Ident(name)), Some(TokenTree::Punct(bang)))
            if bang.as_char() == '!' && PANICS.iter().any(|p| name == p)
    )
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_item(&mut self, i: &'ast Item) {
        if self.declares_no_module(i) {
            return;
        }
        match i {
            // A file module in a test, such as `mod more;` in an inline test module, is a test module too.
            Item::Mod(m) if m.content.is_none() => self.declare(m, self.testing > 0 || is_test(&m.attrs)),
            Item::Verbatim(tokens) => self.unread_tokens(tokens.clone()),
            _ if is_test(item_attrs(i)) => self.in_test(|finder| visit::visit_item(finder, i)),
            _ => visit::visit_item(self, i),
        }
    }

    fn visit_item_mod(&mut self, i: &'ast ItemMod) {
        if i.content.is_some() {
            self.inside.push(module_name(&i.ident));
            visit::visit_item_mod(self, i);
            self.inside.pop();
        } else {
            visit::visit_item_mod(self, i);
        }
    }

    fn visit_impl_item(&mut self, i: &'ast ImplItem) {
        if let ImplItem::Verbatim(tokens) = i {
            self.unread_tokens(tokens.clone());
        }
        if is_test(impl_item_attrs(i)) {
            self.in_test(|finder| visit::visit_impl_item(finder, i));
        } else {
            visit::visit_impl_item(self, i);
        }
    }

    fn visit_trait_item(&mut self, i: &'ast TraitItem) {
        if let TraitItem::Verbatim(tokens) = i {
            self.unread_tokens(tokens.clone());
        }
        if is_test(trait_item_attrs(i)) {
            self.in_test(|finder| visit::visit_trait_item(finder, i));
        } else {
            visit::visit_trait_item(self, i);
        }
    }

    fn visit_stmt(&mut self, i: &'ast Stmt) {
        let test = match i {
            Stmt::Local(l) => is_test(&l.attrs),
            Stmt::Macro(m) => is_test(&m.attrs),
            _ => false,
        };
        if test {
            self.in_test(|finder| visit::visit_stmt(finder, i));
        } else {
            visit::visit_stmt(self, i);
        }
    }

    /// An expression that a test attribute marks, such as a block statement, is a test context, as a statement is.
    fn visit_expr(&mut self, i: &'ast Expr) {
        if let Expr::Verbatim(tokens) = i {
            self.unread_tokens(tokens.clone());
        }
        if is_test(expr_attrs(i)) {
            self.in_test(|finder| visit::visit_expr(finder, i));
        } else {
            visit::visit_expr(self, i);
        }
    }

    fn visit_arm(&mut self, i: &'ast Arm) {
        if is_test(&i.attrs) {
            self.in_test(|finder| visit::visit_arm(finder, i));
        } else {
            visit::visit_arm(self, i);
        }
    }

    fn visit_field_value(&mut self, i: &'ast FieldValue) {
        if is_test(&i.attrs) {
            self.in_test(|finder| visit::visit_field_value(finder, i));
        } else {
            visit::visit_field_value(self, i);
        }
    }

    fn visit_variant(&mut self, i: &'ast Variant) {
        if is_test(&i.attrs) {
            self.in_test(|finder| visit::visit_variant(finder, i));
        } else {
            visit::visit_variant(self, i);
        }
    }

    fn visit_local(&mut self, i: &'ast Local) {
        if discards(&i.pat) {
            self.at(&i.let_token, "`let _ =` drops what it is given");
        }
        if ok_pattern(&i.pat)
            && let Some(init) = &i.init
            && let Some((_, diverge)) = &init.diverge
            && !refusal(diverge)
        {
            self.at(&i.let_token, "the `else` of `let Ok(..)` carries on");
        }
        visit::visit_local(self, i);
    }

    fn visit_expr_method_call(&mut self, i: &'ast ExprMethodCall) {
        let name = i.method.to_string();
        let refuses = matches!(i.args.first(), Some(Expr::Closure(c)) if refusal(&c.body));
        if DEFAULTING.contains(&name.as_str()) || (name == OK && i.args.is_empty()) || (name == OR_ELSE && !refuses) {
            self.at(
                &i.method,
                &format!("`{name}` takes a value for a failure or an absence"),
            );
        }
        visit::visit_expr_method_call(self, i);
    }

    fn visit_expr_assign(&mut self, i: &'ast ExprAssign) {
        if matches!(&*i.left, Expr::Infer(_)) {
            self.at(&*i.left, "`_ =` drops what it is given");
        }
        visit::visit_expr_assign(self, i);
    }

    fn visit_expr_call(&mut self, i: &'ast ExprCall) {
        if let Expr::Path(p) = &*i.func
            && defaulting_expr(p) == Some(OR_ELSE)
        {
            let refuses = matches!(i.args.iter().nth(1), Some(Expr::Closure(c)) if refusal(&c.body));
            if !refuses {
                self.at(&p.path, "`unwrap_or_else` takes a value for a failure or an absence");
            }
            for arg in &i.args {
                self.visit_expr(arg);
            }
            return;
        }
        visit::visit_expr_call(self, i);
    }

    fn visit_expr_path(&mut self, i: &'ast ExprPath) {
        if let Some(name) = defaulting_expr(i) {
            self.at(&i.path, &format!("`{name}` takes a value for a failure or an absence"));
        }
        visit::visit_expr_path(self, i);
    }

    fn visit_expr_match(&mut self, i: &'ast ExprMatch) {
        let has_ok = i.arms.iter().any(|arm| ok_pattern(&arm.pat));
        for arm in &i.arms {
            let carries_on = err_dropped(&arm.pat) || (has_ok && matches!(arm.pat, Pat::Wild(_)));
            if carries_on && !refusal(&arm.body) {
                self.at(&arm.pat, "an arm that drops an error and carries on");
            }
        }
        visit::visit_expr_match(self, i);
    }

    fn visit_expr_if(&mut self, i: &'ast ExprIf) {
        let mut conditions = Vec::new();
        lets(&i.cond, &mut conditions);
        for condition in conditions {
            if ok_pattern(&condition.pat) {
                if !i.else_branch.as_ref().is_some_and(|(_, e)| refusal(e)) {
                    self.at(&condition.let_token, "`if let Ok(..)` carries on where it is an error");
                }
            } else if err_dropped(&condition.pat) && !block_refusal(&i.then_branch) {
                self.at(&condition.let_token, "`if let Err(_)` drops an error and carries on");
            }
        }
        visit::visit_expr_if(self, i);
    }

    fn visit_expr_while(&mut self, i: &'ast ExprWhile) {
        let mut conditions = Vec::new();
        lets(&i.cond, &mut conditions);
        for condition in conditions {
            if ok_pattern(&condition.pat) {
                self.at(
                    &condition.let_token,
                    "`while let Ok(..)` ends on an error without saying it",
                );
            }
        }
        visit::visit_expr_while(self, i);
    }

    /// A macro whose arguments read as a list of expressions is read as one. The tokens of any other are searched, and
    /// a `mod` among them is unread.
    fn visit_macro(&mut self, i: &'ast Macro) {
        if i.path.segments.last().is_some_and(|segment| segment.ident == "include") {
            match include_path(&i.tokens) {
                IncludePath::Literal(file) => self.includes.push((file, self.testing > 0)),
                IncludePath::Generated => {}
                IncludePath::Unreadable => self.unread_include = true,
            }
            return;
        }
        match i.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            Ok(args) => {
                for arg in &args {
                    self.visit_expr(arg);
                }
            }
            // default: a macro that does not parse as a list of expressions is searched by its tokens, and a `mod` in
            // it is unread, as the comment above says.
            Err(_) => {
                self.unread_tokens(i.tokens.clone());
                self.scan(i.tokens.clone());
            }
        }
        visit::visit_macro(self, i);
    }
}

/// What the guard found in one source.
#[derive(Debug, Default)]
struct Scan {
    /// The line (from one) and what of each place that has no reason beside it, in order.
    missing: Vec<(usize, String)>,
    /// The modules the source declares as tests with `#[cfg(test)] mod name;`.
    test_mods: Vec<String>,
    /// The modules the source declares as tests with a `#[path]`: each by its place, and the text of its path.
    path_mods: Vec<(String, String)>,
    /// The modules it declares outside a test context, by place: they are test modules where a test file includes it.
    untested_mods: Vec<String>,
    /// The same of the modules it declares with a `#[path]`: each by its place, and the text of its path.
    untested_path_mods: Vec<(String, String)>,
    /// The files it brings in with `include!` and a string literal, each as written, with whether the `include!` stands
    /// in a test context of the source.
    includes: Vec<(String, bool)>,
    /// Whether the whole source is a test, by `#![cfg(test)]`.
    test: bool,
    /// Whether a file includes the source, so that its modules lie beside it as a `mod.rs`'s do (`apply_includes`).
    beside: bool,
}

/// Reads a source, or says why it does not parse. A test whole is a test module, so the modules it declares are test
/// modules too and are recorded; its findings are not checked. The source is lexed once, and its comment lines are read
/// from those tokens.
fn scan(text: &str) -> Result<Scan, String> {
    let source = parse_source(text)?;
    let test = is_test(&source.file.attrs);
    let mut finder = Finder {
        testing: usize::from(test),
        ..Finder::default()
    };
    finder.visit_file(&source.file);
    refuse_unread(&finder)?;
    if test {
        return Ok(Scan {
            test,
            test_mods: finder.test_mods,
            path_mods: finder.path_mods,
            untested_mods: finder.untested_mods,
            untested_path_mods: finder.untested_path_mods,
            includes: finder.includes,
            ..Scan::default()
        });
    }
    // The comment lines are needed only to say whether a finding has its reason beside it, so a source with no finding
    // gets none built.
    let mut missing: Vec<(usize, String)> = if finder.found.is_empty() {
        Vec::new()
    } else {
        let blanked = comment_lines(source.content, source.stream);
        let lines: Vec<&str> = blanked.split('\n').collect();
        (finder.found.into_iter())
            .filter(|(line, _)| !reasoned(&lines, *line))
            .collect()
    };
    missing.sort();
    missing.dedup_by_key(|(line, _)| *line);
    Ok(Scan {
        missing,
        test_mods: finder.test_mods,
        path_mods: finder.path_mods,
        untested_mods: finder.untested_mods,
        untested_path_mods: finder.untested_path_mods,
        includes: finder.includes,
        test: false,
        beside: false,
    })
}

/// The pathspec that leaves out what a pathspec takes in, with its magic kept.
fn excluding(spec: &str) -> String {
    match spec.strip_prefix(":(").and_then(|rest| rest.split_once(')')) {
        Some((magic, path)) => format!(":(exclude,{magic}){path}"),
        None => format!(":(exclude){spec}"),
    }
}

/// The paths of the project's tests its declaration names, or why they cannot be read.
fn declared_tests(declaration: &str) -> Result<Vec<String>, String> {
    let table: toml::Table = toml::from_str(declaration).map_err(|e| format!("it does not parse: {e}"))?;
    let paths = (table
        .get("tests")
        .and_then(|t| t.get("paths"))
        .and_then(|p| p.as_array()))
    .ok_or("it has no `[tests]` with `paths`")?;
    let paths = (paths.iter())
        .map(|p| {
            p.as_str()
                .map(str::to_string)
                .ok_or("a path of `[tests].paths` is not a text")
        })
        .collect::<Result<Vec<String>, _>>()?;
    if paths.is_empty() {
        return Err("`[tests].paths` is empty".to_string());
    }
    Ok(paths)
}

/// The files `git` tracks that the pathspecs take in, each under `root`; the guard stops where git fails, lists none,
/// or has no pathspec to give.
#[expect(
    clippy::disallowed_methods,
    reason = "the crate's checks run only in the engine's tests, so a git that hangs here holds a test and never the engine; the crate is built on `carry_base`, beneath the entry in `carry` (decision the-checks-of-the-guards-are-the-code-of-a-crate-outside-the-test-paths)"
)]
pub(crate) fn tracked(root: &Path, specs: &[String]) -> Vec<PathBuf> {
    assert!(
        !specs.is_empty(),
        "git ls-files with no pathspec lists every file; the guard gives it one"
    );
    let mut args = vec!["ls-files", "-z", "--"];
    args.extend(specs.iter().map(String::as_str));
    let listed = programs::git(Git::Read, root, &[], &args)
        .output()
        .unwrap_or_else(|e| panic!("git ls-files: {e}"));
    assert!(
        listed.status.success(),
        "git ls-files failed: {}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let files: Vec<PathBuf> = (listed.stdout.split(|b| *b == 0))
        .filter(|name| !name.is_empty())
        .map(|name| {
            root.join(String::from_utf8(name.to_vec()).unwrap_or_else(|e| panic!("git ls-files gave a name: {e}")))
        })
        .collect();
    assert!(!files.is_empty(), "git ls-files lists no source for {specs:?}");
    files
}

/// Whether a pathspec of the declaration names tests by its pattern: a file whose last part is `tests.rs`, or a
/// `tests/**` directory. Only the last parts count, so `latests.rs` names no tests.
fn names_tests(spec: &str) -> bool {
    // default: a pathspec with no magic in front of its path is the path itself.
    let path = spec.rsplit_once(')').map_or(spec, |(_, path)| path);
    let mut parts = path.rsplit('/');
    matches!(
        (parts.next(), parts.next()),
        (Some("tests.rs"), _) | (Some("**"), Some("tests"))
    )
}

/// Every Rust source of the crates that the declaration does not name as tests by a pattern.
pub(crate) fn sources(root: &Path) -> Vec<PathBuf> {
    let declaration = text_of(&root.join("wf-agents.toml"));
    let tests = declared_tests(&declaration).unwrap_or_else(|why| panic!("wf-agents.toml: {why}"));
    sources_of(root, &tests)
}

/// The sources of the crates that the declared test paths `tests` do not name by a pattern.
fn sources_of(root: &Path, tests: &[String]) -> Vec<PathBuf> {
    let mut specs = vec![":(glob)crates/**/*.rs".to_string()];
    specs.extend(
        tests
            .iter()
            .filter(|spec| names_tests(spec))
            .map(|spec| excluding(spec)),
    );
    tracked(root, &specs)
}

/// Each of `files` read and scanned, or the guard stopped where any cannot be read, naming each.
fn read_scans(files: &[PathBuf]) -> Vec<(&PathBuf, Scan)> {
    read_each(files, |text| Some(scan(text)))
}

/// The scan of each of `files` that `read` gives one for, in the order of `files`; `read` gives none for a source it
/// passes over. The sources are read and scanned on as many threads as the machine has, the largest first, each
/// thread taking the next source as it finishes one: a source is read by one thread alone and its scan does not depend
/// on another's, so the result is the sequential one. The guard stops where a source cannot be read or `read` refuses
/// it, with a line `<path>: <why>` for each such source in the order of `files`; a thread that panics gives its panic
/// to the caller.
fn read_each(files: &[PathBuf], read: impl Fn(&str) -> Option<Result<Scan, String>> + Sync) -> Vec<(&PathBuf, Scan)> {
    // default: where the machine does not say how many threads it has, one thread reads the sources, and the result
    // is the same.
    let available = std::thread::available_parallelism().map_or(1, usize::from);
    let threads = available.min(files.len()).max(1);
    // default: a source whose size cannot be read counts as empty and is read last; the read that follows names it
    // if it fails.
    let size = |path: &PathBuf| std::fs::metadata(path).map_or(0, |meta| meta.len());
    let mut order: Vec<usize> = (0..files.len()).collect();
    order.sort_by_key(|&index| std::cmp::Reverse(size(&files[index])));
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done: Vec<(usize, Result<Option<Scan>, String>)> = Vec::new();
        while let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            let path = &files[index];
            let outcome = match std::fs::read_to_string(path) {
                Ok(text) => match read(&text) {
                    Some(Ok(one)) => Ok(Some(one)),
                    Some(Err(why)) => Err(format!("{}: {why}", path.display())),
                    None => Ok(None),
                },
                Err(e) => Err(format!("{}: {e}", path.display())),
            };
            done.push((index, outcome));
        }
        done
    };
    let mut outcomes: Vec<(usize, Result<Option<Scan>, String>)> = Vec::with_capacity(files.len());
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        for handle in handles {
            match handle.join() {
                Ok(done) => outcomes.extend(done),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
    });
    outcomes.sort_by_key(|(index, _)| *index);
    let mut scanned = Vec::new();
    let mut refused = Vec::new();
    for (index, outcome) in outcomes {
        match outcome {
            Ok(Some(one)) => scanned.push((&files[index], one)),
            Ok(None) => {}
            Err(why) => refused.push(why),
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
    scanned
}

/// The modules a source declares as tests, and whether it is a test whole, as `scan` gives them. The tokens are read,
/// and only the top-level items that hold the word `mod` are parsed, each from its own tokens and not from their printed
/// text. A source whose tokens or items cannot be read is an error, which stops the guard on its file.
fn read_declarations(text: &str) -> Result<Scan, String> {
    // A shebang line is no token of the source, as rustc takes it: the line is left out.
    let body = if is_shebang_line(text) {
        // default: a shebang line with no line end is the whole text, and nothing follows it.
        text.split_once('\n').map_or("", |(_, rest)| rest)
    } else {
        text
    };
    let stream: TokenStream = body
        .parse()
        .map_err(|_| "its tokens cannot be read; the guard stops here".to_string())?;
    let mut tokens: Vec<TokenTree> = stream.into_iter().collect();
    refuse_unreadable_tokens(&tokens)?;
    let mut at = 0;
    let mut test = false;
    while let Some((true, group)) = attribute_at(&tokens, at) {
        let file = attribute_file(true, group).ok_or("an inner attribute cannot be read; the guard stops here")?;
        test |= is_test(&file.attrs);
        at += 3;
    }
    let mut scan = Scan {
        test,
        ..Scan::default()
    };
    for piece in items(tokens.split_off(at)) {
        let stream: TokenStream = piece.into_iter().collect();
        if !(holds_word(stream.clone(), "mod") || holds_word(stream.clone(), "include")) {
            continue;
        }
        let file: File = syn::parse2(stream).map_err(|why| format!("an item cannot be read: {why}"))?;
        let mut finder = Finder {
            testing: usize::from(test),
            ..Finder::default()
        };
        finder.visit_file(&file);
        refuse_unread(&finder)?;
        scan.test_mods.extend(finder.test_mods);
        scan.path_mods.extend(finder.path_mods);
        scan.untested_mods.extend(finder.untested_mods);
        scan.untested_path_mods.extend(finder.untested_path_mods);
        scan.includes.extend(finder.includes);
    }
    Ok(scan)
}

/// Whether the first line of a source is a shebang line, as rustc takes it: a `#!` that no attribute follows. After
/// `#!`, rustc skips the white space and the comments that are not doc comments; a `[` next makes the line Rust code.
/// A doc comment is not skipped, so it ends the shebang line.
fn is_shebang_line(text: &str) -> bool {
    let Some(mut rest) = text.strip_prefix("#!") else {
        return false;
    };
    loop {
        let white = white_space_len(rest.as_bytes(), 0);
        if white > 0 {
            rest = &rest[white..];
        } else if rest.starts_with("//") && !is_line_doc(rest) {
            // default: a line comment with no line end is the last one, and nothing follows it.
            rest = rest.split_once('\n').map_or("", |(_, after)| after);
        } else if rest.starts_with("/*") && !is_block_doc(rest) {
            rest = after_block_comment(rest);
        } else {
            break;
        }
    }
    !rest.starts_with('[')
}

/// Whether a line comment that `rest` begins with is a doc comment, `//!` or `///` but not `////`.
fn is_line_doc(rest: &str) -> bool {
    rest.starts_with("//!") || (rest.starts_with("///") && !rest.starts_with("////"))
}

/// Whether a block comment that `rest` begins with is a doc comment, `/*!` or `/**` but not `/**/` or `/***`.
fn is_block_doc(rest: &str) -> bool {
    rest.starts_with("/*!") || (rest.starts_with("/**") && !rest.starts_with("/**/") && !rest.starts_with("/***"))
}

/// The text after the block comment that `text` begins with. Block comments nest, as rustc's do, and a comment that is
/// never closed takes the rest of the text.
fn after_block_comment(text: &str) -> &str {
    let mut depth = 0usize;
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with("/*") {
            depth += 1;
            at += 2;
        } else if rest.starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return &text[at..];
            }
        } else {
            // default: the text is not empty here, so a character is read; this only keeps the loop moving one byte
            // at the end of the text.
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    ""
}

/// The words that begin an item. A brace group at the top of a source ends an item when one of these, or a `#` or
/// `pub`, follows it.
const ITEM_WORDS: &[&str] = &[
    "pub",
    "fn",
    "mod",
    "use",
    "const",
    "static",
    "struct",
    "enum",
    "union",
    "impl",
    "trait",
    "type",
    "extern",
    "unsafe",
    "async",
    "macro_rules",
];

/// The attribute that begins at `tokens[at]`, if one does: `#` and a bracket group, or `#!` and one. It gives whether
/// the attribute is inner, and its bracket group.
fn attribute_at(tokens: &[TokenTree], at: usize) -> Option<(bool, &Group)> {
    let TokenTree::Punct(hash) = tokens.get(at)? else {
        return None;
    };
    if hash.as_char() != '#' {
        return None;
    }
    match tokens.get(at + 1)? {
        TokenTree::Group(group) if group.delimiter() == Delimiter::Bracket => Some((false, group)),
        TokenTree::Punct(bang) if bang.as_char() == '!' => match tokens.get(at + 2)? {
            TokenTree::Group(group) if group.delimiter() == Delimiter::Bracket => Some((true, group)),
            _ => None,
        },
        _ => None,
    }
}

/// The attribute `#[..]` or `#![..]`, read by the parser as a file of its own. An outer attribute is followed by a
/// function, so that it has an item to belong to. None where the parser does not read it.
fn attribute_file(inner: bool, group: &Group) -> Option<File> {
    let head = if inner { "#!" } else { "#" };
    // default: an attribute the parser does not read is no file, which the doc above says in its `None`.
    syn::parse_file(&format!("{head}[{}]\nfn probe() {{}}", group.stream())).ok()
}

/// Stops on a `cfg` attribute at any depth of the tokens with more atoms than `TEST_CFG_ATOMS`, and on a `cfg_attr` the
/// guard cannot follow, as `parse_source` stops on a parsed file. An attribute the parser does not read holds no
/// predicate the guard reads, so the walk goes on past it. The walk recurses into every token group, so a macro's
/// tokens are checked too. `parse_source` reaches them through `Unreadable::visit_macro`, which calls this walk, so
/// both readings refuse the same macro tokens. The walk also reads the tokens of an item that the parser keeps as
/// tokens, which a parsed file does not visit, so a file the default check passes can stop the module check here. That
/// stop names the file, and it is taken on purpose: the guard fails closed.
fn refuse_unreadable_tokens(tokens: &[TokenTree]) -> Result<(), String> {
    for (at, token) in tokens.iter().enumerate() {
        if let Some((inner, group)) = attribute_at(tokens, at) {
            let names_cfg = matches!(
                group.stream().into_iter().next(),
                Some(TokenTree::Ident(word)) if word == "cfg" || word == "cfg_attr"
            );
            if names_cfg && let Some(file) = attribute_file(inner, group) {
                refuse_unreadable_cfg(&file)?;
            }
        }
        if let TokenTree::Group(group) = token {
            refuse_unreadable_tokens(&inside(group))?;
        }
    }
    Ok(())
}

/// The tokens inside a group.
fn inside(group: &Group) -> Vec<TokenTree> {
    group.stream().into_iter().collect()
}

/// The pieces of the top-level tokens. A piece ends after a `;` at the top, which ends an item, and after a brace group
/// that a token beginning an item follows. So a piece is one or more whole items, and no item is cut across two pieces;
/// a brace group followed by anything else stays in its piece.
fn items(tokens: Vec<TokenTree>) -> Vec<Vec<TokenTree>> {
    let mut pieces = Vec::new();
    let mut piece = Vec::new();
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        let ends = match &token {
            TokenTree::Punct(mark) => mark.as_char() == ';',
            TokenTree::Group(group) => group.delimiter() == Delimiter::Brace && begins_item(tokens.peek()),
            TokenTree::Ident(_) | TokenTree::Literal(_) => false,
        };
        piece.push(token);
        if ends {
            pieces.push(std::mem::take(&mut piece));
        }
    }
    if !piece.is_empty() {
        pieces.push(piece);
    }
    pieces
}

/// Whether a token begins an item: a `#`, or one of `ITEM_WORDS`.
fn begins_item(token: Option<&TokenTree>) -> bool {
    match token {
        Some(TokenTree::Punct(mark)) => mark.as_char() == '#',
        Some(TokenTree::Ident(word)) => ITEM_WORDS.iter().any(|w| word == *w),
        _ => false,
    }
}

/// Whether the tokens hold the word `wanted` at any depth. A module is declared with `mod` and a file is brought in
/// with `include`, so tokens without either declare no module and bring in no file. `mod` is wider than `mod name;`,
/// which takes in a `mod $name;` of a macro as well.
fn holds_word(tokens: TokenStream, wanted: &str) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(word) => word == wanted,
        TokenTree::Group(group) => holds_word(group.stream(), wanted),
        _ => false,
    })
}

/// Whether the tokens hold an `include!` call at any depth: the word `include` and then a `!` of its own (not the
/// start of `!=`). The word alone is a name, which a macro may use for a field or a variable.
fn holds_include_call(tokens: TokenStream) -> bool {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let own_bang = |at: usize| match tokens.get(at) {
        Some(TokenTree::Punct(bang)) => bang.as_char() == '!' && bang.spacing() == Spacing::Alone,
        _ => false,
    };
    tokens.iter().enumerate().any(|(at, token)| match token {
        TokenTree::Ident(word) => word == "include" && own_bang(at + 1),
        TokenTree::Group(group) => holds_include_call(group.stream()),
        _ => false,
    })
}

/// What the argument of an `include!` names.
enum IncludePath {
    /// A string literal: the file it names, as written, taken from the directory of the file that holds the call.
    Literal(String),
    /// `concat!(env!("OUT_DIR"), ..)`: a file a build script writes outside the repository, which holds no module the
    /// repository tracks.
    Generated,
    /// Any other argument: which file it names is not read.
    Unreadable,
}

fn include_path(tokens: &TokenStream) -> IncludePath {
    // default: an argument that is no string literal is tried as the generated-file form, and one that is neither is
    // `Unreadable`, which stops the guard on the file.
    if let Ok(file) = syn::parse2::<syn::LitStr>(tokens.clone()) {
        IncludePath::Literal(file.value())
    } else if syn::parse2::<Expr>(tokens.clone()).is_ok_and(|expr| out_dir_file(&expr)) {
        IncludePath::Generated
    } else {
        IncludePath::Unreadable
    }
}

/// Whether an expression is `concat!(env!("OUT_DIR"), "..", ..)`: the directory a build script writes into, then only
/// string literals.
fn out_dir_file(expr: &Expr) -> bool {
    let Expr::Macro(call) = expr else {
        return false;
    };
    if !call.mac.path.is_ident("concat") {
        return false;
    }
    (call.mac)
        .parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
        .is_ok_and(|args| {
            let mut args = args.iter();
            args.next().is_some_and(is_out_dir) && args.all(is_string)
        })
}

fn is_out_dir(expr: &Expr) -> bool {
    matches!(expr, Expr::Macro(call) if call.mac.path.is_ident("env")
        && call.mac.parse_body::<syn::LitStr>().is_ok_and(|name| name.value() == "OUT_DIR"))
}

fn is_string(expr: &Expr) -> bool {
    matches!(expr, Expr::Lit(ExprLit { lit: Lit::Str(_), .. }))
}

/// Whether a source may call `include!`: the word `include` and then a `!`, past the white space and comments Rust
/// allows between them. A superset of the sources `read_declarations` finds an `include!` in, so a source that fails
/// it holds none; `include_str!` and `include_bytes!` bring in no Rust source and do not pass.
fn calls_include(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.match_indices("include")
        .any(|(at, word)| bytes.get(gap(bytes, at + word.len())) == Some(&b'!'))
}

/// The name of a module as its file is named: the identifier without the `r#` of a raw one, so `mod r#type;` loads
/// `type.rs`.
fn module_name(ident: &syn::Ident) -> String {
    let spelled = ident.to_string();
    // default: a name with no `r#` in front of it is itself.
    spelled.strip_prefix("r#").unwrap_or(spelled.as_str()).to_string()
}

/// Refuses a source whose visit met a `mod` in tokens the guard does not read, as `scan` does. Whether such a module is
/// a test is not read from those tokens, so the guard names the file and stops.
fn refuse_unread(finder: &Finder) -> Result<(), String> {
    if finder.unread {
        return Err(
            "a `mod` in a macro or in code the parser keeps as tokens cannot be read; the guard stops here".into(),
        );
    }
    if finder.unread_include {
        return Err(
            "an `include!` in a macro or in code the parser keeps as tokens, or with a path that is no string literal, \
             cannot be read; the guard stops here"
                .into(),
        );
    }
    Ok(())
}

/// A file that an `include!` brings in, and whether every `include!` of it stands in a test context.
struct Included {
    file: PathBuf,
    test: bool,
}

/// Each source of `all` whose text `wanted` passes, read for the modules it declares and the files it includes, or the
/// guard stopped where any cannot be read, naming each. A source is read from its text once, on every thread
/// (`read_each`).
fn read_passing(all: &[PathBuf], wanted: impl Fn(&str) -> bool + Sync) -> Vec<(&PathBuf, Scan)> {
    read_each(all, |text| wanted(text).then(|| read_declarations(text)))
}

/// The files that the `include!`s of the sources `scanned` hold (each with a string literal for its path, from the
/// directory of the file that holds the call), each with whether it is a test context: every `include!` of it stands in
/// one, which is a test-marked item, a source that is a test whole, a source outside `files` (the sources no test path
/// names, so a source in a test path), or a file that is a test context itself. What is built outside tests as well is
/// code. `all` is every Rust source of the crates, test paths included, since a test path may include a file that is
/// no test. The guard stops where an `include!` cannot be read or brings in a file that is not in `all`; an `include!`
/// of a file `OUT_DIR` holds is none of these, as that file lies outside the repository. `scanned` holds each source
/// of `all` that may call `include!`, read.
fn includes(scanned: &[(&PathBuf, Scan)], all: &[PathBuf], files: &[PathBuf]) -> Vec<Included> {
    let includers: Vec<(&PathBuf, &Scan)> = (scanned.iter())
        .filter(|(_, one)| !one.includes.is_empty())
        .map(|(path, one)| (*path, one))
        .collect();
    // The sources that are tests by themselves: a test whole, or one that the declaration names as a test.
    let base: BTreeSet<PathBuf> = (includers.iter())
        .filter(|(path, one)| one.test || !files.contains(path))
        .map(|(path, _)| (*path).clone())
        .collect();
    // The listing's paths may spell `..` in their root, so a file is found by its path without `..` parts.
    let known: BTreeMap<PathBuf, &PathBuf> = all.iter().map(|path| (lexical(path), path)).collect();
    // Each `include!`: its includer, the file it brings in, and whether it stands in a test item of the includer.
    let mut edges: Vec<(&PathBuf, PathBuf, bool)> = Vec::new();
    for (path, one) in &includers {
        let dir = path
            .parent()
            .unwrap_or_else(|| panic!("{}: a source with no directory", path.display()));
        for (written, in_test) in &one.includes {
            let file = known.get(&lexical(&dir.join(written))).unwrap_or_else(|| {
                panic!(
                    "{}: `include!(\"{written}\")` brings in a file that is no Rust source the guard reads under \
                     `crates/`, so the modules in it cannot be read",
                    path.display()
                )
            });
            edges.push((*path, (*file).clone(), *in_test));
        }
    }
    // A file is a test context where every `include!` of it stands in one: in a test item, or in a file that is one
    // (what a test context includes is test code, and so is what that includes). A file that a non-test context also
    // includes is built outside tests, so its modules are code. Start from every included file and take out each that
    // some `include!` of it does not make one, until none is left to take out; a cycle of includes is then a test
    // context where something in it is.
    let mut test: BTreeSet<PathBuf> = (edges.iter()).map(|(_, file, _)| file.clone()).collect();
    test.extend(base.iter().cloned());
    loop {
        let out: Vec<PathBuf> = (test.iter())
            .filter(|file| !base.contains(*file))
            .filter(|file| {
                (edges.iter())
                    .filter(|(_, to, _)| to == *file)
                    .any(|(from, _, in_test)| !(*in_test || test.contains(*from)))
            })
            .cloned()
            .collect();
        if out.is_empty() {
            break;
        }
        for file in &out {
            test.remove(file);
        }
    }
    let targets: BTreeSet<PathBuf> = edges.iter().map(|(_, file, _)| file.clone()).collect();
    (targets.into_iter())
        .map(|file| Included {
            test: test.contains(&file),
            file,
        })
        .collect()
}

/// Gives each scanned source that a file includes the place an included file holds its modules in, beside it as a
/// `mod.rs`'s are (rustc's rule for `include!`), and, where a test context includes it, makes the modules it declares
/// test modules.
fn apply_includes(scanned: &mut [(&PathBuf, Scan)], included: &[Included]) {
    for (path, one) in scanned {
        let Some(of) = included.iter().find(|included| included.file == **path) else {
            continue;
        };
        one.beside = true;
        if of.test {
            let (mods, path_mods) = (
                std::mem::take(&mut one.untested_mods),
                std::mem::take(&mut one.untested_path_mods),
            );
            one.test_mods.extend(mods);
            one.path_mods.extend(path_mods);
        }
    }
}

/// The entries that the test modules the scanned sources declare with `#[cfg(test)] mod name;` name: for each, the
/// file `name.rs` beside the source and the directory `name`, which holds the modules of `name` (a directory entry
/// takes each file under it).
fn test_entries(scanned: &[(&PathBuf, Scan)]) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = Vec::new();
    for (path, one) in scanned {
        // A crate root (the file of a target), a `mod.rs` and an included file look for the modules they declare in
        // their own directory.
        let base = if mod_rs(path) || one.beside {
            path.parent().map(Path::to_path_buf)
        } else {
            path.parent().zip(path.file_stem()).map(|(p, s)| p.join(s))
        };
        let Some(base) = base else { continue };
        for module in &one.test_mods {
            entries.push(base.join(format!("{module}.rs")));
            entries.push(base.join(module));
        }
    }
    entries
}

/// The place of each source that has no reason beside what needs one, as `path:line: what`, over `files`.
fn unreasoned(root: &Path, files: &[PathBuf], included: &[Included]) -> Vec<String> {
    let mut scanned = read_scans(files);
    apply_includes(&mut scanned, included);
    let test_files = test_entries(&scanned);
    findings(root, &scanned, &test_files)
}

/// The place of each scanned source that has no reason beside what needs one, as `path:line: what`. A source that is a
/// test, or that one of `test_files` names, is passed over.
fn findings(root: &Path, scanned: &[(&PathBuf, Scan)], test_files: &[PathBuf]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, one) in scanned {
        if one.test || test_files.iter().any(|t| path.starts_with(t)) {
            continue;
        }
        // default: a path outside the root is shown whole.
        let at = path.strip_prefix(root).unwrap_or(path).display().to_string();
        for (line, what) in &one.missing {
            found.push(format!("{at}:{line}: {what}"));
        }
    }
    found
}

/// The text of the `#[path]` attribute among `attrs`, if there is one; a value that is not a text gives an empty text.
fn path_attr(attrs: &[Attribute]) -> Option<String> {
    attrs
        .iter()
        .find(|attr| attr.path().is_ident("path"))
        .map(|attr| match &attr.meta {
            Meta::NameValue(MetaNameValue {
                value: Expr::Lit(ExprLit {
                    lit: Lit::Str(text), ..
                }),
                ..
            }) => text.value(),
            _ => String::new(),
        })
}

/// The name of `path` itself when `up` is 0, else of the directory `up` steps above it, where 1 is the directory it is
/// in; empty where there is none.
fn dir_name(path: &Path, up: usize) -> &str {
    path.ancestors()
        .nth(up)
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        // default: a path with no such ancestor, or a name that is no text, has no directory name; the empty name
        // equals none.
        .unwrap_or("")
}

/// Whether a source is a mod-rs file, as the Rust reference names them, so that its modules are in its own directory:
/// a `mod.rs`, a `build.rs`, or a crate root. A crate root is `src/lib.rs` or `src/main.rs` of a package (see
/// `in_package_src`), a file of a target directory (see `target_dir`), or a `main.rs` in a directory of such a target.
fn mod_rs(path: &Path) -> bool {
    let name = dir_name(path, 0);
    match name {
        "mod.rs" => true,
        // A build script is the `build.rs` of a package, which has its `Cargo.toml` beside it. A `build.rs` in a target
        // directory is the root of that target, as its other files are. Any other `build.rs`, such as
        // `src/cli/build.rs`, is a module.
        "build.rs" => target_dir(path, 1) || path.parent().is_some_and(is_package),
        "lib.rs" => in_package_src(path) || target_dir(path, 1),
        "main.rs" => in_package_src(path) || target_dir(path, 1) || target_dir(path, 2),
        _ => target_dir(path, 1),
    }
}

/// Whether a file is in the `src` of a package, where its crate root is: the directory of the file is `src`, and the
/// directory above that is a package (see `is_package`). A `src` directory of no package is a module's name, as the
/// `lib.rs` in `src/x/src` is.
fn in_package_src(path: &Path) -> bool {
    dir_name(path, 1) == "src" && path.ancestors().nth(2).is_some_and(is_package)
}

/// Whether the directory `up` steps above `path` (1 is the directory of `path`) is one of Cargo's target directories:
/// `examples`, `benches` or `tests` directly in a package, or `bin` in the `src` of a package. Cargo finds those only
/// beside a package's `Cargo.toml`, so a directory of those names inside a module, such as `src/net/examples`, is no
/// target. The package is looked for on disk, as the rule for `build.rs` looks for its `Cargo.toml`.
fn target_dir(path: &Path, up: usize) -> bool {
    match dir_name(path, up) {
        "examples" | "benches" | "tests" => path.ancestors().nth(up + 1).is_some_and(is_package),
        "bin" => dir_name(path, up + 1) == "src" && path.ancestors().nth(up + 2).is_some_and(is_package),
        _ => false,
    }
}

/// Whether a directory is a Cargo package: it has a `Cargo.toml` beside it. An empty path is no directory, and
/// `join` on it would look at the current directory.
fn is_package(dir: &Path) -> bool {
    !dir.as_os_str().is_empty() && dir.join("Cargo.toml").is_file()
}

/// The directory that a `#[path]` in the module `place` of `path` is taken from, as the Rust reference gives it. A
/// module that is not inside an inline module takes it from the file's directory, whatever the file. Inside inline
/// modules it is the file's directory for a mod-rs file, and that directory with the file's name for any other file,
/// then the inline modules around the module, each as a directory.
fn path_base(path: &Path, place: &str, beside: bool) -> PathBuf {
    // default: a path with no parent directory is read as from the empty path, the directory of nothing.
    let dir = path.parent().unwrap_or(Path::new(""));
    // default: a place with no parent has no inline module around it, which the empty path says.
    let inline = Path::new(place).parent().unwrap_or(Path::new(""));
    if inline.as_os_str().is_empty() {
        return dir.to_path_buf();
    }
    let base = match path.file_stem() {
        Some(stem) if !mod_rs(path) && !beside => dir.join(stem),
        _ => dir.to_path_buf(),
    };
    base.join(inline)
}

/// The test modules that a source declares with `#[cfg(test)]` and a `#[path]` to a file that is not one of `declared`
/// (the test paths the declaration names), each as `file: name`, from `root`, where `name` is the module's place. The
/// guard does not read such a file as a test module, so each fails the check. The file is `path_base` joined with the
/// path, with the `..` parts taken off.
fn path_test_modules(root: &Path, scanned: &[(&PathBuf, Scan)], declared: &[PathBuf]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, one) in scanned {
        for (place, target) in &one.path_mods {
            let file = lexical(&path_base(path, place, one.beside).join(target));
            if declared.iter().any(|test_path| lexical(test_path) == file) {
                continue;
            }
            // default: a path outside the root is shown whole.
            let at = path.strip_prefix(root).unwrap_or(path).display().to_string();
            found.push(format!("{at}: `{place}`"));
        }
    }
    found
}

/// The path with each `..` taken off the part before it, without touching the file system.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// The files of `all` that a test module names (a file entry, or a file under a directory entry). `all` is the sources
/// the guard reads, which leave out the files a pattern names as tests, so each of these is a test module that no
/// pattern of the declaration names.
fn undeclared_test_modules(entries: &[PathBuf], all: &[PathBuf]) -> Vec<PathBuf> {
    all.iter()
        .filter(|path| entries.iter().any(|entry| path.starts_with(entry)))
        .cloned()
        .collect()
}

/// Whether a source may declare a test module, or be a test whole by an inner `#![cfg(..)]`, so that it is worth
/// parsing. A test module is declared in a test build: by an attribute with the word `test` (`#[cfg(test)]`,
/// `#[test]`), or inside an item such an attribute marks, with or without an attribute of its own. So a source passes
/// when it has the word `test` and some `mod name;` declaration. Every declaration that `scan` records passes: each is
/// in such a source. A source that fails declares no test module.
fn may_declare_test_module(text: &str) -> bool {
    let bytes = text.as_bytes();
    // A `cfg_attr` can put a module under a condition without the word `test`, which the guard refuses.
    ((text.contains("test") || text.contains("cfg_attr"))
        && text.match_indices("mod").any(|(at, _)| declares_module_from(bytes, at)))
        || inner_cfg_attribute(text)
}

/// Whether a source has an inner attribute `#![cfg(..)]`, with the white space and comments Rust allows inside it. The
/// prefilter passes each such source; `scan` decides whether the predicate holds only in a test build. Only the `#`
/// characters are visited, found by the text search, so the cost is per `#` and not per byte of the source.
fn inner_cfg_attribute(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.match_indices('#').any(|(at, _)| {
        let bang = gap(bytes, at + 1);
        bytes.get(bang) == Some(&b'!') && {
            let open = gap(bytes, bang + 1);
            bytes.get(open) == Some(&b'[') && bytes[gap(bytes, open + 1)..].starts_with(b"cfg")
        }
    })
}

/// Whether `mod name;` follows the keyword `mod` at `from`, past white space and comments. The search finds the keyword
/// itself, so a visibility before it (`pub`, `pub(..)`) is no part of what is read here.
fn declares_module_from(bytes: &[u8], from: usize) -> bool {
    // `mod` is a word of its own unless a name follows it at once: white space after it is not a name.
    let joined = bytes.get(from + 3).is_some_and(|byte| is_name_byte(*byte)) && white_space_len(bytes, from + 3) == 0;
    if joined {
        return false;
    }
    let mut i = gap(bytes, from + 3);
    if bytes[i..].starts_with(b"r#") {
        i += 2;
    }
    // A macro's `mod $name;` names its module by a metavariable, which the guard cannot read but must see.
    if bytes.get(i) == Some(&b'$') {
        i += 1;
    }
    let name = i;
    while bytes.get(i).is_some_and(|byte| is_name_byte(*byte)) {
        i += 1;
    }
    i > name && bytes.get(gap(bytes, i)) == Some(&b';')
}

/// The index just past the white space and the comments from `i`: `//` to the end of the line, and `/* */` blocks,
/// which nest.
fn gap(bytes: &[u8], mut i: usize) -> usize {
    loop {
        let blank = white_space_len(bytes, i);
        if blank > 0 {
            i += blank;
        } else if bytes[i..].starts_with(b"//") {
            i = bytes[i..]
                .iter()
                .position(|byte| *byte == b'\n')
                // default: a line comment with no line end runs to the end of the text.
                .map_or(bytes.len(), |at| i + at + 1);
        } else if bytes[i..].starts_with(b"/*") {
            let mut depth = 0;
            while i < bytes.len() {
                if bytes[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if bytes[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else {
            return i;
        }
    }
}

/// The length in bytes of the white space at `i`, which Rust takes between tokens: the character that begins at `i`,
/// when it is one of those (`white_space::separates_tokens`), in UTF-8. Zero where there is none.
fn white_space_len(bytes: &[u8], i: usize) -> usize {
    let Some(&first) = bytes.get(i) else {
        return 0;
    };
    if first.is_ascii() {
        return usize::from(white_space::separates_tokens(char::from(first)));
    }
    // The length of a character comes from its first byte; a byte that begins no character, such as a continuation
    // byte, is no white space.
    let width = match first {
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return 0,
    };
    bytes
        .get(i..i + width)
        // default: bytes that are no character of the text are no white space, as the doc above says.
        .and_then(|whole| std::str::from_utf8(whole).ok())
        .and_then(|text| text.chars().next())
        .filter(|c| white_space::separates_tokens(*c))
        // default: no white space at this place is a length of zero, as the doc above says.
        .map_or(0, char::len_utf8)
}

/// Whether a byte can be part of a name: an identifier's letters, digits and `_`, and every byte of a non-ASCII
/// character, which Rust allows in a name, so that a name written in Unicode is not cut short.
fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

/// The failures of the test-module check, each a block of text: the test modules that follow neither name (a file
/// entry or a file under a directory entry, and a source that is a test whole by its `#![cfg(..)]`, wherever it is
/// declared), and the `#[path]` test modules whose file is no test path. `all` is every Rust source of the crates, test
/// paths included, and `files` the sources that are not test paths; `declared` holds the test paths. A test file is a
/// test path by its name only, so a `#[path]` in one still names a test module, and `all` is what it is read from.
fn test_module_failures(root: &Path, all: &[PathBuf], files: &[PathBuf], declared: &[PathBuf]) -> Vec<String> {
    // A source that may call `include!` is read too, since a test path may hold nothing but an `include!`.
    let mut scanned = read_passing(all, |text| may_declare_test_module(text) || calls_include(text));
    let included = includes(&scanned, all, files);
    // A file a test context includes declares test modules by any `mod name;` in it, so the prefilter does not pass
    // over it: where it is not read yet, it is read now.
    for path in all {
        if included.iter().any(|of| of.test && of.file == *path) && !scanned.iter().any(|(read, _)| *read == path) {
            let one = read_declarations(&text_of(path)).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
            scanned.push((path, one));
        }
    }
    apply_includes(&mut scanned, &included);
    let entries = test_entries(&scanned);
    let mut outside = undeclared_test_modules(&entries, files);
    for (path, one) in &scanned {
        if one.test && files.contains(*path) && !outside.contains(*path) {
            outside.push((*path).clone());
        }
    }
    let mut failures = Vec::new();
    if !outside.is_empty() {
        let lines: Vec<String> = outside
            .iter()
            .map(|path| {
                format!(
                    "{}: a test module must be named `tests.rs` or lie under a `tests/` directory",
                    // default: a path outside the root is shown whole.
                    path.strip_prefix(root).unwrap_or(path).display()
                )
            })
            .collect();
        failures.push(format!(
            "{} test modules follow neither name:\n{}",
            outside.len(),
            lines.join("\n")
        ));
    }
    let by_path = path_test_modules(root, &scanned, declared);
    if !by_path.is_empty() {
        failures.push(format!(
            "{} test modules are declared with a `#[path]` to a file that is not a test path; point the `#[path]` at a \
             file under a `tests/` directory or named `tests.rs`:\n{}",
            by_path.len(),
            by_path.join("\n")
        ));
    }
    failures
}

/// The failures of the test-module check over the repository at `root`, each a block of text. It reads the declaration
/// under `root` and the files `git ls-files` lists there, so a temporary repository whose files are added to git can
/// stand in for the project.
pub fn test_module_check(root: &Path) -> Vec<String> {
    // Every Rust source of the crates, test paths included, for the `#[path]` modules. `sources_of` leaves out the
    // files the declaration names as tests, and a `#[path]` in one of them is a test module too, so this list cannot be
    // cut from it: which files are named is git's pathspec rule, and a copy of that rule here would drift from git's.
    let all = tracked(root, &[":(glob)crates/**/*.rs".to_string()]);
    let declaration = text_of(&root.join("wf-agents.toml"));
    let specs = declared_tests(&declaration).unwrap_or_else(|why| panic!("wf-agents.toml: {why}"));
    let files = sources_of(root, &specs);
    let declared = tracked(root, &specs);
    test_module_failures(root, &all, &files, &declared)
}

/// Each place in a source of the crates under `root` that takes an absence or a failure for a value, or drops an error,
/// with no `// default: <why this value is right>` on its line or in the comment lines directly above it, as
/// `<path>:<line>: <what>`. The sources are the files git tracks under `crates/` less those the project's declaration
/// names as tests. It stops (panics) on what it cannot read or parse.
pub fn defaults_without_reason(root: &Path) -> Vec<String> {
    let all = tracked(root, &[":(glob)crates/**/*.rs".to_string()]);
    let files = sources(root);
    let included = includes(&read_passing(&all, calls_include), &all, &files);
    unreasoned(root, &files, &included)
}

#[cfg(test)]
mod tests;
