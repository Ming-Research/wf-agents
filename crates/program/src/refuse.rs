//! What the hook before a use of a tool refuses, and what it says as it does: the same for every agents' program that
//! runs the hook. The hook is a command of the engine's own program ([`command`]), which reads what the program says of
//! the use on its standard input and judges it here ([`judge`]).
//!
//! A command of a command line is refused where it begins with a refused command's words, past what may come before it:
//! a word of the shell that begins a control-flow body or a condition, assignments of variables, and wrappers that run
//! their argument as the command, as Claude Code matches a rule that refuses. A command begins at the start of the
//! line, after a separator, at what opens a subshell, a substitution or a group, and after the `)` of a `case` pattern.
//! Text in quotes begins no command, though a substitution within double quotes does. The body of a heredoc is data:
//! only a substitution in it begins a command, and only where its delimiter is not quoted. Where the line cannot be read
//! for certain (a quote, a substitution or a heredoc left open, a heredoc in a command that names a shell outside the
//! bodies or runs `.`, which may run what it is given), every separator counts wherever it stands, so that nothing is let through
//! that might have been hidden.
//! Only the shell's tool is given a command line.
//!
//! As Claude Code's rules do, it matches a command as it is written, not one run by a path, by `sh -c` or by a script.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Commands, or tools, refused for one reason.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kind {
    /// Why they are refused: `{why}` of [`Rules::said`].
    pub why: String,
    /// Each a command with the start of its arguments, or a tool's name.
    pub refused: Vec<String>,
}

/// What a hook refuses, as the hook's command carries it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// What a refusal says, `{command}` what was refused and `{why}` its reason.
    pub said: String,
    pub commands: Vec<Kind>,
    /// The tools refused whole, by the names the program gives the hook; empty where none is.
    pub tools: Kind,
}

/// What the hook of a round is made of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Guard {
    /// The engine's own program, which the hook runs.
    pub program: String,
    /// What it refuses, without the tools: each agents' program names its own ([`Guard::rules`]).
    pub rules: Rules,
    /// Why the tools that edit files are refused to a line that only reads.
    pub edits: String,
    /// What is said where the hook's program fails, so that nothing it could not check runs.
    pub unchecked: String,
}

impl Guard {
    /// What the hook refuses where the tools of these names are refused besides.
    pub fn rules(&self, tools: &[&str]) -> Rules {
        Rules {
            tools: Kind {
                why: self.edits.clone(),
                refused: tools.iter().map(|tool| tool.to_string()).collect(),
            },
            ..self.rules.clone()
        }
    }
}

/// What a hook before a use of a tool prints to refuse it, saying why.
pub fn denial(why: &str) -> String {
    json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny",
        "permissionDecisionReason": why } })
    .to_string()
}

/// A text as a shell's single quotes hold it.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The hook's shell command: the engine's program given these rules, on what the program says of the use. It reads its
/// whole input before the program judges it, so that the writing of it is never cut short, and denies where the program
/// cannot be run or fails.
pub fn command(guard: &Guard, rules: &Rules) -> String {
    // default: rules of texts and lists of texts serialize, so the empty text is never used; were it, the program would
    // fail on it and the hook deny.
    let rules = serde_json::to_string(rules).unwrap_or_default();
    format!(
        "input=$(cat); printf '%s' \"$input\" | {} hook refuse {} || printf '%s\\n' {}",
        quoted(&Path::new(&guard.program).display().to_string()),
        quoted(&rules),
        quoted(&denial(&guard.unchecked)),
    )
}

/// The name both agents' programs give the hook for the tool that runs a command line.
const SHELL: &str = "Bash";

/// The shells and the shell's words that run what they are given, a heredoc's body too.
const SHELLS: [&str; 7] = ["sh", "bash", "zsh", "dash", "ksh", "eval", "source"];

/// Why the use of a tool that `input` tells of is refused; none where it is not.
pub fn judge(rules: &Rules, input: &Value) -> Option<String> {
    let said = |command: &str, why: &str| rules.said.replace("{command}", command).replace("{why}", why);
    if let Some(tool) = input["tool_name"].as_str()
        && rules.tools.refused.iter().any(|refused| refused == tool)
    {
        return Some(said(tool, &rules.tools.why));
    }
    // What another tool is given in the same place, as an edit's patch is, is no command line.
    if input["tool_name"].as_str() != Some(SHELL) {
        return None;
    }
    let line = input["tool_input"]["command"].as_str()?;
    // default: a line whose quoting cannot be read is judged on every separator, as the module's doc says.
    let starts = quoted_starts(line).unwrap_or_else(|| plain_starts(line));
    for start in starts {
        if let Some((command, why)) = refused_at(rules, line, start) {
            return Some(said(command, why));
        }
    }
    None
}

/// The refused command, and why, that the command beginning at `at` is.
fn refused_at<'a>(rules: &'a Rules, line: &str, mut at: usize) -> Option<(&'a str, &'a str)> {
    let bytes = line.as_bytes();
    loop {
        at = past_blanks(bytes, at);
        let rest = line.get(at..)?;
        let found = rules.commands.iter().find_map(|kind| {
            let command = kind.refused.iter().find(|command| {
                rest.strip_prefix(command.as_str())
                    .is_some_and(|after| after.bytes().next().is_none_or(ends_a_command))
            })?;
            Some((command.as_str(), kind.why.as_str()))
        });
        if found.is_some() {
            return found;
        }
        at = past_lead(bytes, at)?;
    }
}

fn ends_a_command(byte: u8) -> bool {
    byte.is_ascii_whitespace() || b";&|)`".contains(&byte)
}

/// Past spaces, tabs and continued lines.
fn past_blanks(bytes: &[u8], mut at: usize) -> usize {
    loop {
        match bytes.get(at..) {
            Some([b' ' | b'\t', ..]) => at += 1,
            Some([b'\\', b'\n', ..]) => at += 2,
            _ => return at,
        }
    }
}

/// Past one thing that may come before a command; none where none stands at `at`.
fn past_lead(bytes: &[u8], at: usize) -> Option<usize> {
    const KEYWORDS: [&[u8]; 7] = [b"do", b"then", b"else", b"elif", b"if", b"while", b"until"];
    const WRAPPERS: [&[u8]; 9] = [
        b"timeout", b"time", b"nice", b"nohup", b"stdbuf", b"command", b"builtin", b"noglob", b"xargs",
    ];
    let end = past_word(bytes, at);
    let word = bytes.get(at..end)?;
    let blank_follows = past_blanks(bytes, end) > end;
    if word.is_empty() || !blank_follows {
        return None;
    }
    let assigns = word.iter().position(|b| *b == b'=').is_some_and(|equals| {
        // default: `equals` is a place within the word, so the name before it is always there.
        let name = word.get(..equals).unwrap_or_default();
        name.first().is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
            && name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
    });
    if assigns || word == b"!" || KEYWORDS.contains(&word) {
        return Some(end);
    }
    if !WRAPPERS.contains(&word) {
        return None;
    }
    // A wrapper's options and their arguments: a number, a duration or a signal's name.
    let mut end = end;
    loop {
        let next = past_blanks(bytes, end);
        let after = past_word(bytes, next);
        // default: both ends are places within the line, the one not past the other, so the text is always there.
        let argument = bytes.get(next..after).unwrap_or_default();
        let number = argument.first().is_some_and(u8::is_ascii_digit)
            && (argument.iter().enumerate())
                .all(|(i, b)| b.is_ascii_digit() || *b == b'.' || (i + 1 == argument.len() && b"smhd".contains(b)));
        let signal = argument.first().is_some_and(u8::is_ascii_uppercase)
            && argument.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        if next > end && (argument.first() == Some(&b'-') || number || signal) {
            end = after;
        } else {
            return Some(end);
        }
    }
}

/// Past the shell's word at `at`, its quotes and substitutions held whole.
fn past_word(bytes: &[u8], mut at: usize) -> usize {
    let mut open: Vec<u8> = Vec::new();
    while let Some(&byte) = bytes.get(at) {
        let inside = open.last().copied();
        match (inside, byte) {
            (Some(b'\''), b'\'') | (Some(b'"'), b'"') | (Some(b'`'), b'`') | (Some(b')'), b')') => {
                open.pop();
            }
            (Some(b'\''), _) => {}
            (_, b'\\') => at += 1,
            (_, b'$') if bytes.get(at + 1) == Some(&b'(') => {
                open.push(b')');
                at += 1;
            }
            (_, b'`') => open.push(b'`'),
            (Some(b'"'), _) => {}
            (_, b'\'' | b'"') => open.push(byte),
            (Some(b')'), b'(') => open.push(b')'),
            (None, _) if byte.is_ascii_whitespace() || b";&|()".contains(&byte) => return at,
            _ => {}
        }
        at += 1;
    }
    at.min(bytes.len())
}

/// Where the commands of the line begin, every separator counted wherever it stands.
fn plain_starts(line: &str) -> Vec<usize> {
    let after = (line.bytes().enumerate())
        .filter(|(_, b)| b"&|;\n()`{".contains(b))
        .map(|(i, _)| i + 1);
    std::iter::once(0).chain(after).collect()
}

/// What a place in a command line is inside of.
enum Inside {
    /// Commands: of the line, or of a substitution that `closes` ends, with the parentheses open within it.
    Code {
        closes: Option<u8>,
        depth: u32,
    },
    Single {
        /// `$'…'`, in which a backslash escapes.
        escapes: bool,
    },
    Double,
    /// The body of a heredoc, from the line after the one that opens it to the line that is its delimiter.
    Body {
        delimiter: Vec<u8>,
        /// `<<-`, which takes the tabs off the start of each line.
        strips_tabs: bool,
        /// Whether substitutions in the body run: its delimiter is not quoted.
        expands: bool,
    },
}

/// The body of the heredoc whose `<<` ends before `at`, and where its delimiter's word ends; none where it names none.
fn heredoc(bytes: &[u8], mut at: usize) -> Option<(Inside, usize)> {
    let strips_tabs = bytes.get(at) == Some(&b'-');
    at = past_blanks(bytes, at + usize::from(strips_tabs));
    let mut delimiter = Vec::new();
    let mut expands = true;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\'' | b'"' => {
                expands = false;
                let length = bytes.get(at + 1..)?.iter().position(|b| *b == byte)?;
                delimiter.extend_from_slice(bytes.get(at + 1..at + 1 + length)?);
                at += length + 1;
            }
            b'\\' => {
                expands = false;
                at += 1;
                delimiter.push(*bytes.get(at)?);
            }
            _ if byte.is_ascii_whitespace() || b";&|<>()".contains(&byte) => break,
            _ => delimiter.push(byte),
        }
        at += 1;
    }
    let body = Inside::Body {
        delimiter,
        strips_tabs,
        expands,
    };
    let named = matches!(&body, Inside::Body { delimiter, .. } if !delimiter.is_empty());
    named.then_some((body, at))
}

/// Whether the text outside these ranges of it, the bodies of its heredocs, names a shell. It is looked for in the
/// whole command, since the one that is given a heredoc may be named on another line than the `<<`.
fn names_a_shell(line: &str, bodies: &[(usize, usize)]) -> bool {
    let outside: Vec<u8> = (line.bytes().enumerate())
        .filter(|(i, _)| !bodies.iter().any(|(from, to)| (*from..*to).contains(i)))
        .map(|(_, b)| b)
        .collect();
    let outside = String::from_utf8_lossy(&outside);
    (outside.split(|c: char| c.is_whitespace() || ";&|()<>\"'`\\".contains(c)))
        // default: a split always gives a last part, the word itself where it holds no `/`.
        .any(|word| SHELLS.contains(&word.rsplit('/').next().unwrap_or_default()))
}

/// Whether a command that begins at one of these places is `.`, which runs what it is given as `source` does. As a
/// word anywhere else `.` is the current directory.
fn runs_by_a_dot(line: &str, starts: &[usize]) -> bool {
    let bytes = line.as_bytes();
    starts.iter().any(|&(mut at)| {
        loop {
            at = past_blanks(bytes, at);
            if bytes.get(at..past_word(bytes, at)) == Some(b".") {
                return true;
            }
            match past_lead(bytes, at) {
                Some(next) => at = next,
                None => return false,
            }
        }
    })
}

/// Where the commands of the line begin, its quoting read; none where it cannot be read for certain.
fn quoted_starts(line: &str) -> Option<Vec<usize>> {
    let bytes = line.as_bytes();
    let code = |closes| Inside::Code { closes, depth: 0 };
    let mut inside = vec![code(None)];
    let mut starts = vec![0];
    // The heredocs opened on the line being read, whose bodies begin after it.
    let mut opened: Vec<Inside> = Vec::new();
    // Where the bodies of heredocs are: from and to.
    let mut bodies: Vec<(usize, usize)> = Vec::new();
    // Which of them have not ended yet, the innermost last.
    let mut unended = Vec::new();
    // Where the last character a backslash escaped stands.
    let mut escaped = None;
    // The newline of the last continued line, and whether a word begins where its backslash stands: the shell takes
    // both out before it reads words. A backslash that ends a comment continues nothing, and is not kept here.
    let mut continued: Option<(usize, bool)> = None;
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let next = bytes.get(at + 1).copied();
        let nested = inside.len() > 1;
        match inside.last_mut()? {
            Inside::Single { escapes } => match byte {
                b'\\' if *escapes => at += 1,
                b'\'' => {
                    inside.pop();
                }
                _ => {}
            },
            Inside::Double => match byte {
                b'\\' => at += 1,
                b'"' => {
                    inside.pop();
                }
                b'`' => {
                    inside.push(code(Some(b'`')));
                    starts.push(at + 1);
                }
                b'$' if next == Some(b'(') => {
                    inside.push(code(Some(b')')));
                    starts.push(at + 2);
                    at += 1;
                }
                _ => {}
            },
            Inside::Body {
                delimiter,
                strips_tabs,
                expands,
            } => {
                if at == 0 || bytes.get(at - 1) == Some(&b'\n') {
                    // default: the last line of the text has no newline, and ends where the text does.
                    let end = (bytes.get(at..)?.iter().position(|b| *b == b'\n')).map_or(bytes.len(), |n| at + n);
                    let mut text = bytes.get(at..end)?;
                    while *strips_tabs && text.first() == Some(&b'\t') {
                        text = text.get(1..)?;
                    }
                    if text == delimiter.as_slice() {
                        inside.pop();
                        if !matches!(inside.last(), Some(Inside::Body { .. })) {
                            if let Some(body) = unended.pop().and_then(|body: usize| bodies.get_mut(body)) {
                                body.1 = end;
                            }
                            starts.push((end + 1).min(bytes.len()));
                        }
                        at = end + 1;
                        continue;
                    }
                    if !*expands {
                        at = end + 1;
                        continue;
                    }
                }
                if *expands {
                    match byte {
                        b'\\' => at += 1,
                        b'`' => {
                            inside.push(code(Some(b'`')));
                            starts.push(at + 1);
                        }
                        b'$' if next == Some(b'(') => {
                            inside.push(code(Some(b')')));
                            starts.push(at + 2);
                            at += 1;
                        }
                        _ => {}
                    }
                }
            }
            Inside::Code { closes, depth } => {
                // A blank or a separator a backslash escapes is part of the word, and begins none after it.
                let begins_a_word = match continued {
                    Some((newline, begins)) if newline + 1 == at => begins,
                    _ => {
                        at == 0
                            || (escaped != Some(at - 1) && bytes.get(at - 1).is_some_and(|b| b" \t\n;&|(".contains(b)))
                    }
                };
                // Within a substitution a `)` of a `case` pattern cannot be told from the one that ends it.
                if nested && begins_a_word && bytes.get(at..).is_some_and(|rest| rest.starts_with(b"case ")) {
                    return None;
                }
                match byte {
                    b'\\' => {
                        at += 1;
                        escaped = Some(at);
                        if next == Some(b'\n') {
                            continued = Some((at, begins_a_word));
                        }
                    }
                    b'\'' => {
                        let escapes = at > 0 && bytes.get(at - 1) == Some(&b'$');
                        inside.push(Inside::Single { escapes });
                    }
                    b'"' => inside.push(Inside::Double),
                    b'#' if begins_a_word => {
                        while bytes.get(at + 1).is_some_and(|b| *b != b'\n') {
                            at += 1;
                        }
                    }
                    b'<' if next == Some(b'<') => match bytes.get(at + 2) {
                        Some(b'<') => at += 2,
                        _ => {
                            let (body, end) = heredoc(bytes, at + 2)?;
                            opened.push(body);
                            at = end;
                            continue;
                        }
                    },
                    b'`' if *closes == Some(b'`') => {
                        inside.pop();
                    }
                    b'`' => {
                        inside.push(code(Some(b'`')));
                        starts.push(at + 1);
                    }
                    b'(' => {
                        *depth += 1;
                        starts.push(at + 1);
                    }
                    b')' if *depth > 0 => {
                        *depth -= 1;
                        starts.push(at + 1);
                    }
                    b')' if *closes == Some(b')') => {
                        inside.pop();
                    }
                    // The bodies of the heredocs the line opened begin here, the first opened read first.
                    b'\n' if !opened.is_empty() => {
                        // The bodies end where the last of them does.
                        unended.push(bodies.len());
                        bodies.push((at + 1, bytes.len()));
                        inside.extend(opened.drain(..).rev());
                    }
                    b')' | b'{' | b';' | b'&' | b'|' | b'\n' => starts.push(at + 1),
                    _ => {}
                }
            }
        }
        at += 1;
    }
    let runs_bodies = !bodies.is_empty() && (names_a_shell(line, &bodies) || runs_by_a_dot(line, &starts));
    (inside.len() == 1 && !runs_bodies).then_some(starts)
}
