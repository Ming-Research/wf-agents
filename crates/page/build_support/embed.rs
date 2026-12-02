//! What the build script of `page` does, worked out apart from cargo, so that the tests hold each of its decisions
//! without a build: the lines it says to cargo, and the Rust text that builds the page's files into the crate, or why
//! the page cannot be built in. It uses `stamp` and `tree`, which stand beside it in the script and in the tests.

use std::path::Path;

use crate::{stamp, tree};

/// The stamp `npm run build` writes into the page's files, which is not part of the page.
pub const STAMP: &str = "source.sha256";

/// What the script says to cargo and what it builds in.
pub struct Embedding {
    /// Each line it says to cargo, in order, whatever becomes of the page: what cargo is to watch.
    pub said: Vec<String>,
    /// The Rust text of `FILES`, each file of the page's build by its path and where it is; or why the page cannot be
    /// built in, with how to mend it.
    pub code: Result<String, String>,
}

/// What the script of the package at `manifest` does with the page of the checkout around it (`client/`, two levels
/// up). It watches the checkout's path (`WF_CHECKOUT`), the page's build and each source the page was built from, by
/// paths from the package's root; and it refuses a build of the page with no entry page, with no stamp, or whose stamp
/// does not hold.
pub fn embedding(manifest: &Path) -> Embedding {
    let client = manifest.join("../../client");
    let dist = client.join("dist");
    let mut said = vec![
        "cargo::rerun-if-env-changed=WF_CHECKOUT".to_string(),
        "cargo::rerun-if-changed=../../client/dist".to_string(),
    ];
    if !dist.join("index.html").is_file() {
        let why = format!(
            "{} has no index.html: build the page first, with `npm ci` and `npm run build` in client/",
            dist.display()
        );
        return Embedding { said, code: Err(why) };
    }
    let stamped = match std::fs::read_to_string(dist.join(STAMP)) {
        Ok(stamped) => stamped,
        Err(e) => {
            let why = format!(
                "{}: {e}; the page was not built by `npm run build`, or by one that leaves it: {}",
                dist.join(STAMP).display(),
                stamp::MEND
            );
            return Embedding { said, code: Err(why) };
        }
    };
    let sources = match stamp::check(&client, &stamped) {
        Ok(sources) => sources,
        Err(why) => return Embedding { said, code: Err(why) },
    };
    said.extend(
        sources
            .iter()
            .map(|source| format!("cargo::rerun-if-changed=../../client/{source}")),
    );
    let code = (tree::read_tree(&dist))
        .map(|files| files.into_iter().filter(|(name, _)| name != STAMP).collect::<Vec<_>>())
        .and_then(|files| tree::generate(&files, "FILES"))
        .map(|code| format!("/// The page's files, by their path under the page's root.\n{code}"));
    Embedding { said, code }
}
