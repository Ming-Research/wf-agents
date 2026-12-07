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
//! stop the guard. It reports every place in one message.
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

use std::path::{Component, Path, PathBuf};
use std::process::Command;

use proc_macro2::{Delimiter, Group, Spacing, TokenStream, TokenTree};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Arm, Attribute, Block, Expr, ExprAssign, ExprCall, ExprIf, ExprLet, ExprLit, ExprMatch, ExprMethodCall, ExprPath,
    ExprWhile, FieldValue, File, ImplItem, Item, ItemMod, Lit, Local, Macro, Meta, MetaNameValue, Pat, Stmt, Token,
    TraitItem, Type, Variant,
};

use crate::names::{root, text_of};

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

/// Blanks the text of every literal among the tokens, which holds no comment whatever it looks like.
fn blank_literals(stream: TokenStream, rows: &mut [Vec<char>]) {
    for token in stream {
        match token {
            TokenTree::Group(group) => blank_literals(group.stream(), rows),
            TokenTree::Literal(literal) => {
                if literal.to_string().starts_with(|c: char| c.is_ascii_digit()) {
                    continue;
                }
                let span = literal.span();
                let (from, to) = (span.start(), span.end());
                if from.line == 0 || (to.line, to.column) < (from.line, from.column) {
                    continue;
                }
                for line in from.line..=to.line {
                    let Some(row) = rows.get_mut(line - 1) else { break };
                    let begin = if line == from.line { from.column } else { 0 };
                    let end = if line == to.line { to.column } else { row.len() };
                    for c in row.iter_mut().take(end).skip(begin) {
                        *c = ' ';
                    }
                }
            }
            _ => {}
        }
    }
}

/// Blanks the block comments, which nest, where they are not inside a line comment.
fn blank_block_comments(rows: &mut [Vec<char>]) {
    let mut depth = 0usize;
    for row in rows.iter_mut() {
        let mut at = 0;
        while at < row.len() {
            let pair = (row[at], row.get(at + 1).copied());
            if depth == 0 && pair == ('/', Some('/')) {
                break;
            }
            if pair == ('/', Some('*')) {
                depth += 1;
                row[at] = ' ';
                row[at + 1] = ' ';
                at += 2;
            } else if depth > 0 && pair == ('*', Some('/')) {
                depth -= 1;
                row[at] = ' ';
                row[at + 1] = ' ';
                at += 2;
            } else {
                if depth > 0 {
                    row[at] = ' ';
                }
                at += 1;
            }
        }
    }
}

/// The lines of the source with what is not a comment blanked where it could look like one: the text of each literal,
/// and the block comments.
fn comment_lines(text: &str, stream: TokenStream) -> Vec<String> {
    let mut rows: Vec<Vec<char>> = text.split('\n').map(|line| line.chars().collect()).collect();
    blank_literals(stream, &mut rows);
    blank_block_comments(&mut rows);
    rows.into_iter().map(|row| row.into_iter().collect()).collect()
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
/// so `refuse_wide_cfg` stops the guard on a predicate of more than `TEST_CFG_ATOMS` atoms before it gets here.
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

/// The first `cfg` predicate of more atoms than `TEST_CFG_ATOMS`, as the refusal that names it.
#[derive(Default)]
struct OverLimit(Option<String>);

impl<'ast> Visit<'ast> for OverLimit {
    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        let Meta::List(list) = &attr.meta else {
            return;
        };
        if self.0.is_some() || !list.path.is_ident("cfg") {
            return;
        }
        if let Ok(meta) = list.parse_args::<Meta>() {
            let atoms = atoms_of(&meta).len();
            if atoms > TEST_CFG_ATOMS {
                self.0 = Some(format!(
                    "a `cfg` predicate has {atoms} atoms, more than the guard reads ({TEST_CFG_ATOMS})"
                ));
            }
        }
    }

    /// The parser does not read the tokens of a macro, so the `cfg` attributes in them are read from the tokens, as
    /// `refuse_wide_tokens` reads them for the module check.
    fn visit_macro(&mut self, i: &'ast Macro) {
        if self.0.is_none() {
            let tokens: Vec<TokenTree> = i.tokens.clone().into_iter().collect();
            self.0 = refuse_wide_tokens(&tokens).err();
        }
        visit::visit_macro(self, i);
    }
}

/// Parses a whole source, or says why it does not parse, and stops on a `cfg` predicate of more atoms than the guard
/// reads. `scan` and `read_whole` read a source through here. `read_declarations` does not: it checks the tokens with
/// `refuse_wide_tokens` and parses each piece it keeps with `syn::parse_file` itself.
fn parse_source(text: &str) -> Result<File, String> {
    let file = syn::parse_file(text).map_err(|e| format!("it does not parse: {e} (line {})", e.span().start().line))?;
    refuse_wide_cfg(&file)?;
    Ok(file)
}

/// Stops the reading of a file that has a `cfg` predicate of more atoms than `TEST_CFG_ATOMS`, as a source that does
/// not parse stops it. `OverLimit` finds the predicate and words the refusal; this turns that into the error.
fn refuse_wide_cfg(file: &File) -> Result<(), String> {
    let mut over = OverLimit::default();
    over.visit_file(file);
    over.0.map_or(Ok(()), Err)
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
}

impl Finder {
    fn at(&mut self, at: &impl Spanned, what: &str) {
        if self.testing == 0 {
            self.found.push((at.span().start().line, what.to_string()));
        }
    }

    /// Notes the tokens of a node the parser leaves unread, if a `mod` is among them.
    fn unread_tokens(&mut self, tokens: TokenStream) {
        if holds_mod(tokens) {
            self.unread = true;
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

    /// Records a `mod name;` that is a test, by its place under the source's own module and by its `#[path]`.
    fn declare(&mut self, m: &ItemMod) {
        let mut place = self.inside.clone();
        place.push(module_name(&m.ident));
        match path_attr(&m.attrs) {
            Some(target) => self.path_mods.push((place.join("/"), target)),
            None => self.test_mods.push(place.join("/")),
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
            Item::Mod(m) if m.content.is_none() && (self.testing > 0 || is_test(&m.attrs)) => self.declare(m),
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
        match i.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            Ok(args) => {
                for arg in &args {
                    self.visit_expr(arg);
                }
            }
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
    /// Whether the whole source is a test, by `#![cfg(test)]`.
    test: bool,
}

/// Reads a source, or says why it does not parse. A test whole is a test module, so the modules it declares are test
/// modules too and are recorded; its findings are not checked.
fn scan(text: &str) -> Result<Scan, String> {
    let file = parse_source(text)?;
    let test = is_test(&file.attrs);
    let mut finder = Finder {
        testing: usize::from(test),
        ..Finder::default()
    };
    finder.visit_file(&file);
    refuse_unread(&finder)?;
    if test {
        return Ok(Scan {
            test,
            test_mods: finder.test_mods,
            path_mods: finder.path_mods,
            ..Scan::default()
        });
    }
    // A source that does not lex is refused. Its comment lines are needed only to say whether a finding has its reason
    // beside it, so a source with no finding gets none built.
    let stream: TokenStream = text.parse().map_err(|e| format!("it does not lex: {e}"))?;
    let mut missing: Vec<(usize, String)> = if finder.found.is_empty() {
        Vec::new()
    } else {
        let owned = comment_lines(text, stream);
        let lines: Vec<&str> = owned.iter().map(String::as_str).collect();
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
        test: false,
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
fn tracked(root: &Path, specs: &[String]) -> Vec<PathBuf> {
    assert!(
        !specs.is_empty(),
        "git ls-files with no pathspec lists every file; the guard gives it one"
    );
    let listed = (Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--"])
        .args(specs)
        .output())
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
    let path = spec.rsplit_once(')').map_or(spec, |(_, path)| path);
    let mut parts = path.rsplit('/');
    matches!(
        (parts.next(), parts.next()),
        (Some("tests.rs"), _) | (Some("**"), Some("tests"))
    )
}

/// Every Rust source of the crates that the declaration does not name as tests by a pattern.
fn sources(root: &Path) -> Vec<PathBuf> {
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

/// Each of `files` read and scanned, or the guard stopped where one cannot be read.
fn read_scans(files: &[PathBuf]) -> Vec<(&PathBuf, Scan)> {
    read_with(files, scan)
}

/// Each of `files` read by `read`, or the guard stopped where one cannot be read; the message names the file.
fn read_with(files: &[PathBuf], read: fn(&str) -> Result<Scan, String>) -> Vec<(&PathBuf, Scan)> {
    let mut scanned: Vec<(&PathBuf, Scan)> = Vec::new();
    for path in files {
        let text = text_of(path);
        match read(&text) {
            Ok(one) => scanned.push((path, one)),
            Err(why) => panic!("{}: {why}", path.display()),
        }
    }
    scanned
}

/// The modules a source declares as tests, and whether it is a test whole, as `scan` gives them. The tokens are read,
/// and only the top-level items that hold the word `mod` are parsed. A source whose tokens or items cannot be read is
/// an error, which stops the guard on its file.
fn read_declarations(text: &str) -> Result<Scan, String> {
    // A shebang line is no token of the source, as rustc takes it: the line is left out.
    let body = if is_shebang_line(text) {
        text.split_once('\n').map_or("", |(_, rest)| rest)
    } else {
        text
    };
    let stream: TokenStream = body
        .parse()
        .map_err(|_| "its tokens cannot be read; the guard stops here".to_string())?;
    let mut tokens: Vec<TokenTree> = stream.into_iter().collect();
    refuse_wide_tokens(&tokens)?;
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
        if !holds_mod(stream.clone()) {
            continue;
        }
        let file = syn::parse_file(&stream.to_string()).map_err(|why| format!("an item cannot be read: {why}"))?;
        let mut finder = Finder {
            testing: usize::from(test),
            ..Finder::default()
        };
        finder.visit_file(&file);
        refuse_unread(&finder)?;
        scan.test_mods.extend(finder.test_mods);
        scan.path_mods.extend(finder.path_mods);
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
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    ""
}

/// `read_declarations` by parsing the whole file, the reading that the tests compare the token reading with. It does
/// not search for findings, and it does not visit an item whose lines hold no `mod` word, since such an item declares
/// no module.
fn read_whole(text: &str) -> Result<Scan, String> {
    let file = parse_source(text)?;
    let test = is_test(&file.attrs);
    let mut finder = Finder {
        testing: usize::from(test),
        mod_lines: Some(text.split('\n').map(|line| line.contains("mod")).collect()),
        ..Finder::default()
    };
    finder.visit_file(&file);
    refuse_unread(&finder)?;
    Ok(Scan {
        test,
        test_mods: finder.test_mods,
        path_mods: finder.path_mods,
        ..Scan::default()
    })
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
    syn::parse_file(&format!("{head}[{}]\nfn probe() {{}}", group.stream())).ok()
}

/// Stops on a `cfg` attribute at any depth of the tokens with more atoms than `TEST_CFG_ATOMS`, as `parse_source` stops
/// on a parsed file. An attribute the parser does not read holds no predicate the guard reads, so the walk goes on past
/// it. The walk recurses into every token group, so a macro's tokens are checked too. `parse_source` reaches them
/// through `OverLimit::visit_macro`, which calls this walk, so both readings refuse the same macro tokens. The walk
/// also reads the tokens of an item that the parser keeps as tokens, which a parsed file does not visit, so a file the
/// default check passes can stop the module check here. That stop names the file, and it is taken on purpose: the
/// guard fails closed.
fn refuse_wide_tokens(tokens: &[TokenTree]) -> Result<(), String> {
    for (at, token) in tokens.iter().enumerate() {
        if let Some((inner, group)) = attribute_at(tokens, at) {
            let names_cfg = matches!(group.stream().into_iter().next(), Some(TokenTree::Ident(word)) if word == "cfg");
            if names_cfg && let Some(file) = attribute_file(inner, group) {
                refuse_wide_cfg(&file)?;
            }
        }
        if let TokenTree::Group(group) = token {
            refuse_wide_tokens(&inside(group))?;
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

/// Whether the tokens hold the word `mod` at any depth. A module is declared with it, so tokens without it declare
/// none. It is wider than `mod name;`, which takes in a `mod $name;` of a macro as well.
fn holds_mod(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(word) => word == "mod",
        TokenTree::Group(group) => holds_mod(group.stream()),
        _ => false,
    })
}

/// The name of a module as its file is named: the identifier without the `r#` of a raw one, so `mod r#type;` loads
/// `type.rs`.
fn module_name(ident: &syn::Ident) -> String {
    let spelled = ident.to_string();
    spelled.strip_prefix("r#").unwrap_or(spelled.as_str()).to_string()
}

/// Refuses a source whose visit met a `mod` in tokens the guard does not read, as `scan` and `read_whole` do. Whether
/// such a module is a test is not read from those tokens, so the guard names the file and stops.
fn refuse_unread(finder: &Finder) -> Result<(), String> {
    if finder.unread {
        return Err(
            "a `mod` in a macro or in code the parser keeps as tokens cannot be read; the guard stops here".into(),
        );
    }
    Ok(())
}

/// The entries that the test modules the scanned sources declare with `#[cfg(test)] mod name;` name: for each, the
/// file `name.rs` beside the source and the directory `name`, which holds the modules of `name` (a directory entry
/// takes each file under it).
fn test_entries(scanned: &[(&PathBuf, Scan)]) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = Vec::new();
    for (path, one) in scanned {
        // A crate root (the file of a target) and a `mod.rs` look for the modules they declare in their own directory.
        let base = if mod_rs(path) {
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
fn unreasoned(root: &Path, files: &[PathBuf]) -> Vec<String> {
    let scanned = read_scans(files);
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
fn path_base(path: &Path, place: &str) -> PathBuf {
    let dir = path.parent().unwrap_or(Path::new(""));
    let inline = Path::new(place).parent().unwrap_or(Path::new(""));
    if inline.as_os_str().is_empty() {
        return dir.to_path_buf();
    }
    let base = match path.file_stem() {
        Some(stem) if !mod_rs(path) => dir.join(stem),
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
            let file = lexical(&path_base(path, place).join(target));
            if declared.iter().any(|test_path| lexical(test_path) == file) {
                continue;
            }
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
    (text.contains("test") && text.match_indices("mod").any(|(at, _)| declares_module_from(bytes, at)))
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

/// The length in bytes of the white space at `i`, which Rust takes between tokens (`Pattern_White_Space`, as the Rust
/// reference's "Whitespace" gives it): ASCII white space and the vertical tab, or a non-ASCII character of that set, in
/// UTF-8. Zero where there is none.
fn white_space_len(bytes: &[u8], i: usize) -> usize {
    const NON_ASCII: [&str; 5] = ["\u{0085}", "\u{200E}", "\u{200F}", "\u{2028}", "\u{2029}"];
    if bytes
        .get(i)
        .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == 0x0B)
    {
        return 1;
    }
    NON_ASCII
        .iter()
        .find(|white| bytes[i..].starts_with(white.as_bytes()))
        .map_or(0, |white| white.len())
}

/// Whether a byte can be part of a name: an identifier's letters, digits and `_`, and every byte of a non-ASCII
/// character, which Rust allows in a name, so that a name written in Unicode is not cut short.
fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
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
    let root = root();
    let files = sources(&root);
    let scanned = read_scans(&files);
    let entries = test_entries(&scanned);
    let mut failures: Vec<String> = Vec::new();

    let found = findings(&root, &scanned, &entries);
    if !found.is_empty() {
        failures.push(format!(
            "{} places take an absence or a failure for a value, or drop an error, with no `// default: <why this \
             value is right>` on the line or in the comment lines directly above it; refuse the case or say why, as \
             principle nothing-passes-for-normal asks:\n{}",
            found.len(),
            found.join("\n")
        ));
    }

    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// The failures of the test-module check, each a block of text: the test modules that follow neither name (a file
/// entry or a file under a directory entry, and a source that is a test whole by its `#![cfg(..)]`, wherever it is
/// declared), and the `#[path]` test modules whose file is no test path. `all` is every Rust source of the crates, test
/// paths included, and `files` the sources that are not test paths; `declared` holds the test paths. A test file is a
/// test path by its name only, so a `#[path]` in one still names a test module, and `all` is what it is read from.
fn test_module_failures(root: &Path, all: &[PathBuf], files: &[PathBuf], declared: &[PathBuf]) -> Vec<String> {
    let candidates: Vec<PathBuf> = (all.iter())
        .filter(|path| may_declare_test_module(&text_of(path.as_path())))
        .cloned()
        .collect();
    let scanned = read_with(&candidates, read_declarations);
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
fn test_module_check(root: &Path) -> Vec<String> {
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
    unreasoned(dir.path(), &[file]);
}

#[test]
#[should_panic(expected = "no-such-source.rs")]
fn a_file_of_the_list_that_cannot_be_read_is_named_and_stops_the_guard() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    unreasoned(dir.path(), &[dir.path().join("no-such-source.rs")]);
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
    let found = unreasoned(dir.path(), &[lib, tests, kept]);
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
    ] {
        assert!(relative.iter().any(|p| p == read), "{read} is not read by the guard");
    }
    // Test files are not read: the test modules moved under a `tests/` directory, and the files a pattern names. A file
    // outside the crates is not read at all.
    for left_out in [
        "crates/wf-agents/src/tests/names.rs",
        "crates/wf-agents/src/tests/silent.rs",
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
    let got = path_base(Path::new("crates/a/src/net/lib.rs"), "inner/x");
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

#[path = "silent/tests.rs"]
mod tests;
