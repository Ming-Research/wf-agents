//! What the agents of a line may do and run, in the words beside the flows, and what the agent is told in its system
//! prompt that no rule says by itself.
//!
//! What agents may do is said in the words of `agents/allowed.toml` beside the flows (shell commands, files in the
//! worktree, files in the temporary directory, the web, subagents), which name no program; the agents' program turns
//! them into its own arguments ([`program::Program::round`]), so that what an agent may use is the flow's, and the
//! installation gives no argument.
//!
//! On every line two kinds of command are refused: what every agent is refused whatever its project, pushing and the
//! agents' own programs the installation names (`agents/refused.toml` beside the flows), and the heavy commands of the
//! project's declaration (`[heavy]`), its compiling, type checking, building, test suites and benchmarks. The project's
//! tests are had through the tool `run_tests`, and only the engine pushes; run by an agent, they would fight the owner
//! for the processor, and push what no check passed; and the program run by an agent would spend where nothing counts
//! it. A line that only reads, as its line in the flow says, is refused the tools that edit files and the git commands
//! that change the repository; those that only read, such as `show`, `diff` and `log`, it may run. A line that changes
//! only the project's tests is refused nothing more than any line that writes, the look at its run's change as each
//! round ends holding it to them (`tests_only`); it is told the paths of the tests.
//!
//! The rule that refuses pushing matches how a command starts, so `git -C <path> push`, an environment prefix, a shell
//! or a script are not matched by it; what stops them is the variable the same file gives every start of the agents'
//! program, which has git refuse every transport (`start::environment`, decision
//! agents-cannot-push-however-it-is-written).
//! The hook before a use of a tool says which command is refused and why ([`program::refuse`]), from the words of the
//! same file.

use flow::agents::{Agents, Declaration, PROGRAM_SLOT, Protected, YourLine, fill};
use program::GIT_CHANGES;
use program::refuse::{Guard, Kind, Rules};

/// The commands a round of the project whose declaration this is is refused, each a command with the start of its
/// arguments: what every agent is refused whatever its project, an entry that holds the slot that stands for the
/// agents' programs refused once for each command the installation names of them, `programs`, in the place of the slot;
/// then the project's heavy commands.
pub fn refused_commands(beside: &Agents, declaration: &Declaration, programs: &[String]) -> Vec<String> {
    (beside.refused.commands.iter())
        .flat_map(|command| match command.contains(PROGRAM_SLOT) {
            true => (programs.iter())
                .map(|program| command.replace(PROGRAM_SLOT, program))
                .collect(),
            false => vec![command.clone()],
        })
        .chain(declaration.heavy.commands.iter().cloned())
        .collect()
}

/// What the hook before a use of a tool refuses a round of the project, and says: the commands of
/// [`refused_commands`], and, of a line that only reads, those that change the repository, each with why it is refused.
/// The hook runs `engine`, the engine's own program.
pub fn guard(beside: &Agents, declaration: &Declaration, programs: &[String], reads_only: bool, engine: &str) -> Guard {
    let words = &beside.refused.hook;
    let (of_programs, listed): (Vec<&String>, Vec<&String>) =
        (beside.refused.commands.iter()).partition(|command| command.contains(PROGRAM_SLOT));
    let of_programs = (of_programs.iter())
        .flat_map(|command| programs.iter().map(|program| command.replace(PROGRAM_SLOT, program)))
        .collect();
    let mut commands = vec![
        kind(&words.push, listed.into_iter().cloned().collect()),
        kind(&words.program, of_programs),
        kind(&words.heavy, declaration.heavy.commands.clone()),
    ];
    if reads_only {
        let (refs, changes): (Vec<&str>, Vec<&str>) =
            (GIT_CHANGES.iter()).partition(|change| ["branch", "tag"].contains(*change));
        let git = |changes: Vec<&str>| changes.iter().map(|change| format!("git {change}")).collect();
        commands.push(kind(&words.changes, git(changes)));
        commands.push(kind(&words.refs, git(refs)));
    }
    Guard {
        program: engine.to_string(),
        rules: Rules {
            said: words.refused.clone(),
            commands,
            tools: Kind::default(),
        },
        edits: words.edits.clone(),
        unchecked: words.unchecked.clone(),
    }
}

fn kind(why: &str, refused: Vec<String>) -> Kind {
    Kind {
        why: why.to_string(),
        refused,
    }
}

/// What is wrong with what every agent is refused whatever its project, said with where it is written: an entry that
/// names nothing, or holds a `*` or a parenthesis; and the command of each program the installation names,
/// `programs`, by the program's name, which is refused as an entry is, and so must be written as one. It is the same
/// for every project.
pub fn faults(beside: &Agents, programs: &[(String, String)]) -> Vec<String> {
    let mut faults = shape(&refused_at(beside), &beside.refused.commands);
    for (name, command) in programs {
        if command.trim().is_empty() {
            faults.push(format!(
                "agents.programs.{name}.command: names the command that starts the program"
            ));
        }
        if command.contains(['(', ')', '*']) {
            faults.push(format!(
                "agents.programs.{name}.command: {command:?} holds a `*` or a parenthesis"
            ));
        }
    }
    faults
}

/// Where what every agent is refused is written.
fn refused_at(beside: &Agents) -> String {
    beside.source(&format!("{}/{}", flow::agents::AGENTS_DIR, flow::agents::REFUSED_FILE))
}

/// What is wrong with a project's heavy commands, `[heavy]` of its declaration, each said with where it is written: a
/// command that names nothing, or holds a `*` or a parenthesis.
pub fn heavy_faults(declaration: &Declaration) -> Vec<String> {
    let at = format!("{} [heavy]", flow::agents::DECLARATION);
    shape(&at, &declaration.heavy.commands)
}

/// What is wrong with the shape of these commands, written at `at`: one that names nothing, and one that holds a `*` or
/// a parenthesis, which would stand for any text or end the rule it is written into.
fn shape(at: &str, commands: &[String]) -> Vec<String> {
    let mut faults = Vec::new();
    if commands.iter().any(|c| c.trim().is_empty()) {
        faults.push(format!("{at}: each entry names a command"));
    }
    if let Some(c) = commands.iter().find(|c| c.contains(['(', ')', '*'])) {
        faults.push(format!("{at}: {c:?} holds a `*` or a parenthesis"));
    }
    faults
}

pub use program::Permissions;

/// What the agent is told of its permissions in its system prompt, which no rule says by itself.
pub trait Told {
    /// What the agent is told of the current directory and of what its line may do there, in one line of the system
    /// prompt, in the words beside the flows (`agents/your_line.toml`): first what the directory is, the worktree of
    /// the work's own branch, or, of a line that `follows_main`, main's latest commit on no branch; then that it changes
    /// no file there, or that it commits there and, of a line that changes only the project's tests, the paths of
    /// those, `tests`; and the paths the project protects, to a line that only reads as well, which judges a change of
    /// them, but not to one that follows main, which judges none, and to one that commits, what the project has a work
    /// say of a change there; and, to one that commits, the paths of the project's expected values, `expected`.
    fn told(
        &self,
        words: &YourLine,
        follows_main: bool,
        protected: &Protected,
        tests: Option<&[String]>,
        expected: &[String],
    ) -> String;
}

impl Told for Permissions {
    fn told(
        &self,
        words: &YourLine,
        follows_main: bool,
        protected: &Protected,
        tests: Option<&[String]>,
        expected: &[String],
    ) -> String {
        let paths = &protected.paths;
        let mut out = match follows_main {
            true => words.follows_main.clone(),
            false => words.branch.clone(),
        };
        if self.reads_only {
            out.push_str(&words.reads_only);
            if !paths.is_empty() && !follows_main {
                out.push_str(&words.protected_read.replace("{paths}", &listed(paths, &words.and)));
            }
            return out;
        }
        out.push_str(&words.writes);
        if let Some(tests) = tests {
            out.push_str(&words.tests_only.replace("{paths}", &listed(tests, &words.or)));
        }
        if !expected.is_empty() {
            out.push_str(&words.expected.replace("{paths}", &listed(expected, &words.and)));
        }
        if !paths.is_empty() {
            out.push_str(&words.protected.replace("{paths}", &listed(paths, &words.and)));
        }
        for path in paths {
            if let Some(say) = protected.say.get(path) {
                let path = format!("`{path}`");
                out.push_str(&fill(&words.say, &[("path", &path), ("say", say.trim())]));
            }
        }
        out
    }
}

/// The names, each between backticks, joined by commas, and the last by `last`.
fn listed(names: &[String], last: &str) -> String {
    let named: Vec<String> = names.iter().map(|c| format!("`{c}`")).collect();
    match named.split_last() {
        Some((only, [])) => only.clone(),
        Some((only, rest)) => format!("{}{last}{only}", rest.join(", ")),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests;
