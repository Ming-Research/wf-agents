//! The program the engine runs as, said as the commit it was built from: `GET /api/v1/engine/build`. Installing a new
//! build reads it, after it has started the engine again, to see that the engine that answers is the program it
//! installed; the pages do not show it. The commit is the program's own, given by the binary that serves, so that this
//! crate knows nothing of how the program was built.

use axum::Router;
use axum::response::Json;
use axum::routing::get;
use serde::{Deserialize, Serialize};

/// The commit the program was built from, as `wf-agents --version` says it: `unknown` where the build was given none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Built {
    pub commit: String,
}

/// The route that says this commit.
pub fn router(commit: &str) -> Router {
    let built = Built {
        commit: commit.to_string(),
    };
    Router::new().route(
        "/api/v1/engine/build",
        get(move || {
            let built = built.clone();
            async move { Json(built) }
        }),
    )
}
