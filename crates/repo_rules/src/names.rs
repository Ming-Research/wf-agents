//! The guard of names: no code of the engine's and none of the page's names a particular cell, line, group or block of
//! a flow (principle engine-knows-no-cell). It compiles every flow the repository defines, collects every name those
//! flows give (each cell, line, group and block, a datum each cell has its own of by its name as made),
//! leaves out what the engine itself declares, read from its declarations (the sources, acts, tools and system parts of
//! what it has, its data beside the flows and their values, every place the words beside the flows fill, the kinds its
//! page's interface tags what it sends with, and the directories of the format), and fails where a source that is not a
//! test holds one of the rest: as a string literal whole, inside a longer one, or as a key of an object written in the
//! page's code, in each Rust file of a crate's `src` outside its items marked `#[cfg(test)]` and the files the
//! project's declaration names as tests (`tests.rs` and `tests/`), and in the page's code without its tests, fixtures,
//! mocks and made-up data, but for those a module of it imports. It reads no module declaration: the check of test
//! modules (in `silent`) holds that each file a test module names is one of those test files, and it is the one place
//! that reads a declaration. Inside a Rust file, only the literal `#[cfg(test)]` marks an item as a test.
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
//! It reads every source of the repository once and compiles the five flows, 0.18 s on CI (the fast run of 11 December
//! 2026). It is worth that: a name written in the code holds for one flow alone, and nothing else finds it until a flow
//! renames the thing and the code silently stops finding it.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use flow::{BLOCKS_DIR, CELLS_DIR, DATA_DIR, FLOW_FILE, Has, LINES_DIR, OF_A_CELL, TESTS_DIR};

use crate::{root, silent, white_space};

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
/// marked `#[cfg(test)]`; in the page's code, each key of an object written without quotes; and its markers of an
/// external format.
#[derive(Debug, Default)]
pub(crate) struct Scanned {
    pub(crate) literals: Vec<Literal>,
    keys: Vec<Literal>,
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

/// How the scan treats a byte of code, by the table `CLASS`: one it steps over (`PLAIN`), a character of a word that is
/// ASCII (`WORD`), the first byte of a character outside ASCII (`WIDE`), or one the scan may act on (`MARK`).
const PLAIN: u8 = 0;
const WORD: u8 = 1;
const WIDE: u8 = 2;
const MARK: u8 = 3;

static CLASS: [u8; 256] = classes();

const fn classes() -> [u8; 256] {
    let mut table = [PLAIN; 256];
    let mut at = 0;
    while at < 256 {
        let byte = at as u8;
        table[at] = if byte.is_ascii_alphanumeric() || byte == b'_' {
            WORD
        } else if byte >= 0x80 {
            WIDE
        } else if matches!(
            byte,
            b'/' | b'#' | b'"' | b'\'' | b'`' | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b';' | b','
        ) {
            MARK
        } else {
            PLAIN
        };
        at += 1;
    }
    table
}

/// Reads a source, Rust or the page's TypeScript. In Rust a literal stands between `"` (a raw string between its own
/// marks), and `'` begins a character or a lifetime; in the page's code it stands between `'`, `"` or `` ` ``, and a
/// `'` or `"` not closed on its line begins none, being an apostrophe of a text or a mark of a regular expression.
///
/// It reads the bytes of the text, since the profile CI builds this crate with is unoptimised and every step costs: it
/// acts only at the bytes that begin a comment, a literal or a bracket, passes a word whole, and finds the end of a
/// comment or a literal by the standard library's search. Every byte it acts on is ASCII and it passes a character
/// outside ASCII whole, so each index it keeps lies on a character boundary.
pub(crate) struct Scanner<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
    rust: bool,
    /// Where each line begins, by the index of its first byte.
    lines: Vec<usize>,
    /// The brackets open now, innermost last: `(`, `[` or `{`.
    open: Vec<u8>,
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

impl<'a> Scanner<'a> {
    pub(crate) fn scan(text: &'a str, rust: bool) -> Scanned {
        let lines = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        let mut scanner = Scanner {
            text,
            bytes: text.as_bytes(),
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

    fn byte(&self, i: usize) -> Option<u8> {
        self.bytes.get(i).copied()
    }

    /// The character that begins at the byte `i`, which is none at or past the end.
    fn char_at(&self, i: usize) -> Option<char> {
        if i < self.bytes.len() {
            self.text[i..].chars().next()
        } else {
            None
        }
    }

    /// The character that ends at the byte `i`, which is none at the beginning.
    fn char_before(&self, i: usize) -> Option<char> {
        self.text[..i].chars().next_back()
    }

    fn starts_at(&self, i: usize, s: &str) -> bool {
        self.bytes.get(i..).is_some_and(|rest| rest.starts_with(s.as_bytes()))
    }

    fn starts(&self, s: &str) -> bool {
        self.starts_at(self.at, s)
    }

    /// The index past the white space that begins at `i`, as the language of the text gives it: Rust's white space
    /// between tokens, or ECMAScript's white space and line terminators.
    fn skip_white(&self, mut i: usize) -> usize {
        while let Some(c) = self.char_at(i)
            && self.white(c)
        {
            i += c.len_utf8();
        }
        i
    }

    /// The index at which the white space that ends at `i` begins, by the same rule: `i` itself where none ends there.
    fn skip_white_back(&self, mut i: usize) -> usize {
        while let Some(c) = self.char_before(i)
            && self.white(c)
        {
            i -= c.len_utf8();
        }
        i
    }

    /// Whether `c` is white space in the text the scan reads: Rust's white space between tokens in a Rust file, and
    /// ECMAScript's white space and line terminators otherwise.
    fn white(&self, c: char) -> bool {
        if self.rust {
            white_space::separates_tokens(c)
        } else {
            white_space::separates_tokens_in_ecmascript(c)
        }
    }

    /// The index past the blanks that a line continuation in a string passes over, from `i`.
    fn skip_continuation(&self, mut i: usize) -> usize {
        while let Some(b) = self.byte(i)
            && white_space::continuation_blank(b)
        {
            i += 1;
        }
        i
    }

    /// The index past the word of identifier characters that begins at `i`: `i` itself where none does.
    fn word_end(&self, mut i: usize) -> usize {
        while i < self.bytes.len() {
            match CLASS[usize::from(self.bytes[i])] {
                WORD => i += 1,
                WIDE => match self.char_at(i) {
                    Some(c) if ident(c) => i += c.len_utf8(),
                    _ => break,
                },
                _ => break,
            }
        }
        i
    }

    /// The index of the first line end at or after `from`, which is the end of the text where there is none: a line
    /// feed in Rust, any line terminator of ECMAScript in the page's code.
    fn line_end(&self, from: usize) -> usize {
        let ends = |c: char| match self.rust {
            true => c == '\n',
            false => white_space::ecmascript_line_terminator(c),
        };
        match self.text[from..].find(ends) {
            Some(n) => from + n,
            None => self.bytes.len(),
        }
    }

    /// Whether a line terminator of ECMAScript begins at the byte `i`, which may stand inside a character.
    fn page_line_ends(&self, i: usize) -> bool {
        matches!(self.byte(i), Some(b'\n' | b'\r')) || self.starts_at(i, "\u{2028}") || self.starts_at(i, "\u{2029}")
    }

    /// The index past the first `*/` at or after `from`, which is the end of the text where there is none.
    fn comment_end(&self, from: usize) -> usize {
        match self.text[from..].find("*/") {
            Some(n) => from + n + 2,
            None => self.bytes.len(),
        }
    }

    fn line(&self, i: usize) -> usize {
        self.lines.partition_point(|&start| start <= i)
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
            } else if i < self.bytes.len() {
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
        let whole = self.text;
        let text = &whole[begins..self.at];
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
        let len = self.bytes.len();
        while self.at < len {
            let b = self.bytes[self.at];
            match CLASS[usize::from(b)] {
                PLAIN => {
                    self.at += 1;
                    while self.at < len && CLASS[usize::from(self.bytes[self.at])] == PLAIN {
                        self.at += 1;
                    }
                }
                WORD => self.word(),
                WIDE => self.wide(),
                MARK => match b {
                    b'/' => self.slash(),
                    b'#' if self.rust && self.starts("#[cfg(test)]") => {
                        self.at += "#[cfg(test)]".len();
                        if self.test.is_none() {
                            self.test = Some(Marked {
                                base: self.open.len(),
                                item: self.item_begins(),
                            });
                        }
                    }
                    b'"' => self.string(b'"'),
                    b'\'' if self.rust => self.character(),
                    b'\'' => self.string(b'\''),
                    b'`' if !self.rust => self.template(),
                    b'(' | b'[' => {
                        self.open.push(b);
                        self.at += 1;
                    }
                    b')' | b']' => {
                        self.open.pop();
                        self.ends_at_closer(false);
                        self.at += 1;
                    }
                    b'{' => {
                        self.open.push(b);
                        open += 1;
                        self.at += 1;
                    }
                    b'}' => {
                        if in_template && open == 0 {
                            self.at += 1;
                            return;
                        }
                        self.open.pop();
                        open = open.saturating_sub(1);
                        self.ends_at_closer(true);
                        self.at += 1;
                    }
                    b';' => {
                        self.ends_at_semicolon();
                        self.at += 1;
                    }
                    b',' => {
                        self.ends_at_comma();
                        self.at += 1;
                    }
                    _ => self.at += 1,
                },
                _ => unreachable!("every byte has one of the four classes"),
            }
        }
    }

    /// A `/`: a comment, a regular expression of the page's code, or none of them.
    fn slash(&mut self) {
        if self.starts("//") {
            let begins = self.at + 2;
            self.at = self.line_end(begins);
            self.marker(begins);
        } else if self.starts("/*") {
            if self.rust {
                self.at = self.block_comment_end(self.at);
            } else {
                // A page's TypeScript block comment does not nest.
                self.at = self.comment_end(self.at + 2);
            }
        } else if !self.rust && self.regex_begins() {
            self.regex();
        } else {
            self.at += 1;
        }
    }

    /// The first byte of a character outside ASCII: it begins a word where the character is an identifier character,
    /// and is passed whole where it is not.
    fn wide(&mut self) {
        match self.char_at(self.at) {
            Some(c) if ident(c) => self.word(),
            Some(c) => self.at += c.len_utf8(),
            None => unreachable!("the scan stands inside the text"),
        }
    }

    /// A word of identifier characters, at its first character. In Rust it may begin a raw string, in the page's code a
    /// key, and nothing else in it is read, so it is passed whole. The scan stands at a word's first character and
    /// never inside one: each step before it ends past a character that is no identifier character (a mark, a quote,
    /// the end of a comment or of a word), so a raw string and a key, which begin only at a word's first character, are
    /// looked for here alone.
    fn word(&mut self) {
        if self.rust {
            if let Some(r) = self.raw_begins() {
                self.at = r;
                self.raw();
                return;
            }
        } else if self.key_begins() {
            self.key();
            return;
        }
        self.at = self.word_end(self.at);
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
    /// not the declaration's own body: a `{`, a `[`, a `=`, a `|`, a `&` or a `>` follows it. Only ECMAScript's white
    /// space is passed over, not a line terminator: after a line break the next line may begin a statement.
    fn type_goes_on(&self) -> bool {
        let mut i = self.at + 1;
        while let Some(c) = self.char_at(i)
            && white_space::ecmascript_white_space(c)
        {
            i += c.len_utf8();
        }
        matches!(self.byte(i), Some(b'{' | b'[' | b'=' | b'|' | b'&' | b'>'))
    }

    /// Whether the `}` at the scan's place, in the page's code, is followed, past blanks and line ends, by the branch
    /// that goes on its statement: `else`, `catch` or `finally`, as in `if (..) { .. } else { .. }`.
    fn branch_follows(&self) -> bool {
        let i = self.skip_white(self.at + 1);
        ["else", "catch", "finally"]
            .iter()
            .any(|word| self.starts_at(i, word) && !self.char_at(i + word.len()).is_some_and(ident))
    }

    /// Whether the expression a `}` at the scan's place ends goes on after it, as a statement or an arm marked as a
    /// test does: with an `else`, a method call or a `?`.
    fn expression_goes_on(&self) -> bool {
        let i = self.skip_white(self.at + 1);
        let else_follows = self.starts_at(i, "else") && !self.char_at(i + 4).is_some_and(ident);
        else_follows || matches!(self.byte(i), Some(b'.' | b'?'))
    }

    /// Whether what stands here, after comments, attributes and `pub`, begins an item: one of the words that begin
    /// them. A `///` or `//` line and a `/* */` comment before the item are passed over.
    fn item_begins(&self) -> bool {
        let len = self.bytes.len();
        let mut i = self.at;
        loop {
            i = self.skip_white(i);
            if self.starts_at(i, "//") {
                i = self.line_end(i);
                continue;
            }
            if self.starts_at(i, "/*") {
                i = self.comment_end(i + 2);
                continue;
            }
            if !self.starts_at(i, "#[") {
                break;
            }
            let mut depth = 0usize;
            while i < len {
                let b = self.bytes[i];
                i += 1;
                match b {
                    b'[' => depth += 1,
                    b']' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        let word_at = |i: usize| {
            let end = self.word_end(i);
            (&self.text[i..end], end)
        };
        let (mut word, end) = word_at(i);
        if word == "pub" {
            i = self.skip_white(end);
            if self.byte(i) == Some(b'(') {
                while i < len && self.bytes[i] != b')' {
                    i += 1;
                }
                i = self.skip_white((i + 1).min(len));
            }
            word = word_at(i).0;
        }
        [
            "fn", "struct", "enum", "mod", "impl", "trait", "use", "static", "const", "type", "extern", "unsafe",
            "async",
        ]
        .contains(&word)
    }

    /// Whether a name here begins a key of an object written without quotes, in the page's code: the innermost bracket
    /// open is a brace, the name comes first in it or after a comma, and a `:` follows it, or `?:`.
    fn key_begins(&self) -> bool {
        if self.open.last() != Some(&b'{') || self.char_before(self.at).is_some_and(ident) {
            return false;
        }
        let i = self.skip_white_back(self.at);
        if !matches!(i.checked_sub(1).and_then(|i| self.byte(i)), Some(b'{' | b',')) {
            return false;
        }
        let mut j = self.word_end(self.at);
        if self.byte(j) == Some(b'?') {
            j += 1;
        }
        self.byte(j) == Some(b':') && self.byte(j + 1) != Some(b':')
    }

    /// A key of an object written without quotes, kept with the line it stands on.
    fn key(&mut self) {
        let start = self.at;
        self.at = self.word_end(start);
        if self.test.is_none() {
            let text = self.text[start..self.at].to_string();
            let (line, region) = (self.line(start), self.region());
            self.scanned.keys.push(Literal { text, line, region });
        }
    }

    /// In a Rust file, the string whose opening quote stands at `start`: its text, which is none when it is never
    /// closed, and the index past its closing quote (the end of the file when it is never closed).
    fn rust_string(&self, start: usize) -> (Option<String>, usize) {
        let len = self.bytes.len();
        let mut text = String::new();
        let mut i = start + 1;
        let mut run = i;
        while i < len {
            match self.bytes[i] {
                b'\\' => {
                    text.push_str(&self.text[run..i]);
                    i = self.escape(i, &mut text);
                    run = i;
                }
                b'"' => {
                    text.push_str(&self.text[run..i]);
                    return (Some(text), i + 1);
                }
                _ => i += 1,
            }
        }
        (None, len)
    }

    /// The index past the character literal or lifetime mark whose `'` stands at `quote`: a character is passed whole,
    /// and a lifetime is only its mark.
    fn character_end(&self, quote: usize) -> usize {
        match self.char_at(quote + 1) {
            Some('\\') => {
                // The escaped character is passed, then everything up to the closing quote.
                let escaped = match self.char_at(quote + 2) {
                    Some(c) => c.len_utf8(),
                    None => 1,
                };
                let mut i = quote + 2 + escaped;
                while i < self.bytes.len() && self.bytes[i] != b'\'' {
                    i += 1;
                }
                i + 1
            }
            Some(c) if self.byte(quote + 1 + c.len_utf8()) == Some(b'\'') => quote + 2 + c.len_utf8(),
            _ => quote + 1,
        }
    }

    /// The raw string whose `r` stands at `r` (`r"..."`, `r#"..."#` and so on), read as Rust reads it: its text, which
    /// is none when it is never closed, and the index past it (the end of the file when it is never closed). None where
    /// no raw string begins there. A raw string has no escapes: it ends at a `"` followed by as many `#` as it opened
    /// with.
    fn raw_string(&self, r: usize) -> Option<(Option<String>, usize)> {
        let mut hashes = 0;
        while self.byte(r + 1 + hashes) == Some(b'#') {
            hashes += 1;
        }
        if self.byte(r + 1 + hashes) != Some(b'"') {
            return None;
        }
        let begins = r + 2 + hashes;
        let mut from = begins;
        while let Some(n) = self.text[from..].find('"') {
            let i = from + n;
            if (1..=hashes).all(|k| self.byte(i + k) == Some(b'#')) {
                return Some((Some(self.text[begins..i].to_string()), i + 1 + hashes));
            }
            from = i + 1;
        }
        Some((None, self.bytes.len()))
    }

    /// A string between two `quote`s. In a Rust file it is read by `rust_string`. In the page's code a `\` takes the
    /// character after it, or a carriage return and line feed after it as one break, and a string not closed before a
    /// line feed or a carriage return is none, and reading goes on after its quote; U+2028 and U+2029 may stand in one.
    fn string(&mut self, quote: u8) {
        let start = self.at;
        if self.rust {
            let (text, past) = self.rust_string(start);
            self.at = past;
            if let Some(text) = text {
                self.found(text, start);
            }
            return;
        }
        let len = self.bytes.len();
        let mut text = String::new();
        let mut i = start + 1;
        let mut run = i;
        while i < len {
            match self.bytes[i] {
                b'\\' => {
                    text.push_str(&self.text[run..i]);
                    i += 1;
                    if let Some(c) = self.char_at(i) {
                        text.push(c);
                        i += c.len_utf8();
                        if c == '\r' && self.byte(i) == Some(b'\n') {
                            text.push('\n');
                            i += 1;
                        }
                    }
                    run = i;
                }
                b if b == quote => {
                    text.push_str(&self.text[run..i]);
                    self.at = i + 1;
                    self.found(text, start);
                    return;
                }
                b'\n' | b'\r' => {
                    self.at = start + 1;
                    return;
                }
                _ => i += 1,
            }
        }
        self.at = len;
    }

    /// In a Rust string, the escape that begins at the `\` at `i`: the characters it stands for are added to the text,
    /// and the index after it is given. A `\` before a line break takes the break and the space, tab, line feed and
    /// carriage return after it; one before a character no escape names is left as it is, and a malformed `\x` or
    /// `\u{..}` is read as its characters, which the compiler refuses before the text means anything.
    fn escape(&self, i: usize, text: &mut String) -> usize {
        let Some(next) = self.char_at(i + 1) else {
            return i + 1;
        };
        match next {
            'n' => text.push('\n'),
            'r' => text.push('\r'),
            't' => text.push('\t'),
            '0' => text.push('\0'),
            '\n' | '\r' => return self.skip_continuation(i + 1),
            'x' => {
                let digits: String = self.text[i + 2..].chars().take(2).collect();
                // default: an escape that is no character is kept as the letter after the backslash; rustc rejects
                // such a source, and the literal is still read.
                if let Some(c) = u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32) {
                    text.push(c);
                    return i + 4;
                }
                text.push('x');
            }
            'u' if self.byte(i + 2) == Some(b'{') => {
                let mut j = i + 3;
                let mut digits = String::new();
                while let Some(b) = self.byte(j).filter(|b| b.is_ascii_hexdigit() || *b == b'_') {
                    digits.push(char::from(b));
                    j += 1;
                }
                digits.retain(|c| c != '_');
                if self.byte(j) == Some(b'}')
                    // default: an escape that is no character is kept as the letter after the backslash; rustc
                    // rejects such a source, and the literal is still read.
                    && let Some(c) = u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32)
                {
                    text.push(c);
                    return j + 1;
                }
                text.push('u');
            }
            other => text.push(other),
        }
        i + 1 + next.len_utf8()
    }

    /// In Rust, `'`: a character, whose quotes are passed over whole, or a lifetime, whose mark alone is.
    fn character(&mut self) {
        self.at = self.character_end(self.at);
    }

    /// Where the `r` of a raw string stands, if the word the scan stands at begins one: `r`, or a `b` (a byte string) or
    /// a `c` (a C string) before it, and a `"` or a `#` after it.
    fn raw_begins(&self) -> Option<usize> {
        let r = match (self.bytes[self.at], self.byte(self.at + 1)) {
            (b'r', _) => self.at,
            (b'b' | b'c', Some(b'r')) => self.at + 1,
            _ => return None,
        };
        matches!(self.byte(r + 1), Some(b'"' | b'#')).then_some(r)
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
        let len = self.bytes.len();
        let mut text = String::new();
        self.at += 1;
        let mut run = self.at;
        while self.at < len {
            match self.bytes[self.at] {
                b'\\' => {
                    text.push_str(&self.text[run..self.at]);
                    self.at += 1;
                    if let Some(c) = self.char_at(self.at) {
                        text.push(c);
                        self.at += c.len_utf8();
                    }
                    run = self.at;
                }
                b'`' => {
                    text.push_str(&self.text[run..self.at]);
                    self.at += 1;
                    self.found(text, start);
                    return;
                }
                b'$' if self.starts("${") => {
                    text.push_str(&self.text[run..self.at]);
                    text.push_str("${}");
                    self.at += 2;
                    self.code(true);
                    run = self.at;
                }
                _ => self.at += 1,
            }
        }
    }

    /// Whether a `/` here begins a regular expression in the page's code, not a division: what comes before it, past
    /// blanks, is nothing, a mark after which a value begins, an arrow, or a word after which one does.
    fn regex_begins(&self) -> bool {
        let i = self.skip_white_back(self.at);
        let Some(before) = self.char_before(i) else {
            return true;
        };
        if ident(before) {
            let mut begins = i;
            while let Some(c) = self.char_before(begins)
                && ident(c)
            {
                begins -= c.len_utf8();
            }
            let word = &self.text[begins..i];
            return [
                "return", "typeof", "case", "in", "of", "void", "delete", "throw", "yield", "await",
            ]
            .contains(&word);
        }
        let arrow = before == '>' && i >= 2 && self.bytes[i - 2] == b'=';
        arrow || "(,=:[!&|?{;".contains(before)
    }

    /// A regular expression, from its `/` to the `/` that closes it outside a class, and its flags: no text of the
    /// page's, so that its quotes and backticks open none. One not closed on its line is a division after all.
    fn regex(&mut self) {
        let len = self.bytes.len();
        let mut i = self.at + 1;
        let mut class = false;
        while i < len {
            if self.page_line_ends(i) {
                break;
            }
            match self.bytes[i] {
                // A backslash takes the character after it, but for a line terminator, which no expression holds.
                b'\\' if !self.page_line_ends(i + 1) => i += 1,
                b'[' => class = true,
                b']' => class = false,
                b'/' if !class => {
                    self.at = self.word_end(i + 1);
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

/// The words the page's interface sends: each variant of an enum of the web crate that serde writes by its variant's
/// name, tagged by `kind` or written as the name alone, as its `rename_all` names it. Such a word may also be a flow's
/// name, as the side `architect` of a talk is the flow `architect`'s, and is then the interface's, not the flow's.
fn interface_kinds() -> BTreeSet<String> {
    let mut kinds = BTreeSet::new();
    for path in entries(&root().join("crates/web/src")) {
        if path.is_dir() {
            continue;
        }
        let text = text_of(&path);
        let mut lines = text.lines().peekable();
        while let Some(line) = lines.next() {
            if !(line.starts_with("#[serde(") && (line.contains("tag = \"kind\"") || line.contains("rename_all"))) {
                continue;
            }
            let snake = line.contains("rename_all = \"snake_case\"");
            // Only an enum's variants are words the interface sends: the item the attribute stands on, past its other
            // attributes and its comment, is an enum, or it is passed over.
            while lines.next_if(|l| l.starts_with("#[") || l.starts_with("///")).is_some() {}
            if !lines.next().is_some_and(|l| l.starts_with("pub enum ")) {
                continue;
            }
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
        // default: a name with no first letter has the empty text for its lowered first letter.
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
/// repository defines, without what the engine declares, which `has` gives for the directory of each flow.
fn flow_names(has: &dyn Fn(&Path, &flow::Source) -> Has) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut engines = places();
    engines.extend(interface_kinds());
    let format = [CELLS_DIR, LINES_DIR, BLOCKS_DIR, TESTS_DIR, DATA_DIR, OF_A_CELL];
    let dirs = format.iter().filter_map(|d| Path::new(d).file_name());
    engines.extend(dirs.map(|d| d.to_string_lossy().into_owned()));
    for dir in flows() {
        let source = flow::read(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        let has = has(&dir, &source);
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

/// A source and what the guard reads of it: its text, read from its file once, and its `Scanned`.
pub(crate) struct Source {
    text: String,
    scanned: Scanned,
}

impl Source {
    fn read(text: String, rust: bool) -> Source {
        let scanned = Scanner::scan(&text, rust);
        Source { text, scanned }
    }
}

/// The Rust files of the crates that are no tests, each read: each file under a crate's `src` that the guard of
/// defaults reads, which are the tracked sources of the crates less the files the project's declaration names as
/// tests, a test module's file being one of them. The check of test modules holds that each file a `#[cfg(test)] mod`
/// names is such a test, so this guard takes no module declaration from the sources itself.
pub(crate) fn rust_sources() -> Vec<(PathBuf, Source)> {
    rust_sources_of(&root())
}

/// `rust_sources` for the repository at `root`.
fn rust_sources_of(root: &Path) -> Vec<(PathBuf, Source)> {
    let crates = root.join("crates");
    (silent::sources(root).into_iter())
        .filter(|path| {
            // A file is under a crate's `src` when its path from `crates/` is `<crate>/src/..`; the sources are Rust
            // files, so the second part is a directory.
            path.strip_prefix(&crates)
                .is_ok_and(|rest| rest.components().nth(1).is_some_and(|c| c.as_os_str() == "src"))
        })
        .map(|path| {
            let source = Source::read(text_of(&path), true);
            (path, source)
        })
        .collect()
}

/// The page's code that is no test, each read: each TypeScript file under `client/src` whose name says no test,
/// fixture, mock or made-up data, and each such file but a test that one of them imports, as the page then runs it.
fn page_sources() -> Vec<(PathBuf, Source)> {
    let mut all = Vec::new();
    files(&root().join("client").join("src"), &["ts", "tsx"], &mut all);
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            // default: a path with no last part has no name, and the empty name is no name of a file.
            .unwrap_or_default()
    };
    let test = |p: &Path| name(p).contains("test");
    let made_up = |p: &Path| ["fixture", "mock", "fake"].iter().any(|w| name(p).contains(w));
    let mut sources: Vec<PathBuf> = all.iter().filter(|p| !test(p) && !made_up(p)).cloned().collect();
    let mut texts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < sources.len() {
        texts.push(text_of(&sources[i]));
        // default: a source with no parent directory is read as from the empty path, the directory of nothing.
        let dir = sources[i].parent().map(Path::to_path_buf).unwrap_or_default();
        for imported in imports(&texts[i]) {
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
    (sources.into_iter().zip(texts))
        .map(|(path, text)| (path, Source::read(text, false)))
        .collect()
}

/// The modules a file of the page's code imports by a path of its own (`from './mock'`), each as written; what it
/// imports from a package, or only when asked (`import('./fixtures')`), is no part of it as it runs.
fn imports(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.split(white_space::ecmascript_line_terminator) {
        let line = line.trim_start_matches(white_space::separates_tokens_in_ecmascript);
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
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(c) = text[i..].chars().next() {
        if !(ident(c) || c == '.') {
            i += c.len_utf8();
            continue;
        }
        let begins = i;
        while let Some(c) = text[i..].chars().next()
            && (ident(c) || c == '.')
        {
            i += c.len_utf8();
        }
        let token = text[begins..i].trim_end_matches('.');
        let quoted = text[..begins].ends_with('`') && text[begins + token.len()..].starts_with('`');
        // The flows' names are looked up only for a token that can be reported: one between backticks, or no word.
        if (quoted || no_word(token))
            && let Some(name) = names.get(token)
        {
            out.push(name.as_str());
        }
    }
    out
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
    // The letters are looked for before each brace, so that the check holds no text of the kind it finds.
    text.match_indices('{').any(|(at, _)| {
        let before = &text[..at];
        before.ends_with('#') || before.strip_suffix('W').is_some_and(|rest| !rest.ends_with(ident))
    })
}

/// The file of the one writer of a work's number and of an item's, which is the one place that writes their letters.
const WRITER: &str = "crates/store/src/items.rs";

/// What the guard finds in the sources of the repository: each place a source that is no test names a cell, a line, a
/// group or a block of a flow, or marks a word of an external format that it does not need, as `<path>:<line>: <what>`.
/// `has` gives, for the directory of each flow and the source read from it, what the engine itself declares, which the
/// names do not count. It stops (panics) where a directory or a file cannot be read.
pub fn findings(has: &dyn Fn(&Path, &flow::Source) -> Has) -> Vec<String> {
    let names = flow_names(has);
    assert!(names.len() > 20, "the flows' names are collected: {names:?}");
    let root = root();
    let mut found = Vec::new();
    for (path, source) in rust_sources().into_iter().chain(page_sources()) {
        // default: a path outside the root is shown whole.
        let at = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
        found.extend(faults(&at, &source.text, &source.scanned, &names));
    }
    found
}

/// Each literal of a source of the crates that writes the number of a work or of an item into a sentence by a place
/// that names nothing, or writes its letter by hand where it is not the one writer's file, as
/// `<path>:<line>: "<text>"`. It stops (panics) where too few literals are read for the sources to have been read.
pub fn numbers() -> Vec<String> {
    let root = root();
    let mut found = Vec::new();
    let mut read = 0;
    for (path, source) in rust_sources() {
        // default: a path outside the root is shown whole.
        let at = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
        let literals = &source.scanned.literals;
        read += literals.len();
        let by_hand = at != WRITER;
        let bad = |text: &str| written_bare(text) || (by_hand && written_by_hand(text));
        for literal in literals.iter().filter(|l| bad(&l.text)) {
            found.push(format!("{at}:{}: \"{}\"", literal.line, literal.text));
        }
    }
    assert!(read > 1000, "the sources are read: {read} literals");
    found
}

#[cfg(test)]
mod tests;
