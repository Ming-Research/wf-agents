//! The architect's remarks on the questions put to the owner: what the architect says of a version of a question, such
//! as which option to take and why, for the owner to read with it. A remark is the owner's and the architect's alone,
//! as the item's talk is (module [`crate::talk`]): the deciding code is not given it, no cell reads it and no agent is
//! given it. It answers nothing and changes nothing of the question.
//!
//! Each remark is an entry of the work, at a place of its own in the order of what happened to it; when it was written
//! is the time of the thing that happened its place belongs to ([`Work::time_of`]). The last remark on a version of a
//! question is the one that stands.

use decide::Seq;

use crate::Work;

/// A remark on a version of a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remark {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    /// The question, by its name.
    pub question: String,
    /// The version of the question it is on, by the place of the entry that wrote it.
    pub version: Seq,
    pub text: String,
}

/// The remark that stands on this version of a question, by its place: the last on it. None where it has none.
pub fn on_version(work: &Work, version: Seq) -> Option<&Remark> {
    (work.remarks.iter()).rfind(|remark| remark.version == version)
}

/// The latest remark on the question, whichever of its versions it is on. None where it has none.
pub fn latest<'a>(work: &'a Work, question: &str) -> Option<&'a Remark> {
    (work.remarks.iter()).rfind(|remark| remark.question == question)
}
