//! Files a fork may read from its recorded design tree.

use std::collections::BTreeMap;
use std::path::Path;

use super::Version;
use crate::git;

/// Bound input from Git before asking it for the contents of the selected blobs.
const MAX_BLOB: usize = 1024 * 1024;

#[derive(Debug)]
struct Entry<'a> {
    mode: &'a str,
    kind: &'a str,
    id: &'a str,
    size: Option<usize>,
    path: &'a str,
}

impl<'a> Entry<'a> {
    fn read(raw: &'a str) -> Option<Self> {
        let (header, path) = raw.split_once('\t')?;
        let mut fields = header.split_ascii_whitespace();
        let (mode, kind, id, size) = (fields.next()?, fields.next()?, fields.next()?, fields.next()?);
        (fields.next().is_none() && object_id(id)).then_some(Self {
            mode,
            kind,
            id,
            // default: Git prints a dash for a directory and no size for a missing object. Neither can supply file text.
            size: size.parse().ok(),
            path,
        })
    }

    fn file(&self) -> Option<Blob> {
        (self.kind == "blob" && matches!(self.mode, "100644" | "100755")).then_some(())?;
        Some(Blob {
            id: self.id.to_owned(),
            size: self.size?,
        })
    }
}

#[derive(Debug)]
struct Blob {
    id: String,
    size: usize,
}

#[derive(Debug)]
pub(crate) struct Historical {
    pub commit: String,
    pub tree: String,
    pub root: String,
    files: BTreeMap<String, Blob>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    Path,
    Size,
    Object,
    Encoding,
}

impl Historical {
    pub async fn open(repo: &Path, version: &str, kinds: &[String]) -> Result<Self, String> {
        let version = Version::read(version)
            .filter(|v| object_id(&v.commit) && object_id(&v.tree))
            .ok_or("The recorded commit or tree is missing or malformed.")?;
        let raw = git::original_listing(repo, &version.commit).await?;
        let listing = std::str::from_utf8(&raw).map_err(|_| "The recorded commit has a path that is not UTF-8.")?;
        let entries = listing
            .split_terminator('\0')
            .map(Entry::read)
            .collect::<Option<Vec<_>>>()
            .ok_or("Git gave an unreadable tree listing.")?;
        let mut roots = entries.iter().filter(|e| e.kind == "tree" && e.id == version.tree);
        let root = roots
            .next()
            .filter(|e| relative(e.path))
            .ok_or("The recorded design tree has no directory.")?
            .path;
        if roots.next().is_some() {
            return Err("The recorded design tree occurs at more than one path.".into());
        }
        let directories: Vec<_> = kinds.iter().map(|kind| kind.trim_end_matches('/')).collect();
        if directories.is_empty() || directories.iter().any(|kind| !relative(kind)) {
            return Err("The original flow has no valid design entry directories.".into());
        }
        let declaration = entries
            .iter()
            .find(|e| e.path == flow::agents::DECLARATION)
            .and_then(Entry::file)
            .filter(|blob| blob.size <= MAX_BLOB);
        let mut check = vec![version.commit.as_str()];
        check.extend(declaration.as_ref().map(|blob| blob.id.as_str()));
        let mut identities = git::original_objects(repo, &check).await?.into_iter();
        match identities.next().flatten() {
            Some(commit) if commit.kind == "commit" && commit.id == version.commit => {}
            _ => return Err("The recorded commit could not be verified.".into()),
        }
        let constitution = identities.next().flatten().and_then(|found| {
            if found.kind != "blob" || declaration.as_ref()?.id != found.id {
                return None;
            }
            // default: An unreadable declaration cannot establish which file is the constitution.
            let text = std::str::from_utf8(&found.content).ok()?;
            // default: A declaration that does not parse cannot establish which file is the constitution.
            let value: toml::Value = toml::from_str(text).ok()?;
            if value.get("tree")?.as_str()?.trim_end_matches('/') != root {
                return None;
            }
            Some(
                value
                    .get("files")?
                    .get("constitution")?
                    .get("path")?
                    .as_str()?
                    .to_owned(),
            )
        });
        let prefix = format!("{root}/");
        let files = entries
            .iter()
            .filter_map(|entry| {
                let under = entry.path.strip_prefix(&prefix)?;
                let listed = directories
                    .iter()
                    .any(|kind| under.strip_prefix(kind).is_some_and(|rest| rest.starts_with('/')));
                let named = constitution.as_deref() == Some(entry.path);
                (relative(under) && under.ends_with(".md") && (listed || named))
                    .then(|| entry.file().map(|file| (entry.path.to_owned(), file)))
                    .flatten()
            })
            .collect();
        Ok(Self {
            commit: version.commit,
            tree: version.tree,
            root: prefix,
            files,
        })
    }

    /// A listing uses the same eligible name index as a file read and needs no Git command.
    pub async fn read(&self, repo: &Path, paths: &[&str]) -> Vec<Result<String, Refused>> {
        let mut ids = Vec::new();
        let mut replies = Vec::with_capacity(paths.len());
        let mut size = 0;
        for &path in paths {
            if let Some(dir) = path.strip_suffix('/') {
                let list: Vec<_> = self
                    .files
                    .range(path.to_owned()..)
                    .take_while(|(name, _)| name.starts_with(path))
                    .map(|(name, _)| name.as_str())
                    .collect();
                let listed = relative(dir) && (path == self.root || !list.is_empty());
                replies.push(Some(if listed {
                    Ok(list.join("\n"))
                } else {
                    Err(Refused::Path)
                }));
            } else if let Some(blob) = self.files.get(path) {
                if blob.size <= MAX_BLOB - size {
                    size += blob.size;
                    replies.push(None);
                    ids.push(blob.id.as_str());
                } else {
                    replies.push(Some(Err(Refused::Size)));
                }
            } else {
                replies.push(Some(Err(Refused::Path)));
            }
        }
        // default: Each slot that needed a blob reports an unavailable object below.
        let objects = git::original_objects(repo, &ids).await.unwrap_or_default();
        let mut objects = ids.into_iter().zip(objects);
        replies
            .into_iter()
            .map(|reply| {
                // default: A slot with no immediate reply holds the result from the batch of Git objects.
                reply.unwrap_or_else(|| match objects.next() {
                    Some((id, Some(found))) if found.id == id && found.kind == "blob" => {
                        String::from_utf8(found.content).map_err(|_| Refused::Encoding)
                    }
                    _ => Err(Refused::Object),
                })
            })
            .collect()
    }
}

fn object_id(id: &str) -> bool {
    matches!(id.len(), 40 | 64)
        && id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn relative(path: &str) -> bool {
    !path.contains(['\\', ':'])
        && !path.chars().any(char::is_control)
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}
