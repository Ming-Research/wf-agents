//! What the owner's checkout lends an unchecked local merge, which is made in a repository of its own: the settings Git
//! reads there for a merge, and the files outside the tree that change what a merge makes or writes. Both are read in
//! the owner's checkout and given to the private repository, so that it merges as the checkout would, and read again
//! before the result is put into the checkout, so that a change in between is found and no stale result lands.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::io::Read;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf};

use rustix::fd::{AsFd, OwnedFd};
use rustix::fs::{AtFlags, FileType, Mode, OFlags, openat, statat};
use rustix::io::Errno;

use crate::git::{With, bytes};
use crate::settings::Identity;

/// The path Git prints for the question it is asked of a repository, as bytes: one line, whose line break is its own.
pub(super) async fn path_of(dir: &Path, args: &[&str]) -> Result<PathBuf, String> {
    let mut printed = bytes(dir, args).await?;
    if printed.last() == Some(&b'\n') {
        printed.pop();
    }
    if printed.is_empty() {
        return Err(format!("git {} printed no path in {}", args.join(" "), dir.display()));
    }
    Ok(PathBuf::from(OsString::from_vec(printed)))
}

/// A setting as the owner's checkout has it: its key, as Git lists it, and its value, none for a key given with no `=`,
/// which Git reads as a missing value and not as an empty one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) key: String,
    pub(super) value: Option<OsString>,
}

/// The settings of the owner's checkout that a merge reads, collected as the guard reads its configuration.
pub(crate) struct Inputs {
    branch_key: String,
    repo: PathBuf,
    entries: Vec<Entry>,
}

/// The keys, as Git lists them in lower case, whose entries a merge reads whatever else the repository holds: its
/// strategies, the rename and normalization controls, the default driver, what converts a file as it goes in and out,
/// where the filesystem differs, the attributes file and the sparse selection.
const LENT: [&str; 24] = [
    "pull.twohead",
    "diff.renames",
    "diff.renamelimit",
    "merge.renames",
    "merge.directoryrenames",
    "merge.renamelimit",
    "merge.renormalize",
    "merge.default",
    "merge.log",
    "core.attributesfile",
    "core.autocrlf",
    "core.eol",
    "core.safecrlf",
    "core.symlinks",
    "core.ignorecase",
    "core.precomposeunicode",
    "core.filemode",
    "core.protecthfs",
    "core.protectntfs",
    "core.checkroundtripencoding",
    "core.sparsecheckout",
    "core.sparsecheckoutcone",
    "index.sparse",
    "i18n.commitencoding",
];

impl Inputs {
    pub(crate) fn new(main: &str, repo: &Path) -> Self {
        Self {
            branch_key: format!("branch.{main}.mergeoptions"),
            repo: repo.to_path_buf(),
            entries: Vec::new(),
        }
    }

    /// Takes the entry of the owner's checkout where a merge reads it. Git folds the section and variable names, and
    /// keeps a branch's or a driver's name as it is.
    pub(crate) fn read(&mut self, key: &str, value: Option<&[u8]>) {
        if let Some(lent) = self.lends(key) {
            self.entries.push(Entry {
                key: lent,
                value: value.map(|bytes| OsString::from_vec(bytes.to_vec())),
            });
        }
    }

    /// The key a private repository is given an entry under, where it is one a merge reads. The merge there is of a
    /// detached head, which Git reads the branch options of as the branch `HEAD`.
    fn lends(&self, key: &str) -> Option<String> {
        if key == self.branch_key {
            return Some("branch.HEAD.mergeoptions".to_string());
        }
        let lower = key.to_ascii_lowercase();
        if LENT.contains(&lower.as_str()) {
            return Some(key.to_string());
        }
        // A driver or a filter the repository names: `<section>.<name>.<variable>`, the name holding dots as it may.
        let (section, rest) = lower.split_once('.')?;
        let (_, variable) = rest.rsplit_once('.')?;
        match (section, variable) {
            ("merge", "name" | "driver" | "recursive") | ("filter", "clean" | "smudge" | "process" | "required") => {
                Some(key.to_string())
            }
            _ => None,
        }
    }

    /// What the private repository is given, with the attributes file where it is a relative path made one from the
    /// owner's checkout, as Git reads it there. Refused where Git cannot be given an entry as the checkout has it, saying
    /// the key and never the value.
    pub(crate) fn lent(self) -> Result<Lent, String> {
        let mut entries = self.entries;
        for entry in &mut entries {
            if entry.key != "core.attributesfile" {
                continue;
            }
            let Some(value) = &mut entry.value else {
                continue;
            };
            let raw = value.as_bytes();
            if !raw.is_empty()
                && !raw.starts_with(b"~")
                && !raw.starts_with(b"%(prefix)/")
                && Path::new(&*value).is_relative()
            {
                *value = std::path::absolute(self.repo.join(&*value))
                    .map_err(|e| format!("cannot resolve core.attributesFile from {}: {e}", self.repo.display()))?
                    .into_os_string();
            }
        }
        for entry in &entries {
            if entry.value.is_none() && entry.key.contains('=') {
                return Err(format!(
                    "{} is a key with no value whose name Git cannot be given on its command line",
                    entry.key
                ));
            }
            let mixed = entries
                .iter()
                .any(|other| other.key == entry.key && other.value.is_none() != entry.value.is_none());
            if mixed {
                return Err(format!(
                    "{} is given with a value and without one in the repository's configuration, and Git cannot be \
                     given the two in their order",
                    entry.key
                ));
            }
        }
        Ok(Lent { entries })
    }
}

/// The settings the owner's checkout lends the merge, ready to give the private repository, in the checkout's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Lent {
    entries: Vec<Entry>,
}

impl Lent {
    /// The last value the checkout gives the key, none where it gives none or gives it with no value.
    fn last(&self, key: &str) -> Option<&OsString> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry.key.eq_ignore_ascii_case(key))
            .and_then(|entry| entry.value.as_ref())
    }

    /// Whether the checkout is sparse: Git takes a boolean from `true`, `yes`, `on` and a number other than 0, and a key
    /// with no value as true.
    pub(super) fn sparse(&self) -> bool {
        let Some(entry) = self
            .entries
            .iter()
            .rev()
            .find(|entry| entry.key.eq_ignore_ascii_case("core.sparsecheckout"))
        else {
            return false;
        };
        let Some(value) = &entry.value else {
            return true;
        };
        let value = value.to_string_lossy().to_ascii_lowercase();
        matches!(value.as_str(), "true" | "yes" | "on") || value.parse::<i64>().is_ok_and(|number| number != 0)
    }

    /// The attributes file the checkout names, as given.
    fn attributes_file(&self) -> Option<&OsStr> {
        self.last("core.attributesfile").map(OsString::as_os_str)
    }

    /// What every command of the private repository is given: the settings the checkout lends, as Git's command-scope
    /// settings, the installation's identity, and no system or global configuration, which the checkout's own scoped
    /// listing already holds where it applies. The settings Git can be given a value for go in its environment, where
    /// a value holds any byte; a key with no value goes on the command line, the one place Git reads such a key.
    pub(super) fn with(&self, identity: &Identity) -> With {
        let mut with = isolated(identity);
        for entry in &self.entries {
            match &entry.value {
                Some(value) => with.config.push((entry.key.clone(), value.clone())),
                None => with.settings.push(entry.key.clone()),
            }
        }
        with
    }

    /// The keys whose entries are not the same in the other, by name and not by value.
    pub(super) fn differs(&self, other: &Lent) -> Vec<String> {
        let keys: BTreeSet<&str> = self
            .entries
            .iter()
            .chain(&other.entries)
            .map(|entry| entry.key.as_str())
            .collect();
        let of = |lent: &Lent, key: &str| {
            lent.entries
                .iter()
                .filter(|entry| entry.key == key)
                .map(|entry| entry.value.clone())
                .collect::<Vec<_>>()
        };
        keys.into_iter()
            .filter(|key| of(self, key) != of(other, key))
            .map(str::to_string)
            .collect()
    }

    /// Whether the private repository's configuration, as `git config --list --show-scope --null` lists it there, is the
    /// settings this holds and nothing else Git reads: no system, global or worktree scope; in the repository's own, only
    /// what `git init` writes; and in the command's, the engine's safe settings and these. A setting of the owner's
    /// checkout that is not lent, or an include, would show here as another entry. Says the key and never the value.
    pub(super) fn verified(&self, listed: &[u8]) -> Result<(), String> {
        const INIT: [&str; 9] = [
            "core.repositoryformatversion",
            "core.filemode",
            "core.bare",
            "core.logallrefupdates",
            "core.ignorecase",
            "core.precomposeunicode",
            "core.symlinks",
            "extensions.objectformat",
            "extensions.refstorage",
        ];
        let entries = crate::git::config_entries(listed)
            .map_err(|why| format!("git config in the repository the merge is made in: {why}"))?;
        let safe: Vec<String> = crate::git::SAFE
            .windows(2)
            .filter(|pair| pair[0] == "-c")
            .filter_map(|pair| pair[1].split_once('='))
            .map(|(key, _)| key.to_ascii_lowercase())
            .collect();
        let mut given: Vec<(String, Option<OsString>)> = Vec::new();
        for (scope, key, value) in entries {
            let lower = key.to_ascii_lowercase();
            match scope {
                "local" if INIT.contains(&lower.as_str()) => {}
                "command" if safe.contains(&lower) => {}
                "command" => given.push((key.into_owned(), value.map(|bytes| OsString::from_vec(bytes.to_vec())))),
                _ => {
                    return Err(format!(
                        "the repository the merge is made in reads {key} from its {scope} configuration, which the \
                         owner's checkout did not lend it"
                    ));
                }
            }
        }
        let mut wanted: Vec<(String, Option<OsString>)> = self
            .entries
            .iter()
            .map(|entry| (entry.key.clone(), entry.value.clone()))
            .collect();
        wanted.sort();
        given.sort();
        if wanted != given {
            let names: Vec<&str> = wanted.iter().chain(&given).map(|(key, _)| key.as_str()).collect();
            let names: BTreeSet<&str> = names.into_iter().collect();
            let differing: Vec<&str> = names
                .into_iter()
                .filter(|name| {
                    wanted.iter().filter(|(key, _)| key == name).collect::<Vec<_>>()
                        != given.iter().filter(|(key, _)| key == name).collect::<Vec<_>>()
                })
                .collect();
            return Err(format!(
                "the repository the merge is made in does not read the settings the owner's checkout lent it: {}",
                differing.join(", ")
            ));
        }
        Ok(())
    }
}

/// What every command of the private repository is given, whatever it is lent: the installation's identity, and no
/// system or global configuration, so that nothing but what is lent is read there. `HOME` is kept as the engine has it,
/// where Git looks for a global attributes file and expands `~` in a path.
pub(super) fn isolated(identity: &Identity) -> With {
    let mut with = With::by(identity);
    with.env.push(("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()));
    with.env
        .push(("GIT_CONFIG_GLOBAL".to_string(), "/dev/null".to_string()));
    with
}

/// The files outside the tree that a merge reads or a checkout writes by, as they stand: what is compared before the
/// merge is made and again as it is put in, since an edit to one of them can make the same two commits merge another
/// way. Contents are held whole, since an edit may leave a file's name and size as they were.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Rules {
    /// Each untracked attribute file Git opens, by its directory, as bytes, and its content.
    pub(super) local: Vec<(Vec<u8>, Vec<u8>)>,
    /// The repository's `info/attributes`, where there is one.
    pub(super) info: Option<Vec<u8>>,
    /// The file `core.attributesFile` names and its content, where it is read: the content is not held for a name Git
    /// expands from a user's home that is not the engine's or from where it is installed.
    file: Option<(OsString, Option<Vec<u8>>)>,
    /// The attributes file in the home's own place, which Git reads where no other is named.
    global: Option<Vec<u8>>,
    /// The sparse selection: none where the checkout is not sparse; where it is, the pattern file's content, none where
    /// there is no file.
    pub(super) sparse: Option<Option<Vec<u8>>>,
}

impl Rules {
    /// What differs from the other, as words that name the file and give none of its content.
    pub(super) fn differs(&self, other: &Rules) -> Vec<String> {
        let mut found = Vec::new();
        let named = |path: &[u8]| {
            if path.is_empty() {
                ".gitattributes".to_string()
            } else {
                format!("{}/.gitattributes", String::from_utf8_lossy(path))
            }
        };
        let directories: BTreeSet<&Vec<u8>> = self.local.iter().chain(&other.local).map(|(path, _)| path).collect();
        for directory in directories {
            let of = |rules: &Rules| {
                rules
                    .local
                    .iter()
                    .find(|(path, _)| path == directory)
                    .map(|(_, text)| text.clone())
            };
            if of(self) != of(other) {
                found.push(format!("the attributes file {}", named(directory)));
            }
        }
        if self.info != other.info {
            found.push("the attributes file info/attributes".to_string());
        }
        if self.file != other.file {
            found.push("the file core.attributesFile names".to_string());
        }
        if self.global != other.global {
            found.push("the attributes file in the home's configuration directory".to_string());
        }
        if self.sparse != other.sparse {
            found.push("the sparse checkout selection".to_string());
        }
        found
    }
}

/// Reads the rules as they stand in the owner's checkout: the untracked attribute files Git opens, wherever the
/// ignore rules hide them, the attributes files outside the tree, and the sparse selection. One start of git lists the
/// untracked names, and a second says where the selection is where the checkout is sparse. Where `untracked` is false
/// the untracked attribute files are not listed, which looks through every directory the checkout holds, the ignored
/// ones too: a commit that is moved to is written from the checkout's own files, which Git reads where they are.
pub(super) async fn discover(repo: &Path, lent: &Lent, common: &Path, untracked: bool) -> Result<Rules, String> {
    // Git's index omits these files, and the standard exclusions would omit the ignored ones: the match is of the name
    // in any case, since a volume that does not tell cases apart opens `.GITATTRIBUTES` as `.gitattributes`.
    let listed = match untracked {
        true => {
            bytes(
                repo,
                &["ls-files", "--others", "-z", "--", ":(icase,glob)**/.gitattributes"],
            )
            .await?
        }
        false => Vec::new(),
    };
    let selection = match lent.sparse() {
        true => Some(
            path_of(
                repo,
                &[
                    "rev-parse",
                    "--path-format=absolute",
                    "--git-path",
                    "info/sparse-checkout",
                ],
            )
            .await?,
        ),
        false => None,
    };
    let (repo, common) = (repo.to_path_buf(), common.to_path_buf());
    let file = lent.attributes_file().map(OsStr::to_os_string);
    tokio::task::spawn_blocking(move || read_rules(&repo, &common, &listed, file, selection))
        .await
        .map_err(|e| format!("the rules of the merge could not be read: {e}"))?
}

/// The rules, read from the files in the order of the listing.
fn read_rules(
    repo: &Path,
    common: &Path,
    listed: &[u8],
    file: Option<OsString>,
    selection: Option<PathBuf>,
) -> Result<Rules, String> {
    let root = File::open(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
    let mut local = Vec::new();
    let mut seen = BTreeSet::new();
    for field in listed.split(|byte| *byte == 0).filter(|field| !field.is_empty()) {
        let path = Path::new(OsStr::from_bytes(field));
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(format!("git listed {} as an attributes file", path.display()));
        };
        if !name.as_bytes().eq_ignore_ascii_case(b".gitattributes") {
            return Err(format!("git listed {} as an attributes file", path.display()));
        }
        if !seen.insert(parent.to_path_buf()) {
            continue;
        }
        match read_attributes(&root, parent) {
            Ok(Some(content)) => local.push((parent.as_os_str().as_bytes().to_vec(), content)),
            // Only the name Git reads is a rule: another case of it on a volume that tells cases apart is a file Git
            // never opens.
            Ok(None) => {}
            Err(e) => {
                return Err(format!(
                    "cannot read the local attributes {}: {e}",
                    repo.join(parent).join(".gitattributes").display()
                ));
            }
        }
    }
    let info = read_whole(&common.join("info/attributes"))?;
    let (file, global) = match file {
        Some(named) => {
            let content = match resolved(&named, repo) {
                Some(path) => Some(read_whole(&path)?),
                None => None,
            };
            (Some((named, content.flatten())), None)
        }
        None => {
            // Git reads `$XDG_CONFIG_HOME/git/attributes` where that variable is set and not empty, and the file below
            // `HOME` otherwise. It is given `HOME` and not `XDG_CONFIG_HOME` (`cli::KEPT`), whatever the engine's own
            // environment holds, so the second is the file it reads.
            let global = match std::env::var_os("HOME") {
                Some(home) => read_whole(&Path::new(&home).join(".config/git/attributes"))?,
                None => None,
            };
            (None, global)
        }
    };
    let sparse = match selection {
        Some(path) => Some(read_whole(&path)?),
        None => None,
    };
    Ok(Rules {
        local,
        info,
        file,
        global,
        sparse,
    })
}

/// The path a `core.attributesFile` value names where the engine can say it: an absolute path, or `~/` in the home it
/// gives Git. A `~user` or an installation prefix is Git's to expand.
pub(super) fn resolved(named: &OsStr, repo: &Path) -> Option<PathBuf> {
    let raw = named.as_bytes();
    if raw == b"~" || raw.starts_with(b"~/") {
        let mut path = std::env::var_os("HOME")?.into_vec();
        path.extend_from_slice(&raw[1..]);
        return Some(PathBuf::from(OsString::from_vec(path)));
    }
    if raw.starts_with(b"~") || raw.starts_with(b"%(prefix)/") {
        return None;
    }
    Some(repo.join(named))
}

/// The whole content of a file, none where there is none.
fn read_whole(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(content) => Ok(Some(content)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// The content of the attributes file Git opens in this directory of the checkout, read through directory handles that
/// follow no link: none where there is no such file, or where it is a link, which Git leaves alone. A path through a
/// link, or a file that changed as it was opened, is an error.
pub(super) fn read_attributes(root: impl AsFd, directory: &Path) -> io::Result<Option<Vec<u8>>> {
    let name = ".gitattributes";
    let parent = match descend(root, directory) {
        Ok(parent) => parent,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let stat = match statat(&parent, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => stat,
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => return Err(os_error(e)),
    };
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Ok(None);
    }
    let input = openat(
        &parent,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(os_error)?;
    let mut input = File::from(input);
    if !input.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the attributes file changed as it was opened",
        ));
    }
    let mut content = Vec::new();
    input.read_to_end(&mut content)?;
    Ok(Some(content))
}

/// The directory at the path under the root, opened one component at a time without following a link.
fn descend(root: impl AsFd, path: &Path) -> io::Result<OwnedFd> {
    let mut dir = openat(root, ".", DIRECTORY, Mode::empty()).map_err(os_error)?;
    for part in path.components() {
        let Component::Normal(name) = part else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid attribute directory",
            ));
        };
        dir = openat(&dir, name, DIRECTORY, Mode::empty()).map_err(os_error)?;
    }
    Ok(dir)
}

fn os_error(error: Errno) -> io::Error {
    io::Error::from_raw_os_error(error.raw_os_error())
}
