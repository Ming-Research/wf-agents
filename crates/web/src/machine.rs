//! A slow reader starts again with the current hour, as does a reader whose machines changed.
use axum::{
    Router,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::get,
};
use service::machine::History;
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;

pub fn router(history: Arc<History>) -> Router {
    Router::new().route("/api/v1/system/machines/stream", get(move || stream(history)))
}

async fn stream(history: Arc<History>) -> Response {
    let Some((first, listener)) = history.subscribe() else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let events = futures_util::stream::unfold(
        (Some(first), listener, history),
        |(first, mut listener, history)| async move {
            let next = match first {
                Some(initial) => initial,
                None => match listener.recv().await {
                    Ok(Some(change)) => change,
                    // default: recover missed changes from the current hour.
                    Ok(None) | Err(RecvError::Lagged(_)) => {
                        let (snapshot, new) = history.subscribe()?;
                        listener = new;
                        snapshot
                    }
                    // default: the producer stopped. End the response so EventSource can reconnect.
                    Err(RecvError::Closed) => return None,
                },
            };
            Some((Event::default().json_data(next), (None, listener, history)))
        },
    );
    Sse::new(events).keep_alive(KeepAlive::default()).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;
    use service::machine::{Check, Kind};
    #[tokio::test(start_paused = true)]
    async fn first_the_hour_then_only_the_new_answer() {
        let history = History::new(Arc::new(service::TokioClock::new(work::Time(5000))));
        history.configure(&["builder".to_string()].into());
        let check = Check {
            work: 1,
            kind: Kind::Named,
            asked: 1,
            waited: 100,
            ran: 1000,
            passed: Some(true),
        };
        history.check("builder", check.clone());
        let mut body = stream(history.clone()).await.into_body();
        history.check("builder", Check { work: 2, ..check });
        for expected in [1, 2] {
            let bytes = body.frame().await.unwrap().unwrap().into_data().unwrap();
            let data = std::str::from_utf8(&bytes).unwrap().strip_prefix("data:").unwrap();
            let event: serde_json::Value = serde_json::from_str(data).unwrap();
            if expected == 1 {
                assert_eq!(event["machines"]["builder"]["checks"][0]["work"], 1);
            } else {
                assert_eq!(event["check"]["work"], 2);
                assert!(event.get("machines").is_none());
            }
        }
    }
}
