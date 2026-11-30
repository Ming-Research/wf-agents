//! The guard of defaults: no source that is not a test takes a value that is unknown, missing or failed for another
//! value, or drops an error, without saying why that is right beside the code (principle nothing-passes-for-normal).
//!
//! It reads each Rust source the project tracks that its declaration does not name as tests and is not a
//! `#[cfg(test)]` module, with a Rust parser, and finds:
//! - the calls `unwrap_or`, `unwrap_or_default`, `map_or`, `map_or_else`, any `ok()`, and `unwrap_or_else` unless its
//!   closure refuses;
//! - `let _ =`;
//! - the side of an error that carries on: an arm `Err(_)`, `Err(..)` or `Err(_name)`, the `_` arm of a `match` that has
//!   an `Ok(..)` arm, the body of `if let Err(_)`, the `else` of `if let Ok(..)` (none is one that carries on),
//!   `while let Ok(..)`, and the `else` of `let Ok(..) = .. else`, unless it refuses.
//!
//! To refuse is to end in `panic!`, `unreachable!`, `todo!`, `unimplemented!`, `std::process::exit` or a new
//! `Err(..)`, including `return Err(..)`: any other `return`, and `continue` and `break`, give a value or go on, and
//! need the reason. The reason is a comment `// default: <why this value is right>` on the same line or in the
//! unbroken run of `//` comment lines directly above it; a doc comment, an empty reason and a blank line between do
//! not count. Arguments of a macro are not parsed by the parser, so their tokens are searched for the calls and
//! `let _ =`.
//!
//! Which sources are tests is the project's declaration (`[tests].paths` of `wf-agents.toml`, as the engine reads
//! it), never a list here: the files `git ls-files` gives under `crates/` less those paths, less each file a
//! `#[cfg(test)] mod name;` names. A declaration, a file or a source that cannot be read, a source that does not
//! parse, and no source at all, stop the guard. It reports every place in one message.

use std::path::{Path, PathBuf};
use std::process::Command;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Attribute, Block, Expr, ExprIf, ExprLet, ExprMatch, ExprMethodCall, ExprWhile, ImplItem, Item, Local, Macro, Meta,
    Pat, Stmt, TraitItem,
};

use crate::names::{root, text_of};

/// What a reason begins with, after `//`.
const MARKER: &str = "default:";

/// The macros that end the code that reaches them in a panic.
const PANICS: [&str; 4] = ["panic", "unreachable", "todo", "unimplemented"];

/// The methods that turn a failure or an absence into a value, whatever their arguments.
const DEFAULTING: [&str; 4] = ["unwrap_or", "unwrap_or_default", "map_or", "map_or_else"];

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

/// Whether the attributes mark a test: `#[test]`, a test attribute of a runtime (`#[tokio::test]`), or `#[cfg(test)]`
/// as it stands, which `#[cfg(not(test))]` is not.
fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| match &attr.meta {
        Meta::Path(path) => path.segments.last().is_some_and(|s| s.ident == "test"),
        Meta::List(list) if list.path.is_ident("cfg") => list.tokens.to_string() == "test",
        Meta::List(list) => list.path.segments.last().is_some_and(|s| s.ident == "test"),
        Meta::NameValue(_) => false,
    })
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
        _ => &[],
    }
}

fn impl_item_attrs(item: &ImplItem) -> &[Attribute] {
    match item {
        ImplItem::Const(x) => &x.attrs,
        ImplItem::Fn(x) => &x.attrs,
        ImplItem::Type(x) => &x.attrs,
        ImplItem::Macro(x) => &x.attrs,
        _ => &[],
    }
}

fn trait_item_attrs(item: &TraitItem) -> &[Attribute] {
    match item {
        TraitItem::Const(x) => &x.attrs,
        TraitItem::Fn(x) => &x.attrs,
        TraitItem::Type(x) => &x.attrs,
        TraitItem::Macro(x) => &x.attrs,
        _ => &[],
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

/// Whether a pattern is that of the `Ok` case of a result.
fn ok_pattern(pat: &Pat) -> bool {
    match peeled(pat) {
        Pat::TupleStruct(t) => last_is(&t.path, "Ok"),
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
    test_mods: Vec<String>,
}

impl Finder {
    fn at(&mut self, at: &impl Spanned, what: &str) {
        self.found.push((at.span().start().line, what.to_string()));
    }

    /// Searches the tokens of a macro, which the parser leaves unread, for a call that defaults and for `let _ =`.
    fn scan(&mut self, stream: TokenStream) {
        let tokens: Vec<TokenTree> = stream.into_iter().collect();
        for (i, token) in tokens.iter().enumerate() {
            match token {
                TokenTree::Group(group) => self.scan(group.stream()),
                TokenTree::Punct(dot) if dot.as_char() == '.' => {
                    if let (Some(TokenTree::Ident(name)), Some(TokenTree::Group(args))) =
                        (tokens.get(i + 1), tokens.get(i + 2))
                        && args.delimiter() == Delimiter::Parenthesis
                    {
                        let name_is = |wanted: &str| name == wanted;
                        if DEFAULTING.iter().any(|m| name_is(m))
                            || (name_is("ok") && args.stream().is_empty())
                            || (name_is("unwrap_or_else") && !closure_refuses(args.stream()))
                        {
                            self.at(name, &format!("`{name}` in a macro"));
                        }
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
        if is_test(item_attrs(i)) {
            if let Item::Mod(m) = i
                && m.content.is_none()
            {
                self.test_mods.push(m.ident.to_string());
            }
            return;
        }
        visit::visit_item(self, i);
    }

    fn visit_impl_item(&mut self, i: &'ast ImplItem) {
        if !is_test(impl_item_attrs(i)) {
            visit::visit_impl_item(self, i);
        }
    }

    fn visit_trait_item(&mut self, i: &'ast TraitItem) {
        if !is_test(trait_item_attrs(i)) {
            visit::visit_trait_item(self, i);
        }
    }

    fn visit_stmt(&mut self, i: &'ast Stmt) {
        let test = match i {
            Stmt::Local(l) => is_test(&l.attrs),
            Stmt::Macro(m) => is_test(&m.attrs),
            _ => false,
        };
        if !test {
            visit::visit_stmt(self, i);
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
        if DEFAULTING.contains(&name.as_str())
            || (name == "ok" && i.args.is_empty())
            || (name == "unwrap_or_else" && !refuses)
        {
            self.at(
                &i.method,
                &format!("`{name}` takes a value for a failure or an absence"),
            );
        }
        visit::visit_expr_method_call(self, i);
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

    fn visit_macro(&mut self, i: &'ast Macro) {
        self.scan(i.tokens.clone());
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
    /// Whether the whole source is a test, by `#![cfg(test)]`.
    test: bool,
}

/// Reads a source, or says why it does not parse.
fn scan(text: &str) -> Result<Scan, String> {
    let file = syn::parse_file(text).map_err(|e| format!("{e} (line {})", e.span().start().line))?;
    if is_test(&file.attrs) {
        return Ok(Scan {
            test: true,
            ..Scan::default()
        });
    }
    let mut finder = Finder::default();
    finder.visit_file(&file);
    let lines: Vec<&str> = text.lines().collect();
    let mut missing: Vec<(usize, String)> = (finder.found.into_iter())
        .filter(|(line, _)| !reasoned(&lines, *line))
        .collect();
    missing.sort();
    missing.dedup();
    Ok(Scan {
        missing,
        test_mods: finder.test_mods,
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

/// The files `git` tracks that the pathspecs take in, each under `root`; the guard stops where git fails or lists none.
fn tracked(root: &Path, specs: &[String]) -> Vec<PathBuf> {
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

/// Every Rust source of the crates that the project's declaration does not name as tests.
fn sources(root: &Path) -> Vec<PathBuf> {
    let declaration = text_of(&root.join("wf-agents.toml"));
    let tests = declared_tests(&declaration).unwrap_or_else(|why| panic!("wf-agents.toml: {why}"));
    let mut specs = vec![":(glob)crates/**/*.rs".to_string()];
    specs.extend(tests.iter().map(|spec| excluding(spec)));
    tracked(root, &specs)
}

/// The place of each source that has no reason beside what needs one, as `path:line: what`, over `files`.
fn unreasoned(root: &Path, files: &[PathBuf]) -> Vec<String> {
    let mut scanned: Vec<(&PathBuf, Scan)> = Vec::new();
    for path in files {
        let text = text_of(path);
        match scan(&text) {
            Ok(one) => scanned.push((path, one)),
            Err(why) => panic!("{}: does not parse: {why}", path.display()),
        }
    }
    let mut test_files: Vec<PathBuf> = Vec::new();
    for (path, one) in &scanned {
        let own = path
            .file_name()
            .is_some_and(|n| n == "main.rs" || n == "lib.rs" || n == "mod.rs");
        let base = if own {
            path.parent().map(Path::to_path_buf)
        } else {
            path.parent().zip(path.file_stem()).map(|(p, s)| p.join(s))
        };
        let Some(base) = base else { continue };
        for module in &one.test_mods {
            test_files.push(base.join(format!("{module}.rs")));
            test_files.push(base.join(module));
        }
    }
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

#[test]
fn no_source_takes_a_failed_or_missing_value_for_a_default_without_saying_why() {
    let root = root();
    let found = unreasoned(&root, &sources(&root));
    assert!(
        found.is_empty(),
        "{} places take an absence or a failure for a value, or drop an error, with no `// default: <why this value is \
         right>` on the line or in the comment lines directly above it; refuse the case or say why, as principle \
         nothing-passes-for-normal asks:\n{}",
        found.len(),
        found.join("\n")
    );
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
const DEFAULTS: [&str; 28] = [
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
    let lib = write("lib.rs", "#[cfg(test)]\nmod tests;\nmod kept;\n");
    let tests = write("tests.rs", bare);
    let kept = write("kept.rs", bare);
    let found = unreasoned(dir.path(), &[lib, tests, kept]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("kept.rs:2:"), "{found:?}");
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
fn the_sources_the_guard_reads_are_the_crates_less_what_the_declaration_names_as_tests() {
    let root = root();
    let files = sources(&root);
    let relative: Vec<String> = (files.iter())
        .map(|p| p.strip_prefix(&root).unwrap_or(p).display().to_string())
        .collect();
    for read in [
        "crates/wf-agents/src/main.rs",
        "crates/wf-agents/build.rs",
        "crates/web/build_support/tree.rs",
    ] {
        assert!(relative.iter().any(|p| p == read), "{read} is read");
    }
    for left_out in [
        "crates/wf-agents/tests/check.rs",
        "research/system-read-measured/system_read.rs",
    ] {
        assert!(!relative.iter().any(|p| p == left_out), "{left_out} is not read");
    }
}

mod tests;
