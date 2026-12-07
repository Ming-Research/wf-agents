//! The guard of names: no code of the engine's and none of the page's names a particular cell, line, group or block of
//! a flow (principle engine-knows-no-cell). It compiles every flow the repository defines, collects every name those
//! flows give (each cell, line, group and block, a datum each cell has its own of by its name as made),
//! leaves out what the engine itself declares, read from its declarations (the sources, acts, tools and system parts of
//! what it has, its data beside the flows and their values, every place the words beside the flows fill, the kinds its
//! page's interface tags what it sends with, and the directories of the format), and fails where a source that is not a
//! test holds one of the rest: as a string literal whole, inside a longer one, or as a key of an object written in the
//! page's code, in each Rust file of a crate's `src` outside its items marked `#[cfg(test)]` and the files they
//! declare, and in the page's code without its tests, fixtures, mocks and made-up data, but for those a module of it
//! imports.
//!
//! Its limit: what the engine declares as its own, its acts, sources, tools and the places its words fill, is the
//! engine's vocabulary, which its code may name, so a flow's name that is also one of them (the block `check` and the
//! act `check`, the flow `deliver` and the act `deliver`, the blocks `title`, `code`, `tests` and `checked`, each a
//! place, and the group `change` and the block `merged`, kinds of what the interface sends) is left out, as nothing
//! tells the two apart in a text; the name of an event the page listens for is the browser's word, and is no name of a
//! flow; and a name that is a plain word, such as `plan` or `found`, is found inside a longer text only where it is
//! written as a name, between backticks, and never as a key, since prose and the code's own words use it for its
//! meaning. A name with a digit or an `_` is no word, and is found wherever it stands, but in the path of a drawing,
//! and a regular expression is no text at all.
//!
//! A word of a format from outside that a flow also names as a block (a field `found` of a file the code imports, the
//! field `conclusion` of GitHub's replies) is said by the code that reads the format, in a comment before the item that
//! reads it: `// external-format(found, conclusion): <the format>`, in Rust and in the page's code. The comment lists
//! the words, at least one, and says the format; a comment that does neither is no marker. The guard lets only the
//! listed words pass, and only inside the item that follows it, past its doc comment (a function, a struct, a
//! constant; in the page's code, the declaration or statement); another name in the item, and the same word anywhere
//! else, is found as before. A listed word that stops no finding in its item is a fault of the marker, which the guard
//! reports: the word is no name a flow gives any more, or it stands nowhere in the item, or it is never found there to
//! begin with, as a plain word that is a key.
//!
//! It reads every source of the repository once and compiles the two flows, 0.9 s on CI. It is worth that: a name
//! written in the code holds for one flow alone, and nothing else finds it until a flow renames the thing and the code
//! silently stops finding it.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use flow::{BLOCKS_DIR, CELLS_DIR, DATA_DIR, FLOW_FILE, LINES_DIR, OF_A_CELL, TESTS_DIR};

use super::has;

#[cfg(test)]
#[path = "names/tests.rs"]
mod tests;

/// The repository's root.
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// A string literal of a source: what stands between its quotes, the line it begins on, counted from one, and the
/// marker of an external format whose item it stands in, as its place in `Scanned::external`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Literal {
    pub(crate) text: String,
    pub(crate) line: usize,
    region: Option<usize>,
}

/// A marker `// external-format(<word>, ..): <the format>`: the line it stands on and the words it lists.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct External {
    line: usize,
    words: Vec<String>,
}

/// What a source holds that the guard reads: its string literals outside its comments and, in Rust, outside each item
/// marked `#[cfg(test)]`; in the page's code, each key of an object written without quotes; the modules it declares
/// as tests, each by its name or by its `#[path]`, whose files are tests whole; and its markers of an external format.
#[derive(Debug, Default)]
pub(crate) struct Scanned {
    pub(crate) literals: Vec<Literal>,
    keys: Vec<Literal>,
    tests: Vec<String>,
    /// The files that the modules it declares as tests name with a `#[path]`, as the attribute gives them.
    test_paths: Vec<String>,
    /// The lines of the modules it declares as tests inside a block, an inline module or a function. Rust takes such a
    /// module's file from the block's directory, which this scan does not follow, so the guard stops on each.
    inside_blocks: Vec<usize>,
    /// The lines of the `#[path]` attributes that stand before a `#[cfg(test)]` on the same item. The guard reads only
    /// the attributes that follow `#[cfg(test)]`, so it stops on each.
    path_before_cfg: Vec<usize>,
    /// The lines of the modules declared as tests whose `#[path]` value is no plain text, such as a macro call or a
    /// value with an escape. The guard reads no file for such a value, so it stops on each.
    path_not_text: Vec<usize>,
    external: Vec<External>,
}

/// What a `#[cfg(test)]` or a marker of an external format marks, as it is read: the number of brackets open where it
/// began, and whether it is an item (`fn`, `struct`, `mod`, `static`, ..) or what else Rust lets the mark stand on, a
/// variant, a field, a match arm or a statement. It ends at the first `;` or, for what is no item, `,` outside every
/// bracket it opened, at the `}` that closes a brace it opened (for what is no item, unless an `else`, a `.` or a `?`
/// follows it), and at the bracket that closes the one it stands in.
#[derive(Clone, Copy)]
struct Marked {
    base: usize,
    item: bool,
}

/// Reads a source, Rust or the page's TypeScript. In Rust a literal stands between `"` (a raw string between its own
/// marks), and `'` begins a character or a lifetime; in the page's code it stands between `'`, `"` or `` ` ``, and a
/// `'` or `"` not closed on its line begins none, being an apostrophe of a text or a mark of a regular expression.
pub(crate) struct Scanner {
    chars: Vec<char>,
    at: usize,
    rust: bool,
    /// Where each line begins, by the index of its first character.
    lines: Vec<usize>,
    /// The brackets open now, innermost last: `(`, `[` or `{`.
    open: Vec<char>,
    /// Of what `#[cfg(test)]` marks, while it is read: how many brackets were open where it began, and whether it is an
    /// item. What is marked is no code of the sources that are read.
    test: Option<Marked>,
    /// The same of what a marker of an external format marks, the last of `Scanned::external`.
    external: Option<Marked>,
    scanned: Scanned,
}

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Scanner {
    pub(crate) fn scan(text: &str, rust: bool) -> Scanned {
        let chars: Vec<char> = text.chars().collect();
        let lines = std::iter::once(0)
            .chain(
                chars
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| **c == '\n')
                    .map(|(i, _)| i + 1),
            )
            .collect();
        let mut scanner = Scanner {
            chars,
            at: 0,
            rust,
            lines,
            open: Vec::new(),
            test: None,
            external: None,
            scanned: Scanned::default(),
        };
        scanner.code(false);
        scanner.scanned
    }

    fn get(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn starts_at(&self, i: usize, s: &str) -> bool {
        s.chars().enumerate().all(|(k, x)| self.get(i + k) == Some(x))
    }

    fn starts(&self, s: &str) -> bool {
        self.starts_at(self.at, s)
    }

    fn line(&self, i: usize) -> usize {
        self.lines.partition_point(|&start| start <= i)
    }

    /// The index past the white space and comments that stand from `i` on. A block comment nests, as Rust reads it,
    /// so it ends at the `*/` that closes its outermost `/*`.
    fn gap(&self, mut i: usize) -> usize {
        loop {
            while self.get(i).is_some_and(char::is_whitespace) {
                i += 1;
            }
            if self.starts_at(i, "//") {
                while self.get(i).is_some_and(|c| c != '\n') {
                    i += 1;
                }
            } else if self.starts_at(i, "/*") {
                i = self.block_comment_end(i);
            } else {
                return i;
            }
        }
    }

    /// The index past the block comment that starts at `i`, a `/*`. A block comment nests, as Rust reads it, so it ends
    /// at the `*/` that closes its outermost `/*`; one that is never closed runs to the end.
    fn block_comment_end(&self, mut i: usize) -> usize {
        let mut depth = 0usize;
        loop {
            if self.starts_at(i, "/*") {
                depth += 1;
                i += 2;
            } else if self.starts_at(i, "*/") {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return i;
                }
            } else if self.get(i).is_some() {
                i += 1;
            } else {
                return i;
            }
        }
    }

    fn found(&mut self, text: String, start: usize) {
        if self.test.is_none() {
            let (line, region) = (self.line(start), self.region());
            self.scanned.literals.push(Literal { text, line, region });
        }
    }

    /// The marker of an external format whose item is being read, as its place in `Scanned::external`.
    fn region(&self) -> Option<usize> {
        self.external.and(self.scanned.external.len().checked_sub(1))
    }

    /// After a `//` comment whose text begins at `begins` and ends at the scan's place: where it is a marker of an
    /// external format, `external-format(<word>, ..): <the format>`, with at least one word of letters, digits and `_`
    /// and a format, what stands after it is marked, as `#[cfg(test)]` marks, and the words it lists are kept. A
    /// comment of three slashes is a doc comment, and no marker; neither is one read inside what is marked already.
    fn marker(&mut self, begins: usize) {
        if self.test.is_some() || self.external.is_some() {
            return;
        }
        let text: String = self.chars[begins..self.at].iter().collect();
        let Some(rest) = text.trim_start_matches(' ').strip_prefix("external-format(") else {
            return;
        };
        let Some((listed, format)) = rest.split_once("):") else {
            return;
        };
        let words: Vec<String> = listed.split(',').map(|w| w.trim().to_string()).collect();
        if format.trim().is_empty() || words.iter().any(|w| w.is_empty() || !w.chars().all(ident)) {
            return;
        }
        let line = self.line(begins);
        self.scanned.external.push(External { line, words });
        self.external = Some(Marked {
            base: self.open.len(),
            item: !self.rust || self.item_begins(),
        });
    }

    /// Reads code up to the end, or, inside a template's `${`, up to the brace that closes it. Only the literal
    /// `#[cfg(test)]` marks test code here: a `cfg(all(test, ..))` item is read as code, which can add a name to check,
    /// never hide one. The silent guard's `is_test` counts that cfg too; no crate has such an item outside the guard's
    /// own samples, so the two readings agree on the repository.
    fn code(&mut self, in_template: bool) {
        let mut open = 0usize;
        while let Some(c) = self.get(self.at) {
            if self.rust && self.starts("#") {
                self.path_before_cfg_test();
            }
            if self.starts("//") {
                let begins = self.at + 2;
                while self.get(self.at).is_some_and(|c| c != '\n') {
                    self.at += 1;
                }
                self.marker(begins);
            } else if self.starts("/*") {
                if self.rust {
                    self.at = self.block_comment_end(self.at);
                } else {
                    // A page's TypeScript block comment does not nest.
                    self.at += 2;
                    while self.get(self.at).is_some() && !self.starts("*/") {
                        self.at += 1;
                    }
                    self.at += 2;
                }
            } else if self.rust && self.starts("#[cfg(test)]") {
                self.at += "#[cfg(test)]".len();
                self.test_module();
                if self.test.is_none() {
                    self.test = Some(Marked {
                        base: self.open.len(),
                        item: self.item_begins(),
                    });
                }
            } else if c == '"' {
                self.string('"');
            } else if c == '\'' && self.rust {
                self.character();
            } else if c == '\'' {
                self.string('\'');
            } else if c == '`' && !self.rust {
                self.template();
            } else if c == '/' && !self.rust && self.regex_begins() {
                self.regex();
            } else if self.rust && c == 'r' && self.raw_begins() {
                self.raw();
            } else if !self.rust && ident(c) && self.key_begins() {
                self.key();
            } else {
                match c {
                    '(' | '[' => self.open.push(c),
                    ')' | ']' => {
                        self.open.pop();
                        self.ends_at_closer(false);
                    }
                    '{' => {
                        self.open.push(c);
                        open += 1;
                    }
                    '}' => {
                        if in_template && open == 0 {
                            self.at += 1;
                            return;
                        }
                        self.open.pop();
                        open = open.saturating_sub(1);
                        self.ends_at_closer(true);
                    }
                    ';' => self.ends_at_semicolon(),
                    ',' => self.ends_at_comma(),
                    _ => {}
                }
                self.at += 1;
            }
        }
    }

    /// A `,` outside every bracket opened since what is marked began ends it, if it is no item.
    fn ends_at_comma(&mut self) {
        let left = self.open.len();
        for region in [&mut self.test, &mut self.external] {
            if region.is_some_and(|marked| !marked.item && left == marked.base) {
                *region = None;
            }
        }
    }

    /// A `;` ends what is marked where it stands outside every bracket opened since it began.
    fn ends_at_semicolon(&mut self) {
        let left = self.open.len();
        for region in [&mut self.test, &mut self.external] {
            if region.is_some_and(|marked| left == marked.base) {
                *region = None;
            }
        }
    }

    /// A bracket just closed: what `#[cfg(test)]` or a marker marks ends where the bracket it stands in closes, and
    /// where a brace it opened closes.
    fn ends_at_closer(&mut self, brace: bool) {
        let left = self.open.len();
        let goes_on = brace && (self.test.is_some() || self.external.is_some()) && self.expression_goes_on();
        let type_goes_on =
            brace && !self.rust && self.external.is_some() && (self.type_goes_on() || self.branch_follows());
        for region in [&mut self.test, &mut self.external] {
            let Some(marked) = *region else { continue };
            let ends = if marked.item { !type_goes_on } else { !goes_on };
            if left < marked.base || (brace && left == marked.base && ends) {
                *region = None;
            }
        }
    }

    /// Whether the `}` at the scan's place, in the page's code, closes an object type that a declaration goes on after
    /// on its line, as `function f(): { a: string } { .. }`, `: { a: string }[]` or `const v: { a: string } = ..`, and
    /// not the declaration's own body: a `{`, a `[`, a `=`, a `|`, a `&` or a `>` follows it.
    fn type_goes_on(&self) -> bool {
        let mut i = self.at + 1;
        while self.get(i).is_some_and(|c| c == ' ' || c == '\t') {
            i += 1;
        }
        matches!(self.get(i), Some('{' | '[' | '=' | '|' | '&' | '>'))
    }

    /// Whether the `}` at the scan's place, in the page's code, is followed, past blanks and line ends, by the branch
    /// that goes on its statement: `else`, `catch` or `finally`, as in `if (..) { .. } else { .. }`.
    fn branch_follows(&self) -> bool {
        let mut i = self.at + 1;
        while self.get(i).is_some_and(char::is_whitespace) {
            i += 1;
        }
        ["else", "catch", "finally"]
            .iter()
            .any(|word| self.starts_at(i, word) && !self.get(i + word.len()).is_some_and(ident))
    }

    /// Whether the expression a `}` at the scan's place ends goes on after it, as a statement or an arm marked as a
    /// test does: with an `else`, a method call or a `?`.
    fn expression_goes_on(&self) -> bool {
        let mut i = self.at + 1;
        while self.get(i).is_some_and(char::is_whitespace) {
            i += 1;
        }
        let word_ends = !self.get(i + 4).is_some_and(ident);
        (self.starts_at(i, "else") && word_ends) || matches!(self.get(i), Some('.' | '?'))
    }

    /// Whether what stands here, after comments, attributes and `pub`, begins an item: one of the words that begin
    /// them. A `///` or `//` line and a `/* */` comment before the item are passed over.
    fn item_begins(&self) -> bool {
        let mut i = self.at;
        loop {
            while self.get(i).is_some_and(char::is_whitespace) {
                i += 1;
            }
            if self.starts_at(i, "//") {
                while self.get(i).is_some_and(|c| c != '\n') {
                    i += 1;
                }
                continue;
            }
            if self.starts_at(i, "/*") {
                i += 2;
                while self.get(i).is_some() && !self.starts_at(i, "*/") {
                    i += 1;
                }
                i += 2;
                continue;
            }
            if !self.starts_at(i, "#[") {
                break;
            }
            let mut depth = 0usize;
            while let Some(c) = self.get(i) {
                i += 1;
                match c {
                    '[' => depth += 1,
                    ']' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        let word_at = |mut i: usize| {
            let begins = i;
            while self.get(i).is_some_and(ident) {
                i += 1;
            }
            (self.chars[begins..i].iter().collect::<String>(), i)
        };
        let (mut word, end) = word_at(i);
        if word == "pub" {
            i = end;
            while self.get(i).is_some_and(char::is_whitespace) {
                i += 1;
            }
            if self.get(i) == Some('(') {
                while self.get(i).is_some_and(|c| c != ')') {
                    i += 1;
                }
                i += 1;
                while self.get(i).is_some_and(char::is_whitespace) {
                    i += 1;
                }
            }
            word = word_at(i).0;
        }
        [
            "fn", "struct", "enum", "mod", "impl", "trait", "use", "static", "const", "type", "extern", "unsafe",
            "async",
        ]
        .contains(&word.as_str())
    }

    /// Whether a name here begins a key of an object written without quotes, in the page's code: the innermost bracket
    /// open is a brace, the name comes first in it or after a comma, and a `:` follows it, or `?:`.
    fn key_begins(&self) -> bool {
        if self.open.last() != Some(&'{') || (self.at > 0 && self.get(self.at - 1).is_some_and(ident)) {
            return false;
        }
        let mut i = self.at;
        while i > 0 && self.get(i - 1).is_some_and(char::is_whitespace) {
            i -= 1;
        }
        if !matches!(i.checked_sub(1).and_then(|i| self.get(i)), Some('{' | ',')) {
            return false;
        }
        let mut j = self.at;
        while self.get(j).is_some_and(ident) {
            j += 1;
        }
        if self.get(j) == Some('?') {
            j += 1;
        }
        self.get(j) == Some(':') && self.get(j + 1) != Some(':')
    }

    /// A key of an object written without quotes, kept with the line it stands on.
    fn key(&mut self) {
        let start = self.at;
        while self.get(self.at).is_some_and(ident) {
            self.at += 1;
        }
        if self.test.is_none() {
            let text: String = self.chars[start..self.at].iter().collect();
            let (line, region) = (self.line(start), self.region());
            self.scanned.keys.push(Literal { text, line, region });
        }
    }

    /// The index of the `]` that ends the attribute whose text begins at `begins`. A `]` inside a string, a raw string,
    /// a character literal or a comment of the attribute does not end it: each literal is passed over by the reader the
    /// code uses for it, so both read the same extent, and a comment is passed over by `gap`.
    fn attribute_end(&self, begins: usize) -> usize {
        let mut i = begins;
        while let Some(c) = self.get(i) {
            let after_ident = i > 0 && ident(self.chars[i - 1]);
            if c == ']' {
                break;
            } else if c == '"' {
                i = self.rust_string(i).1;
            } else if c == '\'' {
                i = self.character_end(i);
            } else if (c == 'r' || (c == 'b' && self.get(i + 1) == Some('r'))) && !after_ident {
                match self.raw_string(if c == 'b' { i + 1 } else { i }) {
                    Some((_, past)) => i = past,
                    None => i += 1,
                }
            } else if self.starts_at(i, "//") || self.starts_at(i, "/*") {
                i = self.gap(i);
            } else {
                i += 1;
            }
        }
        i
    }

    /// The index of the `[` of the attribute that starts with the `#` at `i`. White space and comments may stand
    /// between the `#` and the `[`, as Rust reads them. None where no attribute starts at `i`.
    fn attribute_open(&self, i: usize) -> Option<usize> {
        if !self.starts_at(i, "#") {
            return None;
        }
        let open = self.gap(i + 1);
        (self.get(open) == Some('[')).then_some(open)
    }

    /// The value of the path attribute whose text runs from `begins` to `end` (its `]`), or none where its name is no
    /// `path`; a name that begins with `path`, such as `pathology`, is no path attribute. The value is some text where
    /// it is a string without escapes, and none where it is no plain text: a macro call, an escape, a string never
    /// closed, or no value at all. White space and comments may stand around the `=` and around the string.
    fn path_value_at(&self, begins: usize, end: usize) -> Option<Option<String>> {
        let name = self.gap(begins);
        if !self.starts_at(name, "path") || self.get(name + 4).is_some_and(ident) {
            return None;
        }
        let eq = self.gap(name + 4);
        if eq == end {
            return Some(None);
        }
        if self.get(eq) != Some('=') {
            return None;
        }
        let value = self.gap(eq + 1);
        if self.get(value) != Some('"') {
            return Some(None);
        }
        let (text, past) = self.rust_string(value);
        let Some(text) = text else {
            return Some(None);
        };
        // `rust_string` decodes escapes, so the raw text between the quotes is checked for a backslash.
        let escaped = self.chars[value + 1..past - 1].contains(&'\\');
        if escaped || self.gap(past) != end {
            return Some(None);
        }
        Some(Some(text))
    }

    /// In a Rust file, the string whose opening quote stands at `start`: its text, which is none when it is never
    /// closed, and the index past its closing quote (the end of the file when it is never closed).
    fn rust_string(&self, start: usize) -> (Option<String>, usize) {
        let mut text = String::new();
        let mut i = start + 1;
        while let Some(c) = self.get(i) {
            if c == '\\' {
                i = self.escape(i, &mut text);
            } else if c == '"' {
                return (Some(text), i + 1);
            } else {
                text.push(c);
                i += 1;
            }
        }
        (None, self.chars.len())
    }

    /// The index past the character literal or lifetime mark whose `'` stands at `quote`: a character is passed whole,
    /// and a lifetime is only its mark.
    fn character_end(&self, quote: usize) -> usize {
        if self.get(quote + 1) == Some('\\') {
            let mut i = quote + 3;
            while self.get(i).is_some_and(|c| c != '\'') {
                i += 1;
            }
            i + 1
        } else if self.get(quote + 2) == Some('\'') {
            quote + 3
        } else {
            quote + 1
        }
    }

    /// The raw string whose `r` stands at `r` (`r"..."`, `r#"..."#` and so on), read as Rust reads it: its text, which
    /// is none when it is never closed, and the index past it (the end of the file when it is never closed). None where
    /// no raw string begins there. A raw string has no escapes: it ends at a `"` followed by as many `#` as it opened
    /// with.
    fn raw_string(&self, r: usize) -> Option<(Option<String>, usize)> {
        let mut hashes = 0;
        while self.get(r + 1 + hashes) == Some('#') {
            hashes += 1;
        }
        if self.get(r + 1 + hashes) != Some('"') {
            return None;
        }
        let begins = r + 2 + hashes;
        let mut i = begins;
        while let Some(c) = self.get(i) {
            if c == '"' && (1..=hashes).all(|k| self.get(i + k) == Some('#')) {
                let text = self.chars[begins..i].iter().collect();
                return Some((Some(text), i + 1 + hashes));
            }
            i += 1;
        }
        Some((None, self.chars.len()))
    }

    /// A `#[path]` that stands before a `#[cfg(test)]` on the same item, with only attributes and comments between
    /// them. `test_module` reads the attributes that follow `#[cfg(test)]` only, so it would take the module for one
    /// with no path and leave out the file of its name. Its line is kept in `path_before_cfg`, and the guard stops on
    /// it.
    fn path_before_cfg_test(&mut self) {
        // `code` enters here at each `#`, and reads on only where the attribute that starts here is a `path` attribute:
        // `#[pathology]` is none.
        let Some(open) = self.attribute_open(self.at) else {
            return;
        };
        let begins = open + 1;
        let end = self.attribute_end(begins);
        if self.path_value_at(begins, end).is_none() {
            return;
        }
        let line = self.line(self.at);
        let mut i = end + 1;
        let mut cfg_test = false;
        loop {
            i = self.gap(i);
            let Some(open) = self.attribute_open(i) else {
                break;
            };
            let begins = open + 1;
            let end = self.attribute_end(begins);
            // Only the literal `#[cfg(test)]` marks a test module, as `code` reads it.
            let attribute: String = self.chars[begins..end.min(self.chars.len())].iter().collect();
            cfg_test |= open == i + 1 && attribute == "cfg(test)";
            i = end + 1;
        }
        if cfg_test {
            self.scanned.path_before_cfg.push(line);
        }
    }

    /// After `#[cfg(test)]`: where it marks `mod <name>;`, the module's name, whose file is a test whole. Attributes,
    /// comments and a visibility (`pub`, `pub(crate)`, `pub(in path)` and so on) may stand between them, and so may
    /// white space or a comment in the declaration. A `#[path = "..."]` among the attributes names the file instead. A
    /// `#[path]` whose value is no plain text names no file the guard can read, so its line is kept in `path_not_text`
    /// and the guard stops on it. A module inside a block is no test module here; its line is kept in `inside_blocks`.
    fn test_module(&mut self) {
        let line = self.line(self.at);
        let mut i = self.at;
        let mut path: Option<Option<String>> = None;
        loop {
            i = self.gap(i);
            let Some(open) = self.attribute_open(i) else {
                break;
            };
            let begins = open + 1;
            i = self.attribute_end(begins);
            if let Some(value) = self.path_value_at(begins, i) {
                path = Some(value);
            }
            i += 1;
        }
        i = self.gap(i);
        if self.starts_at(i, "pub") && !self.get(i + 3).is_some_and(ident) {
            i = self.gap(i + 3);
            if self.get(i) == Some('(') {
                // `pub(crate)`, `pub(super)`, `pub(self)` and `pub(in path)` hold no parenthesis inside them.
                while self.get(i).is_some_and(|c| c != ')') {
                    i += 1;
                }
                i = self.gap(i + 1);
            }
        }
        if !self.starts_at(i, "mod") || self.get(i + 3).is_some_and(ident) {
            return;
        }
        i = self.gap(i + 3);
        // A raw identifier names its module without the `r#`: `mod r#type;` declares `type.rs`.
        if self.starts_at(i, "r#") {
            i += 2;
        }
        let begins = i;
        while self.get(i).is_some_and(ident) {
            i += 1;
        }
        let name: String = self.chars[begins..i].iter().collect();
        i = self.gap(i);
        if self.get(i) != Some(';') || name.is_empty() {
            return;
        }
        // Rust takes the file of a module declared inside a block from that block's directory, which this scan does not
        // follow, so the guard stops on the module rather than list a file that may be the wrong one.
        if !self.open.is_empty() {
            self.scanned.inside_blocks.push(line);
            return;
        }
        match path {
            None => self.scanned.tests.push(name),
            Some(Some(file)) => self.scanned.test_paths.push(file),
            Some(None) => self.scanned.path_not_text.push(line),
        }
    }

    /// A string between two `quote`s. In a Rust file it is read by `rust_string`. In the page's code a `\` takes the
    /// character after it, and a string not closed on its line is none, and reading goes on after its quote.
    fn string(&mut self, quote: char) {
        let start = self.at;
        if self.rust {
            let (text, past) = self.rust_string(start);
            self.at = past;
            if let Some(text) = text {
                self.found(text, start);
            }
            return;
        }
        let mut text = String::new();
        let mut i = self.at + 1;
        while let Some(c) = self.get(i) {
            if c == '\\' {
                text.extend(self.get(i + 1));
                i += 2;
            } else if c == quote {
                self.at = i + 1;
                self.found(text, start);
                return;
            } else if c == '\n' {
                self.at = start + 1;
                return;
            } else {
                text.push(c);
                i += 1;
            }
        }
        self.at = self.chars.len();
    }

    /// In a Rust string, the escape that begins at the `\` at `i`: the characters it stands for are added to the text,
    /// and the index after it is given. A `\` before a line break takes the break and the blanks after it; one before a
    /// character no escape names is left as it is, and a malformed `\x` or `\u{..}` is read as its characters, which
    /// the compiler refuses before the text means anything.
    fn escape(&self, i: usize, text: &mut String) -> usize {
        let Some(next) = self.get(i + 1) else {
            return i + 1;
        };
        match next {
            'n' => text.push('\n'),
            'r' => text.push('\r'),
            't' => text.push('\t'),
            '0' => text.push('\0'),
            '\n' | '\r' => {
                let mut j = i + 1;
                while self.get(j).is_some_and(char::is_whitespace) {
                    j += 1;
                }
                return j;
            }
            'x' => {
                let digits: String = (i + 2..i + 4).filter_map(|k| self.get(k)).collect();
                if let Some(c) = u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32) {
                    text.push(c);
                    return i + 4;
                }
                text.push('x');
            }
            'u' if self.get(i + 2) == Some('{') => {
                let mut j = i + 3;
                let mut digits = String::new();
                while let Some(c) = self.get(j).filter(|c| c.is_ascii_hexdigit() || *c == '_') {
                    digits.push(c);
                    j += 1;
                }
                digits.retain(|c| c != '_');
                if self.get(j) == Some('}')
                    && let Some(c) = u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32)
                {
                    text.push(c);
                    return j + 1;
                }
                text.push('u');
            }
            other => text.push(other),
        }
        i + 2
    }

    /// In Rust, `'`: a character, whose quotes are passed over whole, or a lifetime, whose mark alone is.
    fn character(&mut self) {
        self.at = self.character_end(self.at);
    }

    /// Whether an `r` here begins a raw string: it stands alone or after a `b` that does, and a `"` or a `#` follows.
    fn raw_begins(&self) -> bool {
        let alone = |i: usize| i == 0 || !self.get(i - 1).is_some_and(ident);
        let after_b = self.at >= 1 && self.get(self.at - 1) == Some('b') && alone(self.at - 1);
        (alone(self.at) || after_b) && matches!(self.get(self.at + 1), Some('"' | '#'))
    }

    /// A raw string, from its `r` to its closing `"` and as many `#` as opened it, read by `raw_string`. An `r#` with
    /// no `"` after its marks begins a raw name, which is no literal.
    fn raw(&mut self) {
        let start = self.at;
        match self.raw_string(start) {
            None => self.at += 1,
            Some((text, past)) => {
                self.at = past;
                if let Some(text) = text {
                    self.found(text, start);
                }
            }
        }
    }

    /// A template of the page's code, each `${` in it read as code up to its closing brace and standing in the text as
    /// `${}`.
    fn template(&mut self) {
        let start = self.at;
        let mut text = String::new();
        self.at += 1;
        while let Some(c) = self.get(self.at) {
            if c == '\\' {
                text.extend(self.get(self.at + 1));
                self.at += 2;
            } else if c == '`' {
                self.at += 1;
                self.found(text, start);
                return;
            } else if self.starts("${") {
                text.push_str("${}");
                self.at += 2;
                self.code(true);
            } else {
                text.push(c);
                self.at += 1;
            }
        }
    }

    /// Whether a `/` here begins a regular expression in the page's code, not a division: what comes before it, past
    /// blanks, is nothing, a mark after which a value begins, an arrow, or a word after which one does.
    fn regex_begins(&self) -> bool {
        let mut i = self.at;
        while i > 0 && self.get(i - 1).is_some_and(char::is_whitespace) {
            i -= 1;
        }
        let Some(before) = i.checked_sub(1).and_then(|i| self.get(i)) else {
            return true;
        };
        if ident(before) {
            let mut begins = i;
            while begins > 0 && self.get(begins - 1).is_some_and(ident) {
                begins -= 1;
            }
            let word: String = self.chars[begins..i].iter().collect();
            return [
                "return", "typeof", "case", "in", "of", "void", "delete", "throw", "yield", "await",
            ]
            .contains(&word.as_str());
        }
        let arrow = before == '>' && i >= 2 && self.get(i - 2) == Some('=');
        arrow || "(,=:[!&|?{;".contains(before)
    }

    /// A regular expression, from its `/` to the `/` that closes it outside a class, and its flags: no text of the
    /// page's, so that its quotes and backticks open none. One not closed on its line is a division after all.
    fn regex(&mut self) {
        let mut i = self.at + 1;
        let mut class = false;
        while let Some(c) = self.get(i) {
            match c {
                '\\' => i += 1,
                '\n' => break,
                '[' => class = true,
                ']' => class = false,
                '/' if !class => {
                    i += 1;
                    while self.get(i).is_some_and(ident) {
                        i += 1;
                    }
                    self.at = i;
                    return;
                }
                _ => {}
            }
            i += 1;
        }
        self.at += 1;
    }
}

/// The entries of a directory, each by its path, in order; none where the directory is not there. A directory or an
/// entry that cannot be read stops the guard: what it holds is not passed over as if it held nothing wrong.
fn entries(dir: &Path) -> Vec<PathBuf> {
    let read = match fs::read_dir(dir) {
        Ok(read) => read,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => panic!("{}: {e}", dir.display()),
    };
    let mut paths: Vec<PathBuf> = (read.into_iter())
        .map(|entry| entry.unwrap_or_else(|e| panic!("{}: {e}", dir.display())).path())
        .collect();
    paths.sort();
    paths
}

/// The text of a file, or the guard stops at it, naming it.
pub(crate) fn text_of(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every file under `dir` whose extension is one of `extensions`, each directory's in order.
fn files(dir: &Path, extensions: &[&str], into: &mut Vec<PathBuf>) {
    for path in entries(dir) {
        if path.is_dir() {
            files(&path, extensions, into);
        } else if path.extension().is_some_and(|e| extensions.iter().any(|x| e == *x)) {
            into.push(path);
        }
    }
}

/// The directories of the flows the repository defines: each under `flow/` that holds a flow's file.
fn flows() -> Vec<PathBuf> {
    let flows: Vec<PathBuf> = (entries(&root().join("flow")).into_iter())
        .filter(|p| p.join(FLOW_FILE).is_file())
        .collect();
    assert!(!flows.is_empty(), "the flows' directory holds no flow");
    flows
}

/// What of a file beside the flows its words are, in which a name in braces is a place the engine fills: of a TOML
/// file, its lines but its comments; of a text of the engine's words, all of it.
fn filled(path: &Path, text: &str) -> String {
    if path.extension().is_some_and(|e| e == "toml") {
        let words = text.lines().filter(|line| !line.trim_start().starts_with('#'));
        words.collect::<Vec<_>>().join("\n")
    } else {
        text.to_string()
    }
}

/// Every name in braces the files beside the flows write in their words: the places the engine fills.
fn places() -> BTreeSet<String> {
    fn walk(dir: &Path, into: &mut BTreeSet<String>) {
        for path in entries(dir) {
            if path.is_dir() {
                if !path.join(FLOW_FILE).is_file() {
                    walk(&path, into);
                }
                continue;
            }
            let text = filled(&path, &text_of(&path));
            for piece in text.split('{').skip(1) {
                let Some((name, _)) = piece.split_once('}') else {
                    continue;
                };
                if !name.is_empty() && name.chars().all(ident) {
                    into.insert(name.to_string());
                }
            }
        }
    }
    let mut places = BTreeSet::new();
    walk(&root().join("flow"), &mut places);
    places
}

/// The kinds the page's interface tags what it sends with: each variant of an enum of the web crate tagged by `kind`,
/// named as its `rename_all` names it.
fn interface_kinds() -> BTreeSet<String> {
    let mut kinds = BTreeSet::new();
    for path in entries(&root().join("crates/web/src")) {
        if path.is_dir() {
            continue;
        }
        let text = text_of(&path);
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            if !(line.starts_with("#[serde(") && line.contains("tag = \"kind\"")) {
                continue;
            }
            let snake = line.contains("rename_all = \"snake_case\"");
            let Some(_) = lines.by_ref().find(|l| l.starts_with("pub enum ")) else {
                break;
            };
            for line in lines.by_ref().take_while(|l| !l.starts_with('}')) {
                let Some(rest) = line.strip_prefix("    ") else {
                    continue;
                };
                let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
                    continue;
                }
                kinds.insert(if snake { snake_cased(&name) } else { camel_cased(&name) });
            }
        }
    }
    kinds
}

/// A variant's name as `rename_all = "camelCase"` writes it.
fn camel_cased(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map(|c| c.to_ascii_lowercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

/// A variant's name as `rename_all = "snake_case"` writes it.
fn snake_cased(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// Whether a literal is the name of an event the page's code listens for, given to `addEventListener` or
/// `removeEventListener` on its line: the browser's word.
fn listened(lines: &[&str], literal: &Literal) -> bool {
    let line = literal.line.checked_sub(1).and_then(|i| lines.get(i));
    line.is_some_and(|l| {
        ['\'', '"']
            .iter()
            .any(|q| l.contains(&format!("EventListener({q}{}{q}", literal.text)))
    })
}

/// The names the flows give that are not the engine's own: each cell, line, group and block of every flow the
/// repository defines, without what the engine declares.
fn flow_names() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut engines = places();
    engines.extend(interface_kinds());
    let format = [CELLS_DIR, LINES_DIR, BLOCKS_DIR, TESTS_DIR, DATA_DIR, OF_A_CELL];
    let dirs = format.iter().filter_map(|d| Path::new(d).file_name());
    engines.extend(dirs.map(|d| d.to_string_lossy().into_owned()));
    for dir in flows() {
        let source = flow::read(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        let has = has(&dir);
        let compiled = flow::compile(&source, &has).unwrap_or_else(|f| panic!("{}: {f:?}", dir.display()));
        for set in [&has.sources, &has.acts, &has.tools, &has.system] {
            engines.extend(set.iter().cloned());
        }
        for (name, block) in &compiled.blocks {
            if Path::new(&block.file).parent() == Some(Path::new(DATA_DIR)) {
                engines.insert(name.to_string());
                engines.extend(block.values.iter().flatten().cloned());
            }
        }
        names.extend(given(&compiled));
    }
    names.retain(|n| !engines.contains(n));
    names
}

/// The names a flow gives: its own, and each of its cells, lines, groups and blocks.
fn given(compiled: &flow::Compiled) -> BTreeSet<String> {
    let mut names = BTreeSet::from([compiled.name.clone()]);
    names.extend(compiled.cells.iter().map(|c| c.id.as_str().to_string()));
    names.extend(compiled.lines.keys().cloned());
    names.extend(compiled.groups.keys().cloned());
    names.extend(compiled.blocks.keys().map(ToString::to_string));
    names
}

/// The Rust files of the crates that are no tests, each read: each under a crate's `src`, but the file of a module
/// marked `#[cfg(test)]`, named by its name or by its `#[path]`, and every file under it.
pub(crate) fn rust_sources() -> Vec<(PathBuf, Scanned)> {
    let mut all = Vec::new();
    for krate in entries(&root().join("crates")) {
        files(&krate.join("src"), &["rs"], &mut all);
    }
    without_test_files(all)
}

/// Each of the sources `all` that is no test module's file, read: a file named as a test by its module's name or its
/// `#[path]` is left out, with every file under it.
fn without_test_files(all: Vec<PathBuf>) -> Vec<(PathBuf, Scanned)> {
    let scanned: Vec<(PathBuf, Scanned)> = (all.into_iter())
        .map(|p| {
            let text = text_of(&p);
            let scanned = Scanner::scan(&text, true);
            (p, scanned)
        })
        .collect();
    let mut tests: Vec<PathBuf> = Vec::new();
    for (path, s) in &scanned {
        if let Some(line) = s.inside_blocks.first() {
            panic!(
                "{}:{line}: a test module declared inside a block; Rust takes its file from the block's directory, \
                 which this guard does not follow, so declare it at the top of its file",
                path.display()
            );
        }
        if let Some(line) = s.path_before_cfg.first() {
            panic!(
                "{}:{line}: a `#[path]` stands before `#[cfg(test)]`; the guard reads only the attributes that follow \
                 `#[cfg(test)]`, so write `#[cfg(test)]` first",
                path.display()
            );
        }
        if let Some(line) = s.path_not_text.first() {
            panic!(
                "{}:{line}: a `#[path]` whose value is no plain text; the guard reads a path only as \
                 `#[path = \"...\"]` with no escape, so write the file's name that way",
                path.display()
            );
        }
        // A module declared with a `#[path]` is the file the path names, and the directory named after that file.
        if let Some(dir) = path.parent() {
            for file in s.test_paths.iter().map(|rel| dir.join(rel)) {
                tests.push(file.with_extension(""));
                tests.push(file);
            }
        }
        let root_of_its_own = path
            .file_name()
            .is_some_and(|n| n == "main.rs" || n == "lib.rs" || n == "mod.rs");
        let base = if root_of_its_own {
            path.parent().map(Path::to_path_buf)
        } else {
            path.parent().zip(path.file_stem()).map(|(p, s)| p.join(s))
        };
        let Some(base) = base else { continue };
        for module in &s.tests {
            tests.push(base.join(format!("{module}.rs")));
            tests.push(base.join(module));
        }
    }
    (scanned.into_iter())
        .filter(|(p, _)| !tests.iter().any(|t| p.starts_with(t)))
        .collect()
}

/// The page's code that is no test, each read: each TypeScript file under `client/src` whose name says no test,
/// fixture, mock or made-up data, and each such file but a test that one of them imports, as the page then runs it.
fn page_sources() -> Vec<(PathBuf, Scanned)> {
    let mut all = Vec::new();
    files(&root().join("client").join("src"), &["ts", "tsx"], &mut all);
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    let test = |p: &Path| name(p).contains("test");
    let made_up = |p: &Path| ["fixture", "mock", "fake"].iter().any(|w| name(p).contains(w));
    let mut sources: Vec<PathBuf> = all.iter().filter(|p| !test(p) && !made_up(p)).cloned().collect();
    let mut i = 0;
    while i < sources.len() {
        let text = text_of(&sources[i]);
        let dir = sources[i].parent().map(Path::to_path_buf).unwrap_or_default();
        for imported in imports(&text) {
            let path = dir.join(&imported);
            let file = ["ts", "tsx"]
                .iter()
                .map(|e| path.with_extension(e))
                .find(|f| all.contains(f));
            if let Some(file) = file.filter(|f| !test(f) && !sources.contains(f)) {
                sources.push(file);
            }
        }
        i += 1;
    }
    (sources.into_iter())
        .map(|p| {
            let text = text_of(&p);
            let scanned = Scanner::scan(&text, false);
            (p, scanned)
        })
        .collect()
}

/// The modules a file of the page's code imports by a path of its own (`from './mock'`), each as written; what it
/// imports from a package, or only when asked (`import('./fixtures')`), is no part of it as it runs.
fn imports(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        let begins = ["import ", "export ", "}"].iter().any(|w| line.starts_with(w));
        let Some(at) = line.find(" from '").filter(|_| begins) else {
            continue;
        };
        let rest = &line[at + " from '".len()..];
        if let Some(path) = rest.split('\'').next().filter(|p| p.starts_with('.')) {
            out.push(path.to_string());
        }
    }
    out
}

/// Whether a name is no word of prose or of the code's own: it holds a digit or an `_`.
fn no_word(name: &str) -> bool {
    name.chars().any(|c| c.is_ascii_digit() || c == '_')
}

/// The names a literal holds, as the module says: itself whole; or, inside a longer text, each name written
/// between backticks, and each that is no word, holding a digit or an `_`, wherever it stands. The path of a drawing,
/// a move and then only commands, numbers and their marks, is no text, and holds none.
fn named<'a>(text: &str, names: &'a BTreeSet<String>) -> Vec<&'a str> {
    if let Some(name) = names.get(text) {
        return vec![name.as_str()];
    }
    let drawn = text.starts_with(['M', 'm'])
        && (text.chars()).all(|c| c.is_ascii_digit() || c.is_whitespace() || "MmLlHhVvCcSsQqTtAaZz.,-+".contains(c));
    if drawn {
        return Vec::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !(ident(chars[i]) || chars[i] == '.') {
            i += 1;
            continue;
        }
        let begins = i;
        while i < chars.len() && (ident(chars[i]) || chars[i] == '.') {
            i += 1;
        }
        let token: String = chars[begins..i].iter().collect();
        let token = token.trim_end_matches('.');
        let Some(name) = names.get(token) else { continue };
        let quoted = begins > 0 && chars[begins - 1] == '`' && chars.get(begins + token.chars().count()) == Some(&'`');
        if quoted || no_word(token) {
            out.push(name.as_str());
        }
    }
    out
}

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

/// What a source names that the guard finds fault with, each as `<path>:<line>: <what>`: each name of the flows it
/// writes in a literal, or as a key of an object where that is a name with a digit or an `_`, but a name its marker of
/// an external format lists, in the item the marker stands before; and each word a marker lists that stops no such
/// finding in its item.
fn faults(at: &str, text: &str, scanned: &Scanned, names: &BTreeSet<String>) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    let mut stopped = BTreeSet::new();
    let mut said_by_a_marker = |region: Option<usize>, name: &str| {
        let listed = region.is_some_and(|r| scanned.external[r].words.iter().any(|w| w == name));
        if let (true, Some(r)) = (listed, region) {
            stopped.insert((r, name.to_string()));
        }
        listed
    };
    for literal in scanned.literals.iter().filter(|l| !listened(&lines, l)) {
        for name in named(&literal.text, names) {
            if !said_by_a_marker(literal.region, name) {
                found.push(format!("{at}:{}: {name} in \"{}\"", literal.line, literal.text));
            }
        }
    }
    for key in &scanned.keys {
        for name in named(&key.text, names).into_iter().filter(|n| no_word(n)) {
            if !said_by_a_marker(key.region, name) {
                found.push(format!("{at}:{}: {name}, a key", key.line));
            }
        }
    }
    for (region, marker) in scanned.external.iter().enumerate() {
        for word in marker
            .words
            .iter()
            .filter(|w| !stopped.contains(&(region, (*w).clone())))
        {
            let why = if names.contains(word) {
                "stands nowhere in its item where it would be found"
            } else {
                "is no name a flow gives"
            };
            found.push(format!(
                "{at}:{}: the external-format marker lists {word}, which {why}",
                marker.line
            ));
        }
    }
    found
}

#[test]
fn no_source_names_a_cell_line_group_or_block_of_a_flow() {
    let names = flow_names();
    assert!(
        names.contains("plan_owner"),
        "the flows' names are collected: {names:?}"
    );
    let root = root();
    let mut found = Vec::new();
    for (path, scanned) in rust_sources().into_iter().chain(page_sources()) {
        let at = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
        found.extend(faults(&at, &text_of(&path), &scanned, &names));
    }
    assert!(
        found.is_empty(),
        "these sources name a cell, a line, a group or a block of a flow, which the code reads from the flow's \
         definition instead, or mark a word of an external format that they do not need:\n{}",
        found.join("\n")
    );
}

/// Whether a text puts a number after the noun it numbers with a place that names nothing, as `work {}` or `Items {}`:
/// a number the engine writes in words is written by one writer (`store::WorkNumber`, `store::ItemNumber`), named for
/// what it is where the place stands, as `{work}` or `{item}` is.
fn written_bare(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["work", "item", "works", "items"]
        .iter()
        .any(|noun| (lower.match_indices(&format!("{noun} {{}}"))).any(|(at, _)| !lower[..at].ends_with(ident)))
}

/// Whether a text writes by hand the letter a work's or an item's number is written with, before a place: `W{}` or
/// `#{item}`, which the one writer of each number does (`store::WorkNumber`, `store::ItemNumber`).
fn written_by_hand(text: &str) -> bool {
    text.contains("#{") || (text.match_indices("W{")).any(|(at, _)| !text[..at].ends_with(ident))
}

/// The file of the one writer of a work's number and of an item's, which is the one place that writes their letters.
const WRITER: &str = "crates/store/src/items.rs";

#[test]
fn no_source_writes_the_number_of_a_work_or_an_item_into_a_sentence_by_a_place_that_names_nothing() {
    let root = root();
    let mut found = Vec::new();
    let mut read = 0;
    for (path, scanned) in rust_sources() {
        let at = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
        read += scanned.literals.len();
        let by_hand = at != WRITER;
        let bad = |text: &str| written_bare(text) || (by_hand && written_by_hand(text));
        for literal in scanned.literals.iter().filter(|l| bad(&l.text)) {
            found.push(format!("{at}:{}: \"{}\"", literal.line, literal.text));
        }
    }
    assert!(read > 1000, "the sources are read: {read} literals");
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
