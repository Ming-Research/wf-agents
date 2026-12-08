//! The messages between the overseer and each project's architect, as `wf-agents wait` counts the requests the
//! overseer has not answered ([`crate::attention`]). The overseer is the session outside the engine that does for the
//! projects' architects what they cannot; an architect asks it with the act `tell`, and the batch that asks keeps the
//! request among these messages.
//!
//! How they stand is worked out of the store's file each time it is asked for ([`store::OverseerMessages`]), through
//! connections of its own, beside the engine's loop, as the talks are read. A request is kept with its batch through
//! the engine's loop, which tells whoever listens to the engine's changes that the asking work changed, so the engine's
//! `wait` learns of it from that notice.

/// The overseer's messages of the store's file: one is made for the engine as it runs, and every holder of a clone
/// reads the same.
#[derive(Clone)]
pub struct OverseerMessages {
    /// The store's file for the messages; none where the engine runs with none to keep them in.
    kept: Option<store::OverseerMessages>,
}

impl OverseerMessages {
    /// The messages of the store's file at this path. A file that is not the store's, with the migrations it has done
    /// the program's, is refused.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<OverseerMessages, store::Fault> {
        Ok(OverseerMessages {
            kept: Some(store::OverseerMessages::open(path)?),
        })
    }

    /// Messages with no file to read them from: none stands.
    pub fn none() -> OverseerMessages {
        OverseerMessages { kept: None }
    }

    /// How each project's messages stand now, for the projects that have one, worked out of the file off the loop's
    /// thread; in words, why not where they cannot be read.
    pub async fn standing(&self) -> Result<Vec<store::OverseerStanding>, String> {
        let Some(kept) = self.kept.clone() else {
            return Ok(Vec::new());
        };
        match tokio::task::spawn_blocking(move || kept.standing()).await {
            Ok(read) => read.map_err(|fault| service::store_fault_words(&fault)),
            Err(e) => Err(e.to_string()),
        }
    }
}
