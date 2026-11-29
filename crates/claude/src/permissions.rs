//! What the agents of a line may do and run, as `claude` is given it each round: the adapter that turns each word of
//! `agents/allowed.toml` beside the flows (shell commands, files in the worktree, files in the temporary directory, the
//! web, subagents), which name no program, into the tools, the allow rules and the directories the program's own flags
//! take (`--tools`, `--allowedTools`, `--add-dir`), so that what an agent may use is the flow's, and the installation
//! gives no argument. The files of the worktree and of the temporary directory are written the same way, as an absolute
//! rule and a directory: a rule relative to the current directory would follow the agent's `cd` and refuse a write
//! outside the directory it moved to, which in a print-mode run no one can allow.
//!
//! Each command a round is refused is refused whole (`--disallowedTools`), and a line that only reads is refused the
//! tools that edit files and the git commands that change the repository. The command line refuses what any rule
//! refuses even where another allows it, so a refused command stays refused though `shell` lets the agents run shell
//! commands.

use std::path::Path;

use flow::agents::Ability;

pub use program::GIT_CHANGES;

/// The tools that edit files, which a line that only reads is refused.
pub const EDIT_TOOLS: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

/// What the agents of a line may do and run, as the command line's flags name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permissions {
    /// The line's agents only read.
    pub reads_only: bool,
    /// The tools the round is given, as `--tools` names them: those its words let it use.
    pub tools: Vec<String>,
    /// What a round may use without being asked, as the command line's tool rules name it.
    pub allowed: Vec<String>,
    /// The directories beyond the worktree the round may reach, as `--add-dir` names them.
    pub directories: Vec<String>,
    /// What a round may not use, as the command line's tool rules name it.
    pub refused: Vec<String>,
}

impl Permissions {
    /// The permissions of a line, made from the words as [`program::Permissions::of`] takes them.
    pub fn of(reads_only: bool, may: &[Ability], worktree: &Path, temp_dir: &Path, commands: &[String]) -> Permissions {
        Permissions::from(&program::Permissions::of(reads_only, may, worktree, temp_dir, commands))
    }

    /// The permissions the words give: each word its tools, rules and directories, each refused command a rule that
    /// refuses it whole, and, of a line that only reads, the tools that edit files and the commands that change the
    /// repository.
    pub fn from(words: &program::Permissions) -> Permissions {
        let (mut tools, mut allowed, mut directories) = (Vec::new(), Vec::new(), Vec::new());
        let add = |list: &mut Vec<String>, items: &[&str]| {
            for item in items {
                if !list.iter().any(|have| have == item) {
                    list.push(item.to_string());
                }
            }
        };
        // A directory as the rule and the flag write it: `Edit(//var/T/**)` is the absolute path `/var/T`.
        let (worktree, temp) = (words.worktree.as_str(), words.temp_dir.as_str());
        let worktree_rule = format!("Edit(/{worktree}/**)");
        let temp_rule = format!("Edit(/{temp}/**)");
        for ability in &words.may {
            match ability {
                Ability::Shell => {
                    add(&mut tools, &["Bash"]);
                    add(&mut allowed, &["Bash"]);
                }
                Ability::Files => {
                    add(&mut tools, &["Read", "Grep", "Glob", "Edit", "Write"]);
                    add(&mut allowed, &["Grep", "Glob", worktree_rule.as_str()]);
                    add(&mut directories, &[worktree]);
                }
                Ability::TempFiles => {
                    add(&mut tools, &["Read", "Edit", "Write"]);
                    add(&mut allowed, &[temp_rule.as_str()]);
                    add(&mut directories, &[temp]);
                }
                Ability::Web => {
                    add(&mut tools, &["WebSearch", "WebFetch"]);
                    add(&mut allowed, &["WebSearch", "WebFetch"]);
                }
                Ability::Subagents => add(&mut tools, &["Agent"]),
            }
        }
        let refusing = |c: &String| format!("Bash({c} *)");
        let mut refused: Vec<String> = words.commands.iter().map(refusing).collect();
        if words.reads_only {
            refused.extend(EDIT_TOOLS.iter().map(|t| t.to_string()));
            refused.extend(words.changes.iter().map(refusing));
        }
        Permissions {
            reads_only: words.reads_only,
            tools,
            allowed,
            directories,
            refused,
        }
    }

    /// The arguments that give a round these permissions.
    pub fn arguments(&self) -> Vec<String> {
        let mut out = vec!["--tools".to_string(), self.tools.join(",")];
        if !self.allowed.is_empty() {
            out.push("--allowedTools".to_string());
            out.extend(self.allowed.iter().cloned());
        }
        for directory in &self.directories {
            out.extend(["--add-dir".to_string(), directory.clone()]);
        }
        if !self.refused.is_empty() {
            out.push("--disallowedTools".to_string());
            out.extend(self.refused.iter().cloned());
        }
        out
    }
}

#[cfg(test)]
mod tests;
