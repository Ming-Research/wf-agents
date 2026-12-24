//! `GET /api/v1/reserved`: every question the architect left to the owner that the owner has not answered, of every work
//! of every project that has not ended, for the command `wf-agents reserved`; read as the lines of
//! [`crate::attention`] read them, so that the two name the same questions.
//!
//! They come in the order they were first asked as they are asked now, then of their works and names, at most
//! [`MOST`] an answer. `after` is the [`Cursor`] of the last question an answer gave: the next goes on after its place
//! in that order, whether or not that question is still listed, so that none is passed over as others are answered. A
//! cursor that cannot be read is refused with 400.

use std::str::FromStr;
use std::sync::Arc;

use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use serde::{Deserialize, Serialize};
use service::Handle;

use crate::attention::{Failed, Of, item_of_work, left};
use crate::interface::{fail, refused};
use crate::items_cache::ItemsCache;
use crate::works::{Broken, Now};

/// The most questions an answer holds.
pub const MOST: usize = 20;

/// One question left to the owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reserved {
    pub of: Of,
    pub project: Option<String>,
    pub question: String,
    pub version: u64,
    /// When it was first asked as it is asked now, in milliseconds since the start of 1970.
    pub since: u64,
    /// Whether its work waits for the answer; none where the work's state cannot be worked out and nothing says it
    /// does.
    pub holds: Option<bool>,
    /// What the architect said in leaving it to the owner.
    pub said: String,
}

impl Reserved {
    /// Where it stands among them.
    pub fn cursor(&self) -> Cursor {
        Cursor {
            since: self.since,
            work: self.of.work,
            question: self.question.clone(),
        }
    }
}

/// A place in the order of the questions, written `since/work/question`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cursor {
    since: u64,
    work: u64,
    question: String,
}

impl std::fmt::Display for Cursor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}/{}", self.since, self.work, self.question)
    }
}

impl FromStr for Cursor {
    type Err = String;

    fn from_str(text: &str) -> Result<Cursor, String> {
        let mut parts = text.splitn(3, '/');
        // default: a part that is no number makes the text no place, which is refused below.
        let number = |part: Option<&str>| part.and_then(|part| part.parse::<u64>().ok());
        match (number(parts.next()), number(parts.next()), parts.next()) {
            (Some(since), Some(work), Some(question)) => Ok(Cursor {
                since,
                work,
                question: question.to_string(),
            }),
            _ => Err(format!("{text:?} is no place among the questions left to the owner")),
        }
    }
}

/// What an answer gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub questions: Vec<Reserved>,
    /// How many more come after the last of these.
    pub more: usize,
}

/// What the request asks.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct After {
    after: Option<String>,
}

pub(crate) async fn reserved(
    State(handle): State<Handle>,
    cache: Arc<ItemsCache>,
    asked: Result<Query<After>, QueryRejection>,
) -> Response {
    let after = match asked {
        Ok(Query(asked)) => asked.after.as_deref().map(Cursor::from_str).transpose(),
        Err(rejection) => Err(rejection.body_text()),
    };
    let after = match after {
        Ok(after) => after,
        Err(why) => return fail(StatusCode::BAD_REQUEST, format!("The request cannot be read: {why}.")),
    };
    let read = handle.read_at(move |driver, now| -> Result<Listed, Failed> {
        if let Some(fault) = driver.fault() {
            return Err(Failed::Stopped(fault.clone()));
        }
        cache.check(driver, now, None).map_err(Failed::Broken)?;
        let mut questions = Vec::new();
        for work in driver.listening_works() {
            let item = item_of_work(&cache, driver, work.0)?;
            // An ended work takes no answer.
            if matches!(
                item.work.now,
                Now::Merged { .. } | Now::Cancelled { .. } | Now::Completed { .. }
            ) {
                continue;
            }
            for question in left(driver, &item)? {
                questions.push(Reserved {
                    of: Of {
                        work: item.work.number,
                        item: item.number,
                        title: item.title.clone(),
                    },
                    project: item.project.clone(),
                    question: question.name,
                    version: question.version,
                    since: question.since,
                    holds: question.holds,
                    said: question.said,
                });
            }
        }
        Ok(page(questions, after.as_ref()))
    });
    match read.await {
        Ok(Ok(listed)) => Json(listed).into_response(),
        Ok(Err(Failed::Stopped(fault))) => fail(
            StatusCode::SERVICE_UNAVAILABLE,
            format!("The engine stopped: {}.", service::Fault::Driver(fault)),
        ),
        Ok(Err(Failed::Broken(Broken(why)))) => {
            fail(StatusCode::INTERNAL_SERVER_ERROR, format!("It cannot be shown: {why}."))
        }
        Ok(Err(Failed::Later)) => unreachable!("this read takes no mark"),
        Err(refusal) => refused(&refusal),
    }
}

/// Those of the questions after this place, the first [`MOST`] of them in their order.
fn page(mut questions: Vec<Reserved>, after: Option<&Cursor>) -> Listed {
    questions.retain(|question| after.is_none_or(|after| question.cursor() > *after));
    questions.sort_by_cached_key(Reserved::cursor);
    let more = questions.len().saturating_sub(MOST);
    questions.truncate(MOST);
    Listed { questions, more }
}
