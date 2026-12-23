//! The two lines every commit of a work ends with, which name its item and its work, so that a commit leads back to the
//! item that asked for it (`git log --grep='^Item: 36$'`). The agents' commits get them from a hook of the engine's,
//! handed to the git of each round; the engine's own commits and the merge into main get them from the engine's words
//! (`agents/commits.toml`).

use std::path::{Path, PathBuf};

use flow::agents::Commits;
use store::{ItemNumber, WorkNumber};

use crate::settings::Identity;

/// The directory of the data directory that holds the hook.
pub const HOOKS: &str = "hooks";

/// The hook's file name: git runs it as a commit's message is made, `-m` or an editor, `--no-verify` or not.
const HOOK: &str = "prepare-commit-msg";

/// The variable that gives the hook the line that names the item.
const ITEM_LINE: &str = "WF_ITEM_LINE";

/// The variable that gives the hook the line that names the work.
const WORK_LINE: &str = "WF_WORK_LINE";

/// What the hook is: it gives the message the two lines its variables hold, once, in place of any lines of that kind it
/// has already (a commit taken from another work ends with that work's), and nothing where it is given none.
const SCRIPT: &str = "#!/bin/sh\n\
# Written by the engine at its start, for the git of the agents' rounds: it ends each commit message with the\n\
# lines that name its item and its work.\n\
[ -n \"$WF_ITEM_LINE\" ] && [ -n \"$WF_WORK_LINE\" ] || exit 0\n\
# A message that does not end its last line, as a merge's by `-m`, would take the lines into that line's paragraph\n\
# with an older git, so it is ended first, by the shell's own commands, with no program started.\n\
line=; while IFS= read -r line; do :; done < \"$1\"\n\
[ -z \"$line\" ] || echo >> \"$1\"\n\
exec git interpret-trailers --in-place --if-exists replace \\\n\
  --trailer \"$WF_ITEM_LINE\" --trailer \"$WF_WORK_LINE\" \"$1\"\n";

/// The item and the work whose commits these are, by the numbers the two lines name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Whose {
    pub item: ItemNumber,
    pub work: WorkNumber,
}

impl Whose {
    /// The two lines, the item's number written alone, as the host would link a `#`, and the work's as everywhere.
    fn lines(&self, commits: &Commits) -> (String, String) {
        commits.lines(&self.item.0.to_string(), &self.work.to_string())
    }

    /// The message with the two lines at its end.
    pub fn ending(&self, commits: &Commits, message: &str) -> String {
        commits.ending(message, &self.item.0.to_string(), &self.work.to_string())
    }
}

/// Whether the line is the line that names an item or the line that names a work, of any item or any work.
fn is_one_of_the_lines(commits: &Commits, line: &str) -> bool {
    let item = |number: &str| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    commits.is_one_of_the_lines(line, item, |number| WorkNumber::from_written(number).is_some())
}

/// The directory the hook is in, in the data directory.
pub fn directory(data: &Path) -> PathBuf {
    data.join(HOOKS)
}

/// Writes the hook in the data directory, where it is not already as it should be: the engine does it as it starts, and
/// again at the next start, so that a hook of an older engine is replaced.
pub fn install(data: &Path) -> Result<(), String> {
    let dir = directory(data);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(HOOK);
    if std::fs::read_to_string(&file).is_ok_and(|text| text == SCRIPT) && executable(&file) {
        return Ok(());
    }
    // Written beside the file and moved onto it, so that a commit made as the engine starts finds a whole hook.
    let writing = dir.join(format!("{HOOK}.part"));
    std::fs::write(&writing, SCRIPT).map_err(|e| format!("{}: {e}", writing.display()))?;
    make_executable(&writing)?;
    std::fs::rename(&writing, &file).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(unix)]
fn executable(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(file).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(_: &Path) -> bool {
    true
}

#[cfg(unix)]
fn make_executable(file: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(file, mode).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(not(unix))]
fn make_executable(_: &Path) -> Result<(), String> {
    Ok(())
}

/// What a round's command line is given beside the engine's environment, so that the git of its agents runs the hook
/// for this work and commits by the installation's identity: the hook's directory as git's `core.hooksPath`, by git's
/// own variables, which change no configuration of the repository; the two lines; and the identity as the commit's
/// author and committer, by git's variables that stand above every configuration and `-c`
/// (decision every-commit-is-by-the-installations-identity).
pub fn environment(data: &Path, commits: &Commits, identity: &Identity, whose: Whose) -> Vec<(String, String)> {
    let (item, work) = whose.lines(commits);
    let mut environment = vec![
        ("GIT_CONFIG_COUNT".to_string(), "1".to_string()),
        ("GIT_CONFIG_KEY_0".to_string(), "core.hooksPath".to_string()),
        (
            "GIT_CONFIG_VALUE_0".to_string(),
            directory(data).to_string_lossy().into_owned(),
        ),
        (ITEM_LINE.to_string(), item),
        (WORK_LINE.to_string(), work),
    ];
    environment.extend(crate::git::identity_variables(identity));
    environment
}

/// The message of the squash that merges a work: what the work wrote of itself (`about`), with every line left out that
/// names an item or a work, whichever, or that is a co-author's line, so that what the work wrote says neither another
/// item nor another author; then the `Co-authored-by` lines of the work's commits (`messages`), each once, where the host
/// reads them; then the work's own two lines. No commit's own words are in it: the commits of a work say how it was made,
/// scratch, revert and work in progress among it, which the work's merge on main does not. `tidy` is given what the work
/// wrote and each co-author's name, to make them fit to publish.
pub fn squashed(
    commits: &Commits,
    whose: Whose,
    about: &str,
    messages: &[String],
    tidy: &dyn Fn(&str) -> String,
) -> String {
    let (item_line, work_line) = whose.lines(commits);
    let written: Vec<&str> = about
        .lines()
        .map(str::trim_end)
        .filter(|line| !is_one_of_the_lines(commits, line) && co_author(line, tidy).is_none())
        .collect();
    let text = tidy(&written.join("\n"));
    let mut ending: Vec<String> = Vec::new();
    for line in messages.iter().flat_map(|message| message.lines()) {
        if let Some(author) = co_author(line.trim_end(), tidy)
            && !ending.iter().any(|seen| seen.eq_ignore_ascii_case(&author))
        {
            ending.push(author);
        }
    }
    ending.push(item_line);
    ending.push(work_line);
    let ending = ending.join("\n");
    if text.trim().is_empty() {
        ending
    } else {
        format!("{}\n\n{ending}", text.trim())
    }
}

/// The line as the host reads a co-author, `Co-authored-by: Name <email>`, where it is exactly that: the name made fit
/// to publish by `tidy` and the email, which a host reads by its `@`, as it is. A line with anything else after the
/// email, or an email that could name a mention or a reference, is no co-author and is left to be said as any other
/// text of the agents.
fn co_author(line: &str, tidy: &dyn Fn(&str) -> String) -> Option<String> {
    let (key, value) = line.split_once(':')?;
    if !key.trim().eq_ignore_ascii_case("co-authored-by") {
        return None;
    }
    let (name, email) = value.trim().strip_suffix('>')?.split_once('<')?;
    let name = name.trim();
    let address = email
        .split_once('@')
        .is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty() && !domain.contains('@'));
    let plain = !email.contains(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '#'));
    if name.is_empty() || name.contains(['<', '>']) || !address || !plain {
        return None;
    }
    let name = tidy(name);
    // A name cut short by `tidy` has a line of its own after it, which no co-author line has.
    (!name.contains('\n')).then(|| format!("Co-authored-by: {name} <{email}>"))
}

#[cfg(test)]
mod tests;
