//! What the installation's settings give that the pages and the tools read at each request: the levels of the items, the
//! projects they belong to, and the times `wf-agents wait` goes by. Settings put in force while the engine runs replace
//! them in one step ([`Standing`] in one [`Swap`]), and a request takes them once, as it begins, and keeps them to its
//! end, so that one request never reads the levels of one application of the settings and the projects of another.

use std::sync::Arc;

use crate::{Levels, Projects, Swap};

/// The times `wait` goes by, in milliseconds, as the installation's settings give them (`wait` in `install.toml`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Times {
    /// How long a work's round or call may be under way while the work holds its project's turn to check and merge and
    /// others wait for it, before that is something to handle.
    pub turn: u64,
    /// How long a round or call may wait for a runner before that is something to handle.
    pub queued: u64,
    /// How long a measurement may wait for its turn on its machine before that is something to handle.
    pub machine: u64,
}

/// What the settings give that a request reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    /// The levels an item may be at and a round may run at.
    pub levels: Arc<Levels>,
    /// The projects an item may belong to.
    pub projects: Arc<Projects>,
    /// The times `wait` goes by.
    pub times: Times,
}

impl Standing {
    /// What these give, in the cell that settings put in force replace it in.
    pub fn cell(levels: Levels, projects: Projects, times: Times) -> Arc<Swap<Standing>> {
        Swap::new(Standing {
            levels: Arc::new(levels),
            projects: Arc::new(projects),
            times,
        })
    }
}
