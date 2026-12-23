//! The guard of file names: no directory of the files git tracks holds two names that differ only in case, which a
//! file system that does not tell case apart, as macOS's by default, reads as one file; and no directory holds two
//! module files of the page's code whose names without their extensions differ only in case, as an import that names
//! no extension then reads either.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The extensions of the module files of the page's code, which an import names without.
const MODULES: [&str; 5] = ["ts", "tsx", "js", "jsx", "mjs"];

/// Each clash of names among the files git tracks under `root`, a line each.
pub fn findings(root: &Path) -> Vec<String> {
    let files: Vec<String> = (crate::silent::tracked(root, &[".".to_string()]).iter())
        .map(|file| {
            let file = file
                .strip_prefix(root)
                .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            file.display().to_string()
        })
        .collect();
    clashes(&files)
}

/// What one directory holds: the names of everything in it, and of its module files of the page's code.
#[derive(Default)]
struct Held<'a> {
    names: BTreeSet<&'a str>,
    modules: BTreeSet<&'a str>,
}

/// The clashes among the files at `paths`, each from the root with `/` between its parts.
fn clashes(paths: &[String]) -> Vec<String> {
    let mut directories: BTreeMap<&str, Held> = BTreeMap::new();
    for path in paths {
        let mut begins = 0;
        for (end, _) in path.match_indices('/').chain([(path.len(), "")]) {
            let held = directories.entry(&path[..begins]).or_default();
            let name = &path[begins..end];
            held.names.insert(name);
            let module = name.rsplit_once('.').is_some_and(|(_, e)| MODULES.contains(&e));
            if end == path.len() && module {
                held.modules.insert(name);
            }
            begins = end + 1;
        }
    }
    let mut found = Vec::new();
    for (directory, held) in &directories {
        for names in alike(&held.names, |name| name) {
            found.push(format!("{directory}: {} differ only in case", names.join(" and ")));
        }
        let stem = |name| stem_of(name);
        for names in alike(&held.modules, stem) {
            // Names alike in the whole of them are said above.
            let whole: BTreeSet<String> = names.iter().map(|name| name.to_lowercase()).collect();
            if whole.len() > 1 {
                let names = names.join(" and ");
                found.push(format!(
                    "{directory}: {names} differ only in case without their extensions, which an import leaves out"
                ));
            }
        }
    }
    found
}

/// A module file's name without its extension.
fn stem_of(name: &str) -> &str {
    // default: every name given here has an extension, and one with none is its own stem.
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// The groups of `names` whose parts, as `part` gives them, are equal ignoring case but not all equal.
fn alike<'a>(names: &BTreeSet<&'a str>, part: impl Fn(&'a str) -> &'a str) -> Vec<Vec<&'a str>> {
    let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for name in names {
        groups.entry(part(name).to_lowercase()).or_default().push(name);
    }
    (groups.into_values())
        .filter(|group| group.iter().map(|name| part(name)).collect::<BTreeSet<_>>().len() > 1)
        .collect()
}

#[cfg(test)]
mod tests;
